//! Customizable, `no_std + alloc` source code span and snippet rendering.
//!
//! `gloss` separates the diagnostic span data model ([`SourceSpan`],
//! [`Annotation`], [`SourceText`], [`Snippet`]) from presentation ([`Decor`],
//! [`ISnippetTheme`], [`IHighlighter`], [`RenderOptions`],
//! [`SnippetRenderer`]).

#![cfg_attr(not(feature = "std"), no_std)]

extern crate alloc;

pub mod decor;
pub mod render;
pub mod source;
pub mod span;
pub mod theme;

pub use decor::{Decor, IDecor};
pub use render::{RenderOptions, SnippetRenderer};
pub use source::{Snippet, SourceText};
pub use span::{Annotation, AnnotationKind, SourceSpan};
#[cfg(feature = "color")]
pub use theme::AnsiTheme;
pub use theme::{IHighlighter, ISnippetTheme, NoHighlight, PlainTheme};
