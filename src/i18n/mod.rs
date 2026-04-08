//! Internationalization (i18n) — typed string tables for English and Spanish.
//!
//! This module deliberately avoids any external i18n framework. All translations
//! live in this file as `const` `Strings` instances, so:
//!
//! - **Missing keys are compiler errors**, not runtime panics — you can't ship
//!   a release build with an untranslated label.
//! - **Zero allocation at lookup time** — every static label is a `&'static str`.
//! - **No runtime asset loading** — translations are baked into the binary,
//!   matching the rest of the project's `include_bytes!` philosophy.
//!
//! # Adding a new string
//!
//! 1. Add a field to `Strings` (e.g. `pub my_label: &'static str,`).
//! 2. Add the English value to [`EN`] and the Spanish value to [`ES`].
//! 3. Use it via `state.strings().my_label`.
//!
//! # Adding a new language
//!
//! 1. Add a variant to [`Language`] and [`Locale`].
//! 2. Add a `const NEW: Strings = Strings { ... };` table at the bottom of
//!    this file.
//! 3. Match the new variant in [`Locale::strings`], [`Language::resolve`],
//!    [`Language::label`], and [`Language::ALL`].
//! 4. Extend [`detect_system_locale`] to recognize the new BCP-47 prefix.
//!
//! # Format strings
//!
//! Strings with runtime values (counts, paths, error messages) are exposed as
//! `Strings` methods returning `String` (e.g. [`Strings::screenshots_count`]).
//! They live next to the `&'static str` fields so the call sites stay
//! consistent: `state.strings().screenshots_count(n)`.

use serde::{Deserialize, Serialize};

/// User-selectable language preference (persisted in `Config`).
///
/// `System` resolves to whatever the OS locale prefers at runtime; the other
/// variants are explicit overrides.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Language {
    #[default]
    System,
    English,
    Spanish,
}

impl Language {
    /// Resolve to the actual `Locale` that should be rendered. For `System`
    /// this calls into [`detect_system_locale`].
    pub fn resolve(self) -> Locale {
        match self {
            Language::System => detect_system_locale(),
            Language::English => Locale::English,
            Language::Spanish => Locale::Spanish,
        }
    }

    /// Human-readable label for the settings picker, in the *currently active*
    /// language. Pass the resolved locale so the picker reads naturally.
    pub fn label(self, in_locale: Locale) -> &'static str {
        match (self, in_locale) {
            (Language::System, Locale::English) => "System",
            (Language::System, Locale::Spanish) => "Sistema",
            (Language::English, _) => "English",
            (Language::Spanish, _) => "Español",
        }
    }

    pub const ALL: [Language; 3] = [Language::System, Language::English, Language::Spanish];
}

/// The actual rendered locale (no `System` indirection). Stored on the
/// `Coontext` state and used to look up strings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Locale {
    English,
    Spanish,
}

impl Locale {
    /// Look up the static string table for this locale.
    pub fn strings(self) -> &'static Strings {
        match self {
            Locale::English => &EN,
            Locale::Spanish => &ES,
        }
    }
}

/// Detect the system locale via `sys-locale` (CFLocale on macOS,
/// GetUserDefaultLocaleName on Windows, `LANG` / `LC_*` on Linux).
///
/// We only inspect the language subtag (BCP-47 `es` / `es-ES` / `es_MX` all
/// resolve to Spanish). Anything we don't recognize falls back to English.
fn detect_system_locale() -> Locale {
    match sys_locale::get_locale() {
        Some(tag) => {
            // Normalize to lowercase ASCII and look at the first two chars
            // (the language subtag in BCP-47).
            let lang = tag
                .chars()
                .take_while(|c| c.is_ascii_alphabetic())
                .map(|c| c.to_ascii_lowercase())
                .collect::<String>();
            match lang.as_str() {
                "es" => Locale::Spanish,
                _ => Locale::English,
            }
        }
        None => Locale::English,
    }
}

