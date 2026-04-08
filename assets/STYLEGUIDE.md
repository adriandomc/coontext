Here's your guide to customizing Coontext's UI and a practical crash course on iced 0.13.

---

## Part 1 — Files to modify for a custom interface

Coontext's styling is cleanly layered. Pick the level that matches what you're trying to change.

### Level 0 — Swap the base palette (easiest, 5 seconds)

Every widget in the app reads from `theme.extended_palette()` instead of hard‑coding colors. That means you can reskin the whole app just by changing which `iced::Theme` is returned.

**File:** `src/app/theme.rs`

```rust
pub fn to_iced(self) -> iced::Theme {
    match self {
        AppTheme::System       => detect_system(),
        AppTheme::Light        => iced::Theme::Light,
        AppTheme::Dark         => iced::Theme::Dark,
        AppTheme::Nord         => iced::Theme::Nord,
        AppTheme::GithubLight  => iced::Theme::GruvboxLight,
        AppTheme::GithubDark   => iced::Theme::GruvboxDark,
    }
}
```

iced 0.13 ships with ~20 built-ins: `Light`, `Dark`, `Dracula`, `Nord`, `SolarizedLight`, `SolarizedDark`, `GruvboxLight`, `GruvboxDark`, `CatppuccinLatte`, `CatppuccinFrappe`, `CatppuccinMacchiato`, `CatppuccinMocha`, `TokyoNight`, `TokyoNightStorm`, `TokyoNightLight`, `KanagawaWave`, `KanagawaDragon`, `KanagawaLotus`, `Moonfly`, `Nightfly`, `Oxocarbon`, `Ferra`. Add variants to `AppTheme` + their iced counterparts and you get a new theme with zero widget changes.

### Level 1 — Define a fully custom palette

If none of the built-ins fit, build your own `iced::Theme::custom(name, Palette { .. })`:

```rust
// src/app/theme.rs
use iced::theme::{Custom, Palette};
use std::sync::Arc;

fn my_brand() -> iced::Theme {
    iced::Theme::Custom(Arc::new(Custom::new(
        "Coontext Brand".to_string(),
        Palette {
            background: iced::Color::from_rgb(0.07, 0.08, 0.10),
            text:       iced::Color::from_rgb(0.92, 0.93, 0.95),
            primary:    iced::Color::from_rgb(0.35, 0.60, 1.00), // blue accent
            success:    iced::Color::from_rgb(0.30, 0.80, 0.45),
            danger:     iced::Color::from_rgb(0.95, 0.35, 0.35),
        },
    )))
}
```

iced derives the full **extended palette** (base/weak/strong variants plus contrast text colors) from those 5 colors automatically. Every widget that uses `theme.extended_palette().background.weak.color` will pick up your custom version for free.

### Level 2 — Per-widget styling (the real customization surface)

All widget styling is done via `*_style` closure functions — **one per widget file**. This is where colors, borders, radii, paddings, and shadows live. Each of these files is small and self-contained:

| File | Controls | Look for |
|---|---|---|
| `src/widgets/toolbar.rs` | Top toolbar buttons + tooltips | `toolbar_btn_style`, `tooltip_container_style` |
| `src/widgets/sidebar.rs` | Project header + close-project link | `new_file_button_style`, `close_link_style` |
| `src/widgets/file_tree.rs` | File list rows, active highlight, thumbnails | `file_row_button_style`, `thumbnail_container_style` |
| `src/widgets/status_bar.rs` | Bottom status strip | `status_container_style` |
| `src/widgets/modal.rs` | Dialog card, confirm/cancel buttons | `card_container_style`, `confirm_button_style`, `cancel_button_style` |
| `src/widgets/toast.rs` | Notification pills (Info/Success/Warning/Error) | `colors_for`, `toast_container_style` |
| `src/widgets/context_menu.rs` | Right-click menu | `card_style`, `item_style` |
| `src/widgets/split_pane.rs` | Column dividers | `vertical_divider`'s inline style closure |
| `src/widgets/icons.rs` | SVG icon tinting | `icon_on_weak`, `icon_on_primary`, etc. |

