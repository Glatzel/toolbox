use core::fmt::Display;

/// Trait representing structured diagnosis information.
///
/// Types implementing this trait describe errors or diagnosis conditions
/// in a structured form. A diagnosis may contain a human-readable
/// description, optional metadata such as severity and error codes,
/// and links to related documentation.
///
/// This abstraction enables richer error reporting than a plain
/// `Display` implementation, allowing tools and renderers to extract
/// structured information for formatting or analysis.
///
/// The trait is intentionally minimal and does not prescribe how
/// diagnoses are rendered. Higher-level utilities may use this
/// information to construct formatted reports, diagnosis trees,
/// or machine-readable outputs.
pub trait IDiagnosis {
    /// Returns a human-readable description of the diagnosis.
    ///
    /// This should provide a concise explanation of the problem.
    /// It is typically used as the primary message when displaying
    /// the diagnosis.
    fn description(&self) -> &str;

    /// Formats the human-readable description of this diagnosis.
    ///
    /// The default implementation writes [`IDiagnosis::description`].
    /// Implementations may override this method when the rendered description
    /// contains field values that cannot be represented by the borrowed
    /// description alone.
    fn fmt_description(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.description())
    }

    /// Returns the underlying cause of this diagnosis, if any.
    ///
    /// This allows diagnoses to form a causal chain where each
    /// diagnosis describes a higher-level context around a more
    /// fundamental failure.
    ///
    /// Returning `None` indicates that this diagnosis has no
    /// underlying source.
    fn source(&self) -> Option<&dyn IDiagnosis>;

    /// Returns a stable error code identifying this diagnosis.
    ///
    /// Error codes are useful for categorization, documentation,
    /// and machine-readable analysis. They may correspond to
    /// documented error identifiers within a project or library.
    ///
    /// Returning `None` indicates that the diagnosis does not
    /// define a specific code.
    fn code(&self) -> Option<&str>;

    /// Returns the severity level associated with this diagnosis.
    ///
    /// Severity conveys how serious the diagnosis is and may
    /// influence how it is presented to users.
    ///
    /// If `None` is returned, renderers may assume a default
    /// severity such as [`Severity::Error`].
    fn severity(&self) -> Option<Severity>;

    /// Returns optional help text describing how the issue might
    /// be resolved.
    ///
    /// Help text typically provides actionable guidance such as
    /// configuration changes, corrective actions, or suggestions
    /// for resolving the diagnosis.
    fn help(&self) -> Option<&str>;

    /// Returns an optional URL pointing to external documentation.
    ///
    /// This may link to a webpage containing detailed explanations,
    /// troubleshooting guides, or reference documentation related
    /// to the diagnosis.
    fn url(&self) -> Option<&str>;

    /// Returns optional source code snippets attached to this diagnosis.
    #[cfg(feature = "alloc")]
    fn code_spans(&self) -> &[gloss::Snippet] { &[] }
}

impl<T: IDiagnosis + ?Sized> IDiagnosis for &T {
    fn description(&self) -> &str { (**self).description() }

    fn fmt_description(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        (**self).fmt_description(f)
    }

    fn source(&self) -> Option<&dyn IDiagnosis> { (**self).source() }

    fn code(&self) -> Option<&str> { (**self).code() }

    fn severity(&self) -> Option<Severity> { (**self).severity() }

    fn help(&self) -> Option<&str> { (**self).help() }

    fn url(&self) -> Option<&str> { (**self).url() }

    #[cfg(feature = "alloc")]
    fn code_spans(&self) -> &[gloss::Snippet] { (**self).code_spans() }
}

#[cfg(feature = "alloc")]
impl<T: IDiagnosis + ?Sized> IDiagnosis for alloc::boxed::Box<T> {
    fn description(&self) -> &str { (**self).description() }

    fn fmt_description(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        (**self).fmt_description(f)
    }

    fn source(&self) -> Option<&dyn IDiagnosis> { (**self).source() }

    fn code(&self) -> Option<&str> { (**self).code() }

    fn severity(&self) -> Option<Severity> { (**self).severity() }

    fn help(&self) -> Option<&str> { (**self).help() }

    fn url(&self) -> Option<&str> { (**self).url() }

    #[cfg(feature = "alloc")]
    fn code_spans(&self) -> &[gloss::Snippet] { (**self).code_spans() }
}

/// Exposes a field as a slice of [`gloss::Snippet`] values.
#[cfg(feature = "alloc")]
pub trait IAsSnippets {
    /// Returns the attached snippets, if any.
    fn as_snippets(&self) -> &[gloss::Snippet];
}

#[cfg(feature = "alloc")]
impl IAsSnippets for gloss::Snippet {
    fn as_snippets(&self) -> &[gloss::Snippet] { core::slice::from_ref(self) }
}

#[cfg(feature = "alloc")]
impl IAsSnippets for Option<gloss::Snippet> {
    fn as_snippets(&self) -> &[gloss::Snippet] { self.as_slice() }
}

#[cfg(feature = "alloc")]
impl IAsSnippets for alloc::boxed::Box<gloss::Snippet> {
    fn as_snippets(&self) -> &[gloss::Snippet] { core::slice::from_ref(self.as_ref()) }
}

