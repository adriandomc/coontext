//! Cursor, selection, and movement primitives for the markdown editor.

use std::cmp::Ordering;
use std::time::Instant;

/// A position in the document, counted in *characters* (not bytes).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Position {
    pub line: usize,
    pub column: usize,
}

impl Position {
    pub const fn new(line: usize, column: usize) -> Self {
        Self { line, column }
    }
}

impl PartialOrd for Position {
    fn partial_cmp(&self, other: &Self) -> Option<Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Position {
    fn cmp(&self, other: &Self) -> Ordering {
        match self.line.cmp(&other.line) {
            Ordering::Equal => self.column.cmp(&other.column),
            ord => ord,
        }
    }
}

/// A selection range defined by anchor (where it started) and head (where the cursor is).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Selection {
    pub anchor: Position,
    pub head: Position,
}

impl Selection {
    pub fn new(anchor: Position, head: Position) -> Self {
        Self { anchor, head }
    }

    pub fn cursor(pos: Position) -> Self {
        Self {
            anchor: pos,
            head: pos,
        }
    }

    pub fn is_empty(&self) -> bool {
        self.anchor == self.head
    }

    pub fn range(&self) -> (Position, Position) {
        if self.anchor <= self.head {
            (self.anchor, self.head)
        } else {
            (self.head, self.anchor)
        }
    }

    pub fn start(&self) -> Position {
        self.range().0
    }

    pub fn end(&self) -> Position {
        self.range().1
    }
}

/// Cursor with selection and blink state.
#[derive(Debug, Clone)]
pub struct Cursor {
    pub selection: Selection,
    pub preferred_column: Option<usize>,
    pub visible: bool,
    pub last_blink: Instant,
}

impl Default for Cursor {
    fn default() -> Self {
        Self::new()
    }
}

impl Cursor {
    pub fn new() -> Self {
        Self {
            selection: Selection::cursor(Position::default()),
            preferred_column: None,
            visible: true,
            last_blink: Instant::now(),
        }
    }

    pub fn position(&self) -> Position {
        self.selection.head
    }

    pub fn set_position(&mut self, pos: Position) {
        self.selection = Selection::cursor(pos);
        self.preferred_column = None;
        self.reset_blink();
    }

    pub fn select_to(&mut self, pos: Position) {
        self.selection.head = pos;
        self.reset_blink();
    }

    pub fn set_selection(&mut self, sel: Selection) {
        self.selection = sel;
        self.reset_blink();
    }

    pub fn reset_blink(&mut self) {
        self.visible = true;
        self.last_blink = Instant::now();
    }

    pub fn update_blink(&mut self) {
        let elapsed = self.last_blink.elapsed().as_millis();
        let cycle = 530u128;
        let phase = (elapsed / cycle) % 2;
        self.visible = phase == 0;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CursorMove {
    Left,
    Right,
    Up,
    Down,
    LineStart,
    LineEnd,
    WordLeft,
    WordRight,
    PageUp,
    PageDown,
    DocumentStart,
    DocumentEnd,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn position_order() {
        assert!(Position::new(0, 5) < Position::new(1, 0));
        assert!(Position::new(2, 3) > Position::new(2, 1));
    }

    #[test]
    fn selection_range_normalized() {
        let s = Selection::new(Position::new(3, 0), Position::new(1, 2));
        let (start, end) = s.range();
        assert_eq!(start, Position::new(1, 2));
        assert_eq!(end, Position::new(3, 0));
    }
}
