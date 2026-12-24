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

fn print_usage() {
    eprintln!("Usage: cargo xtask <check|test|build|smoke|verify>");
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
