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
        let mut fast = Vec::new();
        let bits = build_into(lengths, &mut fast)?;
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

/// The code of `lengths` (0: not in the code), which must be complete: every string of bits begins
/// one code (Brotli refuses any other, 3.5); its tables appended to `out` (the first level at the
/// length `out` had, second levels after it, their places counted from `out`'s front). Its first
/// level's bits.
fn build_into(lengths: &[u8], out: &mut Vec<u32>) -> Result<u32, Error> {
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
    let base = out.len();
    out.resize(base + first, 0);
    let fast = out;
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
                fast[base + k] = VALID | (s as u32) << 8 | l;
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
            fast[base + p] = SUB | off << 4 | b as u32;
        }
    }
    for (s, &l) in lengths.iter().enumerate() {
        let l = l as u32;
        if l <= bits {
            continue;
        }
        let e = fast[base + (rev[s] as usize & (first - 1))];
        let (off, b) = (((e & !SUB) >> 4) as usize, e & 15);
        let mut k = (rev[s] >> bits) as usize;
        while k < 1 << b {
            fast[off + k] = VALID | (s as u32) << 8 | l;
            k += 1 << (l - bits);
        }
    }
    Ok(bits)
}

/// The prefix codes of one kind in a meta-block (Brotli's literal codes, up to 256 of them) in one
/// table: one allocation for them all, and neighbours in memory.
pub(crate) struct HuffGroup {
    table: Vec<u32>,
    /// Each code's first level: where it starts, and its bits.
    codes: Vec<(u32, u32)>,
}

impl HuffGroup {
    pub(crate) fn with_capacity(n: usize) -> HuffGroup {
        HuffGroup { table: Vec::with_capacity(n * 512), codes: Vec::with_capacity(n) }
    }

    /// A code with one symbol: it takes no bits.
    pub(crate) fn push_single(&mut self, sym: u16) {
        self.codes.push((self.table.len() as u32, 0));
        self.table.push(VALID | (sym as u32) << 8);
    }

    /// The code of `lengths`, as [`Huffman::build`].
    pub(crate) fn push(&mut self, lengths: &[u8]) -> Result<(), Error> {
        let start = self.table.len() as u32;
        let bits = build_into(lengths, &mut self.table)?;
        self.codes.push((start, bits));
        Ok(())
    }

    /// `decode` with no check: a code is built only when complete (every string of bits begins a
    /// code), so every entry it can reach holds a symbol.
    #[inline(always)]
    pub(crate) fn decode_known(&self, i: usize, bits: u64) -> (u16, u32) {
        let (start, b) = self.codes[i];
        let mut e = self.table[start as usize + (bits & ((1 << b) - 1)) as usize];
        if e & SUB != 0 {
            let (off, n) = (((e & !SUB) >> 4) as usize, e & 15);
            e = self.table[off + ((bits >> b) & ((1 << n) - 1)) as usize];
        }
        debug_assert!(e & VALID != 0);
        ((e >> 8) as u16, e & 0xff)
    }

    /// (symbol, code length) of code `i` from the next bits, as [`Huffman::decode`].
    #[inline(always)]
    pub(crate) fn decode(&self, i: usize, bits: u64) -> Result<(u16, u32), Error> {
        let (start, b) = self.codes[i];
        let mut e = self.table[start as usize + (bits & ((1 << b) - 1)) as usize];
        if e & SUB != 0 {
            let (off, n) = (((e & !SUB) >> 4) as usize, e & 15);
            e = self.table[off + ((bits >> b) & ((1 << n) - 1)) as usize];
        }
        if e & VALID == 0 {
            return Err(Error::Bad("a code not in its table"));
        }
        Ok(((e >> 8) as u16, e & 0xff))
    }
}
