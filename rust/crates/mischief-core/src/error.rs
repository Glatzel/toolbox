use alloc::borrow::Cow;
use alloc::boxed::Box;
use alloc::string::ToString;
use core::error::Error;
use core::fmt::Display;

use crate::IDiagnosis;

/// Concrete diagnosis error type used by the crate.
///
/// `MischiefError` owns a private root node containing either a mischief
/// diagnosis or an owned foreign error. Its source chain can contain further
/// mischief diagnostics or foreign errors while preserving their descriptions
/// and foreign values for downcasting.
#[derive(Debug)]
pub struct MischiefError {
    root: ErrorNode,
}

/// Builder for constructing a [`MischiefError`] with independent metadata
/// values.
///
/// Static strings are stored without allocating. Dynamically formatted
/// values are owned by the resulting error.
///
/// When the `std` feature is disabled, only `description` and `source` are
/// retained to reduce memory usage; metadata setters (`code`, `severity`,
/// `help`, `url`) are no-ops.
#[derive(Debug)]
pub struct MischiefErrorBuilder {
    description: Cow<'static, str>,
    source: Option<Box<ErrorNode>>,
    #[cfg(feature = "std")]
    code: Option<Cow<'static, str>>,
    #[cfg(feature = "std")]
    severity: Option<crate::Severity>,
    #[cfg(feature = "std")]
    help: Option<Cow<'static, str>>,
    #[cfg(feature = "std")]
    url: Option<Cow<'static, str>>,
    #[cfg(feature = "std")]
    code_spans: alloc::vec::Vec<gloss::Snippet>,
}
///
/// Implementations exist for [`MischiefError`] and owned foreign errors.
pub trait IIntoDiagnosis {
    /// Converts this value into a mischief diagnosis.
    fn into_diagnosis(self) -> MischiefError;
}

/// Exposes a field as an optional diagnosis source.
///
/// This is implemented for diagnosis values and `Option<T>` containers.
pub trait IAsDiagnosis {
    /// Returns this value as a diagnosis source, when present.
    fn as_diagnosis(&self) -> Option<&dyn IDiagnosis>;
}

