use alloc::borrow::Cow;
use alloc::string::String;
use alloc::sync::Arc;
use alloc::vec::Vec;
use core::ops::Deref;

use crate::{Annotation, SourceSpan};

/// Cheaply cloneable, `Send + Sync + 'static` source text storage.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SourceText {
    /// Static string literal stored without heap allocation.
    Static(&'static str),
    /// Reference-counted owned source text shared across multiple snippets.
    Shared(Arc<str>),
}

impl SourceText {
    /// Returns the underlying string slice.
    pub fn as_str(&self) -> &str {
        match self {
            Self::Static(s) => s,
            Self::Shared(s) => s,
        }
    }
}

impl AsRef<str> for SourceText {
    fn as_ref(&self) -> &str { self.as_str() }
}

impl Deref for SourceText {
    type Target = str;

    fn deref(&self) -> &Self::Target { self.as_str() }
}

impl From<&'static str> for SourceText {
    fn from(value: &'static str) -> Self { Self::Static(value) }
}

impl From<String> for SourceText {
    fn from(value: String) -> Self { Self::Shared(Arc::from(value)) }
}

impl From<Arc<str>> for SourceText {
    fn from(value: Arc<str>) -> Self { Self::Shared(value) }
}

impl From<Cow<'static, str>> for SourceText {
    fn from(value: Cow<'static, str>) -> Self {
        match value {
            Cow::Borrowed(s) => Self::Static(s),
            Cow::Owned(s) => Self::Shared(Arc::from(s)),
        }
    }
}

/// A source code block together with optional origin metadata and annotations.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Snippet {
    source: SourceText,
    origin: Option<Cow<'static, str>>,
    line_start: usize,
    annotations: Vec<Annotation>,
}

impl Snippet {
    /// Creates a new [`Snippet`] wrapping `source` starting at line `1`.
    pub fn new(source: impl Into<SourceText>) -> Self {
        Self {
            source: source.into(),
            origin: None,
            line_start: 1,
            annotations: Vec::new(),
        }
    }

    /// Creates a new [`Snippet`] with an origin name (such as a file path).
    pub fn named(origin: impl Into<Cow<'static, str>>, source: impl Into<SourceText>) -> Self {
        Self::new(source).with_origin(origin)
    }

    /// Sets the origin name (such as a file path) for this snippet.
    pub fn with_origin(mut self, origin: impl Into<Cow<'static, str>>) -> Self {
        self.origin = Some(origin.into());
        self
    }

    /// Sets the 1-based starting line number of the source text.
    ///
    /// Values less than `1` are clamped to `1`.
    pub fn with_line_start(mut self, line: usize) -> Self {
        self.line_start = line.max(1);
        self
    }

    /// Appends a single [`Annotation`].
    pub fn with_annotation(mut self, annotation: impl Into<Annotation>) -> Self {
        self.annotations.push(annotation.into());
        self
    }

    /// Appends multiple [`Annotation`] values.
    pub fn with_annotations<I, A>(mut self, annotations: I) -> Self
    where
        I: IntoIterator<Item = A>,
        A: Into<Annotation>,
    {
        self.annotations
            .extend(annotations.into_iter().map(Into::into));
        self
    }

    /// Appends a labeled [`crate::AnnotationKind::Primary`] annotation.
    pub fn with_primary(
        self,
        span: impl Into<SourceSpan>,
        label: impl Into<Cow<'static, str>>,
    ) -> Self {
        self.with_annotation(Annotation::primary(span).with_label(label))
    }

    /// Appends a labeled [`crate::AnnotationKind::Secondary`] annotation.
    pub fn with_secondary(
        self,
        span: impl Into<SourceSpan>,
        label: impl Into<Cow<'static, str>>,
    ) -> Self {
        self.with_annotation(Annotation::secondary(span).with_label(label))
    }

    /// Appends an unlabeled [`crate::AnnotationKind::Primary`] span.
    pub fn with_span(self, span: impl Into<SourceSpan>) -> Self {
        self.with_annotation(Annotation::primary(span))
    }

    /// Returns the source text.
    pub fn source(&self) -> &SourceText { &self.source }

    /// Returns the optional origin name.
    pub fn origin(&self) -> Option<&str> { self.origin.as_deref() }

    /// Returns the 1-based starting line number.
    pub const fn line_start(&self) -> usize { self.line_start }

    /// Returns the annotations attached to this snippet.
    pub fn annotations(&self) -> &[Annotation] { &self.annotations }
}
