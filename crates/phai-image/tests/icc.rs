//! Colour management (src/icc.rs) checked against littleCMS 2.19 (through Pillow 12.3's
//! ImageCms): each picture of make_icc.py carries a profile of another kind, and NAME.icc.rgba is
//! what littleCMS turns its colours to in sRGB.

use phai_image::{decode, decode_stored, Limits};

fn data(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap()
}

/// sRGB 8 bits back to linear light.
fn linear(v: u8) -> f64 {
    let e = v as f64 / 255.0;
    if e <= 0.040_45 { e / 12.92 } else { ((e + 0.055) / 1.055).powf(2.4) }
}

/// Every channel within `most` steps of littleCMS's or else within `light` (a share of white) in
/// linear light: near black sRGB's curve is so steep that 0.3 % of white is 11 steps, and there
/// two ways of interpolating a table differ by that much.
fn check(name: &str, most: i32, light: f64) {
    let img = decode(&data(name)).unwrap_or_else(|e| panic!("{name}: {e}"));
    let want = data(&format!("{name}.icc.rgba"));
    assert_eq!(img.rgba.len(), want.len(), "{name}");
    let (mut steps, mut worst, mut changed) = (0, 0f64, 0);
    let stored = decode_stored(&data(name), &Limits::default()).unwrap();
    // where a reference decoder's colours as stored are given, only the pixels both read alike
    let same = std::fs::read(format!("{}/tests/data/{name}.stored.rgba", env!("CARGO_MANIFEST_DIR"))).ok();
    for (i, (a, b)) in img.rgba.iter().zip(&want).enumerate() {
        if same.as_ref().is_some_and(|s| s[i / 4 * 4..i / 4 * 4 + 3] != stored.rgba[i / 4 * 4..i / 4 * 4 + 3]) {
            continue;
        }
        if i % 4 == 3 {
            assert_eq!(a, b, "{name}: alpha");
            continue;
        }
        let (d, l) = ((*a as i32 - *b as i32).abs(), (linear(*a) - linear(*b)).abs());
        steps = steps.max(d);
        if *a == 0 || *a == 255 {
            // out of sRGB's gamut (exactly so by the profile's own numbers, as the unit test
            // the_grid_follows_the_profile checks): littleCMS's grid, its points clipped before
            // interpolating, lifts such a colour off the edge
            assert!(d <= 25, "{name}: {d} steps at the edge");
        } else if d > most {
            worst = worst.max(l);
        }
        if stored.rgba[i] != *a {
            changed += 1;
        }
    }
    let n = img.rgba.len() / 4 * 3;
    println!("{name}: {steps} steps, past {most} steps {worst:.4} of white in light, changed from stored: {changed} of {n}");
    assert!(worst <= light, "{name}: {steps} steps, {worst:.4} in light");
    assert!(changed > n / 4, "{name}: the profile did little ({changed})");
}

#[test]
fn matrix_profiles_as_littlecms_turns_them() {
    for name in ["icc_wide_gamma.png", "icc_p3_para.png", "icc_romm_para.png", "icc_bt2020_table.png", "icc_gray.png"] {
        check(name, 1, 0.0);
    }
}

#[test]
fn table_profiles_as_littlecms_turns_them() {
    // both through a grid of 33 points, tetrahedral; littleCMS's grid clips each point to
    // 0..1 first, phai-image's after interpolating (closer to the profile itself, as the unit test
    // the_grid_follows_the_profile shows)
    for name in ["icc_lut16_lab.png", "icc_mab_clut.png", "icc_mab_matrix.png"] {
        check(name, 2, 0.01);
    }
}

#[test]
fn every_kind_that_carries_a_profile() {
    // the JPEG as phai-image decodes it and as libjpeg does differ by a step or two first
    for name in ["icc_p3_para.webp", "icc_p3_para.tif", "icc_wide_gamma.jpg"] {
        check(name, 2, 0.01);
    }
}

#[test]
fn cmyk_through_its_profile() {
    for name in ["icc_cmyk_lut8.tif", "icc_cmyk_mab.tif", "icc_cmyk_lut8.jpg", "icc_cmyk_mab.jpg"] {
        check(name, 2, 0.01);
    }
}

#[test]
fn an_srgb_profile_changes_nothing() {
    // orient6.jpg carries Pillow's sRGB profile: no colour moves
    let b = data("orient6.jpg");
    assert!(phai_image::info(&b).icc.is_some());
    assert!(phai_image::colours(&b).is_none());
    assert_eq!(decode(&b).unwrap(), decode_stored(&b, &Limits::default()).unwrap());
}


#[test]
fn pngs_own_colour_chunks() {
    // gAMA, gAMA with cHRM, cICP (P3, BT.2020, narrow range), in PNG's order: cICP before iCCP,
    // and a cICP not understood here (PQ) giving way to the next
    for name in ["png_gama18.png", "png_chrm_gama.png", "png_cicp_p3.png", "png_cicp_2020.png", "png_cicp_narrow.png", "png_cicp_over_iccp.png", "png_pq_gives_way.png"] {
        check(name, 1, 0.0);
    }
    // a gAMA of 1/2.2 alone is sRGB, as browsers take it: nothing changes
    let b = data("png_gama22.png");
    assert_eq!(phai_image::png::colours(&b).gamma, Some(45455));
    assert!(phai_image::colours(&b).is_none());
    assert_eq!(decode(&b).unwrap(), decode_stored(&b, &Limits::default()).unwrap());
}
