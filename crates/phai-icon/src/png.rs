//! PNG files (W3C PNG, third edition): RGBA, 8 bits, the image data in zlib (RFC 1950) with
//! stored deflate blocks (RFC 1951 3.2.4, no compression: icons are small), CRC-32 on every chunk.

fn crc32(bytes: &[u8]) -> u32 {
    let mut c = 0xFFFF_FFFFu32;
    for &b in bytes {
        c ^= b as u32;
        for _ in 0..8 {
            c = if c & 1 != 0 { 0xEDB8_8320 ^ (c >> 1) } else { c >> 1 };
        }
    }
    !c
}

fn adler32(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in bytes {
        a = (a + x as u32) % 65521;
        b = (b + a) % 65521;
    }
    b << 16 | a
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let start = out.len();
    out.extend_from_slice(kind);
    out.extend_from_slice(data);
    let crc = crc32(&out[start..]);
    out.extend_from_slice(&crc.to_be_bytes());
}

/// Deflate's stored blocks (RFC 1951 3.2.4): the bytes as they are.
fn stored(raw: &[u8]) -> Vec<u8> {
    let mut z = Vec::with_capacity(raw.len() + raw.len() / 65535 * 5 + 5);
    let blocks: Vec<&[u8]> = if raw.is_empty() { vec![&[][..]] } else { raw.chunks(65535).collect() };
    for (i, b) in blocks.iter().enumerate() {
        z.push(u8::from(i + 1 == blocks.len()));
        z.extend_from_slice(&(b.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(b.len() as u16)).to_le_bytes());
        z.extend_from_slice(b);
    }
    z
}

