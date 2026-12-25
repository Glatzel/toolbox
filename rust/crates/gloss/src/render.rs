use alloc::format;
use alloc::string::{String, ToString};
use alloc::vec;
use alloc::vec::Vec;
use core::fmt::{self, Display, Write as _};

use crate::decor::IDecor;
use crate::source::Snippet;
use crate::theme::{IHighlighter, ISnippetTheme, NoHighlight, PlainTheme};
use crate::{Annotation, AnnotationKind, Decor};

/// Layout and formatting options for [`SnippetRenderer`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RenderOptions {
    /// Number of context lines shown before each annotated line.
    pub context_lines_before: usize,
    /// Number of context lines shown after each annotated line.
    pub context_lines_after: usize,
    /// Whether to collapse large gaps between annotated regions.
    pub fold: bool,
    /// Maximum number of hidden lines before a fold marker is emitted.
    pub fold_threshold: usize,
    /// Tab stop width used when expanding `\t` characters.
    pub tab_width: usize,
    /// Maximum total line width (`0` disables horizontal windowing).
    pub max_width: usize,
    /// Whether to render line numbers in the gutter.
    pub show_line_numbers: bool,
    /// Whether to render the origin header when `Snippet::origin()` is set.
    pub show_origin: bool,
    /// Whether to include `:line:col` in the origin header.
    pub show_header_location: bool,
    /// Replace line numbers with `LL` for deterministic snapshot testing.
    pub anonymize_line_numbers: bool,
}

impl Default for RenderOptions {
    fn default() -> Self {
        Self {
            context_lines_before: 1,
            context_lines_after: 1,
            fold: true,
            fold_threshold: 2,
            tab_width: 4,
            max_width: 0,
            show_line_numbers: true,
            show_origin: true,
            show_header_location: true,
            anonymize_line_numbers: false,
        }
    }
}

/// Configurable renderer for a [`Snippet`].
pub struct SnippetRenderer<'a, D = Decor, T = PlainTheme, H = NoHighlight> {
    /// Snippet to render.
    pub snippet: &'a Snippet,
    /// Glyph/border preset or custom [`IDecor`] implementation.
    pub decor: D,
    /// Styling theme implementing [`ISnippetTheme`].
    pub theme: T,
    /// Optional syntax highlighter implementing [`IHighlighter`].
    pub highlighter: H,
    /// Layout options.
    pub options: RenderOptions,
}

impl<'a> SnippetRenderer<'a, Decor, PlainTheme, NoHighlight> {
    /// Creates a renderer with default Unicode decor, plain theme, and no
    /// syntax highlighting.
    pub fn new(snippet: &'a Snippet) -> Self {
        Self {
            snippet,
            decor: Decor::unicode(),
            theme: PlainTheme,
            highlighter: NoHighlight,
            options: RenderOptions::default(),
        }
    }
}

impl<'a, D, T, H> SnippetRenderer<'a, D, T, H> {
    /// Replaces the decor preset or implementation.
    pub fn with_decor<D2>(self, decor: D2) -> SnippetRenderer<'a, D2, T, H> {
        SnippetRenderer {
            snippet: self.snippet,
            decor,
            theme: self.theme,
            highlighter: self.highlighter,
            options: self.options,
        }
    }

    /// Replaces the styling theme.
    pub fn with_theme<T2>(self, theme: T2) -> SnippetRenderer<'a, D, T2, H> {
        SnippetRenderer {
            snippet: self.snippet,
            decor: self.decor,
            theme,
            highlighter: self.highlighter,
            options: self.options,
        }
    }

    /// Replaces the syntax highlighter.
    pub fn with_highlighter<H2>(self, highlighter: H2) -> SnippetRenderer<'a, D, T, H2> {
        SnippetRenderer {
            snippet: self.snippet,
            decor: self.decor,
            theme: self.theme,
            highlighter,
            options: self.options,
        }
    }

    /// Replaces the layout options.
    pub const fn with_options(mut self, options: RenderOptions) -> Self {
        self.options = options;
        self
    }
}

#[derive(Debug, Clone, Copy)]
struct LineInfo<'a> {
    index: usize,
    line_number: usize,
    byte_start: usize,
    byte_end: usize,
    text: &'a str,
}

