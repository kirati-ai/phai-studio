#!/bin/sh
# Phai Studio's installer for Linux (POSIX sh: busybox's ash on Alpine and Phai OS, dash, bash).
#
#   sh install.sh               Rust first (when missing), then Phai Studio
#   sh install.sh --no-rust     Phai Studio alone
#   sh install.sh --rust-only   Rust alone
#   sh install.sh --uninstall [--with-rust]
#                               takes away what it put there (and the Rust it installed, when asked)
#   --prefix=DIR                where Phai Studio goes (default: /opt/phai-studio for root,
#                               ~/.local/share/phai-studio for anyone else)
#
# Rust first, when there is no cargo here: as root, the distribution's own package, downloaded as it
# installs (apk add rust cargo, apt-get install rustc cargo, dnf install rust cargo); else rustup,
# Rust's own installer, into the person's home (no root needed; its download checked against the
# SHA-256 rust-lang publishes). Nothing of Rust is carried by the package. With no way to get Rust,
# Phai Studio is installed all the same and this says what is missing (exit 3).
#
# Copyright (c) 2026 Phai Family by Monrak Net (Kirati Kittikhun). MIT.

RUST_VERSION='@RUST_VERSION@'
STUDIO_VERSION='@STUDIO_VERSION@'
RUSTUP_DIST=${PHAI_RUSTUP_DIST:-https://static.rust-lang.org/rustup/dist}

say() { printf '%s\n' "$*"; }
warn() { printf 'phai-studio: %s\n' "$*" >&2; }

HERE=$(cd "$(dirname "$0")" 2>/dev/null && pwd -P)
[ -n "$HERE" ] || { warn "cannot find the folder this script is in"; exit 2; }

MODE=install
RUST=yes
WITH_RUST=no
PREFIX_GIVEN=
for a in "$@"; do
    case $a in
        --rust-only) MODE=rust ;;
        --no-rust) RUST=no ;;
        --uninstall) MODE=uninstall ;;
        --with-rust) WITH_RUST=yes ;;
        --prefix=*) PREFIX_GIVEN=${a#--prefix=} ;;
        -h|--help) sed -n '2,20p' "$0"; exit 0 ;;
        *) warn "unknown option: $a"; exit 2 ;;
    esac
done

# --- where ----------------------------------------------------------------------------------------

is_root() { [ "$(id -u 2>/dev/null)" = 0 ]; }

if is_root; then
    # (PHAI_TEST_DESTROOT: the tests' own folder in place of /)
    R=${PHAI_TEST_DESTROOT:-}
    PREFIX=$R/opt/phai-studio
    BINDIR=$R/usr/local/bin
    APPS=$R/usr/share/applications
    ICONS=$R/usr/share/icons/hicolor/256x256/apps
else
    [ -n "${HOME:-}" ] || { warn "HOME is not set"; exit 2; }
    DATA=${XDG_DATA_HOME:-$HOME/.local/share}
    PREFIX=$DATA/phai-studio
    BINDIR=$HOME/.local/bin
    APPS=$DATA/applications
    ICONS=$DATA/icons/hicolor/256x256/apps
fi
# run from where Studio is installed (--rust-only, --uninstall): that folder
if [ "$MODE" != install ] && [ -f "$HERE/installed.txt" ]; then PREFIX=$HERE; fi
[ -n "$PREFIX_GIVEN" ] && PREFIX=$PREFIX_GIVEN
RECORD=$PREFIX/installed.txt

# --- what is half done goes when stopped (Ctrl+C, a closed terminal) ------------------------------

PARTS=
cleanup() {
    for p in $PARTS; do rm -rf "$p"; done
}
trap 'cleanup; warn "stopped: nothing half installed is left"; exit 130' INT TERM HUP
part() { PARTS="$PARTS $1"; }

# --- small helpers -------------------------------------------------------------------------------

# 'a b' quoted for sh, any ' inside kept
sq() { printf "'%s'" "$(printf '%s' "$1" | sed "s/'/'\\\\''/g")"; }

