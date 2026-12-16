//! JSON numbers that keep the text they were written with.

use std::fmt;

/// A JSON number, held as its source text.
///
/// Keeping the text means an integer of any length survives a round trip
/// exactly — `123456789012345678901234567890` stays that, the way it does in
/// Python, where `json.loads` makes it an `int`. Numbers with a fraction or
/// an exponent are floats in Python, and are written the way Python writes a
/// float: through an `f64`, shortest round-trip digits.
///
/// Equality is textual: `1.0` and `1.00` are different `Number`s, although
/// they are written out the same. Compare [`as_f64`](Number::as_f64) for
/// numeric equality.
///
/// A `Number` can only hold valid JSON number text, so whatever is put into
/// a [`Json`](crate::Json) value writes out as valid output.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Number(String);

impl Number {
    /// Wraps text the parser has already checked against the JSON grammar.
    pub(crate) fn from_checked(text: &str) -> Number {
        debug_assert!(is_json_number(text), "{text:?} is not a JSON number");
        Number(text.to_string())
    }

    /// Parses number text, accepting exactly the JSON grammar
    /// (RFC 8259 §6): no `+` sign, no leading zeros, no bare `.5` or `1.`.
    ///
    /// ```
    /// use json_like_python::Number;
    ///
    /// assert!(Number::parse("-12.5e3").is_some());
    /// assert!(Number::parse("01").is_none());
    /// assert!(Number::parse("+1").is_none());
    /// assert!(Number::parse("NaN").is_none());
    /// ```
    pub fn parse(text: &str) -> Option<Number> {
        is_json_number(text).then(|| Number(text.to_string()))
    }

    /// Makes a number from a float, or `None` for NaN and infinities, which
    /// JSON cannot hold.
    ///
    /// The text is Python's `repr` of the float, so it reads back to the same
    /// `f64`.
    ///
    /// ```
    /// use json_like_python::Number;
    ///
    /// assert_eq!(Number::from_f64(0.1).unwrap().as_str(), "0.1");
    /// assert_eq!(Number::from_f64(1e20).unwrap().as_str(), "1e+20");
    /// assert!(Number::from_f64(f64::NAN).is_none());
    /// ```
    pub fn from_f64(value: f64) -> Option<Number> {
        value.is_finite().then(|| Number(python_float_repr(value)))
    }

    /// The number's text, as parsed or constructed.
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// Whether the text is an integer: no fraction and no exponent.
    ///
    /// This is the line Python draws: `json.loads("1")` is an `int`,
    /// `json.loads("1.0")` and `json.loads("1e2")` are `float`s.
    pub fn is_integer(&self) -> bool {
        !self.0.contains(['.', 'e', 'E'])
    }

    /// The value as `i64`, if it is a whole number that fits.
    ///
    /// `1.0` and `1e2` give `Some`, since their values are whole; `1.5`
    /// gives `None` rather than a silently truncated `1`.
    ///
    /// ```
    /// use json_like_python::Number;
    ///
    /// let n = |s| Number::parse(s).unwrap();
    /// assert_eq!(n("42").as_i64(), Some(42));
    /// assert_eq!(n("1e2").as_i64(), Some(100));
    /// assert_eq!(n("1.5").as_i64(), None);
    /// assert_eq!(n("99999999999999999999").as_i64(), None);
    /// ```
    pub fn as_i64(&self) -> Option<i64> {
        if self.is_integer() {
            return self.0.parse().ok();
        }
        let f = self.as_f64();
        // `i64::MAX as f64` rounds up to 2^63, which does not fit; hence `<`.
        (f.fract() == 0.0 && f >= i64::MIN as f64 && f < i64::MAX as f64).then_some(f as i64)
    }

    /// The value as `u64`, if it is a non-negative whole number that fits.
    pub fn as_u64(&self) -> Option<u64> {
        if self.is_integer() {
            return self.0.parse().ok();
        }
        let f = self.as_f64();
        (f.fract() == 0.0 && f >= 0.0 && f < u64::MAX as f64).then_some(f as u64)
    }

    /// The value as `f64`. Integers too large for an `f64` are rounded, and a
    /// number beyond the `f64` range, such as `1e400`, becomes an infinity —
    /// as it does in Python.
    pub fn as_f64(&self) -> f64 {
        // The grammar guarantees the text parses; `1e400` parses to infinity.
        self.0.parse().unwrap_or(f64::NAN)
    }

    /// The text Python's `json.dumps` writes for this number after
    /// `json.loads`.
    pub(crate) fn python_text(&self) -> String {
        if self.is_integer() {
            // Python's int("-0") is 0. The grammar allows no other leading
            // zeros, so "-0" is the only case.
            if self.0 == "-0" {
                "0".to_string()
            } else {
                self.0.clone()
            }
        } else {
            python_float_repr(self.as_f64())
        }
    }
}

impl fmt::Display for Number {
    /// Writes the number as Python would after `json.loads`.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.python_text())
    }
}

