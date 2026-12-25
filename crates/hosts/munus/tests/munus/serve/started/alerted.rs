// SPDX-License-Identifier: Apache-2.0
//! The chart's two alerts, `charts/munus/templates/prometheusrule.yaml`, against the page a
//! served machine answers and the bounds of `munus doctor`: each series an alert reads is one the
//! page writes, each bound is the doctor's own, the rule is rendered only where the chart's
//! value `alerts.enabled`, off by default, is on, and it carries the labels of `alerts.labels`.

use std::path::Path;

use wire::HealthCourier;

use super::judged::{health, page, sample, served};

/// Returns the text of the chart's file at `path`, under its folder.
fn chart(path: &str) -> String {
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../../charts/munus");
    std::fs::read_to_string(folder.join(path)).unwrap()
}

/// An alert of the template, as its lines say it.
struct Alert {
    /// Its name, `alert:`.
    name: String,
    /// Its expression, `expr:`.
    expr: String,
    /// How long its expression holds before it fires, `for:`.
    held: String,
    /// The check of `munus doctor` its description names, as "its check `<name>`".
    check: String,
    /// The skill its description names, as "`munus describe skill <name>`".
    skill: String,
}

/// Returns each alert of the template `rule`, in its order.
fn alerts(rule: &str) -> Vec<Alert> {
    let lines: Vec<&str> = rule.lines().map(str::trim).collect();
    (lines.iter().enumerate())
        .filter_map(|(at, line)| {
            let name = line.strip_prefix("- alert: ")?;
            let after = |key: &str| {
                (lines[at + 1..].iter())
                    .find_map(|line| line.strip_prefix(key))
                    .unwrap_or_default()
                    .to_owned()
            };
            let description = after("description: ");
            let check = (description.split_once("its check `"))
                .and_then(|(_, rest)| rest.split_once('`'))
                .map_or("", |(check, _)| check);
            let skill = (description.split_once("`munus describe skill "))
                .and_then(|(_, rest)| rest.split_once('`'))
                .map_or("", |(skill, _)| skill);
            Some(Alert {
                name: name.to_owned(),
                expr: after("expr: "),
                held: after("for: "),
                check: check.to_owned(),
                skill: skill.to_owned(),
            })
        })
        .collect()
}

/// Returns whether `expr`, of the form `<series> * <number> > <series>` or `<series> > <number>`,
/// holds of the samples of `page`, each series read as its value there.
fn holds(expr: &str, page: &str) -> bool {
    let value = |word: &str| -> f64 {
        if word.starts_with("munus_") {
            sample(page, word).parse().unwrap()
        } else {
            word.parse().unwrap()
        }
    };
    match expr.split(' ').collect::<Vec<_>>()[..] {
        [left, "*", times, ">", right] => value(left) * value(times) > value(right),
        [left, ">", right] => value(left) > value(right),
        _ => panic!("an expression of no form this test reads: {expr}"),
    }
}

