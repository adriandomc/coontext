//! Top toolbar for the editor view.
//!
//! A horizontal button strip with the capture actions on the left, flexible
//! space in the middle, and the save / preview / settings actions on the
//! right. Each button is wrapped in a themed [`tooltip`] showing the action's
//! keyboard accelerator.
//!
//! The toolbar is stateless — every button just emits a [`Message`] — so
//! this module is a pure render function with no borrow from `Coontext`.

use iced::widget::{button, container, row, text, tooltip, Space};
use iced::{Alignment, Color, Element, Length};

use crate::app::message::{CaptureMode, Message};
use crate::app::state::View;
use crate::i18n::Strings;
use crate::widgets::icons::{icon_on_weak, Icon};

/// Build the top toolbar row using the supplied localized string table.
///
/// All button labels and tooltips come from `s` so the toolbar always reflects
/// the active language. The toolbar itself remains stateless — every button
/// just emits a `Message` — so this is still a pure render function.
pub fn view<'a>(s: &'a Strings) -> Element<'a, Message> {
    let content = row![
        icon_btn(
            Icon::CaptureRegion,
            s.toolbar_region,
            Message::TriggerCapture(CaptureMode::Region),
            s.toolbar_region_tooltip,
        ),
        icon_btn(
            Icon::CaptureScreen,
            s.toolbar_screen,
            Message::TriggerCapture(CaptureMode::FullScreen),
            s.toolbar_screen_tooltip,
        ),
        icon_btn(
            Icon::CaptureWindow,
            s.toolbar_window,
            Message::TriggerCapture(CaptureMode::Window),
            s.toolbar_window_tooltip,
        ),
        Space::with_width(Length::Fill),
        icon_btn(
            Icon::Save,
            s.toolbar_save,
            Message::SaveFile,
            s.toolbar_save_tooltip,
        ),
        icon_btn(
            Icon::Preview,
            s.toolbar_preview,
            Message::TogglePreview,
            s.toolbar_preview_tooltip,
        ),
        icon_only_btn(
            Icon::Settings,
            Message::NavigateTo(View::Settings),
            s.toolbar_settings_tooltip,
        ),
    ]
    .spacing(6)
    .align_y(Alignment::Center);

    container(content)
        .width(Length::Fill)
        .padding([6, 10])
        .style(|theme: &iced::Theme| container::Style {
            background: Some(theme.extended_palette().background.strong.color.into()),
            ..Default::default()
        })
        .into()
}

fn icon_btn<'a>(which: Icon, label: &'a str, msg: Message, tip: &'a str) -> Element<'a, Message> {
    tooltip(
        button(
            row![icon_on_weak(which, 16.0), text(label).size(13)]
                .spacing(6)
                .align_y(Alignment::Center),
        )
        .padding([4, 10])
        .on_press(msg)
        .style(toolbar_btn_style),
        tooltip_text(tip),
        tooltip::Position::Bottom,
    )
    .gap(4)
    .padding(0)
    .style(tooltip_container_style)
    .into()
}

fn icon_only_btn<'a>(which: Icon, msg: Message, tip: &'a str) -> Element<'a, Message> {
    tooltip(
        button(icon_on_weak(which, 16.0))
            .padding([4, 8])
            .on_press(msg)
            .style(toolbar_btn_style),
        tooltip_text(tip),
        tooltip::Position::Bottom,
    )
    .gap(4)
    .padding(0)
    .style(tooltip_container_style)
    .into()
}

fn toolbar_btn_style(theme: &iced::Theme, status: button::Status) -> button::Style {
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
            background: Some(palette.primary.weak.color.into()),
            text_color: palette.primary.weak.text,
            ..base
        },
        _ => base,
    }
}

/// Build the inner text element for a tooltip with the styling we want.
fn tooltip_text(content: &str) -> Element<'_, Message> {
    container(
        text(content)
            .size(11)
            .style(|theme: &iced::Theme| text::Style {
                color: Some(theme.extended_palette().background.base.text),
            }),
    )
    .padding([6, 10])
    .into()
}

/// Container style applied to the tooltip itself so it has an opaque themed
/// background and isn't see-through.
fn tooltip_container_style(theme: &iced::Theme) -> container::Style {
    let palette = theme.extended_palette();
    container::Style {
        background: Some(palette.background.strong.color.into()),
        text_color: Some(palette.background.base.text),
        border: iced::Border {
            radius: 6.0.into(),
            color: palette.background.strong.color,
            width: 1.0,
        },
        shadow: iced::Shadow {
            color: Color::from_rgba(0.0, 0.0, 0.0, 0.35),
            offset: iced::Vector::new(0.0, 4.0),
            blur_radius: 12.0,
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn view_builds() {
        // Smoke test: the toolbar must build with both English and Spanish
        // string tables. We don't inspect the tree — exercising both render
        // paths catches missing match arms or broken style closures.
        let _: Element<Message> = view(crate::i18n::Locale::English.strings());
        let _: Element<Message> = view(crate::i18n::Locale::Spanish.strings());
    }
}
