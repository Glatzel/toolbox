use std::cell::Cell;
use std::rc::Rc;

use arbor::indents::{AsciiIndent, DebugIndent, SpaceIndent, UnicodeIndent, UniversalIndent};
use arbor::protocol::{IIndent, ILazyTree, ITreeContent};
use arbor::renders::{LazyRender, OwnedRender, StyledOwnedRender};
use arbor::trees::{OwnedTree, StyledOwnedTree};
use arbor::{styled_tree, tree};
use rstest::rstest;

#[test]
fn render_tree_root() {
    let tree = OwnedTree::new("foo");
    let render = OwnedRender::new(&tree, UnicodeIndent);
    insta::assert_snapshot!(format!("{render}"));
}

#[test]
fn render_tree_with_leaves() {
    let tree = OwnedTree::new("foo").with_leaves([
        OwnedTree::new("bar").with_leaves([OwnedTree::new("foobar").with_leaves(["baz"])])
    ]);
    let render = OwnedRender::new(&tree, UnicodeIndent);
    insta::assert_snapshot!(format!("{render}"));
}

#[test]
fn render_tree_with_multiple_leaves() {
    let tree = OwnedTree::new("foo").with_leaves(["bar", "baz"]);
    let render = OwnedRender::new(&tree, UnicodeIndent);
    insta::assert_snapshot!(format!("{render}"));
}

#[cfg(feature = "textwrap")]
#[test]
fn render_tree_with_fixed_line() {
    let tree = OwnedTree::new("textwrap1: an efficient and powerful library for wrapping text.")
        .with_leaves([
            "textwrap2: an efficient and powerful library for wrapping text.",
            "textwrap3: an efficient and powerful library for wrapping text.",
        ]);
    let render = OwnedRender::new(&tree, UnicodeIndent).with_width(28);
    insta::assert_snapshot!(format!("{render}"));
}

#[cfg(feature = "textwrap")]
#[rstest]
#[case("normal", 0)]
#[case("fixed_width", 12)]
fn render_tree_with_multiple_lines(#[case] name: &str, #[case] mode: usize) {
    let tree = OwnedTree::new("foo\nfoo").with_leaves(["bar\nbar\nbar\nbar bar bar bar", "baz"]);
    let render = OwnedRender::new(&tree, UnicodeIndent).with_width(mode);
    insta::assert_snapshot!(
        format!("render_tree_with_multiple_lines_{name}"),
        format!("{render}")
    );
}

#[test]
fn render_tree_with_different_indent() {
    let indent1 = UniversalIndent::default();
    let indent2 = UniversalIndent {
        root_first: "".into(),
        root_other: "".into(),
        top_first: "~~> ".into(),
        top_other: "l   ".into(),
        mid_first: "~~> ".into(),
        mid_other: "l   ".into(),
        bottom_first: "==> ".into(),
        bottom_other: "    ".into(),
    };
    let tree = StyledOwnedTree::new_with_indent("node 1\nroot", indent1).with_leaves([
        StyledOwnedTree::new("node 1.1"),
        StyledOwnedTree::new("node 1.2"),
        StyledOwnedTree::new_with_indent("node 1.3", indent2).with_leaves([
            StyledOwnedTree::new("node 1.3.1").with_leaves(["node 1.3.1.1"]),
            StyledOwnedTree::new("node 1.3.2"),
            StyledOwnedTree::new("node 1.3.3").with_leaves(["node\n1.3.3.1", "node 1.3.3.2"]),
        ]),
        StyledOwnedTree::new("node 1.4").with_leaves([
            StyledOwnedTree::new("node 1.4.1"),
            StyledOwnedTree::new("node 1.4.2"),
            StyledOwnedTree::new("node 1.4.3").with_leaves(["node 1.4.3.1", "node 1.4.3.2"]),
        ]),
    ]);
    let render = StyledOwnedRender::new(&tree);
    insta::assert_snapshot!(format!("{render}"));
}

#[rstest]
#[case("unicode0", UnicodeIndent, 0)]
#[case("ascii0", AsciiIndent, 0)]
#[case("space0", SpaceIndent, 0)]
#[case("debug0", DebugIndent, 0)]
#[cfg_attr(feature = "textwrap", case("unicode1", UnicodeIndent, 20))]
#[cfg_attr(feature = "textwrap", case("ascii1", AsciiIndent, 20))]
#[cfg_attr(feature = "textwrap", case("space1", SpaceIndent, 20))]
#[cfg_attr(feature = "textwrap", case("debug1", DebugIndent, 20))]
fn render_tree_with_complex(
    #[case] name: &str,
    #[case] indent: impl IIndent,
    #[case] width: usize,
) {
    let tree = tree!("node 1\nroot" => [
        "node 1.1",
        "node 1.2",
        "node 1.3" => [
            "node 1.3.1" => ["node 1.3.1.1"],
            "node 1.3.2",
            "node 1.3.3" => ["node\n1.3.3.1", "node 1.3.3.2"],
        ],
        "node 1.4" => [
            "node 1.4.1",
            "node 1.4.2",
            "node 1.4.3" => ["node 1.4.3.1", "node 1.4.3.2"],
        ],
    ]);
    let render = OwnedRender::new(&tree, indent);
    #[cfg(feature = "textwrap")]
    let render = render.with_width(width);
    #[cfg(not(feature = "textwrap"))]
    let _ = width;
    insta::assert_snapshot!(
        format!("render_tree_with_complex_{name}"),
        format!("{render}")
    );
}

