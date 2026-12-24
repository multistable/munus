// SPDX-License-Identifier: Apache-2.0
//! The page of the operator's metrics, `GET /metrics`, in the text form collectors read (its
//! version 0.0.4): six series, each with one `HELP` line and one `TYPE` line before its first
//! sample, written from what the machine reads of the space's health and of the refusals its
//! store counted, and from the lines the host's log dropped. Nothing is judged here: each series is
//! a time or a count the health read already holds, so that the page, `munus doctor` and an alert
//! read one fact, and the collector stamps its scrape.
//!
//! The one label is `reason`, and its values are the names of the wire's registry, which are
//! lowercase letters and underscores, written as they stand: no space, seat, role, task, key or
//! principal is on any line. A reason the store counted none of has no line; where the store has
//! not built its read of the counts, the refusals' `HELP` and `TYPE` stand with no line under
//! them, and the other series are written.
//!
//! The time from the oldest waiting task's opening to its deadline is `+Inf` where it has no
//! deadline, as the text form writes an unbounded value: then a rule that the task has waited past
//! half of it is false by arithmetic, as `munus doctor` never fails a task with no deadline, with
//! no clause of its own. Where none waits, it is 0, as the task's wait is.

use std::fmt;

use machine::Metrics;
use wire::TaskSeen;

/// The media type of the page: the text form collectors read, its version 0.0.4.
pub(crate) const MEDIA_TYPE: &str = "text/plain; version=0.0.4; charset=utf-8";

/// One series of the page: its name, its type and its `HELP` line.
struct Series {
    /// Its name.
    name: &'static str,
    /// Its type: `gauge` or `counter`.
    kind: &'static str,
    /// What its `HELP` line says.
    help: &'static str,
}

/// How long the oldest task that waits has waited.
const WAITING: Series = Series {
    name: "munus_waiting_oldest_seconds",
    kind: "gauge",
    help: "Seconds since the oldest task that waits at its seat, unattended, was opened, 0 where \
           none waits: when it grows, run `munus doctor` as the space's owner.",
};

/// How long the oldest task that waits has from its opening to its deadline.
const DEADLINE: Series = Series {
    name: "munus_waiting_oldest_deadline_seconds",
    kind: "gauge",
    help: "Seconds from the opening of the oldest task that waits at its seat, unattended, to its \
           deadline, 0 where none waits and +Inf where it has none: `munus doctor` fails its check \
           `waiting` once that task has waited past half of them.",
};

/// How long the oldest of what has fallen due has waited for the courier.
const OVERDUE: Series = Series {
    name: "munus_courier_overdue_oldest_seconds",
    kind: "gauge",
    help: "Seconds that the oldest task or door fallen due has waited for the courier, 0 where \
           none has: when it grows, run `munus doctor` as the space's owner.",
};

/// How many doors have stopped answering.
const UNREACHED: Series = Series {
    name: "munus_doors_unreached",
    kind: "gauge",
    help: "Doors of live registrations that have stopped answering: `munus doctor` names the \
           first and its seat.",
};

/// The refusals the store counted, by reason.
const REFUSALS: Series = Series {
    name: "munus_refusals_total",
    kind: "counter",
    help: "Acts the plane refused, by reason, as the store counts them: `munus describe reason \
           <reason>` says what each means and who clears it.",
};

/// The lines the server's log dropped.
const DROPPED: Series = Series {
    name: "munus_log_dropped_total",
    kind: "counter",
    help: "Lines the server's log dropped since it started: read the log faster; the count is 0 \
           again only at the next start.",
};

/// Returns the page of `metrics`, whose host's log has dropped `dropped` lines since it started.
pub(crate) fn page(metrics: &Metrics, dropped: u64) -> String {
    let health = &metrics.health;
    let at = health.at.get();
    let (waited, span) = waiting(at, health.waiting.as_ref());
    let mut page = Vec::new();
    sampled(&mut page, &WAITING, waited);
    sampled(&mut page, &DEADLINE, span);
    let overdue =
        (health.courier.oldest_due.as_ref()).map_or(0, |due| at.saturating_sub(due.get()));
    sampled(&mut page, &OVERDUE, overdue);
    let shown = u64::try_from(health.doors.unreached.len()).unwrap_or(u64::MAX);
    sampled(
        &mut page,
        &UNREACHED,
        shown.saturating_add(health.doors.more.get()),
    );
    head(&mut page, &REFUSALS);
    for (reason, count) in metrics.refusals.iter().flatten() {
        page.push(format!("{}{{reason=\"{reason}\"}} {count}", REFUSALS.name));
    }
    sampled(&mut page, &DROPPED, dropped);
    page.push(String::new());
    page.join("\n")
}

/// The time from a task's opening to its deadline: so many seconds, or unbounded, where it has
/// no deadline.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum Span {
    /// So many seconds.
    Seconds(u64),
    /// Unbounded: the task has no deadline.
    Unbounded,
}

impl fmt::Display for Span {
    /// Writes the span as the text form writes a value: its seconds, or `+Inf`.
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Seconds(seconds) => write!(formatter, "{seconds}"),
            Self::Unbounded => formatter.write_str("+Inf"),
        }
    }
}

/// Returns how long the task that has waited longest, `task`, has waited at `at`, and the span
/// from its opening to its deadline, judged on the two fields `munus doctor` judges `waiting` by:
/// 0 and 0 where none waits or it states no opening, as the check then never fails; its wait and
/// an unbounded span where it states no deadline; its wait and the seconds between where it states
/// both.
fn waiting(at: u64, task: Option<&TaskSeen>) -> (u64, Span) {
    match task.map(|task| (&task.opened_at, &task.deadline)) {
        None | Some((None, _)) => (0, Span::Seconds(0)),
        Some((Some(opened), None)) => (at.saturating_sub(opened.get()), Span::Unbounded),
        Some((Some(opened), Some(deadline))) => (
            at.saturating_sub(opened.get()),
            Span::Seconds(deadline.get().saturating_sub(opened.get())),
        ),
    }
}

/// Writes `series`' `HELP` and `TYPE` lines, then its one sample, `value`, each a line of `page`.
fn sampled(page: &mut Vec<String>, series: &Series, value: impl fmt::Display) {
    head(page, series);
    page.push(format!("{} {value}", series.name));
}

/// Writes `series`' `HELP` and `TYPE` lines, each a line of `page`.
fn head(page: &mut Vec<String>, series: &Series) {
    page.push(format!("# HELP {} {}", series.name, series.help));
    page.push(format!("# TYPE {} {}", series.name, series.kind));
}
