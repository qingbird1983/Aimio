//! 固定大小后台工作池（审计 36 Nice）：目录读盘与文件夹摘要共用少量工作线程，
//! 避免千级目录/文件夹时每目录各起一条线程。任务 panic 也置完成标记，便于在途登记重试。

use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, OnceLock};

const WORKERS: usize = 4;

type Job = Box<dyn FnOnce() + Send + 'static>;

struct Pool {
    queue: Mutex<VecDeque<Job>>,
    ready: Condvar,
}

/// 已提交任务的完成标记：正常返回或 panic 都会置位。
pub(crate) struct JobHandle {
    done: Arc<AtomicBool>,
}

impl JobHandle {
    pub(crate) fn is_finished(&self) -> bool {
        self.done.load(Ordering::Acquire)
    }
}

fn pool() -> &'static Arc<Pool> {
    static POOL: OnceLock<Arc<Pool>> = OnceLock::new();
    POOL.get_or_init(|| {
        let pool = Arc::new(Pool {
            queue: Mutex::new(VecDeque::new()),
            ready: Condvar::new(),
        });
        for index in 0..WORKERS {
            let worker = Arc::clone(&pool);
            let _ = std::thread::Builder::new()
                .name(format!("aimio-bg-{index}"))
                .spawn(move || worker_loop(&worker));
        }
        pool
    })
}

fn worker_loop(pool: &Pool) {
    loop {
        let job = {
            let mut queue = pool.queue.lock().unwrap_or_else(|e| e.into_inner());
            loop {
                if let Some(job) = queue.pop_front() {
                    break job;
                }
                queue = pool.ready.wait(queue).unwrap_or_else(|e| e.into_inner());
            }
        };
        if let Err(payload) = std::panic::catch_unwind(std::panic::AssertUnwindSafe(job)) {
            eprintln!(
                "aimio bg pool job panicked: {}",
                panic_message(payload.as_ref())
            );
        }
    }
}

fn panic_message(payload: &(dyn std::any::Any + Send)) -> String {
    payload
        .downcast_ref::<&str>()
        .map(|text| (*text).to_owned())
        .or_else(|| payload.downcast_ref::<String>().cloned())
        .unwrap_or_else(|| "non-string panic payload".to_owned())
}

/// 提交一个后台任务；返回的句柄用于判断任务是否已结束（含 panic 结束）。
pub(crate) fn submit(job: impl FnOnce() + Send + 'static) -> JobHandle {
    let done = Arc::new(AtomicBool::new(false));
    let flag = Arc::clone(&done);
    let wrapped: Job = Box::new(move || {
        struct DoneFlag(Arc<AtomicBool>);
        impl Drop for DoneFlag {
            fn drop(&mut self) {
                self.0.store(true, Ordering::Release);
            }
        }
        let _flag = DoneFlag(flag);
        job();
    });
    let pool = pool();
    {
        let mut queue = pool.queue.lock().unwrap_or_else(|e| e.into_inner());
        queue.push_back(wrapped);
    }
    pool.ready.notify_one();
    JobHandle { done }
}

#[cfg(test)]
mod tests {
    use super::{JobHandle, WORKERS, panic_message, submit};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::{Duration, Instant};

    #[test]
    fn jobs_run_on_bounded_workers_and_mark_finished() {
        let active = std::sync::Arc::new(AtomicUsize::new(0));
        let peak = std::sync::Arc::new(AtomicUsize::new(0));
        let mut handles = Vec::new();
        for _ in 0..(WORKERS * 3) {
            let active = std::sync::Arc::clone(&active);
            let peak = std::sync::Arc::clone(&peak);
            handles.push(submit(move || {
                let now = active.fetch_add(1, Ordering::SeqCst) + 1;
                peak.fetch_max(now, Ordering::SeqCst);
                std::thread::sleep(Duration::from_millis(5));
                active.fetch_sub(1, Ordering::SeqCst);
            }));
        }
        let deadline = Instant::now() + Duration::from_secs(10);
        while handles.iter().any(|handle| !handle.is_finished()) && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(
            handles.iter().all(JobHandle::is_finished),
            "all submitted jobs must finish"
        );
        assert!(
            peak.load(Ordering::SeqCst) <= WORKERS,
            "pool must not exceed the worker bound"
        );
    }

    #[test]
    fn panic_message_extracts_str_and_string_payloads() {
        let payload = std::panic::catch_unwind(|| panic!("boom")).unwrap_err();
        assert_eq!(panic_message(payload.as_ref()), "boom");
        assert_eq!(
            panic_message(&42u32 as &(dyn std::any::Any + Send)),
            "non-string panic payload"
        );
    }

    #[test]
    fn panicking_job_still_marks_finished_for_retry() {
        let handle = submit(|| panic!("boom"));
        let deadline = Instant::now() + Duration::from_secs(5);
        while !handle.is_finished() && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(2));
        }
        assert!(
            handle.is_finished(),
            "panic must still release the in-flight entry"
        );
    }
}
