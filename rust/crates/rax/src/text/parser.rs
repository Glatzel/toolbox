use core::fmt::Debug;

use crate::error::VerbError;
use crate::text::{IFlowRule, IGlobalRule};

/// The kind of parser operation through which a rule is applied.
///
/// Recorded in a [`VerbError`] to indicate how a rule failed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Verb {
    /// Applies a flow rule and returns its output ([`StrParser::take`]).
    Take,
    /// Applies a flow rule and discards its output ([`StrParser::skip`]).
    Skip,
    /// Applies a global rule to the entire input ([`StrParser::global`]).
    Global,
}

/// Maintains parsing state for string-based parsers.
///
/// [`StrParser`] stores the full input string and a pointer
/// to the remaining portion of the string that has not yet been consumed.
/// It provides utilities to take, skip, and apply rules sequentially.
///
/// The lifetime `'a` is tied to the input string reference.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StrParser<'a> {
    /// The full input string.
    full: &'a str,
    /// The remaining unconsumed portion of the input.
    rest: &'a str,
}

impl<'a> StrParser<'a> {
    /// Creates a parser over `input`, with the cursor at the start.
    #[inline]
    pub fn new<S>(input: &'a S) -> Self
    where
        S: AsRef<str> + ?Sized,
    {
        let s = input.as_ref();
        Self { full: s, rest: s }
    }

    /// Replaces the parsed input and resets the cursor to the start.
    #[inline]
    pub const fn set_str(&mut self, input: &'a str) -> &mut Self {
        self.full = input;
        self.rest = input;
        self
    }

    /// Returns the full input string.
    #[inline]
    pub const fn full_str(&self) -> &str { self.full }

    /// Returns the remaining unparsed portion of the input.
    #[inline]
    pub const fn rest_str(&self) -> &str { self.rest }

    /// Resets the parser to the start of the input.
    #[inline]
    pub const fn reset(&mut self) -> &mut Self {
        self.rest = self.full;
        self
    }
}

#[cold]
#[inline(never)]
fn invalid_advance() -> ! {
    panic!("flow rule returned an invalid UTF-8 advance offset")
}

impl Default for StrParser<'_> {
    fn default() -> Self { Self::new("") }
}

impl<'a> StrParser<'a> {
    /// Applies a flow rule and consumes its matched prefix.
    ///
    /// # Returns
    ///
    /// The value produced by `rule`; the cursor advances by the number of
    /// bytes the rule consumed.
    ///
    /// # Errors
    ///
    /// Returns a [`VerbError`] wrapping the rule's
    /// [`RuleError`](crate::error::RuleError) if `rule` does not match, leaving
    /// the cursor unchanged.
    #[inline(always)]
    pub fn take<R, const IS_ASCII: bool>(&mut self, rule: &R) -> Result<R::Output<'a>, VerbError>
    where
        R: IFlowRule<IS_ASCII>,
    {
        match rule.apply(self.rest) {
            Ok((v, advanced)) => {
                match self.rest.get(advanced..) {
                    Some(next) => self.rest = next,
                    None => invalid_advance(),
                }
                Ok(v)
            }
            Err(e) => Err(e.to_verb::<R>(Verb::Take, self.rest)),
        }
    }

    /// Applies a flow rule and discards its matched prefix.
    ///
    /// # Returns
    ///
    /// The parser itself, for chaining; the cursor advances by the number of
    /// bytes the rule consumed.
    ///
    /// # Errors
    ///
    /// Returns a [`VerbError`] if `rule` does not match, leaving the cursor
    /// unchanged.
    #[inline(always)]
    pub fn skip<R, const IS_ASCII: bool>(&mut self, rule: &R) -> Result<&mut Self, VerbError>
    where
        R: IFlowRule<IS_ASCII>,
    {
        match rule.apply(self.rest) {
            Ok((_, advanced)) => {
                match self.rest.get(advanced..) {
                    Some(next) => self.rest = next,
                    None => invalid_advance(),
                }
                Ok(self)
            }
            Err(e) => Err(e.to_verb::<R>(Verb::Skip, self.rest)),
        }
    }

    /// Applies a global rule to the whole of `input`.
    ///
    /// Unlike flow rules, global rules do not consume input and do not affect
    /// the parser cursor.
    ///
    /// # Returns
    ///
    /// The value produced by `rule`.
    ///
    /// # Errors
    ///
    /// Returns a [`VerbError`] if `rule` does not match.
    #[inline]
    pub fn global<R, const IS_ASCII: bool>(
        input: &'a str,
        rule: &R,
    ) -> Result<R::Output<'a>, VerbError>
    where
        R: IGlobalRule<IS_ASCII>,
    {
        rule.apply(input)
            .map_err(|e| e.to_verb::<R>(Verb::Global, input))
    }
}
