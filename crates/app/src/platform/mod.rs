//! Platform-specific GPU frame import and desktop OS abstractions.
//!
//! All OS-specific zero-copy CEF `OnAcceleratedPaint` import code lives here:
//! - Linux: DMA-BUF via Vulkan (`platform::linux`)
//! - Windows: D3D11 shared handle via `ID3D11Device1::OpenSharedResource1` (`platform::windows`)
//! - macOS: IOSurface -> Metal texture (`platform::macos`)

#[cfg(target_os = "linux")]
pub mod linux;

#[cfg(target_os = "macos")]
pub mod macos;

#[cfg(target_os = "windows")]
pub mod windows;

/// Display name of the platform primary shortcut modifier (`Ctrl` on Linux/Windows, `Cmd` on macOS).
#[cfg(target_os = "macos")]
#[allow(dead_code)]
pub const PRIMARY_MODIFIER_NAME: &str = "Cmd";

/// Display name of the platform primary shortcut modifier (`Ctrl` on Linux/Windows, `Cmd` on macOS).
#[cfg(not(target_os = "macos"))]
#[allow(dead_code)]
pub const PRIMARY_MODIFIER_NAME: &str = "Ctrl";

/// Default `mpv` executable name for the stock-CEF codec fallback.
#[cfg(target_os = "windows")]
#[allow(dead_code)]
pub const DEFAULT_MPV_BIN: &str = "mpv.exe";

/// Default `mpv` executable name for the stock-CEF codec fallback.
#[cfg(not(target_os = "windows"))]
#[allow(dead_code)]
pub const DEFAULT_MPV_BIN: &str = "mpv";

#[cfg(target_os = "linux")]
#[allow(unused_imports)]
pub use linux::{pick_folder, pick_open_files, pick_save_file};

#[cfg(target_os = "macos")]
#[allow(unused_imports)]
pub use macos::{pick_folder, pick_open_files, pick_save_file};

#[cfg(target_os = "windows")]
#[allow(unused_imports)]
pub use windows::{pick_folder, pick_open_files, pick_save_file};
