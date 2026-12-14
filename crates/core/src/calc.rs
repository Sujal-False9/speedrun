//! Port of `src/lib/calc.ts`: a small recursive-descent calculator (no `eval`).

use crate::is_js_space;

/// Deeper nesting than this is rejected. JS gets the same answer (`null`) from a caught stack overflow.
const MAX_DEPTH: u32 = 1000;

/// Evaluates `raw` like the Electron launcher's calculator row.
///
/// Returns `None` when the text is not a calculation: no digit, no operator (a single leading `-` does
/// not count), characters outside `0-9 . + - * / ^ % ( )` (after mapping `x`/`×` to `*` and `÷` to `/`),
/// a syntax error, or a non-finite result.
pub fn calculate(raw: &str) -> Option<f64> {
    let src: String = raw
        .chars()
        .filter(|&c| !is_js_space(c))
        .map(|c| match c {
            'x' | '×' => '*',
            '÷' => '/',
            c => c,
        })
        .collect();
    if src.is_empty() || !src.chars().all(|c| c.is_ascii_digit() || ".+-*/^%()".contains(c)) {
        return None;
    }
    // Everything is ASCII from here on.
    let bytes = src.as_bytes();
    if !bytes.iter().any(u8::is_ascii_digit) {
        return None;
    }
    let rest = if bytes[0] == b'-' { &bytes[1..] } else { bytes };
    if !rest.iter().any(|b| b"+-*/^%".contains(b)) {
        return None;
    }

    let mut p = Parser { s: bytes, i: 0, depth: 0 };
    let v = p.expr()?;
    if p.i != bytes.len() || !v.is_finite() {
        return None;
    }
    Some(v)
}

struct Parser<'a> {
    s: &'a [u8],
    i: usize,
    depth: u32,
}

impl Parser<'_> {
    fn peek(&self) -> Option<u8> {
        self.s.get(self.i).copied()
    }

    fn enter(&mut self) -> Option<()> {
        self.depth += 1;
        (self.depth <= MAX_DEPTH).then_some(())
    }

    fn expr(&mut self) -> Option<f64> {
        let mut v = self.term()?;
        while let Some(op @ (b'+' | b'-')) = self.peek() {
            self.i += 1;
            let r = self.term()?;
            v = if op == b'+' { v + r } else { v - r };
        }
        Some(v)
    }

    fn term(&mut self) -> Option<f64> {
        let mut v = self.power()?;
        while let Some(op @ (b'*' | b'/' | b'%')) = self.peek() {
            self.i += 1;
            let r = self.power()?;
            v = match op {
                b'*' => v * r,
                b'/' => v / r,
                // JS `%` is fmod, same as Rust's float `%`.
                _ => v % r,
            };
        }
        Some(v)
    }

    /// Right associative: `2^3^2 = 2^9`.
    fn power(&mut self) -> Option<f64> {
        self.enter()?;
        let base = self.unary()?;
        let out = if self.peek() == Some(b'^') {
            self.i += 1;
            let exp = self.power()?;
            js_pow(base, exp)
        } else {
            base
        };
        self.depth -= 1;
        Some(out)
    }

    fn unary(&mut self) -> Option<f64> {
        self.enter()?;
        let v = match self.peek() {
            Some(b'-') => {
                self.i += 1;
                -self.unary()?
            }
            Some(b'+') => {
                self.i += 1;
                self.unary()?
            }
            _ => self.primary()?,
        };
        self.depth -= 1;
        Some(v)
    }

    fn primary(&mut self) -> Option<f64> {
        if self.peek() == Some(b'(') {
            self.i += 1;
            self.enter()?;
            let v = self.expr()?;
            self.depth -= 1;
            if self.peek() != Some(b')') {
                return None;
            }
            self.i += 1;
            return Some(v);
        }
        // JS: /^\d*\.?\d+/ on the rest of the input.
        let start = self.i;
        let mut j = start;
        while self.s.get(j).is_some_and(u8::is_ascii_digit) {
            j += 1;
        }
        let int_end = j;
        let end = if self.s.get(j) == Some(&b'.') && self.s.get(j + 1).is_some_and(u8::is_ascii_digit) {
            j += 1;
            while self.s.get(j).is_some_and(u8::is_ascii_digit) {
                j += 1;
            }
            j
        } else if int_end > start {
            int_end
        } else {
            return None;
        };
        self.i = end;
        std::str::from_utf8(&self.s[start..end]).ok()?.parse::<f64>().ok()
    }
}