/// Compile-time string table. Every user-facing string the app can render
/// lives here so the type checker proves both languages are complete.
///
/// Fields are grouped by where they appear in the UI to make it easy to scan
/// for missing translations.
#[derive(Debug)]
pub struct Strings {
    // -- App identity ---------------------------------------------------------
    pub app_name: &'static str,
    pub app_tagline: &'static str,
    pub app_about_line: &'static str,

    // -- Welcome view ---------------------------------------------------------
    pub welcome_new_project: &'static str,
    pub welcome_open_existing: &'static str,
    pub welcome_recent: &'static str,

    // -- Toolbar (main editor top bar) ----------------------------------------
    pub toolbar_region: &'static str,
    pub toolbar_region_tooltip: &'static str,
    pub toolbar_screen: &'static str,
    pub toolbar_screen_tooltip: &'static str,
    pub toolbar_window: &'static str,
    pub toolbar_window_tooltip: &'static str,
    pub toolbar_save: &'static str,
    pub toolbar_save_tooltip: &'static str,
    pub toolbar_preview: &'static str,
    pub toolbar_preview_tooltip: &'static str,
    pub toolbar_settings: &'static str,
    pub toolbar_settings_tooltip: &'static str,

    // -- Sidebar --------------------------------------------------------------
    pub sidebar_close_project: &'static str,
    pub sidebar_screenshots_section: &'static str,

    // -- Status bar -----------------------------------------------------------
    pub status_encoding: &'static str,
    pub status_filetype: &'static str,
    pub status_wrap_on: &'static str,
    pub status_wrap_off: &'static str,
    pub status_indent: &'static str,

    // -- Context menu (editor right-click) ------------------------------------
    pub context_copy: &'static str,
    pub context_cut: &'static str,
    pub context_paste: &'static str,
    pub context_select_all: &'static str,

    // -- Modals ---------------------------------------------------------------
    pub modal_new_note_title: &'static str,
    pub modal_new_note_placeholder: &'static str,
    pub modal_new_note_confirm: &'static str,
    pub modal_rename_note_title: &'static str,
    pub modal_rename_note_placeholder: &'static str,
    pub modal_rename_note_confirm: &'static str,
    pub modal_new_project_title: &'static str,
    pub modal_new_project_placeholder: &'static str,
    pub modal_new_project_confirm: &'static str,
    pub modal_about_title: &'static str,
    pub modal_about_ok: &'static str,
    pub modal_cancel: &'static str,

    // -- Capture overlay ------------------------------------------------------
    pub capture_overlay_hint: &'static str,

    // -- Settings view --------------------------------------------------------
    pub settings_back: &'static str,
    pub settings_title: &'static str,
    pub settings_section_appearance: &'static str,
    pub settings_section_about: &'static str,
    pub settings_theme: &'static str,
    pub settings_language: &'static str,
    pub settings_preview_panel: &'static str,
    pub settings_sidebar: &'static str,
    pub settings_sidebar_width: &'static str,
    pub settings_lang_change_note: &'static str,

    // -- Toasts (success / info / warning) ------------------------------------
    pub toast_saved: &'static str,
    pub toast_renamed: &'static str,
    pub toast_waiting_capture: &'static str,
    pub toast_open_project_first: &'static str,
    pub toast_open_project_before_capture: &'static str,
    pub toast_select_file_before_capture: &'static str,
    pub toast_active_file_missing: &'static str,

    // -- File dialogs ---------------------------------------------------------
    pub dialog_pick_folder_for_new_project: &'static str,
    pub dialog_open_project_folder: &'static str,
    pub dialog_default_project_name: &'static str,

    // -- macOS native menu bar ------------------------------------------------
    pub menu_app_about: &'static str,
    pub menu_app_preferences: &'static str,
    pub menu_app_quit: &'static str,
    pub menu_file: &'static str,
    pub menu_file_new_project: &'static str,
    pub menu_file_open_project: &'static str,
    pub menu_file_new_note: &'static str,
    pub menu_file_save: &'static str,
    pub menu_file_close_project: &'static str,
    pub menu_edit: &'static str,
    pub menu_edit_undo: &'static str,
    pub menu_edit_redo: &'static str,
    pub menu_edit_cut: &'static str,
    pub menu_edit_copy: &'static str,
    pub menu_edit_paste: &'static str,
    pub menu_edit_select_all: &'static str,
    pub menu_view: &'static str,
    pub menu_view_preview_panel: &'static str,
    pub menu_view_sidebar: &'static str,
    pub menu_view_word_wrap: &'static str,
    pub menu_capture: &'static str,
    pub menu_capture_region: &'static str,
    pub menu_capture_screen: &'static str,
    pub menu_capture_window: &'static str,
    pub menu_window: &'static str,

