//! UI icons — single-color SVGs embedded at compile time.
//!
//! Each icon is a white-stroke SVG at 24×24 viewBox. At render time iced's
//! SVG rasterizer replaces every opaque pixel's RGB with the style color we
//! provide (see `iced_wgpu::image::vector::Cache::upload`), so the source
//! color doesn't matter — the [`Style::color`] you pass is what you get.
//!
//! To replace an icon, just overwrite the file in `assets/icons/ui/` — keep
//! the same dimensions and stick with `stroke="#ffffff"` so it's opaque in
//! the rasterizer output.
//!
//! # Choosing the right helper
//!
//! Each rendering context has a different "natural" foreground color. Pick
//! the helper that matches the container the icon is placed in:
//!
//! | Context                            | Helper                 |
//! |------------------------------------|------------------------|
//! | Any text on the main background    | [`icon`]               |
//! | Inside a primary / accent button   | [`icon_on_primary`]    |
//! | Inside a weak-background button    | [`icon_on_weak`]       |
//! | Inside a strong-background button  | [`icon_on_strong`]     |
//! | Muted / secondary affordances      | [`icon_muted`]         |
//! | Arbitrary theme-derived color      | [`icon_with`]          |

use iced::widget::svg::{self, Svg};
use iced::{Color, Element, Length, Theme};
use once_cell::sync::Lazy;

macro_rules! icon_handle {
    ($name:ident, $file:literal) => {
        static $name: Lazy<svg::Handle> = Lazy::new(|| {
            svg::Handle::from_memory(&include_bytes!(concat!("../../assets/icons/ui/", $file))[..])
        });
    };
}

icon_handle!(CAPTURE_REGION, "capture-region.svg");
icon_handle!(CAPTURE_SCREEN, "capture-screen.svg");
icon_handle!(CAPTURE_WINDOW, "capture-window.svg");
icon_handle!(SAVE, "save.svg");
icon_handle!(PREVIEW, "preview.svg");
icon_handle!(SETTINGS, "settings.svg");
icon_handle!(PLUS, "plus.svg");
icon_handle!(MORE, "more.svg");
icon_handle!(FOLDER, "folder.svg");
icon_handle!(FOLDER_PLUS, "folder-plus.svg");
icon_handle!(FILE_PLUS, "file-plus.svg");
icon_handle!(CHEVRON_LEFT, "chevron-left.svg");
icon_handle!(CAMERA, "camera.svg");

/// Logical icon name. Add new variants here + a new `icon_handle!` above +
/// a match arm in [`handle_for`] when you add an icon.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    CaptureRegion,
    CaptureScreen,
    CaptureWindow,
    Save,
    Preview,
    Settings,
    Plus,
    More,
    Folder,
    FolderPlus,
    FilePlus,
    ChevronLeft,
    Camera,
}

fn handle_for(icon: Icon) -> svg::Handle {
    match icon {
        Icon::CaptureRegion => CAPTURE_REGION.clone(),
        Icon::CaptureScreen => CAPTURE_SCREEN.clone(),
        Icon::CaptureWindow => CAPTURE_WINDOW.clone(),
        Icon::Save => SAVE.clone(),
        Icon::Preview => PREVIEW.clone(),
        Icon::Settings => SETTINGS.clone(),
        Icon::Plus => PLUS.clone(),
        Icon::More => MORE.clone(),
        Icon::Folder => FOLDER.clone(),
        Icon::FolderPlus => FOLDER_PLUS.clone(),
        Icon::FilePlus => FILE_PLUS.clone(),
        Icon::ChevronLeft => CHEVRON_LEFT.clone(),
        Icon::Camera => CAMERA.clone(),
    }
}

/// Build an icon tinted with a theme-derived color.
///
/// The closure is called on every redraw with the current theme so the icon
/// automatically follows theme changes.
pub fn icon_with<'a, Message: 'a, F>(which: Icon, size: f32, resolve: F) -> Element<'a, Message>
where
    F: Fn(&Theme) -> Color + 'static,
{
    Svg::new(handle_for(which))
        .width(Length::Fixed(size))
        .height(Length::Fixed(size))
        .style(move |theme: &Theme, _status| svg::Style {
            color: Some(resolve(theme)),
        })
        .into()
}

/// Main window text color. Use on the base app background.
pub fn icon<'a, Message: 'a>(which: Icon, size: f32) -> Element<'a, Message> {
    icon_with(which, size, |theme: &Theme| {
        theme.extended_palette().background.base.text
    })
}

/// Text color used inside primary / accent (filled colored) buttons.
/// This is the high-contrast color that iced computes against the accent fill
/// — typically white on a blue button.
pub fn icon_on_primary<'a, Message: 'a>(which: Icon, size: f32) -> Element<'a, Message> {
    icon_with(which, size, |theme: &Theme| {
        theme.extended_palette().primary.strong.text
    })
}

/// Text color used inside weak-background buttons (subtle / secondary).
pub fn icon_on_weak<'a, Message: 'a>(which: Icon, size: f32) -> Element<'a, Message> {
    icon_with(which, size, |theme: &Theme| {
        theme.extended_palette().background.weak.text
    })
}

/// Text color used inside strong-background buttons.
pub fn icon_on_strong<'a, Message: 'a>(which: Icon, size: f32) -> Element<'a, Message> {
    icon_with(which, size, |theme: &Theme| {
        theme.extended_palette().background.strong.text
    })
}

/// Dimmed / muted — used for link-style buttons and secondary affordances.
pub fn icon_muted<'a, Message: 'a>(which: Icon, size: f32) -> Element<'a, Message> {
    icon_with(which, size, |theme: &Theme| {
        theme
            .extended_palette()
            .background
            .base
            .text
            .scale_alpha(0.6)
    })
}

/// Hard-coded color — used when you need a specific color regardless of theme
/// (e.g. a destructive red for delete actions).
pub fn icon_colored<'a, Message: 'a>(which: Icon, size: f32, color: Color) -> Element<'a, Message> {
    icon_with(which, size, move |_| color)
}
