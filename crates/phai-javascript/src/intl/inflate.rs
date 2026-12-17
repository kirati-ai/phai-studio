//! DEFLATE (RFC 1951) decompression, for the data this engine keeps compressed (collation
//! weights, locale data, the Thai word list): stored, fixed-Huffman and dynamic-Huffman blocks.
//! The data is written by the generators in `tools/` with Python's zlib (raw deflate, wbits -15).
//! Any malformed input ends in `None`, never a panic or an endless loop; the output is bounded
//! by `limit`.

struct Bits<'a> {
    data: &'a [u8],
    pos: usize,
    bit: u32,
    nbits: u32,
}

impl<'a> Bits<'a> {
    fn need(&mut self, n: u32) -> Option<()> {
        while self.nbits < n {
            let b = *self.data.get(self.pos)?;
            self.pos += 1;
            self.bit |= (b as u32) << self.nbits;
            self.nbits += 8;
        }
        Some(())
    }

    fn take(&mut self, n: u32) -> Option<u32> {
        if n == 0 {
            return Some(0);
        }
        self.need(n)?;
        let v = self.bit & ((1u32 << n) - 1);
        self.bit >>= n;
        self.nbits -= n;
        Some(v)
    }
}

/// A canonical Huffman code: counts per length and the symbols in code order.
struct Huffman {
    counts: [u16; 16],
    symbols: Vec<u16>,
}

impl Huffman {
    fn new(lengths: &[u8]) -> Option<Huffman> {
        let mut counts = [0u16; 16];
        for &l in lengths {
            counts[l as usize] += 1;
        }
        counts[0] = 0;
        let mut offs = [0u16; 16];
        for i in 1..16 {
            offs[i] = offs[i - 1] + counts[i - 1];
        }
        let mut symbols = vec![0u16; lengths.len()];
        for (s, &l) in lengths.iter().enumerate() {
            if l != 0 {
                symbols[offs[l as usize] as usize] = s as u16;
                offs[l as usize] += 1;
            }
        }
        Some(Huffman { counts, symbols })
    }

    fn decode(&self, b: &mut Bits) -> Option<u16> {
        let (mut code, mut first, mut index) = (0i32, 0i32, 0i32);
        for len in 1..16 {
            code |= b.take(1)? as i32;
            let count = self.counts[len] as i32;
            if code - count < first {
                return self.symbols.get((index + (code - first)) as usize).copied();
            }
            index += count;
            first += count;
            first <<= 1;
            code <<= 1;
        }
        None
    }
}

const LEN_BASE: [u16; 29] =
    [3, 4, 5, 6, 7, 8, 9, 10, 11, 13, 15, 17, 19, 23, 27, 31, 35, 43, 51, 59, 67, 83, 99, 115, 131, 163, 195, 227, 258];
const LEN_EXTRA: [u8; 29] = [0, 0, 0, 0, 0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 4, 4, 4, 4, 5, 5, 5, 5, 0];
const DIST_BASE: [u16; 30] = [
    1, 2, 3, 4, 5, 7, 9, 13, 17, 25, 33, 49, 65, 97, 129, 193, 257, 385, 513, 769, 1025, 1537, 2049, 3073, 4097, 6145,
    8193, 12289, 16385, 24577,
];
const DIST_EXTRA: [u8; 30] = [0, 0, 0, 0, 1, 1, 2, 2, 3, 3, 4, 4, 5, 5, 6, 6, 7, 7, 8, 8, 9, 9, 10, 10, 11, 11, 12, 12, 13, 13];

