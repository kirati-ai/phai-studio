#!/bin/sh
# install.sh's decisions, each with stand-ins for what it calls (id, apk, apt-get, dnf, curl, rustup-init,
# rustc, cargo, df): run `sh install_test.sh [install.sh]` under any POSIX sh (busybox's ash on Alpine,
# Git Bash's sh on Windows). Nothing is installed outside a folder of the test's own; nothing is fetched.
# Prints each case and `N passed, M failed`; exits 1 when one failed.

SCRIPT=${1:-$(dirname "$0")/install.sh}
SCRIPT=$(cd "$(dirname "$SCRIPT")" && pwd -P)/$(basename "$SCRIPT")
BASE=$(mktemp -d 2>/dev/null || echo "/tmp/phai-install-test-$$")
mkdir -p "$BASE"
PASS=0
FAIL=0
REAL_PATH=/usr/bin:/bin

ok() { PASS=$((PASS + 1)); printf 'ok   %s\n' "$1"; }
bad() { FAIL=$((FAIL + 1)); printf 'FAIL %s\n' "$1"; [ -f "$CASE/out" ] && sed 's/^/     | /' "$CASE/out"; }
check() { if eval "$2"; then ok "$1"; else bad "$1"; fi; }

# a fake Rust in $1 that says version $2
fake_rust() {
    mkdir -p "$1"
    printf '#!/bin/sh\ncase "$1" in -vV) echo "rustc %s (fake)"; echo "host: x86_64-unknown-linux-musl";; *) echo "rustc %s (fake 2026-11-09)";; esac\n' "$2" "$2" > "$1/rustc"
    printf '#!/bin/sh\necho "cargo %s (fake)"\n' "$2" > "$1/cargo"
    chmod +x "$1/rustc" "$1/cargo"
}

stub() { printf '#!/bin/sh\n%s\n' "$2" > "$STUB/$1"; chmod +x "$STUB/$1"; }

# a package folder as make_linux_package lays it out (the program a stand-in)
package() {
    PKG=$CASE/pkg
    mkdir -p "$PKG"
    sed -e "s/@RUST_VERSION@/1.100.0/" -e "s/@STUDIO_VERSION@/0.2.27/" "$SCRIPT" > "$PKG/install.sh"
    printf '#!/bin/sh\necho studio\n' > "$PKG/phai-studio"
    chmod +x "$PKG/phai-studio"
    printf 'PNG' > "$PKG/phai-studio.png"
    printf '[Desktop Entry]\nName=สตูดิโอไผ่ · Phai Studio\nExec=phai-studio %%F\nIcon=phai-studio\n' > "$PKG/phai-studio.desktop"
    echo notice > "$PKG/NOTICE"
    mkdir -p "$PKG/phai-ui/src"
    echo '[package]' > "$PKG/phai-ui/Cargo.toml"
    echo '// lib' > "$PKG/phai-ui/src/lib.rs"
    printf 'phai-ui\n../evil\n' > "$PKG/libraries"
}

# a new case: its own home (a space and Thai in it), stand-ins, package
new_case() {
    CASE=$BASE/$1
    rm -rf "$CASE"
    mkdir -p "$CASE"
    HOME_DIR="$CASE/บ้าน ของ ไผ่"
    mkdir -p "$HOME_DIR"
    STUB=$CASE/stub
    mkdir -p "$STUB"
    stub id 'echo 1000'
    stub uname 'echo x86_64'
    : > "$CASE/log"
    package
}

run() {
    (cd "$CASE" && env -i HOME="$HOME_DIR" PATH="$STUB:$REAL_PATH" PHAI_TEST_LIBC=${LIBC:-musl} PHAI_TEST_DESTROOT="$CASE/root" LOG="$CASE/log" PHAI_RUSTUP_DIST="https://example.invalid/dist" sh "$PKG/install.sh" "$@" > "$CASE/out" 2>&1)
    CODE=$?
}