macro_rules! from_int {
    ($($t:ty),*) => {$(
        impl From<$t> for Number {
            fn from(value: $t) -> Number {
                Number(value.to_string())
            }
        }
    )*};
}
from_int!(i8, i16, i32, i64, i128, isize, u8, u16, u32, u64, u128, usize);

/// Checks number text against the JSON grammar:
/// `-? (0 | [1-9][0-9]*) (. [0-9]+)? ([eE] [+-]? [0-9]+)?`
pub(crate) fn is_json_number(text: &str) -> bool {
    let b = text.as_bytes();
    let mut i = 0;
    let digits = |i: &mut usize| {
        let start = *i;
        while *i < b.len() && b[*i].is_ascii_digit() {
            *i += 1;
        }
        *i - start
    };

    if b.first() == Some(&b'-') {
        i += 1;
    }
    let int_start = i;
    let int_len = digits(&mut i);
    if int_len == 0 || (int_len > 1 && b[int_start] == b'0') {
        return false;
    }
    if b.get(i) == Some(&b'.') {
        i += 1;
        if digits(&mut i) == 0 {
            return false;
        }
    }
    if matches!(b.get(i), Some(b'e' | b'E')) {
        i += 1;
        if matches!(b.get(i), Some(b'+' | b'-')) {
            i += 1;
        }
        if digits(&mut i) == 0 {
            return false;
        }
    }
    i == b.len()
}

/// Python's `repr(float)`, which is also what `json.dumps` writes: the
/// shortest digits that read back to the same value, in positional notation
/// when the decimal exponent is in `-4..16`, scientific otherwise, with at
/// least two exponent digits (`1e-05`, `1e+16`).
///
/// Non-finite values are written as `json.dumps` writes them — `NaN`,
/// `Infinity`, `-Infinity` — which is not valid JSON, but is what Python
/// produces for a number like `1e400` that overflowed while loading.
pub(crate) fn python_float_repr(value: f64) -> String {
    if value.is_nan() {
        return "NaN".into();
    }
    if value.is_infinite() {
        return if value > 0.0 { "Infinity" } else { "-Infinity" }.into();
    }

    // Rust's `{:e}` gives the shortest round-trip digits too: "-1.5e-5",
    // "1e20", "0e0", "-0e0".
    let sci = format!("{value:e}");
    let (mantissa, exponent) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let sign = if mantissa.starts_with('-') { "-" } else { "" };
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();

    if (-4..16).contains(&exponent) {
        let n = digits.len() as i32;
        let body = if exponent >= 0 {
            let int_len = exponent + 1;
            if n <= int_len {
                format!("{digits}{}.0", "0".repeat((int_len - n) as usize))
            } else {
                let (int_part, frac_part) = digits.split_at(int_len as usize);
                format!("{int_part}.{frac_part}")
            }
        } else {
            format!("0.{}{digits}", "0".repeat((-exponent - 1) as usize))
        };
        format!("{sign}{body}")
    } else {
        let mantissa = if digits.len() > 1 {
            format!("{}.{}", &digits[..1], &digits[1..])
        } else {
            digits
        };
        let exp_sign = if exponent < 0 { '-' } else { '+' };
        format!("{sign}{mantissa}e{exp_sign}{:02}", exponent.abs())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn grammar() {
        for ok in [
            "0", "-0", "1", "-12", "1.5", "0.0", "1e5", "1E+5", "1e-05", "-0.5e10",
        ] {
            assert!(is_json_number(ok), "{ok}");
        }
        for bad in [
            "", "-", "01", "-01", "+1", ".5", "1.", "1e", "1e+", "1.e5", "NaN", "Infinity", "0x10",
            "1 ", " 1", "1_000", "١",
        ] {
            assert!(!is_json_number(bad), "{bad:?}");
        }
    }

    #[test]
    fn float_repr_matches_python() {
        // Values checked against CPython's repr().
        let cases = [
            (1.5, "1.5"),
            (100000.0, "100000.0"),
            (1e16, "1e+16"),
            (1e15, "1000000000000000.0"),
            (1.5e-5, "1.5e-05"),
            (0.0001, "0.0001"),
            (0.0, "0.0"),
            (-0.0, "-0.0"),
            (-0.25, "-0.25"),
            (5e-324, "5e-324"),
            (1.7976931348623157e308, "1.7976931348623157e+308"),
            (0.30000000000000004, "0.30000000000000004"),
            (123.0, "123.0"),
        ];
        for (value, want) in cases {
            assert_eq!(python_float_repr(value), want, "{value:e}");
        }
    }

    #[test]
    fn integer_conversions_do_not_truncate() {
        let n = |s: &str| Number::parse(s).unwrap();
        assert_eq!(n("-9223372036854775808").as_i64(), Some(i64::MIN));
        assert_eq!(n("9223372036854775808").as_i64(), None);
        assert_eq!(n("1.0").as_i64(), Some(1));
        assert_eq!(n("-1.5").as_i64(), None);
        assert_eq!(n("1e400").as_i64(), None);
        assert_eq!(n("-1").as_u64(), None);
        assert_eq!(n("18446744073709551615").as_u64(), Some(u64::MAX));
    }
}
