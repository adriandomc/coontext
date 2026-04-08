//! Settings view.

use iced::widget::{button, column, container, pick_list, row, scrollable, slider, text, toggler};
use iced::{Alignment, Element, Font, Length};

use crate::app::message::Message;
use crate::app::state::{Coontext, View};
use crate::app::theme::AppTheme;
use crate::i18n::Language;

pub fn view(state: &Coontext) -> Element<'_, Message> {
    let s = state.strings();

    let header = row![
        button(text(s.settings_back).size(13))
            .padding([4, 10])
            .on_press(Message::NavigateTo(View::Editor))
            .style(secondary_btn_style),
        text(s.settings_title)
            .size(28)
            .font(Font::with_name("Inter")),
    ]
    .spacing(16)
    .align_y(Alignment::Center);

    let theme_row = setting_row(
        s.settings_theme,
        pick_list(&AppTheme::ALL[..], Some(state.theme), Message::SetTheme)
            .text_size(14)
            .into(),
    );

    // Build a localized list of language options. We map each `Language`
    // through `LocalizedLanguage` so the picker shows the labels in the
    // currently active locale (e.g. "Sistema" instead of "System" when ES).
    let lang_items: Vec<LocalizedLanguage> = Language::ALL
        .iter()
        .map(|&l| LocalizedLanguage {
            value: l,
            locale: state.locale,
        })
        .collect();
    let current_lang = LocalizedLanguage {
        value: state.language,
        locale: state.locale,
    };
    let language_row = setting_row(
        s.settings_language,
        column![
            pick_list(lang_items, Some(current_lang), |l| Message::SetLanguage(
                l.value
            ))
            .text_size(14),
            text(s.settings_lang_change_note)
                .size(11)
                .style(|theme: &iced::Theme| text::Style {
                    color: Some(
                        theme
                            .extended_palette()
                            .background
                            .base
                            .text
                            .scale_alpha(0.55),
                    ),
                }),
        ]
        .spacing(4)
        .align_x(Alignment::End)
        .into(),
    );

    let preview_row = setting_row(
        s.settings_preview_panel,
        toggler(state.preview_visible)
            .on_toggle(|_| Message::TogglePreview)
            .into(),
    );

    let sidebar_row = setting_row(
        s.settings_sidebar,
        toggler(state.sidebar_width > 0.0)
            .on_toggle(|_| Message::ToggleSidebar)
            .into(),
    );

    let sidebar_w = state.sidebar_width_or_default();
    let sidebar_width_row = setting_row(
        s.settings_sidebar_width,
        row![
            slider(160.0..=360.0, sidebar_w, Message::ResizeSidebar)
                .step(10.0)
                .width(Length::Fixed(240.0)),
            text(format!("{sidebar_w:.0} px")).size(13),
        ]
        .spacing(10)
        .align_y(Alignment::Center)
        .into(),
    );

    let content = scrollable(
        column![
            header,
            separator(),
            section_title(s.settings_section_appearance),
            theme_row,
            language_row,
            preview_row,
            sidebar_row,
            sidebar_width_row,
            separator(),
            section_title(s.settings_section_about),
            about_block(state),
        ]
        .spacing(12)
        .padding(32)
        .max_width(640),
    );

    container(content)
        .center_x(Length::Fill)
        .height(Length::Fill)
        .into()
}

fn setting_row<'a>(label: &'a str, control: Element<'a, Message>) -> Element<'a, Message> {
    row![text(label).size(14).width(Length::Fill), control,]
        .align_y(Alignment::Center)
        .padding([8, 0])
        .into()
}

fn section_title(title: &str) -> Element<'_, Message> {
    text(title)
        .size(13)
        .style(|theme: &iced::Theme| text::Style {
            color: Some(
                theme
                    .extended_palette()
                    .background
                    .base
                    .text
                    .scale_alpha(0.55),
            ),
        })
        .into()
}

fn separator<'a>() -> Element<'a, Message> {
    container(iced::widget::Space::new(Length::Fill, Length::Fixed(1.0)))
        .width(Length::Fill)
        .height(Length::Fixed(1.0))
        .style(|theme: &iced::Theme| container::Style {
            background: Some(theme.extended_palette().background.strong.color.into()),
            ..Default::default()
        })
        .into()
}

fn about_block(state: &Coontext) -> Element<'_, Message> {
    let s = state.strings();
    column![
        text(format!("{} v0.1.0", s.app_name)).size(14),
        text(s.app_tagline)
            .size(12)
            .style(|theme: &iced::Theme| text::Style {
                color: Some(
                    theme
                        .extended_palette()
                        .background
                        .base
                        .text
                        .scale_alpha(0.6)
                ),
            }),
        text(s.app_about_line)
            .size(12)
            .style(|theme: &iced::Theme| text::Style {
                color: Some(
                    theme
                        .extended_palette()
                        .background
                        .base
                        .text
                        .scale_alpha(0.6)
                ),
            }),
    ]
    .spacing(4)
    .into()
}

fn secondary_btn_style(theme: &iced::Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let base = button::Style {
        background: Some(palette.background.weak.color.into()),
        text_color: palette.background.weak.text,
        border: iced::Border {
            radius: 6.0.into(),
            ..Default::default()
        },
        ..Default::default()
    };
    match status {
        button::Status::Hovered => button::Style {
            background: Some(palette.background.strong.color.into()),
            ..base
        },
        _ => base,
    }
}

impl std::fmt::Display for AppTheme {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.label())
    }
}

/// Wrapper around `Language` that pairs each value with the active locale so
/// the `Display` impl can render the localized label inside the pick_list.
/// Without this wrapper the picker would always show English labels because
/// `Display for Language` has no access to the current locale.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct LocalizedLanguage {
    value: Language,
    locale: crate::i18n::Locale,
}

impl std::fmt::Display for LocalizedLanguage {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.value.label(self.locale))
    }
}
