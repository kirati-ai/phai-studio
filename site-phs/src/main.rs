// A site of ภาษาไผ่ · PHS converted from PHP by phs convert: phs writes src/phs_site.rs from its pages.
#![forbid(unsafe_code)]
mod phs_site;

fn main() {
    // `<site> cli bin/phai demo`: one of the site's PHP command-line scripts, as `php bin/phai demo` ran it
    if let Some(status) = phs::php::sapi::cli_from_args(|| {
        phs_db::pdo::ready();
        phs_site::site::code::ready();
    }) {
        std::process::exit(status);
    }
    phs::run_php(phs_site::SITE);
}
