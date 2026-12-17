//! Exact decimals for ECMA-402's number formatting (15.5): the mathematical value of a Number
//! (expanded exactly: `builtins::number_format::exact_digits`), of a BigInt or of a decimal
//! string (Intl.NumberFormat v3 formats "1234567891234567891" as written), and the rounding of
//! ToRawFixed (15.5.8) and ToRawPrecision (15.5.7) with every rounding mode and increment.
//! Digits are vectors; a value of 10^±400 is a few hundred digits, never more (a string value
//! longer than [`MAX_DIGITS`] is rounded to that many first).

pub const MAX_DIGITS: usize = 1100;

/// ±digits × 10^e; `digits` without leading or trailing zeros, empty for zero.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dec {
    pub neg: bool,
    pub digits: Vec<u8>,
    pub e: i64,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Ceil,
    Floor,
    Expand,
    Trunc,
    HalfCeil,
    HalfFloor,
    HalfExpand,
    HalfTrunc,
    HalfEven,
}

impl Mode {
    pub fn parse(s: &str) -> Option<Mode> {
        Some(match s {
            "ceil" => Mode::Ceil,
            "floor" => Mode::Floor,
            "expand" => Mode::Expand,
            "trunc" => Mode::Trunc,
            "halfCeil" => Mode::HalfCeil,
            "halfFloor" => Mode::HalfFloor,
            "halfExpand" => Mode::HalfExpand,
            "halfTrunc" => Mode::HalfTrunc,
            "halfEven" => Mode::HalfEven,
            _ => return None,
        })
    }
}

/// GetUnsignedRoundingMode (15.5.17): what to do with the magnitude.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Unsigned {
    Infinity,
    Zero,
    HalfInfinity,
    HalfZero,
    HalfEven,
}

fn unsigned(mode: Mode, neg: bool) -> Unsigned {
    use Unsigned::*;
    match (mode, neg) {
        (Mode::Ceil, false) | (Mode::Floor, true) | (Mode::Expand, _) => Infinity,
        (Mode::Ceil, true) | (Mode::Floor, false) | (Mode::Trunc, _) => Zero,
        (Mode::HalfCeil, false) | (Mode::HalfFloor, true) | (Mode::HalfExpand, _) => HalfInfinity,
        (Mode::HalfCeil, true) | (Mode::HalfFloor, false) | (Mode::HalfTrunc, _) => HalfZero,
        (Mode::HalfEven, _) => HalfEven,
    }
}

impl Dec {
    pub fn zero(neg: bool) -> Dec {
        Dec { neg, digits: Vec::new(), e: 0 }
    }

    pub fn is_zero(&self) -> bool {
        self.digits.is_empty()
    }

    fn normalize(mut self) -> Dec {
        let lead = self.digits.iter().take_while(|&&d| d == 0).count();
        self.digits.drain(..lead);
        while self.digits.last() == Some(&0) {
            self.digits.pop();
            self.e += 1;
        }
        if self.digits.is_empty() {
            self.e = 0;
        }
        self
    }

    pub fn from_f64(x: f64) -> Dec {
        if x == 0.0 {
            return Dec::zero(x.is_sign_negative());
        }
        let (digits, e) = crate::builtins::number_format::exact_digits(x.abs());
        Dec { neg: x < 0.0, digits, e: e as i64 }.normalize()
    }

    /// From decimal integer text (a BigInt's digits), with its sign.
    pub fn from_integer_text(neg: bool, text: &str) -> Dec {
        Dec { neg, digits: text.bytes().filter(|b| b.is_ascii_digit()).map(|b| b - b'0').collect(), e: 0 }.normalize()
    }

