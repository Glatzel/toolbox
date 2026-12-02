extern crate alloc;
use core::fmt::Debug;

use jiff::civil::Date;
use rax::error::RuleError;
use rax::text::IRule;

use super::UNTIL_COMMA_DISCARD;
use crate::utils::parse_2digits_i8;

/// Parses an NMEA date in the `ddmmyy` format.
///
/// The two-digit year is interpreted as a year between 2000 and 2099. An
/// empty field produces [`None`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct NmeaDate;

impl IRule for NmeaDate {}

impl rax::text::IFlowRule<true> for NmeaDate {
    type Output<'a> = Option<Date>;
    /// Parses the date field and returns it together with the number of bytes
    /// consumed.
    ///
    /// # Errors
    ///
    /// Returns a [`RuleError`] if the field is missing, if the day, month, or
    /// year components cannot be parsed, or if they do not form a valid
    /// calendar date.
    #[inline]
    fn apply<'a>(&self, input: &'a str) -> Result<(Self::Output<'a>, usize), RuleError> {
        let (res, advanced) = UNTIL_COMMA_DISCARD
            .apply(input)
            .map_err(|_| RuleError::from_static("Missing Date string."))?;
        if res.is_empty() {
            return Ok((None, advanced));
        }

        let b = res.as_bytes();
        let Some(day) = b.get(0..2).and_then(|s| parse_2digits_i8(s[0], s[1])) else {
            return Err(RuleError::from_static("Failed to parse day."));
        };
        let Some(month) = b.get(2..4).and_then(|s| parse_2digits_i8(s[0], s[1])) else {
            return Err(RuleError::from_static("Failed to parse month."));
        };
        let Some(year) = b.get(4..6).and_then(|s| parse_2digits_i8(s[0], s[1])) else {
            return Err(RuleError::from_static("Failed to parse year."));
        };
        let dt = match Date::new(i16::from(year) + 2000, month, day) {
            Ok(dt) => dt,
            Err(e) => {
                return Err(RuleError::new(alloc::format!("{e:?}")));
            }
        };
        Ok((Some(dt), advanced))
    }
}

#[cfg(test)]
mod tests {
    use rax::text::IFlowRule;

    use super::*;

    #[rstest::rstest]
    #[case("valid", "110324,foo,bar")]
    #[case("invalid_day", "xx0324,foo,bar")]
    #[case("invalid_month", "11xx24,foo,bar")]
    #[case("invalid_year", "1103xx,foo,bar")]
    #[case("no_comma", "110324")]
    #[case("invalid_date", "320224,foo,bar")]
    #[case("empty", ",foo,bar")]
    fn test_nmea_date_valid(#[case] name: &str, #[case] input: &str) {
        let result = NmeaDate
            .apply(input)
            .map(|(out, idx)| (out, input.get(idx..).unwrap()));
        insta::assert_debug_snapshot!(name, result)
    }
}
