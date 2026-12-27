//! Linux platform GPU import boundary and native file dialogs (`zenity` / `kdialog`).
//!
//! Re-exports the DMA-BUF zero-copy Vulkan import implementation while keeping
//! platform-specific callers under `crate::platform::linux`.

use std::process::Command;

#[cfg(feature = "cef")]
#[allow(unused_imports)]
pub use crate::dmabuf::{copy_dmabuf_to_texture, try_create_dmabuf_wgpu_config, DmabufFrame};

/// Opens a native Linux file chooser dialog (`zenity`, falling back to `kdialog`).
#[must_use]
pub fn pick_open_files(
    title: &str,
    default_path: &str,
    multiple: bool,
    filter_label: Option<&str>,
    filter_globs: Option<&str>,
) -> Vec<String> {
    let mut args = vec!["--file-selection".to_owned()];
    if multiple {
        args.push("--multiple".to_owned());
        args.push("--separator=\n".to_owned());
    }
    if !title.is_empty() {
        args.push("--title".to_owned());
        args.push(title.to_owned());
    }
    if !default_path.is_empty() {
        args.push("--filename".to_owned());
        args.push(default_path.to_owned());
    }
    if let (Some(label), Some(globs)) = (filter_label, filter_globs) {
        args.push(format!("--file-filter={label} | {globs}"));
    }

    if let Ok(out) = Command::new("zenity").args(&args).output() {
        if out.status.success() {
            return String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect();
        }
        return Vec::new();
    }

    let start_dir = if default_path.is_empty() {
        "."
    } else {
        default_path
    };
    let mut kd_args = vec!["--getopenfilename".to_owned(), start_dir.to_owned()];
    if let (Some(label), Some(globs)) = (filter_label, filter_globs) {
        kd_args.push(format!("{globs} | {label}"));
    }
    if let Ok(out) = Command::new("kdialog").args(&kd_args).output() {
        if out.status.success() {
            return String::from_utf8_lossy(&out.stdout)
                .lines()
                .map(str::trim)
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect();
        }
    }
    Vec::new()
}

/// Opens a native Linux save-file dialog (`zenity`, falling back to `kdialog`).
#[allow(dead_code)]
#[must_use]
pub fn pick_save_file(title: &str, default_path: &str) -> Option<String> {
    let mut args = vec![
        "--file-selection".to_owned(),
        "--save".to_owned(),
        "--confirm-overwrite".to_owned(),
    ];
    if !title.is_empty() {
        args.push("--title".to_owned());
        args.push(title.to_owned());
    }
    if !default_path.is_empty() {
        args.push("--filename".to_owned());
        args.push(default_path.to_owned());
    }

    if let Ok(out) = Command::new("zenity").args(&args).output() {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_owned();
            if !s.is_empty() {
                return Some(s);
            }
        }
        return None;
    }

    if let Ok(out) = Command::new("kdialog")
        .args(["--getsavefilename", default_path])
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_owned();
            if !s.is_empty() {
                return Some(s);
            }
        }
    }
    None
}

/// Opens a native Linux folder picker dialog (`zenity`, falling back to `kdialog`).
#[allow(dead_code)]
#[must_use]
pub fn pick_folder(title: &str, default_path: &str) -> Option<String> {
    let mut args = vec!["--file-selection".to_owned(), "--directory".to_owned()];
    if !title.is_empty() {
        args.push("--title".to_owned());
        args.push(title.to_owned());
    }
    if !default_path.is_empty() {
        args.push("--filename".to_owned());
        args.push(default_path.to_owned());
    }

    if let Ok(out) = Command::new("zenity").args(&args).output() {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_owned();
            if !s.is_empty() {
                return Some(s);
            }
        }
        return None;
    }

    let start_dir = if default_path.is_empty() {
        "."
    } else {
        default_path
    };
    if let Ok(out) = Command::new("kdialog")
        .args(["--getexistingdirectory", start_dir])
        .output()
    {
        if out.status.success() {
            let s = String::from_utf8_lossy(&out.stdout).trim().to_owned();
            if !s.is_empty() {
                return Some(s);
            }
        }
    }
    None
}
