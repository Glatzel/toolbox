use core::error::Error;
use core::fmt::{Debug, Display};
extern crate alloc;
use alloc::borrow::Cow;
use alloc::boxed::Box;
use alloc::string::{String, ToString};

#[cfg(feature = "std")]
use mischief_api::{ISpanError, ISpanPlugin, Snippet, SourceText};
use mischief_api::{IDiagnosis, IIntoDiagnosis, MischiefError};
#[cfg(all(feature = "backtrace", debug_assertions))]
use mischief_render::Backtrace;

use crate::render::render_diagnosis;

struct ReportInner {
    error: MischiefError,

    #[cfg(all(feature = "backtrace", debug_assertions))]
    backtrace: Backtrace,
}
/// High-level wrapper around [`MischiefError`] used for ergonomic error
/// handling.
///
/// `Report` acts as the primary error type exposed by the crate. It wraps a
/// [`MischiefError`] and provides convenient conversions, formatting, and
/// utilities for integrating with Rust’s standard error ecosystem.
///
/// The type is designed to behave similarly to application-oriented error
/// containers such as `anyhow::Error`, while preserving structured diagnosis
/// information compatible with [`crate::IDiagnosis`].
///
/// Formatting a `Report` renders the full diagnosis chain. With the `std`
/// feature, a structured tree renderer is used; otherwise a minimal textual
/// fallback renderer prints descriptions only.
pub struct Report {
    inner: Box<ReportInner>,
}

impl Report {
    /// Creates a new `Report` from a [`MischiefError`].
    ///
    /// This function wraps the provided diagnosis as the root error
    /// contained by the report.
    pub fn new(error: MischiefError) -> Self {
        #[cfg(all(feature = "backtrace", debug_assertions))]
        let backtrace = Backtrace::new();

        Self {
            inner: Box::new(ReportInner {
                error,

                #[cfg(all(feature = "backtrace", debug_assertions))]
                backtrace,
            }),
        }
    }

    /// Returns a reference to the underlying diagnosis.
    ///
    /// This allows callers to inspect structured metadata such as
    /// error codes, severity levels, and help messages.
    pub fn error(&self) -> &MischiefError { &self.inner.error }

    /// Returns a shared reference to a foreign error retained in this report's
    /// source chain that can be downcast to `E`.
    pub fn downcast_ref<E>(&self) -> Option<&E>
    where
        E: Error + 'static,
    {
        self.inner.error.downcast_ref()
    }

    /// Attaches a source code snippet to the root diagnosis of this report.
    #[cfg(feature = "std")]
    pub fn with_code_span(mut self, snippet: Snippet) -> Self {
        let placeholder = MischiefError::builder("").build();
        let current = core::mem::replace(&mut self.inner.error, placeholder);
        self.inner.error = current.with_code_span(snippet);
        self
    }

    /// Attaches multiple source code snippets to the root diagnosis of this
    /// report.
    #[cfg(feature = "std")]
    pub fn with_code_spans(mut self, snippets: impl IntoIterator<Item = Snippet>) -> Self {
        let placeholder = MischiefError::builder("").build();
        let current = core::mem::replace(&mut self.inner.error, placeholder);
        self.inner.error = current.with_code_spans(snippets);
        self
    }

    /// Renders the report using the configured rendering backend.
    ///
    /// If the `std` feature is enabled, a tree renderer based on `arbor`
    /// is used. Otherwise a minimal textual renderer is used.
    fn render_report(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        render_diagnosis(&self.inner.error, f)?;

        #[cfg(all(feature = "backtrace", debug_assertions))]
        crate::render_backtrace(&self.inner.backtrace, f)?;
        Ok(())
    }
}

impl IIntoDiagnosis for Report {
    fn into_diagnosis(self) -> MischiefError { self.inner.error }
}

impl IDiagnosis for Report {
    fn description(&self) -> &str { self.inner.error.description() }

    fn fmt_description(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        self.inner.error.fmt_description(f)
    }

    fn source(&self) -> Option<&dyn IDiagnosis> { self.inner.error.source() }

    fn code(&self) -> Option<&str> { self.inner.error.code() }

    fn severity(&self) -> Option<mischief_core::Severity> { self.inner.error.severity() }

    fn help(&self) -> Option<&str> { self.inner.error.help() }

    fn url(&self) -> Option<&str> { self.inner.error.url() }

    fn code_spans(&self) -> &[mischief_api::Snippet] { self.inner.error.code_spans() }
}

/// Formats the report using the configured diagnosis renderer.
///
/// The `Debug` representation intentionally matches the `Display`
/// representation to produce readable diagnosis output.
impl Debug for Report {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result { self.render_report(f) }
}

/// Formats the report using the configured diagnosis renderer.
impl Display for Report {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result { self.render_report(f) }
}

/// Converts any type implementing [`Error`] into a [`Report`].
///
/// During conversion the full error source chain is recursively
/// transformed into a hierarchy of [`MischiefError`] values,
/// preserving the causal structure of the original error.
impl<E> From<E> for Report
where
    E: Error + Send + Sync + 'static,
{
    fn from(value: E) -> Self { Self::new(MischiefError::from_error(value)) }
}

/// Convenient `Result` alias using [`Report`] as the default error type.
///
/// This alias simplifies function signatures when working with
/// diagnosis-aware errors.
pub type Result<T, E = Report> = core::result::Result<T, E>;

/// Trait providing conversion into [`Report`].
///
/// This trait enables ergonomic conversion of existing `Result` values
/// whose error types implement [`Error`] into results using [`Report`].
pub trait IntoMischief<T> {
    /// Converts the error type into a [`Report`].
    fn into_mischief(self) -> Result<T, Report>;
}

