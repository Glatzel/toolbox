use super::IFlowRule;
use crate::error::RuleError;
use crate::text::IRule;
use crate::text::rules::UntilMode;

/// Rule that extracts a prefix from the input string up to the first
/// occurrence of a specified substring delimiter.
///
/// `UntilStr<IS_ASCII>` searches for the first occurrence of `pattern` in the
/// input string.
///
/// If the delimiter is found, the rule uses `mode` to determine how the input
/// is split and returns `Ok((prefix, consumed_bytes))`, where `prefix` is the
/// extracted substring and `consumed_bytes` is the number of bytes consumed
/// according to the selected mode.
///
/// If the delimiter is not found, the rule returns a [`RuleError`].
///
/// Matching uses UTF-8 byte offsets returned by [`str::find`]. The delimiter
/// may contain multiple characters, including multi-byte UTF-8 characters.
/// `IS_ASCII` records whether the input is assumed to contain only ASCII
/// characters.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct UntilStr<const IS_ASCII: bool> {
    /// Substring delimiter to search for. An empty pattern matches at the start
    /// of the input.
    pub pattern: &'static str,
    /// Determines how the delimiter is handled. See [`UntilMode`].
    pub mode: UntilMode,
}

impl<const IS_ASCII: bool> IRule for UntilStr<IS_ASCII> {}

impl<const IS_ASCII: bool> IFlowRule<IS_ASCII> for UntilStr<IS_ASCII> {
    type Output<'a> = &'a str;

    /// Applies the `UntilStr` rule to the input string.
    ///
    /// # Returns
    ///
    /// The extracted prefix and the number of bytes consumed, as determined by
    /// the selected mode and the delimiter length.
    ///
    /// # Errors
    ///
    /// Returns [`RuleError`] if the delimiter is not found.
    ///
    /// # Notes
    ///
    /// An empty delimiter matches at the beginning of the input.
    #[inline]
    fn apply<'a>(&self, input: &'a str) -> Result<(Self::Output<'a>, usize), RuleError> {
        if self.pattern.len() == 1 && self.pattern.as_bytes()[0].is_ascii() {
            let target = self.pattern.as_bytes()[0];
            return input
                .as_bytes()
                .iter()
                .position(|&b| b == target)
                .map_or_else(
                    || Err(RuleError::from_static("no match found")),
                    |idx| Ok(self.mode.split_str(input, idx, 1)),
                );
        }

        input.find(self.pattern).map_or_else(
            || Err(RuleError::from_static("no match found")),
            |idx| Ok(self.mode.split_str(input, idx, self.pattern.len())),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::test_rule;

    test_rule!(
        ascii_discard,
        "abc-def",
        UntilStr::<true> {
            pattern: "-",
            mode: super::UntilMode::Discard,
        }
    );

    test_rule!(
        ascii_keep_left,
        "abc-def",
        UntilStr::<true> {
            pattern: "-",
            mode: super::UntilMode::KeepInOutput,
        }
    );

    test_rule!(
        ascii_keep_right,
        "abc-def",
        UntilStr::<true> {
            pattern: "-",
            mode: super::UntilMode::KeepInRest,
        }
    );

    test_rule!(
        ascii_no_delimiter,
        "abcdef",
        UntilStr::<true> {
            pattern: "-",
            mode: super::UntilMode::Discard,
        }
    );

    test_rule!(
        ascii_delimiter_at_start,
        "-abcdef",
        UntilStr::<true> {
            pattern: "-",
            mode: super::UntilMode::Discard,
        }
    );

    test_rule!(
        ascii_empty_input,
        "",
        UntilStr::<true> {
            pattern: "-",
            mode: super::UntilMode::Discard,
        }
    );
}
