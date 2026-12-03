//! Renderers for owned, styled, and lazy tree structures.

use alloc::string::String;
use alloc::vec::Vec;
use core::fmt::{self, Display};
use core::iter::Peekable;

use crate::protocol::{
    IIndent, ILazyTree, IOwnedTree, IStyledOwnedTree, ITreeContent, Layer, Line,
};

#[cfg(feature = "textwrap")]
#[derive(Default)]
struct WrapScratch {
    initial: String,
    subsequent: String,
}

#[cfg(not(feature = "textwrap"))]
struct WrapScratch;

impl WrapScratch {
    #[cfg(feature = "textwrap")]
    const fn new() -> Self {
        Self {
            initial: String::new(),
            subsequent: String::new(),
        }
    }

    #[cfg(not(feature = "textwrap"))]
    const fn new() -> Self { Self }
}

struct OwnedFrame<'a, T: IOwnedTree + 'a> {
    iter: Peekable<T::Leaves<'a>>,
    prefix_len: usize,
    is_first: bool,
}

struct StyledFrame<'a, 'b, T: IStyledOwnedTree + 'a, I: IIndent> {
    iter: Peekable<T::Leaves<'a>>,
    prefix_len: usize,
    is_first: bool,
    indent: &'b I,
}

struct LazyFrame<T: ILazyTree> {
    iter: Peekable<T::Leaves>,
    prefix_len: usize,
    is_first: bool,
}

/// Renderer for trees implementing [`IOwnedTree`].
///
/// Traverses the tree in depth-first pre-order using an iterative stack and
/// a single reusable prefix buffer. The indentation style is fixed for the
/// entire tree via `indent`.
///
/// # Examples
///
/// ```
/// use arbor::indents::UnicodeIndent;
/// use arbor::renders::OwnedRender;
/// use arbor::tree;
///
/// let t = tree!("root" => ["a", "b"]);
/// let rendered = OwnedRender::new(&t, UnicodeIndent).to_string();
/// assert_eq!(rendered, "root\n├── a\n╰── b\n");
/// ```
#[derive(Debug, Clone, Copy)]
pub struct OwnedRender<'a, I, T> {
    /// Root tree node to render.
    pub tree: &'a T,

    /// Indentation style used for all nodes.
    pub indent: I,

    /// Wrapping width used when the `textwrap` feature is enabled (`0` disables
    /// wrapping).
    #[cfg(feature = "textwrap")]
    pub width: usize,
}

impl<'a, I, T> OwnedRender<'a, I, T> {
    /// Creates a new [`OwnedRender`] with wrapping disabled (`width = 0`).
    ///
    /// # Arguments
    ///
    /// * `tree` - Root tree node to render.
    /// * `indent` - Indentation style used for all nodes.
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
    pub const fn new(tree: &'a T, indent: I) -> Self {
        Self {
            tree,
            indent,
            #[cfg(feature = "textwrap")]
            width: 0,
        }
    }

    /// Sets the maximum line width for wrapping (`0` disables wrapping).
    ///
    /// # Arguments
    ///
    /// * `width` - Target line width in columns.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::indents::UnicodeIndent;
    /// use arbor::renders::OwnedRender;
    /// use arbor::tree;
    ///
    /// let t = tree!("hello world");
    /// let rendered = OwnedRender::new(&t, UnicodeIndent)
    ///     .with_width(5)
    ///     .to_string();
    /// assert_eq!(rendered, "hello\nworld\n");
    /// ```
    #[cfg(feature = "textwrap")]
    pub const fn with_width(mut self, width: usize) -> Self {
        self.width = width;
        self
    }
}

