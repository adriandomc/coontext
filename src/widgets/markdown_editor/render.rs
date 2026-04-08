//! `iced::advanced::Widget` implementation for the markdown editor.
//!
//! Lines are laid out by the widget itself; we use the renderer's `Paragraph`
//! type for per-line text shaping and hit-testing. The widget reports its true
//! content size from `layout()` so a parent `scrollable` can handle scrolling
//! and clipping. Word-wrap is just a matter of telling each per-line paragraph
//! to honor a finite `bounds.width` and using `Wrapping::WordOrGlyph`; we then
//! track the actual rendered height of each line in `state.line_tops` so the
//! cursor, selection and gutter line up regardless of how many visual rows
//! each logical line spans.

use iced::advanced::layout::{Layout, Limits, Node};
use iced::advanced::renderer;
use iced::advanced::text::paragraph::Plain;
use iced::advanced::text::{Hit, Paragraph, Renderer as TextRenderer, Text};
use iced::advanced::widget::{tree, Tree, Widget};
use iced::advanced::{self, Clipboard, Shell};
use iced::alignment::{Horizontal, Vertical};
use iced::keyboard::{self, key::Named, Key, Modifiers};
use iced::{
    event, mouse, Border, Color, Element, Event, Length, Pixels, Point, Rectangle, Shadow, Size,
    Theme, Vector,
};

use super::cursor::{CursorMove, Position, Selection};
use super::highlight::{classify_buffer, LineKind};
use super::EditorAction;

const TEXT_PADDING_LEFT: f32 = 8.0;
const TEXT_PADDING_RIGHT: f32 = 16.0;
const GUTTER_RIGHT_PADDING: f32 = 8.0;
const MIN_TEXT_WIDTH: f32 = 80.0;

/// Custom markdown editor widget.
///
/// State is split: the editor *content* (buffer, cursor, settings) lives in
/// [`super::EditorState`] owned by the application, while the *render cache*
/// (per-line shaped paragraphs and their Y positions) lives in this widget's
/// tree state and is rebuilt during [`Widget::layout`] whenever content or
/// available width changes.
pub struct MarkdownEditor<'a, Message> {
    lines: Vec<String>,
    line_kinds: Vec<LineKind>,
    cursor_pos: Position,
    selection: Selection,
    focused: bool,
    show_line_numbers: bool,
    word_wrap: bool,
    font_size: f32,
    indent_spaces: u8,
    width: Length,
    height: Length,
    on_action: Box<dyn Fn(EditorAction) -> Message + 'a>,
    on_context_menu: Option<Box<dyn Fn(Point) -> Message + 'a>>,
}

impl<'a, Message> MarkdownEditor<'a, Message> {
    pub fn new(
        state: &super::EditorState,
        on_action: impl Fn(EditorAction) -> Message + 'a,
    ) -> Self {
        let mut lines = Vec::with_capacity(state.buffer.line_count());
        for line_idx in 0..state.buffer.line_count() {
            lines.push(state.buffer.line_text(line_idx));
        }
        if lines.is_empty() {
            lines.push(String::new());
        }
        let line_kinds = classify_buffer(&lines);
        Self {
            lines,
            line_kinds,
            cursor_pos: state.cursor.position(),
            selection: state.cursor.selection,
            focused: state.focused,
            show_line_numbers: state.show_line_numbers,
            word_wrap: state.word_wrap,
            font_size: state.font_size,
            indent_spaces: state.indent_spaces,
            width: Length::Shrink,
            height: Length::Shrink,
            on_action: Box::new(on_action),
            on_context_menu: None,
        }
    }

    pub fn width(mut self, w: impl Into<Length>) -> Self {
        self.width = w.into();
        self
    }

    pub fn height(mut self, h: impl Into<Length>) -> Self {
        self.height = h.into();
        self
    }

    /// Register a callback to invoke when the user right-clicks inside the
    /// editor. The callback receives the absolute screen position where the
    /// click happened so the caller can render a context menu there.
    pub fn on_context_menu(mut self, f: impl Fn(Point) -> Message + 'a) -> Self {
        self.on_context_menu = Some(Box::new(f));
        self
    }

    /// Visual-row-aware navigation for Up/Down/Home/End. Returns the
    /// `EditorAction` to dispatch, or `None` if the key isn't a visual-nav
    /// key. Expects the caller to already know that word wrap is enabled.
    fn visual_nav_action(
        &self,
        key: &Key,
        modifiers: Modifiers,
        line_visual_rows: &[Vec<VisualRow>],
    ) -> Option<EditorAction> {
        let extend = modifiers.shift();
        let cur_line = self.cursor_pos.line.min(self.lines.len().saturating_sub(1));
        let rows = line_visual_rows.get(cur_line)?;
        if rows.is_empty() {
            return None;
        }
        // Which visual row of the current logical line is the cursor on?
        let cur_col = self.cursor_pos.column;
        let cur_row = rows
            .iter()
            .rposition(|r| r.start_char <= cur_col)
            .unwrap_or(0);

        match key {
            Key::Named(Named::ArrowUp) => {
                // Previous visual row in same line, else last row of
                // previous logical line.
                if cur_row > 0 {
                    let target_row = &rows[cur_row - 1];
                    let row_end = rows
                        .get(cur_row)
                        .map(|r| r.start_char)
                        .unwrap_or(self.lines[cur_line].chars().count());
                    let offset_in_row =
                        (cur_col - rows[cur_row].start_char).min(row_end - target_row.start_char);
                    let new_col = target_row.start_char + offset_in_row;
                    Some(EditorAction::MoveTo(
                        Position::new(cur_line, new_col),
                        extend,
                    ))
                } else if cur_line > 0 {
                    let prev_line = cur_line - 1;
                    let prev_rows = line_visual_rows.get(prev_line);
                    let prev_col = if let Some(pr) = prev_rows {
                        if let Some(last_row) = pr.last() {
                            let last_row_len = self
                                .lines
                                .get(prev_line)
                                .map(|l| l.chars().count())
                                .unwrap_or(0)
                                - last_row.start_char;
                            last_row.start_char
                                + (cur_col - rows[cur_row].start_char).min(last_row_len)
                        } else {
                            0
                        }
                    } else {
                        self.lines
                            .get(prev_line)
                            .map(|l| l.chars().count())
                            .unwrap_or(0)
                    };
                    Some(EditorAction::MoveTo(
                        Position::new(prev_line, prev_col),
                        extend,
                    ))
                } else {
                    Some(EditorAction::MoveTo(Position::new(0, 0), extend))
                }
            }
            Key::Named(Named::ArrowDown) => {
                // Next visual row in same line, else first row of next
                // logical line.
                if cur_row + 1 < rows.len() {
                    let target_row = &rows[cur_row + 1];
                    let target_row_len = rows
                        .get(cur_row + 2)
                        .map(|r| r.start_char - target_row.start_char)
                        .unwrap_or_else(|| {
                            self.lines[cur_line].chars().count() - target_row.start_char
                        });
                    let offset_in_row = (cur_col - rows[cur_row].start_char).min(target_row_len);
                    let new_col = target_row.start_char + offset_in_row;
                    Some(EditorAction::MoveTo(
                        Position::new(cur_line, new_col),
                        extend,
                    ))
                } else if cur_line + 1 < self.lines.len() {
                    let next_line = cur_line + 1;
                    let offset_in_row = cur_col - rows[cur_row].start_char;
                    let next_rows = line_visual_rows.get(next_line);
                    let target_col = if let Some(nr) = next_rows {
                        if let Some(first) = nr.first() {
                            let first_row_len = nr
                                .get(1)
                                .map(|r| r.start_char - first.start_char)
                                .unwrap_or_else(|| {
                                    self.lines
                                        .get(next_line)
                                        .map(|l| l.chars().count())
                                        .unwrap_or(0)
                                });
                            offset_in_row.min(first_row_len)
                        } else {
                            0
                        }
                    } else {
                        0
                    };
                    Some(EditorAction::MoveTo(
                        Position::new(next_line, target_col),
                        extend,
                    ))
                } else {
                    let last_line = self.lines.len().saturating_sub(1);
                    let last_len = self
                        .lines
                        .get(last_line)
                        .map(|l| l.chars().count())
                        .unwrap_or(0);
                    Some(EditorAction::MoveTo(
                        Position::new(last_line, last_len),
                        extend,
                    ))
                }
            }
            Key::Named(Named::Home) => {
                // Start of current visual row.
                Some(EditorAction::MoveTo(
                    Position::new(cur_line, rows[cur_row].start_char),
                    extend,
                ))
            }
            Key::Named(Named::End) => {
                // End of current visual row — either the start of the next
                // visual row (minus the newline-ish boundary) or the end of
                // the logical line if we're on the last row.
                let row_end = if cur_row + 1 < rows.len() {
                    rows[cur_row + 1].start_char
                } else {
                    self.lines[cur_line].chars().count()
                };
                Some(EditorAction::MoveTo(
                    Position::new(cur_line, row_end),
                    extend,
                ))
            }
            _ => None,
        }
    }

