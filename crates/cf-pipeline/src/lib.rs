pub mod dedupe;
pub mod diagnostics;
pub mod emitter;
pub mod orchestrator;
pub mod reader;
pub mod report;
pub mod runner;
pub mod sorter;
pub mod source;
pub mod watch;

pub use orchestrator::{Pipeline, ProgressFn, ProgressSnapshot, RunReport, RunRequest};
pub use runner::run_once;
pub use watch::{WatchCallback, WatchEvent};
