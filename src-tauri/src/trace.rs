//! Traffic between the UI and the backend, written to the log every few seconds while turned on
//! with `--trace` or `GITFUSSEL_TRACE=1`. For hangs that leave no error behind.

use std::collections::BTreeMap;
use std::panic::Location;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, OnceLock};
use std::time::{Duration, Instant};

/// How often the backend writes its line.
const TICK: Duration = Duration::from_secs(2);
/// Work that takes longer is logged on its own, and listed while it runs.
const SLOW: Duration = Duration::from_secs(1);
/// A command handled inline takes longer than this: it held up the thread that handles the UI's calls.
const SLOW_INLINE: Duration = Duration::from_millis(50);

static ON: AtomicBool = AtomicBool::new(false);
static NEXT_JOB: AtomicU64 = AtomicU64::new(0);

pub fn on() -> bool {
    ON.load(Ordering::Relaxed)
}

/// Turns tracing on if the command line or the environment asks for it.
pub fn init_from_env() {
    let arg = std::env::args().any(|a| a == "--trace");
    let env = std::env::var("GITFUSSEL_TRACE").is_ok_and(|v| !v.is_empty() && v != "0");
    ON.store(arg || env, Ordering::Relaxed);
}

#[derive(Default)]
struct Traffic {
    /// Commands the UI called since the last line, by name.
    calls: BTreeMap<String, u32>,
    /// Blocking work running now: where it was started, and since when.
    jobs: BTreeMap<u64, (&'static Location<'static>, Instant)>,
}

fn traffic() -> MutexGuard<'static, Traffic> {
    static TRAFFIC: OnceLock<Mutex<Traffic>> = OnceLock::new();
    TRAFFIC.get_or_init(Mutex::default).lock().unwrap_or_else(|p| p.into_inner())
}

/// Counts a call of `command` from the UI.
pub fn called(command: &str) {
    *traffic().calls.entry(command.to_owned()).or_default() += 1;
}

/// Logs a command the IPC handler ran inline (a non-async one) when it took long.
pub fn ran_inline(command: &str, took: Duration) {
    if took >= SLOW_INLINE {
        tracing::warn!("{command} ran inline for {} ms", took.as_millis());
    }
}

/// Blocking work started at `at`, tracked until the guard is dropped.
pub struct Job(Option<u64>);

pub fn job(at: &'static Location<'static>) -> Job {
    if !on() {
        return Job(None);
    }
    let id = NEXT_JOB.fetch_add(1, Ordering::Relaxed);
    traffic().jobs.insert(id, (at, Instant::now()));
    Job(Some(id))
}

impl Drop for Job {
    fn drop(&mut self) {
        let Some(id) = self.0 else { return };
        let Some((at, since)) = traffic().jobs.remove(&id) else { return };
        let took = since.elapsed();
        if took >= SLOW {
            tracing::info!("slow: {at} took {} ms", took.as_millis());
        }
    }
}

/// Starts writing the backend's line every [`TICK`].
pub fn start() {
    tracing::info!("trace on");
    let spawned = std::thread::Builder::new().name("trace".into()).spawn(|| {
        loop {
            std::thread::sleep(TICK);
            tick();
        }
    });
    if let Err(e) = spawned {
        tracing::warn!("cannot start the trace thread: {e}");
    }
}

fn tick() {
    let (calls, running) = {
        let mut t = traffic();
        let running: Vec<String> = t
            .jobs
            .values()
            .filter(|(_, since)| since.elapsed() >= SLOW)
            .map(|(at, since)| format!("{at} for {:.1} s", since.elapsed().as_secs_f32()))
            .collect();
        (std::mem::take(&mut t.calls), running)
    };
    let total: u32 = calls.values().sum();
    let mut line = format!("backend: {total} calls");
    if !calls.is_empty() {
        let list: Vec<String> = calls.iter().map(|(name, n)| format!("{name}×{n}")).collect();
        line.push_str(&format!(" ({})", list.join(", ")));
    }
    if !running.is_empty() {
        line.push_str(&format!("; running: {}", running.join(", ")));
    }
    tracing::info!("{line}");
}