    /// Compute the currently-selected text (if any) by walking the cached
    /// `lines` slice. Used for clipboard operations.
    fn selected_text(&self) -> Option<String> {
        if self.selection.is_empty() {
            return None;
        }
        let (start, end) = self.selection.range();
        let mut out = String::new();

        if start.line == end.line {
            let line = self.lines.get(start.line)?;
            let chars: Vec<char> = line.chars().collect();
            let s = start.column.min(chars.len());
            let e = end.column.min(chars.len());
            out.extend(chars[s..e].iter());
        } else {
            // First line: from start.column to end of line
            if let Some(line) = self.lines.get(start.line) {
                let chars: Vec<char> = line.chars().collect();
                let s = start.column.min(chars.len());
                out.extend(chars[s..].iter());
            }
            out.push('\n');
            // Middle lines: full content
            for line_idx in (start.line + 1)..end.line {
                if let Some(line) = self.lines.get(line_idx) {
                    out.push_str(line);
                }
                out.push('\n');
            }
            // Last line: from start to end.column
            if let Some(line) = self.lines.get(end.line) {
                let chars: Vec<char> = line.chars().collect();
                let e = end.column.min(chars.len());
                out.extend(chars[..e].iter());
            }
        }
        Some(out)
    }
}

/// Widget-owned render cache. One paragraph per logical line, plus the per-line
/// top Y coordinate (relative to the widget's content origin) so we can lay out
/// variable-height wrapped lines.
pub struct State<P: Paragraph> {
    line_paragraphs: Vec<Plain<P>>,
    gutter_paragraphs: Vec<Plain<P>>,
    /// Top Y coordinate of each logical line in content space, plus a sentinel
    /// at the end equal to the total content height. So `line_tops.len() ==
    /// lines.len() + 1`.
    line_tops: Vec<f32>,
    /// Per-logical-line list of visual rows produced by the paragraph's
    /// wrapping. Each entry is the `(start_char_offset, start_point)` of that
    /// visual row where `start_point` is in paragraph-local coordinates.
    ///
    /// `iced::advanced::text::Paragraph::grapheme_position(line, index)`
    /// interprets `line` as a visual row index and `index` as the grapheme
    /// offset *within* that row, so we need this cache to convert a logical
    /// column into the correct (visual_row, col_in_row) pair. Without it,
    /// cursor and selection positions go wrong on wrapped lines (cursor
    /// sticks to the end of the first visual row).
    line_visual_rows: Vec<Vec<VisualRow>>,
    /// Last text-area width passed to the paragraphs. Used to detect when the
    /// available width changed and we need to re-shape (in wrap mode).
    last_text_width: f32,
    last_word_wrap: bool,
    is_dragging: bool,
    drag_anchor: Option<Position>,
    /// Click-count tracking for double/triple click selection. Two consecutive
    /// clicks within [`CLICK_INTERVAL_MS`] and [`CLICK_DISTANCE_PX`] of each
    /// other count as a "run" — 1 → single click, 2 → word, 3 → line. A 4th
    /// click wraps back to 1 (this matches macOS behavior).
    last_click_at: Option<std::time::Instant>,
    last_click_pos: Option<Point>,
    click_count: u32,
    /// Most recent known modifier state, updated on `ModifiersChanged` events
    /// so mouse handlers (which don't get modifiers inline) can still check
    /// for shift-click, alt-click etc.
    current_modifiers: Modifiers,
}

/// One visual row of a wrapped paragraph.
#[derive(Debug, Clone, Copy)]
struct VisualRow {
    /// Char offset of the first character on this visual row, expressed as
    /// an offset into the logical line (0 for the first row of the line).
    start_char: usize,
    /// Y offset (paragraph-local) of the top of this visual row.
    ///
    /// This is computed from the row index times the line height, **not**
    /// read from `grapheme_position`. iced 0.13's `Paragraph::grapheme_position`
    /// returns `glyph.y` which in cosmic_text is the glyph's Y-offset within
    /// its own layout line (always ≈0), not the row's Y in the buffer. So we
    /// track our own Y for each row.
    y: f32,
}

const CLICK_INTERVAL_MS: u128 = 500;
const CLICK_DISTANCE_PX: f32 = 5.0;

