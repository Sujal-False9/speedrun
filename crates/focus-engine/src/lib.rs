//! Focus sessions as pure logic: the model and rules of raycast-clone/electron/focus.cjs.
//! See ../../AGENTS.md for what this crate owns. No UI, no Win32, no I/O, no threads: the caller
//! feeds [`Event`]s with the current time and performs the returned [`Effect`]s.

mod categories;
mod engine;
pub mod rules;
mod time;
mod types;
mod validate;

pub use categories::{CATEGORY_ICONS, all_categories, builtin_categories};
pub use engine::{BlockedAction, Effect, Engine, Event, GlowColor, NotifyAction, ToggleOutcome, step};
pub use rules::{BROWSERS, SYSTEM, SweepHit, verdict};
pub use time::{clock, elapsed, fmt, human_duration, remaining, remaining_ms, task_elapsed, tray_label, tray_tooltip};
pub use types::{
    BlockedInfo, COMPLETED_LINGER_MS, FocusCategory, FocusDb, FocusItem, FocusLink, FocusSession, FocusSetup, FocusState, Foreground, HistoryEntry, MAX_SESSION_MS, Mode, REHANDLE_MS,
    RunningApp, SNOOZE_MS, Speedrun, SpeedrunRun, SpeedrunTaskCompletion, Status, Verdict, VerdictKind,
};
pub use validate::{CategoryInput, FocusError, clean_category, clean_item, clean_setup, normalize_domain};

#[cfg(test)]
mod tests;
