//! Real-time priority for the frame thread and the DMX output threads, so a busy computer does not
//! make the light stutter. Linux grants it through RealtimeKit, in the Flatpak through the desktop
//! portal, Windows through MMCSS, macOS to any program. If the system refuses, everything runs at
//! normal priority and the Log says so once.
//!
//! The audio output thread belongs to cpal. On Linux it stays at normal priority, because the
//! thread of the sound server has the priority; on Windows it asks MMCSS itself
//! (`promote_audio_output_thread`).
//!
//! On Linux the priority comes with a budget: a thread that computes longer than
//! `BUDGET_MICROSECONDS` without waiting makes the kernel send SIGXCPU, which would end the host.
//! So every real-time loop waits at least once per pass, and SIGXCPU only sets a flag, after which
//! each thread gives its priority back. Any library can change this limit: PipeWire's client
//! library, loaded by the ALSA output, raises it to the hard limit, and beyond that the kernel ends
//! the process without a signal. So each thread also puts the budget back on every pass.

use crate::host_log::{Area, host_log};
#[cfg(target_os = "linux")]
use lumeton_engine::flatpak;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
#[cfg(target_os = "linux")]
use std::time::Duration;

pub(crate) const RUNS_WITHOUT_REAL_TIME_PRIORITY: &str =
    "Lumeton runs without real-time priority; DMX may stutter under load.";

/// `audio_thread_priority` takes the budget as audio frames; zero means a twentieth of a second.
/// RealtimeKit refuses a process whose hard limit is above its own (200 ms by default). The crate
/// sets the hard limit to that and the soft limit to this budget, so the first overrun is only a
/// SIGXCPU.
const BUDGET_AUDIO_FRAMES: u32 = 0;
const BUDGET_SAMPLE_RATE: u32 = 48_000;
/// The same budget in the unit of the kernel.
#[cfg(target_os = "linux")]
const BUDGET_MICROSECONDS: u64 = 50_000;

/// What the operating system does for a thread; tests put in their own.
pub(crate) trait RealTimeSystem: Send + Sync {
    /// The error says why the system refused.
    fn promote_current_thread(&self) -> Result<Box<dyn Promotion>, String>;
}

/// The real-time priority of one thread. It must be given back on the same thread, because Windows
/// ties it to a handle that cannot move.
pub(crate) trait Promotion {
    /// Puts the budget back if something raised it. Called on every pass, so it must not wait.
    fn hold_budget(&self);

    /// Must run on the thread that was promoted.
    fn demote(self: Box<Self>);
}

/// Shared by all threads of the host.
pub(crate) struct RealTimePriority {
    system: Box<dyn RealTimeSystem>,
    /// Set by the SIGXCPU handler, or when that could not be installed. Then no thread has or gets
    /// real-time priority.
    given_up: Arc<AtomicBool>,
    loss_reported: AtomicBool,
    report_loss: Box<dyn Fn() + Send + Sync>,
}

impl RealTimePriority {
    /// `report_loss` is called once, the first time a thread runs without the priority.
    pub(crate) fn of_system(report_loss: impl Fn() + Send + Sync + 'static) -> Arc<Self> {
        let given_up = Arc::new(AtomicBool::new(false));
        watch_budget(&given_up);
        Self::new(Box::new(OperatingSystem), given_up, report_loss)
    }

    fn new(
        system: Box<dyn RealTimeSystem>,
        given_up: Arc<AtomicBool>,
        report_loss: impl Fn() + Send + Sync + 'static,
    ) -> Arc<Self> {
        Arc::new(Self {
            system,
            given_up,
            loss_reported: AtomicBool::new(false),
            report_loss: Box::new(report_loss),
        })
    }

    /// Waits for the system's answer, so call it before the loop of the thread, never inside.
    pub(crate) fn promote_current_thread(self: &Arc<Self>) -> ThreadPriority {
        let promotion = if self.given_up.load(Ordering::Relaxed) {
            None
        } else {
            match self.system.promote_current_thread() {
                Ok(promotion) => Some(promotion),
                Err(reason) => {
                    host_log(
                        Area::RealTime,
                        format_args!("No real-time priority: {reason}"),
                    );
                    None
                }
            }
        };
        if promotion.is_none() {
            self.report_loss_once();
        }
        ThreadPriority {
            shared: Arc::clone(self),
            promotion,
        }
    }

