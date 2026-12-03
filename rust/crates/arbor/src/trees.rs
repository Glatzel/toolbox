//! Owned in-memory tree node types.

use alloc::vec::Vec;

use crate::protocol::{IIndent, IOwnedTree, IStyledOwnedTree, ITreeContent};

/// A simple owned tree node.
///
/// Each node stores textual content and a collection of child nodes.
/// The generic parameter `D` represents the node content type and must
/// implement [`AsRef<str>`], allowing `String`, `&str`, or `Cow<str>`.
///
/// # Examples
///
/// ```
/// use arbor::indents::UnicodeIndent;
/// use arbor::renders::OwnedRender;
/// use arbor::trees::OwnedTree;
///
/// let tree = OwnedTree::new("foo").with_leaves(["bar", "baz"]);
/// let rendered = OwnedRender::new(&tree, UnicodeIndent).to_string();
/// assert_eq!(rendered, "foo\n├── bar\n╰── baz\n");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct OwnedTree<D: AsRef<str>> {
    content: D,
    leaves: Vec<Self>,
}

impl<D: AsRef<str>> ITreeContent for OwnedTree<D> {
    fn content(&self) -> impl AsRef<str> {
        self.content.as_ref()
    }
}

impl<D: AsRef<str>> IOwnedTree for OwnedTree<D> {
    type Leaf = Self;

    type Leaves<'a>
        = core::slice::Iter<'a, Self::Leaf>
    where
        Self: 'a;

    fn leaves(&self) -> Self::Leaves<'_> {
        self.leaves.iter()
    }
}

impl<D: AsRef<str>> OwnedTree<D> {
    /// Creates a new tree node with no children.
    ///
    /// # Arguments
    ///
    /// * `content` - Textual content stored in this node.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::trees::OwnedTree;
    ///
    /// let node = OwnedTree::new("root");
    /// assert_eq!(*node.content(), "root");
    /// assert!(node.leaves().is_empty());
    /// ```
    pub const fn new(content: D) -> Self {
        Self {
            content,
            leaves: Vec::new(),
        }
    }

    /// Returns a shared reference to the node's content.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::trees::OwnedTree;
    ///
    /// let node = OwnedTree::new("hello");
    /// assert_eq!(*node.content(), "hello");
    /// ```
    pub const fn content(&self) -> &D {
        &self.content
    }

    /// Returns a mutable reference to the node's content.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::trees::OwnedTree;
    ///
    /// let mut node = OwnedTree::new("hello");
    /// *node.content_mut() = "world";
    /// assert_eq!(*node.content(), "world");
    /// ```
    pub const fn content_mut(&mut self) -> &mut D {
        &mut self.content
    }

    /// Returns a slice of the node's direct children.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::trees::OwnedTree;
    ///
    /// let node = OwnedTree::new("root").with_leaves(["a", "b"]);
    /// assert_eq!(node.leaves().len(), 2);
    /// ```
    pub fn leaves(&self) -> &[Self] {
        &self.leaves
    }

    /// Returns a mutable reference to the vector of direct children.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::trees::OwnedTree;
    ///
    /// let mut node = OwnedTree::new("root").with_leaves(["a", "b"]);
    /// node.leaves_mut().pop();
    /// assert_eq!(node.leaves().len(), 1);
    /// ```
    pub const fn leaves_mut(&mut self) -> &mut Vec<Self> {
        &mut self.leaves
    }

    /// Replaces the node's children with `leaves` and returns the modified node.
    ///
    /// # Arguments
    ///
    /// * `leaves` - Iterable of items convertible into `OwnedTree<D>`.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::trees::OwnedTree;
    ///
    /// let node = OwnedTree::new("root").with_leaves(["a", "b"]);
    /// assert_eq!(node.leaves().len(), 2);
    /// ```
    pub fn with_leaves<L, T>(mut self, leaves: L) -> Self
    where
        L: IntoIterator<Item = T>,
        T: Into<Self>,
    {
        self.leaves = leaves.into_iter().map(Into::into).collect();
        self
    }

    /// Appends a single child node in builder style and returns the modified node.
    ///
    /// # Arguments
    ///
    /// * `leaf` - Child node or content convertible into `OwnedTree<D>`.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::trees::OwnedTree;
    ///
    /// let node = OwnedTree::new("root").with_leaf("a").with_leaf("b");
    /// assert_eq!(node.leaves().len(), 2);
    /// ```
    pub fn with_leaf<T>(mut self, leaf: T) -> Self
    where
        T: Into<Self>,
    {
        self.leaves.push(leaf.into());
        self
    }

    /// Appends a child node and returns `&mut Self` for chaining.
    ///
    /// # Arguments
    ///
    /// * `leaf` - Child node or content convertible into `OwnedTree<D>`.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::trees::OwnedTree;
    ///
    /// let mut node = OwnedTree::new("root");
    /// node.push("a").push("b");
    /// assert_eq!(node.leaves().len(), 2);
    /// ```
    pub fn push<T>(&mut self, leaf: T) -> &mut Self
    where
        T: Into<Self>,
    {
        self.leaves.push(leaf.into());
        self
    }