# rustup served by the stand-in curl: a rustup-init that puts a fake Rust in ~/.cargo/bin, its SHA-256 right
serve_rustup() {
    mkdir -p "$CASE/served"
    printf '#!/bin/sh\necho "rustup-init $*" >> "$LOG"\nd="${CARGO_HOME:-$HOME/.cargo}/bin"\nmkdir -p "$d"\nprintf "#!/bin/sh\\ncase \\"\\$1\\" in -vV) echo rustc 1.100.0; echo host: x86_64-unknown-linux-musl;; *) echo rustc 1.100.0;; esac\\n" > "$d/rustc"\nprintf "#!/bin/sh\\necho cargo 1.100.0\\n" > "$d/cargo"\nprintf "#!/bin/sh\\necho rustup \\$* >> \\"\\$LOG\\"\\n" > "$d/rustup"\nchmod +x "$d/rustc" "$d/cargo" "$d/rustup"\n%s\n' "${1:-}" > "$CASE/served/rustup-init"
    sum=$(sha256sum "$CASE/served/rustup-init" | awk '{ print $1 }')
    [ "${2:-}" = badsum ] && sum=0000000000000000000000000000000000000000000000000000000000000000
    echo "$sum  rustup-init" > "$CASE/served/rustup-init.sha256"
    stub curl "echo \"curl \$*\" >> \"\$LOG\"; for a; do o=\$p; p=\$a; done; f=\$(basename \"\$p\"); cp \"$CASE/served/\$f\" \"\$o\""
}

# 1. Rust here already (rustup's, in the home): used, Studio installed, the launcher puts it first on PATH,
#    Exec quoted for a home with a space and Thai, nothing recorded as installed Rust
new_case have-rust
fake_rust "$HOME_DIR/.cargo/bin" 1.100.0
run
DATA="$HOME_DIR/.local/share"
check "Rust here: used as it is" '[ $CODE = 0 ] && grep -q "Rust is here already: rustc 1.100.0" "$CASE/out"'
check "Rust here: Studio in ~/.local/share/phai-studio" '[ -x "$DATA/phai-studio/phai-studio" ] && [ -x "$DATA/phai-studio/install.sh" ]'
check "Rust here: the launcher runs Studio with ~/.cargo/bin first" '"$HOME_DIR/.local/bin/phai-studio" | grep -q studio && grep -q ".cargo/bin" "$HOME_DIR/.local/bin/phai-studio"'
check "Rust here: the menu entry quoted (space, Thai)" 'grep -q "^Exec=\"$HOME_DIR/.local/bin/phai-studio\" %F$" "$DATA/applications/phai-studio.desktop" && grep -q "^Icon=$DATA/icons/hicolor/256x256/apps/phai-studio.png$" "$DATA/applications/phai-studio.desktop"'
check "Rust here: the libraries beside Studio, a name that climbs out passed by" '[ -f "$DATA/phai-studio/phai-ui/src/lib.rs" ] && [ ! -e "$DATA/evil" ] && grep -q "^dir $DATA/phai-studio/phai-ui$" "$DATA/phai-studio/installed.txt"'
check "Rust here: no Rust recorded as ours" '! grep -q "^rust " "$DATA/phai-studio/installed.txt"'
check "Rust here: ~/.local/bin not on PATH is said" 'grep -q "is not on PATH" "$CASE/out"'

# 2. run again: the same, each line of the record once
run
check "run again: still fine, the record not doubled" '[ $CODE = 0 ] && [ "$(sort "$DATA/phai-studio/installed.txt" | uniq -d | wc -l)" -eq 0 ]'

# 3. uninstall: what it put there goes, a file the person put in its folder stays (and so the folder)
echo mine > "$DATA/phai-studio/my-notes.txt"
(cd "$CASE" && env -i HOME="$HOME_DIR" PATH="$STUB:$REAL_PATH" sh "$DATA/phai-studio/install.sh" --uninstall > "$CASE/out" 2>&1)
CODE=$?
check "uninstall: Studio, libraries, launcher, menu entry, icon gone" '[ $CODE = 0 ] && [ ! -e "$DATA/phai-studio/phai-studio" ] && [ ! -e "$DATA/phai-studio/phai-ui" ] && [ ! -e "$HOME_DIR/.local/bin/phai-studio" ] && [ ! -e "$DATA/applications/phai-studio.desktop" ] && [ ! -e "$DATA/icons/hicolor/256x256/apps/phai-studio.png" ]'
check "uninstall: the person's file stays; the Rust that was there stays" '[ -f "$DATA/phai-studio/my-notes.txt" ] && [ -x "$HOME_DIR/.cargo/bin/cargo" ]'
check "uninstall: the folders it made and left empty go (~/.local/bin, the menu's), not the one still holding a file" '[ ! -e "$HOME_DIR/.local/bin" ] && [ ! -e "$DATA/applications" ] && [ ! -e "$DATA/icons" ] && [ -d "$DATA/phai-studio" ]'

# 4. no Rust, no root, no network: Studio installed all the same, what is missing said, exit 3
new_case offline
stub curl 'exit 6'
stub wget 'exit 4'
run
check "offline: exit 3, Studio installed" '[ $CODE = 3 ] && [ -x "$HOME_DIR/.local/share/phai-studio/phai-studio" ]'
check "offline: says Rust is missing and how to get it" 'grep -q "Rust is not installed" "$CASE/out" && grep -q -- "--rust-only" "$CASE/out" && grep -q "could not be fetched" "$CASE/out"'

