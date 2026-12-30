//! app 远程图片适配（Phase-18 / Q-211）：线程/waker/磁盘缓存 + `aimio-update` 下载；
//! 远程会话状态机（就绪/失败/在途、16/64MiB 预算 LRU、inflight 上限）在核心
//! `aimio_markdown::media::image::remote::RemoteImageService`。网络只在 `aimio-update`。
//!
//! Q-211：下载、磁盘缓存读取与解码全部在后台线程完成（不再占 UI 帧），结果经通道回传
//! 后注入会话缓存；UI 帧只收发状态。

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{self, Receiver, TryRecvError};
use std::time::Duration;

use aimio_markdown::media::image::decode::{self, ScaleTo};
use aimio_markdown::media::image::remote::{RemoteImageService, RemoteLookup, retry_delay};
use aimio_markdown::media::image::{DecodedImage, ImageContent};
use cpui::Ui;

use super::adapters::CpuiCodec;

/// 后台解码任务（下载/磁盘读取 + 解码一体）；结果经通道回 UI 线程注入。
struct DecodeJob {
    max_px: u32,
    /// 变宽升级：失败时保留旧图，不标记失败、不反复重试。
    upgrade: bool,
    /// 是否允许联网下载（`still` 禁止）；失败时据此决定是否进入退避重试。
    allow_download: bool,
    /// 最近一次被宿主 `poll` 观察到的帧 tick（未被观察超过一帧的任务释放 inflight 名额）。
    observed_tick: u64,
    rx: Receiver<Result<DecodedImage, ()>>,
}

/// 同时在飞的下载/解码任务上限（审计 35·12）：一屏几十张远程图同时起飞会互相
/// 挤占（每任务一线程，弱网下首屏互相拖慢）；超出的 URL 让位保持待加载，
/// 收割腾出名额后下帧按布局顺序补发。
const REMOTE_INFLIGHT_LIMIT: usize = 8;

/// 在飞名额是否已满（含变宽升级任务）。
fn inflight_full(remote: &RemoteImages) -> bool {
    remote.decodes.len() >= REMOTE_INFLIGHT_LIMIT
}

/// 初始下载失败后的退避状态（Q-211 修复）：等待期内保持 Pending 以保留上层观察清单。
struct RetryState {
    attempts: u32,
    next_at: Duration,
}

/// 远程图片会话（App 字段，由阅读覆盖层传给远程加载状态机）。
#[derive(Default)]
pub(crate) struct RemoteImages {
    service: RemoteImageService,
    /// 在途后台任务（url → 解码任务）。
    decodes: HashMap<String, DecodeJob>,
    /// 下载失败后的重试退避（url → 失败次数与下次可试时间）。
    retries: HashMap<String, RetryState>,
    /// 变宽升级失败过的 URL（磁盘缓存缺失/损坏）：不再反复起线程重试。
    upgrade_failed: HashSet<String>,
    proxy: Option<String>,
    cache_root: Option<PathBuf>,
    pruned_for: Option<PathBuf>,
    /// 当前 UI 帧 tick（`begin_frame` 递增；`poll` 记录观察、`end_frame` 收割并释放失联名额）。
    tick: u64,
    /// 当前主窗帧时钟（`set_frame_now` 写入；离屏缩略栅格化复用该时间，避免
    /// 每次新建离屏 Context 的 `elapsed=0` 让退避时间停滞；审计 45·12）。
    frame_now: Duration,
}

impl RemoteImages {
    /// 记录一次初始下载失败：`Some(delay)` 表示已安排重试（保持 Pending，让上层继续观察
    /// 该 URL），`None` 表示达到尝试上限转 Failed。
    fn schedule_retry(&mut self, url: &str, now: Duration) -> Option<Duration> {
        let attempt = self.retries.get(url).map_or(0, |state| state.attempts) + 1;
        let delay = retry_delay(attempt)?;
        self.retries.insert(
            url.to_owned(),
            RetryState {
                attempts: attempt,
                next_at: now + delay,
            },
        );
        Some(delay)
    }

    fn retry_waiting(&self, url: &str, now: Duration) -> bool {
        self.retries
            .get(url)
            .is_some_and(|state| now < state.next_at)
    }

    /// 退避等待剩余时长（等待期外返回 None）；离屏缩略栅格化按此节流，不每帧重栅格化。
    pub(crate) fn retry_wait_remaining(&self, url: &str) -> Option<Duration> {
        self.retries.get(url).and_then(|state| {
            (self.frame_now < state.next_at).then_some(state.next_at - self.frame_now)
        })
    }

