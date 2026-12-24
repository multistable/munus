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

/// Returns each alert of the template `rule`, by its name, with its expression.
fn alerts(rule: &str) -> Vec<(String, String)> {
    let lines: Vec<&str> = rule.lines().map(str::trim).collect();
    (lines.iter().enumerate())
        .filter_map(|(at, line)| {
            let alert = line.strip_prefix("- alert: ")?;
            let expr = lines[at + 1].strip_prefix("expr: ")?;
            Some((alert.to_owned(), expr.to_owned()))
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

/// Each series the chart's alerts read is one the page of a served machine writes, each bound is
/// `munus doctor`'s own, the rule is the chart's only where `alerts.enabled` is on, which it is
/// not by default, and it carries the labels of `alerts.labels` beside the chart's own.
///
/// Scenario: the template's alerts and their expressions, read beside the pages that a server in
/// process answers the owner for the health at 10,000 with a task opened at 9,000 and its
/// deadline at 10,500, past half, and at 11,000, at its bound; and with the oldest that the
/// courier owes due at 9,939 and at 9,940, 61 and 60 seconds before the read. Then the template's
/// first line after its licence, its last, its labels, and the values' `alerts`, by default and
/// in the chart stage's `ci/alerts-values.yaml`.
///
/// Expected behavior:
/// - the alerts are `MunusWaitingPastHalf` and `MunusCourierBehind`, and every `munus_` word of
///   their expressions has its `# TYPE` line on the page;
/// - the first is `<series> * HALF > <series>`, which holds past half and not at the bound; the
///   second is `<series> > BEHIND`, which holds at 61 seconds and not at 60;
/// - the template is `{{- if .Values.alerts.enabled }}` … `{{- end }}`, and `alerts.enabled` is
///   `false` in `values.yaml`, `alerts.labels` none;
/// - the rule's labels are the chart's own, then each of `alerts.labels` whose key is none of
///   them; the stage's values turn the alerts on with one such label.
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

    let names: Vec<&str> = alerts.iter().map(|(alert, _)| alert.as_str()).collect();
    assert_eq!(names, ["MunusWaitingPastHalf", "MunusCourierBehind"]);
    for (alert, expr) in &alerts {
        for series in expr.split(' ').filter(|word| word.starts_with("munus_")) {
            let typed = format!("# TYPE {series} ");
            assert!(
                past.lines().any(|line| line.starts_with(&typed)),
                "{alert} reads {series}, which the page does not write"
            );
        }
    }
    let (waiting, courier) = (&alerts[0].1, &alerts[1].1);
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
            "{{- if not (hasKey $own $key) }}",
            "{{ $key | quote }}: {{ $value | quote }}",
            "{{- end }}",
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