# 5. no Rust, no root, network: rustup (minimal, this version) into the home, its SHA-256 checked
new_case rustup
serve_rustup
run
check "rustup: run with the minimal profile and Rust 1.100.0" '[ $CODE = 0 ] && grep -q "rustup-init -y --profile minimal --default-toolchain 1.100.0 --no-modify-path" "$CASE/log"'
check "rustup: fetched over https from rust-lang's folder for musl" 'grep -q "curl --proto =https.*example.invalid/dist/x86_64-unknown-linux-musl/rustup-init" "$CASE/log"'
check "rustup: recorded, the launcher has ~/.cargo/bin" 'grep -q "^rust rustup$" "$HOME_DIR/.local/share/phai-studio/installed.txt" && grep -q ".cargo/bin" "$HOME_DIR/.local/bin/phai-studio"'
check "rustup: no C compiler said (install gcc)" 'grep -q "install gcc" "$CASE/out"'
(cd "$CASE" && env -i HOME="$HOME_DIR" PATH="$STUB:$REAL_PATH" LOG="$CASE/log" sh "$HOME_DIR/.local/share/phai-studio/install.sh" --uninstall --with-rust > "$CASE/out" 2>&1)
check "rustup: --uninstall --with-rust runs rustup self uninstall" 'grep -q "rustup self uninstall -y" "$CASE/log"'

# 6. a rustup-init whose SHA-256 is wrong is never run
new_case badsum
serve_rustup "" badsum
run
check "bad SHA-256: not run, exit 3" '[ $CODE = 3 ] && ! grep -q "^rustup-init" "$CASE/log" && grep -q "SHA-256" "$CASE/out"'

# 7. root, Alpine: apk add rust cargo (downloaded as it installs), recorded so
new_case apk-new
stub id 'echo 0'
stub apk "echo \"apk \$*\" >> \"\$LOG\"; case \$1 in search) echo rust-1.100.1-r0;; add) mkdir -p \"$CASE/sys\"; exit 0;; esac"
fake_rust "$CASE/sysbin" 1.100.1
stub cargo "[ -d \"$CASE/sys\" ] || exit 1; exec \"$CASE/sysbin/cargo\" \"\$@\""
stub rustc "[ -d \"$CASE/sys\" ] || exit 1; exec \"$CASE/sysbin/rustc\" \"\$@\""
run
check "root, apk: apk add rust cargo" '[ $CODE = 0 ] && grep -q "^apk add rust cargo$" "$CASE/log"'
check "root: Studio in /opt, launcher in /usr/local/bin" '[ -x "$CASE/root/opt/phai-studio/phai-studio" ] && [ -x "$CASE/root/usr/local/bin/phai-studio" ] && [ -f "$CASE/root/usr/share/applications/phai-studio.desktop" ]'
check "root, apk: recorded" 'grep -q "^rust apk rust cargo$" "$CASE/root/opt/phai-studio/installed.txt"'

# 8. root, apk's Rust older than the one Studio is built with: apk's all the same (the owner: apk add rust cargo)
new_case apk-old
stub id 'echo 0'
stub apk "echo \"apk \$*\" >> \"\$LOG\"; case \$1 in search) echo rust-1.83.0-r0;; esac"
serve_rustup
run
check "root, apk 1.83: apk add rust cargo, not rustup" 'grep -q "^apk add rust cargo$" "$CASE/log" && ! grep -q "^rustup-init" "$CASE/log"'

# 9. root, apt with an epoch and a Debian suffix, new enough
new_case apt
stub id 'echo 0'
stub apt-cache 'printf "rustc:\n  Installed: (none)\n  Candidate: 1:1.100.0+dfsg1-1\n"'
stub apt-get "echo \"apt-get \$*\" >> \"\$LOG\"; exit 1"
stub curl 'exit 6'
run
check "root, apt 1:1.100.0+dfsg1-1: apt-get install -y rustc cargo tried" 'grep -q "^apt-get install -y rustc cargo$" "$CASE/log"'
check "root, apt failed, no network: exit 3, Studio installed" '[ $CODE = 3 ] && [ -x "$CASE/root/opt/phai-studio/phai-studio" ]'

# 10. root, dnf: dnf install -y rust cargo, whatever its version
new_case dnf
stub id 'echo 0'
stub dnf "echo \"dnf \$*\" >> \"\$LOG\"; case \$2 in repoquery) echo 1.99.1;; esac"
stub curl 'exit 6'
run
check "root, dnf 1.99.1: dnf install -y rust cargo" 'grep -q "^dnf install -y rust cargo$" "$CASE/log"'

