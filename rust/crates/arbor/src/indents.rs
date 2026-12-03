//! Built-in indentation styles for tree rendering.

use alloc::borrow::Cow;

use crate::protocol::{IIndent, Layer, Line};

/// A fully configurable indentation style.
///
/// `UniversalIndent` exposes all `(Layer, Line)` combinations as
/// user-configurable fields, allowing complete control over how
/// tree prefixes are rendered.
///
/// # Examples
///
/// ```
/// use arbor::indents::UniversalIndent;
/// use arbor::protocol::{IIndent, Layer, Line};
///
/// let indent = UniversalIndent::default();
/// assert_eq!(indent.get_indent(Layer::Top, Line::First), "|-- ");
/// assert_eq!(indent.get_indent(Layer::Bottom, Line::First), "`-- ");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct UniversalIndent {
    /// Prefix used for the first line of the root node.
    pub root_first: Cow<'static, str>,

    /// Prefix used for continuation lines of the root node.
    pub root_other: Cow<'static, str>,

    /// Prefix used for the first line of a top layer node.
    pub top_first: Cow<'static, str>,

    /// Prefix used for continuation lines of a top layer node.
    pub top_other: Cow<'static, str>,

    /// Prefix used for the first line of a middle layer node.
    pub mid_first: Cow<'static, str>,

    /// Prefix used for continuation lines of a middle layer node.
    pub mid_other: Cow<'static, str>,

    /// Prefix used for the first line of a bottom layer node.
    pub bottom_first: Cow<'static, str>,

    /// Prefix used for continuation lines of a bottom layer node.
    pub bottom_other: Cow<'static, str>,
}

impl IIndent for UniversalIndent {
    fn get_indent(&self, layer: Layer, line: Line) -> &str {
        match (layer, line) {
            (Layer::Root, Line::First) => &self.root_first,
            (Layer::Root, Line::Other) => &self.root_other,
            (Layer::Top, Line::First) => &self.top_first,
            (Layer::Top, Line::Other) => &self.top_other,
            (Layer::Middle, Line::First) => &self.mid_first,
            (Layer::Middle, Line::Other) => &self.mid_other,
            (Layer::Bottom, Line::First) => &self.bottom_first,
            (Layer::Bottom, Line::Other) => &self.bottom_other,
        }
    }
}

impl Default for UniversalIndent {
    /// Creates a default ASCII-style indentation configuration without heap
    /// allocations.
    fn default() -> Self {
        Self {
            root_first: Cow::Borrowed(""),
            root_other: Cow::Borrowed(""),
            top_first: Cow::Borrowed("|-- "),
            top_other: Cow::Borrowed("|   "),
            mid_first: Cow::Borrowed("|-- "),
            mid_other: Cow::Borrowed("|   "),
            bottom_first: Cow::Borrowed("`-- "),
            bottom_other: Cow::Borrowed("    "),
        }
    }
}

/// A Unicode tree indentation style using box-drawing characters.
///
/// # Examples
///
/// ```
/// use arbor::indents::UnicodeIndent;
/// use arbor::renders::OwnedRender;
/// use arbor::tree;
///
/// let t = tree!("root" => ["child"]);
/// assert_eq!(
///     OwnedRender::new(&t, UnicodeIndent).to_string(),
///     "root\n╰── child\n"
/// );
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct UnicodeIndent;

impl IIndent for UnicodeIndent {
    fn get_indent(&self, layer: Layer, line: Line) -> &'static str {
        match (layer, line) {
            (Layer::Root, _) => "",
            (Layer::Middle | Layer::Top, Line::First) => "├── ",
            (Layer::Bottom, Line::First) => "╰── ",
            (Layer::Bottom, Line::Other) => "    ",
            (_, Line::Other) => "│   ",
        }
    }
}

/// A minimal indentation style using only spaces.
///
/// # Examples
///
/// ```
/// use arbor::indents::SpaceIndent;
/// use arbor::renders::OwnedRender;
/// use arbor::tree;
///
/// let t = tree!("root" => ["child"]);
/// assert_eq!(
///     OwnedRender::new(&t, SpaceIndent).to_string(),
///     "root\n    child\n"
/// );
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct SpaceIndent;

impl IIndent for SpaceIndent {
    fn get_indent(&self, layer: Layer, _line: Line) -> &'static str {
        match layer {
            Layer::Root => "",
            _ => "    ",
        }
    }
}

/// A classic ASCII tree indentation style.
///
/// # Examples
///
/// ```
/// use arbor::indents::AsciiIndent;
/// use arbor::renders::OwnedRender;
/// use arbor::tree;
///
/// let t = tree!("root" => ["child"]);
/// assert_eq!(
///     OwnedRender::new(&t, AsciiIndent).to_string(),
///     "root\n`-- child\n"
/// );
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct AsciiIndent;

impl IIndent for AsciiIndent {
    fn get_indent(&self, layer: Layer, line: Line) -> &'static str {
        match (layer, line) {
            (Layer::Root, _) => "",
            (Layer::Middle | Layer::Top, Line::First) => "|-- ",
            (Layer::Bottom, Line::First) => "`-- ",
            (Layer::Bottom, Line::Other) => "    ",
            (_, Line::Other) => "|   ",
        }
    }
}

/// A debugging indentation style that prints explicit `(Layer, Line)` markers.
///
/// # Examples
///
/// ```
/// use arbor::indents::DebugIndent;
/// use arbor::renders::OwnedRender;
/// use arbor::tree;
///
/// let t = tree!("root" => ["child"]);
/// assert_eq!(
///     OwnedRender::new(&t, DebugIndent).to_string(),
///     "[RF]root\n[BF]child\n"
/// );
/// ```
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub struct DebugIndent;

impl IIndent for DebugIndent {
    fn get_indent(&self, layer: Layer, line: Line) -> &'static str {
        match (layer, line) {
            (Layer::Root, Line::First) => "[RF]",
            (Layer::Root, Line::Other) => "[RO]",
            (Layer::Top, Line::First) => "[TF]",
            (Layer::Top, Line::Other) => "[TO]",
            (Layer::Middle, Line::First) => "[MF]",
            (Layer::Middle, Line::Other) => "[MO]",
            (Layer::Bottom, Line::First) => "[BF]",
            (Layer::Bottom, Line::Other) => "[BO]",
        }
    }
}