# 1.83.0 from "rustc 1.83.0 (90b35a623 2024-11-26)" or "1:1.83.0+dfsg1-1"
version_in() { printf '%s\n' "$1" | sed -n 's/^[^0-9]*\([0-9][0-9]*:\)\{0,1\}\([0-9][0-9]*\.[0-9][0-9]*\(\.[0-9][0-9]*\)\{0,1\}\).*/\2/p' | head -n 1; }

# free kilobytes on the disk holding $1 (or its nearest folder that is there)
free_kb() {
    d=$1
    while [ ! -d "$d" ]; do d=$(dirname "$d"); done
    df -Pk "$d" 2>/dev/null | awk 'NR == 2 { print $4 }'
}

# musl or gnu: the C library of this Linux (PHAI_TEST_LIBC for tests)
libc() {
    if [ -n "${PHAI_TEST_LIBC:-}" ]; then say "$PHAI_TEST_LIBC"; return; fi
    if ls /lib/ld-musl-*.so.1 >/dev/null 2>&1 || ldd --version 2>&1 | grep -qi musl; then say musl; else say gnu; fi
}

arch() { uname -m 2>/dev/null; }

# fetch $1 into $2 with curl or wget (https only)
fetch() {
    if command -v curl >/dev/null 2>&1; then
        curl --proto '=https' --tlsv1.2 -fsSL -o "$2" "$1"
    elif command -v wget >/dev/null 2>&1; then
        wget -q -O "$2" "$1"
    else
        return 9
    fi
}

sha256_of() {
    if command -v sha256sum >/dev/null 2>&1; then sha256sum "$1" | awk '{ print $1 }'
    elif command -v shasum >/dev/null 2>&1; then shasum -a 256 "$1" | awk '{ print $1 }'
    fi
}

record() { printf '%s\n' "$1" >> "$RECORD.new"; }

# the folders of a path not there yet, the top one first (~/.local/bin on a new account: ~/.local, then it)
missing() {
    _d=$1 _m=
    while [ -n "$_d" ] && [ "$_d" != / ] && [ "$_d" != . ] && [ ! -d "$_d" ]; do
        _m="$_d
$_m"
        _d=$(dirname "$_d")
    done
    printf '%s' "$_m"
}

# a folder made, and each above it that was not there, recorded ("made"): --uninstall takes them away
# again when they are empty (a new account's ~/.local/bin), and leaves them when anything else is there
make_dir() {
    _new=$(missing "$1")
    mkdir -p "$1" || return 1
    printf '%s\n' "$_new" | while IFS= read -r _m; do [ -n "$_m" ] && record "made $_m"; done
    return 0
}

# --- Rust ----------------------------------------------------------------------------------------

RUST_BIN=
RUST_HOW=
RUST_SAID=

# a folder with cargo and rustc that answers: kept in RUST_BIN, its words in RUST_SAID
try_rust() {
    [ -x "$1/cargo" ] && [ -x "$1/rustc" ] || return 1
    said=$("$1/rustc" -V 2>/dev/null) || return 1
    "$1/cargo" -V >/dev/null 2>&1 || return 1
    RUST_BIN=$1
    RUST_SAID=$said
}

find_rust() {
    RUST_BIN=
    for d in "${CARGO_HOME:-}/bin" "${HOME:-}/.cargo/bin"; do
        [ "$d" = /bin ] && continue
        try_rust "$d" && return 0
    done
    c=$(command -v cargo 2>/dev/null) && try_rust "$(dirname "$c")" && return 0
    return 1
}

# the distribution's Rust: its package manager, the version it would install, the packages
distro() {
    if command -v apk >/dev/null 2>&1; then
        say "apk $(apk search -x rust 2>/dev/null | sed -n 's/^rust-\([0-9][0-9.]*\)-r.*/\1/p' | head -n 1)"
    elif command -v apt-get >/dev/null 2>&1; then
        say "apt $(version_in "$(apt-cache policy rustc 2>/dev/null | sed -n 's/^ *Candidate: //p')")"
    elif command -v dnf >/dev/null 2>&1; then
        say "dnf $(dnf -q repoquery --qf '%{version}' rust 2>/dev/null | tail -n 1)"
    fi
}

