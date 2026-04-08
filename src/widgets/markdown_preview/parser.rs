//! pulldown-cmark event → rendered element tree.

use pulldown_cmark::{Event, HeadingLevel, Options, Parser, Tag, TagEnd};

use super::elements::{Element, Inline};

pub fn parse(source: &str) -> Vec<Element> {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_STRIKETHROUGH);
    options.insert(Options::ENABLE_TABLES);
    options.insert(Options::ENABLE_TASKLISTS);

    let parser = Parser::new_ext(source, options);
    let mut out: Vec<Element> = Vec::new();
    let mut stack: Vec<PartialElement> = Vec::new();

    for event in parser {
        match event {
            Event::Start(tag) => match tag {
                Tag::Heading { level, .. } => {
                    stack.push(PartialElement::Heading {
                        level: heading_level(level),
                        text: String::new(),
                    });
                }
                Tag::Paragraph => {
                    stack.push(PartialElement::Paragraph(Vec::new()));
                }
                Tag::CodeBlock(kind) => {
                    let lang = match kind {
                        pulldown_cmark::CodeBlockKind::Fenced(s) => {
                            if s.is_empty() {
                                None
                            } else {
                                Some(s.to_string())
                            }
                        }
                        pulldown_cmark::CodeBlockKind::Indented => None,
                    };
                    stack.push(PartialElement::CodeBlock {
                        lang,
                        text: String::new(),
                    });
                }
                Tag::List(start) => {
                    stack.push(PartialElement::List {
                        ordered: start.is_some(),
                        items: Vec::new(),
                    });
                }
                Tag::Item => {
                    stack.push(PartialElement::ListItem(Vec::new()));
                }
                Tag::Emphasis => stack.push(PartialElement::InlineEmphasis),
                Tag::Strong => stack.push(PartialElement::InlineStrong),
                Tag::Link { dest_url, .. } => {
                    stack.push(PartialElement::InlineLink {
                        text: String::new(),
                        url: dest_url.to_string(),
                    });
                }
                Tag::Image { dest_url, .. } => {
                    stack.push(PartialElement::Image {
                        alt: String::new(),
                        path: dest_url.to_string(),
                    });
                }
                _ => {}
            },
            Event::End(end_tag) => match end_tag {
                TagEnd::Heading(_) => {
                    if let Some(PartialElement::Heading { level, text }) = stack.pop() {
                        out.push(Element::Heading { level, text });
                    }
                }
                TagEnd::Paragraph => {
                    if let Some(PartialElement::Paragraph(inlines)) = stack.pop() {
                        out.push(Element::Paragraph(inlines));
                    }
                }
                TagEnd::CodeBlock => {
                    if let Some(PartialElement::CodeBlock { lang, text }) = stack.pop() {
                        out.push(Element::CodeBlock { lang, text });
                    }
                }
                TagEnd::List(_) => {
                    if let Some(PartialElement::List { ordered, items }) = stack.pop() {
                        out.push(Element::List { ordered, items });
                    }
                }
                TagEnd::Item => {
                    if let Some(PartialElement::ListItem(inlines)) = stack.pop() {
                        if let Some(PartialElement::List { items, .. }) = stack.last_mut() {
                            items.push(inlines);
                        }
                    }
                }
                TagEnd::Emphasis => if let Some(PartialElement::InlineEmphasis) = stack.pop() {},
                TagEnd::Strong => if let Some(PartialElement::InlineStrong) = stack.pop() {},
                TagEnd::Link => {
                    if let Some(PartialElement::InlineLink { text, url }) = stack.pop() {
                        push_inline(&mut stack, &mut out, Inline::Link { text, url });
                    }
                }
                TagEnd::Image => {
                    if let Some(PartialElement::Image { alt, path }) = stack.pop() {
                        out.push(Element::Image { alt, path });
                    }
                }
                _ => {}
            },
            Event::Text(t) => {
                let in_emphasis = matches!(stack.last(), Some(PartialElement::InlineEmphasis));
                let in_strong = matches!(stack.last(), Some(PartialElement::InlineStrong));

                // Peek for link/image ancestor
                if let Some(PartialElement::InlineLink { text, .. }) = stack
                    .iter_mut()
                    .rev()
                    .find(|e| matches!(e, PartialElement::InlineLink { .. }))
                {
                    text.push_str(&t);
                    continue;
                }
                if let Some(PartialElement::Image { alt, .. }) = stack
                    .iter_mut()
                    .rev()
                    .find(|e| matches!(e, PartialElement::Image { .. }))
                {
                    alt.push_str(&t);
                    continue;
                }

                let inline = if in_strong {
                    Inline::Bold(t.to_string())
                } else if in_emphasis {
                    Inline::Italic(t.to_string())
                } else {
                    Inline::Text(t.to_string())
                };
                push_inline(&mut stack, &mut out, inline);
            }
            Event::Code(c) => {
                push_inline(&mut stack, &mut out, Inline::Code(c.to_string()));
            }
            Event::SoftBreak | Event::HardBreak => {
                push_inline(&mut stack, &mut out, Inline::LineBreak);
            }
            Event::Rule => {
                out.push(Element::Rule);
            }
            Event::Html(_) | Event::InlineHtml(_) => {}
            _ => {}
        }
    }

    out
}

