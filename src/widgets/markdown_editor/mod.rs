//! Custom markdown editor widget built on top of ropey.

pub mod buffer;
pub mod cursor;
pub mod highlight;
pub mod image_embed;
pub mod input;
pub mod line_numbers;
pub mod render;

pub use buffer::TextBuffer;
pub use cursor::{Cursor, CursorMove, Position, Selection};
pub use render::MarkdownEditor;

use std::path::PathBuf;

/// State stored by the containing view; the widget itself is a thin wrapper that
/// reads/writes this state during update cycles.
#[derive(Debug, Clone)]
pub struct EditorState {
    pub buffer: TextBuffer,
    pub cursor: Cursor,
    pub scroll_offset: f32,
    pub viewport_lines: usize,
    pub line_height: f32,
    pub char_width: f32,
    pub gutter_width: f32,
    pub focused: bool,
    pub project_path: Option<PathBuf>,
    pub show_line_numbers: bool,
    pub word_wrap: bool,
    pub font_size: f32,
    /// Number of spaces inserted by the Tab key. Configured at the app level.
    pub indent_spaces: u8,
    /// For double-click drag extension: the word range (as char offsets) that
    /// was selected by the original double-click. Cleared on single click or
    /// any cursor movement.
    pub word_anchor: Option<std::ops::Range<usize>>,
    /// For triple-click drag extension: the logical line index that was
    /// selected by the original triple-click.
    pub line_anchor: Option<usize>,
}

impl Default for EditorState {
    fn default() -> Self {
        Self {
            buffer: TextBuffer::new(),
            cursor: Cursor::new(),
            scroll_offset: 0.0,
            viewport_lines: 0,
            line_height: 20.0,
            char_width: 8.4,
            gutter_width: 52.0,
            focused: false,
            project_path: None,
            show_line_numbers: true,
            word_wrap: false,
            font_size: 14.0,
            indent_spaces: 4,
            word_anchor: None,
            line_anchor: None,
        }
    }
}