    /// 设置当前主窗帧时钟（离屏栅格化中的 `poll` 沿用主窗时间基准）。
    pub(crate) fn set_frame_now(&mut self, now: Duration) {
        self.frame_now = now;
    }
    /// 每帧由调用方刷新当前代理与缓存根目录（配置改动当帧生效）；首次拿到缓存根时清理一次。
    pub(crate) fn configure(&mut self, proxy: Option<String>, cache_root: Option<PathBuf>) {
        if cache_root.is_some() && self.pruned_for != cache_root {
            if let Some(root) = &cache_root {
                aimio_update::prune_remote_image_cache(root);
            }
            self.pruned_for = cache_root.clone();
        }
        self.proxy = proxy;
        self.cache_root = cache_root;
    }

    #[cfg(test)]
    pub(crate) fn configured_cache_root(&self) -> Option<&std::path::Path> {
        self.cache_root.as_deref()
    }

    /// 每帧开头推进观察 tick（与 `end_frame` 成对）。
    pub(crate) fn begin_frame(&mut self) {
        self.tick = self.tick.wrapping_add(1);
    }

    /// 每帧末尾：收割全部已就绪后台结果（即使 URL 已离开观察清单），并释放本帧未被
    /// 任何宿主轮询的任务名额（切回阅读/切布局后旧解码不再长期占满 8 个 inflight）。
    pub(crate) fn end_frame(&mut self, ui: &mut Ui<'_>) {
        let now = ui.elapsed();
        for delay in self.harvest_and_prune(now) {
            ui.request_repaint_after(delay);
        }
    }

    fn harvest_and_prune(&mut self, now: Duration) -> Vec<Duration> {
        let mut delays = Vec::new();
        let urls: Vec<String> = self.decodes.keys().cloned().collect();
        for url in urls {
            enum Outcome {
                Ready(DecodedImage, u32),
                Failed(bool, bool),
                Pending,
            }
            let outcome = match self.decodes.get(&url).map(|job| job.rx.try_recv()) {
                Some(Ok(Ok(decoded))) => {
                    let px = self.decodes[&url].max_px;
                    Outcome::Ready(decoded, px)
                }
                Some(Ok(Err(()))) | Some(Err(TryRecvError::Disconnected)) => {
                    let job = &self.decodes[&url];
                    Outcome::Failed(job.upgrade, job.allow_download)
                }
                Some(Err(TryRecvError::Empty)) | None => Outcome::Pending,
            };
            match outcome {
                Outcome::Ready(decoded, px) => {
                    self.decodes.remove(&url);
                    self.retries.remove(&url);
                    self.service.insert_ready(&url, decoded.into_content(), px);
                }
                Outcome::Failed(upgrade, allow_download) => {
                    self.decodes.remove(&url);
                    if let Some(delay) = handle_failure(self, &url, upgrade, allow_download, now) {
                        delays.push(delay);
                    }
                }
                Outcome::Pending => {}
            }
        }
        if self.tick > 0 {
            self.decodes.retain(|_, job| job.observed_tick >= self.tick);
        }
        delays
    }

    /// 丢弃会话内全部条目（切文档 / 清文档时调用；磁盘缓存 LRU 保留）。
    pub(crate) fn clear(&mut self) {
        self.service.clear();
        self.decodes.clear();
        self.retries.clear();
        self.upgrade_failed.clear();
    }
}

/// 用本帧排版需求替换远程观察表（`wanted` 已按布局顺序去重并取最大像素宽）；
/// 离开视口的 URL 随之移除（审计 45·13：不再被 `poll` 刷新 `observed_tick`，
/// 在途任务帧末自然释放 inflight 名额）。
pub(crate) fn observe(watch: &mut Vec<(String, u32)>, wanted: Vec<(String, u32)>) {
    *watch = wanted;
}

/// 完成/最终失败的 URL 从观察表移除（保持其余顺序）。
pub(crate) fn forget(watch: &mut Vec<(String, u32)>, url: &str) {
    if let Some(index) = watch.iter().position(|(existing, _)| existing == url) {
        watch.remove(index);
    }
}

/// 远程图片状态（判定与读取分开，供统一基座覆盖层加载状态机使用）。
pub(crate) enum RemoteState {
    Ready(ImageContent),
    Pending,
    Failed,
}

