# Icon assets

Everything visual in Coontext lives in this directory. All files are embedded
into the binary at compile time via `include_bytes!`, so to replace any of
them: drop a new file with the **same name** over the old one and rebuild
(`cargo build --release` or `./scripts/build-macos-app.sh`).

## 1. App icon

The icon shown in the Dock, Finder, Launchpad, Spotlight, and Cmd-Tab.

| File               | Format        | Used by                                          |
|--------------------|---------------|--------------------------------------------------|
| `icon.png`         | PNG 1024×1024 | Source master. All other sizes are derived.      |
| `icon.icns`        | Apple ICNS    | macOS `.app` bundles (Finder, Dock, Launchpad).  |
| `icon.ico`         | Windows ICO   | Windows `.exe` resource.                         |

### Design spec

| Property          | Value                                                                 |
|-------------------|-----------------------------------------------------------------------|
| **Master size**   | 1024 × 1024 pixels                                                    |
| **Format**        | PNG, 8-bit RGBA, transparent background                               |
| **Shape**         | Rounded square (~18% corner radius, macOS "squircle" is ideal)        |
| **Padding**       | ~12% transparent margin on all sides (macOS crops flush otherwise)    |
| **Color depth**   | Full color, no greyscale-only restriction                             |
| **Legibility**    | Must be recognizable at 16×16 — avoid tiny details                    |

### Rebuilding the derivative formats

After you drop a new `icon.png`, regenerate `icon.icns` (macOS) and `icon.ico`
(Windows) with:

```bash
# From the repo root:
cd assets/icons

# macOS .icns — needs the built-in `sips` and `iconutil`
mkdir -p icon.iconset
sips -z 16 16     icon.png --out icon.iconset/icon_16x16.png
sips -z 32 32     icon.png --out icon.iconset/icon_16x16@2x.png
sips -z 32 32     icon.png --out icon.iconset/icon_32x32.png
sips -z 64 64     icon.png --out icon.iconset/icon_32x32@2x.png
sips -z 128 128   icon.png --out icon.iconset/icon_128x128.png
sips -z 256 256   icon.png --out icon.iconset/icon_128x128@2x.png
sips -z 256 256   icon.png --out icon.iconset/icon_256x256.png
sips -z 512 512   icon.png --out icon.iconset/icon_256x256@2x.png
sips -z 512 512   icon.png --out icon.iconset/icon_512x512.png
cp icon.png       icon.iconset/icon_512x512@2x.png
iconutil -c icns icon.iconset -o icon.icns
rm -rf icon.iconset

# Windows .ico — needs Python + Pillow
python3 -c "from PIL import Image; Image.open('icon.png').save('icon.ico', sizes=[(16,16),(32,32),(48,48),(64,64),(128,128),(256,256)])"
```

## 2. Menu bar (tray) icons

Shown in the macOS menu bar, Windows system tray, Linux status area.

| File                      | Size   | State                              |
|---------------------------|--------|------------------------------------|
| `tray-icon.png`           | 44×44  | Default (light mode = dark glyph)  |
| `tray-icon-dark.png`      | 44×44  | Dark mode (dark mode = light glyph)|
| `tray-icon-active.png`    | 44×44  | Highlighted / capturing state      |

### Design spec

| Property        | Value                                                                       |
|-----------------|-----------------------------------------------------------------------------|
| **Master size** | 44 × 44 pixels (22pt × 22pt at @2x retina)                                  |
| **Format**      | PNG, 8-bit RGBA, transparent background                                     |
| **Style**       | Monochrome silhouette, ideally a "template image"                           |
| **Padding**     | ~4px transparent margin so it doesn't kiss the menu bar edges               |
| **Legibility**  | Readable at 22×22; keep strokes ≥ 2px at 44×44                              |

> On macOS, menu-bar icons should ideally be **template images** (pure black
> with alpha, no color) so the system can automatically tint them for the
> current appearance. If you ship a colorful tray icon it'll look the same
> in both light and dark mode, which isn't always what you want.