A typical style function looks like this (from `toolbar.rs`):

```rust
fn toolbar_btn_style(theme: &iced::Theme, status: button::Status) -> button::Style {
    let palette = theme.extended_palette();
    let base = button::Style {
        background: Some(palette.background.weak.color.into()),
        text_color: palette.background.weak.text,
        border: iced::Border { radius: 6.0.into(), ..Default::default() },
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
```

To change how toolbar buttons look: edit that one function. Every change propagates to all 5 toolbar buttons because they all call `.style(toolbar_btn_style)`.

### Level 3 — View composition (layouts)

If you want to **rearrange** elements (not just restyle them):

| File | What it lays out |
|---|---|
| `src/views/welcome.rs` | Welcome screen (logo, "New / Open project", recent list) |
| `src/views/editor.rs` | Editor shell: `toolbar + (sidebar │ editor │ preview) + status_bar` |
| `src/views/settings.rs` | Settings form |
| `src/views/capture_overlay.rs` | Region-selection overlay |
| `src/app/mod.rs` → `Coontext::view` | Root: picks which view + overlays modals/toasts/context-menu |

`views/editor.rs` is only 99 lines and is literally just composition — look there first to understand how rows/columns nest.

### Level 4 — Assets (fonts & icons)

| Path | Replace to… |
|---|---|
| `assets/fonts/InterVariable.ttf` | …change the whole app UI font |
| `assets/fonts/JetBrainsMono-Regular.ttf` + `-Bold.ttf` | …change the editor monospace font |
| `assets/icons/ui/*.svg` | …change toolbar/sidebar icons (stroke `#ffffff`, 24×24 viewBox, iced recolors them at runtime) |
| `assets/icons/icon.png` / `.icns` / `.ico` | …change the app bundle icon |
| `assets/icons/tray-icon*.png` | …change the menu-bar tray icon |

Fonts are loaded in `src/main.rs`:

```rust
.font(INTER_BYTES)
.font(JETBRAINS_MONO_BYTES)
.font(JETBRAINS_MONO_BOLD_BYTES)
.default_font(Font::with_name("Inter"))
```

To add a new font: drop the `.ttf` in `assets/fonts/`, add `const FOO_BYTES: &[u8] = include_bytes!(...)`, and chain another `.font(FOO_BYTES)`. Use it anywhere with `text("hello").font(Font::with_name("Foo"))`.

### Level 5 — The editor itself

`src/widgets/markdown_editor/` is a full custom widget. Its style lives in:

- `render.rs` — how glyphs, cursor, selection, and gutter are drawn
- `highlight.rs` — syntect theme mapping for markdown syntax colors
- `mod.rs` — font metrics, line-height, gutter width constants

These are the hot paths — touching them is more involved than styling a button, but the patterns are documented in the file headers.

---

## Part 2 — iced 0.13 crash course

iced is an **Elm-architecture** GUI: your app is a struct, a `Message` enum describes every possible event, `update` mutates the struct in response to messages, and `view` renders the current struct as a tree of widgets. No callbacks, no observables, no mutable widget handles — everything flows in one direction.

### 1. The 4-function contract

Your application exposes four functions to iced:

```rust
impl Coontext {
    fn new() -> Self { /* initial state */ }
    fn title(&self) -> String { /* window title */ }
    fn update(&mut self, msg: Message) -> Task<Message> { /* mutate state */ }
    fn view(&self) -> Element<'_, Message> { /* render state */ }
}
```

Optional hooks:

```rust
fn theme(&self) -> iced::Theme { /* pick theme */ }
fn subscription(&self) -> Subscription<Message> { /* background event streams */ }
```

### 2. The application builder (in `main.rs`)