#[derive(Debug, Clone)]
struct ResolvedAnn<'a> {
    start_line: usize,
    end_line: usize,
    start_byte_in_line: usize,
    end_byte_in_line: usize,
    is_point: bool,
    kind: AnnotationKind,
    label: Option<&'a str>,
    track: usize,
}

#[derive(Debug, Clone)]
struct InlineSpan<'a> {
    col_start: usize,
    col_end: usize,
    is_point: bool,
    kind: AnnotationKind,
    label: Option<&'a str>,
}

impl<D, T, H> Display for SnippetRenderer<'_, D, T, H>
where
    D: IDecor,
    T: ISnippetTheme,
    H: IHighlighter,
{
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let src = self.snippet.source().as_str();
        let anns = self.snippet.annotations();

        if src.is_empty() && anns.is_empty() {
            if self.options.show_origin {
                if let Some(origin) = self.snippet.origin() {
                    self.write_header(f, origin, None, 0)?;
                    writeln!(f)?;
                }
            }
            return Ok(());
        }

        let lines = split_lines(src, self.snippet.line_start(), anns);
        if lines.is_empty() {
            return Ok(());
        }

        let resolved = resolve_annotations(src, &lines, anns);
        let num_tracks = resolved.iter().filter(|a| a.start_line < a.end_line).count();

        let visible_lines = compute_visible_lines(&lines, &resolved, &self.options);
        if visible_lines.is_empty() {
            return Ok(());
        }

        let max_line_no = visible_lines
            .iter()
            .map(|&idx| lines[idx].line_number)
            .max()
            .unwrap_or(1);

        let num_width = if !self.options.show_line_numbers {
            0
        } else if self.options.anonymize_line_numbers {
            2
        } else {
            digits_count(max_line_no)
        };

        let header_loc = primary_location(src, &lines, &resolved, self.options.tab_width);
        let mut wrote_header = false;
        if self.options.show_origin {
            if let Some(origin) = self.snippet.origin() {
                self.write_header(f, origin, header_loc, num_width)?;
                writeln!(f)?;
                wrote_header = true;
            }
        }

        if !wrote_header && !anns.is_empty() {
            self.write_gutter_blank(f, num_width, num_tracks, None)?;
            writeln!(f)?;
        }

        let pipe_width = display_width(self.decor.gutter_pipe());
        let gutter_total_width = if self.options.show_line_numbers {
            num_width + 1 + pipe_width + 1
        } else {
            pipe_width + 1
        } + if num_tracks > 0 { num_tracks + 1 } else { 0 };

        let mut prev_line_idx: Option<usize> = None;
        for &line_idx in &visible_lines {
            if let Some(prev) = prev_line_idx {
                if line_idx > prev + 1 {
                    self.write_fold_line(f, num_width, num_tracks)?;
                    writeln!(f)?;
                }
            }
            prev_line_idx = Some(line_idx);

            let line = &lines[line_idx];
            self.render_line(
                f,
                line,
                &resolved,
                num_width,
                num_tracks,
                gutter_total_width,
            )?;
        }

        self.write_footer(f, num_width)?;
        Ok(())
    }
}