install_distro() {
    set -- $(distro)
    pm=${1:-}
    v=${2:-}
    [ -n "$pm" ] || return 1
    if [ -z "$v" ]; then
        say "$pm offers no Rust here (no network, or none in its lists)."
        return 1
    fi
    say "Installing Rust $v with $pm ..."
    case $pm in
        apk) apk add rust cargo && RUST_HOW="apk rust cargo" ;;
        apt) DEBIAN_FRONTEND=noninteractive apt-get install -y rustc cargo && RUST_HOW="apt rustc cargo" ;;
        dnf) dnf install -y rust cargo && RUST_HOW="dnf rust cargo" ;;
    esac
    [ -n "$RUST_HOW" ]
}

install_rustup() {
    case $(arch) in
        x86_64|amd64) cpu=x86_64 ;;
        aarch64|arm64) cpu=aarch64 ;;
        *) warn "rustup has no installer here for $(arch)"; return 1 ;;
    esac
    triple=$cpu-unknown-linux-$(libc)
    tmp=$(mktemp -d 2>/dev/null || echo "/tmp/phai-rustup-$$")
    mkdir -p "$tmp" || return 1
    part "$tmp"
    say "Fetching rustup-init ($triple) from $RUSTUP_DIST ..."
    if ! fetch "$RUSTUP_DIST/$triple/rustup-init" "$tmp/rustup-init" || ! fetch "$RUSTUP_DIST/$triple/rustup-init.sha256" "$tmp/rustup-init.sha256"; then
        rm -rf "$tmp"
        say "rustup-init could not be fetched (no network, or no curl or wget)."
        return 1
    fi
    want=$(awk '{ print $1 }' "$tmp/rustup-init.sha256")
    got=$(sha256_of "$tmp/rustup-init")
    if [ -z "$got" ] || [ "$want" != "$got" ]; then
        rm -rf "$tmp"
        warn "rustup-init's SHA-256 is not the one rust-lang publishes: not run"
        return 1
    fi
    chmod +x "$tmp/rustup-init"
    say "Installing Rust $RUST_VERSION with rustup (minimal) into ${CARGO_HOME:-$HOME/.cargo} ..."
    "$tmp/rustup-init" -y --profile minimal --default-toolchain "$RUST_VERSION" --no-modify-path
    ok=$?
    rm -rf "$tmp"
    [ $ok = 0 ] && RUST_HOW=rustup
}

rust_step() {
    if find_rust; then
        say "Rust is here already: $RUST_SAID ($RUST_BIN)"
        return 0
    fi
    if is_root && install_distro; then
        :
    else
        install_rustup
    fi
    if find_rust; then
        say "Rust: $RUST_SAID ($RUST_BIN)"
        command -v cc >/dev/null 2>&1 || say "Programs need a C linker, and there is none: install gcc (apk add gcc musl-dev, apt-get install gcc, dnf install gcc)."
        return 0
    fi
    warn "Rust is not installed. Phai Studio needs it to build programs: connect to the network and run"
    warn "  sh $(sq "$PREFIX/install.sh") --rust-only"
    return 1
}


# --- Phai Studio ---------------------------------------------------------------------------------

LAUNCHER_MARK='# Phai Studio launcher, written by install.sh'

write_launcher() {
    l=$BINDIR/phai-studio
    if [ -e "$l" ] && ! grep -q "$LAUNCHER_MARK" "$l" 2>/dev/null; then
        warn "$l is another program's: left as it is (run $(sq "$PREFIX/phai-studio"))"
        return 0
    fi
    make_dir "$BINDIR" || return 1
    {
        say '#!/bin/sh'
        say "$LAUNCHER_MARK"
        # the Rust chosen, first on PATH, so Phai Studio and what it runs find it
        [ -n "$RUST_BIN" ] && say "PATH=$(sq "$RUST_BIN"):\$PATH; export PATH"
        say "exec $(sq "$PREFIX/phai-studio") \"\$@\""
    } > "$l.part" && chmod 755 "$l.part" && mv -f "$l.part" "$l"
    record "file $l"
}