    fn report_loss_once(&self) {
        if !self.loss_reported.swap(true, Ordering::Relaxed) {
            (self.report_loss)();
        }
    }
}

/// The priority of one thread while its loop runs. Dropping it gives the priority back.
pub(crate) struct ThreadPriority {
    shared: Arc<RealTimePriority>,
    promotion: Option<Box<dyn Promotion>>,
}

impl ThreadPriority {
    /// Call this on every pass of the loop. It gives the priority back once the budget ran out
    /// anywhere in the process, and until then keeps the budget in place. Never waits.
    pub(crate) fn keep_to_budget(&mut self) {
        let Some(promotion) = &self.promotion else {
            return;
        };
        if self.shared.given_up.load(Ordering::Relaxed) {
            self.demote();
            self.shared.report_loss_once();
        } else {
            promotion.hold_budget();
        }
    }

    fn demote(&mut self) {
        if let Some(promotion) = self.promotion.take() {
            promotion.demote();
        }
    }
}

impl Drop for ThreadPriority {
    fn drop(&mut self) {
        self.demote();
    }
}

struct OperatingSystem;

#[cfg(target_os = "linux")]
impl RealTimeSystem for OperatingSystem {
    fn promote_current_thread(&self) -> Result<Box<dyn Promotion>, String> {
        // What the thread was before, to go back to.
        let thread =
            audio_thread_priority::get_current_thread_info().map_err(|error| error.to_string())?;
        if flatpak::is_inside() {
            promote_through_portal().map_err(|error| error.to_string())?;
        } else {
            audio_thread_priority::promote_thread_to_real_time(
                thread,
                BUDGET_AUDIO_FRAMES,
                BUDGET_SAMPLE_RATE,
            )
            .map_err(|error| error.to_string())?;
        }
        Ok(Box::new(LinuxPromotion(thread)))
    }
}

/// The same as `audio_thread_priority` uses.
#[cfg(target_os = "linux")]
const PORTAL_PRIORITY: u32 = 10;
#[cfg(target_os = "linux")]
const PORTAL_TIMEOUT: Duration = Duration::from_secs(10);

/// In the sandbox of the Flatpak processes and threads have other numbers, so RealtimeKit would not
/// find the thread. The portal translates them.
#[cfg(target_os = "linux")]
fn promote_through_portal() -> Result<(), Box<dyn std::error::Error>> {
    use dbus::blocking::stdintf::org_freedesktop_dbus::Properties;
    use rustix::process::{Resource, Rlimit, getpid, getrlimit, setrlimit};

    const REALTIME: &str = "org.freedesktop.portal.Realtime";
    let connection = dbus::blocking::Connection::new_session()?;
    let portal = connection.with_proxy(
        "org.freedesktop.portal.Desktop",
        "/org/freedesktop/portal/desktop",
        PORTAL_TIMEOUT,
    );
    let longest: i64 = portal.get(REALTIME, "RTTimeUSecMax")?;
    let longest = u64::try_from(longest)?;
    // A hard limit can only go down.
    let hard = getrlimit(Resource::Rttime)
        .maximum
        .map_or(longest, |hard| hard.min(longest));
    let budget = Rlimit {
        current: Some(BUDGET_MICROSECONDS.min(hard)),
        maximum: Some(hard),
    };
    setrlimit(Resource::Rttime, budget)?;
    let process = u64::try_from(getpid().as_raw_nonzero().get())?;
    let thread = u64::try_from(rustix::thread::gettid().as_raw_nonzero().get())?;
    let () = portal.method_call(
        REALTIME,
        "MakeThreadRealtimeWithPID",
        (process, thread, PORTAL_PRIORITY),
    )?;
    Ok(())
}

#[cfg(target_os = "linux")]
struct LinuxPromotion(audio_thread_priority::RtPriorityThreadInfo);

#[cfg(target_os = "linux")]
impl Promotion for LinuxPromotion {
    fn hold_budget(&self) {
        use rustix::process::{Resource, getrlimit, setrlimit};
        if let Some(limit) = limit_with_budget(getrlimit(Resource::Rttime)) {
            // Refused only for a hard limit that goes up, and this one stays.
            let _ = setrlimit(Resource::Rttime, limit);
        }
    }