    /// A StrDecimalLiteral read exactly (no rounding to a double): `None` if it is not one.
    /// Infinity is not a Dec (the caller reads it).
    pub fn parse(s: &str) -> Option<Dec> {
        let b = s.as_bytes();
        let mut i = 0;
        let mut neg = false;
        if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
            neg = b[i] == b'-';
            i += 1;
        }
        let mut digits = Vec::new();
        let mut e: i64 = 0;
        let mut any = false;
        while i < b.len() && b[i].is_ascii_digit() {
            digits.push(b[i] - b'0');
            any = true;
            i += 1;
        }
        if i < b.len() && b[i] == b'.' {
            i += 1;
            while i < b.len() && b[i].is_ascii_digit() {
                digits.push(b[i] - b'0');
                e -= 1;
                any = true;
                i += 1;
            }
        }
        if !any {
            return None;
        }
        if i < b.len() && (b[i] == b'e' || b[i] == b'E') {
            i += 1;
            let mut eneg = false;
            if i < b.len() && (b[i] == b'+' || b[i] == b'-') {
                eneg = b[i] == b'-';
                i += 1;
            }
            let start = i;
            let mut x: i64 = 0;
            while i < b.len() && b[i].is_ascii_digit() {
                x = (x * 10 + (b[i] - b'0') as i64).min(1 << 40);
                i += 1;
            }
            if start == i {
                return None;
            }
            e += if eneg { -x } else { x };
        }
        if i != b.len() {
            return None;
        }
        let mut d = Dec { neg, digits, e }.normalize();
        if d.digits.len() > MAX_DIGITS {
            let cut = d.digits.len() - MAX_DIGITS;
            d = d.round_at(d.e + cut as i64, 1, Mode::HalfEven);
        }
        Some(d)
    }

    /// floor(log10(|x|)); 0 for zero.
    pub fn magnitude(&self) -> i64 {
        if self.is_zero() {
            0
        } else {
            self.digits.len() as i64 + self.e - 1
        }
    }

    /// x × 10^k.
    pub fn scale(&self, k: i64) -> Dec {
        let mut d = self.clone();
        if !d.is_zero() {
            d.e += k;
        }
        d
    }

    /// Whether the value is an integer.
    pub fn is_integer(&self) -> bool {
        self.e >= 0 || self.is_zero()
    }

    /// x rounded to a multiple of inc × 10^m (inc ≥ 1, small) by the mode.
    pub fn round_at(&self, m: i64, inc: u32, mode: Mode) -> Dec {
        if self.is_zero() {
            return self.clone();
        }
        let um = unsigned(mode, self.neg);
        // n = the digits above 10^m (as an integer), and whether anything is below.
        let len = self.digits.len() as i64;
        let above = (len + self.e - m).max(0); // how many digits are at or above 10^m
        let (n_digits, below): (Vec<u8>, &[u8]) = if self.e >= m {
            let mut v = self.digits.clone();
            v.extend(std::iter::repeat_n(0u8, (self.e - m) as usize));
            (v, &[])
        } else if above > 0 {
            (self.digits[..above as usize].to_vec(), &self.digits[above as usize..])
        } else {
            (Vec::new(), &self.digits[..])
        };
        // The part below 10^m as a fraction of 10^m: its digits are `below`, with
        // (m - (len + e)) leading zeros when the whole number is below 10^m.
        let lead_zeros = if above > 0 { 0 } else { m - (len + self.e) };
        let frac_zero = below.is_empty();
        let inc = inc.max(1) as u64;
        let rem = mod_small(&n_digits, inc);
        if rem == 0 && frac_zero {
            return Dec { neg: self.neg, digits: n_digits, e: m }.normalize();
        }
        let lower = sub_small(&n_digits, rem);
        // Compare (rem + frac) with inc / 2.
        let frac_half = if lead_zeros > 0 { std::cmp::Ordering::Less } else { cmp_half(below) };
        let a = if frac_half != std::cmp::Ordering::Less { 1 } else { 0 };
        let k = 2 * rem + a;
        let half = match k.cmp(&inc) {
            std::cmp::Ordering::Less => std::cmp::Ordering::Less,
            std::cmp::Ordering::Greater => std::cmp::Ordering::Greater,
            std::cmp::Ordering::Equal => {
                if frac_half == std::cmp::Ordering::Equal || (frac_zero && a == 0) {
                    std::cmp::Ordering::Equal
                } else {
                    std::cmp::Ordering::Greater
                }
            }
        };
        let up = match um {
            Unsigned::Infinity => true,
            Unsigned::Zero => false,
            Unsigned::HalfInfinity => half != std::cmp::Ordering::Less,
            Unsigned::HalfZero => half == std::cmp::Ordering::Greater,
            Unsigned::HalfEven => match half {
                std::cmp::Ordering::Less => false,
                std::cmp::Ordering::Greater => true,
                // To the even multiple of the increment.
                std::cmp::Ordering::Equal => mod_small(&lower, 2 * inc) != 0,
            },
        };
        let r = if up { add_small(&lower, inc) } else { lower };
        Dec { neg: self.neg, digits: r, e: m }.normalize()
    }

    /// The digits of |x| as "int.frac" text with exactly `frac` fraction digits (x is a
    /// multiple of 10^-frac).
    pub fn fixed_text(&self, frac: i64) -> String {
        let mut s = String::new();
        let mag = self.magnitude();
        let top = if self.is_zero() { 0 } else { mag.max(0) };
        for p in (-frac..=top).rev() {
            if p == -1 {
                s.push('.');
            }
            s.push((b'0' + self.digit_at(p)) as char);
        }
        s
    }

    /// The digit at 10^p.
    pub fn digit_at(&self, p: i64) -> u8 {
        let i = self.digits.len() as i64 - 1 - (p - self.e);
        if i < 0 || i >= self.digits.len() as i64 {
            0
        } else {
            self.digits[i as usize]
        }
    }

    pub fn to_f64(&self) -> f64 {
        let s = format!("{}{}e{}", if self.neg { "-" } else { "" }, self.digits.iter().map(|d| (b'0' + d) as char).collect::<String>(), self.e);
        if self.is_zero() {
            return if self.neg { -0.0 } else { 0.0 };
        }
        s.parse().unwrap_or(f64::NAN)
    }

    /// Compare magnitudes.
    pub fn cmp_abs(&self, o: &Dec) -> std::cmp::Ordering {
        use std::cmp::Ordering::*;
        match (self.is_zero(), o.is_zero()) {
            (true, true) => return Equal,
            (true, false) => return Less,
            (false, true) => return Greater,
            _ => {}
        }
        let c = self.magnitude().cmp(&o.magnitude());
        if c != Equal {
            return c;
        }
        let top = self.magnitude();
        let low = self.e.min(o.e);
        for p in (low..=top).rev() {
            let c = self.digit_at(p).cmp(&o.digit_at(p));
            if c != Equal {
                return c;
            }
        }
        Equal
    }

    /// Signed comparison.
    pub fn cmp(&self, o: &Dec) -> std::cmp::Ordering {
        use std::cmp::Ordering::*;
        let sz = self.is_zero() && o.is_zero();
        if sz {
            return Equal;
        }
        let (a, b) = (self.neg && !self.is_zero(), o.neg && !o.is_zero());
        match (a, b) {
            (false, true) => Greater,
            (true, false) => Less,
            (false, false) => self.cmp_abs(o),
            (true, true) => o.cmp_abs(self),
        }
    }
}

