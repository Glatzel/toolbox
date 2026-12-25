use std::borrow::Cow;

use gloss::{Snippet, SourceText};
use mischief::{ISpanPlugin, MischiefError, Report, Result};
use toml_edit::{DocumentMut, TomlError};

/// Stateless [`ISpanPlugin`] adapter for [`toml_edit::TomlError`].
#[derive(Debug, Default, Clone, Copy)]
pub struct TomlEditPlugin;

impl ISpanPlugin<TomlError> for TomlEditPlugin {
    fn into_spanned_diagnosis(
        err: TomlError,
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

/// Extension trait attaching source spans to `Result<T, toml_edit::TomlError>`.
pub trait TomlEditMischiefExt<T> {
    /// Converts a `toml_edit` error into a spanned [`Report`] with an origin
    /// name.
    fn into_toml_edit_mischief(
        self,
        origin: impl Into<Cow<'static, str>>,
        source: impl Into<SourceText>,
    ) -> Result<T>;

    /// Converts a `toml_edit` error into a spanned [`Report`] without an origin
    /// name.
    fn into_toml_edit_mischief_anonymous(self, source: impl Into<SourceText>) -> Result<T>;
}

impl<T> TomlEditMischiefExt<T> for core::result::Result<T, TomlError> {
    fn into_toml_edit_mischief(
        self,
        origin: impl Into<Cow<'static, str>>,
        source: impl Into<SourceText>,
    ) -> Result<T> {
        self.map_err(|err| {
            Report::new(TomlEditPlugin::into_spanned_diagnosis(
                err,
                source.into(),
                Some(origin.into()),
            ))
        })
    }

    fn into_toml_edit_mischief_anonymous(self, source: impl Into<SourceText>) -> Result<T> {
        self.map_err(|err| {
            Report::new(TomlEditPlugin::into_spanned_diagnosis(
                err,
                source.into(),
                None,
            ))
        })
    }
}

/// Parses a [`DocumentMut`] from `input`, attaching `origin` and a code
/// snippet on error.
pub fn parse_document(
    origin: impl Into<Cow<'static, str>>,
    input: impl Into<SourceText>,
) -> Result<DocumentMut> {
    let source = input.into();
    source
        .as_str()
        .parse::<DocumentMut>()
        .into_toml_edit_mischief(origin, source)
}