    /// Demotes by the thread's info, not by the handle: RealtimeKit grants the priority with "reset
    /// on fork", which an unprivileged thread cannot remove. The demotion by handle tries to, is
    /// refused and leaves the thread at real-time priority (audio_thread_priority 0.38.0).
    ///
    /// The result of the crate is useless, because it takes only negative values of
    /// `pthread_setschedparam` for errors. So the thread asks the kernel what it runs as.
    fn demote(self: Box<Self>) {
        let demoted = audio_thread_priority::demote_thread_from_real_time(self.0);
        let policy = std::fs::read_to_string("/proc/thread-self/stat")
            .ok()
            .and_then(|stat| scheduling_policy(&stat));
        if demoted.is_err() || policy.is_none_or(is_real_time) {
            let now = policy.map_or("unknown".to_string(), |policy| policy.to_string());
            host_log(
                Area::RealTime,
                format_args!(
                    "Real-time priority could not be given back: scheduling policy is {now} after demoting."
                ),
            );
        }
    }
}

/// Field 41 of `/proc/<pid>/task/<tid>/stat`, see `proc(5)`. The name in field 2 may hold blanks
/// and brackets, so the fields are counted from the last closing bracket.
#[cfg(target_os = "linux")]
fn scheduling_policy(stat: &str) -> Option<u32> {
    let (_, after_name) = stat.rsplit_once(')')?;
    after_name
        .split_ascii_whitespace()
        .nth(41 - 3)?
        .parse()
        .ok()
}

/// `SCHED_FIFO` (1) and `SCHED_RR` (2). RealtimeKit grants `SCHED_RR`.
#[cfg(target_os = "linux")]
fn is_real_time(policy: u32) -> bool {
    matches!(policy, 1 | 2)
}

#[cfg(not(target_os = "linux"))]
impl RealTimeSystem for OperatingSystem {
    fn promote_current_thread(&self) -> Result<Box<dyn Promotion>, String> {
        audio_thread_priority::promote_current_thread_to_real_time(
            BUDGET_AUDIO_FRAMES,
            BUDGET_SAMPLE_RATE,
        )
        .map(|handle| Box::new(HandlePromotion(handle)) as Box<dyn Promotion>)
        .map_err(|error| error.to_string())
    }
}

/// For systems that demote by the handle, such as MMCSS on Windows.
#[cfg(not(target_os = "linux"))]
struct HandlePromotion(audio_thread_priority::RtPriorityHandle);

#[cfg(not(target_os = "linux"))]
impl Promotion for HandlePromotion {
    /// Only Linux has this budget.
    fn hold_budget(&self) {}

    fn demote(self: Box<Self>) {
        if let Err(error) = audio_thread_priority::demote_current_thread_from_real_time(self.0) {
            host_log(
                Area::RealTime,
                format_args!("Real-time priority could not be given back: {error}"),
            );
        }
    }
}

/// For the thread on which cpal feeds the device. Windows takes the priority back when the thread
/// ends. After a refusal the sound may crackle under load.
#[cfg(windows)]
pub(crate) fn promote_audio_output_thread() {
    if let Err(error) = audio_thread_priority::promote_current_thread_to_real_time(
        BUDGET_AUDIO_FRAMES,
        BUDGET_SAMPLE_RATE,
    ) {
        host_log(
            Area::RealTime,
            format_args!("No real-time priority for the audio output: {error}"),
        );
    }
}

/// Makes SIGXCPU set `given_up` instead of ending the host. Without the handler the first overrun
/// would be fatal, so then no thread asks for real-time priority.
#[cfg(target_os = "linux")]
fn watch_budget(given_up: &Arc<AtomicBool>) {
    if let Err(error) =
        signal_hook::flag::register(signal_hook::consts::SIGXCPU, Arc::clone(given_up))
    {
        host_log(
            Area::RealTime,
            format_args!("No real-time priority: SIGXCPU cannot be handled: {error}"),
        );
        given_up.store(true, Ordering::Relaxed);
    }
}

/// The limit that makes an overrun a SIGXCPU again, or `None` if it is in place. The hard limit
/// stays, because RealtimeKit checks it.
#[cfg(target_os = "linux")]
fn limit_with_budget(limit: rustix::process::Rlimit) -> Option<rustix::process::Rlimit> {
    let budget = limit
        .maximum
        .map_or(BUDGET_MICROSECONDS, |hard| hard.min(BUDGET_MICROSECONDS));
    let raised = limit.current.is_none_or(|soft| soft > budget);
    raised.then_some(rustix::process::Rlimit {
        current: Some(budget),
        maximum: limit.maximum,
    })
}

