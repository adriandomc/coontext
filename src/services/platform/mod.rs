//! Platform-specific code lives in submodules gated by `cfg(target_os = ...)`.

#[cfg(target_os = "macos")]
pub mod macos;

#[cfg(target_os = "windows")]
pub mod windows;

#[cfg(target_os = "linux")]
pub mod linux;

/// Perform any platform-specific process initialization (e.g. set macOS activation policy).
pub fn init() {
    #[cfg(target_os = "macos")]
    macos::init();
    #[cfg(target_os = "windows")]
    windows::init();
    #[cfg(target_os = "linux")]
    linux::init();
}