impl<P: Paragraph> Default for State<P> {
    fn default() -> Self {
        Self {
            line_paragraphs: Vec::new(),
            gutter_paragraphs: Vec::new(),
            line_tops: Vec::new(),
            line_visual_rows: Vec::new(),
            last_text_width: f32::NAN,
            last_word_wrap: false,
            is_dragging: false,
            drag_anchor: None,
            last_click_at: None,
            last_click_pos: None,
            click_count: 0,
            current_modifiers: Modifiers::empty(),
        }
    }
}

fn line_height_for(font_size: f32) -> f32 {
    (font_size * 1.4).round()
}

fn gutter_width_for(lines: usize, font_size: f32) -> f32 {
    let digits = lines.max(1).to_string().len() as f32;
    digits * font_size * 0.62 + 24.0
}

impl<'a, Message, R> Widget<Message, Theme, R> for MarkdownEditor<'a, Message>
where
    Message: Clone + 'a,
    R: TextRenderer<Font = iced::Font>,
{
    fn size(&self) -> Size<Length> {
        Size::new(self.width, self.height)
    }

    fn tag(&self) -> tree::Tag {
        tree::Tag::of::<State<R::Paragraph>>()
    }

    fn state(&self) -> tree::State {
        tree::State::new(State::<R::Paragraph>::default())
    }

    fn layout(&self, tree: &mut Tree, _renderer: &R, limits: &Limits) -> Node {
        let state: &mut State<R::Paragraph> = tree.state.downcast_mut();

        let line_h = line_height_for(self.font_size);
        let gutter_w = if self.show_line_numbers {
            gutter_width_for(self.lines.len(), self.font_size)
        } else {
            0.0
        };

        // The width available to the *text* area (i.e. inside the gutter and
        // padding). When word_wrap is on this is what every paragraph wraps
        // against; when it's off we use INFINITY so each paragraph stays on a
        // single visual row.
        let max_total_width = limits.max().width;
        let text_max_width = if self.word_wrap && max_total_width.is_finite() {
            (max_total_width - gutter_w - TEXT_PADDING_LEFT - TEXT_PADDING_RIGHT)
                .max(MIN_TEXT_WIDTH)
        } else {
            f32::INFINITY
        };

        rebuild_paragraph_cache::<R>(
            state,
            &self.lines,
            self.font_size,
            text_max_width,
            self.word_wrap,
        );

        // Compute total height by summing each paragraph's actual rendered
        // height (clamped to at least one logical line height) and recording
        // the top Y of each line.
        let mut content_text_width: f32 = 0.0;
        let mut total_height: f32 = 0.0;
        state.line_tops.clear();
        state.line_tops.reserve(self.lines.len() + 1);
        state.line_visual_rows.clear();
        state.line_visual_rows.reserve(self.lines.len());
        for p in &state.line_paragraphs {
            state.line_tops.push(total_height);
            let pb = p.min_bounds();
            content_text_width = content_text_width.max(pb.width);
            let h = pb.height.max(line_h);
            total_height += h;
            // Compute this line's visual-row layout so the draw pass can
            // place the cursor and selection on the correct row even when
            // the logical line wraps into multiple visual rows.
            state.line_visual_rows.push(compute_visual_rows(p, line_h));
        }
        state.line_tops.push(total_height);

        // Total widget size. In wrap mode we always fill the available width
        // (so the gutter background extends across); in non-wrap mode we use
        // the natural width of the longest line so the parent scrollable can
        // give us a horizontal scrollbar.
        let total_width = if self.word_wrap && max_total_width.is_finite() {
            max_total_width
        } else {
            let natural = gutter_w + TEXT_PADDING_LEFT + content_text_width + TEXT_PADDING_RIGHT;
            let floor = if max_total_width.is_finite() {
                max_total_width.max(0.0)
            } else {
                0.0
            };
            natural.max(floor)
        };

        // Always at least one line tall so the cursor has somewhere to live
        // when the buffer is empty.
        let total_height = total_height.max(line_h);
        let total_height = expand_to_fill_height(total_height, limits.max().height);

        Node::new(Size::new(total_width, total_height))
    }

    fn draw(
        &self,
        tree: &Tree,
        renderer: &mut R,
        theme: &Theme,
        _style: &renderer::Style,
        layout: Layout<'_>,
        _cursor: mouse::Cursor,
        viewport: &Rectangle,
    ) {
        let state: &State<R::Paragraph> = tree.state.downcast_ref();
        let bounds = layout.bounds();
        if bounds.intersection(viewport).is_none() {
            return;
        }

        let palette = theme.extended_palette();
        let bg = palette.background.base.color;
        let fg = palette.background.base.text;
        let gutter_bg = palette.background.weak.color;
        let gutter_fg = palette.background.weak.text;
        let cursor_color = palette.primary.strong.color;
        let selection_color = mix(palette.primary.base.color, bg, 0.7);
        let accent = palette.primary.strong.color;
        let muted = mix(fg, bg, 0.4);

        // Background — covers the full content size; the parent scrollable
        // clips it to the viewport.
        renderer.fill_quad(
            renderer::Quad {
                bounds,
                border: Border::default(),
                shadow: Shadow::default(),
            },
            bg,
        );

        let line_h = line_height_for(self.font_size);
        let gutter_w = if self.show_line_numbers {
            gutter_width_for(self.lines.len(), self.font_size)
        } else {
            0.0
        };

        // The gutter is rendered AFTER the text so it sits on top of any
        // horizontally-scrolled content. Its X is pinned to the viewport's
        // left edge (rather than the content's left edge) so the line numbers
        // stay visible no matter how far right the user has scrolled.
        let gutter_pinned_x = viewport.x;

        // Text origin is in *content* space (so it scrolls horizontally with
        // the rest of the content). The text_clip on the other hand is in
        // *viewport* space — we want text to disappear under the pinned
        // gutter rather than bleed through it.
        let text_origin_x = bounds.x + gutter_w + TEXT_PADDING_LEFT;
        let text_clip = Rectangle {
            x: viewport.x + gutter_w,
            y: viewport.y,
            width: (viewport.width - gutter_w).max(0.0),
            height: viewport.height,
        };

        // Selection rectangles (drawn beneath text)
        if !self.selection.is_empty() && state.line_paragraphs.len() == self.lines.len() {
            // Width of the "newline marker" rectangle drawn at the end of
            // each line that's part of a multi-line selection — VS Code uses
            // roughly half a character width to hint that the line break
            // itself is part of the selection without flooding the entire
            // empty area to the right.
            let space_width = self.font_size * 0.5;
            draw_selection(
                renderer,
                &state.line_paragraphs,
                &state.line_tops,
                &state.line_visual_rows,
                &self.lines,
                self.selection,
                Point::new(text_origin_x, bounds.y),
                line_h,
                space_width,
                &text_clip,
                selection_color,
            );
        }

        // Per-line text — gutter draws happen in a second pass below.
        for (line_idx, paragraph) in state.line_paragraphs.iter().enumerate() {
            let y_top = state.line_tops[line_idx];
            let y_bot = state.line_tops[line_idx + 1];
            let abs_y = bounds.y + y_top;
            let line_h_actual = (y_bot - y_top).max(line_h);

            // Cull lines outside the visible viewport.
            if abs_y + line_h_actual < viewport.y || abs_y > viewport.y + viewport.height {
                continue;
            }

            let line_color = self
                .line_kinds
                .get(line_idx)
                .map(|k| color_for_kind(*k, fg, accent, muted))
                .unwrap_or(fg);
            renderer.fill_paragraph(
                paragraph.raw(),
                Point::new(text_origin_x, abs_y),
                line_color,
                text_clip,
            );
        }

        // Cursor — draws a thin vertical bar at the current (line, column).
        // Must use the visual-row cache (`position_for_char`) so the bar lands
        // on the correct visual row when the logical line is wrapped.
        // Drawn before the gutter so the gutter visually masks it if the
        // cursor would otherwise sit on top of the line numbers.
        if self.focused && state.line_paragraphs.len() == self.lines.len() {
            let cursor_line = self.cursor_pos.line.min(self.lines.len().saturating_sub(1));
            if let Some(p) = state.line_paragraphs.get(cursor_line) {
                let col = self
                    .cursor_pos
                    .column
                    .min(self.lines[cursor_line].chars().count());
                let rows = state
                    .line_visual_rows
                    .get(cursor_line)
                    .map(|v| v.as_slice())
                    .unwrap_or(&[]);
                let pt = position_for_char(p, rows, col);
                let y_top = state.line_tops[cursor_line];
                let cx = text_origin_x + pt.x;
                let cy = bounds.y + y_top + pt.y;
                let cursor_rect = Rectangle {
                    x: cx,
                    y: cy + 2.0,
                    width: 2.0,
                    height: line_h - 4.0,
                };
                if cursor_rect.intersection(&text_clip).is_some() {
                    renderer.fill_quad(
                        renderer::Quad {
                            bounds: cursor_rect,
                            border: Border::default(),
                            shadow: Shadow::default(),
                        },
                        cursor_color,
                    );
                }
            }
        }

        // Pinned gutter — drawn LAST so it's always on top of any text that
        // would otherwise show through underneath when the user scrolls
        // horizontally. The gutter background covers the full visible
        // viewport height so the line numbers remain on a solid stripe.
        if gutter_w > 0.0 {
            let gutter_rect = Rectangle {
                x: gutter_pinned_x,
                y: viewport.y,
                width: gutter_w,
                height: viewport.height,
            };
            renderer.fill_quad(
                renderer::Quad {
                    bounds: gutter_rect,
                    border: Border::default(),
                    shadow: Shadow::default(),
                },
                gutter_bg,
            );

            // Subtle right-edge divider so the gutter is visually separated
            // from the text column.
            renderer.fill_quad(
                renderer::Quad {
                    bounds: Rectangle {
                        x: gutter_pinned_x + gutter_w - 1.0,
                        y: viewport.y,
                        width: 1.0,
                        height: viewport.height,
                    },
                    border: Border::default(),
                    shadow: Shadow::default(),
                },
                mix(gutter_bg, fg, 0.15),
            );

            // Per-line numbers — clipped to the pinned gutter area.
            let gutter_clip = Rectangle {
                x: gutter_pinned_x,
                y: viewport.y,
                width: gutter_w - GUTTER_RIGHT_PADDING,
                height: viewport.height,
            };
            for (line_idx, gp) in state.gutter_paragraphs.iter().enumerate() {
                let y_top = state.line_tops[line_idx];
                let y_bot = state
                    .line_tops
                    .get(line_idx + 1)
                    .copied()
                    .unwrap_or(y_top + line_h);
                let abs_y = bounds.y + y_top;
                let h_actual = (y_bot - y_top).max(line_h);
                if abs_y + h_actual < viewport.y || abs_y > viewport.y + viewport.height {
                    continue;
                }
                renderer.fill_paragraph(
                    gp.raw(),
                    Point::new(gutter_pinned_x + gutter_w - GUTTER_RIGHT_PADDING, abs_y),
                    gutter_fg,
                    gutter_clip,
                );
            }
        }
    }

    fn on_event(
        &mut self,
        tree: &mut Tree,
        event: Event,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _renderer: &R,
        clipboard: &mut dyn Clipboard,
        shell: &mut Shell<'_, Message>,
        _viewport: &Rectangle,
    ) -> event::Status {
        let state: &mut State<R::Paragraph> = tree.state.downcast_mut();
        let bounds = layout.bounds();

        match event {
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Left)) => {
                if let Some(position) = cursor.position_in(bounds) {
                    shell.publish((self.on_action)(EditorAction::Focus(true)));
                    let clicked = hit_test(
                        &state.line_paragraphs,
                        &state.line_tops,
                        self.lines.len(),
                        position,
                        self.font_size,
                        self.show_line_numbers,
                    );

                    // Determine click count based on time + distance from
                    // the previous click. Clicks beyond 3 wrap back to 1.
                    let now = std::time::Instant::now();
                    let within_time = state
                        .last_click_at
                        .map(|t| now.duration_since(t).as_millis() <= CLICK_INTERVAL_MS)
                        .unwrap_or(false);
                    let within_distance = state
                        .last_click_pos
                        .map(|p| {
                            (p.x - position.x).abs() <= CLICK_DISTANCE_PX
                                && (p.y - position.y).abs() <= CLICK_DISTANCE_PX
                        })
                        .unwrap_or(false);
                    state.click_count = if within_time && within_distance {
                        if state.click_count >= 3 {
                            1
                        } else {
                            state.click_count + 1
                        }
                    } else {
                        1
                    };
                    state.last_click_at = Some(now);
                    state.last_click_pos = Some(position);

                    // Shift-click extends the current selection without
                    // starting a new one. The modifier is tracked via the
                    // most recent ModifiersChanged event.
                    if state.current_modifiers.shift() && state.click_count == 1 {
                        state.is_dragging = true;
                        state.drag_anchor = Some(clicked);
                        shell.publish((self.on_action)(EditorAction::Click(clicked, true)));
                        return event::Status::Captured;
                    }

                    match state.click_count {
                        1 => {
                            state.is_dragging = true;
                            state.drag_anchor = Some(clicked);
                            shell.publish((self.on_action)(EditorAction::Click(clicked, false)));
                        }
                        2 => {
                            // Word selection — enable drag extension so the
                            // user can drag to extend word-by-word, matching
                            // VS Code and macOS native text widgets.
                            state.is_dragging = true;
                            state.drag_anchor = Some(clicked);
                            shell.publish((self.on_action)(EditorAction::SelectWord(clicked)));
                        }
                        3 => {
                            // Line selection — same, drag extends line-by-line.
                            state.is_dragging = true;
                            state.drag_anchor = Some(clicked);
                            shell.publish((self.on_action)(EditorAction::SelectLine(clicked)));
                        }
                        _ => {}
                    }
                    return event::Status::Captured;
                } else {
                    shell.publish((self.on_action)(EditorAction::Focus(false)));
                }
            }
            Event::Mouse(mouse::Event::ButtonPressed(mouse::Button::Right)) => {
                if cursor.is_over(bounds) {
                    // Focus the editor first so subsequent menu actions
                    // operate on this editor's selection.
                    shell.publish((self.on_action)(EditorAction::Focus(true)));
                    if let Some(on_ctx) = &self.on_context_menu {
                        // Use the absolute cursor position so the caller can
                        // place the menu at the click location in screen
                        // coordinates.
                        if let Some(abs_pos) = cursor.position() {
                            shell.publish(on_ctx(abs_pos));
                        }
                    }
                    return event::Status::Captured;
                }
            }
            Event::Mouse(mouse::Event::CursorMoved { .. }) => {
                if state.is_dragging {
                    if let Some(position) = cursor.position_in(bounds) {
                        let drag_pos = hit_test(
                            &state.line_paragraphs,
                            &state.line_tops,
                            self.lines.len(),
                            position,
                            self.font_size,
                            self.show_line_numbers,
                        );
                        // Drag behavior depends on the click-count that
                        // started this drag: single-click drags extend by
                        // character, double-click by word, triple-click by
                        // line. The app-side apply() reads the saved
                        // word/line anchors to make this work.
                        let action = match state.click_count {
                            2 => EditorAction::ExtendWordTo(drag_pos),
                            3 => EditorAction::ExtendLineTo(drag_pos),
                            _ => EditorAction::Click(drag_pos, true),
                        };
                        shell.publish((self.on_action)(action));
                        return event::Status::Captured;
                    }
                }
            }
            Event::Mouse(mouse::Event::ButtonReleased(mouse::Button::Left)) => {
                if state.is_dragging {
                    state.is_dragging = false;
                    state.drag_anchor = None;
                    return event::Status::Captured;
                }
            }
            // Mouse wheel scrolling is now handled by the parent scrollable —
            // we let the event fall through.
            Event::Keyboard(keyboard::Event::ModifiersChanged(m)) => {
                state.current_modifiers = m;
            }
            Event::Keyboard(keyboard::Event::KeyPressed {
                key,
                modifiers,
                text,
                ..
            }) => {
                if !self.focused {
                    return event::Status::Ignored;
                }
                state.current_modifiers = modifiers;

                // Intercept the system clipboard shortcuts before falling
                // through to map_key. We need direct access to the Clipboard
                // here because that's the only place iced gives it to us;
                // routing them via EditorAction would lose the connection.
                if modifiers.command() {
                    if let Key::Character(c) = &key {
                        match c.as_str() {
                            "c" | "C" => {
                                if let Some(text) = self.selected_text() {
                                    clipboard
                                        .write(iced::advanced::clipboard::Kind::Standard, text);
                                }
                                return event::Status::Captured;
                            }
                            "x" | "X" => {
                                if let Some(text) = self.selected_text() {
                                    clipboard
                                        .write(iced::advanced::clipboard::Kind::Standard, text);
                                    shell.publish((self.on_action)(EditorAction::Cut));
                                }
                                return event::Status::Captured;
                            }
                            "v" | "V" => {
                                if let Some(text) =
                                    clipboard.read(iced::advanced::clipboard::Kind::Standard)
                                {
                                    shell.publish((self.on_action)(EditorAction::Insert(text)));
                                }
                                return event::Status::Captured;
                            }
                            _ => {}
                        }
                    }
                }

                // macOS delete shortcuts that go beyond a single char.
                if matches!(key, Key::Named(Named::Backspace)) {
                    if modifiers.command() {
                        shell.publish((self.on_action)(EditorAction::DeleteToLineStart));
                        return event::Status::Captured;
                    }
                    if modifiers.alt() {
                        shell.publish((self.on_action)(EditorAction::DeleteWordBackward));
                        return event::Status::Captured;
                    }
                }
                if matches!(key, Key::Named(Named::Delete)) && modifiers.alt() {
                    shell.publish((self.on_action)(EditorAction::DeleteWordForward));
                    return event::Status::Captured;
                }

                // Tab / Shift+Tab over a multi-line selection → indent /
                // outdent every selected line instead of replacing the
                // selection with spaces.
                if matches!(key, Key::Named(Named::Tab)) && !modifiers.command() {
                    let (start, end) = self.selection.range();
                    let multi_line = start.line != end.line;
                    if modifiers.shift() {
                        shell.publish((self.on_action)(EditorAction::OutdentSelection));
                        return event::Status::Captured;
                    }
                    if multi_line {
                        shell.publish((self.on_action)(EditorAction::IndentSelection));
                        return event::Status::Captured;
                    }
                }

                // Visual-row navigation when word wrap is on: Up/Down move
                // between visual rows within a wrapped paragraph instead of
                // jumping whole logical lines; Home/End go to the start/end
                // of the current visual row. Cmd+Up/Cmd+Down/Cmd+Home/Cmd+End
                // still use the logical behavior because those are
                // document-level commands.
                if self.word_wrap && !modifiers.command() {
                    if let Some(action) =
                        self.visual_nav_action(&key, modifiers, &state.line_visual_rows)
                    {
                        shell.publish((self.on_action)(action));
                        return event::Status::Captured;
                    }
                }

                if let Some(action) =
                    map_key(key.clone(), modifiers, text.as_deref(), self.indent_spaces)
                {
                    shell.publish((self.on_action)(action));
                    return event::Status::Captured;
                }
            }
            _ => {}
        }
        event::Status::Ignored
    }

    fn mouse_interaction(
        &self,
        _state: &Tree,
        layout: Layout<'_>,
        cursor: mouse::Cursor,
        _viewport: &Rectangle,
        _renderer: &R,
    ) -> mouse::Interaction {
        if cursor.is_over(layout.bounds()) {
            mouse::Interaction::Text
        } else {
            mouse::Interaction::None
        }
    }
}

