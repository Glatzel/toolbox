use rax::error::RuleError;
use rax::text::{IGlobalRule, IRule};

use crate::utils::parse_u8_fast;

/// Reads the total number of GSV sentences in a multi-line GSV message.
///
/// The count is taken from the second comma-separated field of the first
/// line.
pub struct NmeaGsvLineCount;
impl IRule for NmeaGsvLineCount {}
impl IGlobalRule<true> for NmeaGsvLineCount {
    type Output<'a> = u8;

    /// Returns the GSV line count.
    ///
    /// # Errors
    ///
    /// Returns a [`RuleError`] if the second field is missing or is not a
    /// valid `u8`.
    #[inline]
    fn apply<'a>(&self, input: &'a str) -> Result<Self::Output<'a>, RuleError> {
        let bytes = input.as_bytes();
        let Some(c1) = bytes.iter().position(|&b| b == b',') else {
            return Err(RuleError::from_static("missing second field"));
        };
        let rest = &input[c1 + 1..];
        let s = rest
            .as_bytes()
            .iter()
            .position(|&b| b == b',')
            .map_or(rest, |c2| &rest[..c2]);
        parse_u8_fast(s).map_err(|_| RuleError::from_static("invalid second field"))
    }
}
