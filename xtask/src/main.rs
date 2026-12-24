use std::env;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};

fn repo_root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask must live inside workspace root")
        .to_path_buf()
}

fn run_cmd(root: &Path, program: &str, args: &[&str], extra_env: &[(&str, &str)]) -> Result<(), String> {
    let mut cmd = Command::new(program);
    cmd.current_dir(root).args(args);
    for &(k, v) in extra_env {
        cmd.env(k, v);
    }
    let status = cmd
        .status()
        .map_err(|e| format!("failed to spawn `{program}`: {e}"))?;
    if !status.success() {
        return Err(format!(
            "`{program} {}` exited with {status}",
            args.join(" ")
        ));
    }
    Ok(())
}

fn task_check(root: &Path) -> Result<(), String> {
    let rustflags = env::var("RUSTFLAGS")
        .map(|existing| {
            if existing.contains("-D warnings") {
                existing
            } else {
                format!("{existing} -D warnings")
            }
        })
        .unwrap_or_else(|_| "-D warnings".to_owned());

    run_cmd(
        root,
        "cargo",
        &["check", "-p", "app", "--no-default-features", "--offline"],
        &[("RUSTFLAGS", &rustflags)],
    )?;
    run_cmd(
        root,
        "cargo",
        &["check", "-p", "app", "--features", "cef", "--offline"],
        &[("RUSTFLAGS", &rustflags)],
    )?;
    Ok(())
}

fn task_test(root: &Path) -> Result<(), String> {
    run_cmd(root, "cargo", &["test", "--workspace", "--offline"], &[])
}

fn task_build(root: &Path) -> Result<(), String> {
    run_cmd(
        root,
        "cargo",
        &["build", "--release", "-p", "app", "--features", "cef"],
        &[],
    )?;
    let runner = root.join("scripts/run-browser.sh");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let meta = std::fs::metadata(&runner)
            .map_err(|e| format!("missing {}: {e}", runner.display()))?;
        if meta.permissions().mode() & 0o111 == 0 {
            return Err(format!("{} is not executable", runner.display()));
        }
    }
    #[cfg(not(unix))]
    if !runner.is_file() {
        return Err(format!("missing {}", runner.display()));
    }
    Ok(())
}

fn task_verify_script(root: &Path) -> Result<(), String> {
    run_cmd(root, "python3", &["scripts/verify_browser.py"], &[])
}

fn task_smoke(root: &Path) -> Result<(), String> {
    task_verify_script(root)?;
    run_cmd(
        root,
        "cargo",
        &[
            "test",
            "-p",
            "app",
            "--offline",
            "settings_json_round_trip_and_corrupt_fallback",
        ],
        &[],
    )?;
    run_cmd(
        root,
        "cargo",
        &[
            "test",
            "-p",
            "app",
            "--offline",
            "layout_zoom_and_headless_smoke_initialization",
        ],
        &[],
    )?;
    Ok(())
}

fn task_verify(root: &Path) -> Result<(), String> {
    task_check(root)?;
    task_test(root)?;
    task_verify_script(root)?;
    Ok(())
}

fn task_visual(root: &Path) -> Result<(), String> {
    let out_dir = PathBuf::from("/tmp/browser-shots");
    std::fs::create_dir_all(&out_dir)
        .map_err(|e| format!("failed to create {}: {e}", out_dir.display()))?;

    let bin = root.join("target/release/app");
    if !bin.is_file() {
        task_build(root)?;
    }

    let runner = root.join("scripts/run-browser.sh");
    let shots: &[(&str, &[&str])] = &[
        ("vertical.png", &["--tab-layout", "vertical"]),
        ("horizontal.png", &["--tab-layout", "horizontal"]),
        ("settings.png", &["--open-url", "browser://settings"]),
        ("bookmarks.png", &["--open-url", "browser://bookmarks"]),
        ("menu_open.png", &["--open-menu"]),
        ("omnibox.png", &["--focus-url", "--query", "rust"]),
    ];

    for (name, extra_args) in shots {
        let out_path = out_dir.join(name);
        let out_str = out_path.to_string_lossy().into_owned();
        let mut args = vec!["--screenshot-out", out_str.as_str(), "--screenshot-delay-ms", "650"];
        args.extend_from_slice(extra_args);
        run_cmd(root, runner.to_str().unwrap_or("scripts/run-browser.sh"), &args, &[])?;
        println!("Captured {}", out_path.display());
    }
    Ok(())
}

fn print_usage() {
    eprintln!("Usage: cargo xtask <check|test|build|smoke|visual|verify>");
}

fn main() -> ExitCode {
    let root = repo_root();
    let Some(cmd) = env::args().nth(1) else {
        print_usage();
        return ExitCode::from(2);
    };

    let res = match cmd.as_str() {
        "check" => task_check(&root),
        "test" => task_test(&root),
        "build" => task_build(&root),
        "smoke" => task_smoke(&root),
        "visual" => task_visual(&root),
        "verify" => task_verify(&root),
        _ => {
            print_usage();
            return ExitCode::from(2);
        }
    };

    match res {
        Ok(()) => {
            println!("xtask {cmd}: OK");
            ExitCode::SUCCESS
        }
        Err(err) => {
            eprintln!("xtask {cmd} failed: {err}");
            ExitCode::FAILURE
        }
    }
}
