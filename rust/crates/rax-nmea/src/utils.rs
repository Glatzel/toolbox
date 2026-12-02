extern crate alloc;

use alloc::string::String;
use core::num::{ParseFloatError, ParseIntError};
use core::str::FromStr;

use rax::text::StrParser;
use rax::text::rules::Char;

use crate::RaxNmeaError;
use crate::common::{FaaMode, SmallString, Status, SystemId};
use crate::sentence::{
    DtmDatum, GgaQualityIndicator, GnsNavigationStatus, GrsResidualMode, GsaNavigationMode,
    GsaOperationMode, RmcNavigationStatus, TxtType,
};

const POW10_F64: [f64; 16] = [
    1e0, 1e1, 1e2, 1e3, 1e4, 1e5, 1e6, 1e7, 1e8, 1e9, 1e10, 1e11, 1e12, 1e13, 1e14, 1e15,
];

#[cold]
#[inline(never)]
fn parse_f64_fallback(s: &str) -> Result<f64, ParseFloatError> { s.parse() }

#[cold]
#[inline(never)]
fn parse_u8_fallback(s: &str) -> Result<u8, ParseIntError> { s.parse() }

#[cold]
#[inline(never)]
fn parse_u16_fallback(s: &str) -> Result<u16, ParseIntError> { s.parse() }

/// Exact Clinger fast path for decimal `f64` strings with up to 15 digits.
#[inline]
pub(crate) fn parse_f64_fast(s: &str) -> Result<f64, ParseFloatError> {
    let bytes = s.as_bytes();
    if bytes.is_empty() {
        return parse_f64_fallback(s);
    }

    let (neg, rest) = if bytes[0] == b'-' {
        (true, &bytes[1..])
    } else {
        (false, bytes)
    };

    if rest.is_empty() {
        return parse_f64_fallback(s);
    }

    let mut mantissa: u64 = 0;
    let mut digits: usize = 0;
    let mut frac_digits: usize = 0;
    let mut seen_dot = false;

    for &b in rest {
        if b.is_ascii_digit() {
            digits += 1;
            if digits > 15 {
                return parse_f64_fallback(s);
            }
            mantissa = mantissa * 10 + u64::from(b - b'0');
            if seen_dot {
                frac_digits += 1;
            }
        } else if b == b'.' && !seen_dot {
            seen_dot = true;
        } else {
            return parse_f64_fallback(s);
        }
    }

    if digits == 0 {
        return parse_f64_fallback(s);
    }

    let mut v = mantissa as f64;
    if frac_digits > 0 {
        v /= POW10_F64[frac_digits];
    }
    if neg {
        v = -v;
    }
    Ok(v)
}

/// Fast ASCII unsigned decimal parser for `u8`, falling back to `str::parse` on edge cases.
#[inline(always)]
pub(crate) fn parse_u8_fast(s: &str) -> Result<u8, ParseIntError> {
    let bytes = s.as_bytes();
    if bytes.is_empty() || bytes.len() > 3 {
        return parse_u8_fallback(s);
    }
    let mut val: u16 = 0;
    for &b in bytes {
        if !b.is_ascii_digit() {
            return parse_u8_fallback(s);
        }
        val = val * 10 + u16::from(b - b'0');
    }
    if val <= u16::from(u8::MAX) {
        Ok(val as u8)
    } else {
        parse_u8_fallback(s)
    }
}

/// Fast ASCII unsigned decimal parser for `u16`, falling back to `str::parse` on edge cases.
#[inline(always)]
pub(crate) fn parse_u16_fast(s: &str) -> Result<u16, ParseIntError> {
    let bytes = s.as_bytes();
    if bytes.is_empty() || bytes.len() > 5 {
        return parse_u16_fallback(s);
    }
    let mut val: u32 = 0;
    for &b in bytes {
        if !b.is_ascii_digit() {
            return parse_u16_fallback(s);
        }
        val = val * 10 + u32::from(b - b'0');
    }
    if val <= u32::from(u16::MAX) {
        Ok(val as u16)
    } else {
        parse_u16_fallback(s)
    }
}

/// Fast two-ASCII-digit parser returning `0..=99` as `i8`.
#[inline]
pub(crate) const fn parse_2digits_i8(b0: u8, b1: u8) -> Option<i8> {
    if b0.is_ascii_digit() && b1.is_ascii_digit() {
        Some(((b0 - b'0') * 10 + (b1 - b'0')) as i8)
    } else {
        None
    }
}

