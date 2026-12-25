use crate::AnnotationKind;

/// Trait providing glyph and border strings for snippet rendering.
pub trait IDecor {
    /// Opening prefix before the origin/location header.
    fn header_top_left(&self) -> &str;

    /// Closing suffix after the origin/location header.
    fn header_top_right(&self) -> &str;

    /// Vertical gutter separator between line numbers and code.
    fn gutter_pipe(&self) -> &str;

    /// Gutter marker emitted for folded line ranges.
    fn gutter_break(&self) -> &str;

    /// Footer border emitted at the bottom of a snippet.
    fn footer_bottom_left(&self) -> &str;

    /// Underline character used for [`AnnotationKind::Primary`].
    fn primary_underline(&self) -> char;

    /// Underline character used for [`AnnotationKind::Secondary`].
    fn secondary_underline(&self) -> char;

    /// Underline character used for [`AnnotationKind::Note`].
    fn note_underline(&self) -> char;

    /// Underline character used for [`AnnotationKind::Help`].
    fn help_underline(&self) -> char;

    /// Pointer character used for zero-length point spans.
    fn pointer(&self) -> char;

    /// Top corner of a multi-line span bracket.
    fn multiline_top(&self) -> &str;

    /// Vertical bar of a multi-line span bracket.
    fn multiline_mid(&self) -> &str;

    /// Bottom corner of a multi-line span bracket.
    fn multiline_bottom(&self) -> &str;

    /// Horizontal arm connecting a multi-line bracket to code.
    fn multiline_horiz(&self) -> char;

    /// Tee glyph when a connector passes through an underline.
    fn connector_tee(&self) -> &str;

    /// Corner glyph at the bottom of a label connector.
    fn connector_corner(&self) -> &str;

    /// Vertical bar of a label connector.
    fn connector_bar(&self) -> &str;

    /// Horizontal dash of a label connector.
    fn connector_horiz(&self) -> &str;

    /// Ellipsis string used when horizontally cropping long lines.
    fn ellipsis(&self) -> &str;

    /// Returns the underline character for the given [`AnnotationKind`].
    fn underline_char(&self, kind: AnnotationKind) -> char {
        match kind {
            AnnotationKind::Primary => self.primary_underline(),
            AnnotationKind::Secondary => self.secondary_underline(),
            AnnotationKind::Note => self.note_underline(),
            AnnotationKind::Help => self.help_underline(),
        }
    }
}

/// Configurable glyph set for snippet rendering.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Decor {
    /// Opening prefix before the origin/location header.
    pub header_top_left: &'static str,
    /// Closing suffix after the origin/location header.
    pub header_top_right: &'static str,
    /// Vertical gutter separator between line numbers and code.
    pub gutter_pipe: &'static str,
    /// Gutter marker emitted for folded line ranges.
    pub gutter_break: &'static str,
    /// Footer border emitted at the bottom of a snippet.
    pub footer_bottom_left: &'static str,
    /// Underline character used for [`AnnotationKind::Primary`].
    pub primary_underline: char,
    /// Underline character used for [`AnnotationKind::Secondary`].
    pub secondary_underline: char,
    /// Underline character used for [`AnnotationKind::Note`].
    pub note_underline: char,
    /// Underline character used for [`AnnotationKind::Help`].
    pub help_underline: char,
    /// Pointer character used for zero-length point spans.
    pub pointer: char,
    /// Top corner of a multi-line span bracket.
    pub multiline_top: &'static str,
    /// Vertical bar of a multi-line span bracket.
    pub multiline_mid: &'static str,
    /// Bottom corner of a multi-line span bracket.
    pub multiline_bottom: &'static str,
    /// Horizontal arm connecting a multi-line bracket to code.
    pub multiline_horiz: char,
    /// Tee glyph when a connector passes through an underline.
    pub connector_tee: &'static str,
    /// Corner glyph at the bottom of a label connector.
    pub connector_corner: &'static str,
    /// Vertical bar of a label connector.
    pub connector_bar: &'static str,
    /// Horizontal dash of a label connector.
    pub connector_horiz: &'static str,
    /// Ellipsis string used when horizontally cropping long lines.
    pub ellipsis: &'static str,
}

impl Decor {
    /// Rounded Unicode box preset matching `arbor` and `mischief`.
    pub const fn unicode() -> Self {
        Self {
            header_top_left: "╭─[",
            header_top_right: "]",
            gutter_pipe: "│",
            gutter_break: "⋮",
            footer_bottom_left: "╰─",
            primary_underline: '^',
            secondary_underline: '-',
            note_underline: '-',
            help_underline: '~',
            pointer: '^',
            multiline_top: "╭",
            multiline_mid: "│",
            multiline_bottom: "╰",
            multiline_horiz: '─',
            connector_tee: "┬",
            connector_corner: "╰",
            connector_bar: "│",
            connector_horiz: "─",
            ellipsis: "…",
        }
    }

