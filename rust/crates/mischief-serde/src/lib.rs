//! `toml`, `toml_edit`, and `serde_json` span plugins for [`mischief`].
//!
//! Each module provides:
//! - A stateless [`mischief::ISpanPlugin`] implementation for use with
//!   [`mischief::IntoSpannedWith::into_spanned_with`],
//! - Format-specific `Result` extension traits, and
//! - One-call `from_str` / `from_path` helpers that attach source code spans
//!   while retaining the underlying parser error for `Report::downcast_ref`.

#[cfg(feature = "json")]
pub mod json;
#[cfg(feature = "toml")]
pub mod toml;
#[cfg(feature = "toml-edit")]
pub mod toml_edit;
