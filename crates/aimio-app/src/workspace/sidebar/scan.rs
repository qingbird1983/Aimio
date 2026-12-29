//! 工作区目录扫描调度（Q-234 自 `mod.rs` 拆出守体积）：全量重扫 / 单工作区刷新与回填。
//!
//! 后台扫描 = `std::thread` + `mpsc`（cpui 官方后台模式）；代次丢弃过期结果。
//! 全量重扫替换 `app.scanned` 并清空全部目录缓存/节点快照；单工作区刷新只合并目标根、
//! 只清该根下的缓存（其他工作区保持不动）。

use std::path::{Path, PathBuf};
use std::sync::mpsc;

use crate::app::App;
use crate::workspace;

/// 全量重扫全部工作区（仅手动重扫 / 快速打开索引按需触发；日常进入目录不调用）。
/// 一个工作线程扫全部，完成后一次回传；代次丢弃过期结果。
pub(crate) fn rescan(app: &mut App) {
    app.scan_generation += 1;
    // 已有扫描在跑：只登记「落地后再扫一次」，避免连续文件操作叠加全量扫描。
    if app.scan_rx.is_some() {
        app.scan_pending = true;
        return;
    }
    start_scan(app, app.workspaces.clone(), true);
}

/// 只重扫当前工作区并合并回填（Q-234 刷新按钮）：其他工作区的扫描结果与目录缓存保持不动。
pub(crate) fn refresh_workspace(app: &mut App, root: PathBuf) {
    if app.scan_rx.is_some() {
        // 在途扫描（可能全量）落地后再补一次全量扫描，保证当前工作区刷新落地。
        app.scan_pending = true;
        return;
    }
    app.scan_generation += 1;
    start_scan(app, vec![root], false);
}

fn start_scan(app: &mut App, roots: Vec<PathBuf>, full: bool) {
    let generation = app.scan_generation;
    app.scan_full = full;
    let (tx, rx) = mpsc::channel();
    app.scan_rx = Some(rx);
    let waker = app.ui_waker.clone();
    std::thread::spawn(move || {
        let trees: Vec<(PathBuf, workspace::ScanOutcome)> = roots
            .into_iter()
            .map(|root| {
                let tree = workspace::scan(&root);
                (root, tree)
            })
            .collect();
        let _ = tx.send((generation, trees));
        // 完成即唤醒 UI 请求新帧（审计 43·4）：immediate-mode 只在有事件时跑帧，
        // 不唤醒的话大库扫描结果要等下一次输入事件才落地（最小化时延迟更久）；
        // 与 gallery/data.rs 等其余 spawn 点同款。
        if let Some(waker) = waker {
            waker.wake();
        }
    });
}

