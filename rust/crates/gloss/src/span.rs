use alloc::borrow::Cow;
use core::ops::{Range, RangeInclusive};

/// A byte range within a source text.
///
/// A length of `0` represents a point span (such as an end-of-file or
/// insertion-point caret).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct SourceSpan {
    offset: usize,
    len: usize,
}

impl SourceSpan {
    /// Creates a new [`SourceSpan`] from a byte offset and byte length.
    pub const fn new(offset: usize, len: usize) -> Self { Self { offset, len } }

    /// Creates a zero-length point span at `offset`.
    pub const fn point(offset: usize) -> Self { Self { offset, len: 0 } }

    /// Creates a [`SourceSpan`] from a half-open byte range.
    pub const fn from_range(range: Range<usize>) -> Self {
        Self {
            offset: range.start,
            len: range.end.saturating_sub(range.start),
        }
    }

    /// Returns the starting byte offset of the span.
    pub const fn offset(&self) -> usize { self.offset }

    /// Returns the byte length of the span.
    pub const fn len(&self) -> usize { self.len }

    /// Returns the exclusive ending byte offset (`offset + len`).
    pub const fn end(&self) -> usize { self.offset.saturating_add(self.len) }

    /// Returns the span as a half-open byte `Range<usize>`.
    pub const fn range(&self) -> Range<usize> { self.offset..self.end() }

    /// Returns `true` when this is a zero-length point span.
    pub const fn is_empty(&self) -> bool { self.len == 0 }

    /// Resolves 1-based `(line, col)` and a character length into a byte
    /// [`SourceSpan`].
    ///
    /// Returns `None` if `line == 0` or `line` exceeds the number of lines in
    /// `source`. `col` is 1-based in Unicode scalar values and is safely
    /// clamped to the line's end; `len` is counted in Unicode scalar values
    /// (with `0` producing a point span).
    pub fn from_line_col(source: &str, line: usize, col: usize, len: usize) -> Option<Self> {
        let start = resolve_line_col_offset(source, line, col)?;
        if len == 0 {
            return Some(Self::point(start));
        }

        let mut end = start;
        let mut remaining = len;
        let mut chars = source[start..].chars().peekable();
        while let Some(ch) = chars.next() {
            if remaining == 0 || ch == '\n' || (ch == '\r' && chars.peek() == Some(&'\n')) {
                break;
            }
            end += ch.len_utf8();
            remaining -= 1;
        }
        Some(Self::from_range(start..end))
    }

    /// Resolves a 1-based `(line, col)` start and end pair into a byte
    /// [`SourceSpan`].
    ///
    /// Returns `None` if either line is `0` or out of bounds.
    pub fn from_line_col_range(
        source: &str,
        start: (usize, usize),
        end: (usize, usize),
    ) -> Option<Self> {
        let start_offset = resolve_line_col_offset(source, start.0, start.1)?;
        let end_offset = resolve_line_col_offset(source, end.0, end.1)?;
        if end_offset <= start_offset {
            Some(Self::point(start_offset))
        } else {
            Some(Self::from_range(start_offset..end_offset))
        }
    }
}

fn resolve_line_col_offset(source: &str, line: usize, col: usize) -> Option<usize> {
    if line == 0 {
        return None;
    }

    let mut current_line = 1usize;
    let mut line_start = 0usize;

    if line > 1 {
        let mut found = false;
        for (idx, byte) in source.bytes().enumerate() {
            if byte == b'\n' {
                current_line += 1;
                if current_line == line {
                    line_start = idx + 1;
                    found = true;
                    break;
                }
            }
        }
        if !found {
            return None;
        }
    }

    let line_slice = match source[line_start..].find('\n') {
        Some(rel_end) => &source[line_start..line_start + rel_end],
        None => &source[line_start..],
    };
    let line_slice = line_slice.strip_suffix('\r').unwrap_or(line_slice);

    if col <= 1 {
        return Some(line_start);
    }

    let target_chars = col - 1;
    let mut offset = line_start;
    for (idx, ch) in line_slice.chars().enumerate() {
        if idx >= target_chars {
            break;
        }
        offset += ch.len_utf8();
    }
    Some(offset)
}

impl From<Range<usize>> for SourceSpan {
    fn from(range: Range<usize>) -> Self { Self::from_range(range) }
}

impl From<RangeInclusive<usize>> for SourceSpan {
    fn from(range: RangeInclusive<usize>) -> Self {
        let start = *range.start();
        let end = (*range.end()).saturating_add(1);
        Self::from_range(start..end)
    }
}

impl From<(usize, usize)> for SourceSpan {
    fn from((offset, len): (usize, usize)) -> Self { Self::new(offset, len) }
}

impl From<usize> for SourceSpan {
    fn from(offset: usize) -> Self { Self::point(offset) }
}

/// Semantic role of an [`Annotation`] within a [`crate::Snippet`].
#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AnnotationKind {
    /// Primary error or diagnostic focus.
    #[default]
    Primary,
    /// Supporting context span.
    Secondary,
    /// Informational note attached to a span.
    Note,
    /// Actionable suggestion attached to a span.
    Help,
}

/// A labeled or unlabeled highlight over a [`SourceSpan`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Annotation {
    span: SourceSpan,
    kind: AnnotationKind,
    label: Option<Cow<'static, str>>,
}

impl Annotation {
    /// Creates a new [`Annotation`] with the given span, kind, and optional
    /// label.
    pub fn new(
        span: impl Into<SourceSpan>,
        kind: AnnotationKind,
        label: Option<Cow<'static, str>>,
    ) -> Self {
        Self {
            span: span.into(),
            kind,
            label,
        }
    }

    /// Creates an unlabeled [`AnnotationKind::Primary`] annotation.
    pub fn primary(span: impl Into<SourceSpan>) -> Self {
        Self::new(span, AnnotationKind::Primary, None)
    }

    /// Creates an unlabeled [`AnnotationKind::Secondary`] annotation.
    pub fn secondary(span: impl Into<SourceSpan>) -> Self {
        Self::new(span, AnnotationKind::Secondary, None)
    }

    /// Creates an unlabeled [`AnnotationKind::Note`] annotation.
    pub fn note(span: impl Into<SourceSpan>) -> Self {
        Self::new(span, AnnotationKind::Note, None)
    }

    /// Creates an unlabeled [`AnnotationKind::Help`] annotation.
    pub fn help(span: impl Into<SourceSpan>) -> Self {
        Self::new(span, AnnotationKind::Help, None)
    }

    /// Attaches or replaces the annotation's label.
    pub fn with_label(mut self, label: impl Into<Cow<'static, str>>) -> Self {
        self.label = Some(label.into());
        self
    }

    /// Returns the highlighted byte span.
    pub const fn span(&self) -> SourceSpan { self.span }

    /// Returns the semantic kind of this annotation.
    pub const fn kind(&self) -> AnnotationKind { self.kind }

    /// Returns the optional label text.
    pub fn label(&self) -> Option<&str> { self.label.as_deref() }
}

impl From<SourceSpan> for Annotation {
    fn from(span: SourceSpan) -> Self { Self::primary(span) }
}

impl From<Range<usize>> for Annotation {
    fn from(range: Range<usize>) -> Self { Self::primary(range) }
}