impl<I, T> Display for OwnedRender<'_, I, T>
where
    I: IIndent,
    T: IOwnedTree,
    T::Leaf: IOwnedTree<Leaf = T::Leaf>,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut scratch = WrapScratch::new();
        let mut prefix = String::new();
        let mut stack: Vec<OwnedFrame<'_, T::Leaf>> = Vec::new();
        #[cfg(feature = "textwrap")]
        let width = self.width;

        render_content(
            f,
            self.tree,
            Layer::Root,
            &prefix,
            &self.indent,
            #[cfg(feature = "textwrap")]
            width,
            &mut scratch,
        )?;

        let mut root_iter = self.tree.leaves().peekable();
        let mut root_first = true;
        while let Some(child) = root_iter.next() {
            let layer = next_layer(root_first, root_iter.peek().is_none());
            root_first = false;

            render_content(
                f,
                child,
                layer,
                &prefix,
                &self.indent,
                #[cfg(feature = "textwrap")]
                width,
                &mut scratch,
            )?;

            let mut grandchildren = child.leaves().peekable();
            if grandchildren.peek().is_some() {
                let saved_len = prefix.len();
                prefix.push_str(self.indent.get_indent(layer, Line::Other));
                stack.push(OwnedFrame {
                    iter: grandchildren,
                    prefix_len: saved_len,
                    is_first: true,
                });
                drain_owned_stack(
                    f,
                    &mut stack,
                    &mut prefix,
                    &self.indent,
                    #[cfg(feature = "textwrap")]
                    width,
                    &mut scratch,
                )?;
            }
        }

        Ok(())
    }
}

fn drain_owned_stack<'a, I, L>(
    f: &mut fmt::Formatter<'_>,
    stack: &mut Vec<OwnedFrame<'a, L>>,
    prefix: &mut String,
    indent: &I,
    #[cfg(feature = "textwrap")] width: usize,
    scratch: &mut WrapScratch,
) -> fmt::Result
where
    I: IIndent,
    L: IOwnedTree<Leaf = L> + 'a,
{
    while let Some(frame) = stack.last_mut() {
        if let Some(leaf) = frame.iter.next() {
            let layer = next_layer(frame.is_first, frame.iter.peek().is_none());
            frame.is_first = false;

            render_content(
                f,
                leaf,
                layer,
                prefix,
                indent,
                #[cfg(feature = "textwrap")]
                width,
                scratch,
            )?;

            let mut children = leaf.leaves().peekable();
            if children.peek().is_some() {
                let saved_len = prefix.len();
                prefix.push_str(indent.get_indent(layer, Line::Other));
                stack.push(OwnedFrame {
                    iter: children,
                    prefix_len: saved_len,
                    is_first: true,
                });
            }
        } else if let Some(finished) = stack.pop() {
            prefix.truncate(finished.prefix_len);
        }
    }
    Ok(())
}

/// Renderer for styled trees implementing [`IStyledOwnedTree`].
///
/// Traverses the tree in depth-first pre-order, allowing each node to override
/// the indentation style used for its subtree. If a node does not specify an
/// indentation style, it inherits its parent's style or falls back to
/// `I::default()`.
///
/// # Examples
///
/// ```
/// use arbor::indents::{AsciiIndent, UnicodeIndent};
/// use arbor::renders::StyledOwnedRender;
/// use arbor::styled_tree;
///
/// let t = styled_tree!("root"; UnicodeIndent => ["child"]);
/// let rendered = StyledOwnedRender::new(&t).to_string();
/// assert_eq!(rendered, "root\n╰── child\n");
/// ```
#[derive(Debug, Clone, Copy)]
pub struct StyledOwnedRender<'a, T> {
    /// Root tree node to render.
    pub tree: &'a T,

    /// Wrapping width used when the `textwrap` feature is enabled (`0` disables
    /// wrapping).
    #[cfg(feature = "textwrap")]
    pub width: usize,
}

impl<'a, T> StyledOwnedRender<'a, T> {
    /// Creates a new [`StyledOwnedRender`] with wrapping disabled (`width =
    /// 0`).
    ///
    /// # Arguments
    ///
    /// * `tree` - Root tree node to render.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::indents::UnicodeIndent;
    /// use arbor::renders::StyledOwnedRender;
    /// use arbor::styled_tree;
    ///
    /// let t = styled_tree!("root"; UnicodeIndent => ["child"]);
    /// assert_eq!(
    ///     StyledOwnedRender::new(&t).to_string(),
    ///     "root\n╰── child\n"
    /// );
    /// ```
    pub const fn new(tree: &'a T) -> Self {
        Self {
            tree,
            #[cfg(feature = "textwrap")]
            width: 0,
        }
    }