/// Walk a paragraph's visual rows and record the `(start_char_offset, y)`
/// for each, so cursor/selection rendering can find the visual row
/// containing a given logical char offset.
///
/// Implementation notes:
/// - The row index is determined by walking `grapheme_position(row, 0)` and
///   stopping when it returns `None` (that's how we know we've passed the
///   last row). The returned Point's X is used elsewhere to place glyphs
///   horizontally, but the Y is **not** used — see below.
/// - For Y, we use `row_idx * line_h` directly. This is because iced 0.13's
///   `Paragraph::grapheme_position` returns the glyph's Y which in
///   cosmic_text is always `0.` (it's the glyph-local Y within its layout
///   line, not the absolute Y in the buffer). Using that would make every
///   row overlap at the top of the paragraph.
/// - For `start_char`, we `hit_test` at a point at the **vertical center of
///   the row** (computed via `row_idx * line_h + line_h * 0.5`). That's the
///   only reliable way to discover the first character of each row without
///   reaching into the `cosmic_text::Buffer` directly.
fn compute_visual_rows<P: Paragraph>(p: &Plain<P>, line_h: f32) -> Vec<VisualRow> {
    let mut rows = Vec::new();
    let paragraph = p.raw();
    for row_idx in 0..1024usize {
        // Row existence check — grapheme_position(row, 0) returns None when
        // the row doesn't exist in the buffer's layout runs.
        if paragraph.grapheme_position(row_idx, 0).is_none() {
            break;
        }
        let row_y = row_idx as f32 * line_h;
        // Probe slightly into the row to get its starting char offset.
        // X = 0.5 puts us just inside the left edge; Y = row center avoids
        // boundary ambiguity.
        let probe = Point::new(0.5, row_y + line_h * 0.5);
        let start_char = match paragraph.hit_test(probe) {
            Some(Hit::CharOffset(c)) => c,
            None => {
                if row_idx == 0 {
                    0
                } else {
                    rows.last()
                        .map(|r: &VisualRow| r.start_char + 1)
                        .unwrap_or(0)
                }
            }
        };
        rows.push(VisualRow {
            start_char,
            y: row_y,
        });
    }
    if rows.is_empty() {
        // Empty paragraph still has a single zero-width row at the origin
        // so later lookups have something to find.
        rows.push(VisualRow {
            start_char: 0,
            y: 0.0,
        });
    }
    rows
}