```rust
iced::application(Coontext::title, Coontext::update, Coontext::view)
    .window(window::Settings { size: Size::new(1200.0, 800.0), ..Default::default() })
    .theme(Coontext::theme)
    .subscription(Coontext::subscription)
    .font(INTER_BYTES)
    .default_font(Font::with_name("Inter"))
    .antialiasing(true)
    .run_with(|| (Coontext::new(), Task::done(Message::InstallMenuBar)))
```

`run_with` takes a closure returning `(State, Task<Message>)` — the initial state plus an optional "fire this message on startup" kickoff.

### 3. Messages and `update`

```rust
#[derive(Debug, Clone)]
pub enum Message {
    NewProject,
    UpdateModalText(String),
    CaptureCompleted(Result<CaptureResult, Arc<CaptureError>>),
    Tick,
}

fn update(&mut self, msg: Message) -> Task<Message> {
    match msg {
        Message::NewProject => {
            self.modal = Some(Modal::NewProject { name: String::new(), path: None });
            Task::none()
        }
        Message::CaptureCompleted(Ok(result)) => {
            self.insert_image_ref(&result.path);
            Task::done(Message::SaveFile)  // chain another message
        }
        Message::CaptureCompleted(Err(e)) => {
            self.toast(ToastKind::Error, format!("Capture failed: {e}"));
            Task::none()
        }
        // ...
    }
}
```

