//! Cross-platform screenshot capture.
//!
//! Two pathways:
//! - `ScreenCapture` uses `xcap` for programmatic full-screen capture.
//! - `trigger_native_region_capture` shells out to the OS's native region picker
//!   (macOS: `screencapture -i -s`; Linux: gnome-screenshot/spectacle/scrot).
//!
//! Captured PNGs are written to a per-process [`tempfile::TempDir`] created on
//! first use. On Unix, `mkdtemp(3)` (used internally by `tempfile`) gives the
//! directory mode `0700`, so other local users cannot read screenshots even on
//! systems where `$TMPDIR` itself is world-readable. The directory is cleaned
//! up automatically on process exit via `TempDir`'s `Drop` impl.

use std::path::{Path, PathBuf};

use chrono::Local;
use image::{DynamicImage, ImageFormat};
use serde::{Deserialize, Serialize};

// The secure temp dir and its path helper are only used by the macOS and
// Linux native-capture backends (which shell out to `screencapture`,
// `gnome-screenshot`, etc. and need a file to read back). On Windows the
// `trigger_native_*` functions are stubs, so this helper is dead code there
// — and `-D dead_code` in CI turns that into a hard error. Gate the whole
// thing behind the same cfg as its callers.
#[cfg(any(target_os = "macos", target_os = "linux"))]
use std::sync::OnceLock;
#[cfg(any(target_os = "macos", target_os = "linux"))]
use tempfile::TempDir;

/// Lazy per-process secure temp directory for screenshot scratch files.
#[cfg(any(target_os = "macos", target_os = "linux"))]
static SCREENSHOT_TEMP_DIR: OnceLock<TempDir> = OnceLock::new();

/// Allocate a new path inside the per-process screenshot temp dir.
///
/// On Unix the underlying directory is `0700` (per-user) via `mkdtemp(3)`.
#[cfg(any(target_os = "macos", target_os = "linux"))]
fn make_temp_screenshot_path() -> Result<PathBuf, CaptureError> {
    if SCREENSHOT_TEMP_DIR.get().is_none() {
        let new_dir = tempfile::Builder::new()
            .prefix("coontext-")
            .tempdir()
            .map_err(CaptureError::SaveFailed)?;
        // If another thread won the race, our `new_dir` is dropped here and
        // its directory is cleaned up; the winning dir is the one we use.
        let _ = SCREENSHOT_TEMP_DIR.set(new_dir);
    }
    let dir = SCREENSHOT_TEMP_DIR.get().ok_or_else(|| {
        CaptureError::SaveFailed(std::io::Error::other(
            "screenshot temp directory unavailable",
        ))
    })?;
    Ok(dir
        .path()
        .join(format!("coontext_{}.png", uuid::Uuid::new_v4())))
}

#[derive(Debug, Clone)]
pub struct CaptureResult {
    pub path: PathBuf,
    pub filename: String,
    pub width: u32,
    pub height: u32,
    pub timestamp: chrono::DateTime<chrono::Local>,
    pub markdown_ref: String,
}

#[derive(Debug, Clone)]
pub struct CaptureSettings {
    pub format: ImageFormat,
    pub quality: u8,
    pub max_width: Option<u32>,
    pub naming_pattern: NamingPattern,
}

impl Default for CaptureSettings {
    fn default() -> Self {
        Self {
            format: ImageFormat::Png,
            quality: 90,
            max_width: None,
            naming_pattern: NamingPattern::Both,
        }
    }
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum NamingPattern {
    Sequential,
    Timestamp,
    Both,
}

#[derive(Debug, thiserror::Error)]
pub enum CaptureError {
    #[error("no monitors found")]
    NoMonitors,
    #[error("monitor index out of range: {0}")]
    MonitorNotFound(usize),
    #[error("failed to capture screen: {0}")]
    CaptureFailed(String),
    #[error("failed to save image: {0}")]
    SaveFailed(#[from] std::io::Error),
    #[error("failed to encode image: {0}")]
    EncodeFailed(String),
    #[error("user cancelled capture")]
    Cancelled,
    #[error("no screenshot tool found on this system")]
    NoTool,
}

pub struct ScreenCapture {
    pub settings: CaptureSettings,
}

impl ScreenCapture {
    pub fn new(settings: CaptureSettings) -> Self {
        Self { settings }
    }

    pub fn monitors() -> Result<Vec<xcap::Monitor>, CaptureError> {
        xcap::Monitor::all().map_err(|e| CaptureError::CaptureFailed(e.to_string()))
    }

