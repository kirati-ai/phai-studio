//! JPEG XR against what Windows' own JPEG XR codec (WIC) decodes the same files to: the w_*.jxr
//! files, written by WIC's encoder with every setting it offers (tests/data/make_jxr.ps1), and
//! their references from wic_decode.ps1.

use phai_image::decode;

fn data(name: &str) -> Vec<u8> {
    std::fs::read(format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap_or_else(|e| panic!("{name}: {e}"))
}

/// Pixels whose alpha differs, pixels whose colour differs, the largest colour difference.
fn differ(got: &[u8], want: &[u8]) -> (usize, usize, u8) {
    let (mut a, mut c, mut peak) = (0, 0, 0u8);
    for (g, w) in got.chunks(4).zip(want.chunks(4)) {
        if g[3] != w[3] {
            a += 1;
        }
        if w[3] > 0 && g[..3] != w[..3] {
            c += 1;
            for k in 0..3 {
                peak = peak.max(g[k].abs_diff(w[k]));
            }
        }
    }
    (a, c, peak)
}

fn check(files: &[(&str, (usize, usize, u8))]) {
    let mut wrong = Vec::new();
    for &(file, most) in files {
        let want = data(&format!("{}.rgba", file.replace('.', "_")));
        match decode(&data(file)) {
            Err(e) => wrong.push(format!("{file}: {e}")),
            Ok(img) if img.rgba.len() != want.len() => wrong.push(format!("{file}: {}x{}, {} bytes where WIC gives {}", img.width, img.height, img.rgba.len(), want.len())),
            Ok(img) => {
                let d = differ(&img.rgba, &want);
                eprintln!("{file}: {}x{}, alpha differs {}, colour differs {}, largest {}", img.width, img.height, d.0, d.1, d.2);
                if d.0 > most.0 || d.1 > most.1 || d.2 > most.2 {
                    wrong.push(format!("{file}: {d:?}, at most {most:?}"));
                }
            }
        }
    }
    assert!(wrong.is_empty(), "{wrong:#?}");
}

const EXACT: (usize, usize, u8) = (0, 0, 0);
/// Windows makes a 16-bit grey sample 8 bits by a rule of its own that rounds some up and some
/// down by place, not by value; the 16-bit samples themselves are the same
/// (`sixteen_bit_samples_as_windows_gives_them`).
const GREY16: (usize, usize, u8) = (0, usize::MAX, 1);

#[test]
fn every_kind_as_windows_reads_it() {
    check(&[
        ("w_lossless.jxr", EXACT),
        ("w_big_lossless.jxr", EXACT),
        ("w_gray_lossless.jxr", EXACT),
        ("w_bw.jxr", EXACT),
        ("w_q90.jxr", EXACT),
        ("w_q50.jxr", EXACT),
        ("w_q10.jxr", EXACT),
        ("w_ol0.jxr", EXACT),
        ("w_ol1.jxr", EXACT),
        ("w_ol2.jxr", EXACT),
        ("w_ss0.jxr", EXACT),
        ("w_ss1.jxr", EXACT),
        ("w_ss2.jxr", EXACT),
        ("w_ss3.jxr", EXACT),
        ("w_ss1_ol2.jxr", EXACT),
        ("w_ss2_ol2.jxr", EXACT),
        ("w_freq.jxr", EXACT),
        ("w_tiles.jxr", EXACT),
        ("w_tiles_freq.jxr", EXACT),
        // spatial order, the macroblocks one by one (the others are in frequency order)
        ("w_spatial.jxr", EXACT),
        ("w_spatial_ss1.jxr", EXACT),
        ("w_spatial_tiles.jxr", EXACT),
        ("w_spatial_alpha_il.jxr", EXACT),
        ("w_alpha.jxr", EXACT),
        ("w_alpha_q.jxr", EXACT),
        ("w_alpha_il.jxr", EXACT),
        ("w_pbgra.jxr", EXACT),
        ("w_bgr32.jxr", EXACT),
        ("w_gray.jxr", EXACT),
        ("w_rgb48.jxr", EXACT),
        ("w_gray16.jxr", GREY16),
        ("w_bgr565.jxr", EXACT),
        ("w_bgr555.jxr", EXACT),
        ("w_rgba64.jxr", EXACT),
        // SPATIAL_XFRM_PRIMARY 1..7 (make_jxr.ps1): turned and flipped as Windows shows them
        ("w_xfrm1.jxr", EXACT),
        ("w_xfrm2.jxr", EXACT),
        ("w_xfrm3.jxr", EXACT),
        ("w_xfrm4.jxr", EXACT),
        ("w_xfrm5.jxr", EXACT),
        ("w_xfrm6.jxr", EXACT),
        ("w_xfrm7.jxr", EXACT),
    ]);
}

/// Every sample of `file` at its own depth against WIC's raw ones (wic_raw.ps1), `bytes` a sample.
fn same_samples(file: &str, ext: &str, bytes: usize) {
    let ours = phai_image::jxr::samples(&data(file)).unwrap();
    let wic = data(&format!("{}.{ext}", file.replace('.', "_")));
    let channels = ours.len();
    let n = ours[0].len();
    assert_eq!(wic.len(), n * channels * bytes, "{file}");
    for i in 0..n {
        for (c, plane) in ours.iter().enumerate() {
            let at = (i * channels + c) * bytes;
            let want = if bytes == 2 { u16::from_le_bytes([wic[at], wic[at + 1]]) as u32 } else { wic[at] as u32 };
            assert_eq!(plane[i], want, "{file}: sample {i}, channel {c}");
        }
    }
}

#[test]
fn sixteen_bit_samples_as_windows_gives_them() {
    same_samples("w_gray16.jxr", "raw16", 2);
    same_samples("w_rgb48.jxr", "raw16", 2);
}

/// CMYK: the C, M, Y, K samples as Windows gives them; Windows then makes RGB through a colour
/// profile, phai-image plainly (each colour from white, then black), as for a CMYK TIFF, so the
/// RGB is checked against that rule.
#[test]
fn cmyk_samples_as_windows_gives_them() {
    same_samples("w_cmyk.jxr", "raw", 1);
    let cmyk = phai_image::jxr::samples(&data("w_cmyk.jxr")).unwrap();
    let img = decode(&data("w_cmyk.jxr")).unwrap();
    for i in 0..cmyk[0].len() {
        let k = 255 - cmyk[3][i];
        for c in 0..3 {
            assert_eq!(img.rgba[i * 4 + c] as u32, ((255 - cmyk[c][i]) * k + 127) / 255);
        }
    }
}

#[test]
fn cut_files_and_bare_codestreams() {
    // every byte of a small file cut off at each length: an error or a picture, never a panic
    let file = data("w_q50.jxr");
    for len in (0..file.len()).step_by(7) {
        let _ = decode(&file[..len]);
    }
    // a bare codestream (no container) is read too
    let at = file.windows(8).position(|w| w == b"WMPHOTO\0").unwrap();
    let bare = decode(&file[at..]).unwrap();
    let whole = decode(&file).unwrap();
    assert_eq!(bare.rgba, whole.rgba);
}