/// 触发/轮询远程图片加载并返回当前状态（缓存命中、下载发起、在途轮询；不绘制）。
pub(crate) fn poll(
    ui: &mut Ui<'_>,
    url: &str,
    max_px: u32,
    still: bool,
    remote: &mut RemoteImages,
) -> RemoteState {
    sync(remote, ui, url, max_px, still);
    // 后台任务在途：保持 Pending 让覆盖层继续轮询，完成后由下一帧注入重绘。
    if remote.decodes.contains_key(url) {
        return RemoteState::Pending;
    }
    match remote.service.lookup(url) {
        RemoteLookup::Ready(content, _) => RemoteState::Ready((*content).clone()),
        RemoteLookup::Failed => RemoteState::Failed,
        RemoteLookup::Pending | RemoteLookup::Missing => RemoteState::Pending,
    }
}

fn is_settled(service: &RemoteImageService, url: &str) -> bool {
    matches!(
        service.lookup(url),
        RemoteLookup::Ready(..) | RemoteLookup::Failed
    )
}

/// 单个后台任务失败的统一处理：升级失败保留旧图；初始下载按退避重试，
/// 等待期内保持 Pending；达到上限或 `still`（禁下载）才转 Failed。
fn handle_failure(
    remote: &mut RemoteImages,
    url: &str,
    upgrade: bool,
    allow_download: bool,
    now: Duration,
) -> Option<Duration> {
    if upgrade {
        remote.upgrade_failed.insert(url.to_owned());
        return None;
    }
    if allow_download && let Some(delay) = remote.schedule_retry(url, now) {
        return Some(delay);
    }
    remote.retries.remove(url);
    remote.service.mark_failed(url);
    None
}

fn sync(remote: &mut RemoteImages, ui: &mut Ui<'_>, url: &str, max_px: u32, still: bool) {
    // 本帧轮询过该 URL = 仍被宿主观察，计入当前帧 tick（未再观察的任务帧末释放名额）。
    if let Some(job) = remote.decodes.get_mut(url) {
        job.observed_tick = remote.tick;
    }
    let now = remote.frame_now;
    // 先收割该 URL 的后台任务结果。
    let harvest = match remote.decodes.get(url) {
        None => None,
        Some(job) => match job.rx.try_recv() {
            Ok(Ok(decoded)) => Some(Ok((decoded, job.max_px))),
            Ok(Err(())) | Err(TryRecvError::Disconnected) => {
                Some(Err((job.upgrade, job.allow_download)))
            }
            Err(TryRecvError::Empty) => None,
        },
    };
    match harvest {
        Some(Ok((decoded, px))) => {
            remote.decodes.remove(url);
            remote.retries.remove(url);
            remote.service.insert_ready(url, decoded.into_content(), px);
        }
        Some(Err((upgrade, allow_download))) => {
            remote.decodes.remove(url);
            if let Some(delay) = handle_failure(remote, url, upgrade, allow_download, now) {
                ui.request_repaint_after(delay);
            }
        }
        None => {}
    }
    if remote.service.is_oversized(url) {
        return;
    }
    // 显示变宽（切分栏→预览 / 拉宽窗口）而缓存是按更小宽度解码的：从磁盘缓存后台重解码升级。
    if remote.service.needs_upgrade(url, max_px) {
        if !remote.decodes.contains_key(url)
            && !remote.upgrade_failed.contains(url)
            && !inflight_full(remote)
            && let Some(root) = remote.cache_root.clone()
        {
            spawn_decode(remote, ui, url, max_px, true, false, root);
        }
        return;
    }
    // 下载失败退避等待期内不重复发起；到期由 request_repaint_after 唤醒重试。
    if remote.retry_waiting(url, now) || remote.decodes.contains_key(url) {
        return;
    }
    // 已就绪或最终失败不再起任务；遗留的无任务 Pending（例如并发上限让位）继续往下启动。
    if is_settled(&remote.service, url) {
        return;
    }
    let Some(cache_root) = remote.cache_root.clone() else {
        remote.service.mark_failed(url);
        return;
    };
    // 在飞已满：让位保持待加载，收割腾出名额后下帧补发（观察表按布局顺序，
    // 每帧先到的 URL 优先启动；审计 35·12）。首屏图片与文字一起尽快回填；
    // 视口外图片由排版懒登记，滚动接近再发起（Q-211）。
    if inflight_full(remote) {
        return;
    }
    remote.service.mark_pending(url);
    spawn_decode(remote, ui, url, max_px, false, !still, cache_root);
}

