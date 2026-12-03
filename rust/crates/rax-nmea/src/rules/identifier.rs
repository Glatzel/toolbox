use rax::error::RuleError;
use rax::text::{IGlobalRule, IRule};

use crate::common::Identifier;

/// Extracts the three-character sentence identifier.
///
/// The identifier is read from bytes 3 through 5 of the sentence, after the
/// `$` delimiter and the two-character talker ID.
pub struct NmeaIdentifier;

impl IRule for NmeaIdentifier {}
impl IGlobalRule<true> for NmeaIdentifier {
    type Output<'a> = Identifier;

    /// Returns the parsed [`Identifier`].
    ///
    /// # Errors
    ///
    /// Returns a [`RuleError`] if the input is too short or the identifier is
    /// not recognized.
    #[inline]
    fn apply<'a>(&self, input: &'a str) -> Result<Self::Output<'a>, RuleError> {
        let Some(s) = input.get(3..6) else {
            return Err(RuleError::from_static("missing identifier"));
        };
        Identifier::from_bytes(s.as_bytes())
            .ok_or_else(|| RuleError::from_static("unknown identifier"))
    }
}