impl<T, E> IntoMischief<T> for Result<T, E>
where
    E: Error + Send + Sync + 'static,
{
    fn into_mischief(self) -> Result<T, Report> {
        match self {
            Err(e) => Err(Report::from(e)),
            Ok(v) => Ok(v),
        }
    }
}

/// Converts a `Result` whose error implements [`ISpanError`] into a [`Report`]
/// with source code spans attached.
#[cfg(feature = "std")]
pub trait IntoSpannedMischief<T> {
    /// Converts the error into a spanned [`Report`] with an explicit origin
    /// name (such as a file path).
    fn into_spanned_mischief(
        self,
        origin: impl Into<Cow<'static, str>>,
        source: impl Into<SourceText>,
    ) -> Result<T, Report>;

    /// Converts the error into a spanned [`Report`] without an origin name.
    fn into_spanned_mischief_anonymous(self, source: impl Into<SourceText>) -> Result<T, Report>;
}

#[cfg(feature = "std")]
impl<T, E> IntoSpannedMischief<T> for Result<T, E>
where
    E: ISpanError,
{
    fn into_spanned_mischief(
        self,
        origin: impl Into<Cow<'static, str>>,
        source: impl Into<SourceText>,
    ) -> Result<T, Report> {
        self.map_err(|err| {
            Report::new(err.into_spanned_diagnosis(source.into(), Some(origin.into())))
        })
    }

    fn into_spanned_mischief_anonymous(self, source: impl Into<SourceText>) -> Result<T, Report> {
        self.map_err(|err| Report::new(err.into_spanned_diagnosis(source.into(), None)))
    }
}

/// Converts a `Result` using an explicit stateless [`ISpanPlugin`] adapter.
#[cfg(feature = "std")]
pub trait IntoSpannedWith<T, E> {
    /// Converts the error using plugin `P` with an explicit origin name.
    fn into_spanned_with<P>(
        self,
        origin: impl Into<Cow<'static, str>>,
        source: impl Into<SourceText>,
    ) -> Result<T, Report>
    where
        P: ISpanPlugin<E>;

    /// Converts the error using plugin `P` without an origin name.
    fn into_spanned_with_anonymous<P>(self, source: impl Into<SourceText>) -> Result<T, Report>
    where
        P: ISpanPlugin<E>;
}

#[cfg(feature = "std")]
impl<T, E> IntoSpannedWith<T, E> for Result<T, E> {
    fn into_spanned_with<P>(
        self,
        origin: impl Into<Cow<'static, str>>,
        source: impl Into<SourceText>,
    ) -> Result<T, Report>
    where
        P: ISpanPlugin<E>,
    {
        self.map_err(|err| {
            Report::new(P::into_spanned_diagnosis(
                err,
                source.into(),
                Some(origin.into()),
            ))
        })
    }

    fn into_spanned_with_anonymous<P>(self, source: impl Into<SourceText>) -> Result<T, Report>
    where
        P: ISpanPlugin<E>,
    {
        self.map_err(|err| Report::new(P::into_spanned_diagnosis(err, source.into(), None)))
    }
}

/// Trait for attaching additional diagnosis context to existing errors.
///
/// These methods allow callers to extend an error chain with
/// higher-level context while preserving the original cause.
pub trait WrapErr<D, T> {
    /// Attaches a context message to the error if the result is `Err`.
    ///
    /// The message becomes a new diagnosis layer above the original error.
    fn wrap_err(self, msg: D) -> Result<T, Report>;

    /// Lazily attaches a context message to the error if the result is `Err`.
    ///
    /// The provided closure is evaluated only when an error occurs.
    fn wrap_err_with<F>(self, msg: F) -> Result<T, Report>
    where
        F: FnOnce() -> D;
}

/// Internal helper used to attach contextual diagnoses.
fn wrap_inner<D>(mut e: Report, msg: D) -> Report
where
    D: Display + 'static,
{
    let mut msg = Some(msg);
    let any: &mut dyn core::any::Any = &mut msg;

    let placeholder = MischiefError::builder("");
    let inner_error = core::mem::replace(&mut e.inner.error, placeholder.build());

    let wrapped = if let Some(report) = any.downcast_mut::<Option<Report>>() {
        let report = report
            .take()
            .expect("report wrap message should be present");
        report.inner.error.append_source(inner_error)
    } else if let Some(error) = any.downcast_mut::<Option<MischiefError>>() {
        let error = error.take().expect("error wrap message should be present");
        error.append_source(inner_error)
    } else if let Some(text) = any.downcast_mut::<Option<&'static str>>() {
        let text = text
            .take()
            .expect("static str wrap message should be present");
        MischiefError::builder(text).source(inner_error).build()
    } else if let Some(text) = any.downcast_mut::<Option<String>>() {
        let text = text.take().expect("string wrap message should be present");
        MischiefError::builder(text).source(inner_error).build()
    } else if let Some(text) = any.downcast_mut::<Option<Cow<'static, str>>>() {
        let text = text.take().expect("cow wrap message should be present");
        MischiefError::builder(text).source(inner_error).build()
    } else {
        let message = msg.expect("original wrap message should be present");
        MischiefError::builder(message.to_string())
            .source(inner_error)
            .build()
    };

    e.inner.error = wrapped;
    e
}

impl<D, T> WrapErr<D, T> for Result<T, Report>
where
    D: Display + 'static,
{
    fn wrap_err(self, msg: D) -> Self { self.wrap_err_with(|| msg) }

    fn wrap_err_with<F>(self, msg: F) -> Self
    where
        F: FnOnce() -> D,
    {
        match self {
            Err(e) => Err(wrap_inner(e, msg())),
            Ok(v) => Ok(v),
        }
    }
}