    pub fn capture_monitor(&self, monitor_index: usize) -> Result<DynamicImage, CaptureError> {
        let monitors = Self::monitors()?;
        let monitor = monitors
            .get(monitor_index)
            .ok_or(CaptureError::MonitorNotFound(monitor_index))?;
        let image = monitor
            .capture_image()
            .map_err(|e| CaptureError::CaptureFailed(e.to_string()))?;
        Ok(DynamicImage::ImageRgba8(image))
    }

    pub fn capture_primary(&self) -> Result<DynamicImage, CaptureError> {
        let monitors = Self::monitors()?;
        if monitors.is_empty() {
            return Err(CaptureError::NoMonitors);
        }
        self.capture_monitor(0)
    }

    pub fn capture_region(
        &self,
        x: i32,
        y: i32,
        width: u32,
        height: u32,
    ) -> Result<DynamicImage, CaptureError> {
        let full = self.capture_primary()?;
        let x = x.max(0) as u32;
        let y = y.max(0) as u32;
        let width = width.min(full.width().saturating_sub(x));
        let height = height.min(full.height().saturating_sub(y));
        Ok(full.crop_imm(x, y, width, height))
    }

    /// Post-process and save an image to disk. Returns a `CaptureResult`.
    pub fn save(
        &self,
        image: DynamicImage,
        dir: &Path,
        sequence: u32,
        markdown_ref: String,
    ) -> Result<CaptureResult, CaptureError> {
        let timestamp = Local::now();

        let image = if let Some(max_width) = self.settings.max_width {
            if image.width() > max_width {
                let ratio = max_width as f32 / image.width() as f32;
                let new_height = (image.height() as f32 * ratio) as u32;
                image.resize(max_width, new_height, image::imageops::FilterType::Lanczos3)
            } else {
                image
            }
        } else {
            image
        };

        let filename = self.generate_filename(sequence, &timestamp);
        let path = dir.join(&filename);
        std::fs::create_dir_all(dir)?;

        image
            .save_with_format(&path, self.settings.format)
            .map_err(|e| CaptureError::EncodeFailed(e.to_string()))?;

        Ok(CaptureResult {
            path,
            filename,
            width: image.width(),
            height: image.height(),
            timestamp,
            markdown_ref,
        })
    }

