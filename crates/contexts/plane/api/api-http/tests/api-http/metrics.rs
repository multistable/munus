// SPDX-License-Identifier: Apache-2.0
//! The operator's metrics, `GET /metrics`: the page of six series, in the text form collectors
//! read, of what the machine gives, with the count of dropped lines the host states; the
//! refusals' series with no line where the store has not built its read; the form itself; and
//! `not_holder` for a principal that is not the space's owner, and nothing without the token.

use std::sync::atomic::Ordering;

use machine::{Health, Metrics};
use wire::{
    HealthAside, HealthCourier, HealthDoors, Natural, Open, Position, Reason, TaskSeen, Text,
};

use crate::routes::{a_seat, answering};
use crate::served::{ANA, QUICK, Served};

/// The media type of the page.
const PAGE: &str = "text/plain; version=0.0.4; charset=utf-8";

/// The page's six series, in its order, with the type of each.
const SERIES: [(&str, &str); 6] = [
    ("munus_waiting_oldest_seconds", "gauge"),
    ("munus_waiting_oldest_deadline_seconds", "gauge"),
    ("munus_courier_overdue_oldest_seconds", "gauge"),
    ("munus_doors_unreached", "gauge"),
    ("munus_refusals_total", "counter"),
    ("munus_log_dropped_total", "counter"),
];