/// Inflates raw DEFLATE data; `None` if it is malformed or would pass `limit` bytes.
pub fn inflate(data: &[u8], limit: usize) -> Option<Vec<u8>> {
    let mut out = Vec::with_capacity(data.len() * 4);
    let mut b = Bits { data, pos: 0, bit: 0, nbits: 0 };
    loop {
        let last = b.take(1)?;
        match b.take(2)? {
            0 => {
                b.bit = 0;
                b.nbits = 0;
                let p = b.pos;
                let len = u16::from_le_bytes([*data.get(p)?, *data.get(p + 1)?]) as usize;
                let nlen = u16::from_le_bytes([*data.get(p + 2)?, *data.get(p + 3)?]) as usize;
                if len != (!nlen & 0xFFFF) || out.len() + len > limit {
                    return None;
                }
                out.extend_from_slice(data.get(p + 4..p + 4 + len)?);
                b.pos = p + 4 + len;
            }
            1 => {
                let mut l = [0u8; 288];
                l[..144].fill(8);
                l[144..256].fill(9);
                l[256..280].fill(7);
                l[280..].fill(8);
                let lit = Huffman::new(&l)?;
                let dist = Huffman::new(&[5u8; 30])?;
                block(&mut b, &mut out, &lit, &dist, limit)?;
            }
            2 => {
                let hlit = b.take(5)? as usize + 257;
                let hdist = b.take(5)? as usize + 1;
                let hclen = b.take(4)? as usize + 4;
                const ORDER: [usize; 19] = [16, 17, 18, 0, 8, 7, 9, 6, 10, 5, 11, 4, 12, 3, 13, 2, 14, 1, 15];
                let mut cl = [0u8; 19];
                for &i in ORDER.iter().take(hclen) {
                    cl[i] = b.take(3)? as u8;
                }
                let clh = Huffman::new(&cl)?;
                let mut lens = vec![0u8; hlit + hdist];
                let mut i = 0;
                while i < hlit + hdist {
                    let sym = clh.decode(&mut b)?;
                    let (val, rep) = match sym {
                        0..=15 => (sym as u8, 1),
                        16 => (*lens.get(i.checked_sub(1)?)?, 3 + b.take(2)? as usize),
                        17 => (0, 3 + b.take(3)? as usize),
                        18 => (0, 11 + b.take(7)? as usize),
                        _ => return None,
                    };
                    if i + rep > lens.len() {
                        return None;
                    }
                    lens[i..i + rep].fill(val);
                    i += rep;
                }
                let lit = Huffman::new(&lens[..hlit])?;
                let dist = Huffman::new(&lens[hlit..])?;
                block(&mut b, &mut out, &lit, &dist, limit)?;
            }
            _ => return None,
        }
        if last == 1 {
            return Some(out);
        }
    }
}

fn block(b: &mut Bits, out: &mut Vec<u8>, lit: &Huffman, dist: &Huffman, limit: usize) -> Option<()> {
    loop {
        let sym = lit.decode(b)? as usize;
        if sym < 256 {
            if out.len() >= limit {
                return None;
            }
            out.push(sym as u8);
        } else if sym == 256 {
            return Some(());
        } else {
            let i = sym - 257;
            let len = *LEN_BASE.get(i)? as usize + b.take(*LEN_EXTRA.get(i)? as u32)? as usize;
            let d = dist.decode(b)? as usize;
            let dd = *DIST_BASE.get(d)? as usize + b.take(*DIST_EXTRA.get(d)? as u32)? as usize;
            if dd > out.len() || out.len() + len > limit {
                return None;
            }
            let start = out.len() - dd;
            for k in 0..len {
                let c = out[start + k];
                out.push(c);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::inflate;

    #[test]
    fn fixed_and_stored_and_garbage() {
        // zlib.compress(b"hello hello hello", wbits=-15) (fixed Huffman)
        let z = [0xcb, 0x48, 0xcd, 0xc9, 0xc9, 0x57, 0xc8, 0x40, 0x90, 0x00];
        assert_eq!(inflate(&z, 100).unwrap(), b"hello hello hello");
        // A stored block.
        let s = [0x01, 0x03, 0x00, 0xfc, 0xff, b'a', b'b', b'c'];
        assert_eq!(inflate(&s, 100).unwrap(), b"abc");
        assert_eq!(inflate(&z, 5), None);
        for n in 0..z.len() {
            let _ = inflate(&z[..n], 100);
        }
        let _ = inflate(&[0xff; 64], 1 << 20);
        let _ = inflate(&[0x05, 0xff, 0xff, 0xff, 0xff, 0xff], 1 << 20);
    }
}
