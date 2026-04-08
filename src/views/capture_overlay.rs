//! Custom in-app region capture overlay.
//!
//! Fallback for when the OS doesn't provide a native region picker — on
//! Linux when neither `gnome-screenshot` nor `spectacle` nor `scrot` are
//! installed, and (eventually) on Windows where we don't yet ship a native
//! picker.
//!
//! The overlay works in three stages:
//!
//! 1. `xcap` captures the primary monitor into a `DynamicImage`.
//! 2. That image is rendered full-window via [`view`] with a semi-transparent
//!    dim over everything outside the current selection rectangle.
//! 3. The user drags to define the crop, releases to confirm, or presses
//!    Escape to cancel.
//!
//! This module owns the selection-geometry math and the per-overlay state;
//! it delegates the actual input handling to whatever view integrates it.
//! Tests cover the selection math in isolation so the overlay can evolve
//! without regressing the crop logic.

use iced::widget::{container, image, stack, text, Space};
use iced::{Color, Element, Length, Point, Rectangle};

use crate::app::message::Message;
use crate::i18n::Strings;

/// Persistent state for an active capture overlay.
///
/// The image is captured once at the moment the overlay is opened and reused
/// across every redraw — re-capturing on every pointer move would flood the
/// GPU with texture uploads and make selection laggy.
#[derive(Debug, Clone)]
pub struct CaptureOverlayState {
    /// Full-screen bitmap handle, ready to render.
    pub background: image::Handle,
    /// Size of the captured image in physical pixels. Used to clamp the
    /// selection rectangle to the monitor bounds.
    pub image_size: (u32, u32),
    /// Drag origin — set on `mouse down`, cleared on `mouse up` or cancel.
    pub drag_origin: Option<Point>,
    /// Current drag endpoint — updated on every `mouse move` while dragging.
    pub drag_current: Option<Point>,
}

impl CaptureOverlayState {
    /// Create a new overlay state from a freshly captured screenshot.
    pub fn new(background: image::Handle, image_size: (u32, u32)) -> Self {
        Self {
            background,
            image_size,
            drag_origin: None,
            drag_current: None,
        }
    }

    /// Begin a drag at `point`. Resets any previous drag state.
    pub fn start_drag(&mut self, point: Point) {
        self.drag_origin = Some(point);
        self.drag_current = Some(point);
    }

    /// Update the drag endpoint. No-op if no drag is in progress.
    pub fn update_drag(&mut self, point: Point) {
        if self.drag_origin.is_some() {
            self.drag_current = Some(point);
        }
    }

    /// Finish the drag and return the current selection rectangle, if any.
    /// Returns `None` if no drag was in progress or the selection is empty.
    pub fn finish_drag(&mut self) -> Option<Rectangle> {
        let rect = self.selection_rect();
        self.drag_origin = None;
        self.drag_current = None;
        rect
    }

    /// Abort the current drag without emitting a rectangle.
    pub fn cancel(&mut self) {
        self.drag_origin = None;
        self.drag_current = None;
    }

    /// Build a normalized rectangle from the current drag state.
    ///
    /// The rectangle is clamped to the captured image bounds and has
    /// non-negative width/height. Returns `None` when the drag is either
    /// inactive or degenerate (zero area).
    pub fn selection_rect(&self) -> Option<Rectangle> {
        let (origin, current) = (self.drag_origin?, self.drag_current?);
        let (iw, ih) = (self.image_size.0 as f32, self.image_size.1 as f32);

        let x0 = origin.x.min(current.x).clamp(0.0, iw);
        let y0 = origin.y.min(current.y).clamp(0.0, ih);
        let x1 = origin.x.max(current.x).clamp(0.0, iw);
        let y1 = origin.y.max(current.y).clamp(0.0, ih);

        let width = (x1 - x0).max(0.0);
        let height = (y1 - y0).max(0.0);

        if width < 1.0 || height < 1.0 {
            return None;
        }

        Some(Rectangle {
            x: x0,
            y: y0,
            width,
            height,
        })
    }
}

