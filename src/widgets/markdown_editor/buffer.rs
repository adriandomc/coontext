//! Text buffer backed by `ropey::Rope` with correct char indexing and undo/redo.
//!
//! All public APIs that take positions use *char* indices, not byte indices.
//! We convert to bytes only when the rope explicitly requires it.

use std::ops::Range;

use ropey::Rope;

/// A mutable, undoable, ropey-backed text buffer.
#[derive(Debug, Clone)]
pub struct TextBuffer {
    rope: Rope,
    history: Vec<Edit>,
    /// Index into `history` of the *next* edit to redo. Everything before this
    /// has been applied.
    head: usize,
    /// Track whether the last edit was a "coalescable" insertion so we can merge
    /// single-character typing into one undo step.
    last_was_insert: bool,
}

#[derive(Debug, Clone)]
struct Edit {
    /// Starting char position of the change.
    pos: usize,
    /// Text removed by the change (for undo).
    removed: String,
    /// Text inserted by the change (for redo / apply).
    inserted: String,
}

impl Default for TextBuffer {
    fn default() -> Self {
        Self::new()
    }
}

impl TextBuffer {
    pub fn new() -> Self {
        Self {
            rope: Rope::new(),
            history: Vec::with_capacity(256),
            head: 0,
            last_was_insert: false,
        }
    }

    pub fn from_text(text: &str) -> Self {
        Self {
            rope: Rope::from_str(text),
            history: Vec::with_capacity(256),
            head: 0,
            last_was_insert: false,
        }
    }

    // -- basic queries --------------------------------------------------------

    pub fn len_chars(&self) -> usize {
        self.rope.len_chars()
    }

    pub fn len_bytes(&self) -> usize {
        self.rope.len_bytes()
    }

    pub fn line_count(&self) -> usize {
        self.rope.len_lines()
    }

    pub fn text(&self) -> String {
        self.rope.to_string()
    }

    pub fn rope(&self) -> &Rope {
        &self.rope
    }

    /// Number of characters on `line`, *excluding* the trailing newline if any.
    pub fn line_char_len(&self, line: usize) -> usize {
        if line >= self.rope.len_lines() {
            return 0;
        }
        let slice = self.rope.line(line);
        let len = slice.len_chars();
        // Trim one trailing '\n' for display purposes.
        if len > 0 && slice.char(len - 1) == '\n' {
            len - 1
        } else {
            len
        }
    }

    /// Collect a line's text (without trailing newline) into a String.
    pub fn line_text(&self, line: usize) -> String {
        if line >= self.rope.len_lines() {
            return String::new();
        }
        let slice = self.rope.line(line);
        let mut s: String = slice.chars().collect();
        if s.ends_with('\n') {
            s.pop();
        }
        s
    }

    /// Convert a (line, column-in-chars) position into an absolute char index.
    /// Column is clamped to the line length.
    pub fn line_col_to_char(&self, line: usize, col: usize) -> usize {
        let line = line.min(self.rope.len_lines().saturating_sub(1));
        let line_start = self.rope.line_to_char(line);
        let max_col = self.line_char_len(line);
        line_start + col.min(max_col)
    }

    /// Convert an absolute char index into a (line, column-in-chars) position.
    pub fn char_to_line_col(&self, char_idx: usize) -> (usize, usize) {
        let char_idx = char_idx.min(self.rope.len_chars());
        let line = self.rope.char_to_line(char_idx);
        let line_start = self.rope.line_to_char(line);
        (line, char_idx - line_start)
    }

    pub fn slice_chars(&self, range: Range<usize>) -> String {
        let start = range.start.min(self.rope.len_chars());
        let end = range.end.min(self.rope.len_chars());
        if start >= end {
            return String::new();
        }
        self.rope.slice(start..end).to_string()
    }

    /// Character at an index, if any.
    pub fn char_at(&self, char_idx: usize) -> Option<char> {
        if char_idx < self.rope.len_chars() {
            Some(self.rope.char(char_idx))
        } else {
            None
        }
    }

    // -- mutations ------------------------------------------------------------

    /// Insert a string at a char position. Recorded as a single undo step, or
    /// merged into the previous step if both are single-character insertions
    /// that are contiguous.
    pub fn insert_chars(&mut self, pos: usize, text: &str) {
        if text.is_empty() {
            return;
        }
        let pos = pos.min(self.rope.len_chars());
        self.rope.insert(pos, text);
        self.truncate_redo();

        let coalesce = self.last_was_insert
            && text.chars().count() == 1
            && !text.contains('\n')
            && self
                .history
                .last()
                .map(|e| e.pos + e.inserted.chars().count() == pos && e.removed.is_empty())
                .unwrap_or(false);

        if coalesce {
            let last = self.history.last_mut().expect("checked above");
            last.inserted.push_str(text);
        } else {
            self.history.push(Edit {
                pos,
                removed: String::new(),
                inserted: text.to_string(),
            });
        }
        self.head = self.history.len();
        self.last_was_insert = true;
    }