/// Convert a logical char offset into a paragraph-local `(x, y)` point,
/// honoring line wrapping via the precomputed visual-row table.
///
/// - **X** comes from `grapheme_position(row_idx, col_in_row)` which returns
///   the correct horizontal position of the character within its row.
/// - **Y** comes from the row's index (via `VisualRow::y`), NOT from the
///   Point returned by `grapheme_position` (which in iced 0.13 returns a
///   row-local Y that is always ≈0 — see `compute_visual_rows`).
fn position_for_char<P: Paragraph>(p: &Plain<P>, visual_rows: &[VisualRow], col: usize) -> Point {
    if visual_rows.is_empty() {
        return p.raw().grapheme_position(0, col).unwrap_or(Point::ORIGIN);
    }
    // Find the last row whose start_char <= col. That's the row containing
    // this char offset.
    let row_idx = visual_rows
        .iter()
        .rposition(|r| r.start_char <= col)
        .unwrap_or(0);
    let row = visual_rows[row_idx];
    let col_in_row = col.saturating_sub(row.start_char);
    let x = p
        .raw()
        .grapheme_position(row_idx, col_in_row)
        .map(|pt| pt.x)
        .unwrap_or(0.0);
    Point::new(x, row.y)
}

fn rebuild_paragraph_cache<R>(
    state: &mut State<R::Paragraph>,
    lines: &[String],
    font_size: f32,
    text_max_width: f32,
    word_wrap: bool,
) where
    R: TextRenderer<Font = iced::Font>,
{
    let editor_font = iced::Font::MONOSPACE;
    let gutter_font = iced::Font::MONOSPACE;
    let line_h = line_height_for(font_size);
    let wrapping = if word_wrap {
        iced::advanced::text::Wrapping::WordOrGlyph
    } else {
        iced::advanced::text::Wrapping::None
    };
    let bounds_width = if word_wrap && text_max_width.is_finite() {
        text_max_width
    } else {
        f32::INFINITY
    };

    // If the line count changed, rebuild from scratch (Plain::update needs an
    // already-allocated slot).
    let count_changed = state.line_paragraphs.len() != lines.len();
    let bounds_changed = state.last_text_width != bounds_width || state.last_word_wrap != word_wrap;

    if count_changed {
        state.line_paragraphs.clear();
        state.gutter_paragraphs.clear();
        state.line_paragraphs.reserve(lines.len());
        state.gutter_paragraphs.reserve(lines.len());
        for (idx, line) in lines.iter().enumerate() {
            state.line_paragraphs.push(Plain::new(Text {
                content: line.as_str(),
                bounds: Size::new(bounds_width, f32::INFINITY),
                size: Pixels(font_size),
                line_height: iced::advanced::text::LineHeight::Absolute(Pixels(line_h)),
                font: editor_font,
                horizontal_alignment: Horizontal::Left,
                vertical_alignment: Vertical::Top,
                shaping: iced::advanced::text::Shaping::Advanced,
                wrapping,
            }));
            state.gutter_paragraphs.push(Plain::new(Text {
                content: format!("{}", idx + 1).as_str(),
                bounds: Size::new(f32::INFINITY, f32::INFINITY),
                size: Pixels(font_size * 0.9),
                line_height: iced::advanced::text::LineHeight::Absolute(Pixels(line_h)),
                font: gutter_font,
                horizontal_alignment: Horizontal::Right,
                vertical_alignment: Vertical::Top,
                shaping: iced::advanced::text::Shaping::Basic,
                wrapping: iced::advanced::text::Wrapping::None,
            }));
        }
    } else {
        for (idx, line) in lines.iter().enumerate() {
            state.line_paragraphs[idx].update(Text {
                content: line.as_str(),
                bounds: Size::new(bounds_width, f32::INFINITY),
                size: Pixels(font_size),
                line_height: iced::advanced::text::LineHeight::Absolute(Pixels(line_h)),
                font: editor_font,
                horizontal_alignment: Horizontal::Left,
                vertical_alignment: Vertical::Top,
                shaping: iced::advanced::text::Shaping::Advanced,
                wrapping,
            });
            state.gutter_paragraphs[idx].update(Text {
                content: format!("{}", idx + 1).as_str(),
                bounds: Size::new(f32::INFINITY, f32::INFINITY),
                size: Pixels(font_size * 0.9),
                line_height: iced::advanced::text::LineHeight::Absolute(Pixels(line_h)),
                font: gutter_font,
                horizontal_alignment: Horizontal::Right,
                vertical_alignment: Vertical::Top,
                shaping: iced::advanced::text::Shaping::Basic,
                wrapping: iced::advanced::text::Wrapping::None,
            });
        }
    }

    let _ = bounds_changed;
    state.last_text_width = bounds_width;
    state.last_word_wrap = word_wrap;
}