/// The file round the rows: IHDR (8 bits, `colour` 6 RGBA or 2 RGB), the rows deflated in a zlib
/// stream (RFC 1950) as one IDAT, IEND.
fn file(width: usize, height: usize, colour: u8, raw: &[u8], deflate: &dyn Fn(&[u8]) -> Vec<u8>) -> Vec<u8> {
    let mut z = vec![0x78, 0x01];
    z.extend_from_slice(&deflate(raw));
    z.extend_from_slice(&adler32(raw).to_be_bytes());
    let mut out = b"\x89PNG\r\n\x1a\n".to_vec();
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&(width as u32).to_be_bytes());
    ihdr.extend_from_slice(&(height as u32).to_be_bytes());
    ihdr.extend_from_slice(&[8, colour, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// A PNG file of `img` (stored, no filter: small icons, the same bytes every time).
pub fn encode(img: &crate::draw::Image) -> Vec<u8> {
    let mut raw = Vec::with_capacity((img.width * 4 + 1) * img.height);
    for row in img.rgba.chunks((img.width * 4).max(1)) {
        raw.push(0); // filter: none
        raw.extend_from_slice(row);
    }
    file(img.width, img.height, 6, &raw, &stored)
}

/// A PNG file of `img` made small, for pictures (a photograph, a screen) rather than icons: RGB when
/// every pixel is opaque, each row given the filter (PNG 9.2: none, sub, up, average, Paeth) whose bytes
/// sum least as signed (the specification's suggestion, 12.8), then `deflate` (RFC 1951; a program
/// passes its own, as phai-gzip's). Linear in the pixels.
pub fn encode_with(img: &crate::draw::Image, deflate: &dyn Fn(&[u8]) -> Vec<u8>) -> Vec<u8> {
    let (w, h) = (img.width, img.height);
    let opaque = img.rgba.as_chunks::<4>().0.iter().all(|p| p[3] == 255);
    let bpp = if opaque { 3 } else { 4 };
    let stride = w * bpp;
    let mut raw = Vec::with_capacity((stride + 1) * h);
    let mut prev = vec![0u8; stride];
    let mut cur = vec![0u8; stride];
    let mut tries: [Vec<u8>; 5] = std::array::from_fn(|_| vec![0u8; stride]);
    // no width: no rows (a picture of nothing is still a file, never a fault)
    for row in img.rgba.chunks_exact((w * 4).max(1)).take(if w == 0 { 0 } else { h }) {
        if opaque {
            for (d, p) in cur.as_chunks_mut::<3>().0.iter_mut().zip(row.as_chunks::<4>().0) {
                d.copy_from_slice(&p[..3]);
            }
        } else {
            cur.copy_from_slice(row);
        }
        for i in 0..stride {
            let (x, b) = (cur[i], prev[i]);
            let a = if i >= bpp { cur[i - bpp] } else { 0 };
            let c = if i >= bpp { prev[i - bpp] } else { 0 };
            tries[0][i] = x;
            tries[1][i] = x.wrapping_sub(a);
            tries[2][i] = x.wrapping_sub(b);
            tries[3][i] = x.wrapping_sub(((a as u16 + b as u16) / 2) as u8);
            tries[4][i] = x.wrapping_sub(paeth(a, b, c));
        }
        let cost = |t: &[u8]| t.iter().map(|&v| (v as i8).unsigned_abs() as u64).sum::<u64>();
        let best = (0..5).min_by_key(|&f| cost(&tries[f])).unwrap_or(0);
        raw.push(best as u8);
        raw.extend_from_slice(&tries[best]);
        std::mem::swap(&mut prev, &mut cur);
    }
    file(w, h, if opaque { 2 } else { 6 }, &raw, deflate)
}

/// PNG 9.4's Paeth predictor.
fn paeth(a: u8, b: u8, c: u8) -> u8 {
    let p = a as i16 + b as i16 - c as i16;
    let (pa, pb, pc) = ((p - a as i16).abs(), (p - b as i16).abs(), (p - c as i16).abs());
    if pa <= pb && pa <= pc {
        a
    } else if pb <= pc {
        b
    } else {
        c
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn checksums_from_their_specs() {
        assert_eq!(crc32(b"IEND"), 0xAE42_6082, "every PNG ends with this CRC");
        assert_eq!(crc32(b"123456789"), 0xCBF4_3926);
        assert_eq!(adler32(b"Wikipedia"), 0x11E6_0398);
    }

    #[test]
    fn a_small_file() {
        let img = crate::draw::Image { width: 2, height: 1, rgba: vec![255, 0, 0, 255, 0, 0, 0, 0] };
        let p = encode(&img);
        assert!(p.starts_with(b"\x89PNG\r\n\x1a\n\0\0\0\x0dIHDR\0\0\0\x02\0\0\0\x01\x08\x06"));
        assert!(p.ends_with(b"\0\0\0\0IEND\xae\x42\x60\x82"));
    }

    /// The rows back from a stored zlib stream, unfiltered (PNG 9.2), to check encode_with by.
    fn rows_of(png: &[u8]) -> (u8, Vec<u8>) {
        let colour = png[25];
        let at = png.windows(4).position(|w| w == b"IDAT").unwrap();
        let len = u32::from_be_bytes(png[at - 4..at].try_into().unwrap()) as usize;
        let z = &png[at + 4..at + 4 + len];
        let mut raw = Vec::new();
        let mut i = 2;
        loop {
            let last = z[i] & 1;
            let n = u16::from_le_bytes([z[i + 1], z[i + 2]]) as usize;
            raw.extend_from_slice(&z[i + 5..i + 5 + n]);
            i += 5 + n;
            if last == 1 {
                break;
            }
        }
        assert_eq!(&z[i..], adler32(&raw).to_be_bytes());
        (colour, raw)
    }

    fn unfilter(raw: &[u8], w: usize, bpp: usize) -> Vec<u8> {
        let stride = w * bpp;
        let mut out: Vec<u8> = Vec::new();
        let mut prev = vec![0u8; stride];
        for line in raw.chunks(stride + 1) {
            let mut cur = line[1..].to_vec();
            for i in 0..stride {
                let a = if i >= bpp { cur[i - bpp] } else { 0 };
                let (b, c) = (prev[i], if i >= bpp { prev[i - bpp] } else { 0 });
                let add = match line[0] {
                    0 => 0,
                    1 => a,
                    2 => b,
                    3 => ((a as u16 + b as u16) / 2) as u8,
                    4 => paeth(a, b, c),
                    f => panic!("filter {f}"),
                };
                cur[i] = cur[i].wrapping_add(add);
            }
            out.extend_from_slice(&cur);
            prev = cur;
        }
        out
    }

    /// encode_with: every filter chosen somewhere and undone gives the pixels back; opaque as RGB,
    /// see-through as RGBA; `encode` stays as it was; an empty picture is a file.
    #[test]
    fn pictures_are_filtered_row_by_row_and_read_back() {
        let (w, h) = (37, 23);
        let mut rgba = Vec::new();
        for y in 0..h {
            for x in 0..w {
                // flat, ramps, a diagonal and noise: rows that want different filters
                let n = ((x * 7919 + y * 104_729) % 251) as u8;
                rgba.extend_from_slice(&[(x * 6) as u8, if y % 3 == 0 { 200 } else { (y * 11) as u8 }, if x == y { 255 } else { n }, 255]);
            }
        }
        let img = crate::draw::Image { width: w, height: h, rgba: rgba.clone() };
        let png = encode_with(&img, &stored);
        let (colour, raw) = rows_of(&png);
        assert_eq!(colour, 2, "opaque: RGB");
        let rgb: Vec<u8> = rgba.chunks(4).flat_map(|p| p[..3].to_vec()).collect();
        assert_eq!(unfilter(&raw, w, 3), rgb);
        let used: std::collections::BTreeSet<u8> = raw.chunks(w * 3 + 1).map(|l| l[0]).collect();
        assert!(used.len() >= 2, "{used:?}");
        let mut see = rgba.clone();
        see[3] = 10;
        let png = encode_with(&crate::draw::Image { width: w, height: h, rgba: see.clone() }, &stored);
        let (colour, raw) = rows_of(&png);
        assert_eq!(colour, 6);
        assert_eq!(unfilter(&raw, w, 4), see);
        assert_eq!(encode(&img), file(w, h, 6, &rgba.chunks(w * 4).flat_map(|r| [&[0u8][..], r].concat()).collect::<Vec<_>>(), &stored), "encode as before");
        let empty = encode_with(&crate::draw::Image { width: 0, height: 0, rgba: Vec::new() }, &stored);
        assert!(empty.ends_with(b"\0\0\0\0IEND\xae\x42\x60\x82"));
    }
}