impl<D, T, H> SnippetRenderer<'_, D, T, H>
where
    D: IDecor,
    T: ISnippetTheme,
    H: IHighlighter,
{
    fn write_header(
        &self,
        f: &mut fmt::Formatter<'_>,
        origin: &str,
        loc: Option<(usize, usize)>,
        num_width: usize,
    ) -> fmt::Result {
        if num_width > 0 {
            for _ in 0..=num_width {
                f.write_char(' ')?;
            }
        }
        self.theme.fmt_gutter(self.decor.header_top_left(), f)?;
        self.theme.fmt_origin(origin, f)?;
        if self.options.show_header_location {
            if let Some((line_no, col)) = loc {
                let loc_str = if self.options.anonymize_line_numbers {
                    format!(":LL:{col}")
                } else {
                    format!(":{line_no}:{col}")
                };
                self.theme.fmt_origin(&loc_str, f)?;
            }
        }
        self.theme.fmt_gutter(self.decor.header_top_right(), f)
    }

    fn write_footer(&self, f: &mut fmt::Formatter<'_>, num_width: usize) -> fmt::Result {
        if num_width > 0 {
            for _ in 0..=num_width {
                f.write_char(' ')?;
            }
        }
        self.theme.fmt_gutter(self.decor.footer_bottom_left(), f)
    }

    fn write_fold_line(
        &self,
        f: &mut fmt::Formatter<'_>,
        num_width: usize,
        num_tracks: usize,
    ) -> fmt::Result {
        if num_width > 0 {
            for _ in 0..=num_width {
                f.write_char(' ')?;
            }
        }
        self.theme.fmt_gutter(self.decor.gutter_break(), f)?;
        if num_tracks > 0 {
            for _ in 0..=num_tracks {
                f.write_char(' ')?;
            }
        }
        Ok(())
    }

    fn write_gutter_numbered(
        &self,
        f: &mut fmt::Formatter<'_>,
        line_no: usize,
        num_width: usize,
        resolved: &[ResolvedAnn<'_>],
        line_idx: usize,
        num_tracks: usize,
    ) -> fmt::Result {
        if self.options.show_line_numbers {
            let label = if self.options.anonymize_line_numbers {
                "LL".to_string()
            } else {
                line_no.to_string()
            };
            let pad = num_width.saturating_sub(label.len());
            for _ in 0..pad {
                f.write_char(' ')?;
            }
            self.theme.fmt_line_number(&label, f)?;
            f.write_char(' ')?;
        }
        self.theme.fmt_gutter(self.decor.gutter_pipe(), f)?;
        f.write_char(' ')?;

        if num_tracks > 0 {
            self.write_multiline_tracks(f, resolved, line_idx, num_tracks, false)?;
            f.write_char(' ')?;
        }
        Ok(())
    }

    fn write_gutter_blank(
        &self,
        f: &mut fmt::Formatter<'_>,
        num_width: usize,
        num_tracks: usize,
        multiline_state: Option<(&[ResolvedAnn<'_>], usize, bool)>,
    ) -> fmt::Result {
        if self.options.show_line_numbers {
            for _ in 0..=num_width {
                f.write_char(' ')?;
            }
        }
        self.theme.fmt_gutter(self.decor.gutter_pipe(), f)?;
        f.write_char(' ')?;

        if num_tracks > 0 {
            if let Some((resolved, line_idx, is_underline_row)) = multiline_state {
                self.write_multiline_tracks(
                    f,
                    resolved,
                    line_idx,
                    num_tracks,
                    is_underline_row,
                )?;
            } else {
                for _ in 0..num_tracks {
                    f.write_char(' ')?;
                }
            }
            f.write_char(' ')?;
        }
        Ok(())
    }

    fn write_multiline_tracks(
        &self,
        f: &mut fmt::Formatter<'_>,
        resolved: &[ResolvedAnn<'_>],
        line_idx: usize,
        num_tracks: usize,
        is_underline_row: bool,
    ) -> fmt::Result {
        for track_idx in 0..num_tracks {
            let ann = resolved
                .iter()
                .find(|a| a.start_line < a.end_line && a.track == track_idx);
            let Some(ann) = ann else {
                f.write_char(' ')?;
                continue;
            };

            if !is_underline_row {
                if line_idx > ann.start_line && line_idx <= ann.end_line {
                    self.theme
                        .fmt_annotation(ann.kind, self.decor.multiline_mid(), f)?;
                } else {
                    f.write_char(' ')?;
                }
            } else if line_idx == ann.start_line {
                self.theme
                    .fmt_annotation(ann.kind, self.decor.multiline_top(), f)?;
            } else if line_idx == ann.end_line {
                self.theme
                    .fmt_annotation(ann.kind, self.decor.multiline_bottom(), f)?;
            } else if line_idx > ann.start_line && line_idx < ann.end_line {
                self.theme
                    .fmt_annotation(ann.kind, self.decor.multiline_mid(), f)?;
            } else {
                f.write_char(' ')?;
            }
        }
        Ok(())
    }

    fn render_line(
        &self,
        f: &mut fmt::Formatter<'_>,
        line: &LineInfo<'_>,
        resolved: &[ResolvedAnn<'_>],
        num_width: usize,
        num_tracks: usize,
        gutter_total_width: usize,
    ) -> fmt::Result {
        let expanded = expand_tabs(line.text, self.options.tab_width);
        let mut inline_spans: Vec<InlineSpan<'_>> = Vec::new();
        let mut multiline_starts: Vec<&ResolvedAnn<'_>> = Vec::new();
        let mut multiline_ends: Vec<&ResolvedAnn<'_>> = Vec::new();

        for ann in resolved {
            if ann.start_line == ann.end_line && ann.start_line == line.index {
                let col_start =
                    byte_to_visual_col(line.text, ann.start_byte_in_line, self.options.tab_width);
                let col_end =
                    byte_to_visual_col(line.text, ann.end_byte_in_line, self.options.tab_width);
                inline_spans.push(InlineSpan {
                    col_start,
                    col_end: if ann.is_point {
                        col_start + 1
                    } else {
                        col_end.max(col_start + 1)
                    },
                    is_point: ann.is_point,
                    kind: ann.kind,
                    label: ann.label,
                });
            } else if ann.start_line < ann.end_line {
                if ann.start_line == line.index {
                    multiline_starts.push(ann);
                }
                if ann.end_line == line.index {
                    multiline_ends.push(ann);
                }
            }
        }

        let (cropped_line, window_start, left_pad_cols) = window_line(
            &expanded,
            &inline_spans,
            &self.decor,
            self.options.max_width,
            gutter_total_width,
        );

        self.write_gutter_numbered(
            f,
            line.line_number,
            num_width,
            resolved,
            line.index,
            num_tracks,
        )?;
        self.highlighter.highlight_line(&cropped_line, f)?;
        writeln!(f)?;

        // Shift inline spans to windowed visual coordinates.
        let cropped_width = display_width(&cropped_line);
        for span in &mut inline_spans {
            let shifted_start = span
                .col_start
                .saturating_sub(window_start)
                .saturating_add(left_pad_cols);
            let shifted_end = span
                .col_end
                .saturating_sub(window_start)
                .saturating_add(left_pad_cols);
            span.col_start = shifted_start.min(cropped_width);
            span.col_end = shifted_end.max(span.col_start + 1).min(cropped_width + 1);
        }

        for ann in multiline_starts {
            self.write_gutter_blank(
                f,
                num_width,
                num_tracks,
                Some((resolved, line.index, true)),
            )?;
            let col = byte_to_visual_col(line.text, ann.start_byte_in_line, self.options.tab_width)
                .saturating_sub(window_start)
                .saturating_add(left_pad_cols);
            let mut buf = String::new();
            for _ in 0..col {
                buf.push(self.decor.multiline_horiz());
            }
            buf.push(self.decor.pointer());
            self.theme.fmt_annotation(ann.kind, &buf, f)?;
            writeln!(f)?;
        }

        if !inline_spans.is_empty() {
            self.render_inline_annotations(
                f,
                &mut inline_spans,
                num_width,
                num_tracks,
                resolved,
                line.index,
            )?;
        }

        for ann in multiline_ends {
            self.write_gutter_blank(
                f,
                num_width,
                num_tracks,
                Some((resolved, line.index, true)),
            )?;
            let end_col =
                byte_to_visual_col(line.text, ann.end_byte_in_line, self.options.tab_width)
                    .saturating_sub(window_start)
                    .saturating_add(left_pad_cols)
                    .max(1);
            let mut buf = String::new();
            for _ in 0..end_col {
                buf.push(self.decor.multiline_horiz());
            }
            self.theme.fmt_annotation(ann.kind, &buf, f)?;
            if let Some(label) = ann.label {
                f.write_char(' ')?;
                self.theme.fmt_label(ann.kind, label, f)?;
            }
            writeln!(f)?;
        }

        Ok(())
    }

    fn render_inline_annotations(
        &self,
        f: &mut fmt::Formatter<'_>,
        spans: &mut [InlineSpan<'_>],
        num_width: usize,
        num_tracks: usize,
        resolved: &[ResolvedAnn<'_>],
        line_idx: usize,
    ) -> fmt::Result {
        spans.sort_by_key(|s| (s.col_start, s.col_end));

        let max_col = spans.iter().map(|s| s.col_end).max().unwrap_or(0);
        let mut cells: Vec<Option<(char, AnnotationKind)>> = vec![None; max_col];

        for span in spans.iter() {
            let ch = if span.is_point {
                self.decor.pointer()
            } else {
                self.decor.underline_char(span.kind)
            };
            for slot in &mut cells[span.col_start..span.col_end] {
                let replace = match slot {
                    None => true,
                    Some((_, existing_kind)) => {
                        kind_priority(span.kind) <= kind_priority(*existing_kind)
                    }
                };
                if replace {
                    *slot = Some((ch, span.kind));
                }
            }
        }

        // Check if a single rightmost label can sit inline on the underline row.
        let labeled_indices: Vec<usize> = spans
            .iter()
            .enumerate()
            .filter_map(|(i, s)| s.label.map(|_| i))
            .collect();

        let inline_idx = labeled_indices.last().copied().filter(|&last_i| {
            let span = &spans[last_i];
            !spans
                .iter()
                .enumerate()
                .any(|(j, other)| j != last_i && other.col_end > span.col_end)
        });

        self.write_gutter_blank(
            f,
            num_width,
            num_tracks,
            Some((resolved, line_idx, false)),
        )?;

        let mut col = 0;
        while col < cells.len() {
            if let Some((ch, kind)) = cells[col] {
                let mut run = String::new();
                run.push(ch);
                col += 1;
                while col < cells.len() {
                    if let Some((next_ch, next_kind)) = cells[col] {
                        if next_kind == kind {
                            run.push(next_ch);
                            col += 1;
                            continue;
                        }
                    }
                    break;
                }
                self.theme.fmt_annotation(kind, &run, f)?;
            } else {
                f.write_char(' ')?;
                col += 1;
            }
        }

        if let Some(idx) = inline_idx {
            if let Some(label) = spans[idx].label {
                f.write_char(' ')?;
                self.theme.fmt_label(spans[idx].kind, label, f)?;
            }
        }
        writeln!(f)?;

        // Emit stacked connector lines for any remaining labeled spans.
        let stacked: Vec<&InlineSpan<'_>> = labeled_indices
            .iter()
            .copied()
            .filter(|&i| Some(i) != inline_idx)
            .map(|i| &spans[i])
            .collect();

        for (stack_pos, span) in stacked.iter().enumerate().rev() {
            self.write_gutter_blank(
                f,
                num_width,
                num_tracks,
                Some((resolved, line_idx, false)),
            )?;

            let target_col = span.col_start;
            let mut cur_col = 0usize;
            for other in stacked.iter().take(stack_pos) {
                if other.col_start < target_col && other.col_start >= cur_col {
                    while cur_col < other.col_start {
                        f.write_char(' ')?;
                        cur_col += 1;
                    }
                    self.theme
                        .fmt_annotation(other.kind, self.decor.connector_bar(), f)?;
                    cur_col += 1;
                }
            }
            while cur_col < target_col {
                f.write_char(' ')?;
                cur_col += 1;
            }
            self.theme
                .fmt_annotation(span.kind, self.decor.connector_corner(), f)?;
            self.theme
                .fmt_annotation(span.kind, self.decor.connector_horiz(), f)?;
            if let Some(label) = span.label {
                f.write_char(' ')?;
                self.theme.fmt_label(span.kind, label, f)?;
            }
            writeln!(f)?;
        }

        Ok(())
    }
}

const fn kind_priority(kind: AnnotationKind) -> u8 {
    match kind {
        AnnotationKind::Primary => 0,
        AnnotationKind::Secondary => 1,
        AnnotationKind::Note => 2,
        AnnotationKind::Help => 3,
    }
}

fn split_lines<'a>(src: &'a str, line_start: usize, anns: &[Annotation]) -> Vec<LineInfo<'a>> {
    let mut lines = Vec::new();
    let mut byte_start = 0usize;
    let bytes = src.as_bytes();

    for (idx, &b) in bytes.iter().enumerate() {
        if b == b'\n' {
            let mut byte_end = idx;
            if byte_end > byte_start && bytes[byte_end - 1] == b'\r' {
                byte_end -= 1;
            }
            lines.push(LineInfo {
                index: lines.len(),
                line_number: line_start + lines.len(),
                byte_start,
                byte_end,
                text: &src[byte_start..byte_end],
            });
            byte_start = idx + 1;
        }
    }

    let has_eof_annotation = anns.iter().any(|a| a.span().offset() >= src.len());
    if byte_start < src.len() || lines.is_empty() || has_eof_annotation {
        let mut byte_end = src.len();
        if byte_end > byte_start && bytes[byte_end - 1] == b'\r' {
            byte_end -= 1;
        }
        lines.push(LineInfo {
            index: lines.len(),
            line_number: line_start + lines.len(),
            byte_start,
            byte_end,
            text: &src[byte_start..byte_end],
        });
    }

    lines
}

fn clamp_to_char_boundary(s: &str, idx: usize) -> usize {
    let mut i = idx.min(s.len());
    while i > 0 && !s.is_char_boundary(i) {
        i -= 1;
    }
    i
}

fn find_line_index(lines: &[LineInfo<'_>], offset: usize) -> usize {
    for (idx, line) in lines.iter().enumerate() {
        if offset <= line.byte_end || idx + 1 == lines.len() {
            return idx;
        }
        let next_start = lines[idx + 1].byte_start;
        if offset < next_start {
            return idx;
        }
    }
    lines.len().saturating_sub(1)
}

fn resolve_annotations<'a>(
    src: &str,
    lines: &[LineInfo<'_>],
    anns: &'a [Annotation],
) -> Vec<ResolvedAnn<'a>> {
    let mut resolved = Vec::with_capacity(anns.len());
    let mut next_track = 0usize;

    for ann in anns {
        let start = clamp_to_char_boundary(src, ann.span().offset());
        let end = clamp_to_char_boundary(src, ann.span().end()).max(start);
        let is_point = start == end;

        let start_line = find_line_index(lines, start);
        let end_lookup = if !is_point && end > start && src.as_bytes().get(end - 1) == Some(&b'\n')
        {
            end - 1
        } else {
            end
        };
        let end_line = find_line_index(lines, end_lookup).max(start_line);

        let start_byte_in_line = start
            .saturating_sub(lines[start_line].byte_start)
            .min(lines[start_line].text.len());
        let end_byte_in_line = end
            .saturating_sub(lines[end_line].byte_start)
            .min(lines[end_line].text.len());

        let track = if start_line < end_line {
            let t = next_track;
            next_track += 1;
            t
        } else {
            0
        };

        resolved.push(ResolvedAnn {
            start_line,
            end_line,
            start_byte_in_line,
            end_byte_in_line,
            is_point,
            kind: ann.kind(),
            label: ann.label(),
            track,
        });
    }

    resolved
}

fn compute_visible_lines(
    lines: &[LineInfo<'_>],
    resolved: &[ResolvedAnn<'_>],
    options: &RenderOptions,
) -> Vec<usize> {
    if lines.is_empty() {
        return Vec::new();
    }
    if resolved.is_empty() {
        return (0..lines.len()).collect();
    }

    let mut include = vec![false; lines.len()];
    for ann in resolved {
        let first = ann
            .start_line
            .saturating_sub(options.context_lines_before);
        let last = (ann.end_line + options.context_lines_after).min(lines.len() - 1);
        for slot in &mut include[first..=last] {
            *slot = true;
        }
    }

    if options.fold {
        // Fill small gaps <= fold_threshold so we don't emit a fold line for 1-2 lines.
        let mut idx = 0usize;
        while idx < include.len() {
            if !include[idx] {
                let gap_start = idx;
                while idx < include.len() && !include[idx] {
                    idx += 1;
                }
                let gap_end = idx;
                if gap_start > 0
                    && gap_end < include.len()
                    && gap_end - gap_start <= options.fold_threshold
                {
                    for slot in &mut include[gap_start..gap_end] {
                        *slot = true;
                    }
                }
            } else {
                idx += 1;
            }
        }
    } else if let (Some(first), Some(last)) = (
        include.iter().position(|&v| v),
        include.iter().rposition(|&v| v),
    ) {
        for slot in &mut include[first..=last] {
            *slot = true;
        }
    }

    include
        .into_iter()
        .enumerate()
        .filter_map(|(i, keep)| keep.then_some(i))
        .collect()
}

fn primary_location(
    src: &str,
    lines: &[LineInfo<'_>],
    resolved: &[ResolvedAnn<'_>],
    tab_width: usize,
) -> Option<(usize, usize)> {
    let target = resolved
        .iter()
        .find(|a| a.kind == AnnotationKind::Primary)
        .or_else(|| resolved.first())?;
    let line = &lines[target.start_line];
    let byte_in_line = clamp_to_char_boundary(line.text, target.start_byte_in_line);
    let visual_col = byte_to_visual_col(line.text, byte_in_line, tab_width);
    let _ = src;
    Some((line.line_number, visual_col + 1))
}

fn char_display_width(ch: char) -> usize {
    #[cfg(feature = "unicode-width")]
    {
        unicode_width::UnicodeWidthChar::width(ch).unwrap_or(0)
    }
    #[cfg(not(feature = "unicode-width"))]
    {
        let _ = ch;
        1
    }
}

fn display_width(text: &str) -> usize { text.chars().map(char_display_width).sum() }

fn byte_to_visual_col(line: &str, byte_in_line: usize, tab_width: usize) -> usize {
    let target = clamp_to_char_boundary(line, byte_in_line);
    let mut col = 0usize;
    for ch in line[..target].chars() {
        if ch == '\t' {
            if tab_width > 0 {
                col += tab_width - (col % tab_width);
            } else {
                col += 1;
            }
        } else {
            col += char_display_width(ch);
        }
    }
    col
}

fn expand_tabs(line: &str, tab_width: usize) -> String {
    if !line.contains('\t') {
        return line.to_string();
    }
    let mut out = String::with_capacity(line.len());
    let mut col = 0usize;
    for ch in line.chars() {
        if ch == '\t' {
            let spaces = if tab_width > 0 {
                tab_width - (col % tab_width)
            } else {
                1
            };
            for _ in 0..spaces {
                out.push(' ');
            }
            col += spaces;
        } else {
            out.push(ch);
            col += char_display_width(ch);
        }
    }
    out
}

fn window_line(
    expanded: &str,
    spans: &[InlineSpan<'_>],
    decor: &impl IDecor,
    max_width: usize,
    gutter_total_width: usize,
) -> (String, usize, usize) {
    if max_width == 0 {
        return (expanded.to_string(), 0, 0);
    }
    let code_budget = max_width.saturating_sub(gutter_total_width);
    if code_budget < 8 {
        return (expanded.to_string(), 0, 0);
    }

    let total_width = display_width(expanded);
    if total_width <= code_budget {
        return (expanded.to_string(), 0, 0);
    }

    let ellipsis = decor.ellipsis();
    let ellipsis_w = display_width(ellipsis).max(1);

    let (focus_start, focus_end) = if spans.is_empty() {
        (0, 0)
    } else {
        let min_c = spans.iter().map(|s| s.col_start).min().unwrap_or(0);
        let max_c = spans.iter().map(|s| s.col_end).max().unwrap_or(min_c);
        (min_c, max_c)
    };

    let focus_center = focus_start + focus_end.saturating_sub(focus_start) / 2;
    let mut win_start = focus_center.saturating_sub(code_budget / 2);
    if win_start + code_budget > total_width {
        win_start = total_width.saturating_sub(code_budget);
    }
    if focus_start < win_start + ellipsis_w && win_start > 0 {
        win_start = focus_start.saturating_sub(ellipsis_w + 2);
    }

    let has_left = win_start > 0;
    let left_pad = if has_left { ellipsis_w } else { 0 };
    let mut win_end = win_start + code_budget.saturating_sub(left_pad);
    let has_right = win_end < total_width;
    if has_right {
        win_end = win_end.saturating_sub(ellipsis_w);
    }

    let mut out = String::new();
    if has_left {
        out.push_str(ellipsis);
    }

    let mut col = 0usize;
    for ch in expanded.chars() {
        let w = char_display_width(ch);
        if col >= win_start && col + w <= win_end {
            out.push(ch);
        }
        col += w;
        if col >= win_end {
            break;
        }
    }

    if has_right {
        out.push_str(ellipsis);
    }

    (out, win_start, left_pad)
}

const fn digits_count(mut n: usize) -> usize {
    let mut count = 1;
    while n >= 10 {
        n /= 10;
        count += 1;
    }
    count
}
