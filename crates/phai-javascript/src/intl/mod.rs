//! ECMA-402 (the ECMAScript Internationalization API) and the Unicode algorithms under it:
//! normalization (UAX #15), collation (UTS #10 with CLDR's root order and tailorings), locales
//! (BCP 47 / UTS #35), number and date formats, plural rules and segmentation, written from the
//! specifications and fed by data from the UCD and CLDR (see each generator in `tools/`).

pub mod inflate;
pub mod normalize;
#[allow(dead_code)]
mod normalize_tables;
pub mod data;
pub mod locale;
pub mod collate;
pub mod decimal;
pub mod plural_rules;
pub mod tz;
pub mod segment;
