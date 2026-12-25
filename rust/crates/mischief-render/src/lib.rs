//! Rich terminal rendering for `mischief` diagnostics.

use core::fmt::{self, Write};

#[cfg(feature = "backtrace")]
pub use backtrace::Backtrace;
extern crate alloc;
use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec::Vec;

use arbor::protocol::{IIndent, Layer, Line};
use arbor::renders::OwnedRender;
use arbor::trees::OwnedTree;
use gloss::AnnotationKind;
#[cfg(feature = "color")]
pub use gloss::AnsiTheme;
pub use gloss::{
    Decor, IDecor, IHighlighter, ISnippetTheme, NoHighlight, PlainTheme, RenderOptions,
    SnippetRenderer,
};
use mischief_core::{DescriptionDisplay, IDiagnosis, Severity};
use owo_colors::{OwoColorize, Style};

/// Indentation configuration used when rendering diagnostic trees.
///
/// `MischiefIndent` defines the textual prefixes used to render the
/// hierarchical structure of diagnostics. The indentation strings are
/// selected depending on the node's [`Layer`] within the tree and
/// whether the line is the first or a continuation.
///
/// The default configuration automatically selects Unicode or ASCII
/// characters depending on terminal capabilities.
#[derive(Debug, Clone)]
pub struct MischiefIndent {
    /// Prefix used for the first line of the root diagnostic.
    pub root_first: String,

    /// Prefix used for continuation lines of the root diagnostic.
    pub root_other: String,

    /// Prefix used for the first line of top or middle child diagnostics.
    pub top_middle_first: String,

    /// Prefix used for the first line of the final child diagnostic.
    pub bottom_first: String,

    /// Prefix used for continuation lines of the final child diagnostic.
    pub bottom_other: &'static str,

    /// Prefix used for continuation lines of intermediate diagnostics.
    pub other: String,
}

impl IIndent for MischiefIndent {
    fn get_indent(&self, layer: Layer, line: Line) -> &str {
        match (layer, line) {
            (Layer::Root, Line::First) => &self.root_first,
            (Layer::Root, Line::Other) => &self.root_other,
            (Layer::Top | Layer::Middle, Line::First) => &self.top_middle_first,
            (Layer::Bottom, Line::First) => &self.bottom_first,
            (Layer::Bottom, Line::Other) => self.bottom_other,
            (_, Line::Other) => &self.other,
        }
    }
}

impl Default for MischiefIndent {
    /// Creates a default indentation configuration.
    ///
    /// The implementation automatically chooses Unicode tree glyphs
    /// when the terminal supports Unicode output. Otherwise, an ASCII
    /// fallback representation is used.
    fn default() -> Self {
        cfg_select! {
            all(feature = "color", feature = "pretty") => Self {
                root_first: "x ".red().to_string(),
                root_other: "│ ".red().to_string(),
                top_middle_first: "├─▶ ".red().to_string(),
                bottom_first: "╰─▶ ".red().to_string(),
                bottom_other: "    ",
                other: "│   ".red().to_string(),
            },
            all(feature = "color", not(feature = "pretty")) => Self {
                root_first: "x ".red().to_string(),
                root_other: "| ".red().to_string(),
                top_middle_first: "|-- ".red().to_string(),
                bottom_first: "`-- ".red().to_string(),
                bottom_other: "    ",
                other: "|   ".red().to_string(),
            },
            all(not(feature = "color"), feature = "pretty") => Self {
                root_first: "x ".to_string(),
                root_other: "│ ".to_string(),
                top_middle_first: "├─▶ ".to_string(),
                bottom_first: "╰─▶ ".to_string(),
                bottom_other: "    ",
                other: "│   ".to_string(),
            },
            all(not(feature = "color"), not(feature = "pretty")) => Self {
                root_first: "x ".to_string(),
                root_other: "| ".to_string(),
                top_middle_first: "|-- ".to_string(),
                bottom_first: "`-- ".to_string(),
                bottom_other: "    ",
                other: "|   ".to_string(),
            },
        }
    }
}

/// Describes how hyperlinks should be rendered in diagnostic output.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum HyperlinkFormat {
    /// Render the hyperlink as plain text.
    Plain,

    /// Render the hyperlink using terminal hyperlink escape sequences.
    Link,
}

