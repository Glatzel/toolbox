use std::borrow::Cow;
use std::path::Path;

use gloss::{Snippet, SourceSpan, SourceText};
use mischief::{ISpanPlugin, IntoMischief, MischiefError, Report, Result, WrapErr};
use serde::de::DeserializeOwned;

/// Stateless [`ISpanPlugin`] adapter for [`serde_json::Error`].
#[derive(Debug, Default, Clone, Copy)]
pub struct JsonPlugin;

impl ISpanPlugin<serde_json::Error> for JsonPlugin {
    fn into_spanned_diagnosis(
        err: serde_json::Error,
        source: SourceText,
        origin: Option<Cow<'static, str>>,
    ) -> MischiefError {
        let line = err.line();
        let column = err.column();
        let is_eof = err.is_eof();
        let is_data = err.is_data();
        let clean_msg = strip_line_col_suffix(&err.to_string()).to_string();

        let diagnosis = MischiefError::from_error_with_description(err, clean_msg.clone());
        if line == 0 {
            return diagnosis;
        }

        let span = if is_eof {
            Some(SourceSpan::point(source.len()))
        } else if is_data {
            token_span_before_column(&source, line, column)
                .or_else(|| SourceSpan::from_line_col(&source, line, column, 1))
        } else {
            SourceSpan::from_line_col(&source, line, column, 1)
        };

        if let Some(span) = span {
            let mut snippet = Snippet::new(source).with_primary(span, clean_msg);
            if let Some(origin) = origin {
                snippet = snippet.with_origin(origin);
            }
            diagnosis.with_code_span(snippet)
        } else {
            diagnosis
        }
    }
}

fn strip_line_col_suffix(msg: &str) -> &str {
    let Some(idx) = msg.rfind(" at line ") else {
        return msg;
    };
    let tail = &msg[idx + " at line ".len()..];
    let mut parts = tail.split(" column ");
    let (Some(l), Some(c), None) = (parts.next(), parts.next(), parts.next()) else {
        return msg;
    };
    if !l.is_empty()
        && !c.is_empty()
        && l.bytes().all(|b| b.is_ascii_digit())
        && c.bytes().all(|b| b.is_ascii_digit())
    {
        &msg[..idx]
    } else {
        msg
    }
}

fn token_span_before_column(source: &str, line: usize, col: usize) -> Option<SourceSpan> {
    let end_span = SourceSpan::from_line_col(source, line, col, 0)?;
    let line_start = source[..end_span.offset()]
        .rfind('\n')
        .map_or(0, |idx| idx + 1);
    let rest_of_line = source[end_span.offset()..]
        .split('\n')
        .next()
        .unwrap_or("");
    let include_closing_quote = rest_of_line.starts_with('"');
    let token_end = if include_closing_quote {
        end_span.offset() + 1
    } else {
        end_span.offset()
    };
    let prefix = source.get(line_start..token_end)?;
    if prefix.is_empty() {
        return None;
    }

    // If `serde_json` Data error points at the closing quote of a string literal,
    // highlight the whole string literal on the same line.
    if prefix.ends_with('"') && prefix.len() >= 2 {
        let bytes = prefix.as_bytes();
        let mut i = bytes.len() - 1;
        while i > 0 {
            i -= 1;
            if bytes[i] == b'"' {
                let mut backslashes = 0usize;
                let mut j = i;
                while j > 0 && bytes[j - 1] == b'\\' {
                    backslashes += 1;
                    j -= 1;
                }
                if backslashes % 2 == 0 {
                    return Some(SourceSpan::from_range(line_start + i..token_end));
                }
            }
        }
    }

    // Otherwise check if `prefix` ends with a primitive JSON token (number, bool, null).
    let prefix_before = source.get(line_start..end_span.offset())?;
    let trimmed_end = prefix_before.trim_end_matches(|c: char| {
        c.is_ascii_alphanumeric() || matches!(c, '.' | '+' | '-')
    });
    if trimmed_end.len() < prefix_before.len() {
        return Some(SourceSpan::from_range(
            line_start + trimmed_end.len()..end_span.offset(),
        ));
    }

    None
}

/// Extension trait attaching JSON source spans to `Result<T, serde_json::Error>`.
pub trait JsonMischiefExt<T> {
    /// Converts a JSON error into a spanned [`Report`] with an origin name.
    fn into_json_mischief(
        self,
        origin: impl Into<Cow<'static, str>>,
        source: impl Into<SourceText>,
    ) -> Result<T>;

    /// Converts a JSON error into a spanned [`Report`] without an origin name.
    fn into_json_mischief_anonymous(self, source: impl Into<SourceText>) -> Result<T>;
}

impl<T> JsonMischiefExt<T> for core::result::Result<T, serde_json::Error> {
    fn into_json_mischief(
        self,
        origin: impl Into<Cow<'static, str>>,
        source: impl Into<SourceText>,
    ) -> Result<T> {
        self.map_err(|err| {
            Report::new(JsonPlugin::into_spanned_diagnosis(
                err,
                source.into(),
                Some(origin.into()),
            ))
        })
    }

    fn into_json_mischief_anonymous(self, source: impl Into<SourceText>) -> Result<T> {
        self.map_err(|err| {
            Report::new(JsonPlugin::into_spanned_diagnosis(err, source.into(), None))
        })
    }
}

/// Deserializes `T` from a JSON string, attaching `origin` and a code snippet
/// on error.
pub fn from_str<T: DeserializeOwned>(
    origin: impl Into<Cow<'static, str>>,
    input: impl Into<SourceText>,
) -> Result<T> {
    let source = input.into();
    ::serde_json::from_str::<T>(&source).into_json_mischief(origin, source)
}

/// Deserializes `T` from an anonymous JSON string, attaching a code snippet on
/// error.
pub fn from_str_anonymous<T: DeserializeOwned>(input: impl Into<SourceText>) -> Result<T> {
    let source = input.into();
    ::serde_json::from_str::<T>(&source).into_json_mischief_anonymous(source)
}

/// Deserializes `T` from a JSON byte slice, attaching `origin` and a code
/// snippet when `bytes` is valid UTF-8.
pub fn from_slice<T: DeserializeOwned>(
    origin: impl Into<Cow<'static, str>>,
    bytes: &[u8],
) -> Result<T> {
    match core::str::from_utf8(bytes) {
        Ok(text) => from_str(origin, text.to_string()),
        Err(_) => ::serde_json::from_slice::<T>(bytes)
            .into_mischief()
            .wrap_err_with(|| format!("failed to parse JSON from `{}`", origin.into())),
    }
}

/// Reads a UTF-8 JSON file from `path` and deserializes `T`, attaching the
/// file path and code snippet on parse error.
pub fn from_path<T: DeserializeOwned>(path: impl AsRef<Path>) -> Result<T> {
    let path = path.as_ref();
    let origin = path.display().to_string();
    let raw = std::fs::read_to_string(path)
        .into_mischief()
        .wrap_err_with(|| format!("failed to read JSON file `{origin}`"))?;
    from_str(origin, raw)
}