    /// Appends multiple child nodes from an iterator and returns `&mut Self`.
    ///
    /// # Arguments
    ///
    /// * `leaves` - Iterable of items convertible into `OwnedTree<D>`.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::trees::OwnedTree;
    ///
    /// let mut node = OwnedTree::new("root");
    /// node.extend_leaves(["a", "b"]);
    /// assert_eq!(node.leaves().len(), 2);
    /// ```
    pub fn extend_leaves<L, T>(&mut self, leaves: L) -> &mut Self
    where
        L: IntoIterator<Item = T>,
        T: Into<Self>,
    {
        self.leaves.extend(leaves.into_iter().map(Into::into));
        self
    }
}

impl<D: AsRef<str>> From<D> for OwnedTree<D> {
    fn from(value: D) -> Self {
        Self::new(value)
    }
}

/// An owned tree node that supports optional per-node indentation styling.
///
/// If `indent` is `None`, the renderer inherits the indentation style from
/// the parent node or falls back to `I::default()`.
///
/// # Examples
///
/// ```
/// use arbor::indents::UnicodeIndent;
/// use arbor::renders::StyledOwnedRender;
/// use arbor::trees::StyledOwnedTree;
///
/// let tree = StyledOwnedTree::new_with_indent("foo", UnicodeIndent).with_leaves(["bar", "baz"]);
/// let rendered = StyledOwnedRender::new(&tree).to_string();
/// assert_eq!(rendered, "foo\n├── bar\n╰── baz\n");
/// ```
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct StyledOwnedTree<D: AsRef<str>, I: IIndent> {
    content: D,
    leaves: Vec<Self>,
    indent: Option<I>,
}

impl<D: AsRef<str>, I: IIndent> ITreeContent for StyledOwnedTree<D, I> {
    fn content(&self) -> impl AsRef<str> {
        self.content.as_ref()
    }
}

impl<D: AsRef<str>, I: IIndent> IOwnedTree for StyledOwnedTree<D, I> {
    type Leaf = Self;

    type Leaves<'a>
        = core::slice::Iter<'a, Self::Leaf>
    where
        Self: 'a;

    fn leaves(&self) -> Self::Leaves<'_> {
        self.leaves.iter()
    }
}

impl<D: AsRef<str>, I: IIndent> IStyledOwnedTree for StyledOwnedTree<D, I> {
    type Indent = I;

    fn indent(&self) -> Option<&I> {
        self.indent.as_ref()
    }
}

impl<D: AsRef<str>, I: IIndent> StyledOwnedTree<D, I> {
    /// Creates a new node without a custom indentation style.
    ///
    /// # Arguments
    ///
    /// * `content` - Textual content stored in this node.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::indents::UnicodeIndent;
    /// use arbor::trees::StyledOwnedTree;
    ///
    /// let node = StyledOwnedTree::<&str, UnicodeIndent>::new("root");
    /// assert!(node.indent().is_none());
    /// ```
    pub const fn new(content: D) -> Self {
        Self {
            content,
            leaves: Vec::new(),
            indent: None,
        }
    }

    /// Creates a new node with a specific indentation style.
    ///
    /// # Arguments
    ///
    /// * `content` - Textual content stored in this node.
    /// * `indent` - Indentation style applied to this node's subtree.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::indents::AsciiIndent;
    /// use arbor::trees::StyledOwnedTree;
    ///
    /// let node = StyledOwnedTree::new_with_indent("root", AsciiIndent);
    /// assert_eq!(node.indent(), Some(&AsciiIndent));
    /// ```
    pub const fn new_with_indent(content: D, indent: I) -> Self {
        Self {
            content,
            leaves: Vec::new(),
            indent: Some(indent),
        }
    }

    /// Returns a shared reference to the node's content.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::indents::UnicodeIndent;
    /// use arbor::trees::StyledOwnedTree;
    ///
    /// let node = StyledOwnedTree::<&str, UnicodeIndent>::new("hello");
    /// assert_eq!(*node.content(), "hello");
    /// ```
    pub const fn content(&self) -> &D {
        &self.content
    }

    /// Returns a mutable reference to the node's content.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::indents::UnicodeIndent;
    /// use arbor::trees::StyledOwnedTree;
    ///
    /// let mut node = StyledOwnedTree::<&str, UnicodeIndent>::new("hello");
    /// *node.content_mut() = "world";
    /// assert_eq!(*node.content(), "world");
    /// ```
    pub const fn content_mut(&mut self) -> &mut D {
        &mut self.content
    }

    /// Returns a slice of the node's direct children.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::indents::UnicodeIndent;
    /// use arbor::trees::StyledOwnedTree;
    ///
    /// let node = StyledOwnedTree::<&str, UnicodeIndent>::new("root").with_leaves(["a", "b"]);
    /// assert_eq!(node.leaves().len(), 2);
    /// ```
    pub fn leaves(&self) -> &[Self] {
        &self.leaves
    }