    /// `rustc` / `annotate-snippets` Unicode preset.
    pub const fn rustc() -> Self {
        Self {
            header_top_left: "╭▸ ",
            header_top_right: "",
            gutter_pipe: "│",
            gutter_break: "⋮",
            footer_bottom_left: "╰╴",
            primary_underline: '^',
            secondary_underline: '-',
            note_underline: '-',
            help_underline: '~',
            pointer: '^',
            multiline_top: "╭",
            multiline_mid: "│",
            multiline_bottom: "╰",
            multiline_horiz: '─',
            connector_tee: "┬",
            connector_corner: "╰",
            connector_bar: "│",
            connector_horiz: "─",
            ellipsis: "…",
        }
    }

    /// Pure ASCII preset for terminals without Unicode support.
    pub const fn ascii() -> Self {
        Self {
            header_top_left: "--> ",
            header_top_right: "",
            gutter_pipe: "|",
            gutter_break: "...",
            footer_bottom_left: "`--",
            primary_underline: '^',
            secondary_underline: '-',
            note_underline: '-',
            help_underline: '~',
            pointer: '^',
            multiline_top: "/",
            multiline_mid: "|",
            multiline_bottom: "\\",
            multiline_horiz: '-',
            connector_tee: "+",
            connector_corner: "`",
            connector_bar: "|",
            connector_horiz: "-",
            ellipsis: "...",
        }
    }
}

impl Default for Decor {
    fn default() -> Self { Self::unicode() }
}

impl IDecor for Decor {
    fn header_top_left(&self) -> &str { self.header_top_left }
    fn header_top_right(&self) -> &str { self.header_top_right }
    fn gutter_pipe(&self) -> &str { self.gutter_pipe }
    fn gutter_break(&self) -> &str { self.gutter_break }
    fn footer_bottom_left(&self) -> &str { self.footer_bottom_left }
    fn primary_underline(&self) -> char { self.primary_underline }
    fn secondary_underline(&self) -> char { self.secondary_underline }
    fn note_underline(&self) -> char { self.note_underline }
    fn help_underline(&self) -> char { self.help_underline }
    fn pointer(&self) -> char { self.pointer }
    fn multiline_top(&self) -> &str { self.multiline_top }
    fn multiline_mid(&self) -> &str { self.multiline_mid }
    fn multiline_bottom(&self) -> &str { self.multiline_bottom }
    fn multiline_horiz(&self) -> char { self.multiline_horiz }
    fn connector_tee(&self) -> &str { self.connector_tee }
    fn connector_corner(&self) -> &str { self.connector_corner }
    fn connector_bar(&self) -> &str { self.connector_bar }
    fn connector_horiz(&self) -> &str { self.connector_horiz }
    fn ellipsis(&self) -> &str { self.ellipsis }
}

impl<T: IDecor + ?Sized> IDecor for &T {
    fn header_top_left(&self) -> &str { (**self).header_top_left() }
    fn header_top_right(&self) -> &str { (**self).header_top_right() }
    fn gutter_pipe(&self) -> &str { (**self).gutter_pipe() }
    fn gutter_break(&self) -> &str { (**self).gutter_break() }
    fn footer_bottom_left(&self) -> &str { (**self).footer_bottom_left() }
    fn primary_underline(&self) -> char { (**self).primary_underline() }
    fn secondary_underline(&self) -> char { (**self).secondary_underline() }
    fn note_underline(&self) -> char { (**self).note_underline() }
    fn help_underline(&self) -> char { (**self).help_underline() }
    fn pointer(&self) -> char { (**self).pointer() }
    fn multiline_top(&self) -> &str { (**self).multiline_top() }
    fn multiline_mid(&self) -> &str { (**self).multiline_mid() }
    fn multiline_bottom(&self) -> &str { (**self).multiline_bottom() }
    fn multiline_horiz(&self) -> char { (**self).multiline_horiz() }
    fn connector_tee(&self) -> &str { (**self).connector_tee() }
    fn connector_corner(&self) -> &str { (**self).connector_corner() }
    fn connector_bar(&self) -> &str { (**self).connector_bar() }
    fn connector_horiz(&self) -> &str { (**self).connector_horiz() }
    fn ellipsis(&self) -> &str { (**self).ellipsis() }
}