    pub fn generate_filename(
        &self,
        sequence: u32,
        timestamp: &chrono::DateTime<chrono::Local>,
    ) -> String {
        let ext = match self.settings.format {
            ImageFormat::Png => "png",
            ImageFormat::Jpeg => "jpg",
            ImageFormat::WebP => "webp",
            _ => "png",
        };
        match self.settings.naming_pattern {
            NamingPattern::Sequential => format!("{:03}.{}", sequence, ext),
            NamingPattern::Timestamp => {
                format!("{}.{}", timestamp.format("%Y-%m-%d_%H-%M-%S"), ext)
            }
            NamingPattern::Both => {
                format!("{:03}_{}.{}", sequence, timestamp.format("%H-%M-%S"), ext)
            }
        }
    }
}

/// Spawn the OS's native interactive region selector and return the captured PNG path.
#[cfg(target_os = "macos")]
pub async fn trigger_native_region_capture() -> Result<PathBuf, CaptureError> {
    let temp_path = make_temp_screenshot_path()?;
    tracing::info!("spawning screencapture -i -s -> {}", temp_path.display());
    let status = tokio::process::Command::new("screencapture")
        .arg("-i") // interactive
        .arg("-s") // selection only (no window option)
        .arg(&temp_path)
        .status()
        .await
        .map_err(|e| {
            tracing::error!("failed to spawn screencapture: {e}");
            CaptureError::CaptureFailed(e.to_string())
        })?;

    let exists = temp_path.exists();
    let size = std::fs::metadata(&temp_path).map(|m| m.len()).unwrap_or(0);
    tracing::info!(
        "screencapture exit status: {:?}, path exists: {}, size: {} bytes",
        status.code(),
        exists,
        size
    );

    if status.success() && exists && size > 0 {
        Ok(temp_path)
    } else if !exists {
        tracing::warn!("screencapture produced no file — user likely cancelled");
        Err(CaptureError::Cancelled)
    } else {
        Err(CaptureError::CaptureFailed(format!(
            "screencapture exited with status {:?}",
            status.code()
        )))
    }
}

#[cfg(target_os = "macos")]
pub async fn trigger_native_fullscreen_capture() -> Result<PathBuf, CaptureError> {
    let temp_path = make_temp_screenshot_path()?;
    tracing::info!(
        "spawning screencapture (fullscreen) -> {}",
        temp_path.display()
    );
    let status = tokio::process::Command::new("screencapture")
        .arg(&temp_path)
        .status()
        .await
        .map_err(|e| CaptureError::CaptureFailed(e.to_string()))?;

    let size = std::fs::metadata(&temp_path).map(|m| m.len()).unwrap_or(0);
    tracing::info!(
        "screencapture (fullscreen) exit: {:?}, size: {}",
        status.code(),
        size
    );

    if status.success() && temp_path.exists() && size > 0 {
        Ok(temp_path)
    } else {
        Err(CaptureError::CaptureFailed(
            "screencapture returned non-zero status or empty file".into(),
        ))
    }
}

#[cfg(target_os = "macos")]
pub async fn trigger_native_window_capture() -> Result<PathBuf, CaptureError> {
    let temp_path = make_temp_screenshot_path()?;
    let status = tokio::process::Command::new("screencapture")
        .arg("-i") // interactive (spacebar switches to window mode)
        .arg("-w")
        .arg(&temp_path)
        .status()
        .await
        .map_err(|e| CaptureError::CaptureFailed(e.to_string()))?;

    if status.success() && temp_path.exists() {
        Ok(temp_path)
    } else {
        Err(CaptureError::Cancelled)
    }
}

#[cfg(target_os = "linux")]
pub async fn trigger_native_region_capture() -> Result<PathBuf, CaptureError> {
    let temp_path = make_temp_screenshot_path()?;
    let tools: [(&str, Vec<String>); 3] = [
        (
            "gnome-screenshot",
            vec!["-a".into(), "-f".into(), temp_path.display().to_string()],
        ),
        (
            "spectacle",
            vec![
                "-r".into(),
                "-b".into(),
                "-n".into(),
                "-o".into(),
                temp_path.display().to_string(),
            ],
        ),
        ("scrot", vec!["-s".into(), temp_path.display().to_string()]),
    ];
    for (tool, args) in tools {
        if let Ok(status) = tokio::process::Command::new(tool)
            .args(&args)
            .status()
            .await
        {
            if status.success() && temp_path.exists() {
                return Ok(temp_path);
            }
        }
    }
    Err(CaptureError::NoTool)
}

#[cfg(target_os = "linux")]
pub async fn trigger_native_fullscreen_capture() -> Result<PathBuf, CaptureError> {
    let temp_path = make_temp_screenshot_path()?;
    let tools: [(&str, Vec<String>); 3] = [
        (
            "gnome-screenshot",
            vec!["-f".into(), temp_path.display().to_string()],
        ),
        (
            "spectacle",
            vec![
                "-f".into(),
                "-b".into(),
                "-n".into(),
                "-o".into(),
                temp_path.display().to_string(),
            ],
        ),
        ("scrot", vec![temp_path.display().to_string()]),
    ];
    for (tool, args) in tools {
        if let Ok(status) = tokio::process::Command::new(tool)
            .args(&args)
            .status()
            .await
        {
            if status.success() && temp_path.exists() {
                return Ok(temp_path);
            }
        }
    }
    Err(CaptureError::NoTool)
}

#[cfg(target_os = "linux")]
pub async fn trigger_native_window_capture() -> Result<PathBuf, CaptureError> {
    trigger_native_region_capture().await
}

#[cfg(target_os = "windows")]
pub async fn trigger_native_region_capture() -> Result<PathBuf, CaptureError> {
    Err(CaptureError::CaptureFailed(
        "not implemented on Windows".into(),
    ))
}

#[cfg(target_os = "windows")]
pub async fn trigger_native_fullscreen_capture() -> Result<PathBuf, CaptureError> {
    Err(CaptureError::CaptureFailed(
        "not implemented on Windows".into(),
    ))
}

#[cfg(target_os = "windows")]
pub async fn trigger_native_window_capture() -> Result<PathBuf, CaptureError> {
    Err(CaptureError::CaptureFailed(
        "not implemented on Windows".into(),
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn filename_generation() {
        let cap = ScreenCapture::new(CaptureSettings {
            naming_pattern: NamingPattern::Sequential,
            ..Default::default()
        });
        let ts = Local::now();
        assert_eq!(cap.generate_filename(1, &ts), "001.png");

        let cap = ScreenCapture::new(CaptureSettings {
            naming_pattern: NamingPattern::Both,
            ..Default::default()
        });
        let name = cap.generate_filename(42, &ts);
        assert!(name.starts_with("042_"));
        assert!(name.ends_with(".png"));
    }
}
