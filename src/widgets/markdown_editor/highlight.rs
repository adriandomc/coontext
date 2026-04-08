//! Per-line markdown line classification for the editor.
//!
//! Instead of character-level syntax highlighting (which would require
//! rebuilding each line as a multi-span paragraph on every keystroke),
//! we classify each line by its structural role and colorize the whole
//! line accordingly. This gives a nice Obsidian-like look while keeping
//! the rendering hot path cheap.

/// The structural role of a markdown line.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LineKind {
    Plain,
    Heading1,
    Heading2,
    Heading3,
    HeadingOther,
    ListItem,
    BlockQuote,
    CodeFence,
    CodeContent,
    ImageRef,
    Rule,
    TableRow,
}

pub fn classify_line(line: &str, in_code_block: bool) -> LineKind {
    if in_code_block {
        if line.trim_start().starts_with("```") {
            return LineKind::CodeFence;
        }
        return LineKind::CodeContent;
    }
    let trimmed = line.trim_start();
    if trimmed.starts_with("```") {
        return LineKind::CodeFence;
    }
    if trimmed.starts_with("# ") || trimmed == "#" {
        return LineKind::Heading1;
    }
    if trimmed.starts_with("## ") || trimmed == "##" {
        return LineKind::Heading2;
    }
    if trimmed.starts_with("### ") || trimmed == "###" {
        return LineKind::Heading3;
    }
    if trimmed.starts_with("#### ")
        || trimmed.starts_with("##### ")
        || trimmed.starts_with("###### ")
    {
        return LineKind::HeadingOther;
    }
    if trimmed.starts_with("- ")
        || trimmed.starts_with("* ")
        || trimmed.starts_with("+ ")
        || (trimmed.chars().next().is_some_and(|c| c.is_ascii_digit()) && trimmed.contains(". "))
    {
        return LineKind::ListItem;
    }
    if trimmed.starts_with("> ") {
        return LineKind::BlockQuote;
    }
    if trimmed == "---" || trimmed == "***" || trimmed == "___" {
        return LineKind::Rule;
    }
    if trimmed.starts_with("![") && trimmed.contains("](") && trimmed.ends_with(')') {
        return LineKind::ImageRef;
    }
    if trimmed.starts_with('|') && trimmed.ends_with('|') {
        return LineKind::TableRow;
    }
    LineKind::Plain
}

/// Classify every line in a buffer, tracking fenced-code state across lines.
pub fn classify_buffer(lines: &[String]) -> Vec<LineKind> {
    let mut result = Vec::with_capacity(lines.len());
    let mut in_code = false;
    for line in lines {
        let kind = classify_line(line, in_code);
        if matches!(kind, LineKind::CodeFence) {
            in_code = !in_code;
        }
        result.push(kind);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn classify_basics() {
        assert_eq!(classify_line("# Title", false), LineKind::Heading1);
        assert_eq!(classify_line("## Sub", false), LineKind::Heading2);
        assert_eq!(classify_line("- item", false), LineKind::ListItem);
        assert_eq!(classify_line("1. item", false), LineKind::ListItem);
        assert_eq!(classify_line("> quote", false), LineKind::BlockQuote);
        assert_eq!(classify_line("---", false), LineKind::Rule);
        assert_eq!(classify_line("![shot](./a.png)", false), LineKind::ImageRef);
        assert_eq!(classify_line("```rust", false), LineKind::CodeFence);
        assert_eq!(classify_line("hello world", false), LineKind::Plain);
    }

    #[test]
    fn classify_handles_code_blocks() {
        let lines = vec![
            "intro".to_string(),
            "```rust".to_string(),
            "fn main() {}".to_string(),
            "```".to_string(),
            "outro".to_string(),
        ];
        let kinds = classify_buffer(&lines);
        assert_eq!(kinds[0], LineKind::Plain);
        assert_eq!(kinds[1], LineKind::CodeFence);
        assert_eq!(kinds[2], LineKind::CodeContent);
        assert_eq!(kinds[3], LineKind::CodeFence);
        assert_eq!(kinds[4], LineKind::Plain);
    }
}
