//! Renders hierarchical trees with configurable indentation and optional line
//! wrapping.
//!
//! `arbor` is `no_std` (requiring `alloc`) and supports both pre-built owned
//! trees ([`trees::OwnedTree`], [`trees::StyledOwnedTree`]) and lazily
//! generated trees ([`protocol::ILazyTree`]), as well as the [`tree!`] and
//! [`styled_tree!`] construction macros.
//!
//! # Examples
//!
//! ```
//! use arbor::indents::UnicodeIndent;
//! use arbor::renders::OwnedRender;
//! use arbor::tree;
//!
//! let t = tree!("root" => ["child 1", "child 2"]);
//! let rendered = OwnedRender::new(&t, UnicodeIndent).to_string();
//! assert_eq!(rendered, "root\n├── child 1\n╰── child 2\n");
//! ```

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

pub mod indents;
mod macros;
pub mod protocol;
pub mod renders;
pub mod trees;