/// Exposes a field as a core error source.
pub trait IErrorSource {
    /// Returns this value as a core error source, when present.
    fn as_error_source(&self) -> Option<&(dyn Error + 'static)>;
}

/// Exposes a field as a sendable foreign core error source.
pub trait IForeignErrorSource {
    /// Returns this value as a core error source, when present.
    fn as_foreign_error_source(&self) -> Option<&(dyn Error + 'static)>;
}

impl<T> IForeignErrorSource for T
where
    T: Error + Send + Sync + 'static,
{
    fn as_foreign_error_source(&self) -> Option<&(dyn Error + 'static)> { Some(self) }
}

impl<T> IErrorSource for T
where
    T: Error + 'static,
{
    fn as_error_source(&self) -> Option<&(dyn Error + 'static)> { Some(self) }
}

impl<T> IAsDiagnosis for T
where
    T: IDiagnosis,
{
    fn as_diagnosis(&self) -> Option<&dyn IDiagnosis> { Some(self) }
}

impl<T> IAsDiagnosis for Option<T>
where
    T: IAsDiagnosis,
{
    fn as_diagnosis(&self) -> Option<&dyn IDiagnosis> {
        self.as_ref().and_then(IAsDiagnosis::as_diagnosis)
    }
}

impl IIntoDiagnosis for MischiefError {
    fn into_diagnosis(self) -> MischiefError { self }
}

impl<E> IIntoDiagnosis for E
where
    E: Error + Send + Sync + 'static,
{
    fn into_diagnosis(self) -> MischiefError { MischiefError::from_error(self) }
}

impl MischiefError {
    /// Creates a new `MischiefError` using the original constructor API.
    ///
    /// The builder API is available through [`MischiefError::builder`] when
    /// metadata values have different textual types.
    pub fn new<D>(
        description: D,
        source: Option<Box<Self>>,
        code: Option<D>,
        severity: Option<crate::Severity>,
        help: Option<D>,
        url: Option<D>,
    ) -> Self
    where
        D: Display,
    {
        #[cfg(not(feature = "std"))]
        let _ = (code, severity, help, url);

        Self {
            root: ErrorNode::Diagnosis(DiagnosisNode {
                description: Cow::Owned(description.to_string()),
                source: source.map(|source| Box::new(source.root)),
                #[cfg(feature = "std")]
                code: code.map(|value| Cow::Owned(value.to_string())),
                #[cfg(feature = "std")]
                severity,
                #[cfg(feature = "std")]
                help: help.map(|value| Cow::Owned(value.to_string())),
                #[cfg(feature = "std")]
                url: url.map(|value| Cow::Owned(value.to_string())),
                #[cfg(feature = "std")]
                code_spans: alloc::vec::Vec::new(),
            }),
        }
    }

    /// Starts building a diagnosis without eagerly allocating static text.
    pub fn builder(description: impl Into<Cow<'static, str>>) -> MischiefErrorBuilder {
        MischiefErrorBuilder {
            description: description.into(),
            source: None,
            #[cfg(feature = "std")]
            code: None,
            #[cfg(feature = "std")]
            severity: None,
            #[cfg(feature = "std")]
            help: None,
            #[cfg(feature = "std")]
            url: None,
            #[cfg(feature = "std")]
            code_spans: alloc::vec::Vec::new(),
        }
    }

    /// Copies a [`IDiagnosis`] value and its causal chain into an owned
    /// [`MischiefError`].
    pub fn from_diagnosis(diagnosis: &dyn IDiagnosis) -> Self {
        let mut builder = Self::builder(crate::DescriptionDisplay(diagnosis).to_string());
        #[cfg(feature = "std")]
        {
            if let Some(code) = diagnosis.code() {
                builder = builder.code(code.to_string());
            }
            if let Some(severity) = diagnosis.severity() {
                builder = builder.severity(severity);
            }
            if let Some(help) = diagnosis.help() {
                builder = builder.help(help.to_string());
            }
            if let Some(url) = diagnosis.url() {
                builder = builder.url(url.to_string());
            }
            let spans = diagnosis.code_spans();
            if !spans.is_empty() {
                builder = builder.code_spans(spans.iter().cloned());
            }
        }
        if let Some(source) = diagnosis.source() {
            builder = builder.source(Self::from_diagnosis(source));
        }
        builder.build()
    }

    /// Replaces this diagnosis's source with another diagnosis.
    pub fn with_source(mut self, source: Self) -> Self {
        self.root.set_source(Some(Box::new(source.root)));
        self
    }

    /// Appends a diagnosis to the tail of this diagnosis's source chain.
    pub fn append_source(mut self, source: Self) -> Self {
        self.root.append_source(Box::new(source.root));
        self
    }

    /// Creates a diagnosis root that retains a foreign error for
    /// downcasting while presenting its description and source chain.
    pub fn from_error<E>(error: E) -> Self
    where
        E: Error + Send + Sync + 'static,
    {
        Self {
            root: ErrorNode::from_owned_error(error),
        }
    }

    /// Creates a diagnosis root that retains a foreign error for
    /// downcasting while overriding the root description text.
    pub fn from_error_with_description<E>(
        error: E,
        description: impl Into<Cow<'static, str>>,
    ) -> Self
    where
        E: Error + Send + Sync + 'static,
    {
        Self {
            root: ErrorNode::from_owned_error_with_description(error, description.into()),
        }
    }

    /// Attaches a source code snippet to this diagnosis.
    ///
    /// Without the `std` feature, this is a no-op to reduce memory usage.
    #[cfg_attr(not(feature = "std"), allow(unused_mut))]
    pub fn with_code_span(mut self, snippet: gloss::Snippet) -> Self {
        #[cfg(feature = "std")]
        self.root.push_code_span(snippet);
        #[cfg(not(feature = "std"))]
        let _ = snippet;
        self
    }

    /// Attaches multiple source code snippets to this diagnosis.
    ///
    /// Without the `std` feature, this is a no-op to reduce memory usage.
    #[cfg_attr(not(feature = "std"), allow(unused_mut))]
    pub fn with_code_spans(mut self, snippets: impl IntoIterator<Item = gloss::Snippet>) -> Self {
        #[cfg(feature = "std")]
        self.root.extend_code_spans(snippets);
        #[cfg(not(feature = "std"))]
        let _ = snippets;
        self
    }

    /// Returns the first foreign source in this diagnostic chain that can be
    /// downcast to `E`.
    pub fn downcast_ref<E>(&self) -> Option<&E>
    where
        E: Error + 'static,
    {
        self.root.downcast_ref::<E>()
    }
}

impl MischiefErrorBuilder {
    /// Replaces the diagnosis description.
    ///
    /// Static text is stored without allocating. Owned text is retained by
    /// the resulting diagnosis.
    pub fn description(mut self, description: impl Into<Cow<'static, str>>) -> Self {
        self.description = description.into();
        self
    }

    /// Sets the stable error code.
    ///
    /// Without the `std` feature, this is a no-op to reduce memory usage.
    pub fn code(self, code: impl Into<Cow<'static, str>>) -> Self {
        #[cfg(feature = "std")]
        {
            let mut this = self;
            this.code = Some(code.into());
            this
        }
        #[cfg(not(feature = "std"))]
        {
            let _ = code;
            self
        }
    }

    /// Sets the stable error code from a borrowed string slice without
    /// allocating when the `std` feature is disabled.
    pub fn code_str(self, code: &str) -> Self {
        #[cfg(feature = "std")]
        {
            self.code(code.to_string())
        }
        #[cfg(not(feature = "std"))]
        {
            let _ = code;
            self
        }
    }

    /// Sets the diagnosis severity.
    ///
    /// Without the `std` feature, this is a no-op to reduce memory usage.
    pub fn severity(self, severity: crate::Severity) -> Self {
        #[cfg(feature = "std")]
        {
            let mut this = self;
            this.severity = Some(severity);
            this
        }
        #[cfg(not(feature = "std"))]
        {
            let _ = severity;
            self
        }
    }

    /// Sets the help text.
    ///
    /// Without the `std` feature, this is a no-op to reduce memory usage.
    pub fn help(self, help: impl Into<Cow<'static, str>>) -> Self {
        #[cfg(feature = "std")]
        {
            let mut this = self;
            this.help = Some(help.into());
            this
        }
        #[cfg(not(feature = "std"))]
        {
            let _ = help;
            self
        }
    }

    /// Sets the documentation URL.
    ///
    /// Without the `std` feature, this is a no-op to reduce memory usage.
    pub fn url(self, url: impl Into<Cow<'static, str>>) -> Self {
        #[cfg(feature = "std")]
        {
            let mut this = self;
            this.url = Some(url.into());
            this
        }
        #[cfg(not(feature = "std"))]
        {
            let _ = url;
            self
        }
    }

    /// Sets a mischief diagnostic as the source.
    pub fn source(mut self, source: MischiefError) -> Self {
        self.source = Some(Box::new(source.root));
        self
    }

    /// Sets a foreign error as the source while retaining it for downcasting.
    pub fn source_error<E>(mut self, error: E) -> Self
    where
        E: Error + Send + Sync + 'static,
    {
        self.source = Some(Box::new(ErrorNode::from_owned_error(error)));
        self
    }

    /// Attaches a source code snippet to the resulting diagnosis.
    ///
    /// Without the `std` feature, this is a no-op to reduce memory usage.
    pub fn code_span(self, snippet: gloss::Snippet) -> Self {
        #[cfg(feature = "std")]
        {
            let mut this = self;
            this.code_spans.push(snippet);
            this
        }
        #[cfg(not(feature = "std"))]
        {
            let _ = snippet;
            self
        }
    }

    /// Attaches multiple source code snippets to the resulting diagnosis.
    ///
    /// Without the `std` feature, this is a no-op to reduce memory usage.
    pub fn code_spans(self, snippets: impl IntoIterator<Item = gloss::Snippet>) -> Self {
        #[cfg(feature = "std")]
        {
            let mut this = self;
            this.code_spans.extend(snippets);
            this
        }
        #[cfg(not(feature = "std"))]
        {
            let _ = snippets;
            self
        }
    }

    /// Finishes constructing the diagnosis.
    pub fn build(self) -> MischiefError {
        MischiefError {
            root: ErrorNode::Diagnosis(DiagnosisNode {
                description: self.description,
                source: self.source,
                #[cfg(feature = "std")]
                code: self.code,
                #[cfg(feature = "std")]
                severity: self.severity,
                #[cfg(feature = "std")]
                help: self.help,
                #[cfg(feature = "std")]
                url: self.url,
                #[cfg(feature = "std")]
                code_spans: self.code_spans,
            }),
        }
    }
}

impl Display for MischiefError {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.root.fmt_description(f)
    }
}

impl IDiagnosis for MischiefError {
    fn description(&self) -> &str { self.root.description() }

    fn source(&self) -> Option<&dyn IDiagnosis> { IDiagnosis::source(&self.root) }

    fn code(&self) -> Option<&str> { self.root.code() }

    fn severity(&self) -> Option<crate::Severity> { self.root.severity() }

    fn help(&self) -> Option<&str> { self.root.help() }

    fn url(&self) -> Option<&str> { self.root.url() }

    fn code_spans(&self) -> &[gloss::Snippet] { self.root.code_spans() }
}

#[derive(Debug)]
enum ErrorNode {
    Diagnosis(DiagnosisNode),
    Foreign(Box<ForeignErrorNode>),
}

#[derive(Debug)]
struct DiagnosisNode {
    description: Cow<'static, str>,
    source: Option<Box<ErrorNode>>,
    #[cfg(feature = "std")]
    code: Option<Cow<'static, str>>,
    #[cfg(feature = "std")]
    severity: Option<crate::Severity>,
    #[cfg(feature = "std")]
    help: Option<Cow<'static, str>>,
    #[cfg(feature = "std")]
    url: Option<Cow<'static, str>>,
    #[cfg(feature = "std")]
    code_spans: alloc::vec::Vec<gloss::Snippet>,
}

#[derive(Debug)]
struct ForeignErrorNode {
    error: Option<Box<dyn Error + Send + Sync>>,
    description: Cow<'static, str>,
    source: Option<Box<ErrorNode>>,
    #[cfg(feature = "std")]
    code_spans: alloc::vec::Vec<gloss::Snippet>,
}

impl ErrorNode {
    fn from_owned_error<E>(error: E) -> Self
    where
        E: Error + Send + Sync + 'static,
    {
        let description = Cow::Owned(error.to_string());
        Self::from_owned_error_with_description(error, description)
    }

    fn from_owned_error_with_description<E>(error: E, description: Cow<'static, str>) -> Self
    where
        E: Error + Send + Sync + 'static,
    {
        let source = error
            .source()
            .map(|source| Box::new(Self::from_borrowed_error(source)));

        Self::Foreign(Box::new(ForeignErrorNode {
            error: Some(Box::new(error)),
            description,
            source,
            #[cfg(feature = "std")]
            code_spans: alloc::vec::Vec::new(),
        }))
    }

    fn from_borrowed_error(error: &dyn Error) -> Self {
        Self::Foreign(Box::new(ForeignErrorNode {
            error: None,
            description: Cow::Owned(error.to_string()),
            source: error
                .source()
                .map(|source| Box::new(Self::from_borrowed_error(source))),
            #[cfg(feature = "std")]
            code_spans: alloc::vec::Vec::new(),
        }))
    }

    #[cfg(feature = "std")]
    fn push_code_span(&mut self, snippet: gloss::Snippet) {
        match self {
            Self::Diagnosis(error) => error.code_spans.push(snippet),
            Self::Foreign(error) => error.code_spans.push(snippet),
        }
    }

    #[cfg(feature = "std")]
    fn extend_code_spans(&mut self, snippets: impl IntoIterator<Item = gloss::Snippet>) {
        match self {
            Self::Diagnosis(error) => error.code_spans.extend(snippets),
            Self::Foreign(error) => error.code_spans.extend(snippets),
        }
    }

    fn source(&self) -> Option<&ErrorNode> {
        match self {
            Self::Diagnosis(error) => error.source.as_deref(),
            Self::Foreign(error) => error.source.as_deref(),
        }
    }

    fn source_mut(&mut self) -> Option<&mut ErrorNode> {
        match self {
            Self::Diagnosis(error) => error.source.as_deref_mut(),
            Self::Foreign(error) => error.source.as_deref_mut(),
        }
    }

    fn set_source(&mut self, source: Option<Box<ErrorNode>>) {
        match self {
            Self::Diagnosis(error) => error.source = source,
            Self::Foreign(error) => error.source = source,
        }
    }

    fn append_source(&mut self, source: Box<ErrorNode>) {
        if let Some(next) = self.source_mut() {
            next.append_source(source);
        } else {
            self.set_source(Some(source));
        }
    }

    fn downcast_ref<E>(&self) -> Option<&E>
    where
        E: Error + 'static,
    {
        match self {
            Self::Diagnosis(error) => error.source.as_deref()?.downcast_ref::<E>(),
            Self::Foreign(error) => {
                if let Some(source) = error.error.as_deref() {
                    if let Some(source) = source.downcast_ref::<E>() {
                        return Some(source);
                    }
                }
                error.source.as_deref()?.downcast_ref::<E>()
            }
        }
    }
}

impl IDiagnosis for ErrorNode {
    fn description(&self) -> &str {
        match self {
            Self::Diagnosis(error) => &error.description,
            Self::Foreign(error) => &error.description,
        }
    }

    fn source(&self) -> Option<&dyn IDiagnosis> {
        self.source().map(|source| source as &dyn IDiagnosis)
    }

    fn code(&self) -> Option<&str> {
        #[cfg(feature = "std")]
        {
            match self {
                Self::Diagnosis(error) => error.code.as_deref(),
                Self::Foreign(_) => None,
            }
        }
        #[cfg(not(feature = "std"))]
        None
    }

    fn severity(&self) -> Option<crate::Severity> {
        #[cfg(feature = "std")]
        {
            match self {
                Self::Diagnosis(error) => error.severity,
                Self::Foreign(_) => None,
            }
        }
        #[cfg(not(feature = "std"))]
        None
    }

    fn help(&self) -> Option<&str> {
        #[cfg(feature = "std")]
        {
            match self {
                Self::Diagnosis(error) => error.help.as_deref(),
                Self::Foreign(_) => None,
            }
        }
        #[cfg(not(feature = "std"))]
        None
    }

    fn url(&self) -> Option<&str> {
        #[cfg(feature = "std")]
        {
            match self {
                Self::Diagnosis(error) => error.url.as_deref(),
                Self::Foreign(_) => None,
            }
        }
        #[cfg(not(feature = "std"))]
        None
    }

    fn code_spans(&self) -> &[gloss::Snippet] {
        #[cfg(feature = "std")]
        {
            match self {
                Self::Diagnosis(error) => error.code_spans.as_slice(),
                Self::Foreign(error) => error.code_spans.as_slice(),
            }
        }
        #[cfg(not(feature = "std"))]
        &[]
    }
}

#[cfg(test)]
mod tests {
    use alloc::boxed::Box;
    use alloc::format;
    use alloc::string::{String, ToString};
    use core::error::Error;
    use core::fmt;

    #[cfg(not(feature = "std"))]
    use super::MischiefErrorBuilder;
    use super::{ErrorNode, MischiefError};
    use crate::{IDiagnosis, Severity};

    #[test]
    fn builder_borrows_static_text() {
        let error = MischiefError::builder("description")
            .code("E_BORROWED")
            .severity(Severity::Warning)
            .help("help")
            .url("https://example.com/errors/E_BORROWED")
            .build();

        let ErrorNode::Diagnosis(node) = &error.root else {
            panic!("builder should create a diagnosis root");
        };
        assert!(matches!(
            node.description,
            alloc::borrow::Cow::Borrowed("description")
        ));
        #[cfg(feature = "std")]
        {
            assert!(matches!(
                node.code,
                Some(alloc::borrow::Cow::Borrowed("E_BORROWED"))
            ));
            assert_eq!(node.severity, Some(Severity::Warning));
            assert!(matches!(
                node.help,
                Some(alloc::borrow::Cow::Borrowed("help"))
            ));
            assert!(matches!(
                node.url,
                Some(alloc::borrow::Cow::Borrowed(
                    "https://example.com/errors/E_BORROWED"
                ))
            ));
        }
        #[cfg(not(feature = "std"))]
        {
            assert_eq!(error.code(), None);
            assert_eq!(error.severity(), None);
            assert_eq!(error.help(), None);
            assert_eq!(error.url(), None);
        }
    }

    #[cfg(not(feature = "std"))]
    #[test]
    fn nostd_error_size_is_compact() {
        assert!(
            core::mem::size_of::<MischiefError>() <= 4 * core::mem::size_of::<usize>(),
            "MischiefError size in no_std was {} bytes",
            core::mem::size_of::<MischiefError>()
        );
        assert!(
            core::mem::size_of::<MischiefErrorBuilder>() <= 4 * core::mem::size_of::<usize>(),
            "MischiefErrorBuilder size in no_std was {} bytes",
            core::mem::size_of::<MischiefErrorBuilder>()
        );
    }

    #[test]
    fn from_diagnosis_and_append_source_preserve_chain() {
        let leaf = MischiefError::builder("leaf")
            .code("E_LEAF")
            .severity(Severity::Advice)
            .build();
        let mid = MischiefError::builder("mid")
            .code("E_MID")
            .source(leaf)
            .build();
        let copied = MischiefError::from_diagnosis(&mid);

        assert_eq!(copied.description(), "mid");
        assert_eq!(copied.source().map(IDiagnosis::description), Some("leaf"));
        #[cfg(feature = "std")]
        {
            assert_eq!(copied.code(), Some("E_MID"));
            assert_eq!(copied.source().and_then(IDiagnosis::code), Some("E_LEAF"));
            assert_eq!(
                copied.source().and_then(IDiagnosis::severity),
                Some(Severity::Advice)
            );
        }

        let extra = MischiefError::builder("extra").build();
        let appended = copied.append_source(extra);
        let first = appended.source().expect("mid should have leaf");
        let second = first.source().expect("leaf should have extra");
        assert_eq!(second.description(), "extra");
    }

    #[test]
    fn builder_owns_dynamic_text() {
        let description: String = "dynamic description".to_string();
        let error = MischiefError::builder(description).build();

        let ErrorNode::Diagnosis(error) = &error.root else {
            panic!("builder should create a diagnosis root");
        };
        assert!(matches!(error.description, alloc::borrow::Cow::Owned(_)));
    }

    #[test]
    fn builder_replaces_description() {
        let error = MischiefError::builder("static")
            .description(String::from("formatted value"))
            .build();

        assert_eq!(error.description(), "formatted value");
        let ErrorNode::Diagnosis(error) = &error.root else {
            panic!("builder should create a diagnosis root");
        };
        assert!(matches!(error.description, alloc::borrow::Cow::Owned(_)));
    }

    #[test]
    fn display_uses_the_description() {
        let error = MischiefError::builder("display description").build();

        assert_eq!(format!("{error}"), "display description");
    }

    #[test]
    fn new_preserves_source_chain_behavior() {
        let inner = MischiefError::new("inner", None, None, None, None, None);
        let outer = MischiefError::new("outer", Some(Box::new(inner)), None, None, None, None);

        let source = outer.source().expect("outer should have a source");
        assert_eq!(source.description(), "inner");
    }

    #[derive(Debug)]
    struct RootError {
        source: LeafError,
    }

    impl fmt::Display for RootError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("root error") }
    }

    impl Error for RootError {
        fn source(&self) -> Option<&(dyn Error + 'static)> { Some(&self.source) }
    }

    #[derive(Debug)]
    struct LeafError;

    impl fmt::Display for LeafError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("leaf error") }
    }

    impl Error for LeafError {}

    #[test]
    fn foreign_source_is_retained_for_downcasting() {
        let error = MischiefError::builder("wrapper")
            .source_error(RootError { source: LeafError })
            .build();

        assert!(error.downcast_ref::<RootError>().is_some());

        let source = error.source().expect("wrapper should have a source");
        assert_eq!(source.description(), "root error");

        let source = source.source().expect("root should have a source");
        assert_eq!(source.description(), "leaf error");
    }
}