    /// Sets the maximum line width for wrapping (`0` disables wrapping).
    ///
    /// # Arguments
    ///
    /// * `width` - Target line width in columns.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::indents::UnicodeIndent;
    /// use arbor::renders::StyledOwnedRender;
    /// use arbor::styled_tree;
    ///
    /// let t = styled_tree!("hello world"; UnicodeIndent);
    /// assert_eq!(
    ///     StyledOwnedRender::new(&t).with_width(5).to_string(),
    ///     "hello\nworld\n"
    /// );
    /// ```
    #[cfg(feature = "textwrap")]
    pub const fn with_width(mut self, width: usize) -> Self {
        self.width = width;
        self
    }
}

impl<I, T> Display for StyledOwnedRender<'_, T>
where
    I: IIndent + Default,
    T: IStyledOwnedTree<Indent = I>,
    T::Leaf: IStyledOwnedTree<Indent = I, Leaf = T::Leaf>,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut scratch = WrapScratch::new();
        let mut prefix = String::new();
        let mut stack: Vec<StyledFrame<'_, '_, T::Leaf, I>> = Vec::new();
        #[cfg(feature = "textwrap")]
        let width = self.width;

        let default_indent = I::default();
        let root_indent = self.tree.indent().unwrap_or(&default_indent);

        render_content(
            f,
            self.tree,
            Layer::Root,
            &prefix,
            root_indent,
            #[cfg(feature = "textwrap")]
            width,
            &mut scratch,
        )?;

        let mut root_iter = self.tree.leaves().peekable();
        let mut root_first = true;
        while let Some(child) = root_iter.next() {
            let layer = next_layer(root_first, root_iter.peek().is_none());
            root_first = false;

            render_content(
                f,
                child,
                layer,
                &prefix,
                root_indent,
                #[cfg(feature = "textwrap")]
                width,
                &mut scratch,
            )?;

            let mut grandchildren = child.leaves().peekable();
            if grandchildren.peek().is_some() {
                let saved_len = prefix.len();
                prefix.push_str(root_indent.get_indent(layer, Line::Other));
                let child_indent = child.indent().unwrap_or(root_indent);
                stack.push(StyledFrame {
                    iter: grandchildren,
                    prefix_len: saved_len,
                    is_first: true,
                    indent: child_indent,
                });
                drain_styled_stack(
                    f,
                    &mut stack,
                    &mut prefix,
                    #[cfg(feature = "textwrap")]
                    width,
                    &mut scratch,
                )?;
            }
        }

        Ok(())
    }
}

fn drain_styled_stack<'a, 'b, I, L>(
    f: &mut fmt::Formatter<'_>,
    stack: &mut Vec<StyledFrame<'a, 'b, L, I>>,
    prefix: &mut String,
    #[cfg(feature = "textwrap")] width: usize,
    scratch: &mut WrapScratch,
) -> fmt::Result
where
    I: IIndent + 'b,
    L: IStyledOwnedTree<Indent = I, Leaf = L> + 'a,
    'a: 'b,
{
    while let Some(frame) = stack.last_mut() {
        if let Some(leaf) = frame.iter.next() {
            let layer = next_layer(frame.is_first, frame.iter.peek().is_none());
            frame.is_first = false;
            let frame_indent = frame.indent;

            render_content(
                f,
                leaf,
                layer,
                prefix,
                frame_indent,
                #[cfg(feature = "textwrap")]
                width,
                scratch,
            )?;

            let mut children = leaf.leaves().peekable();
            if children.peek().is_some() {
                let saved_len = prefix.len();
                prefix.push_str(frame_indent.get_indent(layer, Line::Other));
                let child_indent = leaf.indent().unwrap_or(frame_indent);
                stack.push(StyledFrame {
                    iter: children,
                    prefix_len: saved_len,
                    is_first: true,
                    indent: child_indent,
                });
            }
        } else if let Some(finished) = stack.pop() {
            prefix.truncate(finished.prefix_len);
        }
    }
    Ok(())
}