#[cfg(feature = "alloc")]
impl IAsSnippets for alloc::vec::Vec<gloss::Snippet> {
    fn as_snippets(&self) -> &[gloss::Snippet] { self.as_slice() }
}

#[cfg(feature = "alloc")]
impl IAsSnippets for [gloss::Snippet] {
    fn as_snippets(&self) -> &[gloss::Snippet] { self }
}

#[cfg(feature = "alloc")]
impl<const N: usize> IAsSnippets for [gloss::Snippet; N] {
    fn as_snippets(&self) -> &[gloss::Snippet] { self }
}

/// Converts a span-like value into owned [`gloss::Snippet`] items.
#[cfg(feature = "alloc")]
pub trait IIntoSnippets {
    /// Converts this value into a vector of snippets.
    fn into_snippets(self) -> alloc::vec::Vec<gloss::Snippet>;
}

#[cfg(feature = "alloc")]
impl IIntoSnippets for gloss::Snippet {
    fn into_snippets(self) -> alloc::vec::Vec<gloss::Snippet> { alloc::vec![self] }
}

#[cfg(feature = "alloc")]
impl IIntoSnippets for Option<gloss::Snippet> {
    fn into_snippets(self) -> alloc::vec::Vec<gloss::Snippet> { self.into_iter().collect() }
}

#[cfg(feature = "alloc")]
impl IIntoSnippets for alloc::vec::Vec<gloss::Snippet> {
    fn into_snippets(self) -> alloc::vec::Vec<gloss::Snippet> { self }
}

/// Foreign error type that knows how to attach source code spans when converted
/// into a [`crate::MischiefError`].
#[cfg(feature = "std")]
pub trait ISpanError: core::error::Error + Send + Sync + 'static {
    /// Converts this error into a [`crate::MischiefError`] with attached code
    /// spans from `source` and optional `origin`.
    fn into_spanned_diagnosis(
        self,
        source: gloss::SourceText,
        origin: Option<alloc::borrow::Cow<'static, str>>,
    ) -> crate::MischiefError;
}

/// Stateless plugin adapter converting a foreign error `E` into a spanned
/// [`crate::MischiefError`].
#[cfg(feature = "std")]
pub trait ISpanPlugin<E> {
    /// Converts `err` into a [`crate::MischiefError`] with attached code spans
    /// from `source` and optional `origin`.
    fn into_spanned_diagnosis(
        err: E,
        source: gloss::SourceText,
        origin: Option<alloc::borrow::Cow<'static, str>>,
    ) -> crate::MischiefError;
}

/// Adapts a diagnosis to [`Display`] using its formatted description.
///
/// This adapter renders [`IDiagnosis::fmt_description`] without allocating.
pub struct DescriptionDisplay<'a>(pub &'a dyn IDiagnosis);

impl Display for DescriptionDisplay<'_> {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.0.fmt_description(f)
    }
}

/// Represents the severity level associated with a diagnosis.
///
/// Severity indicates how serious a diagnosis message is and
/// may affect how it is displayed or handled by tooling.
///
/// When a diagnosis does not explicitly specify a severity,
/// [`Severity::Error`] is typically assumed.
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Severity {
    /// Informational guidance or suggestions that may help the user.
    ///
    /// Advice diagnoses do not indicate a problem but may
    /// provide useful recommendations.
    Advice,

    /// A non-fatal issue that may lead to incorrect behavior
    /// or unexpected results.
    ///
    /// Programs may still continue running after a warning.
    Warning,

    /// A critical failure that prevents the operation from
    /// completing successfully.
    ///
    /// This is the default severity when none is specified.
    #[default]
    Error,
}

impl Severity {
    /// Returns the human-readable label for this severity level.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::Advice => "Advice",
            Self::Warning => "Warning",
            Self::Error => "Error",
        }
    }
}

impl Display for Severity {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str(self.as_str())
    }
}

#[cfg(test)]
mod tests {
    use alloc::string::ToString;

    use super::*;

    #[derive(Debug)]
    struct FormattedDiagnosis;

    impl IDiagnosis for FormattedDiagnosis {
        fn description(&self) -> &str { "borrowed description" }

        fn fmt_description(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
            f.write_str("formatted description")
        }

        fn source(&self) -> Option<&dyn IDiagnosis> { None }

        fn code(&self) -> Option<&str> { None }

        fn severity(&self) -> Option<Severity> { None }

        fn help(&self) -> Option<&str> { None }

        fn url(&self) -> Option<&str> { None }
    }

    #[test]
    fn description_display_uses_fmt_description() {
        let diagnosis = FormattedDiagnosis;

        assert_eq!(
            DescriptionDisplay(&diagnosis).to_string(),
            "formatted description"
        );
    }

    #[test]
    fn reference_forwards_idiagnosis() {
        let diagnosis = FormattedDiagnosis;
        let reference = &diagnosis;

        assert_eq!(reference.description(), "borrowed description");
        assert_eq!(
            DescriptionDisplay(&reference).to_string(),
            "formatted description"
        );
    }

    #[cfg(feature = "alloc")]
    #[test]
    fn box_forwards_idiagnosis() {
        let boxed = alloc::boxed::Box::new(FormattedDiagnosis);

        assert_eq!(boxed.description(), "borrowed description");
        assert_eq!(
            DescriptionDisplay(&boxed).to_string(),
            "formatted description"
        );
    }
}