/// Counts lines in `s` matching `str::lines().count()` via `split_once('\n')`.
#[inline]
pub(crate) fn count_lines_fast(s: &str) -> usize {
    if s.is_empty() {
        return 0;
    }
    let mut count = 1;
    let mut rest = s;
    while let Some((_, tail)) = rest.split_once('\n') {
        if !tail.is_empty() {
            count += 1;
        }
        rest = tail;
    }
    count
}

/// Skips a leading `,` if present without allocating an error on mismatch.
#[inline]
pub(crate) fn skip_optional_comma(parser: &mut StrParser<'_>) -> bool {
    if parser.rest_str().as_bytes().first() == Some(&b',') {
        let _ = parser.skip(&Char::<',', true>);
        true
    } else {
        false
    }
}

pub(crate) trait FastParse: Sized {
    type Err;
    fn fast_parse(s: &str) -> Result<Self, Self::Err>;
}

impl FastParse for f64 {
    type Err = ParseFloatError;
    #[inline]
    fn fast_parse(s: &str) -> Result<Self, Self::Err> { parse_f64_fast(s) }
}

impl FastParse for u8 {
    type Err = ParseIntError;
    #[inline]
    fn fast_parse(s: &str) -> Result<Self, Self::Err> { parse_u8_fast(s) }
}

impl FastParse for u16 {
    type Err = ParseIntError;
    #[inline]
    fn fast_parse(s: &str) -> Result<Self, Self::Err> { parse_u16_fast(s) }
}

impl FastParse for i8 {
    type Err = ParseIntError;
    #[inline]
    fn fast_parse(s: &str) -> Result<Self, Self::Err> { s.parse() }
}

impl FastParse for SmallString {
    type Err = core::convert::Infallible;
    #[inline]
    fn fast_parse(s: &str) -> Result<Self, Self::Err> { Ok(SmallString::from_str_slice(s)) }
}

impl FastParse for String {
    type Err = core::convert::Infallible;
    #[inline]
    fn fast_parse(s: &str) -> Result<Self, Self::Err> { s.parse() }
}

impl FastParse for FaaMode {
    type Err = RaxNmeaError;
    #[inline]
    fn fast_parse(s: &str) -> Result<Self, Self::Err> {
        if s.len() == 1
            && let Some(v) = Self::from_byte(s.as_bytes()[0])
        {
            return Ok(v);
        }
        Self::from_str(s).map_err(Into::into)
    }
}

impl FastParse for Status {
    type Err = RaxNmeaError;
    #[inline]
    fn fast_parse(s: &str) -> Result<Self, Self::Err> {
        if s.len() == 1
            && let Some(v) = Self::from_byte(s.as_bytes()[0])
        {
            return Ok(v);
        }
        Self::from_str(s).map_err(Into::into)
    }
}

impl FastParse for SystemId {
    type Err = RaxNmeaError;
    #[inline]
    fn fast_parse(s: &str) -> Result<Self, Self::Err> {
        if s.len() == 1
            && let Some(v) = Self::from_byte(s.as_bytes()[0])
        {
            return Ok(v);
        }
        Self::from_str(s).map_err(Into::into)
    }
}

impl FastParse for GgaQualityIndicator {
    type Err = RaxNmeaError;
    #[inline]
    fn fast_parse(s: &str) -> Result<Self, Self::Err> {
        if s.len() == 1 {
            let v = match s.as_bytes()[0] {
                b'0' => Some(Self::Invalid),
                b'1' => Some(Self::GpsFix),
                b'2' => Some(Self::DifferentialGpsFix),
                b'3' => Some(Self::PpsFix),
                b'4' => Some(Self::RealTimeKinematic),
                b'5' => Some(Self::FloatRTK),
                b'6' => Some(Self::DeadReckoning),
                b'7' => Some(Self::ManualInputMode),
                b'8' => Some(Self::SimulationMode),
                _ => None,
            };
            if let Some(v) = v {
                return Ok(v);
            }
        }
        Self::from_str(s).map_err(Into::into)
    }
}

impl FastParse for GsaOperationMode {
    type Err = RaxNmeaError;
    #[inline]
    fn fast_parse(s: &str) -> Result<Self, Self::Err> {
        if s.len() == 1 {
            match s.as_bytes()[0] {
                b'M' => return Ok(Self::Manual),
                b'A' => return Ok(Self::Automatic),
                _ => {}
            }
        }
        Self::from_str(s).map_err(Into::into)
    }
}