/// Trait defining styling behavior for rendered diagnostics.
///
/// Implementations of this trait provide styling information for the
/// various components of a diagnosis. Styling is typically
/// applied through terminal color libraries such as `owo_colors`,
/// but the abstraction allows custom rendering strategies.
///
/// The theme is responsible only for styling decisions; the rendering
/// logic itself is handled separately.
pub trait ITheme {
    /// Returns the style applied to general text.
    fn default_style(&self) -> Option<&Style>;

    /// Returns the style used for diagnostic descriptions.
    fn description_style(&self) -> Option<&Style>;

    /// Returns the style applied to severity labels.
    fn severity_style(&self, severity: Option<Severity>) -> Option<&Style>;

    /// Returns the styles used for help messages.
    ///
    /// The tuple represents `(prefix_style, message_style)`.
    fn help_style(&self) -> &(Option<Style>, Option<Style>);

    /// Returns the style and rendering format for hyperlinks.
    fn hyperlink_style(&self) -> &(Option<Style>, HyperlinkFormat);

    /// Returns the glyph preset used when rendering code snippets.
    fn snippet_decor(&self) -> Decor {
        if cfg!(feature = "pretty") {
            Decor::unicode()
        } else {
            Decor::ascii()
        }
    }

    /// Returns layout options used when rendering code snippets.
    fn snippet_options(&self) -> RenderOptions { RenderOptions::default() }

    /// Returns the style used for snippet gutters and line numbers.
    fn snippet_gutter_style(&self) -> Option<&Style> { None }

    /// Returns the style used for secondary snippet annotations.
    fn snippet_secondary_style(&self) -> Option<&Style> { None }
}

/// Default styling implementation for diagnosis output.
///
/// `MischiefTheme` defines the visual appearance of rendered diagnosis,
/// including colors for severity labels, help messages, and hyperlinks.
/// Styling is implemented using the `owo_colors` crate.
///
/// The default configuration automatically adapts to terminal capabilities,
/// enabling color and hyperlink support only when supported by the output
/// stream.
#[derive(Debug, Clone)]
struct MischiefTheme {
    /// Style applied to general text.
    pub default_style: Option<Style>,

    /// Style applied to diagnosis descriptions.
    pub description_style: Option<Style>,

    /// Style used for diagnosis with [`Severity::Advice`].
    pub severity_advice_style: Option<Style>,

    /// Style used for diagnosis with [`Severity::Warning`].
    pub severity_warning_style: Option<Style>,

    /// Style used for diagnosis with [`Severity::Error`].
    pub severity_error_style: Option<Style>,

    /// Styles applied to help messages `(prefix, message)`.
    pub help_style: (Option<Style>, Option<Style>),

    /// Style and format used when rendering hyperlinks.
    pub hyperlink_style: (Option<Style>, HyperlinkFormat),

    /// Style applied to snippet gutters and line numbers.
    pub snippet_gutter_style: Option<Style>,

    /// Style applied to secondary snippet annotations.
    pub snippet_secondary_style: Option<Style>,
}

impl Default for MischiefTheme {
    /// Creates a theme configured according to terminal capabilities.
    ///
    /// Color and hyperlink support are enabled only when the terminal
    /// reports compatibility.
    fn default() -> Self {
        cfg_select! {
            feature = "color" => {
                let default_style = None;
                let description_style = Some(Style::default());
                let severity_advice_style = Some(Style::new().green());
                let severity_warning_style = Some(Style::new().yellow());
                let severity_error_style = Some(Style::new().red());
                let help_style = Default::default();
                let snippet_gutter_style = Some(Style::new().bright_black());
                let snippet_secondary_style = Some(Style::new().cyan());
            }
            _ => {
                let default_style = None;
                let description_style = None;
                let severity_advice_style = None;
                let severity_warning_style = None;
                let severity_error_style = None;
                let help_style = (None, None);
                let snippet_gutter_style = None;
                let snippet_secondary_style = None;
            }
        };
        cfg_select! {
            all(feature = "hyperlink", feature = "color") => {
                let hyperlink_style = (Some(Style::new().blue()), HyperlinkFormat::Link);
            }
            all(feature = "hyperlink", not(feature = "color")) => {
                let hyperlink_style = (None, HyperlinkFormat::Link);
            }
            all(not(feature = "hyperlink"), feature = "color") => {
                let hyperlink_style = (Some(Style::new().blue()), HyperlinkFormat::Plain);
            }
            _ => {
                let hyperlink_style = (None, HyperlinkFormat::Plain);
            }
        };
        Self {
            default_style,
            description_style,
            severity_advice_style,
            severity_warning_style,
            severity_error_style,
            help_style,
            hyperlink_style,
            snippet_gutter_style,
            snippet_secondary_style,
        }
    }
}