# 11. a Rust here, whatever its version: used as it is, nothing installed
new_case old-rust
fake_rust "$HOME_DIR/.cargo/bin" 1.80.0
serve_rustup
mkdir -p "$HOME_DIR/.local/share/applications" && echo theirs > "$HOME_DIR/.local/share/applications/other.desktop"
run
check "Rust 1.80 here: used, nothing fetched" '[ $CODE = 0 ] && grep -q "Rust is here already: rustc 1.80.0" "$CASE/out" && ! grep -q "^rustup-init" "$CASE/log"'
(cd "$CASE" && env -i HOME="$HOME_DIR" PATH="$STUB:$REAL_PATH" sh "$HOME_DIR/.local/share/phai-studio/install.sh" --uninstall > "$CASE/out" 2>&1)
check "uninstall: a folder it did not make (holding another program's file) stays" '[ -f "$HOME_DIR/.local/share/applications/other.desktop" ] && [ ! -e "$HOME_DIR/.local/bin" ] && [ ! -e "$HOME_DIR/.local/share/phai-studio" ]'

# 14. a half Rust (cargo, no rustc) is not taken for one
new_case half
mkdir -p "$HOME_DIR/.cargo/bin"
printf '#!/bin/sh\necho cargo\n' > "$HOME_DIR/.cargo/bin/cargo"
chmod +x "$HOME_DIR/.cargo/bin/cargo"
serve_rustup
run
check "half Rust: installed anew" '[ $CODE = 0 ] && grep -q "^rustup-init" "$CASE/log"'

# 15. the disk full: said before anything is written
new_case diskfull
fake_rust "$HOME_DIR/.cargo/bin" 1.100.0
stub df 'printf "Filesystem 1024-blocks Used Available Capacity Mounted\n/dev/x 100 99 1 99%% /\n"'
run
check "disk full: exit 4, nothing installed" '[ $CODE = 4 ] && grep -q "not enough disk" "$CASE/out" && [ ! -e "$HOME_DIR/.local/share/phai-studio/phai-studio" ]'

# 16. stopped midway (TERM while rustup-init runs): nothing half left, exit 130
new_case stopped
serve_rustup 'sleep 5'
cd "$CASE"
# env execs sh: $! is the sh running install.sh
env -i HOME="$HOME_DIR" PATH="$STUB:$REAL_PATH" PHAI_TEST_LIBC=musl LOG="$CASE/log" PHAI_RUSTUP_DIST="https://example.invalid/dist" sh "$PKG/install.sh" > "$CASE/out" 2>&1 &
pid=$!
cd "$BASE"
sleep 2
kill -TERM "$pid"
wait $pid
CODE=$?
check "stopped: exit 130, said, no rustup temp left" '[ $CODE = 130 ] && grep -q "stopped" "$CASE/out" && [ -z "$(ls -d /tmp/tmp.* 2>/dev/null | while read d; do [ -f "$d/rustup-init" ] && echo $d; done)" ]'

# 17. another program's phai-studio in ~/.local/bin is left alone
new_case theirs
fake_rust "$HOME_DIR/.cargo/bin" 1.100.0
mkdir -p "$HOME_DIR/.local/bin"
echo 'theirs' > "$HOME_DIR/.local/bin/phai-studio"
run
check "another program's launcher: left, said" '[ "$(cat "$HOME_DIR/.local/bin/phai-studio")" = theirs ] && grep -q "another program" "$CASE/out"'

# 18. --rust-only from the installed folder: Rust alone, the record kept
new_case rust-only
fake_rust "$HOME_DIR/.cargo/bin" 1.100.0
run
rm -rf "$HOME_DIR/.cargo"
serve_rustup
(cd "$CASE" && env -i HOME="$HOME_DIR" PATH="$STUB:$REAL_PATH" PHAI_TEST_LIBC=musl LOG="$CASE/log" PHAI_RUSTUP_DIST="https://example.invalid/dist" sh "$HOME_DIR/.local/share/phai-studio/install.sh" --rust-only > "$CASE/out" 2>&1)
CODE=$?
check "--rust-only: Rust installed, Studio's files still recorded" '[ $CODE = 0 ] && grep -q "^rustup-init" "$CASE/log" && grep -q "^file .*phai-studio.desktop$" "$HOME_DIR/.local/share/phai-studio/installed.txt" && grep -q "^rust rustup$" "$HOME_DIR/.local/share/phai-studio/installed.txt"'

rm -rf "$BASE"
printf '%s passed, %s failed\n' "$PASS" "$FAIL"
[ "$FAIL" = 0 ]