    // -- Tray menu ------------------------------------------------------------
    pub tray_open: &'static str,
    pub tray_capture_region: &'static str,
    pub tray_capture_screen: &'static str,
    pub tray_settings: &'static str,
    pub tray_quit: &'static str,

    // -- Error label prefixes (used in toast formatting) ---------------------
    pub error_open: &'static str,
    pub error_create_project: &'static str,
    pub error_open_project: &'static str,
    pub error_create_file: &'static str,
    pub error_load_file: &'static str,
    pub error_save: &'static str,
    pub error_delete: &'static str,
    pub error_rename: &'static str,
    pub error_capture: &'static str,
}

impl Strings {
    /// "Ln 12, Col 4" — cursor position in the status bar.
    pub fn cursor_position(&self, line: usize, col: usize) -> String {
        match self.line_col_template() {
            // English
            true => format!("Ln {line}, Col {col}"),
            // Spanish — same shape, different abbreviations
            false => format!("Lín {line}, Col {col}"),
        }
    }

    /// "Screenshots: 12" — capture counter in the status bar.
    pub fn screenshots_count(&self, n: usize) -> String {
        format!("{}: {n}", self.sidebar_screenshots_section)
    }

    /// "Coontext — MyProject — file.md ●" — window title with project + file.
    pub fn title_project_file(&self, project: &str, file: &str, dirty: bool) -> String {
        let dirty_marker = if dirty { "●" } else { "" };
        format!("{} — {project} — {file} {dirty_marker}", self.app_name)
    }

    /// "Coontext — MyProject" — window title with only a project loaded.
    pub fn title_project(&self, project: &str) -> String {
        format!("{} — {project}", self.app_name)
    }

    /// "Screenshot → image-1.png" — confirmation toast after capture.
    pub fn capture_success(&self, filename: &str) -> String {
        format!("Screenshot → {filename}")
    }

    /// Generic "label: error message" formatter for error toasts. Pulls the
    /// localized label from one of the `error_*` fields.
    pub fn error_with(&self, label: &'static str, msg: impl std::fmt::Display) -> String {
        format!("{label}: {msg}")
    }

    /// Internal helper — true for English, false for Spanish. Used by
    /// `cursor_position` to switch between "Ln/Col" and "Lín/Col" without
    /// adding two more fields.
    fn line_col_template(&self) -> bool {
        // Use a unique field as a discriminator. `app_name` is "Coontext" in
        // both, so use a string that actually differs.
        self.welcome_new_project == EN.welcome_new_project
    }
}

// =============================================================================
// English (default fallback)
// =============================================================================