impl ITheme for MischiefTheme {
    fn default_style(&self) -> Option<&Style> { self.default_style.as_ref() }
    fn description_style(&self) -> Option<&Style> { self.description_style.as_ref() }

    fn severity_style(&self, severity: Option<Severity>) -> Option<&Style> {
        match severity {
            Some(Severity::Advice) => self.severity_advice_style.as_ref(),
            Some(Severity::Warning) => self.severity_warning_style.as_ref(),
            Some(Severity::Error) => self.severity_error_style.as_ref(),
            None => None,
        }
    }

    fn help_style(&self) -> &(Option<Style>, Option<Style>) { &self.help_style }

    fn hyperlink_style(&self) -> &(Option<Style>, HyperlinkFormat) { &self.hyperlink_style }

    fn snippet_gutter_style(&self) -> Option<&Style> { self.snippet_gutter_style.as_ref() }

    fn snippet_secondary_style(&self) -> Option<&Style> { self.snippet_secondary_style.as_ref() }
}

struct MischiefSnippetTheme<'a, T: ITheme> {
    theme: &'a T,
    severity: Option<Severity>,
}

impl<T: ITheme> ISnippetTheme for MischiefSnippetTheme<'_, T> {
    fn fmt_gutter(&self, text: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_opt_style(text, self.theme.snippet_gutter_style(), f)
    }

    fn fmt_line_number(&self, text: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_opt_style(text, self.theme.snippet_gutter_style(), f)
    }

    fn fmt_origin(&self, text: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_opt_style(text, self.theme.default_style(), f)
    }

    fn fmt_source(&self, text: &str, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write_opt_style(text, self.theme.default_style(), f)
    }

    fn fmt_annotation(
        &self,
        kind: AnnotationKind,
        text: &str,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        let style = match kind {
            AnnotationKind::Primary => self
                .theme
                .severity_style(self.severity.or(Some(Severity::Error))),
            AnnotationKind::Secondary => self.theme.snippet_secondary_style(),
            AnnotationKind::Note => self.theme.default_style(),
            AnnotationKind::Help => self.theme.help_style().1.as_ref(),
        };
        write_opt_style(text, style, f)
    }

    fn fmt_label(
        &self,
        kind: AnnotationKind,
        text: &str,
        f: &mut fmt::Formatter<'_>,
    ) -> fmt::Result {
        self.fmt_annotation(kind, text, f)
    }
}

fn write_opt_style(text: &str, style: Option<&Style>, f: &mut fmt::Formatter<'_>) -> fmt::Result {
    if let Some(style) = style {
        write!(f, "{}", text.style(*style))
    } else {
        f.write_str(text)
    }
}

/// Rendering context used to format a [`mischief_core::IDiagnosis`] as a
/// diagnosis tree.
///
/// `RenderBundle` bundles together the configuration required to render
/// a diagnosis, including the theme, indentation strategy,
/// and wrapping width.
///
/// The renderer converts a diagnosis chain into a hierarchical tree
/// representation using the `arbor` crate.
pub struct RenderBundle<'a, D: ?Sized, I, T> {
    /// The diagnosis being rendered.
    pub diagnosis: &'a D,

    /// Theme used for styling output.
    pub theme: T,

    /// Indentation strategy used for the diagnosis tree.
    pub indent: I,

    /// Maximum line width used during rendering.
    #[cfg(feature = "textwrap")]
    pub width: usize,
}