/// `Math.pow`: like `powf` except `pow(±1, ±Infinity)` is NaN in JS.
fn js_pow(base: f64, exp: f64) -> f64 {
    if exp.is_infinite() && base.abs() == 1.0 {
        return f64::NAN;
    }
    base.powf(exp)
}

/// Decimal digits of a non-negative finite number: `d0.d1d2… × 10^exp`, digits without trailing zeros.
struct Decimal {
    digits: Vec<u8>,
    exp: i32,
}

impl Decimal {
    /// Exact-ish expansion of `v` (`v` finite, `>= 0`), 31 significant digits.
    fn exact(v: f64) -> Decimal {
        Self::parse_sci(&format!("{v:.30e}"))
    }

    fn parse_sci(s: &str) -> Decimal {
        let (mant, exp) = s.split_once('e').unwrap_or((s, "0"));
        let digits: Vec<u8> = mant.bytes().filter(u8::is_ascii_digit).map(|b| b - b'0').collect();
        Decimal { digits, exp: exp.parse().unwrap_or(0) }
    }

    /// Keep `keep` significant digits, rounding half up (away from zero). `keep` may be 0 or negative:
    /// the result is then zero or one unit at the next place.
    fn round_to(&mut self, keep: i32) {
        // A leading zero gives room for a carry.
        self.digits.insert(0, 0);
        self.exp += 1;
        let keep = keep + 1;
        if keep < 0 {
            self.digits.clear();
            return;
        }
        let keep = keep as usize;
        if self.digits.len() > keep {
            let up = self.digits[keep] >= 5;
            self.digits.truncate(keep);
            if up {
                let mut k = keep;
                loop {
                    if k == 0 {
                        break;
                    }
                    k -= 1;
                    if self.digits[k] == 9 {
                        self.digits[k] = 0;
                    } else {
                        self.digits[k] += 1;
                        break;
                    }
                }
            }
        }
        while self.digits.first() == Some(&0) {
            self.digits.remove(0);
            self.exp -= 1;
        }
        while self.digits.last() == Some(&0) {
            self.digits.pop();
        }
    }

    fn is_zero(&self) -> bool {
        self.digits.is_empty()
    }

    /// `(integer digits, fraction digits)` as ASCII, no grouping, fraction without trailing zeros.
    fn split(&self) -> (String, String) {
        if self.is_zero() {
            return ("0".into(), String::new());
        }
        let ch = |d: u8| char::from(b'0' + d);
        if self.exp >= 0 {
            let n = self.exp as usize + 1;
            let mut int = String::new();
            for i in 0..n {
                int.push(self.digits.get(i).map_or('0', |&d| ch(d)));
            }
            let frac: String = self.digits.iter().skip(n).map(|&d| ch(d)).collect();
            (int, frac)
        } else {
            let mut frac = "0".repeat((-self.exp - 1) as usize);
            frac.extend(self.digits.iter().map(|&d| ch(d)));
            ("0".into(), frac)
        }
    }
}