fn mod_small(d: &[u8], m: u64) -> u64 {
    let mut r = 0u64;
    for &x in d {
        r = (r * 10 + x as u64) % m;
    }
    r
}

fn sub_small(d: &[u8], s: u64) -> Vec<u8> {
    let mut v = d.to_vec();
    let mut borrow = s;
    let mut i = v.len();
    while borrow > 0 && i > 0 {
        i -= 1;
        let cur = v[i] as i64 - (borrow % 10) as i64;
        borrow /= 10;
        if cur < 0 {
            v[i] = (cur + 10) as u8;
            borrow += 1;
        } else {
            v[i] = cur as u8;
        }
    }
    v
}

fn add_small(d: &[u8], s: u64) -> Vec<u8> {
    let mut v = d.to_vec();
    let mut carry = s;
    let mut i = v.len();
    while carry > 0 {
        if i == 0 {
            v.insert(0, (carry % 10) as u8);
            carry /= 10;
            continue;
        }
        i -= 1;
        let cur = v[i] as u64 + carry % 10;
        carry /= 10;
        v[i] = (cur % 10) as u8;
        carry += cur / 10;
    }
    v
}

/// How a fraction 0.d1d2... compares with one half.
fn cmp_half(d: &[u8]) -> std::cmp::Ordering {
    use std::cmp::Ordering::*;
    match d.first() {
        None => Less,
        Some(&x) if x < 5 => Less,
        Some(&x) if x > 5 => Greater,
        _ => {
            if d[1..].iter().any(|&x| x != 0) {
                Greater
            } else {
                Equal
            }
        }
    }
}

/// The result of ToRawFixed / ToRawPrecision.
#[derive(Clone, Debug)]
pub struct Raw {
    pub text: String,
    pub rounded: Dec,
    pub int_digits: i64,
    pub rounding_magnitude: i64,
}

