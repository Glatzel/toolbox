use std::borrow::Cow;
use std::path::Path;

use gloss::{Annotation, Snippet, SourceSpan, SourceText};
use mischief::{ISpanPlugin, IntoMischief, MischiefError, Report, Result, WrapErr};
use serde::de::DeserializeOwned;

/// Stateless [`ISpanPlugin`] adapter for [`toml::de::Error`].
#[derive(Debug, Default, Clone, Copy)]
pub struct TomlPlugin;

impl ISpanPlugin<toml::de::Error> for TomlPlugin {
    fn into_spanned_diagnosis(
        err: toml::de::Error,
        source: SourceText,
        origin: Option<Cow<'static, str>>,
    ) -> MischiefError {
        let span = err.span();
        let message = err.message().to_string();
        let diagnosis = MischiefError::from_error_with_description(err, message.clone());
        if let Some(range) = span {
            let mut snippet = Snippet::new(source).with_primary(range, message);
            if let Some(origin) = origin {
                snippet = snippet.with_origin(origin);
            }
            diagnosis.with_code_span(snippet)
        } else {
            diagnosis
        }
    }
}

/// Extension trait attaching TOML source spans to `Result<T, toml::de::Error>`.
pub trait TomlMischiefExt<T> {
    /// Converts a TOML error into a spanned [`Report`] with an origin name.
    fn into_toml_mischief(
        self,
        origin: impl Into<Cow<'static, str>>,
        source: impl Into<SourceText>,
    ) -> Result<T>;

    /// Converts a TOML error into a spanned [`Report`] without an origin name.
    fn into_toml_mischief_anonymous(self, source: impl Into<SourceText>) -> Result<T>;
}

impl<T> TomlMischiefExt<T> for core::result::Result<T, toml::de::Error> {
    fn into_toml_mischief(
        self,
        origin: impl Into<Cow<'static, str>>,
        source: impl Into<SourceText>,
    ) -> Result<T> {
        self.map_err(|err| {
            Report::new(TomlPlugin::into_spanned_diagnosis(
                err,
                source.into(),
                Some(origin.into()),
            ))
        })
    }

    fn into_toml_mischief_anonymous(self, source: impl Into<SourceText>) -> Result<T> {
        self.map_err(|err| {
            Report::new(TomlPlugin::into_spanned_diagnosis(err, source.into(), None))
        })
    }
}

/// Extension helpers for [`toml::Spanned<T>`] post-deserialization validation.
pub trait SpannedExt<T> {
    /// Returns the byte range as a [`SourceSpan`].
    fn source_span(&self) -> SourceSpan;

    /// Builds a primary [`Annotation`] over this value's span.
    fn primary_annotation(&self, label: impl Into<Cow<'static, str>>) -> Annotation {
        Annotation::primary(self.source_span()).with_label(label)
    }

    /// Builds a secondary [`Annotation`] over this value's span.
    fn secondary_annotation(&self, label: impl Into<Cow<'static, str>>) -> Annotation {
        Annotation::secondary(self.source_span()).with_label(label)
    }
}

impl<T> SpannedExt<T> for toml::Spanned<T> {
    fn source_span(&self) -> SourceSpan { SourceSpan::from_range(self.span()) }
}

/// Deserializes `T` from a TOML string, attaching `origin` and a code snippet
/// on error.
pub fn from_str<T: DeserializeOwned>(
    origin: impl Into<Cow<'static, str>>,
    input: impl Into<SourceText>,
) -> Result<T> {
    let source = input.into();
    ::toml::from_str::<T>(&source).into_toml_mischief(origin, source)
}

/// Deserializes `T` from an anonymous TOML string, attaching a code snippet on
/// error.
pub fn from_str_anonymous<T: DeserializeOwned>(input: impl Into<SourceText>) -> Result<T> {
    let source = input.into();
    ::toml::from_str::<T>(&source).into_toml_mischief_anonymous(source)
}

/// Reads a UTF-8 TOML file from `path` and deserializes `T`, attaching the
/// file path and code snippet on parse error.
pub fn from_path<T: DeserializeOwned>(path: impl AsRef<Path>) -> Result<T> {
    let path = path.as_ref();
    let origin = path.display().to_string();
    let raw = std::fs::read_to_string(path)
        .into_mischief()
        .wrap_err_with(|| format!("failed to read TOML file `{origin}`"))?;
    from_str(origin, raw)
}