/// Port of `formatNumber`: `Number(v.toPrecision(12)).toLocaleString('en-US', { maximumFractionDigits: 10 })`.
///
/// Rounds to 12 significant digits, then to at most 10 decimals (half away from zero), groups the
/// integer part with commas and drops trailing zeros. A negative number that only rounds to zero
/// prints as `-0` (as ICU does), but a plain negative zero prints `0` (`toPrecision` drops its sign).
/// NaN prints `NaN`, infinities `∞` / `-∞`.
pub fn format_number(v: f64) -> String {
    if v.is_nan() {
        return "NaN".into();
    }
    // `(-0).toPrecision(12)` is "0.00000000000", so JS prints "0" for negative zero. A negative number
    // that only rounds to zero later (-1e-12) keeps its sign: "-0".
    let sign = if v.is_sign_negative() && v != 0.0 { "-" } else { "" };
    if v.is_infinite() {
        return format!("{sign}∞");
    }
    let mut d = Decimal::exact(v.abs());
    if d.digits.iter().all(|&x| x == 0) {
        d.digits.clear();
    } else {
        d.round_to(12);
    }
    // `Number(...)` followed by ICU's shortest-digits view of that double gives back the 12-digit decimal.
    if !d.is_zero() {
        d.round_to(d.exp + 10 + 1);
    }
    let (int, frac) = d.split();
    let mut out = String::from(sign);
    let n = int.len();
    for (i, c) in int.chars().enumerate() {
        if i > 0 && (n - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if !frac.is_empty() {
        out.push('.');
        out.push_str(&frac);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn calc(s: &str) -> Option<f64> {
        calculate(s)
    }

    fn close(a: Option<f64>, b: f64) {
        let a = a.unwrap_or(f64::NAN);
        assert!((a - b).abs() < 1e-9, "{a} != {b}");
    }

    #[test]
    fn basic_arithmetic() {
        assert_eq!(calc("1+2"), Some(3.0));
        assert_eq!(calc("2*3+4"), Some(10.0));
        assert_eq!(calc("2+3*4"), Some(14.0));
        assert_eq!(calc("10/4"), Some(2.5));
        assert_eq!(calc("10-2-3"), Some(5.0));
        assert_eq!(calc("100/10/5"), Some(2.0));
    }

    #[test]
    fn whitespace_and_symbols() {
        assert_eq!(calc(" 2 * 3 "), Some(6.0));
        assert_eq!(calc("2x3"), Some(6.0));
        assert_eq!(calc("2×3"), Some(6.0));
        assert_eq!(calc("8÷2"), Some(4.0));
        assert_eq!(calc("2 X 3"), None, "uppercase X is not a multiplication sign");
    }

    #[test]
    fn parentheses_and_unary() {
        assert_eq!(calc("(1+2)*3"), Some(9.0));
        assert_eq!(calc("-(1+2)"), Some(-3.0));
        assert_eq!(calc("-3+5"), Some(2.0));
        assert_eq!(calc("2*-3"), Some(-6.0));
        assert_eq!(calc("2--3"), Some(5.0));
        assert_eq!(calc("2++3"), Some(5.0));
        assert_eq!(calc("--3+1"), Some(4.0));
    }

    #[test]
    fn power_is_right_associative_and_a_leading_minus_belongs_to_the_base() {
        assert_eq!(calc("2^3"), Some(8.0));
        assert_eq!(calc("2^3^2"), Some(512.0));
        // unary() sits below power(): -2^2 parses as (-2)^2 in the TS port
        assert_eq!(calc("-2^2"), Some(4.0));
        assert_eq!(calc("2^-1"), Some(0.5));
        assert_eq!(calc("2*3^2"), Some(18.0));
    }

    #[test]
    fn modulo() {
        assert_eq!(calc("10%3"), Some(1.0));
        assert_eq!(calc("-10%3"), Some(-1.0));
        assert_eq!(calc("5.5%2"), Some(1.5));
    }

    #[test]
    fn decimals() {
        close(calc("0.1+0.2"), 0.30000000000000004);
        assert_eq!(calc(".5+.5"), Some(1.0));
        assert_eq!(calc("1.5*2"), Some(3.0));
        // "5." is not a number token in the TS grammar
        assert_eq!(calc("5.+3"), None);
        assert_eq!(calc("1.2.3+1"), None);
    }

    #[test]
    fn not_a_calculation() {
        assert_eq!(calc(""), None);
        assert_eq!(calc("   "), None);
        assert_eq!(calc("42"), None, "no operator");
        assert_eq!(calc("-42"), None, "leading minus is not an operator");
        assert_eq!(calc("(42)"), None);
        assert_eq!(calc("hello"), None);
        assert_eq!(calc("2+a"), None);
        assert_eq!(calc("+"), None);
        assert_eq!(calc("+-"), None);
        assert_eq!(calc("2+"), None);
        assert_eq!(calc("*3"), None);
        assert_eq!(calc("(2+3"), None);
        assert_eq!(calc("2+3)"), None);
        assert_eq!(calc("()+1"), None);
        assert_eq!(calc("1e3+1"), None);
        assert_eq!(calc("٣+٤"), None, "only ASCII digits");
    }

    #[test]
    fn leading_minus_alone_does_not_count_but_a_second_operator_does() {
        assert_eq!(calc("-4+4"), Some(0.0));
        assert_eq!(calc("--4"), Some(4.0));
        assert_eq!(calc("-(4)"), None);
    }

    #[test]
    fn non_finite_results_are_rejected() {
        assert_eq!(calc("1/0"), None);
        assert_eq!(calc("0/0"), None);
        assert_eq!(calc("5%0"), None);
        assert_eq!(calc("9^9^9^9"), None);
        assert_eq!(calc("1^(9^9^9^9)"), None, "Math.pow(1, Infinity) is NaN in JS");
    }

    #[test]
    fn deep_nesting_does_not_overflow_the_stack() {
        let s = format!("{}1+1{}", "(".repeat(5000), ")".repeat(5000));
        assert_eq!(calc(&s), None);
        let s = format!("{}1", "-".repeat(5000));
        assert_eq!(calc(&format!("{s}+1")), None);
        let ok = format!("{}1+1{}", "(".repeat(50), ")".repeat(50));
        assert_eq!(calc(&ok), Some(2.0));
    }

    #[test]
    fn format_number_matches_to_locale_string() {
        assert_eq!(format_number(0.0), "0");
        assert_eq!(format_number(3.0), "3");
        assert_eq!(format_number(1234.0), "1,234");
        assert_eq!(format_number(1234567.891), "1,234,567.891");
        assert_eq!(format_number(-1234567.5), "-1,234,567.5");
        assert_eq!(format_number(999.0), "999");
        assert_eq!(format_number(1000.0), "1,000");
        assert_eq!(format_number(2.5), "2.5");
        assert_eq!(format_number(0.1 + 0.2), "0.3");
        assert_eq!(format_number(1.0 / 3.0), "0.3333333333");
        assert_eq!(format_number(2.0 / 3.0), "0.6666666667");
        assert_eq!(format_number(100.0 / 3.0), "33.3333333333");
        assert_eq!(format_number(1e21), "1,000,000,000,000,000,000,000");
        assert_eq!(format_number(123456789012345.0), "123,456,789,012,000");
    }

    #[test]
    fn format_number_rounds_to_12_significant_then_10_decimals() {
        // 12 significant digits: 123456789.123456789 -> 123456789.123
        assert_eq!(format_number(123456789.123456789), "123,456,789.123");
        // 1e-11 is below 10 decimals
        assert_eq!(format_number(1e-11), "0");
        assert_eq!(format_number(1e-10), "0.0000000001");
        assert_eq!(format_number(0.00000000005), "0.0000000001");
        assert_eq!(format_number(0.00048828125), "0.0004882813", "ties round away from zero");
        assert_eq!(format_number(9.99999999999999), "10");
        assert_eq!(format_number(0.99999999999999), "1");
    }

    #[test]
    fn format_number_negative_zero() {
        assert_eq!(format_number(-0.0), "0", "(-0).toPrecision(12) has no sign");
        assert_eq!(format_number(-1e-12), "-0", "sign kept when only the rounding reaches zero");
        assert_eq!(calc("0*-1").map(format_number).as_deref(), Some("0"));
    }

    #[test]
    fn format_number_non_finite() {
        assert_eq!(format_number(f64::NAN), "NaN");
        assert_eq!(format_number(f64::INFINITY), "∞");
        assert_eq!(format_number(f64::NEG_INFINITY), "-∞");
    }

    #[test]
    fn end_to_end() {
        assert_eq!(calc("12*12").map(format_number).as_deref(), Some("144"));
        assert_eq!(calc("1000000*3").map(format_number).as_deref(), Some("3,000,000"));
        assert_eq!(calc("1/3").map(format_number).as_deref(), Some("0.3333333333"));
    }
}
