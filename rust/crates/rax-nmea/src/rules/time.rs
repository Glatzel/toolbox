extern crate alloc;
use alloc::format;

use jiff::civil::Time;
use rax::error::RuleError;
use rax::text::IRule;

use super::UNTIL_COMMA_DISCARD;
use crate::utils::parse_2digits_i8;

const POW10_I32: [i32; 10] = [
    1,
    10,
    100,
    1_000,
    10_000,
    100_000,
    1_000_000,
    10_000_000,
    100_000_000,
    1_000_000_000,
];

#[inline]
fn parse_field(bytes: &[u8], start: usize, label: &str) -> Result<i8, RuleError> {
    let Some(pair) = bytes.get(start..start + 2) else {
        return Err(RuleError::new(format!("Missing {label} field.")));
    };
    parse_2digits_i8(pair[0], pair[1])
        .ok_or_else(|| RuleError::new(format!("Failed to parse {label} field.")))
}

#[inline]
fn parse_frac_nanos(frac: &str) -> Result<i32, RuleError> {
    if frac.len() > 9 {
        return Err(RuleError::from_static("Nano field has too many digits."));
    }
    let bytes = frac.as_bytes();
    if bytes.is_empty() {
        return Err(RuleError::from_static("Failed to parse nano field."));
    }
    let mut val: i32 = 0;
    for &b in bytes {
        if !b.is_ascii_digit() {
            return Err(RuleError::from_static("Failed to parse nano field."));
        }
        val = val * 10 + i32::from(b - b'0');
    }
    Ok(val * POW10_I32[9 - bytes.len()])
}
/// Parses an NMEA time field in the `hhmmss.sss` format.
///
/// The resulting value is a [`Time`] without timezone information; the
/// fractional part of the seconds is converted to nanoseconds. An empty field
/// produces [`None`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NmeaTime;

impl IRule for NmeaTime {}

impl rax::text::IFlowRule<true> for NmeaTime {
    type Output<'a> = Option<Time>;
    /// Parses the time field and returns it together with the number of bytes
    /// consumed.
    ///
    /// # Errors
    ///
    /// Returns a [`RuleError`] if the field is missing, if the hour, minute,
    /// or second components cannot be parsed, if the fractional seconds have
    /// more than nine digits, or if the components do not form a valid
    /// [`Time`].
    #[inline]
    fn apply<'a>(&self, input: &'a str) -> Result<(Self::Output<'a>, usize), RuleError> {
        let Ok((res, advanced)) = UNTIL_COMMA_DISCARD.apply(input) else {
            return Err(RuleError::from_static("Missing time string."));
        };
        if res.is_empty() {
            return Ok((None, advanced));
        }

        let nanos = match res.get(7..) {
            Some(frac) => parse_frac_nanos(frac)?,
            None => 0,
        };

        let bytes = res.as_bytes();
        let hour = parse_field(bytes, 0, "hour")?;
        let min = parse_field(bytes, 2, "minute")?;
        let sec = parse_field(bytes, 4, "second")?;

        let t = match Time::new(hour, min, sec, nanos) {
            Ok(t) => t,
            Err(e) => {
                return Err(RuleError::new(format!("Failed to parse time field: {e}")));
            }
        };
        Ok((Some(t), advanced))
    }
}

#[cfg(test)]
mod tests {

    use rax::text::IFlowRule;

    use super::*;
    #[rstest::rstest]
    #[case("valid", "123456.789,foo,bar")]
    #[case("no_fraction", "235959,foo,bar")]
    #[case("invalid_fraction", "235959.12x,foo,bar")]
    #[case("invalid_time", "235961,foo,bar")]
    #[case("invalid_hour", "xx0000,foo,bar")]
    #[case("invalid_minute", "12xx00,foo,bar")]
    #[case("invalid_second", "1236xx,foo,bar")]
    #[case("invalid_second_range", "12345,foo,bar")]
    #[case("empty", ",foo,bar")]
    #[case("no_comma", "123456")]
    fn test_nmea_time(#[case] name: &str, #[case] input: &str) {
        let result = NmeaTime
            .apply(input)
            .map(|(out, idx)| (out, input.get(idx..).unwrap()));
        insta::assert_debug_snapshot!(name, result)
    }
}
