use gloss::{
    Annotation, Decor, RenderOptions, Snippet, SnippetRenderer, SourceSpan, SourceText,
};

fn assert_send_sync<T: Send + Sync + 'static>() {}

#[test]
fn source_text_is_send_sync_static() {
    assert_send_sync::<SourceText>();
    assert_send_sync::<Snippet>();
}

#[test]
fn source_span_from_line_col_handles_utf8_and_crlf() {
    let src = "alpha = 1\r\nbeta = \"你好\"\r\ngamma = true\n";
    let span = SourceSpan::from_line_col(src, 2, 9, 2).expect("line 2 col 9 should resolve");
    assert_eq!(&src[span.range()], "你好");

    assert_eq!(SourceSpan::from_line_col(src, 0, 1, 1), None);
    assert_eq!(SourceSpan::from_line_col(src, 10, 1, 1), None);

    let clamped = SourceSpan::from_line_col(src, 1, 100, 1).expect("col clamps to EOL");
    assert_eq!(clamped, SourceSpan::point(9));

    let range_span =
        SourceSpan::from_line_col_range(src, (1, 1), (1, 6)).expect("range should resolve");
    assert_eq!(&src[range_span.range()], "alpha");
}

#[test]
fn single_line_unicode_rustc_and_ascii_decor() {
    let src = "[server]\nport = \"abc\"\nhost = \"localhost\"\n";
    let start = src.find("\"abc\"").unwrap();
    let snippet = Snippet::named("config.toml", src)
        .with_primary(start..start + 5, "invalid type: expected u16");

    let unicode = SnippetRenderer::new(&snippet).to_string();
    assert!(unicode.contains("╭─[config.toml:2:8]"));
    assert!(unicode.contains("2 │ port = \"abc\""));
    assert!(unicode.contains("^^^^^ invalid type: expected u16"));
    assert!(unicode.contains("╰─"));

    let rustc = SnippetRenderer::new(&snippet)
        .with_decor(Decor::rustc())
        .to_string();
    assert!(rustc.contains("╭▸ config.toml:2:8"));
    assert!(rustc.contains("╰╴"));

    let ascii = SnippetRenderer::new(&snippet)
        .with_decor(Decor::ascii())
        .to_string();
    assert!(ascii.contains("--> config.toml:2:8"));
    assert!(ascii.contains("2 | port = \"abc\""));
    assert!(ascii.contains("`--"));
}

#[test]
fn multiple_annotations_on_same_line_stack_cleanly() {
    let src = "let total = min_port + max_port;";
    let min_start = src.find("min_port").unwrap();
    let max_start = src.find("max_port").unwrap();
    let snippet = Snippet::named("main.rs", src)
        .with_primary(min_start..min_start + 8, "minimum value")
        .with_secondary(max_start..max_start + 8, "maximum value");

    let rendered = SnippetRenderer::new(&snippet).to_string();
    assert!(rendered.contains("^^^^^^^^"));
    assert!(rendered.contains("-------- maximum value"));
    assert!(rendered.contains("╰─ minimum value"));
}

#[test]
fn multiline_span_renders_brackets() {
    let src = "fn demo() {\n    let x = 1;\n    let y = 2;\n}\n";
    let start = src.find("let x").unwrap();
    let end = src.find("2;").unwrap() + 2;
    let snippet =
        Snippet::named("lib.rs", src).with_primary(start..end, "block spans multiple lines");

    let rendered = SnippetRenderer::new(&snippet).to_string();
    assert!(rendered.contains("╭ ────^"));
    assert!(rendered.contains("│"));
    assert!(rendered.contains("╰ ────────────── block spans multiple lines"));
}

#[test]
fn point_and_eof_spans_render_without_panicking() {
    let src = "let x = 1\n";
    let snippet = Snippet::named("eof.rs", src).with_annotation(
        Annotation::primary(SourceSpan::point(src.len())).with_label("unexpected EOF"),
    );

    let rendered = SnippetRenderer::new(&snippet).to_string();
    assert!(rendered.contains("^ unexpected EOF"));
}

#[test]
fn folding_and_anonymize_line_numbers() {
    let src = "l1\nl2\nl3\nl4\nl5\nl6\nl7\nl8\nl9\nl10\n";
    let l1 = 0..2;
    let l10 = src.find("l10").unwrap()..src.len() - 1;
    let snippet = Snippet::named("fold.txt", src)
        .with_primary(l1, "first")
        .with_secondary(l10, "last");

    let opts = RenderOptions {
        anonymize_line_numbers: true,
        ..RenderOptions::default()
    };
    let rendered = SnippetRenderer::new(&snippet)
        .with_options(opts)
        .to_string();

    assert!(rendered.contains("fold.txt:LL:1"));
    assert!(rendered.contains("LL │ l1"));
    assert!(rendered.contains("⋮"));
    assert!(rendered.contains("LL │ l10"));
}

#[test]
fn tabs_and_horizontal_windowing() {
    let src = "\tlet very_long_identifier_name_here = \"target_value\" + another_very_long_identifier_name_here;";
    let start = src.find("\"target_value\"").unwrap();
    let snippet = Snippet::named("wide.rs", src).with_primary(start..start + 14, "found here");

    let opts = RenderOptions {
        max_width: 40,
        ..RenderOptions::default()
    };
    let rendered = SnippetRenderer::new(&snippet)
        .with_options(opts)
        .to_string();
    assert!(rendered.contains("…"));
    assert!(rendered.contains("\"target_value\""));
    assert!(rendered.contains("^^^^^^^^^^^^^^ found here"));
}

#[test]
fn empty_and_oob_spans_do_not_panic() {
    let empty = Snippet::named("empty.txt", "").with_primary(100..200, "oob");
    let rendered = SnippetRenderer::new(&empty).to_string();
    assert!(rendered.contains("empty.txt:1:1"));

    let mid_utf8 = "你好世界";
    let snippet = Snippet::new(mid_utf8).with_primary(1..5, "mid-char");
    let rendered = SnippetRenderer::new(&snippet).to_string();
    assert!(rendered.contains("你好世界"));
}

#[cfg(feature = "color")]
#[test]
fn ansi_theme_emits_escape_sequences() {
    let src = "x = bad";
    let snippet = Snippet::named("test.toml", src).with_primary(4..7, "unknown");
    let rendered = SnippetRenderer::new(&snippet)
        .with_theme(gloss::AnsiTheme::default())
        .to_string();
    assert!(rendered.contains("\x1b["));
}
