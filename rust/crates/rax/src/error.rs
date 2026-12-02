#![allow(clippy::literal_string_with_formatting_args)]

//! Error types produced by parsing rules.
//!
//! A rule that does not match produces a [`RuleError`]. When a rule is driven
//! by a parser, that error is wrapped in a [`VerbError`] recording the
//! [`Verb`] attempted, the rule's type name, and the input.
//! [`FilterError`] is returned by character-set filters.

extern crate alloc;
use alloc::borrow::Cow;
use alloc::boxed::Box;
use core::fmt::{Debug, Display};

use mischief_api::{IDiagnosis, Severity};

use crate::text::{IRule, Verb};

/// Error returned when a rule does not match the input.
///
/// Boxed internally so `Result<T, RuleError>` stays small on the happy path.
#[derive(Clone, PartialEq, Eq)]
pub struct RuleError(Box<str>);

impl RuleError {
    /// Creates a new [`RuleError`] from any string-like reason.
    #[cold]
    #[inline(never)]
    pub fn new(reason: impl Into<Cow<'static, str>>) -> Self {
        Self(Box::from(reason.into().as_ref()))
    }

    /// Creates a new [`RuleError`] from a static string slice.
    #[cold]
    #[inline(never)]
    pub fn from_static(reason: &'static str) -> Self { Self(Box::from(reason)) }

    /// Returns the human-readable reason the rule failed.
    #[inline]
    pub fn reason(&self) -> &str { &self.0 }

    /// Converts this error into a [`VerbError`] for a specific verb.
    ///
    /// # Arguments
    ///
    /// * `verb` - The parser operation that was applying the rule.
    /// * `input` - The input the rule was applied to.
    ///
    /// # Returns
    ///
    /// A [`VerbError`] recording `verb`, the type name of `R`, `input`, and
    /// this error.
    #[cold]
    #[inline(never)]
    pub fn to_verb<R>(self, verb: Verb, input: &str) -> VerbError
    where
        R: IRule,
    {
        VerbError(Box::new(VerbErrorInner {
            verb,
            rule: R::type_name(),
            input: Cow::Owned(input.into()),
            rule_error: self,
        }))
    }
}

impl Debug for RuleError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("RuleError")
            .field("reason", &self.reason())
            .finish()
    }
}

impl Display for RuleError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.reason())
    }
}

impl core::error::Error for RuleError {}

impl IDiagnosis for RuleError {
    fn description(&self) -> &str { self.reason() }

    fn source(&self) -> Option<&dyn IDiagnosis> { None }

    fn code(&self) -> Option<&str> { None }

    fn severity(&self) -> Option<Severity> { Some(Severity::Error) }

    fn help(&self) -> Option<&str> { None }

    fn url(&self) -> Option<&str> { None }
}

#[derive(Debug, Clone, PartialEq, Eq, IDiagnosis)]
#[diagnosis(
    error,
    display,
    description = "Verb Error: verb={verb:?}, rule={rule}, input={input}, rule_error={rule_error}"
)]
struct VerbErrorInner {
    verb: Verb,
    rule: &'static str,
    input: Cow<'static, str>,
    rule_error: RuleError,
}

/// Error returned when a parser operation fails while applying a rule.
///
/// Boxed internally so `Result<T, VerbError>` stays small on the happy path.
#[derive(Clone, PartialEq, Eq)]
pub struct VerbError(Box<VerbErrorInner>);

impl VerbError {
    /// Returns the parser operation that was being applied.
    #[inline]
    pub fn verb(&self) -> Verb { self.0.verb }

    /// Returns the fully qualified type name of the rule that failed.
    #[inline]
    pub fn rule(&self) -> &'static str { self.0.rule }

    /// Returns the input the rule was applied to.
    #[inline]
    pub fn input(&self) -> &str { &self.0.input }

    /// Returns the underlying [`RuleError`].
    #[inline]
    pub fn rule_error(&self) -> &RuleError { &self.0.rule_error }
}

impl Debug for VerbError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.debug_struct("VerbError")
            .field("verb", &self.0.verb)
            .field("rule", &self.0.rule)
            .field("input", &self.0.input)
            .field("rule_error", &self.0.rule_error)
            .finish()
    }
}

impl Display for VerbError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        Display::fmt(&self.0, f)
    }
}

impl core::error::Error for VerbError {
    fn source(&self) -> Option<&(dyn core::error::Error + 'static)> {
        core::error::Error::source(&*self.0)
    }
}

impl IDiagnosis for VerbError {
    fn description(&self) -> &str { self.0.description() }

    fn fmt_description(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt_description(f)
    }

    fn source(&self) -> Option<&dyn IDiagnosis> { IDiagnosis::source(&*self.0) }

    fn code(&self) -> Option<&str> { self.0.code() }

    fn severity(&self) -> Option<Severity> { self.0.severity() }

    fn help(&self) -> Option<&str> { self.0.help() }

    fn url(&self) -> Option<&str> { self.0.url() }
}

/// Error returned by a character-set filter.
#[derive(Debug, Clone, PartialEq, Eq, IDiagnosis)]
#[diagnosis(error, display, description = "Filter Error: {0}")]
pub struct FilterError(
    /// Description of the failure.
    pub Cow<'static, str>,
);

#[cfg(test)]
mod tests {
    use alloc::string::ToString;
    use core::mem::size_of;

    use super::*;

    #[test]
    fn error_display_is_unchanged() {
        let rule = RuleError::from_static("expected a digit");
        assert_eq!(rule.to_string(), "expected a digit");

        let filter = FilterError(Cow::from("missing character"));
        assert_eq!(filter.to_string(), "Filter Error: missing character");
    }

    #[test]
    fn error_sizes_are_pointer_sized() {
        assert_eq!(size_of::<RuleError>(), 2 * size_of::<usize>());
        assert_eq!(size_of::<VerbError>(), size_of::<usize>());
        assert_eq!(
            size_of::<Result<(&str, usize), RuleError>>(),
            3 * size_of::<usize>()
        );
    }
}
