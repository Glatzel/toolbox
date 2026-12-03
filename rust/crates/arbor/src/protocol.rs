//! Core traits and layout primitives for tree structures and indentation styles.

/// Represents the vertical position of a node relative to its parent
/// in a hierarchical tree layout.
///
/// This information is primarily used by renderers to decide which
/// indentation or connector style should be emitted.
///
/// ```text
/// Root
/// ├─ Top
/// │  ├─ Middle
/// │  └─ Bottom
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Layer {
    /// The root layer of the tree.
    ///
    /// This is the topmost node and has no parent.
    Root,

    /// The first child layer under a parent.
    ///
    /// Often rendered with a connector such as `├`.
    Top,

    /// A middle child layer between the first and last children.
    ///
    /// Used when a parent contains multiple intermediate nodes.
    Middle,

    /// The final child layer under a parent.
    ///
    /// Often rendered with a connector such as `└`.
    Bottom,
}

/// Represents the relative position of a line within the current layer.
///
/// This helps renderers determine whether indentation should continue
/// across subsequent lines.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub enum Line {
    /// The first rendered line of the element.
    ///
    /// This is typically where the branch connector appears.
    First,

    /// Any subsequent lines belonging to the same element.
    ///
    /// These lines usually align with the content indentation rather
    /// than repeating the connector symbol.
    Other,
}

/// Defines how indentation prefixes are produced for tree rendering.
///
/// Implementations provide the textual prefix inserted before each rendered
/// line of a node for a given `(layer, line)` combination.
pub trait IIndent {
    /// Returns the indentation prefix for a specific `(layer, line)` pair.
    ///
    /// # Arguments
    ///
    /// * `layer` - The vertical position of the node relative to its parent.
    /// * `line` - Whether this is the first line or a continuation line.
    ///
    /// # Returns
    ///
    /// A string slice representing the prefix written before the line content.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::indents::UnicodeIndent;
    /// use arbor::protocol::{IIndent, Layer, Line};
    ///
    /// assert_eq!(UnicodeIndent.get_indent(Layer::Top, Line::First), "├── ");
    /// assert_eq!(UnicodeIndent.get_indent(Layer::Bottom, Line::Other), "    ");
    /// ```
    fn get_indent(&self, layer: Layer, line: Line) -> &str;
}

impl<I: IIndent + ?Sized> IIndent for &I {
    fn get_indent(&self, layer: Layer, line: Line) -> &str {
        (**self).get_indent(layer, line)
    }
}

/// Provides textual content for a tree node.
///
/// The returned value implements [`AsRef<str>`], allowing flexibility in
/// whether the content is stored as `String`, `&str`, or another string-like
/// type.
pub trait ITreeContent {
    /// Returns the textual content associated with this node.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::protocol::ITreeContent;
    /// use arbor::trees::OwnedTree;
    ///
    /// let node = OwnedTree::new("hello");
    /// assert_eq!(ITreeContent::content(&node).as_ref(), "hello");
    /// ```
    fn content(&self) -> impl AsRef<str>;
}

impl<T: ITreeContent + ?Sized> ITreeContent for &T {
    fn content(&self) -> impl AsRef<str> {
        (**self).content()
    }
}

/// Models an owned tree whose children are accessed through references.
///
/// Implementors define `Leaf` (the concrete child node type) and `Leaves`
/// (an iterator yielding `&Self::Leaf`).
pub trait IOwnedTree: ITreeContent {
    /// The type of child nodes.
    type Leaf: IOwnedTree;

    /// Iterator over references to child nodes.
    type Leaves<'a>: Iterator<Item = &'a Self::Leaf>
    where
        Self: 'a;

    /// Returns an iterator over the node's children.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::protocol::IOwnedTree;
    /// use arbor::tree;
    ///
    /// let node = tree!("root" => ["a", "b"]);
    /// assert_eq!(IOwnedTree::leaves(&node).count(), 2);
    /// ```
    fn leaves(&self) -> Self::Leaves<'_>;
}

impl<T: IOwnedTree + ?Sized> IOwnedTree for &T {
    type Leaf = T::Leaf;
    type Leaves<'a>
        = T::Leaves<'a>
    where
        Self: 'a;

    fn leaves(&self) -> Self::Leaves<'_> {
        (**self).leaves()
    }
}

/// Extends [`IOwnedTree`] with per-node indentation style overrides.
pub trait IStyledOwnedTree: IOwnedTree {
    /// The indentation type used for rendering.
    type Indent: IIndent;

    /// Returns the indentation configuration for this node, or `None` to inherit.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::indents::UnicodeIndent;
    /// use arbor::protocol::IStyledOwnedTree;
    /// use arbor::trees::StyledOwnedTree;
    ///
    /// let plain = StyledOwnedTree::<&str, UnicodeIndent>::new("plain");
    /// assert!(IStyledOwnedTree::indent(&plain).is_none());
    /// ```
    fn indent(&self) -> Option<&Self::Indent>;
}

impl<T: IStyledOwnedTree + ?Sized> IStyledOwnedTree for &T {
    type Indent = T::Indent;

    fn indent(&self) -> Option<&Self::Indent> {
        (**self).indent()
    }
}

/// Models a tree whose children are produced lazily by value.
///
/// Unlike [`IOwnedTree`], `leaves()` yields child nodes by value rather than
/// by reference, enabling dynamic or streaming tree construction.
pub trait ILazyTree: ITreeContent {
    /// The type of child nodes produced by the iterator.
    type Leaf: ILazyTree;

    /// Iterator yielding child nodes.
    type Leaves: Iterator<Item = Self::Leaf>;

    /// Produces the children of this node.
    ///
    /// # Examples
    ///
    /// ```
    /// use arbor::protocol::{ILazyTree, ITreeContent};
    ///
    /// struct Counter(u8);
    ///
    /// impl ITreeContent for Counter {
    ///     fn content(&self) -> impl AsRef<str> {
    ///         if self.0 == 0 { "leaf" } else { "branch" }
    ///     }
    /// }
    ///
    /// impl ILazyTree for Counter {
    ///     type Leaf = Self;
    ///     type Leaves = core::iter::Once<Self>;
    ///     fn leaves(&self) -> Self::Leaves {
    ///         core::iter::once(Counter(0))
    ///     }
    /// }
    ///
    /// assert_eq!(Counter(1).leaves().count(), 1);
    /// ```
    fn leaves(&self) -> Self::Leaves;
}

impl<T: ILazyTree + ?Sized> ILazyTree for &T {
    type Leaf = T::Leaf;
    type Leaves = T::Leaves;

    fn leaves(&self) -> Self::Leaves {
        (**self).leaves()
    }
}