fn hit_test<P: Paragraph>(
    paragraphs: &[Plain<P>],
    line_tops: &[f32],
    total_lines: usize,
    point: Point,
    font_size: f32,
    show_gutter: bool,
) -> Position {
    let gutter_w = if show_gutter {
        gutter_width_for(total_lines, font_size)
    } else {
        0.0
    };

    // Find which logical line contains point.y by walking line_tops.
    let mut line_idx = 0usize;
    if line_tops.len() >= 2 {
        for i in 0..line_tops.len().saturating_sub(1) {
            if point.y >= line_tops[i] && point.y < line_tops[i + 1] {
                line_idx = i;
                break;
            }
            if point.y >= line_tops[line_tops.len() - 1] {
                line_idx = line_tops.len().saturating_sub(2);
            }
        }
    }
    line_idx = line_idx.min(total_lines.saturating_sub(1));

    let local_x = (point.x - gutter_w - TEXT_PADDING_LEFT).max(0.0);
    let local_y = (point.y - line_tops.get(line_idx).copied().unwrap_or(0.0)).max(0.0);

    let col = if let Some(p) = paragraphs.get(line_idx) {
        p.raw()
            .hit_test(Point::new(local_x, local_y))
            .map(|hit| hit.cursor())
            .unwrap_or(0)
    } else {
        0
    };
    Position::new(line_idx, col)
}