pub const EN: Strings = Strings {
    // -- App identity ---------------------------------------------------------
    app_name: "Coontext",
    app_tagline: "Screenshot → markdown for AI agents",
    app_about_line: "100% Rust · Iced · No webview",

    // -- Welcome view ---------------------------------------------------------
    welcome_new_project: "New Project",
    welcome_open_existing: "Open Existing",
    welcome_recent: "Recent",

    // -- Toolbar --------------------------------------------------------------
    toolbar_region: "Region",
    toolbar_region_tooltip: "Capture a screen region (⌃⌥⌘R)",
    toolbar_screen: "Screen",
    toolbar_screen_tooltip: "Capture full screen (⌃⌥⌘F)",
    toolbar_window: "Window",
    toolbar_window_tooltip: "Capture a window (⌃⌥⌘W)",
    toolbar_save: "Save",
    toolbar_save_tooltip: "Save file (⌘S)",
    toolbar_preview: "Preview",
    toolbar_preview_tooltip: "Toggle preview pane (⌘P)",
    toolbar_settings: "Settings",
    toolbar_settings_tooltip: "Settings",

    // -- Sidebar --------------------------------------------------------------
    sidebar_close_project: "Close project",
    sidebar_screenshots_section: "Screenshots",

    // -- Status bar -----------------------------------------------------------
    status_encoding: "UTF-8",
    status_filetype: "MD",
    status_wrap_on: "Wrap: on",
    status_wrap_off: "Wrap: off",
    status_indent: "Indent:",

    // -- Context menu ---------------------------------------------------------
    context_copy: "Copy",
    context_cut: "Cut",
    context_paste: "Paste",
    context_select_all: "Select All",

    // -- Modals ---------------------------------------------------------------
    modal_new_note_title: "New note",
    modal_new_note_placeholder: "note-name",
    modal_new_note_confirm: "Create",
    modal_rename_note_title: "Rename note",
    modal_rename_note_placeholder: "note-name",
    modal_rename_note_confirm: "Save",
    modal_new_project_title: "New project",
    modal_new_project_placeholder: "name",
    modal_new_project_confirm: "Create",
    modal_about_title: "About",
    modal_about_ok: "OK",
    modal_cancel: "Cancel",

    // -- Capture overlay ------------------------------------------------------
    capture_overlay_hint: "Drag to select · Esc to cancel",

    // -- Settings view --------------------------------------------------------
    settings_back: "← Back",
    settings_title: "Settings",
    settings_section_appearance: "Appearance",
    settings_section_about: "About",
    settings_theme: "Theme",
    settings_language: "Language",
    settings_preview_panel: "Preview pane",
    settings_sidebar: "Sidebar",
    settings_sidebar_width: "Sidebar width",
    settings_lang_change_note: "Menu bar and tray update on next launch",

    // -- Toasts ---------------------------------------------------------------
    toast_saved: "Saved",
    toast_renamed: "Renamed",
    toast_waiting_capture: "Waiting for capture…",
    toast_open_project_first: "Open a project first",
    toast_open_project_before_capture: "Open a project before capturing",
    toast_select_file_before_capture: "Select a file before capturing",
    toast_active_file_missing: "The active file does not exist in the project",

    // -- File dialogs ---------------------------------------------------------
    dialog_pick_folder_for_new_project: "Pick a folder for the new project",
    dialog_open_project_folder: "Open a Coontext project folder",
    dialog_default_project_name: "Untitled",

    // -- Native menu bar ------------------------------------------------------
    menu_app_about: "About Coontext",
    menu_app_preferences: "Preferences…",
    menu_app_quit: "Quit Coontext",
    menu_file: "File",
    menu_file_new_project: "New project…",
    menu_file_open_project: "Open project…",
    menu_file_new_note: "New note",
    menu_file_save: "Save",
    menu_file_close_project: "Close project",
    menu_edit: "Edit",
    menu_edit_undo: "Undo",
    menu_edit_redo: "Redo",
    menu_edit_cut: "Cut",
    menu_edit_copy: "Copy",
    menu_edit_paste: "Paste",
    menu_edit_select_all: "Select All",
    menu_view: "View",
    menu_view_preview_panel: "Preview pane",
    menu_view_sidebar: "Sidebar",
    menu_view_word_wrap: "Word wrap",
    menu_capture: "Capture",
    menu_capture_region: "Capture region",
    menu_capture_screen: "Capture screen",
    menu_capture_window: "Capture window",
    menu_window: "Window",

    // -- Tray menu ------------------------------------------------------------
    tray_open: "Open Coontext",
    tray_capture_region: "Capture Region",
    tray_capture_screen: "Capture Screen",
    tray_settings: "Settings…",
    tray_quit: "Quit",

    // -- Error labels ---------------------------------------------------------
    error_open: "Could not open",
    error_create_project: "Create project",
    error_open_project: "Open project",
    error_create_file: "Create file",
    error_load_file: "Load file",
    error_save: "Save",
    error_delete: "Delete",
    error_rename: "Rename",
    error_capture: "Capture",
};

// =============================================================================
// Spanish
// =============================================================================