# a path for a .desktop file's Exec: in double quotes, " ` $ \ escaped, and % doubled
desktop_quote() { printf '"%s"' "$(printf '%s' "$1" | sed 's/\\/\\\\\\\\/g; s/"/\\\\"/g; s/`/\\\\`/g; s/\$/\\\\$/g; s/%/%%/g')"; }

write_menu() {
    make_dir "$APPS" && make_dir "$ICONS" || return 1
    cp "$HERE/phai-studio.png" "$ICONS/phai-studio.png.part" && mv -f "$ICONS/phai-studio.png.part" "$ICONS/phai-studio.png" && record "file $ICONS/phai-studio.png"
    sed -e "s|^Exec=.*|Exec=$(desktop_quote "$BINDIR/phai-studio" | sed 's/[|&]/\\&/g') %F|" \
        -e "s|^Icon=.*|Icon=$(printf '%s' "$ICONS/phai-studio.png" | sed 's/[|&]/\\&/g')|" \
        "$HERE/phai-studio.desktop" > "$APPS/phai-studio.desktop.part" && mv -f "$APPS/phai-studio.desktop.part" "$APPS/phai-studio.desktop" && record "file $APPS/phai-studio.desktop"
    command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APPS" >/dev/null 2>&1
    return 0
}

install_studio() {
    for f in phai-studio phai-studio.png phai-studio.desktop; do
        [ -f "$HERE/$f" ] || { warn "$f is not in this package"; exit 2; }
    done
    # the package's size (Rust's parts not counted: they are checked on their own)
    need=$(du -sk "$HERE" 2>/dev/null | awk '{ print $1 }')
    [ -d "$HERE/rust" ] && need=$((need - $(du -sk "$HERE/rust" | awk '{ print $1 }')))
    need=$((${need:-0} + 1024))
    have=$(free_kb "$PREFIX")
    if [ -n "$have" ] && [ "$have" -lt "$need" ]; then
        warn "not enough disk for Phai Studio: $((need / 1024)) MB needed under $PREFIX"
        exit 4
    fi
    say "Installing Phai Studio $STUDIO_VERSION into $PREFIX ..."
    mkdir -p "$PREFIX" || exit 4
    for f in phai-studio install.sh NOTICE LICENSE; do
        [ -f "$HERE/$f" ] || continue
        [ "$HERE/$f" = "$PREFIX/$f" ] && continue
        part "$PREFIX/$f.part"
        cp "$HERE/$f" "$PREFIX/$f.part" && mv -f "$PREFIX/$f.part" "$PREFIX/$f" || { warn "could not write $PREFIX/$f (disk full?)"; exit 4; }
    done
    chmod 755 "$PREFIX/phai-studio" "$PREFIX/install.sh"
    # the libraries a new project builds with (phai-ui and the crates it takes), beside Studio
    if [ -f "$HERE/libraries" ] && [ "$HERE" != "$PREFIX" ]; then
        while IFS= read -r lib; do
            case $lib in ''|*/*|.*) continue ;; esac
            [ -d "$HERE/$lib" ] || continue
            rm -rf "$PREFIX/$lib.part"
            part "$PREFIX/$lib.part"
            if ! cp -R "$HERE/$lib" "$PREFIX/$lib.part"; then
                rm -rf "$PREFIX/$lib.part"
                warn "could not copy $lib (disk full?)"
                exit 4
            fi
            rm -rf "$PREFIX/$lib"
            mv "$PREFIX/$lib.part" "$PREFIX/$lib"
            record "dir $PREFIX/$lib"
        done < "$HERE/libraries"
        cp "$HERE/libraries" "$PREFIX/libraries"
    fi
    write_launcher
    write_menu
}

# --- the record of what was put where -----------------------------------------------------------

# start a new record that keeps how Rust was installed before (re-running keeps that knowledge)
begin_record() {
    rm -f "$RECORD.new"
    _new=$(missing "$PREFIX")
    mkdir -p "$PREFIX" 2>/dev/null || return 0
    : > "$RECORD.new"
    part "$RECORD.new"
    [ -f "$RECORD" ] && grep -E '^(rust|made) ' "$RECORD" >> "$RECORD.new"
    # the folders above Studio's that this made (its own goes with it)
    printf '%s\n' "$_new" | while IFS= read -r _m; do [ -n "$_m" ] && [ "$_m" != "$PREFIX" ] && record "made $_m"; done
    [ "$MODE" = rust ] && [ -f "$RECORD" ] && grep -E '^(file|dir) ' "$RECORD" >> "$RECORD.new"
    return 0
}

end_record() {
    [ -f "$RECORD.new" ] || return 0
    [ -n "$RUST_HOW" ] && ! grep -q "^rust " "$RECORD.new" && record "rust $RUST_HOW"
    # each line once
    awk '!seen[$0]++' "$RECORD.new" > "$RECORD.tmp" && mv -f "$RECORD.tmp" "$RECORD" && rm -f "$RECORD.new"
}

uninstall() {
    if [ ! -f "$RECORD" ]; then
        warn "Phai Studio is not installed in $PREFIX (no installed.txt)"
        exit 2
    fi
    say "Removing Phai Studio from $PREFIX ..."
    sed -n 's/^file //p' "$RECORD" | while IFS= read -r f; do rm -f "$f"; done
    # folders only inside Studio's own
    sed -n 's/^dir //p' "$RECORD" | while IFS= read -r d; do case $d in "$PREFIX"/?*) rm -rf "$d" ;; esac; done
    rm -f "$PREFIX/libraries"
    rm -f "$PREFIX/phai-studio" "$PREFIX/NOTICE" "$PREFIX/LICENSE"
    how=$(sed -n 's/^rust //p' "$RECORD" | head -n 1)
    case $how in
        '') ;;
        *)
            if [ "$WITH_RUST" = yes ]; then
                case $how in
                    rustup) "${CARGO_HOME:-$HOME/.cargo}/bin/rustup" self uninstall -y && say "Removed Rust (rustup)." ;;
                    apk\ *) apk del ${how#apk } && say "Removed Rust (apk)." ;;
                    apt\ *) apt-get remove -y ${how#apt } && say "Removed Rust (apt)." ;;
                    dnf\ *) dnf remove -y ${how#dnf } && say "Removed Rust (dnf)." ;;
                esac
            else
                say "Rust installed by $how is kept (other programs may use it): --uninstall --with-rust removes it."
            fi
            ;;
    esac
    made=$(sed -n 's/^made //p' "$RECORD" | sort -r)
    rm -f "$RECORD" "$PREFIX/install.sh"
    rmdir "$PREFIX" 2>/dev/null
    # the folders it made, the deepest first, each only when empty
    printf '%s\n' "$made" | while IFS= read -r d; do [ -n "$d" ] && rmdir "$d" 2>/dev/null; done
    command -v update-desktop-database >/dev/null 2>&1 && update-desktop-database "$APPS" >/dev/null 2>&1
    say "Phai Studio is removed."
    exit 0
}

# --- the steps ----------------------------------------------------------------------------------

[ "$MODE" = uninstall ] && uninstall

begin_record
rust_ok=0
if [ "$RUST" = yes ]; then
    rust_step || rust_ok=3
fi
if [ "$MODE" = install ]; then
    install_studio
elif [ -x "$PREFIX/phai-studio" ] && [ -n "$RUST_BIN" ]; then
    write_launcher
fi
end_record
if [ "$MODE" = install ]; then
    say "Phai Studio is installed: start it from the menu (สตูดิโอไผ่ · Phai Studio) or with $BINDIR/phai-studio"
    case ":$PATH:" in *":$BINDIR:"*) ;; *) say "($BINDIR is not on PATH: add it to start Phai Studio by its name)" ;; esac
fi
exit $rust_ok
