//! Markdown utility helpers: inserting references, parsing headings/outlines, image scanning.

use pulldown_cmark::{Event, Options, Parser, Tag, TagEnd};

/// A heading in a document outline.
#[derive(Debug, Clone)]
pub struct Heading {
    pub level: u8,
    pub text: String,
    pub byte_offset: usize,
}

/// A reference `![alt](path)` found inside a document.
#[derive(Debug, Clone)]
pub struct ImageRef {
    pub path: String,
    pub alt: String,
    pub byte_offset: usize,
    pub line: usize,
}

/// Parse headings from a markdown document.
pub fn outline(content: &str) -> Vec<Heading> {
    let mut options = Options::empty();
    options.insert(Options::ENABLE_HEADING_ATTRIBUTES);
    let parser = Parser::new_ext(content, options);

    let mut headings = Vec::new();
    let mut current: Option<(u8, String, usize)> = None;

    for (event, range) in parser.into_offset_iter() {
        match event {
            Event::Start(Tag::Heading { level, .. }) => {
                current = Some((level as u8, String::new(), range.start));
            }
            Event::Text(t) => {
                if let Some((_, s, _)) = current.as_mut() {
                    s.push_str(&t);
                }
            }
            Event::End(TagEnd::Heading(_)) => {
                if let Some((level, text, byte_offset)) = current.take() {
                    headings.push(Heading {
                        level,
                        text,
                        byte_offset,
                    });
                }
            }
            _ => {}
        }
    }
    headings
}

/// Find all `![alt](path)` references in a markdown document.
pub fn image_refs(content: &str) -> Vec<ImageRef> {
    let parser = Parser::new(content);
    let mut out = Vec::new();
    let mut alt_buf = String::new();
    let mut in_image: Option<(String, usize)> = None;

    for (event, range) in parser.into_offset_iter() {
        match event {
            Event::Start(Tag::Image { dest_url, .. }) => {
                in_image = Some((dest_url.to_string(), range.start));
                alt_buf.clear();
            }
            Event::Text(t) if in_image.is_some() => {
                alt_buf.push_str(&t);
            }
            Event::End(TagEnd::Image) => {
                if let Some((path, byte_offset)) = in_image.take() {
                    let line = content[..byte_offset].matches('\n').count();
                    out.push(ImageRef {
                        path,
                        alt: std::mem::take(&mut alt_buf),
                        byte_offset,
                        line,
                    });
                }
            }
            _ => {}
        }
    }
    out
}

/// Format a markdown image reference snippet with trailing blank line for cursor.
pub fn image_reference_snippet(relative_path: &str, alt: &str) -> String {
    format!("\n![{}]({})\n\n", alt, relative_path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn extracts_headings() {
        let md = "# Title\n\n## Subsection\n\ntext";
        let h = outline(md);
        assert_eq!(h.len(), 2);
        assert_eq!(h[0].level, 1);
        assert_eq!(h[0].text, "Title");
        assert_eq!(h[1].level, 2);
    }

    #[test]
    fn extracts_image_refs() {
        let md = "intro\n\n![shot one](./a/001.png)\n\n![](./b.png)";
        let refs = image_refs(md);
        assert_eq!(refs.len(), 2);
        assert_eq!(refs[0].path, "./a/001.png");
        assert_eq!(refs[0].alt, "shot one");
        assert_eq!(refs[1].path, "./b.png");
    }

    #[test]
    fn snippet_format() {
        assert_eq!(
            image_reference_snippet("./a.png", "Screenshot"),
            "\n![Screenshot](./a.png)\n\n"
        );
    }
}