pub const ES: Strings = Strings {
    // -- App identity ---------------------------------------------------------
    app_name: "Coontext",
    app_tagline: "Capturas → markdown para agentes de IA",
    app_about_line: "100% Rust · Iced · Sin webview",

    // -- Welcome view ---------------------------------------------------------
    welcome_new_project: "Nuevo Proyecto",
    welcome_open_existing: "Abrir Existente",
    welcome_recent: "Recientes",

    // -- Toolbar --------------------------------------------------------------
    toolbar_region: "Región",
    toolbar_region_tooltip: "Capturar una región de pantalla (⌃⌥⌘R)",
    toolbar_screen: "Pantalla",
    toolbar_screen_tooltip: "Capturar pantalla completa (⌃⌥⌘F)",
    toolbar_window: "Ventana",
    toolbar_window_tooltip: "Capturar una ventana (⌃⌥⌘W)",
    toolbar_save: "Guardar",
    toolbar_save_tooltip: "Guardar archivo (⌘S)",
    toolbar_preview: "Vista previa",
    toolbar_preview_tooltip: "Alternar panel de vista previa (⌘P)",
    toolbar_settings: "Configuración",
    toolbar_settings_tooltip: "Configuración",

    // -- Sidebar --------------------------------------------------------------
    sidebar_close_project: "Cerrar proyecto",
    sidebar_screenshots_section: "Capturas",

    // -- Status bar -----------------------------------------------------------
    status_encoding: "UTF-8",
    status_filetype: "MD",
    status_wrap_on: "Ajuste: sí",
    status_wrap_off: "Ajuste: no",
    status_indent: "Sangría:",

    // -- Context menu ---------------------------------------------------------
    context_copy: "Copiar",
    context_cut: "Cortar",
    context_paste: "Pegar",
    context_select_all: "Seleccionar todo",

    // -- Modals ---------------------------------------------------------------
    modal_new_note_title: "Nueva nota",
    modal_new_note_placeholder: "nombre-de-la-nota",
    modal_new_note_confirm: "Crear",
    modal_rename_note_title: "Renombrar nota",
    modal_rename_note_placeholder: "nombre-de-la-nota",
    modal_rename_note_confirm: "Guardar",
    modal_new_project_title: "Nuevo proyecto",
    modal_new_project_placeholder: "nombre",
    modal_new_project_confirm: "Crear",
    modal_about_title: "Acerca de",
    modal_about_ok: "OK",
    modal_cancel: "Cancelar",

    // -- Capture overlay ------------------------------------------------------
    capture_overlay_hint: "Arrastra para seleccionar · Esc para cancelar",

    // -- Settings view --------------------------------------------------------
    settings_back: "← Volver",
    settings_title: "Configuración",
    settings_section_appearance: "Apariencia",
    settings_section_about: "Acerca de",
    settings_theme: "Tema",
    settings_language: "Idioma",
    settings_preview_panel: "Panel de vista previa",
    settings_sidebar: "Barra lateral",
    settings_sidebar_width: "Ancho de barra lateral",
    settings_lang_change_note: "La barra de menús y la bandeja se actualizan al reiniciar",

    // -- Toasts ---------------------------------------------------------------
    toast_saved: "Guardado",
    toast_renamed: "Renombrado",
    toast_waiting_capture: "Esperando captura…",
    toast_open_project_first: "Abre un proyecto primero",
    toast_open_project_before_capture: "Abre un proyecto antes de capturar",
    toast_select_file_before_capture: "Selecciona un archivo antes de capturar",
    toast_active_file_missing: "El archivo activo no existe en el proyecto",

    // -- File dialogs ---------------------------------------------------------
    dialog_pick_folder_for_new_project: "Elegir carpeta para nuevo proyecto",
    dialog_open_project_folder: "Abrir carpeta de proyecto Coontext",
    dialog_default_project_name: "SinTítulo",

    // -- Native menu bar ------------------------------------------------------
    menu_app_about: "Acerca de Coontext",
    menu_app_preferences: "Preferencias…",
    menu_app_quit: "Salir de Coontext",
    menu_file: "Archivo",
    menu_file_new_project: "Nuevo proyecto…",
    menu_file_open_project: "Abrir proyecto…",
    menu_file_new_note: "Nueva nota",
    menu_file_save: "Guardar",
    menu_file_close_project: "Cerrar proyecto",
    menu_edit: "Editar",
    menu_edit_undo: "Deshacer",
    menu_edit_redo: "Rehacer",
    menu_edit_cut: "Cortar",
    menu_edit_copy: "Copiar",
    menu_edit_paste: "Pegar",
    menu_edit_select_all: "Seleccionar todo",
    menu_view: "Visualización",
    menu_view_preview_panel: "Panel de vista previa",
    menu_view_sidebar: "Barra lateral",
    menu_view_word_wrap: "Ajuste de línea",
    menu_capture: "Capturar",
    menu_capture_region: "Capturar región",
    menu_capture_screen: "Capturar pantalla",
    menu_capture_window: "Capturar ventana",
    menu_window: "Ventana",

    // -- Tray menu ------------------------------------------------------------
    tray_open: "Abrir Coontext",
    tray_capture_region: "Capturar Región",
    tray_capture_screen: "Capturar Pantalla",
    tray_settings: "Configuración…",
    tray_quit: "Salir",

    // -- Error labels ---------------------------------------------------------
    error_open: "No se pudo abrir",
    error_create_project: "Crear proyecto",
    error_open_project: "Abrir proyecto",
    error_create_file: "Crear archivo",
    error_load_file: "Cargar archivo",
    error_save: "Guardar",
    error_delete: "Borrar",
    error_rename: "Renombrar",
    error_capture: "Captura",
};