fn push_inline(stack: &mut [PartialElement], out: &mut Vec<Element>, inline: Inline) {
    // Find nearest paragraph / heading / code block / list item on stack
    for partial in stack.iter_mut().rev() {
        match partial {
            PartialElement::Paragraph(inlines) => {
                inlines.push(inline);
                return;
            }
            PartialElement::Heading { text, .. } => {
                if let Inline::Text(s) | Inline::Bold(s) | Inline::Italic(s) | Inline::Code(s) =
                    inline
                {
                    text.push_str(&s);
                }
                return;
            }
            PartialElement::CodeBlock { text, .. } => {
                if let Inline::Text(s) = inline {
                    text.push_str(&s);
                }
                return;
            }
            PartialElement::ListItem(inlines) => {
                inlines.push(inline);
                return;
            }
            _ => continue,
        }
    }
    // No container — treat as a top-level paragraph
    if matches!(out.last(), Some(Element::Paragraph(_))) {
        if let Some(Element::Paragraph(inlines)) = out.last_mut() {
            inlines.push(inline);
        }
    } else {
        out.push(Element::Paragraph(vec![inline]));
    }
}

fn heading_level(level: HeadingLevel) -> u8 {
    match level {
        HeadingLevel::H1 => 1,
        HeadingLevel::H2 => 2,
        HeadingLevel::H3 => 3,
        HeadingLevel::H4 => 4,
        HeadingLevel::H5 => 5,
        HeadingLevel::H6 => 6,
    }
}

enum PartialElement {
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
    ListItem(Vec<Inline>),
    InlineEmphasis,
    InlineStrong,
    InlineLink {
        text: String,
        url: String,
    },
    Image {
        alt: String,
        path: String,
    },
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_heading_and_paragraph() {
        let els = parse("# Hello\n\nThis is a paragraph.");
        assert!(matches!(&els[0], Element::Heading { level: 1, text } if text == "Hello"));
        assert!(matches!(&els[1], Element::Paragraph(_)));
    }

    #[test]
    fn parses_list() {
        let els = parse("- one\n- two\n- three");
        assert!(matches!(&els[0], Element::List { ordered: false, items } if items.len() == 3));
    }

    #[test]
    fn parses_image() {
        let els = parse("![alt](./a.png)");
        let has_image = els.iter().any(
            |e| matches!(e, Element::Image { alt, path } if alt == "alt" && path == "./a.png"),
        );
        assert!(has_image);
    }

    #[test]
    fn parses_code_block() {
        let els = parse("```rust\nfn main() {}\n```");
        assert!(
            matches!(&els[0], Element::CodeBlock { lang, text } if lang.as_deref() == Some("rust") && text.contains("fn main"))
        );
    }
}
