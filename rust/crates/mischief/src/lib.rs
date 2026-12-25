//! Structured diagnostics with optional metadata, layered source chains,
//! macros, and terminal rendering.
//!
//! The crate facade re-exports the library-facing diagnostic model from
//! `mischief-api`, adds reporting and feature-selected rendering, and keeps
//! existing public paths available. The minimum supported Rust version is
//! 1.85.
//!
//! # Quick Start
//!
//! ```
//! use mischief::{IDiagnosis, MischiefError, Report, Result, WrapErr};
//!
//! let diagnosis = MischiefError::builder("parse failed")
//!     .code("E_PARSE")
//!     .help("check the input")
//!     .build();
//! let result: Result<()> = Err(Report::new(diagnosis)).wrap_err("load config");
//! let report = result.expect_err("the result should be an error");
//!
//! assert_eq!(report.error().description(), "load config");
//! #[cfg(feature = "std")]
//! assert_eq!(
//!     report.error().source().and_then(|source| source.code()),
//!     Some("E_PARSE")
//! );
//! ```
//!
//! # Macros
//!
//! [`mischief!`] constructs a [`Report`] with formatting and metadata.
//! [`bail!`] returns it immediately, while [`ensure!`] returns it only when a
//! condition is false. `bail!` and `ensure!` are available independently of the
//! `macros` feature.
//!
//! ```
//! use mischief::{IDiagnosis, Result, ensure, mischief};
//!
//! let report = mischief!("connect to {}", "db", code = "E_CONNECT", help = "retry");
//! assert_eq!(report.error().description(), "connect to db");
//! #[cfg(feature = "std")]
//! assert_eq!(report.error().code(), Some("E_CONNECT"));
//!
//! fn validate(ok: bool) -> Result<()> {
//!     ensure!(ok, "invalid input", code = "E_INPUT");
//!     Ok(())
//! }
//! assert!(validate(false).is_err());
//! ```
//!
//! # Derived Diagnoses
//!
//! The optional `IDiagnosis` derive implements the trait for named-field and
//! tuple structs. Metadata may be static or read directly from fields marked
//! with `#[diagnosis(description)]` and `#[diagnosis(code)]`.
//!
//! ```
//! use mischief::{IDiagnosis, MischiefError};
//!
//! #[derive(IDiagnosis)]
//! struct InputError {
//!     #[diagnosis(description)]
//!     message: String,
//!     #[diagnosis(code)]
//!     code: Option<String>,
//!     #[diagnosis(source)]
//!     source: Option<MischiefError>,
//! }
//!
//! let error = InputError {
//!     message: "invalid input".into(),
//!     code: Some("E_INPUT".into()),
//!     source: None,
//! };
//! assert_eq!(error.description(), "invalid input");
//! assert_eq!(error.code(), Some("E_INPUT"));
//! assert!(error.source().is_none());
//! ```
//!
//! Enums may define defaults and override them per variant:
//!
//! ```
//! use mischief::IDiagnosis;
//!
//! #[derive(IDiagnosis)]
//! #[diagnosis(description = "invalid input", code = "E_INPUT")]
//! enum InputError {
//!     Missing,
//!     Invalid(#[diagnosis(description)] String),
//! }
//!
//! assert_eq!(InputError::Missing.code(), Some("E_INPUT"));
//! assert_eq!(InputError::Invalid("name".into()).description(), "name");
//! ```
//!
//! Description strings can interpolate fields with thiserror-style syntax.
//! `description()` returns the raw template, while renderers use
//! [`IDiagnosis::fmt_description`] for the formatted text.
//!
//! ```
//! use mischief::{DescriptionDisplay, IDiagnosis};
//!
//! #[derive(Debug, IDiagnosis)]
//! #[diagnosis(display)]
//! enum PitchError {
//!     #[diagnosis(description = "Unknown pitch: {0}")]
//!     Unknown(char),
//! }
//!
//! let error = PitchError::Unknown('H');
//! assert_eq!(error.description(), "Unknown pitch: {0}");
//! assert_eq!(error.to_string(), "Unknown pitch: H");
//! assert_eq!(
//!     format!("{}", DescriptionDisplay(&error)),
//!     "Unknown pitch: H"
//! );
//! ```
//!
//! Add `display` and `error` to generate rendering and the standard error
//! trait. `from` generates an independent conversion for one field.
//!
//! ```
//! use mischief::IDiagnosis;
//!
//! #[derive(Debug, IDiagnosis)]
//! #[diagnosis(display, error, description = "I/O error")]
//! enum FileError {
//!     #[diagnosis(transparent(foreign))]
//!     Io(#[diagnosis(from)] std::io::Error),
//!     #[diagnosis(description = "missing file")]
//!     Missing,
//! }
//!
//! let error = FileError::from(std::io::Error::other("read failed"));
//! assert_eq!(error.to_string(), "read failed");
//! let report = error.into_report();
//! assert_eq!(report.error().description(), "read failed");
//! assert!(report.downcast_ref::<std::io::Error>().is_some());
//! ```
//!
//! Use `transparent` for an inner type implementing both [`IDiagnosis`] and
//! [`core::error::Error`]. Use `transparent(foreign)` for a foreign error. Both
//! forms forward `Display` and `Error::source()` and omit the wrapper node from
//! [`Report`]. A foreign-transparent variant without an enum-level
//! `description` uses its variant name for [`IDiagnosis::description`], while
//! formatted descriptions still forward to the inner error's `Display`.
//!
//! # Foreign Errors
//!
//! Foreign errors retain their concrete root type for downcasting while their
//! source chain is represented by descriptions. Foreign roots must be
//! `Error + Send + Sync + 'static`.
//!
//! ```
//! use core::fmt;
//!
//! use mischief::MischiefError;
//!
//! #[derive(Debug)]
//! struct Timeout;
//!
//! impl fmt::Display for Timeout {
//!     fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { f.write_str("timeout") }
//! }
//!
//! impl core::error::Error for Timeout {}
//!
//! let error = MischiefError::builder("request failed")
//!     .source_error(Timeout)
//!     .build();
//! assert!(error.downcast_ref::<Timeout>().is_some());
//! ```
//!
//! # Features
//!
//! | Feature | Effect |
//! | --- | --- |
//! | `std` | Enables the verbose tree renderer and backtrace support foundations. |
//! | `fancy` | Enables color, hyperlinks, Unicode trees, and text wrapping; implies `std`. |
//! | `macros` | Re-exports `mischief!`. The `IDiagnosis` derive, `bail!`, and `ensure!` are always available. |
//! | `backtrace` | Adds debug-build backtraces to verbose reports; implies `std`. |
//! | `textwrap-*` | Selects text-wrapping backend behavior. |
//!
//! Without `std`, [`Report`] uses the simple renderer and prints descriptions
//! only, and [`MischiefError`] stores only `description` and `source`
//! (omitting `code`, `severity`, `help`, and `url` to reduce memory usage). The
//! facade always uses `alloc`; the lower-level `mischief-core` crate exposes
//! `alloc` as an optional feature.
//!
//! # Crate Layers
//!
//! - `mischief-api` contains the library-facing traits, diagnostic types, and
//!   `IDiagnosis` derive.
//! - `mischief-core` contains the diagnostic trait, metadata types, source
//!   nodes, error conversion, and simple renderer.
//! - `mischief-render` contains the verbose tree renderer and optional styling.
//! - `mischief-macros` contains `mischief!`, `bail!`, `ensure!`, and the
//!   `IDiagnosis` derive.
//! - `mischief` re-exports the public API and selects the renderer by feature.
#![allow(clippy::unwrap_used, reason = "This crate is for error handling.")]
#![cfg_attr(not(feature = "std"), no_std)]
#[allow(
    unused_extern_crates,
    reason = "The self alias keeps generated macro paths valid when expanded in this crate."
)]
extern crate self as mischief;

pub use mischief_api::*;
pub use mischief_macros::{bail, ensure};

pub use crate::report::{IntoMischief, Report, Result, WrapErr};
#[cfg(feature = "std")]
pub use crate::report::{IntoSpannedMischief, IntoSpannedWith};
pub(crate) mod report;
#[cfg(feature = "macros")]
pub use mischief_macros::mischief;
pub mod render;
pub use render::*;