#[test]
fn tree_macro_constructs_equivalent_trees() {
    let single = tree!("only",);
    assert_eq!(single, OwnedTree::new("only"));

    let empty = tree!("empty" => []);
    assert_eq!(empty, OwnedTree::new("empty"));

    let sub = tree!("sub" => ["leaf"]);
    let dynamic = ["d1", "d2"];
    let label = format!("dyn-{}", 42);
    let macro_tree = tree!(label.as_str() => [
        "a",
        "b" => ["b1", "b2",],
        sub,
        ..dynamic,
    ]);

    let manual = OwnedTree::new("dyn-42").with_leaves([
        OwnedTree::new("a"),
        OwnedTree::new("b").with_leaves(["b1", "b2"]),
        OwnedTree::new("sub").with_leaves(["leaf"]),
        OwnedTree::new("d1"),
        OwnedTree::new("d2"),
    ]);

    assert_eq!(macro_tree, manual);
}

#[test]
fn styled_tree_macro_constructs_equivalent_trees() {
    let indent1 = UniversalIndent::default();
    let indent2 = UniversalIndent {
        bottom_first: "==> ".into(),
        ..UniversalIndent::default()
    };

    let only: StyledOwnedTree<&str, UniversalIndent> = styled_tree!("root");
    assert_eq!(only, StyledOwnedTree::new("root"));

    let with_indent = styled_tree!("root"; indent1.clone() => []);
    assert_eq!(
        with_indent,
        StyledOwnedTree::new_with_indent("root", indent1.clone())
    );

    let sub = styled_tree!("sub"; indent2.clone() => ["leaf"]);
    let extra = ["x", "y"];
    let macro_tree = styled_tree!("root"; indent1.clone() => [
        "a",
        "b"; indent2.clone() => ["b1"],
        "c"; indent2.clone(),
        "d" => ["d1"],
        sub,
        ..extra,
    ]);

    let manual = StyledOwnedTree::new_with_indent("root", indent1).with_leaves([
        StyledOwnedTree::new("a"),
        StyledOwnedTree::new_with_indent("b", indent2.clone()).with_leaves(["b1"]),
        StyledOwnedTree::new_with_indent("c", indent2.clone()),
        StyledOwnedTree::new("d").with_leaves(["d1"]),
        StyledOwnedTree::new_with_indent("sub", indent2).with_leaves(["leaf"]),
        StyledOwnedTree::new("x"),
        StyledOwnedTree::new("y"),
    ]);

    assert_eq!(macro_tree, manual);
}

#[test]
fn render_empty_content_nodes() {
    let t = tree!("" => ["", "non-empty"]);
    let rendered = OwnedRender::new(&t, UnicodeIndent).to_string();
    assert_eq!(rendered, "\n├── \n╰── non-empty\n");

    #[cfg(feature = "textwrap")]
    {
        let wrapped = OwnedRender::new(&t, UnicodeIndent)
            .with_width(20)
            .to_string();
        assert_eq!(wrapped, "\n├── \n╰── non-empty\n");
    }
}

#[test]
fn lazy_render_calls_leaves_once_and_accepts_forward_iterators() {
    struct CountingLazy {
        name: &'static str,
        depth: usize,
        calls: Rc<Cell<usize>>,
    }

    impl ITreeContent for CountingLazy {
        fn content(&self) -> impl AsRef<str> {
            self.name
        }
    }

    // Forward-only iterator (does NOT implement DoubleEndedIterator).
    struct ForwardTwo {
        items: [Option<CountingLazy>; 2],
        idx: usize,
    }

    impl Iterator for ForwardTwo {
        type Item = CountingLazy;
        fn next(&mut self) -> Option<Self::Item> {
            let item = self.items.get_mut(self.idx)?.take();
            self.idx += 1;
            item
        }
    }

    impl ILazyTree for CountingLazy {
        type Leaf = Self;
        type Leaves = ForwardTwo;

        fn leaves(&self) -> Self::Leaves {
            self.calls.set(self.calls.get() + 1);
            if self.depth == 0 {
                ForwardTwo {
                    items: [None, None],
                    idx: 0,
                }
            } else {
                ForwardTwo {
                    items: [
                        Some(CountingLazy {
                            name: "left",
                            depth: self.depth - 1,
                            calls: self.calls.clone(),
                        }),
                        Some(CountingLazy {
                            name: "right",
                            depth: self.depth - 1,
                            calls: self.calls.clone(),
                        }),
                    ],
                    idx: 0,
                }
            }
        }
    }

    let calls = Rc::new(Cell::new(0));
    let root = CountingLazy {
        name: "root",
        depth: 2,
        calls: calls.clone(),
    };
    let indent = UnicodeIndent;
    // Also exercises `&T` and `&I` blanket impls.
    let rendered = LazyRender::new(&root, &indent).to_string();
    assert_eq!(
        rendered,
        "\
root
├── left
│   ├── left
│   ╰── right
╰── right
    ├── left
    ╰── right
"
    );
    // 1 root + 2 depth-1 + 4 depth-0 = 7 nodes visited -> exactly 7 `leaves()` calls.
    assert_eq!(calls.get(), 7);
}

#[test]
fn render_deep_tree_without_stack_overflow() {
    let mut node = OwnedTree::new("leaf");
    for _ in 0..500 {
        node = OwnedTree::new("branch").with_leaf(node);
    }
    let rendered = OwnedRender::new(&node, UnicodeIndent).to_string();
    assert_eq!(rendered.lines().count(), 501);
    assert!(rendered.ends_with("╰── leaf\n"));
}
