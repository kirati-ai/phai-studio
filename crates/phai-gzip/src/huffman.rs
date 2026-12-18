//! A canonical prefix code for decoding, as Brotli uses them (RFC 7932 3.2, the same codes as
//! DEFLATE's 3.2.2): up to 15 bits, any alphabet, a code of one symbol read with no bits at all.
//! A table of the first `bits` bits answers most codes at once; longer ones are walked bit by bit.

use super::Error;

const FAST: u32 = 10;
/// The largest alphabet (distances with 120 direct codes and 3 postfix bits: 16 + 120 + 48 << 3).
const MAX_ALPHABET: usize = 1024;
/// A second-level entry: `SUB | offset << 4 | its bits`.
const SUB: u32 = 1 << 30;
const VALID: u32 = 1 << 31;

/// Two levels: the first `bits` (at most `FAST`) bits look up `VALID | symbol << 8 | length`, or
/// for a longer code a second table indexed by the bits after them; one or two loads a symbol.
pub(crate) struct Huffman {
    bits: u32,
    fast: Vec<u32>,
}

impl Huffman {
    /// A code with one symbol: it takes no bits.
    pub(crate) fn single(sym: u16) -> Huffman {
        Huffman { bits: 0, fast: vec![VALID | (sym as u32) << 8] }
    }

    /// The code of `lengths` (0: not in the code), which must be complete: every string of bits
    /// begins one code (Brotli refuses any other, 3.5).
    pub(crate) fn build(lengths: &[u8]) -> Result<Huffman, Error> {
        let mut count = [0u16; 16];
        let mut max = 0;
        for &l in lengths {
            if l > 15 {
                return Err(Error::Bad("a code longer than 15 bits"));
            }
            count[l as usize] += 1;
            max = max.max(l as u32);
        }
        count[0] = 0;
        let mut left: i64 = 1;
        for &c in count.iter().skip(1) {
            left = (left << 1) - c as i64;
            if left < 0 {
                return Err(Error::Bad("an over-subscribed prefix code"));
            }
        }
        if left != 0 {
            return Err(Error::Bad("an incomplete prefix code"));
        }
        let bits = max.min(FAST);
        let first = 1usize << bits;
        let mut fast = vec![0u32; first];
        let mut next = [0u32; 17];
        let mut code = 0u32;
        for l in 1..16 {
            code = (code + count[l - 1] as u32) << 1;
            next[l] = code;
        }
        // on the stack: a meta-block may build hundreds of codes, a small body pays for each
        let mut rev = [0u16; MAX_ALPHABET];
        if lengths.len() > MAX_ALPHABET {
            return Err(Error::Bad("an alphabet larger than Brotli's"));
        }
        let mut sub_bits = [0u8; 1 << FAST];
        for (s, &l) in lengths.iter().enumerate() {
            if l == 0 {
                continue;
            }
            let l = l as u32;
            let r = (next[l as usize] as u16).reverse_bits() >> (16 - l);
            next[l as usize] += 1;
            rev[s] = r;
            if l <= bits {
                let mut k = r as usize;
                while k < first {
                    fast[k] = VALID | (s as u32) << 8 | l;
                    k += 1 << l;
                }
            } else {
                let p = r as usize & (first - 1);
                sub_bits[p] = sub_bits[p].max((l - bits) as u8);
            }
        }
        for (p, &b) in sub_bits[..first].iter().enumerate() {
            if b > 0 {
                let off = fast.len() as u32;
                fast.resize(fast.len() + (1 << b), 0);
                fast[p] = SUB | off << 4 | b as u32;
            }
        }
        for (s, &l) in lengths.iter().enumerate() {
            let l = l as u32;
            if l <= bits {
                continue;
            }
            let e = fast[rev[s] as usize & (first - 1)];
            let (off, b) = (((e & !SUB) >> 4) as usize, e & 15);
            let mut k = (rev[s] >> bits) as usize;
            while k < 1 << b {
                fast[off + k] = VALID | (s as u32) << 8 | l;
                k += 1 << (l - bits);
            }
        }
        Ok(Huffman { bits, fast })
    }

    /// (symbol, code length) from the next bits, the first one lowest; `bits` must hold at least
    /// 15 bits of input (or all that is left).
    #[inline(always)]
    pub(crate) fn decode(&self, bits: u64) -> Result<(u16, u32), Error> {
        let mut e = self.fast[(bits & ((1 << self.bits) - 1)) as usize];
        if e & SUB != 0 {
            let (off, n) = (((e & !SUB) >> 4) as usize, e & 15);
            e = self.fast[off + ((bits >> self.bits) & ((1 << n) - 1)) as usize];
        }
        if e & VALID == 0 {
            return Err(Error::Bad("a code not in its table"));
        }
        Ok(((e >> 8) as u16, e & 0xff))
    }
}