/// 每帧收割一次在途扫描;代次不匹配(期间又增删了工作区)则丢弃。
pub(crate) fn poll_scan(app: &mut App) {
    let Some(result) = app.scan_rx.as_ref().map(|rx| rx.try_recv()) else {
        return;
    };
    let (generation, trees) = match result {
        Ok(value) => value,
        Err(std::sync::mpsc::TryRecvError::Empty) => return,
        Err(std::sync::mpsc::TryRecvError::Disconnected) => {
            // 线程异常退出：释放通道，别让后续重扫永远卡在「在途」。
            app.scan_rx = None;
            app.scan_pending = false;
            return;
        }
    };
    app.scan_rx = None;
    if app.scan_pending {
        // 在途期间工作区 / 文件又变了：旧结果作废，按当前工作区补扫一次。
        app.scan_pending = false;
        rescan(app);
        return;
    }
    if generation == app.scan_generation {
        let full = app.scan_full;
        // 落地前按当前工作区过滤，杜绝已移除工作区经在途扫描复活。
        let trees: Vec<(PathBuf, workspace::ScanOutcome)> = trees
            .into_iter()
            .filter(|(root, _)| app.workspaces.contains(root))
            .collect();
        let scanned_roots: Vec<PathBuf> = trees.iter().map(|(root, _)| root.clone()).collect();
        if full {
            app.scanned = trees;
            // 全量扫描落地成功才算完成（审计 41）：发起即置位会让被作废的扫描
            // （如发起后移除工作区）永久卡死快速打开的按需补扫。
            app.full_scan_done = true;
            // 全量重扫可能包含外部改动：两层目录缓存与节点文件整体作废，按需重读 live。
            app.dir_cache.clear();
            app.sidebar_loaded.clear();
            if app.config_file.is_some()
                && let Some(dir) = aimio_config::workspaces_data_dir()
            {
                let _ = aimio_workspace::clear_tree_snapshots(&dir);
            }
        } else {
            // 单工作区刷新：只合并本次目标的扫描结果、只清这些根下的缓存与节点快照。
            for (root, outcome) in trees {
                if let Some(slot) = app.scanned.iter_mut().find(|(entry, _)| entry == &root) {
                    slot.1 = outcome;
                } else {
                    app.scanned.push((root, outcome));
                }
            }
            app.scanned
                .retain(|(root, _)| app.workspaces.contains(root));
            let under_scanned = |path: &Path| {
                scanned_roots
                    .iter()
                    .any(|root| crate::workspace::path_starts_with(path, root))
            };
            app.dir_cache.retain(|path, _| !under_scanned(path));
            app.sidebar_loaded.retain(|path| !under_scanned(path));
            if app.config_file.is_some()
                && let Some(dir) = aimio_config::workspaces_data_dir()
            {
                for root in &scanned_roots {
                    aimio_workspace::remove_workspace_nodes(&dir, root);
                }
            }
        }
        // 新扫描树落地:文件夹卡的纸源缓存整体失效(gallery 按代次重建)。
        app.scan_epoch += 1;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use cpui_test::{Harness, Role, Setup};
    use std::time::Duration;

    fn temp_dir(tag: &str) -> PathBuf {
        std::env::temp_dir().join(format!(
            "aimio-scan-{tag}-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .expect("time")
                .as_nanos()
        ))
    }

    #[test]
    fn refresh_workspace_only_rescans_and_merges_target_root() {
        let base = temp_dir("refresh-root");
        let a = base.join("a");
        let b = base.join("b");
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        std::fs::write(a.join("old.md"), "old").unwrap();
        std::fs::write(b.join("old.md"), "old").unwrap();
        let mut app = App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.workspaces = vec![a.clone(), b.clone()];
        app.config.workspaces = vec![a.display().to_string(), b.display().to_string()];
        app.scanned = vec![
            (a.clone(), workspace::scan(&a)),
            (b.clone(), workspace::scan(&b)),
        ];
        app.sidebar_loaded.insert(a.join("sub"));
        app.sidebar_loaded.insert(b.join("sub"));
        // 磁盘新增：a 的新文件应由刷新反映；b 的新文件不应被这次刷新扫到。
        std::fs::write(a.join("new.md"), "new").unwrap();
        std::fs::write(b.join("other-new.md"), "new").unwrap();

        refresh_workspace(&mut app, a.clone());
        assert!(!app.scan_full, "workspace refresh is a single-root scan");
        let generation = app.scan_generation;
        let (tx, rx) = mpsc::channel();
        app.scan_rx = Some(rx);
        tx.send((generation, vec![(a.clone(), workspace::scan(&a))]))
            .unwrap();
        poll_scan(&mut app);

        assert!(app.scan_rx.is_none());
        assert_eq!(app.scanned.len(), 2, "other workspace scan result is kept");
        let entries_of = |root: &PathBuf| {
            app.scanned
                .iter()
                .find(|(entry, _)| entry == root)
                .map(|(_, outcome)| {
                    outcome
                        .entries
                        .iter()
                        .map(|e| e.name.clone())
                        .collect::<Vec<_>>()
                })
                .expect("scanned entry")
        };
        assert!(
            entries_of(&a).iter().any(|name| name == "new.md"),
            "target workspace scan result is merged in"
        );
        assert!(
            !entries_of(&b).iter().any(|name| name == "other-new.md"),
            "other workspace keeps its previous scan result"
        );
        assert!(
            !app.sidebar_loaded.contains(&a.join("sub")),
            "target cache cleared"
        );
        assert!(
            app.sidebar_loaded.contains(&b.join("sub")),
            "other workspace cache stays"
        );
        assert!(app.scan_epoch > 0);
        let _ = std::fs::remove_dir_all(&base);
    }

    /// 审计 41:`full_scan_done` 只在全量扫描落地成功时置位——发起即置位会让被作废的
    /// 扫描(发起后移除工作区)永久卡死快速打开的按需补扫,索引无法自愈。
    #[test]
    fn full_scan_done_is_set_only_when_a_full_scan_lands() {
        let base = temp_dir("full-done");
        let a = base.join("a");
        std::fs::create_dir_all(&a).unwrap();
        let mut app = App::new(
            None,
            true,
            aimio_config::Config::default(),
            None,
            None,
            None,
        );
        app.workspaces = vec![a.clone()];
        assert!(!app.full_scan_done);

        // 发起不置位;发起后代次变化(模拟移除工作区)→ 结果作废,也不置位。
        rescan(&mut app);
        assert!(!app.full_scan_done, "rescan start alone must not mark done");
        let stale = app.scan_generation - 1;
        let (tx, rx) = mpsc::channel();
        app.scan_rx = Some(rx);
        tx.send((stale, vec![(a.clone(), workspace::scan(&a))]))
            .unwrap();
        poll_scan(&mut app);
        assert!(app.scan_rx.is_none());
        assert!(
            !app.full_scan_done,
            "a discarded scan must not mark the index complete"
        );

        // 代次匹配的全量落地:置位,快速打开不再重复触发。
        rescan(&mut app);
        let generation = app.scan_generation;
        let (tx, rx) = mpsc::channel();
        app.scan_rx = Some(rx);
        tx.send((generation, vec![(a.clone(), workspace::scan(&a))]))
            .unwrap();
        poll_scan(&mut app);
        assert!(app.full_scan_done, "a landed full scan marks done");
        let _ = std::fs::remove_dir_all(&base);
    }

    fn pixel(harness: &Harness<crate::app::App>, width: f32, x: f32, y: f32) -> u32 {
        let snapshot = harness.snapshot();
        let scale = snapshot.width as f32 / width;
        let at = (y * scale) as usize * snapshot.width as usize + (x * scale) as usize;
        snapshot.pixels[at] & 0x00ff_ffff
    }

    fn button_pixels(harness: &Harness<crate::app::App>, rect: cpui::Rect) -> Vec<u32> {
        let mut out = Vec::new();
        let mut y = rect.y.floor() as i32;
        while y <= (rect.y + rect.h).ceil() as i32 {
            let mut x = rect.x.floor() as i32;
            while x <= (rect.x + rect.w).ceil() as i32 {
                out.push(pixel(harness, 1100., x as f32, y as f32));
                x += 1;
            }
            y += 1;
        }
        out
    }

    /// 刷新按钮在扫描在途期间持续循环旋转（不停请求重绘），扫描结束后回到静止图标。
    #[test]
    fn refresh_button_spins_while_scanning_and_stops_after() {
        let base = temp_dir("spin");
        let root = base.join("ws");
        std::fs::create_dir_all(&root).unwrap();
        let doc = root.join("doc.md");
        std::fs::write(&doc, "# Doc\n").unwrap();
        let setup = Setup::new()
            .size(1100, 760)
            .theme(crate::theme(false))
            .motion(true);
        let mut harness = Harness::with(
            setup,
            crate::boot::offscreen("document", Some(doc), Some(root.clone()), false),
        );
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);
        let name = root.file_name().unwrap().to_string_lossy().into_owned();
        harness.click(Role::TreeItem, &name);
        crate::boot_offscreen::wait_idle(&mut harness, 30_000);

        let btn = harness
            .get(Role::Button, aimio_i18n::tr("workspace-refresh"))
            .rect();
        let center = (btn.x + btn.w / 2., btn.y + btn.h / 2.);
        harness.move_to(center);
        harness.settle();
        let rest = button_pixels(&harness, btn);

        // 注入未完成的在途扫描：刷新按钮应持续旋转，不停请求重绘。
        let (tx, rx) = mpsc::channel::<(u64, Vec<(PathBuf, aimio_workspace::ScanOutcome)>)>();
        harness.app.scan_rx = Some(rx);
        harness.app.scan_full = false;
        harness.frame();
        harness.advance(Duration::from_millis(200));
        let first = button_pixels(&harness, btn);
        assert_ne!(
            first, rest,
            "refresh icon rotates while a scan is in flight"
        );
        harness.advance(Duration::from_millis(200));
        let later = button_pixels(&harness, btn);
        assert_ne!(
            later, first,
            "rotation keeps going while the scan is unfinished"
        );
        assert_ne!(
            later, rest,
            "rotation loops instead of parking at the resting icon"
        );

        // 扫描结束（通道断开 → poll_scan 清在途）：回到静止图标并停止请求重绘。
        drop(tx);
        harness.settle();
        let done = button_pixels(&harness, btn);
        assert_eq!(done, rest, "refresh icon rests again when scanning ends");
        let _ = std::fs::remove_dir_all(&base);
    }
}
