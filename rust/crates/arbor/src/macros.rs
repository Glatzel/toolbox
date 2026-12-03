/// Constructs an [`OwnedTree`](crate::trees::OwnedTree) declaratively.
///
/// Supports single nodes, nested `parent => [child, ...]` subtrees, pre-built
/// [`OwnedTree`](crate::trees::OwnedTree) values, and `..iter` splicing.
///
/// # Examples
///
/// ```
/// use arbor::indents::UnicodeIndent;
/// use arbor::renders::OwnedRender;
/// use arbor::tree;
///
/// let sub = tree!("sub" => ["leaf"]);
/// let extra = ["d", "e"];
/// let t = tree!("root" => [
///     "a",
///     "b" => ["b1", "b2"],
///     sub,
///     ..extra,
/// ]);
///
/// let rendered = OwnedRender::new(&t, UnicodeIndent).to_string();
/// assert!(rendered.contains("├── b\n│   ├── b1\n│   ╰── b2\n"));
/// assert!(rendered.contains("╰── e\n"));
/// ```
#[macro_export]
macro_rules! tree {
    (@push $node:ident,) => {};
    (@push $node:ident, .. $iter:expr) => {
        $node.extend_leaves($iter);
    };
    (@push $node:ident, .. $iter:expr, $($rest:tt)*) => {
        $node.extend_leaves($iter);
        $crate::tree!(@push $node, $($rest)*);
    };
    (@push $node:ident, $child:expr => [ $($sub:tt)* ]) => {
        $node.push($crate::tree!($child => [ $($sub)* ]));
    };
    (@push $node:ident, $child:expr => [ $($sub:tt)* ], $($rest:tt)*) => {
        $node.push($crate::tree!($child => [ $($sub)* ]));
        $crate::tree!(@push $node, $($rest)*);
    };
    (@push $node:ident, $child:expr) => {
        $node.push($child);
    };
    (@push $node:ident, $child:expr, $($rest:tt)*) => {
        $node.push($child);
        $crate::tree!(@push $node, $($rest)*);
    };
    ($content:expr $(,)?) => {
        $crate::trees::OwnedTree::new($content)
    };
    ($content:expr => []) => {
        $crate::trees::OwnedTree::new($content)
    };
    ($content:expr => [ $($children:tt)+ ]) => {{
        let mut __node = $crate::trees::OwnedTree::new($content);
        $crate::tree!(@push __node, $($children)+);
        __node
    }};
}

/// Constructs a [`StyledOwnedTree`](crate::trees::StyledOwnedTree) declaratively.
///
/// Supports optional per-node `; indent` overrides, nested `=> [...]`
/// subtrees, pre-built [`StyledOwnedTree`](crate::trees::StyledOwnedTree)
/// values, and `..iter` splicing.
///
/// # Examples
///
/// ```
/// use arbor::indents::UniversalIndent;
/// use arbor::renders::StyledOwnedRender;
/// use arbor::styled_tree;
///
/// let custom = UniversalIndent {
///     bottom_first: "==> ".into(),
///     ..UniversalIndent::default()
/// };
/// let t = styled_tree!("root"; UniversalIndent::default() => [
///     "a",
///     "b"; custom => ["b1"],
/// ]);
///
/// let rendered = StyledOwnedRender::new(&t).to_string();
/// assert_eq!(rendered, "root\n|-- a\n`-- b\n    ==> b1\n");
/// ```
#[macro_export]
macro_rules! styled_tree {
    (@push $node:ident,) => {};
    (@push $node:ident, .. $iter:expr) => {
        $node.extend_leaves($iter);
    };
    (@push $node:ident, .. $iter:expr, $($rest:tt)*) => {
        $node.extend_leaves($iter);
        $crate::styled_tree!(@push $node, $($rest)*);
    };
    (@push $node:ident, $child:expr ; $indent:expr => [ $($sub:tt)* ]) => {
        $node.push($crate::styled_tree!($child ; $indent => [ $($sub)* ]));
    };
    (@push $node:ident, $child:expr ; $indent:expr => [ $($sub:tt)* ], $($rest:tt)*) => {
        $node.push($crate::styled_tree!($child ; $indent => [ $($sub)* ]));
        $crate::styled_tree!(@push $node, $($rest)*);
    };
    (@push $node:ident, $child:expr ; $indent:expr) => {
        $node.push($crate::styled_tree!($child ; $indent));
    };
    (@push $node:ident, $child:expr ; $indent:expr, $($rest:tt)*) => {
        $node.push($crate::styled_tree!($child ; $indent));
        $crate::styled_tree!(@push $node, $($rest)*);
    };
    (@push $node:ident, $child:expr => [ $($sub:tt)* ]) => {
        $node.push($crate::styled_tree!($child => [ $($sub)* ]));
    };
    (@push $node:ident, $child:expr => [ $($sub:tt)* ], $($rest:tt)*) => {
        $node.push($crate::styled_tree!($child => [ $($sub)* ]));
        $crate::styled_tree!(@push $node, $($rest)*);
    };
    (@push $node:ident, $child:expr) => {
        $node.push($child);
    };
    (@push $node:ident, $child:expr, $($rest:tt)*) => {
        $node.push($child);
        $crate::styled_tree!(@push $node, $($rest)*);
    };
    ($content:expr $(,)?) => {
        $crate::trees::StyledOwnedTree::new($content)
    };
    ($content:expr ; $indent:expr $(,)?) => {
        $crate::trees::StyledOwnedTree::new_with_indent($content, $indent)
    };
    ($content:expr => []) => {
        $crate::trees::StyledOwnedTree::new($content)
    };
    ($content:expr ; $indent:expr => []) => {
        $crate::trees::StyledOwnedTree::new_with_indent($content, $indent)
    };
    ($content:expr => [ $($children:tt)+ ]) => {{
        let mut __node = $crate::trees::StyledOwnedTree::new($content);
        $crate::styled_tree!(@push __node, $($children)+);
        __node
    }};
    ($content:expr ; $indent:expr => [ $($children:tt)+ ]) => {{
        let mut __node = $crate::trees::StyledOwnedTree::new_with_indent($content, $indent);
        $crate::styled_tree!(@push __node, $($children)+);
        __node
    }};
}