impl FastParse for GsaNavigationMode {
    type Err = RaxNmeaError;
    #[inline]
    fn fast_parse(s: &str) -> Result<Self, Self::Err> {
        if s.len() == 1 {
            match s.as_bytes()[0] {
                b'1' => return Ok(Self::NoFix),
                b'2' => return Ok(Self::Fix2D),
                b'3' => return Ok(Self::Fix3D),
                _ => {}
            }
        }
        Self::from_str(s).map_err(Into::into)
    }
}

impl FastParse for GrsResidualMode {
    type Err = RaxNmeaError;
    #[inline]
    fn fast_parse(s: &str) -> Result<Self, Self::Err> {
        if s.len() == 1 {
            match s.as_bytes()[0] {
                b'0' => return Ok(Self::UsedInGga),
                b'1' => return Ok(Self::CalculatedAfterGga),
                _ => {}
            }
        }
        Self::from_str(s).map_err(Into::into)
    }
}

impl FastParse for GnsNavigationStatus {
    type Err = RaxNmeaError;
    #[inline]
    fn fast_parse(s: &str) -> Result<Self, Self::Err> {
        if s.len() == 1 {
            match s.as_bytes()[0] {
                b'S' => return Ok(Self::Safe),
                b'C' => return Ok(Self::Caution),
                b'U' => return Ok(Self::Unsafe),
                b'V' => return Ok(Self::Invalid),
                _ => {}
            }
        }
        Self::from_str(s).map_err(Into::into)
    }
}

impl FastParse for RmcNavigationStatus {
    type Err = RaxNmeaError;
    #[inline]
    fn fast_parse(s: &str) -> Result<Self, Self::Err> {
        if s.len() == 1 {
            match s.as_bytes()[0] {
                b'A' => return Ok(Self::Autonomous),
                b'D' => return Ok(Self::Differential),
                b'E' => return Ok(Self::Estimated),
                b'M' => return Ok(Self::ManualInputMode),
                b'N' => return Ok(Self::NotValid),
                b'S' => return Ok(Self::Simulator),
                b'V' => return Ok(Self::Valid),
                _ => {}
            }
        }
        Self::from_str(s).map_err(Into::into)
    }
}

impl FastParse for TxtType {
    type Err = RaxNmeaError;
    #[inline]
    fn fast_parse(s: &str) -> Result<Self, Self::Err> {
        match s.as_bytes() {
            b"00" => Ok(Self::Error),
            b"01" => Ok(Self::Warn),
            b"02" => Ok(Self::Info),
            b"07" => Ok(Self::User),
            _ => Self::from_str(s).map_err(Into::into),
        }
    }
}

impl FastParse for DtmDatum {
    type Err = RaxNmeaError;
    #[inline]
    fn fast_parse(s: &str) -> Result<Self, Self::Err> {
        match s.as_bytes() {
            b"W84" => Ok(Self::WGS84),
            b"P90" => Ok(Self::PZ90),
            b"999" => Ok(Self::UserDefined),
            _ => Self::from_str(s).map_err(Into::into),
        }
    }
}

pub(crate) trait ParseOptionPrimitive<T: FastParse> {
    fn parse_option(&self) -> Result<Option<T>, T::Err>;
}

impl<T: FastParse> ParseOptionPrimitive<T> for str {
    #[inline]
    fn parse_option(&self) -> Result<Option<T>, T::Err> {
        if self.is_empty() {
            return Ok(None);
        }
        Ok(Some(T::fast_parse(self)?))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_f64_fast_matches_std_bit_for_bit() {
        let cases = [
            "0",
            "0.0",
            "-0.0",
            "0.7",
            "5505.676996",
            "3856.028884",
            "-0.042",
            "-47.7",
            "123456789012345",
            "0.000000000000001",
            "123.",
            ".5",
            "1e5",
            "inf",
            "NaN",
            "+1.5",
        ];
        for s in cases {
            let fast = parse_f64_fast(s).unwrap();
            let std_val = s.parse::<f64>().unwrap();
            if std_val.is_nan() {
                assert!(fast.is_nan(), "expected NaN for {s}");
            } else {
                assert_eq!(fast.to_bits(), std_val.to_bits(), "mismatch for {s}");
            }
        }
        for invalid in ["", "-", ".", "-.", "abc", "1.2.3"] {
            assert!(parse_f64_fast(invalid).is_err(), "expected err for {invalid}");
        }
    }

    #[test]
    fn count_lines_fast_matches_std() {
        for s in ["", "a", "a\n", "a\r\n", "a\nb", "a\nb\n", "\n", "\n\n"] {
            assert_eq!(count_lines_fast(s), s.lines().count(), "for {s:?}");
        }
    }
}