#[cfg(not(target_os = "linux"))]
fn watch_budget(_given_up: &Arc<AtomicBool>) {}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;
    use std::sync::atomic::AtomicUsize;

    /// Grants or refuses, and counts the threads with real-time priority.
    struct TestSystem {
        grants: bool,
        promoted_threads: Arc<AtomicUsize>,
        budgets_held: Arc<AtomicUsize>,
    }

    struct TestPromotion {
        promoted_threads: Arc<AtomicUsize>,
        budgets_held: Arc<AtomicUsize>,
    }

    impl RealTimeSystem for TestSystem {
        fn promote_current_thread(&self) -> Result<Box<dyn Promotion>, String> {
            if !self.grants {
                return Err("refused by the test".into());
            }
            self.promoted_threads.fetch_add(1, Ordering::Relaxed);
            Ok(Box::new(TestPromotion {
                promoted_threads: Arc::clone(&self.promoted_threads),
                budgets_held: Arc::clone(&self.budgets_held),
            }))
        }
    }

    impl Promotion for TestPromotion {
        fn hold_budget(&self) {
            self.budgets_held.fetch_add(1, Ordering::Relaxed);
        }

        fn demote(self: Box<Self>) {
            self.promoted_threads.fetch_sub(1, Ordering::Relaxed);
        }
    }

    /// One start on a test system: the SIGXCPU flag, the promoted threads and the Log lines.
    struct Start {
        priority: Arc<RealTimePriority>,
        budget_ran_out: Arc<AtomicBool>,
        promoted_threads: Arc<AtomicUsize>,
        budgets_held: Arc<AtomicUsize>,
        log_lines: Arc<AtomicUsize>,
    }

    impl Start {
        fn on_a_system_that(grants: bool) -> Self {
            let budget_ran_out = Arc::new(AtomicBool::new(false));
            let promoted_threads = Arc::new(AtomicUsize::new(0));
            let budgets_held = Arc::new(AtomicUsize::new(0));
            let log_lines = Arc::new(AtomicUsize::new(0));
            let counted = Arc::clone(&log_lines);
            let priority = RealTimePriority::new(
                Box::new(TestSystem {
                    grants,
                    promoted_threads: Arc::clone(&promoted_threads),
                    budgets_held: Arc::clone(&budgets_held),
                }),
                Arc::clone(&budget_ran_out),
                move || {
                    counted.fetch_add(1, Ordering::Relaxed);
                },
            );
            Self {
                priority,
                budget_ran_out,
                promoted_threads,
                budgets_held,
                log_lines,
            }
        }

        fn budgets_held(&self) -> usize {
            self.budgets_held.load(Ordering::Relaxed)
        }

        fn promoted_threads(&self) -> usize {
            self.promoted_threads.load(Ordering::Relaxed)
        }

        fn log_lines(&self) -> usize {
            self.log_lines.load(Ordering::Relaxed)
        }
    }

    /// For tests of the rest of the host.
    pub(crate) fn refused_real_time_priority() -> Arc<RealTimePriority> {
        Start::on_a_system_that(false).priority
    }

    #[test]
    fn granted_priority_writes_no_log_line_and_ends_with_the_thread_loop() {
        let start = Start::on_a_system_that(true);
        let mut frame_thread = start.priority.promote_current_thread();
        let output_thread = start.priority.promote_current_thread();
        frame_thread.keep_to_budget();
        assert_eq!(start.promoted_threads(), 2);

        drop(output_thread);
        assert_eq!(start.promoted_threads(), 1);
        drop(frame_thread);
        assert_eq!(start.promoted_threads(), 0);
        assert_eq!(start.log_lines(), 0);
    }

    #[test]
    fn a_system_that_refuses_writes_one_log_line_however_many_threads_ask() {
        let start = Start::on_a_system_that(false);
        let mut frame_thread = start.priority.promote_current_thread();
        let mut output_thread = start.priority.promote_current_thread();
        let _later_output_thread = start.priority.promote_current_thread();
        frame_thread.keep_to_budget();
        output_thread.keep_to_budget();

        assert_eq!(start.log_lines(), 1);
    }

    #[test]
    fn when_the_budget_runs_out_every_thread_gives_its_priority_back_on_its_next_pass() {
        let start = Start::on_a_system_that(true);
        let mut frame_thread = start.priority.promote_current_thread();
        let mut output_thread = start.priority.promote_current_thread();

        start.budget_ran_out.store(true, Ordering::Relaxed);
        assert_eq!(start.promoted_threads(), 2, "nothing before the next pass");
        frame_thread.keep_to_budget();
        assert_eq!(start.promoted_threads(), 1);
        output_thread.keep_to_budget();
        frame_thread.keep_to_budget();
        assert_eq!(start.promoted_threads(), 0);
        assert_eq!(start.log_lines(), 1);
    }

    #[test]
    fn a_thread_with_priority_holds_the_budget_on_every_pass_and_no_longer_once_it_ran_out() {
        let start = Start::on_a_system_that(true);
        let mut frame_thread = start.priority.promote_current_thread();
        frame_thread.keep_to_budget();
        frame_thread.keep_to_budget();
        assert_eq!(start.budgets_held(), 2);

        start.budget_ran_out.store(true, Ordering::Relaxed);
        frame_thread.keep_to_budget();
        frame_thread.keep_to_budget();
        assert_eq!(start.budgets_held(), 2);
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn a_soft_limit_another_library_raised_goes_back_to_the_budget_below_the_hard_limit() {
        use rustix::process::Rlimit;
        let limit = |current, maximum| Rlimit { current, maximum };
        let hard = Some(200_000);
        // PipeWire's client library sets both to RealtimeKit's maximum.
        assert_eq!(
            limit_with_budget(limit(hard, hard)),
            Some(limit(Some(BUDGET_MICROSECONDS), hard))
        );
        assert_eq!(
            limit_with_budget(limit(None, None)),
            Some(limit(Some(BUDGET_MICROSECONDS), None))
        );
        assert_eq!(
            limit_with_budget(limit(Some(BUDGET_MICROSECONDS), hard)),
            None
        );
        assert_eq!(limit_with_budget(limit(Some(20_000), hard)), None);
        // A system that allows less keeps its own limit.
        assert_eq!(limit_with_budget(limit(Some(30_000), Some(30_000))), None);
        assert_eq!(
            limit_with_budget(limit(None, Some(30_000))),
            Some(limit(Some(30_000), Some(30_000)))
        );
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_scheduling_policy_is_read_from_the_stat_line_whatever_the_thread_is_called() {
        let stat = |name: &str, policy: u32| {
            format!(
                "4242 ({name}) S 1 4242 4242 0 -1 4194560 100 0 0 0 5 3 0 0 -2 0 9 0 12345 \
                 1000000 200 18446744073709551615 1 1 0 0 0 0 0 4096 0 0 0 0 -1 3 1 {policy} 0 \
                 0 0 0 0 0 0 0 0 0 0 0\n"
            )
        };
        assert_eq!(scheduling_policy(&stat("lumeton", 2)), Some(2));
        assert_eq!(scheduling_policy(&stat("dmx) R (out put", 0)), Some(0));
        assert_eq!(scheduling_policy("4242 (lumeton) S 1"), None);
        assert_eq!(scheduling_policy(""), None);
        assert!(is_real_time(1) && is_real_time(2));
        // SCHED_OTHER, SCHED_BATCH and SCHED_IDLE.
        assert!(!is_real_time(0) && !is_real_time(3) && !is_real_time(5));
    }

    /// Reads the line of the real kernel, to check the field count.
    #[cfg(target_os = "linux")]
    #[test]
    fn a_thread_at_normal_priority_reads_a_policy_that_is_not_real_time() {
        let stat = std::fs::read_to_string("/proc/thread-self/stat").unwrap();
        assert_eq!(scheduling_policy(&stat).map(is_real_time), Some(false));
    }

    #[test]
    fn after_the_budget_ran_out_a_new_thread_asks_for_no_priority() {
        let start = Start::on_a_system_that(true);
        start.budget_ran_out.store(true, Ordering::Relaxed);

        let _output_thread = start.priority.promote_current_thread();
        let _next_output_thread = start.priority.promote_current_thread();

        assert_eq!(start.promoted_threads(), 0);
        assert_eq!(start.log_lines(), 1);
    }
}