#[allow(clippy::too_many_arguments)]
fn spawn_decode(
    remote: &mut RemoteImages,
    ui: &mut Ui<'_>,
    url: &str,
    max_px: u32,
    upgrade: bool,
    allow_download: bool,
    cache_root: PathBuf,
) {
    let (tx, rx) = mpsc::channel();
    remote.decodes.insert(
        url.to_owned(),
        DecodeJob {
            max_px,
            upgrade,
            allow_download,
            observed_tick: remote.tick,
            rx,
        },
    );
    let target = url.to_owned();
    let proxy = remote.proxy.clone();
    let waker = ui.waker();
    std::thread::spawn(move || {
        let result = decode_remote(
            &target,
            max_px,
            &cache_root,
            proxy.as_deref(),
            allow_download,
        );
        let _ = tx.send(result);
        waker.wake();
    });
}

/// 查看器图集切换（Q-245）：按长边上限解码远程图（读磁盘缓存或下载；后台线程调用）。
pub(crate) fn load_remote_image_raw(
    url: &str,
    edge: u32,
    cache_root: &Path,
    proxy: Option<&str>,
) -> Result<DecodedImage, ()> {
    let limit = Some(ScaleTo::Edge(edge));
    if let Some(bytes) = aimio_update::read_cached_remote_image(cache_root, url) {
        return decode::decode_bytes_scaled_raw(&bytes, limit, &CpuiCodec).map_err(|_| ());
    }
    let path = aimio_update::fetch_remote_image(url, cache_root, proxy).map_err(|_| ())?;
    let bytes = std::fs::read(&path).map_err(|_| ())?;
    decode::decode_bytes_scaled_raw(&bytes, limit, &CpuiCodec).map_err(|_| ())
}