/// Renderer for trees implementing [`ILazyTree`].
///
/// Traverses the tree in depth-first pre-order, calling [`ILazyTree::leaves`]
/// at most once per visited node and streaming child iterators without
/// collecting sibling vectors.
///
/// # Examples
///
/// ```
/// use arbor::indents::UnicodeIndent;
/// use arbor::protocol::{ILazyTree, ITreeContent};
/// use arbor::renders::LazyRender;
///
/// struct Node(&'static str, usize);
///
/// impl ITreeContent for Node {
///     fn content(&self) -> impl AsRef<str> { self.0 }
/// }
///
/// impl ILazyTree for Node {
///     type Leaf = Self;
///     type Leaves = core::option::IntoIter<Self>;
///     fn leaves(&self) -> Self::Leaves {
///         if self.1 > 0 {
///             Some(Node("child", self.1 - 1)).into_iter()
///         } else {
///             None.into_iter()
///         }
///     }
/// }
///
/// let rendered = LazyRender::new(Node("root", 1), UnicodeIndent).to_string();
/// assert_eq!(rendered, "root\n╰── child\n");
/// ```
#[derive(Debug, Clone, Copy)]
pub struct LazyRender<I, T> {
    /// Root tree node to render.
    pub tree: T,

    /// Indentation style used for rendering.
    pub indent: I,

    /// Wrapping width used when the `textwrap` feature is enabled (`0` disables
    /// wrapping).
    #[cfg(feature = "textwrap")]
    pub width: usize,
}

impl<I, T> LazyRender<I, T> {
    /// Creates a new [`LazyRender`] with wrapping disabled (`width = 0`).
    ///
    /// # Arguments
    ///
    /// * `tree` - Root tree node to render.
    /// * `indent` - Indentation style used for rendering.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::indents::UnicodeIndent;
    /// use arbor::protocol::{ILazyTree, ITreeContent};
    /// use arbor::renders::LazyRender;
    ///
    /// struct Leaf(&'static str);
    /// impl ITreeContent for Leaf {
    ///     fn content(&self) -> impl AsRef<str> { self.0 }
    /// }
    /// impl ILazyTree for Leaf {
    ///     type Leaf = Self;
    ///     type Leaves = core::iter::Empty<Self>;
    ///     fn leaves(&self) -> Self::Leaves { core::iter::empty() }
    /// }
    ///
    /// assert_eq!(
    ///     LazyRender::new(Leaf("root"), UnicodeIndent).to_string(),
    ///     "root\n"
    /// );
    /// ```
    pub const fn new(tree: T, indent: I) -> Self {
        Self {
            tree,
            indent,
            #[cfg(feature = "textwrap")]
            width: 0,
        }
    }

    /// Sets the maximum line width for wrapping (`0` disables wrapping).
    ///
    /// # Arguments
    ///
    /// * `width` - Target line width in columns.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::indents::UnicodeIndent;
    /// use arbor::protocol::{ILazyTree, ITreeContent};
    /// use arbor::renders::LazyRender;
    ///
    /// struct Leaf(&'static str);
    /// impl ITreeContent for Leaf {
    ///     fn content(&self) -> impl AsRef<str> { self.0 }
    /// }
    /// impl ILazyTree for Leaf {
    ///     type Leaf = Self;
    ///     type Leaves = core::iter::Empty<Self>;
    ///     fn leaves(&self) -> Self::Leaves { core::iter::empty() }
    /// }
    ///
    /// assert_eq!(
    ///     LazyRender::new(Leaf("hello world"), UnicodeIndent)
    ///         .with_width(5)
    ///         .to_string(),
    ///     "hello\nworld\n"
    /// );
    /// ```
    #[cfg(feature = "textwrap")]
    pub const fn with_width(mut self, width: usize) -> Self {
        self.width = width;
        self
    }
}

impl<I, T> Display for LazyRender<I, T>
where
    I: IIndent,
    T: ILazyTree,
    T::Leaf: ILazyTree<Leaf = T::Leaf>,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut scratch = WrapScratch::new();
        let mut prefix = String::new();
        let mut stack: Vec<LazyFrame<T::Leaf>> = Vec::new();
        #[cfg(feature = "textwrap")]
        let width = self.width;

        render_content(
            f,
            &self.tree,
            Layer::Root,
            &prefix,
            &self.indent,
            #[cfg(feature = "textwrap")]
            width,
            &mut scratch,
        )?;

        let mut root_iter = self.tree.leaves().peekable();
        let mut root_first = true;
        while let Some(child) = root_iter.next() {
            let layer = next_layer(root_first, root_iter.peek().is_none());
            root_first = false;

            render_content(
                f,
                &child,
                layer,
                &prefix,
                &self.indent,
                #[cfg(feature = "textwrap")]
                width,
                &mut scratch,
            )?;

            let mut grandchildren = child.leaves().peekable();
            if grandchildren.peek().is_some() {
                let saved_len = prefix.len();
                prefix.push_str(self.indent.get_indent(layer, Line::Other));
                stack.push(LazyFrame {
                    iter: grandchildren,
                    prefix_len: saved_len,
                    is_first: true,
                });
                drain_lazy_stack(
                    f,
                    &mut stack,
                    &mut prefix,
                    &self.indent,
                    #[cfg(feature = "textwrap")]
                    width,
                    &mut scratch,
                )?;
            }
        }

        Ok(())
    }
}