    /// Remove a char range and record the edit. Returns the removed text.
    pub fn remove_chars(&mut self, range: Range<usize>) -> String {
        let start = range.start.min(self.rope.len_chars());
        let end = range.end.min(self.rope.len_chars());
        if start >= end {
            return String::new();
        }
        let removed: String = self.rope.slice(start..end).to_string();
        self.rope.remove(start..end);
        self.truncate_redo();
        self.history.push(Edit {
            pos: start,
            removed: removed.clone(),
            inserted: String::new(),
        });
        self.head = self.history.len();
        self.last_was_insert = false;
        removed
    }

    /// Replace a char range with new text. Recorded as a single edit.
    pub fn replace_chars(&mut self, range: Range<usize>, text: &str) {
        let start = range.start.min(self.rope.len_chars());
        let end = range.end.min(self.rope.len_chars());
        let removed: String = if start < end {
            let r = self.rope.slice(start..end).to_string();
            self.rope.remove(start..end);
            r
        } else {
            String::new()
        };
        if !text.is_empty() {
            self.rope.insert(start, text);
        }
        self.truncate_redo();
        self.history.push(Edit {
            pos: start,
            removed,
            inserted: text.to_string(),
        });
        self.head = self.history.len();
        self.last_was_insert = false;
    }

    /// Break insertion coalescing — call when the cursor moves or mode changes.
    pub fn break_coalesce(&mut self) {
        self.last_was_insert = false;
    }

    // -- undo / redo ----------------------------------------------------------

    /// Undo the most recent edit. Returns the cursor position (char index) that
    /// the caller should move to, or `None` if nothing to undo.
    pub fn undo(&mut self) -> Option<usize> {
        if self.head == 0 {
            return None;
        }
        self.head -= 1;
        let edit = self.history[self.head].clone();
        // Reverse apply: remove inserted, insert removed.
        let inserted_len = edit.inserted.chars().count();
        if inserted_len > 0 {
            self.rope.remove(edit.pos..edit.pos + inserted_len);
        }
        if !edit.removed.is_empty() {
            self.rope.insert(edit.pos, &edit.removed);
        }
        self.last_was_insert = false;
        Some(edit.pos + edit.removed.chars().count())
    }

    /// Redo the next edit. Returns the cursor position or `None`.
    pub fn redo(&mut self) -> Option<usize> {
        if self.head >= self.history.len() {
            return None;
        }
        let edit = self.history[self.head].clone();
        let removed_len = edit.removed.chars().count();
        if removed_len > 0 {
            self.rope.remove(edit.pos..edit.pos + removed_len);
        }
        if !edit.inserted.is_empty() {
            self.rope.insert(edit.pos, &edit.inserted);
        }
        self.head += 1;
        self.last_was_insert = false;
        Some(edit.pos + edit.inserted.chars().count())
    }

    fn truncate_redo(&mut self) {
        if self.head < self.history.len() {
            self.history.truncate(self.head);
        }
    }

    // -- word boundary helpers ------------------------------------------------

    pub fn prev_word_boundary(&self, from: usize) -> usize {
        if from == 0 {
            return 0;
        }
        let mut i = from;
        // Walk over whitespace first
        while i > 0 && is_space(self.rope.char(i - 1)) {
            i -= 1;
        }
        // Walk over the word
        while i > 0 && is_word(self.rope.char(i - 1)) {
            i -= 1;
        }
        if i == from {
            // We were on a punctuation boundary — step one
            i = from.saturating_sub(1);
        }
        i
    }

    pub fn next_word_boundary(&self, from: usize) -> usize {
        let len = self.rope.len_chars();
        if from >= len {
            return len;
        }
        let mut i = from;
        // Walk to end of current word
        while i < len && is_word(self.rope.char(i)) {
            i += 1;
        }
        // Walk over whitespace to next word start
        while i < len && is_space(self.rope.char(i)) {
            i += 1;
        }
        if i == from {
            i = (from + 1).min(len);
        }
        i
    }