#[allow(clippy::too_many_arguments)]
fn draw_selection<R, P>(
    renderer: &mut R,
    paragraphs: &[Plain<P>],
    line_tops: &[f32],
    line_visual_rows: &[Vec<VisualRow>],
    lines: &[String],
    selection: Selection,
    text_origin: Point,
    line_h: f32,
    space_width: f32,
    clip: &Rectangle,
    color: Color,
) where
    R: TextRenderer<Font = iced::Font>,
    P: Paragraph,
{
    let (start, end) = selection.range();
    for line in start.line..=end.line {
        let Some(p) = paragraphs.get(line) else {
            continue;
        };
        let Some(&y_top) = line_tops.get(line) else {
            continue;
        };
        let _y_bot = line_tops.get(line + 1).copied().unwrap_or(y_top + line_h);
        let rows = line_visual_rows
            .get(line)
            .map(|v| v.as_slice())
            .unwrap_or(&[]);

        let (sc, ec) = if line == start.line && line == end.line {
            (start.column, end.column)
        } else if line == start.line {
            (start.column, usize::MAX)
        } else if line == end.line {
            (0, end.column)
        } else {
            (0, usize::MAX)
        };

        let start_pt = position_for_char(p, rows, sc);
        let end_pt = if ec == usize::MAX {
            // "To end of line" means: position just past the last character
            // of the line, plus a single space-width marker that represents
            // the newline character. This matches VS Code — empty middle
            // lines get a small marker instead of a full-width selection
            // block, and trailing line ends only show one extra char.
            let line_chars = lines.get(line).map(|l| l.chars().count()).unwrap_or(0);
            let after_text = position_for_char(p, rows, line_chars);
            Point::new(after_text.x + space_width, after_text.y)
        } else {
            position_for_char(p, rows, ec)
        };

        // Same-row case (no wrap involved between sc and ec): single rect.
        if (start_pt.y - end_pt.y).abs() < 0.5 {
            let rect = Rectangle {
                x: text_origin.x + start_pt.x,
                y: text_origin.y + y_top + start_pt.y,
                width: (end_pt.x - start_pt.x).max(1.0),
                height: line_h,
            };
            push_clipped(renderer, rect, *clip, color);
        } else {
            // Multi-row within a wrapped paragraph: draw three pieces — first
            // partial row from start to its line end, full middle rows, last
            // partial row from its line start to end.
            let par_width = p.min_bounds().width + 2.0;
            // First row: from start_pt.x to right edge
            let first = Rectangle {
                x: text_origin.x + start_pt.x,
                y: text_origin.y + y_top + start_pt.y,
                width: (par_width - start_pt.x).max(1.0),
                height: line_h,
            };
            push_clipped(renderer, first, *clip, color);

            // Middle rows: full width between (start_pt.y + line_h) and end_pt.y
            let mut mid_y = start_pt.y + line_h;
            while mid_y + 0.5 < end_pt.y {
                let row = Rectangle {
                    x: text_origin.x,
                    y: text_origin.y + y_top + mid_y,
                    width: par_width,
                    height: line_h,
                };
                push_clipped(renderer, row, *clip, color);
                mid_y += line_h;
            }

            // Last row: from 0 to end_pt.x
            let last = Rectangle {
                x: text_origin.x,
                y: text_origin.y + y_top + end_pt.y,
                width: end_pt.x.max(1.0),
                height: line_h,
            };
            push_clipped(renderer, last, *clip, color);
        }
    }
}

fn push_clipped<R: TextRenderer<Font = iced::Font>>(
    renderer: &mut R,
    rect: Rectangle,
    clip: Rectangle,
    color: Color,
) {
    if let Some(clipped) = rect.intersection(&clip) {
        renderer.fill_quad(
            renderer::Quad {
                bounds: clipped,
                border: Border::default(),
                shadow: Shadow::default(),
            },
            color,
        );
    }
}

fn color_for_kind(kind: LineKind, default_fg: Color, accent: Color, muted: Color) -> Color {
    match kind {
        LineKind::Plain => default_fg,
        LineKind::Heading1 => accent,
        LineKind::Heading2 => mix(accent, default_fg, 0.3),
        LineKind::Heading3 | LineKind::HeadingOther => mix(accent, default_fg, 0.5),
        LineKind::ListItem => default_fg,
        LineKind::BlockQuote => muted,
        LineKind::CodeFence | LineKind::CodeContent => Color::from_rgba(0.9, 0.55, 0.35, 1.0),
        LineKind::ImageRef => Color::from_rgba(0.4, 0.75, 0.95, 1.0),
        LineKind::Rule => muted,
        LineKind::TableRow => mix(accent, default_fg, 0.6),
    }
}

