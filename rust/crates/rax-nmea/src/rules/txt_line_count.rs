use rax::error::RuleError;
use rax::text::{IGlobalRule, IRule};

use crate::utils::parse_u8_fast;

/// Reads the total number of TXT sentences in a multi-line TXT message.
///
/// The count is taken from the second comma-separated field of the first
/// line.
pub struct NmeaTxtLineCount;
impl IRule for NmeaTxtLineCount {}
impl IGlobalRule<true> for NmeaTxtLineCount {
    type Output<'a> = u8;

    /// Returns the TXT line count.
    ///
    /// # Errors
    ///
    /// Returns a [`RuleError`] if the second field is missing or is not a
    /// valid `u8`.
    #[inline]
    fn apply<'a>(&self, input: &'a str) -> Result<Self::Output<'a>, RuleError> {
        let bytes = input.as_bytes();
        let Some(c1) = bytes.iter().position(|&b| b == b',') else {
            return Err(RuleError::from_static("missing line count"));
        };
        let rest = &input[c1 + 1..];
        let s = rest
            .as_bytes()
            .iter()
            .position(|&b| b == b',')
            .map_or(rest, |c2| &rest[..c2]);
        parse_u8_fast(s).map_err(|_| RuleError::from_static("invalid line count"))
    }
}