fn drain_lazy_stack<I, L>(
    f: &mut fmt::Formatter<'_>,
    stack: &mut Vec<LazyFrame<L>>,
    prefix: &mut String,
    indent: &I,
    #[cfg(feature = "textwrap")] width: usize,
    scratch: &mut WrapScratch,
) -> fmt::Result
where
    I: IIndent,
    L: ILazyTree<Leaf = L>,
{
    while let Some(frame) = stack.last_mut() {
        if let Some(leaf) = frame.iter.next() {
            let layer = next_layer(frame.is_first, frame.iter.peek().is_none());
            frame.is_first = false;

            render_content(
                f,
                &leaf,
                layer,
                prefix,
                indent,
                #[cfg(feature = "textwrap")]
                width,
                scratch,
            )?;

            let mut children = leaf.leaves().peekable();
            if children.peek().is_some() {
                let saved_len = prefix.len();
                prefix.push_str(indent.get_indent(layer, Line::Other));
                stack.push(LazyFrame {
                    iter: children,
                    prefix_len: saved_len,
                    is_first: true,
                });
            }
        } else if let Some(finished) = stack.pop() {
            prefix.truncate(finished.prefix_len);
        }
    }
    Ok(())
}

#[inline]
const fn next_layer(is_first: bool, is_last: bool) -> Layer {
    if is_last {
        Layer::Bottom
    } else if is_first {
        Layer::Top
    } else {
        Layer::Middle
    }
}

/// Renders the textual content of a node without line wrapping.
fn render_content_no_wrap<I, T>(
    f: &mut fmt::Formatter<'_>,
    node: &T,
    layer: Layer,
    prefix: &str,
    indent: &I,
) -> fmt::Result
where
    I: IIndent,
    T: ITreeContent + ?Sized,
{
    let content = node.content();
    let text = content.as_ref();
    if text.is_empty() {
        f.write_str(prefix)?;
        f.write_str(indent.get_indent(layer, Line::First))?;
        return f.write_str("\n");
    }

    for (line_index, line) in text.lines().enumerate() {
        f.write_str(prefix)?;
        f.write_str(indent.get_indent(
            layer,
            if line_index == 0 {
                Line::First
            } else {
                Line::Other
            },
        ))?;
        f.write_str(line)?;
        f.write_str("\n")?;
    }

    Ok(())
}

/// Renders the textual content of a node with optional line wrapping.
fn render_content<I, T>(
    f: &mut fmt::Formatter<'_>,
    node: &T,
    layer: Layer,
    prefix: &str,
    indent: &I,
    #[cfg(feature = "textwrap")] width: usize,
    scratch: &mut WrapScratch,
) -> fmt::Result
where
    I: IIndent,
    T: ITreeContent + ?Sized,
{
    #[cfg(not(feature = "textwrap"))]
    {
        let _ = scratch;
        render_content_no_wrap(f, node, layer, prefix, indent)
    }

    #[cfg(feature = "textwrap")]
    if width == 0 {
        render_content_no_wrap(f, node, layer, prefix, indent)
    } else {
        scratch.initial.clear();
        scratch.initial.push_str(prefix);
        scratch
            .initial
            .push_str(indent.get_indent(layer, Line::First));

        scratch.subsequent.clear();
        scratch.subsequent.push_str(prefix);
        scratch
            .subsequent
            .push_str(indent.get_indent(layer, Line::Other));

        let wrap_option = textwrap::Options::new(width)
            .initial_indent(&scratch.initial)
            .subsequent_indent(&scratch.subsequent);

        for line in textwrap::wrap(node.content().as_ref(), &wrap_option) {
            f.write_str(&line)?;
            f.write_str("\n")?;
        }
        Ok(())
    }
}
