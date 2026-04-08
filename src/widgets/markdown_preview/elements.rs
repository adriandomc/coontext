//! Intermediate rendered-markdown element representation.

#[derive(Debug, Clone)]
pub enum Element {
    Heading {
        level: u8,
        text: String,
    },
    Paragraph(Vec<Inline>),
    CodeBlock {
        lang: Option<String>,
        text: String,
    },
    List {
        ordered: bool,
        items: Vec<Vec<Inline>>,
    },
    Image {
        alt: String,
        path: String,
    },
    Rule,
    Quote(Vec<Element>),
}

/// Inline element within a paragraph.
#[derive(Debug, Clone)]
pub enum Inline {
    Text(String),
    Bold(String),
    Italic(String),
    Code(String),
    Link { text: String, url: String },
    LineBreak,
}
