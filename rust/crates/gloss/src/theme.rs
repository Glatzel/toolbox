use core::fmt;

use crate::AnnotationKind;

/// Styling hook for rendered snippets.
///
/// Methods write styled fragments directly to the formatter so the trait
/// remains independent of any specific terminal color crate.
pub trait ISnippetTheme {
    /// Writes gutter borders and header/footer framing.
    fn fmt_gutter(&self, text: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(text)
    }

    /// Writes line numbers.
    fn fmt_line_number(&self, text: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(text)
    }

    /// Writes the snippet origin/location text.
    fn fmt_origin(&self, text: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(text)
    }

    /// Writes source code text (when no highlighter overrides it).
    fn fmt_source(&self, text: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(text)
    }

    /// Writes underline or multi-line bracket glyphs for `kind`.
    fn fmt_annotation(
        &self,
        _kind: AnnotationKind,
        text: &str,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        f.write_str(text)
    }

    /// Writes label text for `kind`.
    fn fmt_label(
        &self,
        _kind: AnnotationKind,
        text: &str,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        f.write_str(text)
    }
}

impl<T: ISnippetTheme + ?Sized> ISnippetTheme for &T {
    fn fmt_gutter(&self, text: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt_gutter(text, f)
    }

    fn fmt_line_number(&self, text: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt_line_number(text, f)
    }

    fn fmt_origin(&self, text: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt_origin(text, f)
    }

    fn fmt_source(&self, text: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).fmt_source(text, f)
    }

    fn fmt_annotation(
        &self,
        kind: AnnotationKind,
        text: &str,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        (**self).fmt_annotation(kind, text, f)
    }

    fn fmt_label(
        &self,
        kind: AnnotationKind,
        text: &str,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        (**self).fmt_label(kind, text, f)
    }
}

/// Unstyled theme writing plain text without ANSI escapes.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct PlainTheme;

impl ISnippetTheme for PlainTheme {}

/// Optional ANSI theme backed by `owo-colors`.
#[cfg(feature = "color")]
#[derive(Debug, Clone, Copy)]
pub struct AnsiTheme {
    /// Style for gutter borders and header/footer framing.
    pub gutter: Option<owo_colors::Style>,
    /// Style for line numbers.
    pub line_number: Option<owo_colors::Style>,
    /// Style for origin/location text.
    pub origin: Option<owo_colors::Style>,
    /// Style for source code lines.
    pub source: Option<owo_colors::Style>,
    /// Style for [`AnnotationKind::Primary`] underlines and labels.
    pub primary: Option<owo_colors::Style>,
    /// Style for [`AnnotationKind::Secondary`] underlines and labels.
    pub secondary: Option<owo_colors::Style>,
    /// Style for [`AnnotationKind::Note`] underlines and labels.
    pub note: Option<owo_colors::Style>,
    /// Style for [`AnnotationKind::Help`] underlines and labels.
    pub help: Option<owo_colors::Style>,
}

#[cfg(feature = "color")]
impl Default for AnsiTheme {
    fn default() -> Self {
        use owo_colors::Style;

        Self {
            gutter: Some(Style::new().bright_black()),
            line_number: Some(Style::new().bright_black()),
            origin: Some(Style::new().bold()),
            source: None,
            primary: Some(Style::new().red().bold()),
            secondary: Some(Style::new().cyan()),
            note: Some(Style::new().blue()),
            help: Some(Style::new().green()),
        }
    }
}

#[cfg(feature = "color")]
impl AnsiTheme {
    /// Creates a theme using `primary` for primary annotations and labels.
    pub fn with_primary_style(primary: Option<owo_colors::Style>) -> Self {
        Self {
            primary,
            ..Self::default()
        }
    }

    fn style_for(&self, kind: AnnotationKind) -> Option<owo_colors::Style> {
        match kind {
            AnnotationKind::Primary => self.primary,
            AnnotationKind::Secondary => self.secondary,
            AnnotationKind::Note => self.note,
            AnnotationKind::Help => self.help,
        }
    }
}

#[cfg(feature = "color")]
fn write_styled(
    text: &str,
    style: Option<owo_colors::Style>,
    f: &mut fmt::Formatter<'_>,
) -> fmt::Result {
    use owo_colors::OwoColorize as _;

    if let Some(style) = style {
        write!(f, "{}", text.style(style))
    } else {
        f.write_str(text)
    }
}

#[cfg(feature = "color")]
impl ISnippetTheme for AnsiTheme {
    fn fmt_gutter(&self, text: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_styled(text, self.gutter, f)
    }

    fn fmt_line_number(&self, text: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_styled(text, self.line_number, f)
    }

    fn fmt_origin(&self, text: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_styled(text, self.origin, f)
    }

    fn fmt_source(&self, text: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_styled(text, self.source, f)
    }

    fn fmt_annotation(
        &self,
        kind: AnnotationKind,
        text: &str,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        write_styled(text, self.style_for(kind), f)
    }

    fn fmt_label(
        &self,
        kind: AnnotationKind,
        text: &str,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        write_styled(text, self.style_for(kind), f)
    }
}

/// Optional syntax highlighter hook for source code lines.
pub trait IHighlighter {
    /// Writes a single source line (already tab-expanded/cropped if needed).
    fn highlight_line(&self, line: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result;
}

impl<T: IHighlighter + ?Sized> IHighlighter for &T {
    fn highlight_line(&self, line: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        (**self).highlight_line(line, f)
    }
}

/// Default highlighter that emits source text verbatim.
#[derive(Debug, Default, Clone, Copy, PartialEq, Eq)]
pub struct NoHighlight;

impl IHighlighter for NoHighlight {
    fn highlight_line(&self, line: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(line)
    }
}