## 3. UI icons (inside the app)

All live under `assets/icons/ui/` as single-color SVGs. They're consumed by
`src/widgets/icons.rs` which loads them via `include_bytes!` and renders them
with iced's `svg` widget, re-tinting at runtime via `Style::color`.

### Design spec

| Property         | Value                                                                |
|------------------|----------------------------------------------------------------------|
| **Size**         | 24 × 24 viewBox (the rendered pixel size is set at the call site)    |
| **Format**       | SVG 1.1, single `<svg>` root                                         |
| **Color**        | One color for everything — use `#ffffff` (white)                     |
| **Style**        | Outline / line art. No filled shapes unless semantically necessary.  |
| **Stroke width** | 1.75 px (or 2 px for very small elements like `plus`, `more`)        |
| **Line caps**    | `stroke-linecap="round" stroke-linejoin="round"`                     |
| **Fill**         | `fill="none"` on the `<svg>` root, except for tiny filled dots       |

### How tinting works

At runtime `src/widgets/icons.rs` calls `Svg::new(...).style(|theme| Style { color: Some(theme.text_color) })`. The iced SVG renderer replaces every
opaque pixel in the rasterized icon with the given color, preserving alpha.
This means:

- **White (#ffffff)** is the correct source color — it multiplies cleanly to
  any target color.
- Black stays black (0 × anything = 0), so do **not** use `#000000`.
- Partial transparency is preserved, so anti-aliasing still works.

### Current icon list

| File                     | Used in              | What it represents                 |
|--------------------------|----------------------|------------------------------------|
| `capture-region.svg`     | Editor toolbar       | Selection capture (L-brackets)     |
| `capture-screen.svg`     | Editor toolbar       | Full-screen capture (monitor)      |
| `capture-window.svg`     | Editor toolbar       | Window capture (titlebar window)   |
| `save.svg`               | Editor toolbar       | Save file (floppy disk)            |
| `preview.svg`            | Editor toolbar       | Toggle preview pane (eye)          |
| `settings.svg`           | Editor toolbar       | Open settings (gear)               |
| `plus.svg`               | Sidebar header       | New file (+)                       |
| `more.svg`               | Sidebar file row     | Rename / actions menu (⋯)          |
| `folder.svg`             | Welcome view         | Open existing project              |
| `folder-plus.svg`        | Welcome view         | Create new project                 |
| `file-plus.svg`          | (reserved)           | New file placeholder               |
| `chevron-left.svg`       | Sidebar footer       | Back / close project               |
| `camera.svg`             | Sidebar gallery      | "Capturas" section header          |

### Adding a new UI icon

1. Drop a new SVG into `assets/icons/ui/` with the design spec above.
2. Add a line in `src/widgets/icons.rs`:
   ```rust
   icon_handle!(MY_ICON, "my-icon.svg");
   ```
3. Add a variant to the `Icon` enum:
   ```rust
   pub enum Icon {
       // ...
       MyIcon,
   }
   ```
4. Add a match arm to `handle_for`:
   ```rust
   Icon::MyIcon => MY_ICON.clone(),
   ```
5. Use it in any view:
   ```rust
   icon(Icon::MyIcon, 16.0)
   ```

## 4. Recommendations for designing your own set

- **Start from Feather Icons, Lucide, or Tabler** — they're free, MIT
  licensed, and already match the 24×24 / 1.75 stroke style. You can copy
  their SVGs verbatim and swap `stroke="currentColor"` for `stroke="#ffffff"`.
- **Keep the visual weight consistent** across icons. All outline, or all
  filled — don't mix.
- **Test at 16×16** (the smallest size used in the toolbar) before shipping.
  Things that look clean at 48×48 become mush at 16×16.
- **Don't add multiple colors** to UI icons — the tinting pipeline only
  recolors pixels to a single value, so multicolor SVGs all end up monochrome
  anyway.
- **For the app icon**, don't worry about these restrictions. That one is
  rendered as a raster PNG with full color.
