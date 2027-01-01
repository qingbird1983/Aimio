use super::*;

use aimio_markdown::parse::Heading;

fn outline(titles: &[&str]) -> Vec<Heading> {
    titles
        .iter()
        .map(|title| Heading {
            depth: 1,
            text: (*title).to_owned(),
            range: 0..0,
        })
        .collect()
}

#[test]
fn slugs_follow_github_rules_and_dedupe() {
    let slugs = heading_slugs(&outline(&[
        "Hello, World!",
        "中文 标题",
        "Hello, World!",
        "A  B",
        "snake_case-name",
    ]));
    assert_eq!(
        slugs,
        vec![
            "hello-world",
            "中文-标题",
            "hello-world-1",
            "a--b",
            "snake_case-name"
        ]
    );
    assert_eq!(percent_decode("%E4%B8%AD%E6%96%87"), "中文");
}

#[test]
fn resolve_link_handles_anchors_relative_docs_and_rejections() {
    let base = std::env::temp_dir().join(format!("aimio-resolve-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("sub")).unwrap();
    let doc = base.join("doc.md");
    let other = base.join("sub").join("other.md");
    std::fs::write(&doc, "# hi").unwrap();
    std::fs::write(&other, "# hi").unwrap();

    assert_eq!(
        resolve_link(" #Hello World ", &doc),
        LinkTarget::Anchor("hello world".into())
    );
    assert_eq!(
        resolve_link("#%E4%B8%AD", &doc),
        LinkTarget::Anchor("中".into())
    );
    assert_eq!(
        resolve_link("sub/other.md#Target", &doc),
        LinkTarget::Document {
            path: other.clone(),
            anchor: Some("target".into())
        }
    );
    assert_eq!(
        resolve_link("sub/other.md", &doc),
        LinkTarget::Document {
            path: other.clone(),
            anchor: None
        }
    );
    assert_eq!(resolve_link("#", &doc), LinkTarget::Unsupported);
    assert_eq!(resolve_link("", &doc), LinkTarget::Unsupported);
    assert_eq!(resolve_link("missing.md", &doc), LinkTarget::Unsupported);
    // other.txt 不存在 → Unsupported；存在时（下方新断言）走应用内打开。
    assert_eq!(resolve_link("sub/other.txt", &doc), LinkTarget::Unsupported);
    assert_eq!(resolve_link("doc.md", &doc), LinkTarget::Unsupported);
    assert_eq!(
        resolve_link("doc.md#hi", &doc),
        LinkTarget::Anchor("hi".into())
    );
    // 审计 40·11：应用内已开放格式（文本/图片只读查看器）走应用内 Document，
    // 未开放格式（pdf）仍走系统默认程序（LocalFile 由 open_target 兜底）。
    let note = base.join("sub").join("other.txt");
    std::fs::write(&note, "hello").unwrap();
    let photo = base.join("photo.png");
    std::fs::write(&photo, b"png").unwrap();
    assert_eq!(
        resolve_link("sub/other.txt", &doc),
        LinkTarget::Document {
            path: note.clone(),
            anchor: None
        }
    );
    assert_eq!(
        resolve_link("photo.png", &doc),
        LinkTarget::Document {
            path: photo.clone(),
            anchor: None
        }
    );
    let unopened = base.join("paper.pdf");
    std::fs::write(&unopened, b"pdf").unwrap();
    assert_eq!(resolve_link("paper.pdf", &doc), LinkTarget::Unsupported);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn resolve_link_rejects_unc_drive_absolute_and_directory_escape() {
    // 审计 43·1：resolve_link 与 resolve_local_file 同款防线——
    // UNC（SMB 连接外泄 NTLM 凭据）/ 盘符绝对路径 / `..` 逃出文档目录。
    let base = std::env::temp_dir().join(format!("aimio-link-guard-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("docs").join("sub")).unwrap();
    std::fs::create_dir_all(base.join("outside")).unwrap();
    let doc = base.join("docs").join("doc.md");
    std::fs::write(&doc, "# hi").unwrap();
    std::fs::write(base.join("outside").join("secret.md"), "# s").unwrap();

    for raw in [
        r"\\evil.example\share\note.md",
        "//evil.example/share/note.md",
        "q:/secret.md",
        r"q:\secret.md",
        "%71:/secret.md",
        "/outside/secret.md",
        r"\outside\secret.md",
        "../outside/secret.md",
        r"..\outside\secret.md",
        "%2e%2e/outside/secret.md",
        "sub/../../outside/secret.md",
    ] {
        assert_eq!(
            resolve_link(raw, &doc),
            LinkTarget::Unsupported,
            "{raw} must be rejected"
        );
    }
    // 正常相对链接不受影响。
    std::fs::write(base.join("docs").join("sub").join("ok.md"), "# ok").unwrap();
    assert!(matches!(
        resolve_link("sub/ok.md", &doc),
        LinkTarget::Document { .. }
    ));
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn open_target_classifies_urls_markdown_and_local_files() {
    let base = std::env::temp_dir().join(format!("aimio-open-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("sub")).unwrap();
    let doc = base.join("doc.md");
    let other = base.join("sub").join("other.md");
    let pdf = base.join("sub").join("report 1.pdf");
    let missing = base.join("missing.pdf");
    std::fs::write(&doc, "# hi").unwrap();
    std::fs::write(&other, "# hi").unwrap();
    std::fs::write(&pdf, "%PDF").unwrap();
    let _ = missing;

    assert_eq!(
        open_target("https://example.com/a?b=1", Some(&doc)),
        OpenTarget::Url("https://example.com/a?b=1".into())
    );
    assert_eq!(
        open_target("mailto:a@example.com", Some(&doc)),
        OpenTarget::Url("mailto:a@example.com".into())
    );
    assert_eq!(
        open_target("javascript:alert(1)", Some(&doc)),
        OpenTarget::Ignored
    );
    assert_eq!(
        open_target("file:///C:/Windows/win.ini", Some(&doc)),
        OpenTarget::Ignored
    );
    assert_eq!(
        open_target("#Hello World", Some(&doc)),
        OpenTarget::Anchor("hello world".into())
    );
    assert_eq!(
        open_target("sub/other.md#Target", Some(&doc)),
        OpenTarget::Document {
            path: other.clone(),
            anchor: Some("target".into())
        }
    );
    assert_eq!(
        open_target("sub/report%201.pdf#page=2", Some(&doc)),
        OpenTarget::LocalFile(pdf.clone())
    );
    assert_eq!(
        open_target("sub/missing.pdf", Some(&doc)),
        OpenTarget::Ignored
    );
    assert_eq!(open_target("missing.md", Some(&doc)), OpenTarget::Ignored);
    assert_eq!(
        open_target("C:\\temp\\report.pdf", Some(&doc)),
        OpenTarget::Ignored
    );
    assert_eq!(open_target("sub/other.md", None), OpenTarget::Ignored);
    assert_eq!(
        open_target("https://example.com", None),
        OpenTarget::Url("https://example.com".into())
    );
    assert_eq!(open_target("  ", Some(&doc)), OpenTarget::Ignored);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn open_target_restricts_local_files_to_safe_extensions_inside_doc_dir() {
    let base = std::env::temp_dir().join(format!("aimio-open-safe-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    let docs = base.join("docs");
    let outside = base.join("outside");
    std::fs::create_dir_all(docs.join("sub")).unwrap();
    std::fs::create_dir_all(&outside).unwrap();
    let doc = docs.join("doc.md");
    std::fs::write(&doc, "# hi").unwrap();
    for name in [
        "sub/ok.pdf",
        "sub/pic.PNG",
        "notes.txt",
        "data.json",
        "diagram.svg",
    ] {
        let path = docs.join(name);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "x").unwrap();
    }
    let outside_pdf = outside.join("secret.pdf");
    std::fs::write(&outside_pdf, "%PDF").unwrap();
    for name in [
        "notes.exe",
        "run.bat",
        "run.cmd",
        "script.ps1",
        "x.vbs",
        "x.js",
        "shortcut.lnk",
        "inst.msi",
        "x.scr",
        "x.reg",
        "x.com",
        "x.hta",
    ] {
        std::fs::write(docs.join(name), "x").unwrap();
    }

    // 未开放格式（pdf）与旧口径一致走系统默认程序；应用内已开放格式
    // （png/txt/json/svg，审计 40·11）升级为应用内 Document。
    for (safe, expected) in [
        ("sub/ok.pdf", OpenTarget::LocalFile(docs.join("sub/ok.pdf"))),
        (
            "sub/pic.PNG",
            OpenTarget::Document {
                path: docs.join("sub/pic.PNG"),
                anchor: None,
            },
        ),
        (
            "notes.txt",
            OpenTarget::Document {
                path: docs.join("notes.txt"),
                anchor: None,
            },
        ),
        (
            "data.json",
            OpenTarget::Document {
                path: docs.join("data.json"),
                anchor: None,
            },
        ),
        (
            "diagram.svg",
            OpenTarget::Document {
                path: docs.join("diagram.svg"),
                anchor: None,
            },
        ),
    ] {
        assert_eq!(
            open_target(safe, Some(&doc)),
            expected,
            "{safe} should stay openable inside the document directory"
        );
    }
    // 安全不变量（审计 40·11 修订）：恶意/可执行目标绝不进入 LocalFile（系统
    // 默认程序）。应用内已开放格式的脚本（bat/cmd/ps1/js，Phase-28 代码类）
    // 降险为只读查看器 Document——显示内容、从不执行；不在格式表的可执行类
    // （exe/msi/lnk/scr/com/reg/vbs/hta）保持 Ignored。
    for raw in ["run.bat", "run.cmd", "script.ps1", "x.js"] {
        assert!(
            matches!(open_target(raw, Some(&doc)), OpenTarget::Document { .. }),
            "{raw} de-escalates to the in-app read-only viewer"
        );
    }
    for raw in [
        "notes.exe",
        "x.vbs",
        "shortcut.lnk",
        "inst.msi",
        "x.scr",
        "x.reg",
        "x.com",
        "x.hta",
    ] {
        assert_eq!(
            open_target(raw, Some(&doc)),
            OpenTarget::Ignored,
            "{raw} must be rejected"
        );
    }
    for raw in [
        "../outside/secret.pdf",
        r"..\outside\secret.pdf",
        "sub/../../outside/secret.pdf",
        "%2e%2e/outside/secret.pdf",
        r"\\server\share\run.pdf",
        "//server/share/run.pdf",
        "%43:%5Cdocs%5Csub%5Cok.pdf",
    ] {
        assert_eq!(
            open_target(raw, Some(&doc)),
            OpenTarget::Ignored,
            "{raw} must be rejected"
        );
    }
    let absolute = docs.join("sub").join("ok.pdf");
    assert_eq!(
        open_target(absolute.to_str().unwrap(), Some(&doc)),
        OpenTarget::Ignored,
        "absolute local paths are rejected"
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn resolve_wiki_link_handles_names_relative_paths_anchors_and_missing() {
    let base = std::env::temp_dir().join(format!("aimio-wiki-link-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("docs").join("sub")).unwrap();
    std::fs::create_dir_all(base.join("other")).unwrap();
    let doc = base.join("docs").join("doc.md");
    let guide = base.join("docs").join("guide.md");
    let nested = base.join("docs").join("sub").join("nested.md");
    let other_guide = base.join("other").join("guide.md");
    let photo = base.join("docs").join("photo.png");
    for path in [&doc, &guide, &nested, &other_guide] {
        std::fs::write(path, "# hi").unwrap();
    }
    std::fs::write(&photo, b"png").unwrap();
    let files = vec![
        doc.clone(),
        guide.clone(),
        nested.clone(),
        other_guide.clone(),
        photo.clone(),
    ];
    let resolve =
        |target: &str, anchor: Option<&str>| resolve_wiki_link(target, anchor, &doc, &base, &files);
    assert_eq!(
        resolve("nested", None),
        WikiTarget::Document {
            path: nested.clone(),
            anchor: None
        }
    );
    assert_eq!(
        resolve("guide", Some("安装")),
        WikiTarget::Document {
            path: guide.clone(),
            anchor: Some("安装".into())
        }
    );
    assert_eq!(
        resolve("sub/nested", None),
        WikiTarget::Document {
            path: nested.clone(),
            anchor: None
        }
    );
    assert_eq!(
        resolve("sub/nested.md", None),
        WikiTarget::Document {
            path: nested.clone(),
            anchor: None
        }
    );
    // 忽略大小写（精确优先，缺精确才回落）。
    assert_eq!(
        resolve("NESTED", None),
        WikiTarget::Document {
            path: nested.clone(),
            anchor: None
        }
    );
    // 空目标 + 锚点 = 同文档锚点；目标指向自身：有锚点 → Anchor，无锚点 → Missing。
    assert_eq!(resolve("", Some("本章")), WikiTarget::Anchor("本章".into()));
    assert_eq!(resolve("doc", None), WikiTarget::Missing);
    assert_eq!(resolve("doc", Some("hi")), WikiTarget::Anchor("hi".into()));
    // 缺失与非 Markdown 目标 → Missing。
    assert_eq!(resolve("nope", None), WikiTarget::Missing);
    assert_eq!(resolve("photo.png", None), WikiTarget::Missing);
    assert_eq!(resolve("photo", None), WikiTarget::Missing);
    // 同名多候选：当前文档同目录优先（docs/guide.md 胜过 other/guide.md）。
    assert_eq!(
        resolve("guide", None),
        WikiTarget::Document {
            path: guide.clone(),
            anchor: None
        }
    );
    // 无同目录候选时按工作区相对路径字典序第一（docs/guide.md 胜过 other/guide.md）。
    let note = base.join("note.md");
    std::fs::write(&note, "# hi").unwrap();
    let files = vec![other_guide.clone(), guide.clone(), note.clone()];
    assert_eq!(
        resolve_wiki_link("guide", None, &note, &base, &files),
        WikiTarget::Document {
            path: guide.clone(),
            anchor: None
        }
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn resolve_wiki_link_rejects_escapes_and_absolute_paths() {
    let base = std::env::temp_dir().join(format!("aimio-wiki-guard-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("ws").join("docs")).unwrap();
    std::fs::create_dir_all(base.join("outside")).unwrap();
    let ws = base.join("ws");
    let doc = ws.join("docs").join("doc.md");
    let outside_doc = base.join("outside").join("secret.md");
    let top = ws.join("top.md");
    std::fs::write(&doc, "# hi").unwrap();
    std::fs::write(&outside_doc, "# secret").unwrap();
    std::fs::write(&top, "# top").unwrap();
    let files = vec![doc.clone(), outside_doc.clone(), top.clone()];
    for raw in [
        "../../outside/secret",
        "../../outside/secret.md",
        r"..\..\outside\secret.md",
        r"\\evil.example\share\note.md",
        "//evil.example/share/note.md",
        "q:/secret.md",
        r"q:\secret.md",
        "/etc/passwd",
    ] {
        assert_eq!(
            resolve_wiki_link(raw, None, &doc, &ws, &files),
            WikiTarget::Missing,
            "{raw} must be rejected"
        );
    }
    // 文件表里越出工作区根的条目也不允许被按名命中。
    assert_eq!(
        resolve_wiki_link("secret", None, &doc, &ws, &files),
        WikiTarget::Missing
    );
    // 仍在工作区根内的 `..` 相对路径合法。
    assert_eq!(
        resolve_wiki_link("../top", None, &doc, &ws, &files),
        WikiTarget::Document {
            path: top.clone(),
            anchor: None
        }
    );
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn resolve_wiki_image_resolves_images_and_rejects_others() {
    let base = std::env::temp_dir().join(format!("aimio-wiki-image-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(base.join("ws").join("docs").join("pics")).unwrap();
    std::fs::create_dir_all(base.join("ws").join("assets")).unwrap();
    let ws = base.join("ws");
    let doc = ws.join("docs").join("doc.md");
    let local = ws.join("docs").join("local.png");
    let rel = ws.join("docs").join("pics").join("rel.png");
    let remote = ws.join("assets").join("pic.png");
    let note = ws.join("docs").join("note.txt");
    let outside = base.join("outside.png");
    for path in [&doc, &note] {
        std::fs::write(path, "x").unwrap();
    }
    for path in [&local, &rel, &remote, &outside] {
        std::fs::write(path, b"png").unwrap();
    }
    let files = vec![local.clone(), rel.clone(), remote.clone(), note.clone()];
    assert_eq!(
        resolve_wiki_image("local.png", &doc, &ws, &files),
        Some(local.clone())
    );
    assert_eq!(
        resolve_wiki_image("pics/rel.png", &doc, &ws, &files),
        Some(rel)
    );
    assert_eq!(
        resolve_wiki_image("pic.png", &doc, &ws, &files),
        Some(remote)
    );
    assert_eq!(resolve_wiki_image("note.txt", &doc, &ws, &files), None);
    assert_eq!(resolve_wiki_image("missing.png", &doc, &ws, &files), None);
    assert_eq!(resolve_wiki_image("q:/x.png", &doc, &ws, &files), None);
    // 越出工作区根（`../../outside.png` 与文件表外条目）拒绝。
    assert_eq!(
        resolve_wiki_image("../../outside.png", &doc, &ws, &files),
        None
    );
    let files = vec![local.clone(), outside.clone()];
    assert_eq!(resolve_wiki_image("outside.png", &doc, &ws, &files), None);
    let _ = std::fs::remove_dir_all(&base);
}

#[test]
fn wiki_href_roundtrip_and_resolution() {
    assert_eq!(
        parse_wiki_href("[[guide]]"),
        Some(("guide".to_owned(), None))
    );
    assert_eq!(
        parse_wiki_href("[[guide#Install]]"),
        Some(("guide".to_owned(), Some("Install".to_owned())))
    );
    assert_eq!(
        parse_wiki_href("[[#section]]"),
        Some((String::new(), Some("section".to_owned())))
    );
    assert!(is_wiki_href("[[doc#a]]"));
    assert!(!is_wiki_href("[[doc|alias]]"));
    assert!(!is_wiki_href("[[doc"));
    assert!(!is_wiki_href("plain.md"));

    let base = std::env::temp_dir().join(format!("aimio-wiki-href-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&base);
    std::fs::create_dir_all(&base).unwrap();
    let doc = base.join("doc.md");
    let target = base.join("guide.md");
    std::fs::write(&doc, "# doc").unwrap();
    std::fs::write(&target, "# guide").unwrap();
    let files = vec![doc.clone(), target.clone()];
    assert_eq!(
        resolve_wiki_href("[[guide#Install]]", &doc, &base, &files),
        Some(WikiTarget::Document {
            path: target.clone(),
            anchor: Some("install".to_owned())
        })
    );
    assert_eq!(
        resolve_wiki_href("[[#local]]", &doc, &base, &files),
        Some(WikiTarget::Anchor("local".to_owned()))
    );
    assert_eq!(
        resolve_wiki_href("[[nope]]", &doc, &base, &files),
        Some(WikiTarget::Missing)
    );
    assert_eq!(resolve_wiki_href("guide.md", &doc, &base, &files), None);
    let scanned = vec![(base.clone(), crate::scan::scan(&base))];
    let files_in_tree = crate::scan::scanned_files(&scanned, &base).expect("scanned root");
    assert!(files_in_tree.contains(&doc) && files_in_tree.contains(&target));
    assert!(crate::scan::collect_files(&base).contains(&target));
    let _ = std::fs::remove_dir_all(&base);
}
