use crate::hud;
use crate::sys;
use std::io::{PipeReader, PipeWriter};
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, RecvTimeoutError, Sender, channel};
use std::sync::{Mutex, OnceLock};
use std::time::Duration;

type Job = Box<dyn FnOnce() + Send>;
type Outcome = Result<(), String>;

enum Ask {
    Do(Job),
    DrawWindows(PipeReader, PipeWriter),
    Finished(Outcome),
}

const AS_ROOMY_AS_THE_MAIN_THREAD: usize = 8 * 1024 * 1024;
const PATIENCE: Duration = Duration::from_secs(5);
const AFTER_A_PANIC: i32 = 101;

static MAIN: OnceLock<Mutex<Sender<Ask>>> = OnceLock::new();
static DRAWING: AtomicBool = AtomicBool::new(false);

unsafe extern "C" {
    fn pthread_main_np() -> i32;
}

pub fn is_here() -> bool {
    unsafe { pthread_main_np() != 0 }
}

fn tell_main(ask: Ask) -> bool {
    let main = MAIN.get().and_then(|m| m.lock().ok());
    main.is_some_and(|m| m.send(ask).is_ok())
}

pub fn work_beside(
    work: impl FnOnce() -> Outcome + Send + 'static,
    finish: fn(Outcome) -> !,
) -> Outcome {
    if !sys::own_app() {
        return work();
    }
    let (tx, asks): (Sender<Ask>, Receiver<Ask>) = channel();
    if MAIN.set(Mutex::new(tx)).is_err() {
        return work();
    }
    let worker = move || {
        let outcome = catch_unwind(AssertUnwindSafe(work))
            .unwrap_or_else(|_| std::process::exit(AFTER_A_PANIC));
        match DRAWING.load(Ordering::SeqCst) {
            true => finish(outcome),
            false => drop(tell_main(Ask::Finished(outcome))),
        }
    };
    std::thread::Builder::new()
        .stack_size(AS_ROOMY_AS_THE_MAIN_THREAD)
        .spawn(worker)
        .map_err(|e| e.to_string())?;
    for ask in asks {
        match ask {
            Ask::Do(job) => job(),
            Ask::Finished(outcome) => return outcome,
            Ask::DrawWindows(input, output) => {
                hud::draw(input, output, || ());
                return Err("the windows of plunge closed".into());
            }
        }
    }
    Ok(())
}

pub fn draw_windows(input: PipeReader, output: PipeWriter) -> bool {
    DRAWING.store(true, Ordering::SeqCst);
    tell_main(Ask::DrawWindows(input, output))
}

pub fn run_there<T: Send + 'static>(
    job: impl FnOnce() -> T + Send + 'static,
) -> Result<Option<T>, RecvTimeoutError> {
    if is_here() {
        return Ok(Some(job()));
    }
    let (tx, rx) = channel();
    let job: Job = Box::new(move || drop(tx.send(job())));
    match DRAWING.load(Ordering::SeqCst) {
        true => hud::on_the_window_thread(job),
        false if !tell_main(Ask::Do(job)) => return Ok(None),
        false => {}
    }
    rx.recv_timeout(PATIENCE).map(Some)
}
