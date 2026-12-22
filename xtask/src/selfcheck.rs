//! 本地一键自检（standards/07 §6/§7）：五连门禁 + 可选性能场景 + 标准页自检图。
//!
//! `cargo xtask selfcheck [--perf] [--shots]`；CI 仍跑固定五连，不引入计时门禁。

use std::fs;
use std::path::PathBuf;
use std::process::Command;

fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .expect("xtask lives inside the workspace")
        .to_path_buf()
}

fn exec(program: &str, args: &[&str], label: &str) -> Result<(), String> {
    println!("\n==> {label}");
    let status = Command::new(program)
        .args(args)
        .current_dir(root())
        .status()
        .map_err(|error| format!("{label}: 无法启动 {program}: {error}"))?;
    if status.success() {
        println!("PASS  {label}");
        Ok(())
    } else {
        Err(format!("FAIL  {label}（exit {status}）"))
    }
}

fn cargo(args: &[&str], label: &str) -> Result<(), String> {
    exec("cargo", args, label)
}

fn bash(script: &str, label: &str) -> Result<(), String> {
    // Windows 的 `bash` 可能指向 WSL 占位；项目脚本需要 Git Bash。
    let program = if cfg!(windows) {
        let git_bash = PathBuf::from(r"C:\Program Files\Git\bin\bash.exe");
        if git_bash.is_file() {
            git_bash.display().to_string()
        } else {
            "bash".to_owned()
        }
    } else {
        "bash".to_owned()
    };
    exec(&program, &[script], label)
}

pub(crate) fn run(perf: bool, shots: bool) -> Result<(), Box<dyn std::error::Error>> {
    let steps: [(&str, &[&str], &str); 4] = [
        ("cargo", &["fmt", "--all", "--check"], "fmt"),
        (
            "cargo",
            &[
                "clippy",
                "--workspace",
                "--all-targets",
                "--",
                "-D",
                "warnings",
            ],
            "clippy",
        ),
        ("cargo", &["check", "--workspace", "--all-targets"], "check"),
        ("cargo", &["test", "--workspace", "--locked"], "test"),
    ];
    for (program, args, label) in steps {
        exec(program, args, label)
            .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;
    }
    bash("scripts/check-size", "check-size")
        .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;
    bash("scripts/check-secrets", "check-secrets")
        .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;

    if perf {
        crate::samples()?;
        cargo(
            &[
                "run",
                "-q",
                "--release",
                "-p",
                "aimio-app",
                "--example",
                "perf",
                "--",
                "tmp/samples/long.md",
            ],
            "perf 文档/预览/编辑页帧耗（wysiwyg_200k，p95 ≤ 16.7ms）",
        )
        .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;
        cargo(
            &[
                "run",
                "-q",
                "--release",
                "-p",
                "aimio-app",
                "--example",
                "perf",
                "--",
                "tmp/samples/large.md",
            ],
            "perf 1MB 编辑页降级（可打开/可滚动不卡死）",
        )
        .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;
        cargo(
            &[
                "run",
                "-q",
                "--release",
                "-p",
                "aimio-app",
                "--example",
                "perf_gallery",
                "--",
                "tmp/samples",
            ],
            "perf 宫格帧耗（p95 ≤ 16.7ms）",
        )
        .map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;
    }

    if shots {
        shots_selfcheck().map_err(|error| -> Box<dyn std::error::Error> { error.into() })?;
    }
    println!("\nAI 自检通过");
    Ok(())
}

/// 标准页面自检图 → `tmp/shots/selfcheck/<page>.png`。
fn shots_selfcheck() -> Result<(), String> {
    crate::samples().map_err(|error| format!("生成样本失败: {error}"))?;
    let dir = root().join("tmp/shots/selfcheck");
    fs::create_dir_all(&dir).map_err(|error| format!("创建自检图目录失败: {error}"))?;
    let pages = [
        ("empty", None, None),
        (
            "document",
            Some("tmp/samples/sample.md"),
            Some("tmp/samples"),
        ),
        ("editor", Some("tmp/samples/sample.md"), Some("tmp/samples")),
        (
            "preview",
            Some("tmp/samples/sample.md"),
            Some("tmp/samples"),
        ),
        ("gallery", Some("tmp/samples"), Some("tmp/samples")),
        ("gallery+list", Some("tmp/samples"), Some("tmp/samples")),
        ("home", Some("tmp/samples/sample.md"), Some("tmp/samples")),
        ("library-overview", None, Some("tmp/samples")),
        ("settings", None, Some("tmp/samples")),
        ("settings/appearance", None, Some("tmp/samples")),
    ];
    for (page, path, workspace) in pages {
        let out = dir.join(format!("{}.png", page.replace('/', "-")));
        let out_text = out.display().to_string();
        let mut args = vec![
            "run".to_owned(),
            "-q".to_owned(),
            "-p".to_owned(),
            "aimio-app".to_owned(),
            "--example".to_owned(),
            "shot".to_owned(),
            "--".to_owned(),
            "--page".to_owned(),
            page.to_owned(),
            "--out".to_owned(),
            out_text,
        ];
        if let Some(path) = path {
            args.extend(["--path".to_owned(), path.to_owned()]);
        }
        if let Some(workspace) = workspace {
            args.extend(["--workspace".to_owned(), workspace.to_owned()]);
        }
        let arg_refs: Vec<&str> = args.iter().map(String::as_str).collect();
        cargo(&arg_refs, &format!("shot {page}"))?;
    }
    println!("自检图目录: {}", dir.display());
    Ok(())
}