/// ToRawPrecision (15.5.7) of |x| (the sign of `x` picks the rounding direction).
pub fn to_raw_precision(x: &Dec, min_p: i64, max_p: i64, mode: Mode) -> Raw {
    let p = max_p;
    let (mut m, e, rounded) = if x.is_zero() {
        ("0".repeat(p as usize), 0i64, Dec::zero(x.neg))
    } else {
        let mag = x.magnitude();
        let r = x.round_at(mag - p + 1, 1, mode);
        let e = r.magnitude();
        let digits: String = (0..p).map(|i| (b'0' + r.digit_at(e - i)) as char).collect();
        (digits, e, r)
    };
    let int;
    if e >= p - 1 {
        m.push_str(&"0".repeat((e - p + 1) as usize));
        int = e + 1;
    } else if e >= 0 {
        let (a, b) = m.split_at((e + 1) as usize);
        m = format!("{a}.{b}");
        int = e + 1;
    } else {
        m = format!("0.{}{}", "0".repeat((-(e + 1)) as usize), m);
        int = 1;
    }
    if m.contains('.') && max_p > min_p {
        let mut cut = max_p - min_p;
        while cut > 0 && m.ends_with('0') {
            m.pop();
            cut -= 1;
        }
        if m.ends_with('.') {
            m.pop();
        }
    }
    Raw { text: m, rounded, int_digits: int, rounding_magnitude: e - p + 1 }
}

/// ToRawFixed (15.5.8).
pub fn to_raw_fixed(x: &Dec, min_f: i64, max_f: i64, inc: u32, mode: Mode) -> Raw {
    let f = max_f;
    let r = x.round_at(-f, inc, mode);
    let mut m = r.fixed_text(f);
    let int = match m.find('.') {
        Some(i) => i as i64,
        None => m.len() as i64,
    };
    let mut cut = max_f - min_f;
    while cut > 0 && m.ends_with('0') && m.contains('.') {
        m.pop();
        cut -= 1;
    }
    if m.ends_with('.') {
        m.pop();
    }
    let rounded = if r.is_zero() { Dec::zero(x.neg) } else { r };
    Raw { text: m, rounded, int_digits: int, rounding_magnitude: -f }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fx(x: f64, min: i64, max: i64, inc: u32, mode: Mode) -> String {
        to_raw_fixed(&Dec::from_f64(x), min, max, inc, mode).text
    }

    #[test]
    fn fixed_and_precision() {
        assert_eq!(fx(1.005, 2, 2, 1, Mode::HalfExpand), "1.00");
        assert_eq!(fx(1.5, 0, 0, 1, Mode::HalfEven), "2");
        assert_eq!(fx(2.5, 0, 0, 1, Mode::HalfEven), "2");
        assert_eq!(fx(-1.5, 0, 0, 1, Mode::HalfCeil), "1");
        assert_eq!(fx(1.23, 0, 1, 5, Mode::HalfExpand), "1");
        assert_eq!(fx(1.26, 1, 1, 5, Mode::HalfExpand), "1.5");
        assert_eq!(fx(1.24, 1, 1, 5, Mode::HalfExpand), "1.0");
        assert_eq!(fx(1.75, 1, 1, 5, Mode::HalfEven), "2.0");
        assert_eq!(fx(1.25, 1, 1, 5, Mode::HalfEven), "1.0");
        assert_eq!(fx(1.25, 2, 2, 25, Mode::Trunc), "1.25");
        assert_eq!(fx(0.0, 0, 3, 1, Mode::HalfExpand), "0");
        assert_eq!(fx(123.456, 0, 3, 1, Mode::HalfExpand), "123.456");
        assert_eq!(fx(999.99, 0, 0, 1, Mode::HalfExpand), "1000");
        assert_eq!(fx(0.0001, 0, 3, 1, Mode::Ceil), "0.001");
        assert_eq!(fx(1.1, 2, 3, 1, Mode::HalfExpand), "1.10");
        let p = |x: f64, a, b, m| to_raw_precision(&Dec::from_f64(x), a, b, m).text;
        assert_eq!(p(123.456, 1, 2, Mode::HalfExpand), "120");
        assert_eq!(p(9.99, 1, 2, Mode::HalfExpand), "10");
        assert_eq!(p(0.00012345, 1, 3, Mode::HalfExpand), "0.000123");
        assert_eq!(p(1.0, 3, 3, Mode::HalfExpand), "1.00");
        assert_eq!(p(0.0, 2, 2, Mode::HalfExpand), "0.0");
        let d = Dec::parse("1234567891234567891").unwrap();
        assert_eq!(to_raw_fixed(&d, 0, 0, 1, Mode::HalfExpand).text, "1234567891234567891");
        let d = Dec::parse("-1e-3").unwrap();
        assert!(d.neg && d.magnitude() == -3);
    }
}