**Key rule:** `Message` must be `Clone` (hence the `Arc<CaptureError>` wrapping in ours — `std::io::Error` isn't `Clone`).

### 4. `Task` — replaces 0.12's `Command`

`Task` is how `update` talks back to the runtime:

```rust
Task::none()                                // do nothing
Task::done(Message::Tick)                   // fire a message next frame
Task::perform(async_op(), Message::DoneOp)  // run an async future, map its output to a Message
Task::batch([task1, task2])                 // run multiple in parallel
widget_id.focus::<Message>()                // focus a text_input
scrollable::snap_to(id, RelativeOffset::END) // scroll a scrollable
```

Example of an async task:

```rust
Message::SaveFile => {
    let path = self.active_file_path().clone();
    let content = self.editor.buffer_text();
    Task::perform(
        async move { tokio::fs::write(&path, content).await.map_err(|e| e.to_string()) },
        Message::SaveFileCompleted,
    )
}
```

### 5. The `view` function and widgets

`view` returns an `Element<'a, Message>` — a retained tree that iced diffs against the previous frame. The widget functions are all in `iced::widget::*`:

**Core primitives:**
```rust
text("Hello")                          // Text
text("Hello").size(20).font(font::BOLD)
button("Click").on_press(Message::Clicked)
container(content).padding(10).center_x(Length::Fill)
row![a, b, c].spacing(8).align_y(Alignment::Center)
column![a, b, c].spacing(12)
Space::with_width(Length::Fill)        // flexible spacer
stack![background, foreground]         // z-stacked overlay
scrollable(content).height(Length::Fill)
mouse_area(content).on_press(Message::ClickOutside)
tooltip(child, text("tip"), tooltip::Position::Bottom)
pick_list(&CHOICES[..], Some(current), Message::Picked)
text_input("placeholder", &self.value).on_input(Message::Edited).on_submit(Message::Done)
checkbox("Enabled", self.enabled).on_toggle(Message::Toggled)
slider(0..=100, self.value, Message::Slid)
image(image::Handle::from_path("foo.png"))
svg(svg::Handle::from_path("icon.svg"))
```

**Layout lengths (the single most important concept):**
```rust
Length::Shrink          // take only what the child needs
Length::Fill            // take all remaining space
Length::FillPortion(3)  // take 3/n of remaining space in a row/column
Length::Fixed(220.0)    // hard pixel width
```

Inside a `row![...]`, elements stack horizontally. Combine `Length::FillPortion(2) + Length::FillPortion(3)` to get a 2:3 split. Use `Space::with_width(Length::Fill)` to push siblings to opposite ends ("flex-between" in CSS terms).

### 6. Styling closures

Every widget with visual chrome (`button`, `container`, `text_input`, `scrollable`, `text`, etc.) has a `.style()` method that takes a closure:

```rust
button("Save")
    .style(|theme: &iced::Theme, status: button::Status| {
        let p = theme.extended_palette();
        button::Style {
            background: Some(p.primary.strong.color.into()),
            text_color: p.primary.strong.text,
            border: iced::Border {
                radius: 6.0.into(),
                color: p.background.strong.color,
                width: 1.0,
            },
            shadow: iced::Shadow {
                color: iced::Color::from_rgba(0.0, 0.0, 0.0, 0.3),
                offset: iced::Vector::new(0.0, 2.0),
                blur_radius: 8.0,
            },
            ..Default::default()
        }
    })
```

`button::Status` has variants `Active`, `Hovered`, `Pressed`, `Disabled` — branch on it to implement hover effects.

### 7. The extended palette (your color vocabulary)

```rust
let p = theme.extended_palette();

p.background.base.color   // main window fill
p.background.base.text    // text on .base
p.background.weak.color   // subtle surface (cards, inputs)
p.background.weak.text
p.background.strong.color // chrome (borders, dividers)
p.background.strong.text

p.primary.base.color      // accent
p.primary.weak.color      // subtle accent (hover background)
p.primary.strong.color    // solid accent (primary buttons)
p.primary.*.text          // contrast text for each tier

p.success.base.*          // semantic greens
p.danger.base.*           // semantic reds
```

**Rule of thumb:** `.base` for large surfaces, `.weak` for subtle affordances, `.strong` for chrome and high-contrast fills. The `.text` field is a pre-computed contrast color — never pair `background.base.color` with `primary.strong.text`, always use the matching `.text` for whatever `.color` you picked.

### 8. Subscriptions — the async event stream

`Subscription` is how external event sources push messages into your app. Examples:

```rust
fn subscription(&self) -> Subscription<Message> {
    Subscription::batch([
        iced::keyboard::on_key_press(|key, mods| match (key, mods) {
            (keyboard::Key::Character(c), mods) if mods.command() && c == "s" =>
                Some(Message::SaveFile),
            _ => None,
        }),
        iced::time::every(Duration::from_secs(5)).map(|_| Message::AutoSave),
        iced::Subscription::run(tray_events_stream),   // bridged mpsc channel
        iced::Subscription::run(hotkey_events_stream),
    ])
}
```

The last two are how `tray-icon` and `global-hotkey` get bridged in — their native channels are wrapped with `iced::stream::channel` to become `Subscription`s.

### 9. Overlays via `stack!`

iced doesn't have absolute positioning, but `stack![a, b, c]` layers children on top of each other in z-order. This is how modals, toasts, and context menus work in Coontext:

```rust
// src/app/mod.rs
let base = match self.view {
    View::Welcome => welcome::view(self),
    View::Editor => editor::view(self),
    View::Settings => settings::view(self),
};

let mut layers = vec![base];
if let Some(modal) = &self.modal {
    layers.push(modal::view(modal));   // drawn over base
}
if !self.toasts.is_empty() {
    layers.push(toast::view(&self.toasts));
}
stack(layers).into()
```

The top layer catches clicks first; to make a layer click-through, don't wrap it in `mouse_area`.

### 10. Custom widgets (the deep end)

When built-in widgets aren't enough, implement `iced::advanced::Widget<Message, Theme, Renderer>`:

```rust
use iced::advanced::{layout, renderer, widget::Tree, Widget};

impl<Message, Theme, Renderer> Widget<Message, Theme, Renderer> for MyWidget<'_, Message>
where
    Renderer: iced::advanced::Renderer,
{
    fn size(&self) -> iced::Size<Length> { /* ... */ }
    fn layout(&self, tree: &mut Tree, renderer: &Renderer, limits: &layout::Limits) -> layout::Node { /* ... */ }
    fn draw(&self, tree: &Tree, renderer: &mut Renderer, theme: &Theme, style: &renderer::Style, layout: layout::Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle) { /* ... */ }
    fn on_event(&mut self, tree: &mut Tree, event: Event, layout: layout::Layout<'_>, cursor: mouse::Cursor, renderer: &Renderer, clipboard: &mut dyn Clipboard, shell: &mut Shell<'_, Message>, viewport: &Rectangle) -> event::Status { /* ... */ }
    fn mouse_interaction(&self, tree: &Tree, layout: layout::Layout<'_>, cursor: mouse::Cursor, viewport: &Rectangle, renderer: &Renderer) -> mouse::Interaction { /* ... */ }
}
```

Look at `src/widgets/markdown_editor/mod.rs` — it's the canonical example in this codebase. `layout` runs once per frame to compute positions, `draw` emits primitives (`renderer.fill_quad`, `renderer.fill_text`), and `on_event` handles keyboard/mouse and writes back to a borrowed `EditorState` through interior mutability.

---

## Part 3 — A minimal "my first theme change" walkthrough

1. **Try a built-in first.** Open Settings in the app and cycle through the themes — they're all functional and show how wide the built-in palette range is.

2. **Make a custom dark accent.** Edit `src/app/theme.rs` → add a variant `CoontextDark` to `AppTheme` → handle it in `to_iced()`:

   ```rust
   AppTheme::CoontextDark => iced::Theme::custom(
       "Coontext Dark".to_string(),
       iced::theme::Palette {
           background: iced::Color::from_rgb(0.08, 0.08, 0.10),
           text:       iced::Color::from_rgb(0.92, 0.92, 0.95),
           primary:    iced::Color::from_rgb(0.95, 0.60, 0.20),  // orange accent
           success:    iced::Color::from_rgb(0.40, 0.85, 0.50),
           danger:     iced::Color::from_rgb(0.95, 0.40, 0.40),
       },
   ),
   ```

   Add it to `ALL` and `label()`, rebuild — every button, toast, sidebar highlight, status bar, modal, and icon picks up the orange accent automatically because every `*_style` function pulls from `theme.extended_palette().primary.*`.

3. **Tweak one widget specifically.** Say you want toolbar buttons to be pill-shaped (fully rounded). Open `src/widgets/toolbar.rs` → find `toolbar_btn_style` → change `radius: 6.0.into()` to `radius: 999.0.into()`. Rebuild. Only the toolbar changed.

4. **Replace an icon.** Drop a new `save.svg` into `assets/icons/ui/save.svg` (keep `stroke="#ffffff"`, 24×24 viewBox). No code change needed — `icons.rs` includes it with `include_bytes!` and iced retints it at runtime.

5. **Add a new font.** Drop `MyFont.ttf` in `assets/fonts/`, then in `main.rs`:

   ```rust
   const MY_FONT_BYTES: &[u8] = include_bytes!("../assets/fonts/MyFont.ttf");
   // ...
   .font(MY_FONT_BYTES)
   .default_font(Font::with_name("MyFont"))
   ```

---

## Canonical references to keep open while working

- **iced 0.13 docs:** https://docs.rs/iced/0.13 — every widget, every style struct, `advanced::Widget` trait.
- **iced examples repo:** https://github.com/iced-rs/iced/tree/0.13/examples — the `editor`, `styling`, `custom_widget`, `stopwatch`, and `todos` examples are the most relevant.
- **In-repo references:**
  - `src/widgets/toolbar.rs` — smallest, cleanest `button` + `tooltip` + custom style example
  - `src/widgets/modal.rs` — `stack` overlay + `mouse_area` backdrop + multi-variant card
  - `src/views/editor.rs` — pure composition, no state, shows how to nest `row!/column!/horizontal_split`
  - `src/widgets/markdown_editor/mod.rs` — full `iced::advanced::Widget` implementation

The entire app follows one rule: **no hard-coded colors in widget code** — always go through `theme.extended_palette()`. If you stick to that, your custom palette will propagate cleanly across the whole UI with a single edit to `theme.rs`.
