//! Project management: load, save, create markdown projects on disk.
//!
//! A project is a directory containing a `coontext.json` config file plus
//! one or more `.md` files and their associated image folders.

use std::path::{Path, PathBuf};

use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

pub const PROJECT_FILE: &str = "coontext.json";
pub const IMAGES_DIR: &str = "images";

/// A Coontext project on disk.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Project {
    #[serde(skip)]
    pub path: PathBuf,

    pub version: String,
    pub name: String,
    pub description: Option<String>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
    pub settings: ProjectSettings,
    pub files: Vec<ProjectFile>,
    #[serde(default)]
    pub shortcuts: ShortcutConfig,
}

impl Default for Project {
    fn default() -> Self {
        let now = Utc::now();
        Self {
            path: PathBuf::new(),
            version: "1.0.0".to_string(),
            name: String::new(),
            description: None,
            created_at: now,
            updated_at: now,
            settings: ProjectSettings::default(),
            files: Vec::new(),
            shortcuts: ShortcutConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectSettings {
    pub image_organization: ImageOrganization,
    pub image_format: ImageFormat,
    pub image_quality: u8,
    pub image_max_width: Option<u32>,
    pub screenshot_naming: NamingPattern,
    pub auto_save: bool,
    pub auto_save_interval_ms: u64,
}

impl Default for ProjectSettings {
    fn default() -> Self {
        Self {
            image_organization: ImageOrganization::Alongside,
            image_format: ImageFormat::Png,
            image_quality: 90,
            image_max_width: None,
            screenshot_naming: NamingPattern::Both,
            auto_save: true,
            auto_save_interval_ms: 5000,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum ImageOrganization {
    /// Images live in a folder named after the markdown file, alongside it.
    Alongside,
    /// Images live in a central `images/<file_name>/` folder.
    Centralized,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum ImageFormat {
    Png,
    Jpeg,
    WebP,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NamingPattern {
    Sequential,
    Timestamp,
    Both,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectFile {
    pub id: String,
    pub name: String,
    pub created_at: DateTime<Utc>,
    pub is_active: bool,
    pub screenshot_count: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShortcutConfig {
    pub capture_region: String,
    pub capture_fullscreen: String,
    pub capture_window: String,
    pub toggle_editor: String,
    pub quick_note: String,
}

impl Default for ShortcutConfig {
    fn default() -> Self {
        Self {
            capture_region: "CommandOrControl+Shift+4".into(),
            capture_fullscreen: "CommandOrControl+Shift+3".into(),
            capture_window: "CommandOrControl+Shift+5".into(),
            toggle_editor: "CommandOrControl+Shift+E".into(),
            quick_note: "CommandOrControl+Shift+N".into(),
        }
    }
}

#[derive(Debug, thiserror::Error)]
pub enum ProjectError {
    #[error("project not found at {0}")]
    NotFound(PathBuf),
    #[error("invalid project directory: {0}")]
    InvalidDirectory(PathBuf),
    #[error("file not found in project: {0}")]
    FileNotFound(String),
    #[error("file name already exists: {0}")]
    FileExists(String),
    #[error("file name is invalid: {0}")]
    InvalidFileName(String),
    #[error("io error: {0}")]
    Io(#[from] std::io::Error),
    #[error("json error: {0}")]
    Json(#[from] serde_json::Error),
}

impl Project {
    /// Create a new project at `path` with the given display name.
    pub fn create(path: &Path, name: &str) -> Result<Self, ProjectError> {
        let project_path = path.to_path_buf();

        if !project_path.exists() {
            std::fs::create_dir_all(&project_path)?;
        } else if !project_path.is_dir() {
            return Err(ProjectError::InvalidDirectory(project_path));
        }

        let now = Utc::now();
        let project = Self {
            path: project_path,
            version: "1.0.0".into(),
            name: name.into(),
            description: None,
            created_at: now,
            updated_at: now,
            settings: ProjectSettings::default(),
            files: Vec::new(),
            shortcuts: ShortcutConfig::default(),
        };
        project.save()?;
        Ok(project)
    }

    /// Open an existing project from a directory containing `coontext.json`.
    pub fn open(path: &Path) -> Result<Self, ProjectError> {
        let config_path = path.join(PROJECT_FILE);
        if !config_path.exists() {
            return Err(ProjectError::NotFound(path.to_path_buf()));
        }

        let content = std::fs::read_to_string(&config_path)?;
        let mut project: Project = serde_json::from_str(&content)?;
        project.path = path.to_path_buf();
        Ok(project)
    }

    /// Persist the project config to disk.
    pub fn save(&self) -> Result<(), ProjectError> {
        let config_path = self.path.join(PROJECT_FILE);
        let content = serde_json::to_string_pretty(self)?;
        std::fs::write(&config_path, content)?;
        Ok(())
    }

    /// Create a new markdown file in the project. If `name` doesn't end in `.md`, it is appended.
    pub fn create_file(&mut self, name: &str) -> Result<&ProjectFile, ProjectError> {
        let name = normalize_filename(name)?;
        if self.files.iter().any(|f| f.name == name) {
            return Err(ProjectError::FileExists(name));
        }

        let file_path = self.path.join(&name);
        std::fs::write(&file_path, "")?;

        if self.settings.image_organization == ImageOrganization::Alongside {
            let images_dir = self.path.join(strip_md(&name));
            std::fs::create_dir_all(&images_dir)?;
        } else {
            std::fs::create_dir_all(self.path.join(IMAGES_DIR).join(strip_md(&name)))?;
        }

        for f in &mut self.files {
            f.is_active = false;
        }

        let file = ProjectFile {
            id: uuid::Uuid::new_v4().to_string(),
            name,
            created_at: Utc::now(),
            is_active: true,
            screenshot_count: 0,
        };
        self.files.push(file);
        self.updated_at = Utc::now();
        self.save()?;
        Ok(self.files.last().expect("just pushed"))
    }

    /// Delete a file (and its alongside image directory).
    pub fn delete_file(&mut self, file_id: &str) -> Result<(), ProjectError> {
        let idx = self
            .files
            .iter()
            .position(|f| f.id == file_id)
            .ok_or_else(|| ProjectError::FileNotFound(file_id.into()))?;

        let name = self.files[idx].name.clone();
        let path = self.path.join(&name);
        if path.exists() {
            std::fs::remove_file(&path)?;
        }

        let image_dir = self.images_path(&name);
        if image_dir.exists() {
            let _ = std::fs::remove_dir_all(&image_dir);
        }

        self.files.remove(idx);
        if self.files.iter().all(|f| !f.is_active) {
            if let Some(first) = self.files.first_mut() {
                first.is_active = true;
            }
        }
        self.updated_at = Utc::now();
        self.save()?;
        Ok(())
    }

    /// Rename a file on disk and update the project config.
    ///
    /// This also rewrites image references inside the file's content so they
    /// point at the renamed image directory (since the directory name changes
    /// alongside the file stem), and renames the directory itself.
    pub fn rename_file(&mut self, file_id: &str, new_name: &str) -> Result<(), ProjectError> {
        let new_name = normalize_filename(new_name)?;
        if self
            .files
            .iter()
            .any(|f| f.name == new_name && f.id != file_id)
        {
            return Err(ProjectError::FileExists(new_name));
        }

        let idx = self
            .files
            .iter()
            .position(|f| f.id == file_id)
            .ok_or_else(|| ProjectError::FileNotFound(file_id.into()))?;

        let old_name = self.files[idx].name.clone();
        if old_name == new_name {
            return Ok(());
        }

        let old_stem = strip_md(&old_name).to_string();
        let new_stem = strip_md(&new_name).to_string();
        let old_path = self.path.join(&old_name);
        let new_path = self.path.join(&new_name);

        // Load current content, rewrite image refs, then write to the new path.
        // Doing it as read+write (instead of rename) avoids a half-migrated
        // state if the rename succeeds but the content rewrite fails.
        let content = if old_path.exists() {
            std::fs::read_to_string(&old_path).unwrap_or_default()
        } else {
            String::new()
        };
        // `rewrite_image_refs` walks the document with pulldown-cmark to skip
        // code blocks and inline code, so prose references get rewritten while
        // code samples that happen to contain a matching substring are left
        // untouched.
        let rewritten = rewrite_image_refs(&content, &old_stem, &new_stem);

        std::fs::write(&new_path, rewritten)?;
        if old_path != new_path && old_path.exists() {
            std::fs::remove_file(&old_path)?;
        }

        // Rename the alongside images directory if it exists.
        if old_stem != new_stem {
            let old_images = self.path.join(&old_stem);
            let new_images = self.path.join(&new_stem);
            if old_images.exists() && old_images != new_images {
                std::fs::rename(&old_images, &new_images)?;
            }
            // Centralized layout: images/<stem>/
            let old_central = self.path.join(IMAGES_DIR).join(&old_stem);
            let new_central = self.path.join(IMAGES_DIR).join(&new_stem);
            if old_central.exists() && old_central != new_central {
                std::fs::rename(&old_central, &new_central)?;
            }
        }

        self.files[idx].name = new_name;
        self.updated_at = Utc::now();
        self.save()?;
        Ok(())
    }

    pub fn active_file(&self) -> Option<&ProjectFile> {
        self.files.iter().find(|f| f.is_active)
    }

    pub fn active_file_mut(&mut self) -> Option<&mut ProjectFile> {
        self.files.iter_mut().find(|f| f.is_active)
    }

    pub fn set_active_file(&mut self, file_id: &str) -> Result<(), ProjectError> {
        let mut found = false;
        for f in &mut self.files {
            if f.id == file_id {
                f.is_active = true;
                found = true;
            } else {
                f.is_active = false;
            }
        }
        if !found {
            return Err(ProjectError::FileNotFound(file_id.into()));
        }
        self.save()?;
        Ok(())
    }

    /// Directory where images for `file_name` are stored.
    pub fn images_path(&self, file_name: &str) -> PathBuf {
        let stem = strip_md(file_name);
        match self.settings.image_organization {
            ImageOrganization::Alongside => self.path.join(stem),
            ImageOrganization::Centralized => self.path.join(IMAGES_DIR).join(stem),
        }
    }

    /// Relative path for a markdown reference to an image in this file's image folder.
    pub fn relative_image_ref(&self, file_name: &str, image_filename: &str) -> String {
        let stem = strip_md(file_name);
        match self.settings.image_organization {
            ImageOrganization::Alongside => format!("./{}/{}", stem, image_filename),
            ImageOrganization::Centralized => {
                format!("./{}/{}/{}", IMAGES_DIR, stem, image_filename)
            }
        }
    }

    pub fn file_path(&self, file_name: &str) -> PathBuf {
        self.path.join(file_name)
    }

    pub fn increment_screenshot_count(&mut self, file_id: &str) -> Result<u32, ProjectError> {
        let file = self
            .files
            .iter_mut()
            .find(|f| f.id == file_id)
            .ok_or_else(|| ProjectError::FileNotFound(file_id.into()))?;
        file.screenshot_count += 1;
        let count = file.screenshot_count;
        self.updated_at = Utc::now();
        self.save()?;
        Ok(count)
    }
}

/// Normalize a user-entered filename, ensuring `.md` extension and rejecting
/// dangerous or platform-incompatible names.
///
/// Rejects:
/// - Empty / whitespace-only names
/// - Path separators (`/`, `\`)
/// - NUL bytes and other ASCII / Unicode control characters
/// - `.` and `..` (path traversal sentinels)
/// - Names starting with `.` (hidden files)
/// - Windows reserved device names (CON, PRN, AUX, NUL, COM1-9, LPT1-9),
///   case-insensitive, applied to the stem
/// - Unicode bidirectional override characters (U+202A..U+202E, U+2066..U+2069)
///   that can be used to spoof file extensions in displayed text
/// - Names ending in `.` or whitespace (Windows strips these silently and
///   creates a different file than the user requested)
pub fn normalize_filename(name: &str) -> Result<String, ProjectError> {
    let trimmed = name.trim();

    if trimmed.is_empty() {
        return Err(ProjectError::InvalidFileName(name.into()));
    }

    // Path separators (Unix and Windows)
    if trimmed.contains('/') || trimmed.contains('\\') {
        return Err(ProjectError::InvalidFileName(name.into()));
    }

    // Control characters (NUL, newline, tab, etc.) and Unicode bidi-override
    // characters that can be used to visually spoof file extensions.
    if trimmed.chars().any(|c| {
        c.is_control()
            || matches!(c,
                '\u{202A}'..='\u{202E}' // LRE, RLE, PDF, LRO, RLO
                | '\u{2066}'..='\u{2069}' // LRI, RLI, FSI, PDI
            )
    }) {
        return Err(ProjectError::InvalidFileName(name.into()));
    }

    // Path traversal sentinels and hidden files.
    if trimmed == "." || trimmed == ".." || trimmed.starts_with('.') {
        return Err(ProjectError::InvalidFileName(name.into()));
    }

    // Windows trailing dot/space stripping creates a different filename than
    // requested, which can mask reserved-name checks ("CON." → "CON").
    if trimmed.ends_with('.') || trimmed.ends_with(' ') {
        return Err(ProjectError::InvalidFileName(name.into()));
    }

    // Windows reserved device names — checked against the stem, case-insensitive.
    let stem = trimmed.strip_suffix(".md").unwrap_or(trimmed);
    let upper = stem.to_ascii_uppercase();
    if matches!(
        upper.as_str(),
        "CON"
            | "PRN"
            | "AUX"
            | "NUL"
            | "COM1"
            | "COM2"
            | "COM3"
            | "COM4"
            | "COM5"
            | "COM6"
            | "COM7"
            | "COM8"
            | "COM9"
            | "LPT1"
            | "LPT2"
            | "LPT3"
            | "LPT4"
            | "LPT5"
            | "LPT6"
            | "LPT7"
            | "LPT8"
            | "LPT9"
    ) {
        return Err(ProjectError::InvalidFileName(name.into()));
    }

    if trimmed.ends_with(".md") {
        Ok(trimmed.to_string())
    } else {
        Ok(format!("{trimmed}.md"))
    }
}

fn strip_md(name: &str) -> &str {
    name.strip_suffix(".md").unwrap_or(name)
}

/// Rewrite markdown image references that point at `old_stem/...` so they
/// point at `new_stem/...`, **without touching content inside fenced or
/// indented code blocks or inline code spans**.
///
/// This walks the document with `pulldown-cmark`'s offset iterator to discover
/// the byte ranges occupied by code constructs, then does a single pass over
/// the input replacing only the parts that lie outside those ranges. This
/// avoids the data-corruption hazard of a naive `String::replace`, which would
/// happily mangle source listings or shell snippets that happen to contain a
/// matching substring.
fn rewrite_image_refs(content: &str, old_stem: &str, new_stem: &str) -> String {
    use pulldown_cmark::{Event, Parser, Tag, TagEnd};

    if old_stem == new_stem || content.is_empty() {
        return content.to_string();
    }

    // Collect byte ranges that should NOT be rewritten: fenced/indented code
    // blocks plus inline code spans.
    let mut excluded: Vec<std::ops::Range<usize>> = Vec::new();
    {
        let parser = Parser::new(content).into_offset_iter();
        let mut block_start: Option<usize> = None;
        for (event, range) in parser {
            match event {
                Event::Start(Tag::CodeBlock(_)) => {
                    if block_start.is_none() {
                        block_start = Some(range.start);
                    }
                }
                Event::End(TagEnd::CodeBlock) => {
                    if let Some(start) = block_start.take() {
                        excluded.push(start..range.end);
                    }
                }
                Event::Code(_) => {
                    excluded.push(range);
                }
                _ => {}
            }
        }
    }
    excluded.sort_by_key(|r| r.start);

    // Linear-scan check: walks `excluded` from a cursor to avoid O(n*k).
    let mut excluded_idx = 0usize;
    let mut is_excluded = |pos: usize| -> bool {
        while excluded_idx < excluded.len() && excluded[excluded_idx].end <= pos {
            excluded_idx += 1;
        }
        excluded
            .get(excluded_idx)
            .map(|r| pos >= r.start && pos < r.end)
            .unwrap_or(false)
    };

    let old_a = format!("](./{}/", old_stem);
    let new_a = format!("](./{}/", new_stem);
    let old_b = format!("]({}/", old_stem);
    let new_b = format!("]({}/", new_stem);

    let mut result = String::with_capacity(content.len() + 32);
    let mut i = 0usize;
    while i < content.len() {
        if !is_excluded(i) {
            // Try the more specific pattern first so we don't double-match.
            if content[i..].starts_with(&old_a) {
                result.push_str(&new_a);
                i += old_a.len();
                continue;
            }
            if content[i..].starts_with(&old_b) {
                result.push_str(&new_b);
                i += old_b.len();
                continue;
            }
        }
        // Advance one full UTF-8 character to keep `i` on a char boundary.
        let ch = content[i..]
            .chars()
            .next()
            .expect("non-empty by loop guard");
        result.push(ch);
        i += ch.len_utf8();
    }

    result
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::tempdir;

    #[test]
    fn create_and_open_project() {
        let dir = tempdir().unwrap();
        let project = Project::create(dir.path(), "test").unwrap();
        assert_eq!(project.name, "test");
        assert!(dir.path().join(PROJECT_FILE).exists());

        let reopened = Project::open(dir.path()).unwrap();
        assert_eq!(reopened.name, "test");
        assert_eq!(reopened.files.len(), 0);
    }

    #[test]
    fn create_file_creates_md_and_image_dir() {
        let dir = tempdir().unwrap();
        let mut p = Project::create(dir.path(), "t").unwrap();
        let f = p.create_file("debug").unwrap();
        assert_eq!(f.name, "debug.md");
        assert!(dir.path().join("debug.md").exists());
        assert!(dir.path().join("debug").is_dir());
    }

    #[test]
    fn normalize_filename_adds_extension() {
        assert_eq!(normalize_filename("notes").unwrap(), "notes.md");
        assert_eq!(normalize_filename("notes.md").unwrap(), "notes.md");
        assert_eq!(normalize_filename("  notes  ").unwrap(), "notes.md");
        assert!(normalize_filename("").is_err());
        assert!(normalize_filename("   ").is_err());
        assert!(normalize_filename("a/b").is_err());
        assert!(normalize_filename("a\\b").is_err());
    }

    #[test]
    fn normalize_filename_rejects_path_traversal() {
        assert!(normalize_filename(".").is_err());
        assert!(normalize_filename("..").is_err());
        assert!(normalize_filename("../etc/passwd").is_err());
        assert!(normalize_filename("..\\..\\Windows").is_err());
    }

    #[test]
    fn normalize_filename_rejects_hidden_files() {
        assert!(normalize_filename(".hidden").is_err());
        assert!(normalize_filename(".env").is_err());
        assert!(normalize_filename(".gitignore").is_err());
    }

    #[test]
    fn normalize_filename_rejects_control_chars() {
        assert!(normalize_filename("foo\0bar").is_err());
        assert!(normalize_filename("foo\nbar").is_err());
        assert!(normalize_filename("foo\tbar").is_err());
        assert!(normalize_filename("foo\rbar").is_err());
        // Bell character.
        assert!(normalize_filename("foo\u{0007}bar").is_err());
    }

    #[test]
    fn normalize_filename_rejects_bidi_overrides() {
        // Right-to-left override — used to spoof file extensions.
        assert!(normalize_filename("evil\u{202E}gnp.md").is_err());
        // Left-to-right override.
        assert!(normalize_filename("a\u{202D}b").is_err());
        // First strong isolate.
        assert!(normalize_filename("a\u{2068}b").is_err());
    }

    #[test]
    fn normalize_filename_rejects_windows_reserved() {
        assert!(normalize_filename("CON").is_err());
        assert!(normalize_filename("con").is_err());
        assert!(normalize_filename("CON.md").is_err());
        assert!(normalize_filename("PRN").is_err());
        assert!(normalize_filename("AUX").is_err());
        assert!(normalize_filename("NUL").is_err());
        assert!(normalize_filename("COM1").is_err());
        assert!(normalize_filename("LPT9").is_err());
        // But "console" is fine — only exact matches are reserved.
        assert!(normalize_filename("console").is_ok());
        assert!(normalize_filename("LPT10").is_ok());
    }

    #[test]
    fn normalize_filename_rejects_trailing_dot() {
        // Windows silently strips trailing dots, which would let "CON."
        // through to become "CON" and bypass the reserved-name check.
        // (Trailing whitespace is normalized away by `trim()` first, so the
        // trailing-space check is defensive only.)
        assert!(normalize_filename("notes.").is_err());
        assert!(normalize_filename("a.b.").is_err());
        // Trailing whitespace before trimming is fine — it's stripped.
        assert_eq!(normalize_filename("notes  ").unwrap(), "notes.md");
    }

    #[test]
    fn rename_and_delete_file() {
        let dir = tempdir().unwrap();
        let mut p = Project::create(dir.path(), "t").unwrap();
        let id = p.create_file("old").unwrap().id.clone();
        p.rename_file(&id, "new").unwrap();
        assert!(dir.path().join("new.md").exists());
        assert!(!dir.path().join("old.md").exists());

        p.delete_file(&id).unwrap();
        assert!(!dir.path().join("new.md").exists());
        assert_eq!(p.files.len(), 0);
    }

    #[test]
    fn relative_image_ref_alongside() {
        let dir = tempdir().unwrap();
        let p = Project::create(dir.path(), "t").unwrap();
        assert_eq!(
            p.relative_image_ref("debug.md", "001.png"),
            "./debug/001.png"
        );
    }

    #[test]
    fn rename_updates_image_refs_and_directory() {
        let dir = tempdir().unwrap();
        let mut p = Project::create(dir.path(), "t").unwrap();
        let id = p.create_file("session").unwrap().id.clone();
        // Write content with image references in both "./stem/" and "stem/" form
        let md_path = dir.path().join("session.md");
        std::fs::write(
            &md_path,
            "# Title\n\n![shot](./session/001.png)\n\nmore text\n![alt](session/002.png)\n",
        )
        .unwrap();
        // Create a fake image in the image directory
        let images_dir = dir.path().join("session");
        std::fs::write(images_dir.join("001.png"), b"fake").unwrap();

        p.rename_file(&id, "debug").unwrap();

        // New file + dir exist, old are gone
        assert!(dir.path().join("debug.md").exists());
        assert!(!dir.path().join("session.md").exists());
        assert!(dir.path().join("debug").is_dir());
        assert!(!dir.path().join("session").exists());
        // Image file was moved with the directory
        assert!(dir.path().join("debug/001.png").exists());

        // Content references were rewritten
        let content = std::fs::read_to_string(dir.path().join("debug.md")).unwrap();
        assert!(content.contains("./debug/001.png"));
        assert!(content.contains("debug/002.png"));
        assert!(!content.contains("session/"));
    }

    #[test]
    fn rename_does_not_rewrite_inside_fenced_code_block() {
        let dir = tempdir().unwrap();
        let mut p = Project::create(dir.path(), "t").unwrap();
        let id = p.create_file("session").unwrap().id.clone();
        let md_path = dir.path().join("session.md");
        // The first image is real prose; the second is inside a fenced code
        // block and should be preserved verbatim across the rename.
        std::fs::write(
            &md_path,
            "# Title\n\n\
             ![shot](./session/001.png)\n\n\
             ```markdown\n\
             ![ignored](./session/002.png)\n\
             ```\n",
        )
        .unwrap();

        p.rename_file(&id, "debug").unwrap();

        let content = std::fs::read_to_string(dir.path().join("debug.md")).unwrap();
        // Prose image was rewritten to point at the new directory.
        assert!(content.contains("![shot](./debug/001.png)"));
        // Code-block image was preserved verbatim — the user's source listing
        // is not corrupted by the rename.
        assert!(content.contains("![ignored](./session/002.png)"));
    }

    #[test]
    fn rename_does_not_rewrite_inside_inline_code() {
        let dir = tempdir().unwrap();
        let mut p = Project::create(dir.path(), "t").unwrap();
        let id = p.create_file("session").unwrap().id.clone();
        let md_path = dir.path().join("session.md");
        std::fs::write(
            &md_path,
            "Use the path `](./session/foo.png)` to reference the file.\n\n\
             ![real](./session/001.png)\n",
        )
        .unwrap();

        p.rename_file(&id, "debug").unwrap();

        let content = std::fs::read_to_string(dir.path().join("debug.md")).unwrap();
        // Prose image is rewritten.
        assert!(content.contains("![real](./debug/001.png)"));
        // Inline code is preserved.
        assert!(content.contains("`](./session/foo.png)`"));
    }

    #[test]
    fn rewrite_image_refs_handles_unicode_content() {
        // Multi-byte characters surround the image ref to make sure the
        // single-pass scanner stays on UTF-8 char boundaries.
        let input = "Hola 🦀 ![cangrejo](./old/imagen.png) más texto 漢字\n";
        let out = rewrite_image_refs(input, "old", "new");
        assert!(out.contains("![cangrejo](./new/imagen.png)"));
        assert!(out.contains("🦀"));
        assert!(out.contains("漢字"));
    }

    #[test]
    fn rewrite_image_refs_no_op_when_stem_unchanged() {
        let input = "![x](./same/foo.png)";
        let out = rewrite_image_refs(input, "same", "same");
        assert_eq!(out, input);
    }
}