    /// Returns a mutable reference to the vector of direct children.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::indents::UnicodeIndent;
    /// use arbor::trees::StyledOwnedTree;
    ///
    /// let mut node = StyledOwnedTree::<&str, UnicodeIndent>::new("root").with_leaves(["a"]);
    /// node.leaves_mut().clear();
    /// assert!(node.leaves().is_empty());
    /// ```
    pub const fn leaves_mut(&mut self) -> &mut Vec<Self> {
        &mut self.leaves
    }

    /// Returns the optional indentation style override for this node.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::indents::UnicodeIndent;
    /// use arbor::trees::StyledOwnedTree;
    ///
    /// let node = StyledOwnedTree::new_with_indent("root", UnicodeIndent);
    /// assert_eq!(node.indent(), Some(&UnicodeIndent));
    /// ```
    pub const fn indent(&self) -> Option<&I> {
        self.indent.as_ref()
    }

    /// Returns a mutable reference to the optional indentation style override.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::indents::AsciiIndent;
    /// use arbor::trees::StyledOwnedTree;
    ///
    /// let mut node = StyledOwnedTree::new_with_indent("root", AsciiIndent);
    /// *node.indent_mut() = None;
    /// assert!(node.indent().is_none());
    /// ```
    pub const fn indent_mut(&mut self) -> &mut Option<I> {
        &mut self.indent
    }

    /// Replaces the node's children with `leaves` and returns the modified node.
    ///
    /// # Arguments
    ///
    /// * `leaves` - Iterable of items convertible into `StyledOwnedTree<D, I>`.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::indents::UnicodeIndent;
    /// use arbor::trees::StyledOwnedTree;
    ///
    /// let node = StyledOwnedTree::<&str, UnicodeIndent>::new("root").with_leaves(["a", "b"]);
    /// assert_eq!(node.leaves().len(), 2);
    /// ```
    pub fn with_leaves<L, T>(mut self, leaves: L) -> Self
    where
        L: IntoIterator<Item = T>,
        T: Into<Self>,
    {
        self.leaves = leaves.into_iter().map(Into::into).collect();
        self
    }

    /// Appends a single child node in builder style and returns the modified node.
    ///
    /// # Arguments
    ///
    /// * `leaf` - Child node or content convertible into `StyledOwnedTree<D, I>`.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::indents::UnicodeIndent;
    /// use arbor::trees::StyledOwnedTree;
    ///
    /// let node = StyledOwnedTree::<&str, UnicodeIndent>::new("root").with_leaf("a");
    /// assert_eq!(node.leaves().len(), 1);
    /// ```
    pub fn with_leaf<T>(mut self, leaf: T) -> Self
    where
        T: Into<Self>,
    {
        self.leaves.push(leaf.into());
        self
    }

    /// Assigns a custom indentation style to the node and returns it.
    ///
    /// # Arguments
    ///
    /// * `indent` - Indentation style applied to this node's subtree.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::indents::AsciiIndent;
    /// use arbor::trees::StyledOwnedTree;
    ///
    /// let node = StyledOwnedTree::new("root").with_indent(AsciiIndent);
    /// assert_eq!(node.indent(), Some(&AsciiIndent));
    /// ```
    pub fn with_indent(mut self, indent: I) -> Self {
        self.indent = Some(indent);
        self
    }

    /// Appends a child node and returns `&mut Self` for chaining.
    ///
    /// # Arguments
    ///
    /// * `leaf` - Child node or content convertible into `StyledOwnedTree<D, I>`.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::indents::UnicodeIndent;
    /// use arbor::trees::StyledOwnedTree;
    ///
    /// let mut node = StyledOwnedTree::<&str, UnicodeIndent>::new("root");
    /// node.push("a").push("b");
    /// assert_eq!(node.leaves().len(), 2);
    /// ```
    pub fn push<T>(&mut self, leaf: T) -> &mut Self
    where
        T: Into<Self>,
    {
        self.leaves.push(leaf.into());
        self
    }

    /// Appends multiple child nodes from an iterator and returns `&mut Self`.
    ///
    /// # Arguments
    ///
    /// * `leaves` - Iterable of items convertible into `StyledOwnedTree<D, I>`.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::indents::UnicodeIndent;
    /// use arbor::trees::StyledOwnedTree;
    ///
    /// let mut node = StyledOwnedTree::<&str, UnicodeIndent>::new("root");
    /// node.extend_leaves(["a", "b"]);
    /// assert_eq!(node.leaves().len(), 2);
    /// ```
    pub fn extend_leaves<L, T>(&mut self, leaves: L) -> &mut Self
    where
        L: IntoIterator<Item = T>,
        T: Into<Self>,
    {
        self.leaves.extend(leaves.into_iter().map(Into::into));
        self
    }
}

impl<D: AsRef<str>, I: IIndent> From<D> for StyledOwnedTree<D, I> {
    fn from(value: D) -> Self {
        Self::new(value)
    }
}