impl<D: IDiagnosis + ?Sized, I: IIndent, T: ITheme> RenderBundle<'_, D, I, T> {
    fn render_header(&self, diagnosis: &dyn IDiagnosis, theme: &T) -> String {
        let mut buffer = String::new();
        let severity_color = theme.severity_style(diagnosis.severity());

        if let Some(s) = diagnosis.severity() {
            let _ = Self::apply_style(&mut buffer, s.as_str(), severity_color);
        }

        if let Some(s) = diagnosis.code() {
            let _ = Self::apply_code_style(&mut buffer, s, severity_color);
        }

        if let Some(s) = diagnosis.url() {
            let _ = Self::apply_hyperlink_style(&mut buffer, s, "(link)", theme.hyperlink_style());
        }

        if diagnosis.severity().is_some() || diagnosis.code().is_some() || diagnosis.url().is_some()
        {
            let _ = buffer.write_str(": ");
        }

        let _ = Self::apply_style(
            &mut buffer,
            &DescriptionDisplay(diagnosis),
            theme.description_style(),
        );

        buffer
    }

    fn render_help(&self, help: &str, theme: &T) -> String {
        let mut buffer = String::new();
        let _ = Self::apply_style(&mut buffer, "help: ", theme.help_style().0.as_ref());
        let _ = Self::apply_style(&mut buffer, help, theme.help_style().1.as_ref());
        buffer
    }

    /// Formats a single diagnosis entry as a styled string.
    ///
    /// The output may include severity labels, error codes, hyperlinks,
    /// descriptions, and optional help messages depending on the
    /// metadata provided by the diagnosis.
    pub fn render(&self, diagnosis: &dyn IDiagnosis, theme: &T) -> String {
        let mut buffer = self.render_header(diagnosis, theme);

        if let Some(s) = diagnosis.help() {
            let _ = writeln!(buffer);
            buffer.push_str(&self.render_help(s, theme));
        }

        buffer
    }

    /// Applies a text style to a displayable value and writes it into the
    /// buffer.
    fn apply_style(
        buffer: &mut String,
        text: &(impl fmt::Display + ?Sized),
        style: Option<&owo_colors::Style>,
    ) -> core::fmt::Result {
        if let Some(style) = style {
            write!(buffer, "{}", text.style(*style))
        } else {
            write!(buffer, "{text}")
        }
    }

    /// Applies a text style to a bracketed error code and writes it into the
    /// buffer.
    fn apply_code_style(
        buffer: &mut String,
        code: &str,
        style: Option<&owo_colors::Style>,
    ) -> core::fmt::Result {
        if let Some(style) = style {
            let bracketed = format!("[{code}]");
            write!(buffer, "{}", bracketed.style(*style))
        } else {
            write!(buffer, "[{code}]")
        }
    }

    /// Writes a hyperlink into the buffer using the configured format.
    ///
    /// Depending on the theme configuration, hyperlinks may be rendered
    /// as terminal hyperlinks or plain text representations.
    fn apply_hyperlink_style(
        buffer: &mut String,
        hyperlink: &str,
        text: &str,
        style: &(Option<Style>, HyperlinkFormat),
    ) -> core::fmt::Result {
        match style {
            (Some(s), HyperlinkFormat::Link) => {
                let osc = format!("\x1b]8;;{hyperlink}\x1b\\{text}\x1b]8;;\x1b\\");
                write!(buffer, "{}", osc.style(*s))
            }
            (Some(s), HyperlinkFormat::Plain) => write!(buffer, "<{}>", hyperlink.style(*s)),
            (None, HyperlinkFormat::Link) => {
                write!(buffer, "\x1b]8;;{hyperlink}\x1b\\{text}\x1b]8;;\x1b\\")
            }
            (None, HyperlinkFormat::Plain) => write!(buffer, "<{hyperlink}>"),
        }
    }
}

