//! Path utilities.

use std::path::{Path, PathBuf};

/// Make `path` relative to `base` if possible, otherwise return `path` as-is.
pub fn relativize(path: &Path, base: &Path) -> PathBuf {
    path.strip_prefix(base)
        .map(|p| p.to_path_buf())
        .unwrap_or_else(|_| path.to_path_buf())
}

/// Truncate a path for display in the UI, e.g. `~/projects/.../debug.md`.
pub fn display_path(path: &Path, max_len: usize) -> String {
    let full = path.display().to_string();
    if full.len() <= max_len {
        return full;
    }
    // Prefer showing the tail
    let chars: Vec<char> = full.chars().collect();
    if chars.len() <= max_len {
        return full;
    }
    let tail: String = chars[chars.len().saturating_sub(max_len - 3)..]
        .iter()
        .collect();
    format!("...{tail}")
}

/// Replace `$HOME` in a path with `~` for display.
pub fn humanize_home(path: &Path) -> String {
    if let Some(home) = dirs_home() {
        if let Ok(rest) = path.strip_prefix(&home) {
            return format!("~/{}", rest.display());
        }
    }
    path.display().to_string()
}

fn dirs_home() -> Option<PathBuf> {
    std::env::var_os("HOME").map(PathBuf::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn display_path_short_unchanged() {
        assert_eq!(display_path(Path::new("/a/b"), 20), "/a/b");
    }

    #[test]
    fn display_path_truncates_long() {
        let p = Path::new("/very/long/path/to/some/deeply/nested/file.md");
        let out = display_path(p, 20);
        assert!(out.starts_with("..."));
        assert!(out.len() <= 20);
    }
}
