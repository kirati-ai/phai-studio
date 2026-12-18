//! What Phai Browser's Servo asks of phai-image (`picture_stored`, blueprint-rust ช5), and the
//! PNG cases WPT checks that a browser must read as the specification says: a tRNS key's bits
//! above the bit depth, fcTL before acTL, eXIf after the picture's data.

use phai_image::{picture, picture_stored, Limits, Picture};

/// A chunk: its length, its name, its body and a CRC of 0 (phai-image does not stop on a CRC, as
/// browsers show a picture whose IDAT's CRC is wrong: WPT png/errors).
fn chunk(name: &[u8; 4], body: &[u8]) -> Vec<u8> {
    let mut c = (body.len() as u32).to_be_bytes().to_vec();
    c.extend_from_slice(name);
    c.extend_from_slice(body);
    c.extend_from_slice(&[0; 4]);
    c
}

/// Raw scanlines in a zlib stream of stored blocks.
fn zlib(raw: &[u8]) -> Vec<u8> {
    let mut z = vec![0x78, 0x01, 1];
    z.extend_from_slice(&(raw.len() as u16).to_le_bytes());
    z.extend_from_slice(&(!(raw.len() as u16)).to_le_bytes());
    z.extend_from_slice(raw);
    let (mut a, mut b) = (1u32, 0u32);
    for &x in raw {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    z.extend_from_slice(&((b << 16) | a).to_be_bytes());
    z
}

fn ihdr(w: u32, h: u32, depth: u8, colour: u8) -> Vec<u8> {
    let mut b = w.to_be_bytes().to_vec();
    b.extend_from_slice(&h.to_be_bytes());
    b.extend_from_slice(&[depth, colour, 0, 0, 0]);
    chunk(b"IHDR", &b)
}

fn png(chunks: &[Vec<u8>]) -> Vec<u8> {
    let mut p = b"\x89PNG\r\n\x1a\n".to_vec();
    for c in chunks {
        p.extend_from_slice(c);
    }
    p.extend_from_slice(&chunk(b"IEND", b""));
    p
}

fn fctl(seq: u32, w: u32, h: u32) -> Vec<u8> {
    let mut b = seq.to_be_bytes().to_vec();
    for v in [w, h, 0, 0] {
        b.extend_from_slice(&v.to_be_bytes());
    }
    b.extend_from_slice(&[0, 10, 0, 100, 0, 0]);
    chunk(b"fcTL", &b)
}

fn still(p: &[u8]) -> phai_image::Image {
    match picture_stored(p, &Limits::default()).unwrap() {
        Picture::Still(i) => i,
        Picture::Moving(_) => panic!("read as moving"),
    }
}

#[test]
fn a_trns_key_is_compared_at_the_bit_depth() {
    // one red pixel, 8-bit RGB, the key 0xFFFF 0x0000 0x0000: red is transparent (WPT png/trns-chunk)
    let p = png(&[ihdr(1, 1, 8, 2), chunk(b"tRNS", &[0xff, 0xff, 0, 0, 0, 0]), chunk(b"IDAT", &zlib(&[0, 255, 0, 0]))]);
    assert_eq!(still(&p).rgba, [255, 0, 0, 0]);
    // a 16-bit key is compared whole
    let p = png(&[ihdr(1, 1, 16, 2), chunk(b"tRNS", &[0xff, 0xff, 0, 0, 0, 0]), chunk(b"IDAT", &zlib(&[0, 0, 255, 0, 0, 0, 0]))]);
    assert_eq!(still(&p).rgba[3], 255, "0x00FF is not 0xFFFF");
}

#[test]
fn fctl_before_actl_still_animates() {
    // WPT png/apng/fcTL-acTL-ordering: fcTL, acTL, IDAT, fcTL, fdAT
    let red = zlib(&[0, 255, 0, 0]);
    let mut fdat = 2u32.to_be_bytes().to_vec();
    fdat.extend_from_slice(&zlib(&[0, 0, 255, 0]));
    let mut actl = 2u32.to_be_bytes().to_vec();
    actl.extend_from_slice(&1u32.to_be_bytes());
    let p = png(&[ihdr(1, 1, 8, 2), fctl(0, 1, 1), chunk(b"acTL", &actl), chunk(b"IDAT", &red), fctl(1, 1, 1), chunk(b"fdAT", &fdat)]);
    let Picture::Moving(frames) = picture_stored(&p, &Limits::default()).unwrap() else { panic!("read as still") };
    assert_eq!(frames.loops, 1);
    let f: Vec<_> = frames.map(|f| f.unwrap().image.rgba).collect();
    assert_eq!(f, [vec![255, 0, 0, 255], vec![0, 255, 0, 255]]);
    // fcTL without any acTL: a still picture
    let p = png(&[ihdr(1, 1, 8, 2), fctl(0, 1, 1), chunk(b"IDAT", &red)]);
    assert_eq!(still(&p).rgba, [255, 0, 0, 255]);
}

/// A TIFF block (EXIF's body) saying orientation `o`.
fn exif(o: u16) -> Vec<u8> {
    let mut t = b"MM\0*\0\0\0\x08\0\x01\x01\x12\0\x03\0\0\0\x01".to_vec();
    t.extend_from_slice(&o.to_be_bytes());
    t.extend_from_slice(&[0, 0, 0, 0, 0, 0]);
    t
}

#[test]
fn a_still_picture_is_turned_upright_unless_its_exif_comes_late() {
    // 2 x 1: red, green
    let idat = chunk(b"IDAT", &zlib(&[0, 255, 0, 0, 0, 255, 0]));
    // orientation 6 (turned a quarter clockwise to show): 1 x 2, red on top
    let early = still(&png(&[ihdr(2, 1, 8, 2), chunk(b"eXIf", &exif(6)), idat.clone()]));
    assert_eq!((early.width, early.height), (1, 2));
    assert_eq!(early.rgba, [255, 0, 0, 255, 0, 255, 0, 255]);
    // eXIf after IDAT is not used (WPT css-images image-orientation-exif-png)
    let late = still(&png(&[ihdr(2, 1, 8, 2), idat.clone(), chunk(b"eXIf", &exif(6))]));
    assert_eq!((late.width, late.height), (2, 1));
}

#[test]
fn moving_and_still_kinds() {
    let data = |n: &str| std::fs::read(format!("{}/tests/data/{n}", env!("CARGO_MANIFEST_DIR"))).unwrap();
    for (name, moving) in [("anim.png", true), ("rgb8.png", false), ("still.gif", true), ("anim_patch.gif", true), ("q90_420.jpg", false), ("lossless.webp", false)] {
        let b = data(name);
        let p = picture_stored(&b, &Limits::default()).unwrap_or_else(|e| panic!("{name}: {e}"));
        assert_eq!(matches!(p, Picture::Moving(_)), moving, "{name}");
    }
    // the colours as stored: no ICC profile used
    let b = data("rgb8.png");
    assert_eq!(still(&b).rgba, phai_image::decode_stored(&b, &Limits::default()).unwrap().rgba);
    // a huge header refused before memory
    let p = png(&[ihdr(30000, 30000, 8, 6)]);
    assert!(picture_stored(&p, &Limits::default()).is_err());
}

fn still_of(p: Result<Picture<'_>, phai_image::Error>) -> phai_image::Image {
    match p {
        Ok(Picture::Still(img)) => img,
        _ => panic!("not a still picture"),
    }
}

/// `picture` (the browser's colour-managed reading) gives what `decode_with` gives for every
/// picture with a profile or colour chunk: matrix and curves (P3, ROMM, wide gamma), tables, grey,
/// Lab, CMYK, PNG's cICP, gAMA with cHRM; `picture_stored` what `decode_stored` gives.
#[test]
fn picture_manages_colours_as_decode_with() {
    let l = Limits::default();
    for name in [
        "icc_p3_para.png", "icc_p3_para.webp", "icc_romm_para.png", "icc_wide_gamma.jpg", "icc_wide_gamma.png", "icc_mab_matrix.png", "icc_mab_clut.png",
        "icc_lut16_lab.png", "icc_gray.png", "icc_bt2020_table.png", "icc_cmyk_lut8.jpg", "icc_cmyk_mab.jpg", "png_cicp_p3.png", "png_cicp_2020.png",
        "png_cicp_narrow.png", "png_cicp_over_iccp.png", "png_chrm_gama.png", "png_gama18.png", "png_gama22.png", "rgba8.png", "q90_420.jpg",
    ] {
        let b = std::fs::read(format!("{}/tests/data/{name}", env!("CARGO_MANIFEST_DIR"))).unwrap();
        let managed = still_of(picture(&b, &l));
        assert!(managed.rgba == phai_image::decode_with(&b, &l).unwrap().rgba, "{name}");
        let stored = still_of(picture_stored(&b, &l));
        assert!(stored.rgba == phai_image::decode_stored(&b, &l).unwrap().rgba, "{name}");
        if name.starts_with("icc_p3") || name.starts_with("icc_wide") || name == "png_gama18.png" {
            assert!(managed.rgba != stored.rgba, "{name}: its profile changes its colours");
        }
    }
}

/// A moving picture's frames are managed too: an APNG given a gAMA of 1/1.8 has every frame
/// made sRGB by the same transform as a still one.
#[test]
fn picture_manages_every_frame() {
    let l = Limits::default();
    let b = std::fs::read(format!("{}/tests/data/anim.png", env!("CARGO_MANIFEST_DIR"))).unwrap();
    // gAMA 55556 (1/1.8) right after IHDR (8 + 25 bytes)
    let mut g = b[..33].to_vec();
    g.extend(chunk(b"gAMA", &55556u32.to_be_bytes()));
    g.extend_from_slice(&b[33..]);
    let t = phai_image::colours(&g).expect("a gamma of 1.8 is not sRGB");
    let (Ok(Picture::Moving(managed)), Ok(Picture::Moving(stored))) = (picture(&g, &l), picture_stored(&g, &l)) else { panic!("anim.png is moving") };
    let mut n = 0;
    for (m, s) in managed.zip(stored) {
        let (m, mut s) = (m.unwrap(), s.unwrap());
        t.apply(&mut s.image.rgba);
        assert!(m.image.rgba == s.image.rgba);
        n += 1;
    }
    assert!(n > 1);
}