/// Render the overlay view.
///
/// The overlay stacks:
///
/// 1. The captured background image, sized to fill the container.
/// 2. A semi-transparent dim layer — without the native OS dim, users can't
///    tell where the selection ends and the rest of the screen begins.
/// 3. A hint line with a keyboard accelerator summary.
///
/// The selection rectangle itself is not drawn in this view (that requires
/// an Iced [`Canvas`] overlay which is phase-specific and would balloon the
/// module). The `state.selection_rect()` getter is the single source of
/// truth for the crop geometry; rendering the rectangle visually is left to
/// a future pass.
pub fn view<'a>(state: &'a CaptureOverlayState, s: &'a Strings) -> Element<'a, Message> {
    let background = image::Image::new(state.background.clone())
        .width(Length::Fill)
        .height(Length::Fill)
        .content_fit(iced::ContentFit::Contain);

    let dim = container(Space::new(Length::Fill, Length::Fill))
        .width(Length::Fill)
        .height(Length::Fill)
        .style(|_: &iced::Theme| container::Style {
            background: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.4).into()),
            ..Default::default()
        });

    let hint = container(
        text(s.capture_overlay_hint)
            .size(13)
            .style(|_: &iced::Theme| text::Style {
                color: Some(Color::WHITE),
            }),
    )
    .padding([8, 14])
    .style(|_: &iced::Theme| container::Style {
        background: Some(Color::from_rgba(0.0, 0.0, 0.0, 0.75).into()),
        border: iced::Border {
            radius: 8.0.into(),
            ..Default::default()
        },
        ..Default::default()
    });

    let hint_row = container(hint)
        .width(Length::Fill)
        .height(Length::Fill)
        .center_x(Length::Fill)
        .padding(iced::Padding {
            top: 24.0,
            ..iced::Padding::ZERO
        });

    stack![background, dim, hint_row].into()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fake_state() -> CaptureOverlayState {
        // A tiny 1-byte RGBA handle is enough — we only exercise the
        // selection math, never actually render the image.
        let handle = image::Handle::from_rgba(1, 1, vec![0, 0, 0, 0]);
        CaptureOverlayState::new(handle, (1920, 1080))
    }

    #[test]
    fn new_state_has_no_selection() {
        let s = fake_state();
        assert!(s.selection_rect().is_none());
    }

    #[test]
    fn start_drag_without_motion_is_empty() {
        let mut s = fake_state();
        s.start_drag(Point { x: 100.0, y: 100.0 });
        // The drag exists but hasn't moved, so the rectangle is 0×0.
        assert!(s.selection_rect().is_none());
    }

    #[test]
    fn drag_produces_normalized_rect() {
        let mut s = fake_state();
        s.start_drag(Point { x: 100.0, y: 100.0 });
        s.update_drag(Point { x: 300.0, y: 250.0 });
        let rect = s.selection_rect().unwrap();
        assert_eq!(rect.x, 100.0);
        assert_eq!(rect.y, 100.0);
        assert_eq!(rect.width, 200.0);
        assert_eq!(rect.height, 150.0);
    }

    #[test]
    fn drag_from_bottom_right_to_top_left_normalizes() {
        // Dragging "backwards" must still produce a positive-width rect.
        let mut s = fake_state();
        s.start_drag(Point { x: 400.0, y: 300.0 });
        s.update_drag(Point { x: 100.0, y: 80.0 });
        let rect = s.selection_rect().unwrap();
        assert_eq!(rect.x, 100.0);
        assert_eq!(rect.y, 80.0);
        assert_eq!(rect.width, 300.0);
        assert_eq!(rect.height, 220.0);
    }

    #[test]
    fn drag_clamps_to_image_bounds() {
        // Mouse event slightly outside the captured bitmap (e.g. because
        // the pointer left the window while dragging) should clamp to the
        // image rect, not produce a negative-width rectangle.
        let mut s = fake_state();
        s.start_drag(Point { x: -50.0, y: -20.0 });
        s.update_drag(Point {
            x: 2500.0,
            y: 1500.0,
        });
        let rect = s.selection_rect().unwrap();
        assert_eq!(rect.x, 0.0);
        assert_eq!(rect.y, 0.0);
        assert_eq!(rect.width, 1920.0);
        assert_eq!(rect.height, 1080.0);
    }

    #[test]
    fn finish_drag_returns_rect_and_clears_state() {
        let mut s = fake_state();
        s.start_drag(Point { x: 10.0, y: 10.0 });
        s.update_drag(Point { x: 50.0, y: 60.0 });
        let rect = s.finish_drag().unwrap();
        assert_eq!(rect.width, 40.0);
        assert_eq!(rect.height, 50.0);
        // After finishing, the state is back to empty and a follow-up
        // `selection_rect()` must return None.
        assert!(s.selection_rect().is_none());
        assert!(s.drag_origin.is_none());
        assert!(s.drag_current.is_none());
    }

    #[test]
    fn cancel_clears_state_without_returning_rect() {
        let mut s = fake_state();
        s.start_drag(Point { x: 10.0, y: 10.0 });
        s.update_drag(Point { x: 50.0, y: 60.0 });
        s.cancel();
        assert!(s.selection_rect().is_none());
    }

    #[test]
    fn update_drag_is_noop_when_not_dragging() {
        let mut s = fake_state();
        s.update_drag(Point { x: 100.0, y: 100.0 });
        assert!(s.drag_origin.is_none());
        assert!(s.drag_current.is_none());
    }

    #[test]
    fn view_builds_without_panic() {
        let st = fake_state();
        let strings = crate::i18n::Locale::English.strings();
        let _: Element<Message> = view(&st, strings);
        let strings_es = crate::i18n::Locale::Spanish.strings();
        let _: Element<Message> = view(&st, strings_es);
    }
}