impl<D: IDiagnosis, I: IIndent, T: ITheme> fmt::Display for RenderBundle<'_, D, I, T> {
    /// Renders the entire diagnosis as a formatted tree.
    ///
    /// Each diagnosis in the causal chain is converted into a tree
    /// node and rendered using the configured indentation and theme.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut nodes: Vec<&dyn IDiagnosis> = Vec::new();
        let mut cur: Option<&dyn IDiagnosis> = Some(self.diagnosis as &dyn IDiagnosis);
        while let Some(node) = cur {
            nodes.push(node);
            cur = node.source();
        }

        let has_spans = nodes.iter().any(|n| !n.code_spans().is_empty());
        if !has_spans {
            let mut tree =
                OwnedTree::new(self.render(self.diagnosis as &dyn IDiagnosis, &self.theme));

            for node in nodes.into_iter().skip(1) {
                tree.push(self.render(node, &self.theme));
            }

            let render = OwnedRender::new(&tree, &self.indent);
            #[cfg(feature = "textwrap")]
            let render = render.with_width(self.width);

            return write!(f, "Error: {render}");
        }

        f.write_str("Error: ")?;
        let total = nodes.len();
        for (idx, node) in nodes.iter().enumerate() {
            let layer = if idx == 0 {
                Layer::Root
            } else if idx + 1 == total {
                Layer::Bottom
            } else if idx == 1 {
                Layer::Top
            } else {
                Layer::Middle
            };

            let first_prefix = self.indent.get_indent(layer, Line::First);
            let other_prefix = self.indent.get_indent(layer, Line::Other);
            let root_prefix = if idx == 0 {
                ""
            } else {
                // Match `arbor`'s single-level child layout under `Error: `.
                ""
            };
            let _ = root_prefix;

            let header = self.render_header(*node, &self.theme);
            write_prefixed_prose(
                f,
                &header,
                first_prefix,
                other_prefix,
                #[cfg(feature = "textwrap")]
                self.width,
            )?;

            #[cfg_attr(not(feature = "textwrap"), allow(unused_mut))]
            let mut snippet_opts = self.theme.snippet_options();
            #[cfg(feature = "textwrap")]
            if self.width > 0 && snippet_opts.max_width == 0 {
                snippet_opts.max_width = self.width.saturating_sub(4);
            }
            let decor = self.theme.snippet_decor();
            let snippet_theme = MischiefSnippetTheme {
                theme: &self.theme,
                severity: node.severity(),
            };

            for snippet in node.code_spans() {
                let rendered = SnippetRenderer::new(snippet)
                    .with_decor(decor)
                    .with_theme(&snippet_theme)
                    .with_options(snippet_opts)
                    .to_string();
                for line in rendered.lines() {
                    writeln!(f, "{other_prefix}{line}")?;
                }
            }

            if let Some(help) = node.help() {
                let help_text = self.render_help(help, &self.theme);
                write_prefixed_prose(
                    f,
                    &help_text,
                    other_prefix,
                    other_prefix,
                    #[cfg(feature = "textwrap")]
                    self.width,
                )?;
            }
        }

        Ok(())
    }
}

