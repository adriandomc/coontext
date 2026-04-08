//! Inline image preview cache.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// Cache of loaded images by absolute path.
#[derive(Debug, Default)]
pub struct ImageCache {
    entries: HashMap<PathBuf, CachedImage>,
}

#[derive(Debug, Clone)]
pub struct CachedImage {
    pub width: u32,
    pub height: u32,
}

impl ImageCache {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn load(&mut self, path: &Path) {
        if self.entries.contains_key(path) {
            return;
        }
        if let Ok(img) = image::open(path) {
            self.entries.insert(
                path.to_path_buf(),
                CachedImage {
                    width: img.width(),
                    height: img.height(),
                },
            );
        }
    }

    pub fn get(&self, path: &Path) -> Option<&CachedImage> {
        self.entries.get(path)
    }

    pub fn clear(&mut self) {
        self.entries.clear();
    }
}