/// What the machine gives of a space at 80: the task `task-7`, sent by `agent/ana` to `agent/bo`,
/// opened at 20, its deadline 120; two doors unreached, none shown; the oldest due at 72; and
/// the refusals `refusals`.
fn given(refusals: Option<Vec<(&'static str, u64)>>) -> Metrics {
    given_by(refusals, Some(120))
}

/// The same, the task's deadline `deadline`, or none.
fn given_by(refusals: Option<Vec<(&'static str, u64)>>, deadline: Option<u64>) -> Metrics {
    let mut task = TaskSeen::new(Position::Waiting);
    task.unattended = true;
    task.id = Text::new("task-7").ok();
    task.from = Text::new("agent/ana").ok();
    task.to = Text::new("agent/bo").ok();
    task.opened_at = Some(Natural::from(20));
    task.deadline = deadline.map(Natural::from);
    Metrics {
        health: Health {
            at: Natural::from(80),
            waiting: Some(task),
            doors: HealthDoors::new(Vec::new(), 2),
            courier: HealthCourier::new(Some(72)),
            set_aside: HealthAside::new(Vec::new(), 0),
        },
        refusals,
    }
}

/// The refusals the store counted: `not_holder` twice and `rate` once.
fn counted() -> Vec<(&'static str, u64)> {
    vec![("not_holder", 2), ("rate", 1)]
}

/// Returns the samples of `page` whose value the text form does not read as a number: one of
/// digits, a sign, a point and an exponent that is finite, or `+Inf`, `-Inf` or `NaN` exactly.
fn unread(page: &str) -> Vec<&str> {
    let number = |value: &str| {
        ["+Inf", "-Inf", "NaN"].contains(&value)
            || (value
                .bytes()
                .all(|byte| byte.is_ascii_digit() || b"+-.eE".contains(&byte))
                && value.parse::<f64>().is_ok_and(f64::is_finite))
    };
    samples(page)
        .into_iter()
        .filter(|line| {
            !line
                .rsplit_once(' ')
                .is_some_and(|(_, value)| number(value))
        })
        .collect()
}

/// Returns the lines of `page` that are no `HELP` or `TYPE` line: its samples.
fn samples(page: &str) -> Vec<&str> {
    page.lines().filter(|line| !line.starts_with('#')).collect()
}

/// The space's owner is answered the page of six series, each with one `HELP` and one `TYPE`
/// before its first sample, of what the machine gives and the dropped lines its host states, and
/// no space, seat, task or principal on any line, no label but `reason`.
///
/// Scenario: a server whose log has dropped three lines, over a machine that gives, at 80, a task
/// waiting since 20 with its deadline at 120, two doors unreached, what waits for the courier due
/// at 72, and `not_holder` refused twice and `rate` once; its principal, `ana`, reads `/metrics`.
///
/// Expected behavior:
/// - it is answered 200, in the text form collectors read;
/// - the samples are 60, 100, 8, 2, `not_holder` 2 and `rate` 1, and 3;
/// - each series has one `HELP` line and then one `TYPE` line of its type, before its sample, in
///   the page's order, each a line of its own; each sample's value reads as the text form's number;
/// - no line holds `dev`, `ana`, `agent`, `bo` or `task-7`, and `{` opens only `reason="`;
/// - the machine was asked the metrics once, by the call's principal.
#[test]
fn the_owner_is_answered_six_series_of_what_the_machine_gives_and_nothing_that_names() {
    let served = Served::start(
        answering(a_seat()).measured(Some(given(Some(counted())))),
        QUICK,
    );
    served.dropped.store(3, Ordering::SeqCst);

    let answer = served.call("GET", "/metrics", "").send();

    assert_eq!(
        (answer.status, answer.header("content-type")),
        (200, Some(PAGE)),
        "{answer:?}"
    );
    assert_eq!(
        samples(&answer.body),
        [
            "munus_waiting_oldest_seconds 60",
            "munus_waiting_oldest_deadline_seconds 100",
            "munus_courier_overdue_oldest_seconds 8",
            "munus_doors_unreached 2",
            r#"munus_refusals_total{reason="not_holder"} 2"#,
            r#"munus_refusals_total{reason="rate"} 1"#,
            "munus_log_dropped_total 3",
        ]
    );
    let heads: Vec<(&str, &str)> = (answer.body.lines())
        .filter(|line| line.starts_with('#'))
        .filter_map(|line| line.split_once(' ').map(|(_, rest)| rest))
        .filter_map(|rest| rest.split_once(' '))
        .collect();
    let expected: Vec<(&str, &str)> = (SERIES.iter())
        .flat_map(|(name, _)| [("HELP", *name), ("TYPE", *name)])
        .collect();
    let named: Vec<(&str, &str)> = (heads.iter())
        .map(|(word, rest)| (*word, rest.split(' ').next().unwrap_or_default()))
        .collect();
    assert_eq!(named, expected, "{}", answer.body);
    assert_eq!(unread(&answer.body), Vec::<&str>::new());
    for (name, kind) in SERIES {
        let first = answer.body.find(&format!("\n{name}")).unwrap_or(usize::MAX);
        let typed = format!("# TYPE {name} {kind}\n");
        assert!(
            answer.body.find(&typed).is_some_and(|at| at < first),
            "{name}"
        );
    }
    for word in ["dev", "ana", "agent", "bo", "task-7"] {
        let named: Vec<&str> = samples(&answer.body)
            .into_iter()
            .filter(|line| line.contains(word))
            .collect();
        assert_eq!(named, Vec::<&str>::new(), "{word}");
    }
    let labelled = samples(&answer.body)
        .into_iter()
        .filter(|line| line.contains('{'))
        .all(|line| line.contains(r#"{reason=""#) && line.matches('=').count() == 1);
    assert!(labelled, "{}", answer.body);
    assert!(answer.body.ends_with("munus_log_dropped_total 3\n"));
    assert_eq!(
        served
            .machine
            .asked()
            .iter()
            .map(|asked| (asked.call, asked.principal.as_str()))
            .collect::<Vec<_>>(),
        [("metrics", ANA)]
    );
}

/// Where the task that has waited longest has no deadline, the time to it is unbounded, `+Inf` as
/// the text form writes it, so that its wait is never past half of it; where none waits, both are
/// 0.
///
/// Scenario: the machine of the test above, its task opened at 20 with no deadline, at 80; then
/// one where none waits; its principal reads `/metrics` of each.
///
/// Expected behavior:
/// - the first's wait is 60 and its time to deadline `+Inf`, every sample a number;
/// - the second's are 0 and 0.
#[test]
fn a_wait_with_no_deadline_has_an_unbounded_time_to_it_and_none_waiting_has_none() {
    let endless = Served::start(
        answering(a_seat()).measured(Some(given_by(Some(counted()), None))),
        QUICK,
    );
    let mut quiet = given(None);
    quiet.health.waiting = None;
    let none = Served::start(answering(a_seat()).measured(Some(quiet)), QUICK);

    let pages = [&endless, &none].map(|served| served.call("GET", "/metrics", "").send().body);

    let waits = pages.each_ref().map(|page| {
        let lines = samples(page);
        (lines[0].to_owned(), lines[1].to_owned())
    });
    assert_eq!(
        waits,
        [
            (
                "munus_waiting_oldest_seconds 60",
                "munus_waiting_oldest_deadline_seconds +Inf"
            ),
            (
                "munus_waiting_oldest_seconds 0",
                "munus_waiting_oldest_deadline_seconds 0"
            ),
        ]
        .map(|(wait, span)| (wait.to_owned(), span.to_owned()))
    );
    assert_eq!(
        pages.each_ref().map(|page| unread(page)),
        [Vec::<&str>::new(), Vec::new()]
    );
}

/// Where the store has not built its read of the counts, the refusals' `HELP` and `TYPE` stand
/// with no line under them, and the other five series are written.
///
/// Scenario: the machine of the test above, giving no count of refusals; its principal reads
/// `/metrics`.
///
/// Expected behavior:
/// - it is answered 200; the samples are the five others';
/// - the refusals' `TYPE` line is followed by the dropped lines' `HELP`.
#[test]
fn where_the_store_counts_nothing_the_refusals_stand_with_no_line_and_the_rest_are_written() {
    let served = Served::start(answering(a_seat()).measured(Some(given(None))), QUICK);

    let answer = served.call("GET", "/metrics", "").send();

    assert_eq!(answer.status, 200, "{answer:?}");
    assert_eq!(samples(&answer.body).len(), 5, "{}", answer.body);
    assert!(
        answer
            .body
            .contains("# TYPE munus_refusals_total counter\n# HELP munus_log_dropped_total "),
        "{}",
        answer.body
    );
}

/// Every name of a reason the machine counts by is a label value of the text form as it stands,
/// with nothing to escape, and no `HELP` line holds a newline of its own.
///
/// Scenario: each reason of the wire's registry whose name the machine words; and the page of the
/// first test.
///
/// Expected behavior:
/// - each such name is of lowercase letters and underscores alone, and there is at least one;
/// - the page has twelve lines of `HELP` and `TYPE`, one of each per series, so no `HELP` line
///   ran on to another.
#[test]
fn every_reason_s_name_is_a_label_value_as_it_stands_and_no_help_runs_on() {
    let names: Vec<&str> = (Reason::ALL.iter())
        .map(|reason| reason.name())
        .filter(|name| machine::speak::worded(name))
        .collect();
    let served = Served::start(
        answering(a_seat()).measured(Some(given(Some(counted())))),
        QUICK,
    );

    let answer = served.call("GET", "/metrics", "").send();

    assert_ne!(names, Vec::<&str>::new());
    let unfit: Vec<&str> = (names.into_iter())
        .filter(|name| {
            !name
                .bytes()
                .all(|byte| byte.is_ascii_lowercase() || byte == b'_')
        })
        .collect();
    assert_eq!(unfit, Vec::<&str>::new());
    let heads = (answer.body.lines())
        .filter(|line| line.starts_with("# HELP ") || line.starts_with("# TYPE "))
        .count();
    let others = (answer.body.lines())
        .filter(|line| line.starts_with('#'))
        .count();
    assert_eq!((heads, others), (12, 12), "{}", answer.body);
}

/// A principal that is not the space's owner is refused `not_holder` and given no page; a call
/// without the token is refused before the machine is asked; and the route takes `GET` alone.
///
/// Scenario: a server over a machine that gives the caller nothing, as for a principal that is
/// not the owner; its principal reads `/metrics`, then reads it with no `authorization`, then sends
/// it a `POST`.
///
/// Expected behavior:
/// - the first is answered 409 `not_holder`, as a problem, with no series;
/// - the second 401 `unauthenticated`;
/// - the third 405, its `Allow` `GET`;
/// - the machine was asked once.
#[test]
fn another_principal_is_refused_not_holder_and_a_call_without_the_token_is_refused_first() {
    let served = Served::start(answering(a_seat()).measured(None), QUICK);

    let other = served.call("GET", "/metrics", "").send();
    let tokenless = served
        .call("GET", "/metrics", "")
        .without("authorization")
        .send();
    let posted = served.call("POST", "/metrics", "").send();

    assert_eq!(
        (other.status, other.problem().refusal().reason()),
        (409, &Open::Known(Reason::NotHolder))
    );
    assert_eq!(
        other.header("content-type"),
        Some(wire::Problem::MEDIA_TYPE)
    );
    assert!(!other.body.contains("munus_"), "{}", other.body);
    assert_eq!(
        (tokenless.status, tokenless.problem().refusal().reason()),
        (401, &Open::Known(Reason::Unauthenticated))
    );
    assert_eq!((posted.status, posted.header("allow")), (405, Some("GET")));
    assert_eq!(served.machine.asked().len(), 1);
}