fn write_prefixed_prose(
    f: &mut fmt::Formatter<'_>,
    text: &str,
    first_prefix: &str,
    other_prefix: &str,
    #[cfg(feature = "textwrap")] width: usize,
) -> fmt::Result {
    if text.is_empty() {
        return writeln!(f, "{first_prefix}");
    }

    #[cfg(feature = "textwrap")]
    let budget = if width > 0 {
        width.saturating_sub(
            first_prefix
                .chars()
                .count()
                .max(other_prefix.chars().count()),
        )
    } else {
        0
    };
    #[cfg(not(feature = "textwrap"))]
    let budget = 0usize;

    let mut is_first = true;
    for raw_line in text.lines() {
        if budget == 0 || raw_line.chars().count() <= budget {
            let prefix = if is_first {
                is_first = false;
                first_prefix
            } else {
                other_prefix
            };
            writeln!(f, "{prefix}{raw_line}")?;
            continue;
        }

        let mut current = String::new();
        for word in raw_line.split_whitespace() {
            let word_len = word.chars().count();
            let cur_len = current.chars().count();
            if cur_len > 0 && cur_len + 1 + word_len > budget {
                let prefix = if is_first {
                    is_first = false;
                    first_prefix
                } else {
                    other_prefix
                };
                writeln!(f, "{prefix}{current}")?;
                current.clear();
            }
            if !current.is_empty() {
                current.push(' ');
            }
            current.push_str(word);
        }
        let prefix = if is_first {
            is_first = false;
            first_prefix
        } else {
            other_prefix
        };
        writeln!(f, "{prefix}{current}")?;
    }
    Ok(())
}
pub fn render_diagnosis<D>(diagnosis: &D, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result
where
    D: IDiagnosis,
{
    let bundle = RenderBundle {
        diagnosis,
        theme: MischiefTheme::default(),
        indent: MischiefIndent::default(),
        #[cfg(feature = "textwrap")]
        width: match terminal_size::terminal_size() {
            Some((w, _)) => w.0 as usize,
            None => 0,
        },
    };
    writeln!(f, "{bundle}")
}

#[cfg(all(feature = "backtrace", debug_assertions))]
pub fn render_backtrace(
    backtrace: &backtrace::Backtrace,
    f: &mut fmt::Formatter<'_>,
) -> fmt::Result {
    let title = " Backtrace ";

    let width =
        terminal_size::terminal_size().map_or(80, |(terminal_size::Width(w), _)| w as usize);
    let padding = width.saturating_sub(title.len());
    let left = padding / 2;
    let right = padding - left;

    let indent: &'static str = cfg_select! {
        feature = "pretty" => "╰─",
        _ => "`-",
    };
    let rule_char: &'static str = cfg_select! {
        feature = "pretty" => "═",
        _ => "=",
    };

    cfg_select! {
        feature = "color" => {
            use owo_colors::CssColors::CadetBlue;

            writeln!(
                f,
                "{}{}{}",
                rule_char
                    .repeat(left)
                    .fg::<owo_colors::colors::BrightBlack>(),
                title.bold(),
                rule_char
                    .repeat(right)
                    .fg::<owo_colors::colors::BrightBlack>(),
            )?;

            // write frames
            for (idx, frame) in backtrace.frames().iter().enumerate() {
                for symbol in frame.symbols() {
                    let name = symbol
                        .name()
                        .map_or_else(|| "<unknown>".into(), |n| n.to_string());

                    writeln!(f, "{:>4}: {}", idx.color(CadetBlue), name.color(CadetBlue))?;

                    if let Some(file) = symbol.filename() {
                        write!(f, "   {} {}", indent.color(CadetBlue), file.display())?;

                        if let Some(line) = symbol.lineno() {
                            write!(f, ":{line}")?;
                        }

                        writeln!(f)?;
                    }
                }
            }
        }
        _ => {
            writeln!(
                f,
                "{}{}{}",
                rule_char.repeat(left),
                title,
                rule_char.repeat(right),
            )?;

            // write frames
            for (idx, frame) in backtrace.frames().iter().enumerate() {
                for symbol in frame.symbols() {
                    let name = symbol
                        .name()
                        .map_or_else(|| "<unknown>".into(), |n| n.to_string());

                    writeln!(f, "{:>4}: {}", idx, name)?;

                    if let Some(file) = symbol.filename() {
                        write!(f, "   {} {}", indent, file.display())?;

                        if let Some(line) = symbol.lineno() {
                            write!(f, ":{line}")?;
                        }

                        writeln!(f)?;
                    }
                }
            }
        }
    };
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct FormattedDiagnosis;

    impl IDiagnosis for FormattedDiagnosis {
        fn description(&self) -> &str { "borrowed description" }

        fn fmt_description(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("formatted description")
        }

        fn source(&self) -> Option<&dyn IDiagnosis> { None }

        fn code(&self) -> Option<&str> { None }

        fn severity(&self) -> Option<Severity> { None }

        fn help(&self) -> Option<&str> { None }

        fn url(&self) -> Option<&str> { None }
    }

    struct Renderer(FormattedDiagnosis);

    impl fmt::Display for Renderer {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result { render_diagnosis(&self.0, f) }
    }

    #[test]
    fn verbose_renderer_uses_fmt_description() {
        let rendered = Renderer(FormattedDiagnosis).to_string();

        assert!(rendered.contains("formatted description"));
        assert!(!rendered.contains("borrowed description"));
    }

    #[test]
    fn default_indent_root_first_has_trailing_space() {
        let indent = MischiefIndent::default();
        assert!(indent.root_first.contains("x "));
    }

    #[test]
    fn render_diagnosis_works_with_dyn_trait_reference() {
        let diagnosis: &dyn IDiagnosis = &FormattedDiagnosis;
        let mut out = String::new();
        struct DynRenderer<'a>(&'a dyn IDiagnosis);
        impl fmt::Display for DynRenderer<'_> {
            fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                render_diagnosis(&self.0, f)
            }
        }
        write!(out, "{}", DynRenderer(diagnosis)).unwrap();
        assert!(out.contains("formatted description"));
    }
}
