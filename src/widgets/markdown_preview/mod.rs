//! Markdown preview widget — renders parsed elements into Iced widgets.

pub mod elements;
pub mod parser;

use std::path::{Path, PathBuf};

use iced::widget::{column, container, image, rich_text, row, rule, span, text, Column, Space};
use iced::{Alignment, Color, Element as IcedElement, Font, Length, Padding};

use crate::app::message::Message;

use self::elements::{Element, Inline};

/// Render a parsed markdown document into iced widgets. Returns a `'static`
/// element (all strings and handles are owned).
pub fn view(source: &str, project_root: Option<PathBuf>) -> IcedElement<'static, Message> {
    let parsed = parser::parse(source);
    let root = project_root.unwrap_or_default();
    let mut col = Column::new().spacing(14).padding(Padding::from(24));
    for el in parsed {
        col = col.push(render_element(el, &root));
    }
    iced::widget::scrollable(col).height(Length::Fill).into()
}

fn render_element(el: Element, project_root: &Path) -> IcedElement<'static, Message> {
    match el {
        Element::Heading { level, text: t } => heading(level, t),
        Element::Paragraph(inlines) => paragraph(inlines),
        Element::CodeBlock { lang, text: body } => code_block(lang, body),
        Element::List { ordered, items } => list(ordered, items),
        Element::Image { alt, path } => image_view(alt, path, Some(project_root)),
        Element::Rule => rule::Rule::horizontal(1).into(),
        Element::Quote(children) => {
            let mut inner = Column::new().spacing(8);
            for c in children {
                inner = inner.push(render_element(c, project_root));
            }
            let _ = project_root; // silence unused (already borrowed above)
            container(inner)
                .padding([6, 12])
                .style(|theme: &iced::Theme| container::Style {
                    background: Some(theme.extended_palette().background.weak.color.into()),
                    border: iced::Border {
                        radius: 4.0.into(),
                        color: theme.extended_palette().background.strong.color,
                        width: 1.0,
                    },
                    ..Default::default()
                })
                .into()
        }
    }
}

fn heading(level: u8, body: String) -> IcedElement<'static, Message> {
    let size = match level {
        1 => 32,
        2 => 24,
        3 => 20,
        4 => 17,
        5 => 15,
        _ => 14,
    } as f32;
    let weight = iced::font::Weight::Semibold;
    column![
        text(body).size(size).font(Font {
            family: iced::font::Family::Name("Inter"),
            weight,
            ..Font::default()
        }),
        Space::with_height(6)
    ]
    .into()
}

fn paragraph(inlines: Vec<Inline>) -> IcedElement<'static, Message> {
    // Build Message-linked spans so the return type matches Element<'_, Message>.
    let spans: Vec<iced::advanced::text::Span<'static, Message, Font>> = inlines
        .into_iter()
        .map(|inline| match inline {
            Inline::Text(s) => span(s),
            Inline::Bold(s) => span(s).font(Font {
                weight: iced::font::Weight::Bold,
                ..Font::default()
            }),
            Inline::Italic(s) => span(s).font(Font {
                style: iced::font::Style::Italic,
                ..Font::default()
            }),
            Inline::Code(s) => span(s).font(Font::with_name("JetBrains Mono")),
            Inline::Link { text: t, url: _ } => span(t).color(Color::from_rgba(0.4, 0.7, 1.0, 1.0)),
            Inline::LineBreak => span(" "),
        })
        .collect();

    rich_text(spans).size(14).into()
}

fn code_block(lang: Option<String>, body: String) -> IcedElement<'static, Message> {
    let header = lang.map(|l| {
        text(l).size(11).style(|theme: &iced::Theme| text::Style {
            color: Some(
                theme
                    .extended_palette()
                    .background
                    .weak
                    .text
                    .scale_alpha(0.6),
            ),
        })
    });
    let body_widget = text(body).size(13).font(Font::with_name("JetBrains Mono"));

    let mut col = Column::new().spacing(4);
    if let Some(h) = header {
        col = col.push(h);
    }
    col = col.push(body_widget);

    container(col)
        .padding(12)
        .width(Length::Fill)
        .style(|theme: &iced::Theme| container::Style {
            background: Some(theme.extended_palette().background.weak.color.into()),
            border: iced::Border {
                radius: 6.0.into(),
                color: theme.extended_palette().background.strong.color,
                width: 1.0,
            },
            ..Default::default()
        })
        .into()
}

fn list(ordered: bool, items: Vec<Vec<Inline>>) -> IcedElement<'static, Message> {
    let mut col = Column::new().spacing(4);
    for (i, item_inlines) in items.into_iter().enumerate() {
        let bullet = if ordered {
            format!("{}.", i + 1)
        } else {
            "•".to_string()
        };
        let item_text: String = item_inlines
            .into_iter()
            .map(|i| match i {
                Inline::Text(s) | Inline::Bold(s) | Inline::Italic(s) | Inline::Code(s) => s,
                Inline::Link { text, .. } => text,
                Inline::LineBreak => " ".to_string(),
            })
            .collect();
        col = col.push(
            row![
                text(bullet).size(14).width(Length::Fixed(24.0)),
                text(item_text).size(14),
            ]
            .spacing(4)
            .align_y(Alignment::Start),
        );
    }
    col.into()
}

fn image_view(
    alt: String,
    path: String,
    project_root: Option<&Path>,
) -> IcedElement<'static, Message> {
    let abs_path: PathBuf = if let Some(root) = project_root {
        let rel = path.strip_prefix("./").unwrap_or(&path);
        root.join(rel)
    } else {
        PathBuf::from(&path)
    };
    if abs_path.exists() {
        // Length::Fill so the image takes the available width of the preview
        // column; ContentFit::Contain preserves aspect ratio without cropping.
        let img = image(image::Handle::from_path(&abs_path))
            .width(Length::Fill)
            .content_fit(iced::ContentFit::Contain);
        let wrapper = container(img)
            .width(Length::Fill)
            .max_width(700)
            .padding(4)
            .style(|theme: &iced::Theme| container::Style {
                background: Some(
                    theme
                        .extended_palette()
                        .background
                        .weak
                        .color
                        .scale_alpha(0.4)
                        .into(),
                ),
                border: iced::Border {
                    radius: 6.0.into(),
                    ..Default::default()
                },
                ..Default::default()
            });
        column![
            wrapper,
            text(alt).size(11).style(|theme: &iced::Theme| text::Style {
                color: Some(
                    theme
                        .extended_palette()
                        .background
                        .base
                        .text
                        .scale_alpha(0.5)
                ),
            })
        ]
        .spacing(4)
        .into()
    } else {
        text(format!("[Image missing: {path}]"))
            .size(12)
            .style(|_: &iced::Theme| text::Style {
                color: Some(Color::from_rgba(0.9, 0.4, 0.4, 1.0)),
            })
            .into()
    }
}