/// 后台任务：磁盘缓存读取/下载与解码全在线程内完成。
fn decode_remote(
    url: &str,
    max_px: u32,
    cache_root: &Path,
    proxy: Option<&str>,
    allow_download: bool,
) -> Result<DecodedImage, ()> {
    if let Some(bytes) = aimio_update::read_cached_remote_image(cache_root, url) {
        return match decode::decode_bytes_scaled_raw(
            &bytes,
            Some(ScaleTo::Width(max_px)),
            &CpuiCodec,
        ) {
            Ok(image) => Ok(image),
            Err(_) => {
                // 缓存命中只验大小不验内容（审计 18·8）：解码失败说明文件损坏——删掉它。
                let _ =
                    std::fs::remove_file(aimio_update::remote_image_cache_path(cache_root, url));
                Err(())
            }
        };
    }
    if !allow_download {
        return Err(());
    }
    let path = aimio_update::fetch_remote_image(url, cache_root, proxy).map_err(|_| ())?;
    let bytes = std::fs::read(&path).map_err(|_| ())?;
    decode::decode_bytes_scaled_raw(&bytes, Some(ScaleTo::Width(max_px)), &CpuiCodec)
        .map_err(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;
    use aimio_markdown::media::image::remote::REMOTE_IMAGE_MAX_ATTEMPTS;

    #[test]
    fn failed_download_backs_off_then_stops_at_attempt_limit() {
        let mut remote = RemoteImages::default();
        remote.service.mark_pending("badge");
        let mut now = Duration::from_secs(10);
        for attempt in 1..REMOTE_IMAGE_MAX_ATTEMPTS {
            let delay = remote
                .schedule_retry("badge", now)
                .expect("scheduled retry");
            assert!(remote.retry_waiting("badge", now));
            assert!(!remote.retry_waiting("badge", now + delay));
            assert!(
                matches!(remote.service.lookup("badge"), RemoteLookup::Pending),
                "retry window keeps the URL observed as pending"
            );
            assert_eq!(remote.retries["badge"].attempts, attempt);
            now += delay;
        }
        assert!(
            remote.schedule_retry("badge", now).is_none(),
            "attempt cap stops retries"
        );
        remote.retries.remove("badge");
        remote.service.mark_failed("badge");
        assert!(is_settled(&remote.service, "badge"));
    }

    #[test]
    fn remote_watch_preserves_layout_priority_order() {
        let mut watch = Vec::new();
        observe(
            &mut watch,
            vec![
                ("top".to_owned(), 100),
                ("second".to_owned(), 100),
                ("third".to_owned(), 100),
            ],
        );
        // 新窗口仍含三者（third 变宽升级）：保持 wanted 的布局顺序与升级后像素宽。
        observe(
            &mut watch,
            vec![
                ("top".to_owned(), 100),
                ("second".to_owned(), 100),
                ("third".to_owned(), 240),
            ],
        );
        assert_eq!(
            watch,
            vec![
                ("top".to_owned(), 100),
                ("second".to_owned(), 100),
                ("third".to_owned(), 240),
            ]
        );
        forget(&mut watch, "second");
        assert_eq!(
            watch
                .iter()
                .map(|(url, _)| url.as_str())
                .collect::<Vec<_>>(),
            vec!["top", "third"]
        );
    }

    #[test]
    fn pending_without_inflight_job_is_not_settled() {
        let mut service = RemoteImageService::default();
        service.mark_pending("badge");
        assert!(
            !is_settled(&service, "badge"),
            "a pending URL without a job must fall through to spawn, not stall forever"
        );
        service.mark_failed("badge");
        assert!(is_settled(&service, "badge"));
    }

    #[test]
    fn retry_wait_clears_after_success() {
        let mut remote = RemoteImages::default();
        remote.service.mark_pending("badge");
        let now = Duration::from_secs(1);
        assert!(remote.schedule_retry("badge", now).is_some());
        remote.retries.remove("badge");
        assert!(!remote.retry_waiting("badge", now));
    }

    #[test]
    fn inflight_limit_blocks_overflow_and_recovers_after_harvest() {
        // 审计 35·12:在飞名额满时新 URL 让位(不 spawn);收割腾出名额后可再启动。
        let mut remote = RemoteImages::default();
        for index in 0..REMOTE_INFLIGHT_LIMIT {
            let url = format!("busy{index}");
            let (_, rx) = mpsc::channel();
            remote.decodes.insert(
                url,
                DecodeJob {
                    max_px: 40,
                    upgrade: false,
                    allow_download: false,
                    observed_tick: 0,
                    rx,
                },
            );
        }
        assert!(inflight_full(&remote), "limit reached exactly at the cap");
        remote.decodes.remove("busy0");
        assert!(!inflight_full(&remote), "harvest frees a slot");
    }

    /// 审计 36 Should 16：帧末收割全部就绪结果，并释放上一帧起未被任何宿主观察的任务名额。
    #[test]
    fn frame_end_harvests_ready_and_releases_unobserved_jobs() {
        let mut remote = RemoteImages::default();
        remote.begin_frame();
        let (ready_tx, ready_rx) = mpsc::channel();
        ready_tx
            .send(Ok(DecodedImage::Gif {
                width: 1,
                height: 1,
                frames: Vec::new(),
                total_bytes: 0,
            }))
            .unwrap();
        let (stay_tx, stay_rx) = mpsc::channel::<Result<DecodedImage, ()>>();
        remote.decodes.insert(
            "ready".into(),
            DecodeJob {
                max_px: 40,
                upgrade: false,
                allow_download: false,
                observed_tick: remote.tick,
                rx: ready_rx,
            },
        );
        remote.decodes.insert(
            "stay".into(),
            DecodeJob {
                max_px: 40,
                upgrade: false,
                allow_download: false,
                observed_tick: remote.tick,
                rx: stay_rx,
            },
        );
        remote.service.mark_pending("stay");

        let delays = remote.harvest_and_prune(Duration::from_secs(1));
        assert!(delays.is_empty());
        assert!(
            matches!(remote.service.lookup("ready"), RemoteLookup::Ready(..)),
            "completed job is harvested even if its URL is no longer polled"
        );
        assert!(remote.decodes.contains_key("stay"));

        remote.begin_frame();
        let delays = remote.harvest_and_prune(Duration::from_secs(2));
        assert!(delays.is_empty());
        assert!(
            remote.decodes.is_empty(),
            "job not observed in the next frame releases its inflight slot"
        );
        assert!(!inflight_full(&remote));
        drop((ready_tx, stay_tx));
    }
}

#[cfg(test)]
mod watch_prune_tests {
    use super::*;

    #[test]
    fn observe_prunes_urls_that_left_the_viewport() {
        // 审计 45·13：滚出视口的 Pending URL 从观察表移除，不再每帧被 poll 占满 inflight。
        let mut watch = Vec::new();
        observe(
            &mut watch,
            vec![("a".to_owned(), 100), ("b".to_owned(), 80)],
        );
        observe(&mut watch, vec![("b".to_owned(), 120)]);
        assert_eq!(
            watch,
            vec![("b".to_owned(), 120)],
            "scrolled-out URL dropped, kept URL upgraded"
        );
        observe(&mut watch, Vec::new());
        assert!(
            watch.is_empty(),
            "leaving all remote images clears the watch"
        );
    }
}