/// Each series the chart's alerts read is one the page of a served machine writes, and each bound
/// is `munus doctor`'s own.
///
/// Scenario: the template's alerts, their expressions, how long each holds and the check and the
/// skill its description names, read beside the pages that a server in process answers the owner for the
/// health at 10,000 with a task opened at 9,000 and its deadline at 10,500, past half, and at
/// 11,000, at its bound; and with the oldest that the courier owes due at 9,939 and at 9,940, 61
/// and 60 seconds before the read.
///
/// Expected behavior:
/// - the alerts are `MunusWaitingPastHalf` and `MunusCourierBehind`, each held `5m`, each
///   description naming its own check of the doctor, `waiting` and `courier`, and the skill
///   `operating-munus`, one the program carries; and every `munus_` word of their expressions
///   has its `# TYPE` line on the page;
/// - the first is `<series> * HALF > <series>`, which holds past half and not at the bound; the
///   second is `<series> > BEHIND`, which holds at 61 seconds and not at 60.
#[test]
fn the_chart_s_alerts_read_the_page_s_series_at_the_doctor_s_bounds() {
    let runtime = tokio::runtime::Builder::new_multi_thread()
        .worker_threads(2)
        .enable_all()
        .build()
        .unwrap();
    let rule = chart("templates/prometheusrule.yaml");
    let alerts = alerts(&rule);
    let read = |health| {
        let (address, _stop) = served(&runtime, health);
        page(address)
    };
    let waited = |deadline| read(health(Some((Some(9_000), Some(deadline)))));
    let owed = |due| {
        let mut health = health(None);
        health.courier = HealthCourier::new(Some(due));
        read(health)
    };
    let (past, bound) = (waited(10_500), waited(11_000));
    let (behind, within) = (owed(9_939), owed(9_940));

    let said: Vec<(&str, &str, &str, &str)> = (alerts.iter())
        .map(|alert| {
            (
                alert.name.as_str(),
                alert.held.as_str(),
                alert.check.as_str(),
                alert.skill.as_str(),
            )
        })
        .collect();
    assert_eq!(
        said,
        [
            ("MunusWaitingPastHalf", "5m", "waiting", "operating-munus"),
            ("MunusCourierBehind", "5m", "courier", "operating-munus"),
        ]
    );
    let program = cli::tree().unwrap();
    for Alert { name, skill, .. } in &alerts {
        assert!(
            program
                .skills()
                .iter()
                .any(|carried| carried.name() == skill),
            "{name} names the skill {skill}, which the program does not carry"
        );
    }
    for Alert { name, expr, .. } in &alerts {
        for series in expr.split(' ').filter(|word| word.starts_with("munus_")) {
            let typed = format!("# TYPE {series} ");
            assert!(
                past.lines().any(|line| line.starts_with(&typed)),
                "{name} reads {series}, which the page does not write"
            );
        }
    }
    let (waiting, courier) = (&alerts[0].expr, &alerts[1].expr);
    let words: Vec<&str> = waiting.split(' ').collect();
    assert_eq!(words[1..4], ["*", &cli::session::HALF.to_string(), ">"]);
    assert_eq!(
        (holds(waiting, &past), holds(waiting, &bound)),
        (true, false)
    );
    let words: Vec<&str> = courier.split(' ').collect();
    assert_eq!(words[1..], [">", &cli::session::BEHIND.to_string()]);
    assert_eq!(
        (holds(courier, &behind), holds(courier, &within)),
        (true, false)
    );
}

/// The rule is the chart's only where `alerts.enabled` is on, which it is not by default, and it
/// carries the labels of `alerts.labels` beside the chart's own, refusing one the chart sets
/// itself.
///
/// Scenario: the template's first line after its licence, its last and its labels, and the
/// values' `alerts`, by default and in the chart stage's `ci/alerts-values.yaml`.
///
/// Expected behavior:
/// - the template is `{{- if .Values.alerts.enabled }}` … `{{- end }}`, and `alerts.enabled` is
///   `false` in `values.yaml`, `alerts.labels` none;
/// - the rule's labels are the chart's own, then each of `alerts.labels`, a key the chart sets
///   itself refused, naming it and the chart's value; the stage's values turn the alerts on with
///   one label of their own.
#[test]
fn the_chart_s_rule_is_rendered_only_where_its_value_is_on_with_the_labels_it_adds() {
    let rule = chart("templates/prometheusrule.yaml");
    let body: Vec<&str> = (rule.lines())
        .skip_while(|line| !line.starts_with("{{- if"))
        .filter(|line| !line.is_empty())
        .collect();
    assert_eq!(body.first(), Some(&"{{- if .Values.alerts.enabled }}"));
    assert_eq!(body.last(), Some(&"{{- end }}"));
    let labels: Vec<&str> = (rule.lines())
        .skip_while(|line| *line != "  labels:")
        .skip(1)
        .take_while(|line| line.starts_with("    "))
        .map(str::trim)
        .collect();
    assert_eq!(
        labels,
        [
            r#"{{- include "munus.labels" . | nindent 4 }}"#,
            r#"{{- $own := include "munus.labels" . | fromYaml }}"#,
            "{{- range $key, $value := .Values.alerts.labels }}",
            "{{- if hasKey $own $key }}",
            r#"{{- fail (printf "alerts.labels sets %q, which the chart sets itself to %q: select the rule by another label" $key (get $own $key)) }}"#,
            "{{- end }}",
            "{{ $key | quote }}: {{ $value | quote }}",
            "{{- end }}",
        ]
    );
    let values = chart("values.yaml");
    let defaults = values.split_once("\nalerts:\n").unwrap().1;
    let set: Vec<&str> = defaults
        .lines()
        .filter(|line| !line.trim_start().starts_with('#'))
        .collect();
    assert_eq!(set[..2], ["  enabled: false", "  labels: {}"]);
    let staged = chart("ci/alerts-values.yaml");
    assert!(staged.ends_with("alerts:\n  enabled: true\n  labels:\n    release: prometheus\n"));
}
