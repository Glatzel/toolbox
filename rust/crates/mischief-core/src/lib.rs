//! Core diagnostic types and the dependency-free renderer for `mischief`.

#![no_std]

#[cfg(any(feature = "alloc", test))]
extern crate alloc;

#[cfg(feature = "alloc")]
mod error;
#[cfg(feature = "alloc")]
pub use error::{
    IAsDiagnosis, IErrorSource, IForeignErrorSource, IIntoDiagnosis, MischiefError,
    MischiefErrorBuilder,
};
#[cfg(feature = "alloc")]
pub use gloss::{Annotation, AnnotationKind, Snippet, SourceSpan, SourceText};
#[cfg(feature = "alloc")]
pub use protocol::{IAsSnippets, IIntoSnippets};
#[cfg(feature = "std")]
pub use protocol::{ISpanError, ISpanPlugin};

mod protocol;
pub use protocol::{DescriptionDisplay, IDiagnosis, Severity};

mod render;
pub use render::render_diagnosis;
