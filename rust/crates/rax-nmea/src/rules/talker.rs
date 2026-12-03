use rax::error::RuleError;
use rax::text::{IGlobalRule, IRule};

use crate::common::Talker;

/// Extracts the two-character talker ID.
///
/// The talker is read from bytes 1 through 2 of the sentence, immediately
/// after the `$` delimiter.
pub struct NmeaTalker;

impl IRule for NmeaTalker {}
impl IGlobalRule<true> for NmeaTalker {
    type Output<'a> = Talker;

    /// Returns the parsed [`Talker`].
    ///
    /// # Errors
    ///
    /// Returns a [`RuleError`] if the input is too short or the talker is not
    /// recognized.
    #[inline]
    fn apply<'a>(&self, input: &'a str) -> Result<Self::Output<'a>, RuleError> {
        let Some(s) = input.get(1..3) else {
            return Err(RuleError::from_static("missing talker"));
        };
        Talker::from_bytes(s.as_bytes()).ok_or_else(|| RuleError::from_static("unknown talker"))
    }
}