impl EditorState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn with_content(mut self, content: &str) -> Self {
        self.buffer = TextBuffer::from_text(content);
        self
    }

    pub fn load(&mut self, content: &str) {
        self.buffer = TextBuffer::from_text(content);
        self.cursor = Cursor::new();
        self.scroll_offset = 0.0;
    }

    pub fn content(&self) -> String {
        self.buffer.text()
    }

    pub fn set_project_path(&mut self, path: PathBuf) {
        self.project_path = Some(path);
    }

    /// Insert `s` at the cursor.
    ///
    /// If a selection is active it is deleted first, so typing / pasting /
    /// snippet insertion with a selection always behaves like "replace
    /// selection" — matching every standard text editor.
    pub fn insert_str(&mut self, s: &str) {
        if !self.cursor.selection.is_empty() {
            self.delete_selection();
        }
        let (line, col) = (self.cursor.position().line, self.cursor.position().column);
        let char_pos = self.buffer.line_col_to_char(line, col);
        self.buffer.insert_chars(char_pos, s);
        let new_char_pos = char_pos + s.chars().count();
        let (nl, nc) = self.buffer.char_to_line_col(new_char_pos);
        self.cursor.set_position(Position::new(nl, nc));
    }

    pub fn insert_char(&mut self, c: char) {
        let mut tmp = [0u8; 4];
        let s = c.encode_utf8(&mut tmp);
        self.insert_str(s);
    }

    pub fn backspace(&mut self) {
        if !self.cursor.selection.is_empty() {
            self.delete_selection();
            return;
        }
        let pos = self.cursor.position();
        let char_pos = self.buffer.line_col_to_char(pos.line, pos.column);
        if char_pos == 0 {
            return;
        }
        self.buffer.remove_chars(char_pos - 1..char_pos);
        let (nl, nc) = self.buffer.char_to_line_col(char_pos - 1);
        self.cursor.set_position(Position::new(nl, nc));
    }

    pub fn delete_forward(&mut self) {
        if !self.cursor.selection.is_empty() {
            self.delete_selection();
            return;
        }
        let pos = self.cursor.position();
        let char_pos = self.buffer.line_col_to_char(pos.line, pos.column);
        if char_pos >= self.buffer.len_chars() {
            return;
        }
        self.buffer.remove_chars(char_pos..char_pos + 1);
    }

    pub fn delete_selection(&mut self) {
        if self.cursor.selection.is_empty() {
            return;
        }
        let (start, end) = self.cursor.selection.range();
        let s = self.buffer.line_col_to_char(start.line, start.column);
        let e = self.buffer.line_col_to_char(end.line, end.column);
        self.buffer.remove_chars(s..e);
        self.cursor.set_position(start);
    }

    pub fn move_cursor(&mut self, mv: CursorMove, extend: bool) {
        let pos = self.cursor.position();
        let new_pos = match mv {
            CursorMove::Left => self.move_left(pos),
            CursorMove::Right => self.move_right(pos),
            CursorMove::Up => self.move_up(pos),
            CursorMove::Down => self.move_down(pos),
            CursorMove::LineStart => Position::new(pos.line, 0),
            CursorMove::LineEnd => Position::new(pos.line, self.buffer.line_char_len(pos.line)),
            CursorMove::DocumentStart => Position::new(0, 0),
            CursorMove::DocumentEnd => {
                let last_line = self.buffer.line_count().saturating_sub(1);
                Position::new(last_line, self.buffer.line_char_len(last_line))
            }
            CursorMove::PageUp => {
                let lines = self.viewport_lines.saturating_sub(2).max(1);
                let new_line = pos.line.saturating_sub(lines);
                let col = pos.column.min(self.buffer.line_char_len(new_line));
                Position::new(new_line, col)
            }
            CursorMove::PageDown => {
                let lines = self.viewport_lines.saturating_sub(2).max(1);
                let new_line = (pos.line + lines).min(self.buffer.line_count().saturating_sub(1));
                let col = pos.column.min(self.buffer.line_char_len(new_line));
                Position::new(new_line, col)
            }
            CursorMove::WordLeft => self.word_left(pos),
            CursorMove::WordRight => self.word_right(pos),
        };
        if extend {
            self.cursor.select_to(new_pos);
        } else {
            self.cursor.set_position(new_pos);
        }
    }

    fn move_left(&self, pos: Position) -> Position {
        if pos.column > 0 {
            Position::new(pos.line, pos.column - 1)
        } else if pos.line > 0 {
            let prev = pos.line - 1;
            Position::new(prev, self.buffer.line_char_len(prev))
        } else {
            pos
        }
    }

    fn move_right(&self, pos: Position) -> Position {
        let line_len = self.buffer.line_char_len(pos.line);
        if pos.column < line_len {
            Position::new(pos.line, pos.column + 1)
        } else if pos.line + 1 < self.buffer.line_count() {
            Position::new(pos.line + 1, 0)
        } else {
            pos
        }
    }

    fn move_up(&self, pos: Position) -> Position {
        if pos.line == 0 {
            return Position::new(0, 0);
        }
        let line = pos.line - 1;
        let col = pos.column.min(self.buffer.line_char_len(line));
        Position::new(line, col)
    }

    fn move_down(&self, pos: Position) -> Position {
        let last = self.buffer.line_count().saturating_sub(1);
        if pos.line >= last {
            return Position::new(last, self.buffer.line_char_len(last));
        }
        let line = pos.line + 1;
        let col = pos.column.min(self.buffer.line_char_len(line));
        Position::new(line, col)
    }

    fn word_left(&self, pos: Position) -> Position {
        let char_pos = self.buffer.line_col_to_char(pos.line, pos.column);
        let new_char = self.buffer.prev_word_boundary(char_pos);
        let (l, c) = self.buffer.char_to_line_col(new_char);
        Position::new(l, c)
    }

    fn word_right(&self, pos: Position) -> Position {
        let char_pos = self.buffer.line_col_to_char(pos.line, pos.column);
        let new_char = self.buffer.next_word_boundary(char_pos);
        let (l, c) = self.buffer.char_to_line_col(new_char);
        Position::new(l, c)
    }

    pub fn undo(&mut self) -> bool {
        if let Some(pos) = self.buffer.undo() {
            let (l, c) = self.buffer.char_to_line_col(pos);
            self.cursor.set_position(Position::new(l, c));
            true
        } else {
            false
        }
    }

    pub fn redo(&mut self) -> bool {
        if let Some(pos) = self.buffer.redo() {
            let (l, c) = self.buffer.char_to_line_col(pos);
            self.cursor.set_position(Position::new(l, c));
            true
        } else {
            false
        }
    }

    pub fn select_all(&mut self) {
        let last_line = self.buffer.line_count().saturating_sub(1);
        self.cursor.set_selection(Selection::new(
            Position::new(0, 0),
            Position::new(last_line, self.buffer.line_char_len(last_line)),
        ));
    }

    pub fn selected_text(&self) -> Option<String> {
        if self.cursor.selection.is_empty() {
            return None;
        }
        let (s, e) = self.cursor.selection.range();
        let sc = self.buffer.line_col_to_char(s.line, s.column);
        let ec = self.buffer.line_col_to_char(e.line, e.column);
        Some(self.buffer.slice_chars(sc..ec))
    }

    /// Apply an editor action. Returns `true` if the buffer was modified.
    pub fn apply(&mut self, action: EditorAction) -> bool {
        match action {
            EditorAction::Insert(s) => {
                if s == "\n" {
                    self.buffer.break_coalesce();
                }
                self.clear_multi_click_anchors();
                self.insert_str(&s);
                true
            }
            EditorAction::Backspace => {
                self.buffer.break_coalesce();
                self.clear_multi_click_anchors();
                self.backspace();
                true
            }
            EditorAction::Delete => {
                self.buffer.break_coalesce();
                self.clear_multi_click_anchors();
                self.delete_forward();
                true
            }
            EditorAction::DeleteWordBackward => {
                self.buffer.break_coalesce();
                self.clear_multi_click_anchors();
                if !self.cursor.selection.is_empty() {
                    self.delete_selection();
                } else {
                    let pos = self.cursor.position();
                    let char_pos = self.buffer.line_col_to_char(pos.line, pos.column);
                    let prev = self.buffer.prev_word_boundary(char_pos);
                    if prev < char_pos {
                        self.buffer.remove_chars(prev..char_pos);
                        let (nl, nc) = self.buffer.char_to_line_col(prev);
                        self.cursor.set_position(Position::new(nl, nc));
                    }
                }
                true
            }
            EditorAction::DeleteWordForward => {
                self.buffer.break_coalesce();
                self.clear_multi_click_anchors();
                if !self.cursor.selection.is_empty() {
                    self.delete_selection();
                } else {
                    let pos = self.cursor.position();
                    let char_pos = self.buffer.line_col_to_char(pos.line, pos.column);
                    let next = self.buffer.next_word_boundary(char_pos);
                    if next > char_pos {
                        self.buffer.remove_chars(char_pos..next);
                    }
                }
                true
            }
            EditorAction::DeleteToLineStart => {
                self.buffer.break_coalesce();
                self.clear_multi_click_anchors();
                if !self.cursor.selection.is_empty() {
                    self.delete_selection();
                } else {
                    let pos = self.cursor.position();
                    let line_start = self.buffer.line_col_to_char(pos.line, 0);
                    let cursor_char = self.buffer.line_col_to_char(pos.line, pos.column);
                    if line_start < cursor_char {
                        self.buffer.remove_chars(line_start..cursor_char);
                        self.cursor.set_position(Position::new(pos.line, 0));
                    }
                }
                true
            }
            EditorAction::DeleteToLineEnd => {
                self.buffer.break_coalesce();
                self.clear_multi_click_anchors();
                if !self.cursor.selection.is_empty() {
                    self.delete_selection();
                } else {
                    let pos = self.cursor.position();
                    let line_len = self.buffer.line_char_len(pos.line);
                    let cursor_char = self.buffer.line_col_to_char(pos.line, pos.column);
                    let line_end_char = self.buffer.line_col_to_char(pos.line, line_len);
                    if line_end_char > cursor_char {
                        self.buffer.remove_chars(cursor_char..line_end_char);
                    }
                }
                true
            }
            EditorAction::Move(mv, extend) => {
                self.buffer.break_coalesce();
                self.clear_multi_click_anchors();
                self.move_cursor(mv, extend);
                false
            }
            EditorAction::MoveTo(pos, extend) => {
                self.buffer.break_coalesce();
                self.clear_multi_click_anchors();
                let line = pos.line.min(self.buffer.line_count().saturating_sub(1));
                let col = pos.column.min(self.buffer.line_char_len(line));
                if extend {
                    self.cursor.select_to(Position::new(line, col));
                } else {
                    self.cursor.set_position(Position::new(line, col));
                }
                false
            }
            EditorAction::Click(pos, extend) => {
                self.buffer.break_coalesce();
                self.clear_multi_click_anchors();
                let line = pos.line.min(self.buffer.line_count().saturating_sub(1));
                let col = pos.column.min(self.buffer.line_char_len(line));
                if extend {
                    self.cursor.select_to(Position::new(line, col));
                } else {
                    self.cursor.set_position(Position::new(line, col));
                }
                false
            }
            EditorAction::SelectWord(pos) => {
                self.buffer.break_coalesce();
                self.line_anchor = None;
                let line = pos.line.min(self.buffer.line_count().saturating_sub(1));
                let col = pos.column.min(self.buffer.line_char_len(line));
                let char_pos = self.buffer.line_col_to_char(line, col);
                let range = self.buffer.word_range(char_pos);
                self.word_anchor = Some(range.clone());
                let (sl, sc) = self.buffer.char_to_line_col(range.start);
                let (el, ec) = self.buffer.char_to_line_col(range.end);
                self.cursor
                    .set_selection(Selection::new(Position::new(sl, sc), Position::new(el, ec)));
                false
            }
            EditorAction::SelectLine(pos) => {
                self.buffer.break_coalesce();
                self.word_anchor = None;
                let line = pos.line.min(self.buffer.line_count().saturating_sub(1));
                self.line_anchor = Some(line);
                let line_len = self.buffer.line_char_len(line);
                self.cursor.set_selection(Selection::new(
                    Position::new(line, 0),
                    Position::new(line, line_len),
                ));
                false
            }
            EditorAction::ExtendWordTo(pos) => {
                let Some(anchor) = self.word_anchor.clone() else {
                    return false;
                };
                self.buffer.break_coalesce();
                let line = pos.line.min(self.buffer.line_count().saturating_sub(1));
                let col = pos.column.min(self.buffer.line_char_len(line));
                let char_pos = self.buffer.line_col_to_char(line, col);
                let drag_range = self.buffer.word_range(char_pos);
                // Union the original anchor word range with the drag word range
                let start = anchor.start.min(drag_range.start);
                let end = anchor.end.max(drag_range.end);
                let (sl, sc) = self.buffer.char_to_line_col(start);
                let (el, ec) = self.buffer.char_to_line_col(end);
                self.cursor
                    .set_selection(Selection::new(Position::new(sl, sc), Position::new(el, ec)));
                false
            }
            EditorAction::ExtendLineTo(pos) => {
                let Some(anchor) = self.line_anchor else {
                    return false;
                };
                self.buffer.break_coalesce();
                let line = pos.line.min(self.buffer.line_count().saturating_sub(1));
                let (first, last) = if line < anchor {
                    (line, anchor)
                } else {
                    (anchor, line)
                };
                let last_len = self.buffer.line_char_len(last);
                self.cursor.set_selection(Selection::new(
                    Position::new(first, 0),
                    Position::new(last, last_len),
                ));
                false
            }
            EditorAction::IndentSelection => {
                self.buffer.break_coalesce();
                self.clear_multi_click_anchors();
                self.indent_selection();
                true
            }
            EditorAction::OutdentSelection => {
                self.buffer.break_coalesce();
                self.clear_multi_click_anchors();
                self.outdent_selection();
                true
            }
            EditorAction::Undo => {
                self.clear_multi_click_anchors();
                self.undo()
            }
            EditorAction::Redo => {
                self.clear_multi_click_anchors();
                self.redo()
            }
            EditorAction::Copy => false,
            EditorAction::Cut => {
                self.buffer.break_coalesce();
                self.clear_multi_click_anchors();
                let had = !self.cursor.selection.is_empty();
                if had {
                    self.delete_selection();
                }
                had
            }
            EditorAction::Paste(text) => {
                self.buffer.break_coalesce();
                self.clear_multi_click_anchors();
                self.insert_str(&text);
                true
            }
            EditorAction::SelectAll => {
                self.clear_multi_click_anchors();
                self.select_all();
                false
            }
            EditorAction::InsertSnippet(s, back_from_end) => {
                self.clear_multi_click_anchors();
                let char_count = s.chars().count();
                self.insert_str(&s);
                if back_from_end > 0 && back_from_end <= char_count {
                    for _ in 0..back_from_end {
                        self.move_cursor(CursorMove::Left, false);
                    }
                }
                true
            }
            EditorAction::Focus(f) => {
                self.focused = f;
                false
            }
            EditorAction::Scroll(offset) => {
                self.scroll_offset = offset.max(0.0);
                false
            }
        }
    }

    fn clear_multi_click_anchors(&mut self) {
        self.word_anchor = None;
        self.line_anchor = None;
    }

    /// Indent every logical line covered by the current selection by
    /// `indent_spaces` spaces. If there's no selection, indents only the
    /// cursor's line.
    fn indent_selection(&mut self) {
        let indent = " ".repeat(self.indent_spaces as usize);
        let indent_chars = indent.chars().count();
        let (start, end) = self.cursor.selection.range();
        let first_line = start.line;
        let last_line = end.line;
        // Walk lines in reverse so inserting at earlier lines doesn't shift
        // indices of later ones.
        for line in (first_line..=last_line).rev() {
            let line_start = self.buffer.line_col_to_char(line, 0);
            self.buffer.insert_chars(line_start, &indent);
        }
        // Adjust the selection so it still covers the same visible text.
        let new_start = Position::new(start.line, start.column + indent_chars);
        let new_end = Position::new(end.line, end.column + indent_chars);
        if self.cursor.selection.is_empty() {
            self.cursor.set_position(new_start);
        } else {
            self.cursor
                .set_selection(Selection::new(new_start, new_end));
        }
    }

    /// Outdent every logical line covered by the current selection by up to
    /// `indent_spaces` leading spaces. Tabs at the start of a line count as
    /// a single unit. Lines that have no leading whitespace are left alone.
    fn outdent_selection(&mut self) {
        let indent_spaces = self.indent_spaces as usize;
        let (start, end) = self.cursor.selection.range();
        let first_line = start.line;
        let last_line = end.line;
        let mut first_removed: usize = 0;
        let mut last_removed: usize = 0;
        for line in first_line..=last_line {
            let text = self.buffer.line_text(line);
            // Count leading spaces or a single leading tab.
            let mut to_remove = 0usize;
            let mut chars = text.chars();
            if let Some('\t') = chars.next() {
                to_remove = 1;
            } else {
                // Re-iterate from the beginning to count spaces
                for ch in text.chars() {
                    if ch == ' ' && to_remove < indent_spaces {
                        to_remove += 1;
                    } else {
                        break;
                    }
                }
            }
            if to_remove > 0 {
                let line_start = self.buffer.line_col_to_char(line, 0);
                self.buffer.remove_chars(line_start..line_start + to_remove);
                if line == first_line {
                    first_removed = to_remove;
                }
                if line == last_line {
                    last_removed = to_remove;
                }
            }
        }
        // Shift the selection columns in by the amount removed on each end,
        // clamped at 0 so we don't go negative.
        let new_start = Position::new(start.line, start.column.saturating_sub(first_removed));
        let new_end = Position::new(end.line, end.column.saturating_sub(last_removed));
        if self.cursor.selection.is_empty() {
            self.cursor.set_position(new_start);
        } else {
            self.cursor
                .set_selection(Selection::new(new_start, new_end));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_newline_moves_to_next_line() {
        let mut s = EditorState::new();
        s.apply(EditorAction::Insert("hola".to_string()));
        s.apply(EditorAction::Insert("\n".to_string()));
        s.apply(EditorAction::Insert("mundo".to_string()));
        assert_eq!(s.content(), "hola\nmundo");
        let pos = s.cursor.position();
        assert_eq!(pos.line, 1);
        assert_eq!(pos.column, 5);
    }

    #[test]
    fn backspace_at_line_start_joins() {
        let mut s = EditorState::new();
        s.apply(EditorAction::Insert("ab".to_string()));
        s.apply(EditorAction::Insert("\n".to_string()));
        s.apply(EditorAction::Insert("cd".to_string()));
        // Move to start of second line
        s.apply(EditorAction::Move(CursorMove::LineStart, false));
        s.apply(EditorAction::Backspace);
        assert_eq!(s.content(), "abcd");
        let pos = s.cursor.position();
        assert_eq!((pos.line, pos.column), (0, 2));
    }

    #[test]
    fn arrow_navigation_clamps_column() {
        let mut s = EditorState::new();
        s.apply(EditorAction::Insert("long line".to_string()));
        s.apply(EditorAction::Insert("\n".to_string()));
        s.apply(EditorAction::Insert("x".to_string()));
        // Cursor on line 1 col 1
        s.apply(EditorAction::Move(CursorMove::Up, false));
        let pos = s.cursor.position();
        assert_eq!(pos.line, 0);
        assert_eq!(pos.column, 1); // clamped to shorter-not applicable but preserve col 1
    }

    #[test]
    fn undo_redo_through_editor() {
        let mut s = EditorState::new();
        s.apply(EditorAction::Insert("hi".to_string()));
        s.buffer.break_coalesce();
        s.apply(EditorAction::Insert("!".to_string()));
        assert_eq!(s.content(), "hi!");
        s.apply(EditorAction::Undo);
        assert_eq!(s.content(), "hi");
        s.apply(EditorAction::Redo);
        assert_eq!(s.content(), "hi!");
    }

    #[test]
    fn select_all_then_cut_clears() {
        let mut s = EditorState::new();
        s.apply(EditorAction::Insert("abc\ndef".to_string()));
        s.apply(EditorAction::SelectAll);
        assert!(!s.cursor.selection.is_empty());
        s.apply(EditorAction::Cut);
        assert_eq!(s.content(), "");
    }

    #[test]
    fn insert_snippet_moves_cursor_back() {
        let mut s = EditorState::new();
        s.apply(EditorAction::InsertSnippet("![](./a.png)\n".to_string(), 1));
        // Cursor should be just before the newline
        let pos = s.cursor.position();
        assert_eq!(pos.line, 0);
        assert_eq!(pos.column, "![](./a.png)".chars().count());
    }

    #[test]
    fn screenshot_flow_places_cursor_on_blank_line() {
        // Simulates the on_capture_completed logic from app/mod.rs
        let mut s = EditorState::new();
        s.apply(EditorAction::Insert("# Debug session\n".to_string()));
        s.apply(EditorAction::Insert(
            "Investigating the issue\n".to_string(),
        ));
        let before_pos = s.cursor.position();
        assert_eq!(before_pos, Position::new(2, 0));

        // Apply the same sequence as on_capture_completed
        let snippet = crate::core::markdown::image_reference_snippet(
            "./debug/001_14-40-21.png",
            "Screenshot",
        );
        s.apply(EditorAction::Insert(snippet));
        s.apply(EditorAction::Move(CursorMove::Up, false));

        let lines: Vec<String> = (0..s.buffer.line_count())
            .map(|i| s.buffer.line_text(i))
            .collect();
        // Expected lines:
        // 0: "# Debug session"
        // 1: "Investigating the issue"
        // 2: ""  (leading \n from snippet)
        // 3: "![Screenshot](./debug/001_14-40-21.png)"
        // 4: ""  (cursor should be here)
        // 5: ""
        assert_eq!(lines[0], "# Debug session");
        assert_eq!(lines[1], "Investigating the issue");
        assert_eq!(lines[3], "![Screenshot](./debug/001_14-40-21.png)");

        let pos = s.cursor.position();
        // Cursor should be on one of the blank lines after the image (the one we can type in)
        assert!(pos.line >= 3 && pos.line <= 5, "cursor line = {}", pos.line);
    }

    #[test]
    fn click_sets_cursor_position() {
        let mut s = EditorState::new();
        s.apply(EditorAction::Insert("line1\nline22\nline333".to_string()));
        s.apply(EditorAction::Click(Position::new(1, 3), false));
        let pos = s.cursor.position();
        assert_eq!((pos.line, pos.column), (1, 3));
    }

    #[test]
    fn typing_replaces_selection() {
        // Select "hello" then type "X" → selection is replaced.
        let mut s = EditorState::new();
        s.apply(EditorAction::Insert("hello world".to_string()));
        s.apply(EditorAction::Click(Position::new(0, 0), false));
        s.apply(EditorAction::Move(CursorMove::Right, true));
        s.apply(EditorAction::Move(CursorMove::Right, true));
        s.apply(EditorAction::Move(CursorMove::Right, true));
        s.apply(EditorAction::Move(CursorMove::Right, true));
        s.apply(EditorAction::Move(CursorMove::Right, true));
        assert_eq!(s.selected_text().as_deref(), Some("hello"));
        s.apply(EditorAction::Insert("X".to_string()));
        assert_eq!(s.content(), "X world");
        assert!(s.cursor.selection.is_empty());
    }

    #[test]
    fn double_click_then_type_replaces_word() {
        // Double-click selects word; typing should replace it.
        let mut s = EditorState::new();
        s.apply(EditorAction::Insert("alpha bravo charlie".to_string()));
        s.apply(EditorAction::SelectWord(Position::new(0, 8)));
        assert_eq!(s.selected_text().as_deref(), Some("bravo"));
        s.apply(EditorAction::Insert("X".to_string()));
        assert_eq!(s.content(), "alpha X charlie");
    }

    #[test]
    fn triple_click_then_type_replaces_line() {
        let mut s = EditorState::new();
        s.apply(EditorAction::Insert("first\nsecond\nthird".to_string()));
        s.apply(EditorAction::SelectLine(Position::new(1, 0)));
        assert_eq!(s.selected_text().as_deref(), Some("second"));
        s.apply(EditorAction::Insert("X".to_string()));
        assert_eq!(s.content(), "first\nX\nthird");
    }

    #[test]
    fn paste_replaces_selection() {
        let mut s = EditorState::new();
        s.apply(EditorAction::Insert("hello".to_string()));
        s.apply(EditorAction::SelectAll);
        s.apply(EditorAction::Paste("world".to_string()));
        assert_eq!(s.content(), "world");
    }

    #[test]
    fn delete_word_backward() {
        let mut s = EditorState::new();
        s.apply(EditorAction::Insert("hello world foo".to_string()));
        // cursor is at end: col 15
        s.apply(EditorAction::DeleteWordBackward);
        assert_eq!(s.content(), "hello world ");
    }

    #[test]
    fn delete_word_forward() {
        let mut s = EditorState::new();
        s.apply(EditorAction::Insert("hello world foo".to_string()));
        s.apply(EditorAction::Move(CursorMove::DocumentStart, false));
        s.apply(EditorAction::DeleteWordForward);
        // Removes "hello" + trailing space run (our word_boundary skips whitespace).
        assert!(s.content().starts_with("world"));
    }

    #[test]
    fn delete_to_line_start() {
        let mut s = EditorState::new();
        s.apply(EditorAction::Insert("abcdef".to_string()));
        s.apply(EditorAction::Click(Position::new(0, 4), false));
        s.apply(EditorAction::DeleteToLineStart);
        assert_eq!(s.content(), "ef");
        assert_eq!(s.cursor.position().column, 0);
    }

    #[test]
    fn delete_to_line_end() {
        let mut s = EditorState::new();
        s.apply(EditorAction::Insert("abcdef".to_string()));
        s.apply(EditorAction::Click(Position::new(0, 2), false));
        s.apply(EditorAction::DeleteToLineEnd);
        assert_eq!(s.content(), "ab");
    }

    #[test]
    fn indent_selection_multiline() {
        let mut s = EditorState::new();
        s.apply(EditorAction::Insert("foo\nbar\nbaz".to_string()));
        // Select all lines
        s.apply(EditorAction::SelectAll);
        s.apply(EditorAction::IndentSelection);
        assert_eq!(s.content(), "    foo\n    bar\n    baz");
    }

    #[test]
    fn outdent_selection_multiline() {
        let mut s = EditorState::new();
        s.apply(EditorAction::Insert(
            "    foo\n    bar\n    baz".to_string(),
        ));
        s.apply(EditorAction::SelectAll);
        s.apply(EditorAction::OutdentSelection);
        assert_eq!(s.content(), "foo\nbar\nbaz");
    }

    #[test]
    fn extend_word_to_selects_across_words() {
        let mut s = EditorState::new();
        s.apply(EditorAction::Insert("alpha bravo charlie".to_string()));
        s.apply(EditorAction::SelectWord(Position::new(0, 1))); // "alpha"
                                                                // Drag into "charlie"
        s.apply(EditorAction::ExtendWordTo(Position::new(0, 14))); // inside "charlie"
        assert_eq!(s.selected_text().as_deref(), Some("alpha bravo charlie"));
    }

    #[test]
    fn extend_line_to_selects_across_lines() {
        let mut s = EditorState::new();
        s.apply(EditorAction::Insert("a\nb\nc\nd".to_string()));
        s.apply(EditorAction::SelectLine(Position::new(1, 0))); // "b"
        s.apply(EditorAction::ExtendLineTo(Position::new(3, 0))); // "d"
        assert_eq!(s.selected_text().as_deref(), Some("b\nc\nd"));
    }
}

/// High-level actions the view can apply to the editor.
#[derive(Debug, Clone)]
pub enum EditorAction {
    Insert(String),
    Backspace,
    Delete,
    /// Delete the word preceding the cursor (Opt+Backspace on macOS).
    DeleteWordBackward,
    /// Delete the word following the cursor (Opt+Delete on macOS).
    DeleteWordForward,
    /// Delete from the cursor to the start of the current logical line
    /// (Cmd+Backspace on macOS).
    DeleteToLineStart,
    /// Delete from the cursor to the end of the current logical line
    /// (Ctrl+K on macOS / emacs).
    DeleteToLineEnd,
    Move(CursorMove, bool),
    /// Move cursor (or extend selection) to an absolute (line, column)
    /// position. Used by visual-row-aware navigation where the widget has
    /// computed the target using its paragraph cache.
    MoveTo(Position, bool),
    Click(Position, bool),
    /// Double-click: expand selection to the word at the given position.
    SelectWord(Position),
    /// Triple-click: expand selection to the full line at the given position.
    SelectLine(Position),
    /// Extend an existing double-click word selection by the word at the
    /// given position (drag-extend from a double-click).
    ExtendWordTo(Position),
    /// Extend an existing triple-click line selection by the line at the
    /// given position (drag-extend from a triple-click).
    ExtendLineTo(Position),
    /// Indent each line covered by the current selection (or the cursor's
    /// line, if no selection) by `indent_spaces` spaces.
    IndentSelection,
    /// Outdent (de-indent) each line covered by the current selection by up
    /// to `indent_spaces` leading spaces.
    OutdentSelection,
    Undo,
    Redo,
    Copy,
    Cut,
    Paste(String),
    SelectAll,
    InsertSnippet(String, /* cursor offset from end */ usize),
    Focus(bool),
    Scroll(f32),
}
