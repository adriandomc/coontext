# Roadmap

This document tracks the path from the current pre-release (`0.1.x`) to a
stable `1.0.0`. Items are grouped by milestone. The list is aspirational —
dates are intentionally absent, and priorities can shift as real users show
up with real needs.

For shipped work, see [`CHANGELOG.md`](./CHANGELOG.md). For how to help,
see [`CONTRIBUTING.md`](./CONTRIBUTING.md).

## Current milestone

> **`v0.2.0` — Cross-platform validation.**
> Coontext currently only has real-hardware coverage on macOS 26.4. The
> Linux and Windows builds compile in CI but have never been exercised on
> actual machines. The goal of this milestone is to fix whatever turns up
> on Ubuntu and Windows 11, produce proper installers for all three
> platforms, and stop treating non-macOS as a "probably works" story.

## `v0.2.0` — Cross-platform validation

- [ ] Run Coontext on **Ubuntu 24.04** (GNOME / Wayland) on real hardware,
      not just CI. Fix whatever breaks.
- [ ] Run Coontext on **Windows 11** on real hardware. Fix whatever breaks.
- [ ] Verify the tray icon renders correctly on each platform's menu bar /
      system tray.
- [ ] Verify the global-hotkey registration works on all three platforms
      (Wayland is the scary one).
- [ ] Verify the region-capture backends (`screencapture`,
      `gnome-screenshot`/`spectacle`/`scrot`, Windows Snipping) all behave
      the way the code assumes.
- [ ] Produce a **universal macOS binary** by merging `aarch64-apple-darwin`
      and `x86_64-apple-darwin` builds with `lipo`.
- [ ] Wire `scripts/build-macos-app.sh` into the release workflow so tags
      publish a proper `.app` bundle, not a bare binary.
- [ ] Publish an **`.AppImage`** for Linux.
- [ ] Publish an **`.msi`** (or at minimum a zipped `.exe` with a short
      install guide) for Windows.
- [ ] Document per-platform install paths in the README.
- [ ] **Catch up on the runtime-critical dependencies held from the
      first Dependabot wave** — these were deferred because they
      change behavior in code paths that need real-hardware validation
      on Linux and Windows:
  - [ ] `notify` 6.1 → 8.x (file-system watcher, `src/services/watcher.rs`)
  - [ ] `tray-icon` 0.17 → 0.22 (system tray on all three platforms)
  - [ ] `global-hotkey` 0.6 → 0.7 (global keyboard shortcuts; verify
        the `Box::leak` workaround in `src/services/shortcuts.rs` is
        still needed)

## `v0.3.0` — Distribution

- [ ] **macOS code signing** with a Developer ID Application certificate.
- [ ] **macOS notarization** so Gatekeeper doesn't warn on first launch.
- [ ] **Windows code signing** if SmartScreen reputation building is
      feasible (this is a chicken-and-egg problem for solo projects —
      research the options).
- [ ] Update the release GitHub Actions workflow to sign artifacts as part
      of the tag build, not as a manual step.
- [ ] Publish the first **official GitHub Release** with screenshots, a
      short demo GIF, and a link to the changelog.
- [ ] Investigate distribution via **Homebrew tap**, **Snap**, and the
      **AUR** (Arch User Repository). Pick one or two, not all three.

## `v0.4.0` — Editor maturity

- [ ] **Find / replace** — `Cmd+F` for find, `Cmd+Opt+F` for replace. Case
      sensitivity and whole-word toggles. Match count in the search bar.
- [ ] **Customizable keyboard shortcuts** — a new section in Settings,
      persisted via the config file. Warn on conflicting bindings.
- [ ] **Drag-and-drop image insertion** into the editor from the OS file
      manager. Image ends up in the same per-note directory as captured
      screenshots, and a markdown reference is inserted at the drop point.
- [ ] **Settings UI completeness** — editor font size, default indent
      width, line numbers toggle, default capture format (PNG / JPEG).
- [ ] **Markdown table editing helpers** — `Tab` to next cell, auto-align
      on edit, insert / delete row / column commands.

## `v0.5.0` — Feature parity polish

Features that competing tools (Bear, Notable, Obsidian, etc.) ship and
that Coontext users will miss once they start daily-driving it.

- [ ] **Image zoom in preview** — click an inline image to open a zoom
      overlay, not a new OS window.
- [ ] **Clickable links** in the rendered markdown preview (open in the
      user's default browser).
- [ ] **Wiki-style `[[note-name]]` backlinks** between notes in the same
      project. Autocomplete on `[[`.
- [ ] **Search across all notes in a project**, not just the active file.

## `v0.6.0` — Bug bash + docs

- [ ] Triage and fix bugs reported by real users (this is the first
      milestone where "real users" is an assumption rather than a hope).
- [ ] **User-facing documentation** — either a `docs/` folder with
      how-to guides and a tutorial, or a GitHub Pages site.
- [ ] **Video walkthroughs** for the README — a 60-second demo and a
      3-minute "getting started" walkthrough.
- [ ] **Accessibility audit** — keyboard-only navigation, screen reader
      compatibility (to the extent `iced` supports it), color contrast
      on both themes.

## `v1.0.0` — Stability promise

The version where Coontext stops being "probably works" and starts being
"supported software."

- [ ] From this point on, **breaking changes require a major version
      bump**. `0.x` ➝ `1.x` ➝ `2.x`.
- [ ] The **config schema is frozen** — or, if it must change, a
      migration path runs automatically on first launch after upgrade.
- [ ] **Public API** (if any is exposed — e.g., a CLI flag set, an
      integration hook, a plugin interface) is documented and versioned.
- [ ] **Deprecation policy** is documented: how long deprecated features
      keep working, how they're announced, how users migrate.
- [ ] Every item checked off in the milestones above.

---

Have an idea that isn't on this list? Open an issue with the
`enhancement` label — the roadmap is meant to be guidance, not a
straitjacket.