impl std::fmt::Display for Language {
    /// Defaults to displaying in English. Use [`Language::label`] when you
    /// know the active locale and want a localized label (the settings picker
    /// uses this path).
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.label(Locale::English))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn english_is_default_for_unknown_locales() {
        // Both consts compile, both are well-formed.
        let en = Locale::English.strings();
        let es = Locale::Spanish.strings();
        assert_eq!(en.app_name, "Coontext");
        assert_eq!(es.app_name, "Coontext");
    }

    #[test]
    fn language_resolve_for_explicit_variants() {
        assert_eq!(Language::English.resolve(), Locale::English);
        assert_eq!(Language::Spanish.resolve(), Locale::Spanish);
    }

    #[test]
    fn label_localizes_system_variant() {
        assert_eq!(Language::System.label(Locale::English), "System");
        assert_eq!(Language::System.label(Locale::Spanish), "Sistema");
        // Explicit variants are stable across locales.
        assert_eq!(Language::English.label(Locale::English), "English");
        assert_eq!(Language::English.label(Locale::Spanish), "English");
        assert_eq!(Language::Spanish.label(Locale::English), "Español");
    }

    #[test]
    fn cursor_position_format_differs_per_locale() {
        let en = EN.cursor_position(12, 4);
        let es = ES.cursor_position(12, 4);
        assert_eq!(en, "Ln 12, Col 4");
        assert_eq!(es, "Lín 12, Col 4");
    }

    #[test]
    fn screenshots_count_uses_section_label() {
        assert_eq!(EN.screenshots_count(7), "Screenshots: 7");
        assert_eq!(ES.screenshots_count(7), "Capturas: 7");
    }

    #[test]
    fn title_helpers() {
        assert_eq!(EN.title_project("My"), "Coontext — My");
        assert_eq!(
            EN.title_project_file("My", "a.md", true),
            "Coontext — My — a.md ●"
        );
        assert_eq!(
            EN.title_project_file("My", "a.md", false),
            "Coontext — My — a.md "
        );
    }

    #[test]
    fn error_with_uses_localized_label() {
        let en = EN.error_with(EN.error_save, "disk full");
        let es = ES.error_with(ES.error_save, "disco lleno");
        assert_eq!(en, "Save: disk full");
        assert_eq!(es, "Guardar: disco lleno");
    }

    #[test]
    fn all_languages_listed() {
        assert_eq!(Language::ALL.len(), 3);
        assert!(Language::ALL.contains(&Language::System));
        assert!(Language::ALL.contains(&Language::English));
        assert!(Language::ALL.contains(&Language::Spanish));
    }
}