    /// Return the char range of the "word" at `char_pos`, matching typical
    /// double-click behavior: if the caret is inside a run of word chars
    /// (letters/digits/underscore), expand over that run; if it's on a run
    /// of whitespace, expand over the whitespace; otherwise select just the
    /// single character. Returns `pos..pos` if `char_pos` is past the end.
    pub fn word_range(&self, char_pos: usize) -> Range<usize> {
        let len = self.rope.len_chars();
        if char_pos >= len {
            return len..len;
        }
        let ch = self.rope.char(char_pos);
        if is_word(ch) {
            let mut start = char_pos;
            while start > 0 && is_word(self.rope.char(start - 1)) {
                start -= 1;
            }
            let mut end = char_pos + 1;
            while end < len && is_word(self.rope.char(end)) {
                end += 1;
            }
            start..end
        } else if is_space(ch) {
            let mut start = char_pos;
            while start > 0 && is_space(self.rope.char(start - 1)) {
                start -= 1;
            }
            let mut end = char_pos + 1;
            while end < len && is_space(self.rope.char(end)) {
                end += 1;
            }
            start..end
        } else {
            // Punctuation or newline: single-char selection.
            char_pos..(char_pos + 1).min(len)
        }
    }
}

fn is_word(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn is_space(c: char) -> bool {
    c == ' ' || c == '\t'
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn insert_and_retrieve() {
        let mut b = TextBuffer::new();
        b.insert_chars(0, "hola");
        assert_eq!(b.text(), "hola");
        assert_eq!(b.len_chars(), 4);
    }

    #[test]
    fn handles_multibyte_chars() {
        let mut b = TextBuffer::from_text("áéíóú");
        assert_eq!(b.len_chars(), 5);
        assert_eq!(b.line_char_len(0), 5);
        b.insert_chars(2, "🦀");
        assert_eq!(b.text(), "áé🦀íóú");
        assert_eq!(b.len_chars(), 6);
    }

    #[test]
    fn line_col_conversions() {
        let b = TextBuffer::from_text("first\nsecond\nthird");
        assert_eq!(b.line_count(), 3);
        assert_eq!(b.line_char_len(0), 5); // "first"
        assert_eq!(b.line_char_len(1), 6); // "second"
        assert_eq!(b.line_char_len(2), 5); // "third"

        // Position 6 = start of "second"
        let (l, c) = b.char_to_line_col(6);
        assert_eq!((l, c), (1, 0));

        // Line 1 col 6 = just past "second" (before newline)
        assert_eq!(b.line_col_to_char(1, 6), 12);
    }

    #[test]
    fn undo_redo_basic() {
        let mut b = TextBuffer::new();
        b.insert_chars(0, "a");
        b.break_coalesce();
        b.insert_chars(1, "b");
        assert_eq!(b.text(), "ab");
        let p = b.undo().unwrap();
        assert_eq!(b.text(), "a");
        assert_eq!(p, 1);
        b.undo().unwrap();
        assert_eq!(b.text(), "");
        b.redo().unwrap();
        assert_eq!(b.text(), "a");
        b.redo().unwrap();
        assert_eq!(b.text(), "ab");
    }

    #[test]
    fn insert_coalesces_typing() {
        let mut b = TextBuffer::new();
        b.insert_chars(0, "h");
        b.insert_chars(1, "o");
        b.insert_chars(2, "l");
        b.insert_chars(3, "a");
        assert_eq!(b.text(), "hola");
        // Single undo removes the whole typed run
        b.undo().unwrap();
        assert_eq!(b.text(), "");
    }

    #[test]
    fn word_boundaries() {
        let b = TextBuffer::from_text("hello world foo");
        assert_eq!(b.next_word_boundary(0), 6); // past "hello " → "world"
        assert_eq!(b.next_word_boundary(6), 12);
        assert_eq!(b.prev_word_boundary(6), 0);
        assert_eq!(b.prev_word_boundary(12), 6);
    }

    #[test]
    fn word_range_in_word() {
        let b = TextBuffer::from_text("hello world foo");
        // Any index inside "hello" selects 0..5
        assert_eq!(b.word_range(0), 0..5);
        assert_eq!(b.word_range(3), 0..5);
        assert_eq!(b.word_range(4), 0..5);
        // Index at the space selects the single space
        assert_eq!(b.word_range(5), 5..6);
        // Inside "world"
        assert_eq!(b.word_range(8), 6..11);
    }

    #[test]
    fn word_range_past_end() {
        let b = TextBuffer::from_text("abc");
        assert_eq!(b.word_range(3), 3..3);
        assert_eq!(b.word_range(10), 3..3);
    }
}