fn mix(a: Color, b: Color, t: f32) -> Color {
    Color::from_rgba(
        a.r * (1.0 - t) + b.r * t,
        a.g * (1.0 - t) + b.g * t,
        a.b * (1.0 - t) + b.b * t,
        a.a * (1.0 - t) + b.a * t,
    )
}

fn map_key(
    key: Key,
    modifiers: Modifiers,
    text: Option<&str>,
    indent_spaces: u8,
) -> Option<EditorAction> {
    let extend = modifiers.shift();
    let cmd = modifiers.command();

    match &key {
        Key::Named(Named::ArrowLeft) => {
            if modifiers.alt() || modifiers.control() {
                Some(EditorAction::Move(CursorMove::WordLeft, extend))
            } else if cmd {
                Some(EditorAction::Move(CursorMove::LineStart, extend))
            } else {
                Some(EditorAction::Move(CursorMove::Left, extend))
            }
        }
        Key::Named(Named::ArrowRight) => {
            if modifiers.alt() || modifiers.control() {
                Some(EditorAction::Move(CursorMove::WordRight, extend))
            } else if cmd {
                Some(EditorAction::Move(CursorMove::LineEnd, extend))
            } else {
                Some(EditorAction::Move(CursorMove::Right, extend))
            }
        }
        Key::Named(Named::ArrowUp) => {
            if cmd {
                Some(EditorAction::Move(CursorMove::DocumentStart, extend))
            } else {
                Some(EditorAction::Move(CursorMove::Up, extend))
            }
        }
        Key::Named(Named::ArrowDown) => {
            if cmd {
                Some(EditorAction::Move(CursorMove::DocumentEnd, extend))
            } else {
                Some(EditorAction::Move(CursorMove::Down, extend))
            }
        }
        Key::Named(Named::Home) => Some(EditorAction::Move(CursorMove::LineStart, extend)),
        Key::Named(Named::End) => Some(EditorAction::Move(CursorMove::LineEnd, extend)),
        Key::Named(Named::PageUp) => Some(EditorAction::Move(CursorMove::PageUp, extend)),
        Key::Named(Named::PageDown) => Some(EditorAction::Move(CursorMove::PageDown, extend)),
        Key::Named(Named::Backspace) => Some(EditorAction::Backspace),
        Key::Named(Named::Delete) => Some(EditorAction::Delete),
        Key::Named(Named::Enter) => Some(EditorAction::Insert("\n".to_string())),
        Key::Named(Named::Tab) => Some(EditorAction::Insert(" ".repeat(indent_spaces as usize))),
        // Explicit space handling — iced delivers Space as a Named key, not as
        // Key::Character(" "), so it would otherwise fall through and be lost.
        Key::Named(Named::Space) if !cmd => Some(EditorAction::Insert(" ".to_string())),
        Key::Character(c) if cmd => match c.as_str() {
            "z" | "Z" => {
                if modifiers.shift() {
                    Some(EditorAction::Redo)
                } else {
                    Some(EditorAction::Undo)
                }
            }
            "y" | "Y" => Some(EditorAction::Redo),
            "a" | "A" => Some(EditorAction::SelectAll),
            "c" | "C" => Some(EditorAction::Copy),
            "x" | "X" => Some(EditorAction::Cut),
            _ => None,
        },
        // Any other key that carries printable text becomes an insertion.
        // This catches Key::Character(...) for letters/digits/symbols AND any
        // future Named variants that happen to have associated text.
        _ => {
            if cmd || modifiers.control() {
                return None;
            }
            if let Some(t) = text {
                if !t.is_empty() && t.chars().all(|ch| !ch.is_control()) {
                    return Some(EditorAction::Insert(t.to_string()));
                }
            }
            None
        }
    }
}

impl<'a, Message, R> From<MarkdownEditor<'a, Message>> for Element<'a, Message, Theme, R>
where
    Message: Clone + 'a,
    R: TextRenderer<Font = iced::Font> + 'a,
{
    fn from(editor: MarkdownEditor<'a, Message>) -> Self {
        Element::new(editor)
    }
}

// Keep `advanced::Widget` in scope to avoid unused-import warning in some configs.
#[allow(dead_code)]
fn _widget_marker<W: advanced::Widget<(), Theme, iced::Renderer>>() -> Option<W> {
    None
}

// Keep `Vector` in scope for future overlay work.
#[allow(dead_code)]
const _VECTOR_UNUSED: Vector = Vector::new(0.0, 0.0);

/// Expand the widget's natural content height to fill any available height
/// the parent layout has given us.
///
/// When the editor lives inside a `Scrollable`, the scrollable's `Limits`
/// reports its viewport height as the maximum. We grow to fill that maximum
/// so the widget covers the entire visible editor pane — otherwise the empty
/// area below the last line of text belongs to the parent scrollable's
/// background and clicks (both left and right) fall through instead of
/// reaching the editor's `on_event`. That manifests as:
///
/// - left-click below the last line doesn't move the cursor there
/// - right-click below the last line doesn't open the context menu
///
/// We never *shrink* below the natural content height, so a buffer taller
/// than the viewport still triggers the parent scrollable normally — the
/// scrollable measures `max(content_height, viewport_height)` and that's what
/// we report.
///
/// `max_height` of `f32::INFINITY` (or any non-finite value) means the parent
/// hasn't constrained us, in which case we keep the natural content height.
fn expand_to_fill_height(content_height: f32, max_height: f32) -> f32 {
    if max_height.is_finite() {
        content_height.max(max_height)
    } else {
        content_height
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn expand_grows_to_fill_finite_max() {
        // Short buffer (50px) inside a 600px viewport — the widget should
        // claim the full 600px so right-clicks below the text still hit it.
        assert_eq!(expand_to_fill_height(50.0, 600.0), 600.0);
    }

    #[test]
    fn expand_keeps_content_height_when_taller_than_viewport() {
        // Long buffer (5000px) inside a 600px viewport — we report the full
        // 5000px so the parent scrollable knows there's content to scroll.
        assert_eq!(expand_to_fill_height(5000.0, 600.0), 5000.0);
    }

    #[test]
    fn expand_keeps_content_height_when_max_is_infinite() {
        // No constraint from parent — keep the natural content height.
        assert_eq!(expand_to_fill_height(120.0, f32::INFINITY), 120.0);
    }

    #[test]
    fn expand_handles_nan_gracefully() {
        // Defensive: a non-finite max should not propagate NaN into the
        // layout — we fall back to the content height.
        assert_eq!(expand_to_fill_height(120.0, f32::NAN), 120.0);
    }

    #[test]
    fn expand_equal_heights_is_a_noop() {
        assert_eq!(expand_to_fill_height(600.0, 600.0), 600.0);
    }
}
