// SPDX-License-Identifier: Apache-2.0
//! The chart as a stage of `verify`, over the fake machine of `../verify/`:
//! which changes run it, what it runs, and each fault it finds, with a case
//! that must fail beside the clean control. A rendering's faults are planted
//! in what helm printed of the tree's chart,
//! `../verify/cases/chart/rendered.txt`, one line changed.

#[expect(
    dead_code,
    reason = "the fake machine serves three test binaries, and this one uses a part of it"
)]
#[path = "../verify/fake.rs"]
mod fake;

use xtask::finding::Exit;

use fake::chart::RENDERED;
use fake::{Answer, Fake, exits, run, tool_lines};

/// The findings of `verify --tests`, outside git, when helm renders the
/// test values as `rendered`.
fn findings_of(rendered: &str) -> Vec<String> {
    let fake = Fake::clean().answering("helm template", exits(0, rendered));
    run("verify --tests", &fake)
        .out
        .into_iter()
        .filter(|line| line.starts_with("[chart]"))
        .collect()
}

/// The recorded rendering with `from` replaced by `to`, once.
fn planted(from: &str, to: &str) -> String {
    assert_eq!(RENDERED.matches(from).count(), 1, "{from}");
    RENDERED.replacen(from, to, 1)
}

/// A change under `charts/` lints and renders each test values file, and has
/// the server check the settings the chart gives it.
///
/// Scenario: in git, the change against `main` modifies
/// `charts/munus/values.yaml`, and nothing else; helm renders the chart as
/// the tree's chart renders `ci/directory-values.yaml`.
///
/// Expected behavior:
/// - `verify --tests` exits 0;
/// - helm ran twice, each command whole: `helm lint --strict` of the chart
///   over the values, then `helm template munus` of it;
/// - cargo ran the program, which checked the rendered settings, written
///   under the build folder;
/// - the check found `MUNUS_DOORS_TOKEN` set to the stage's own file, as the
///   pod mounts its projected token, and no `MUNUS_STORE_PASSWORD_FILE`, which
///   a store in a directory refuses.
#[test]
fn a_change_under_charts_renders_the_chart_and_the_server_checks_its_settings() {
    let fake = Fake::clean().in_git("M\0charts/munus/values.yaml\0", "");

    let ran = run("verify --tests", &fake);

    assert_eq!(ran.exit, Exit::Clean, "{:?}", ran.out);
    assert_eq!(
        fake.lines("helm "),
        [
            "helm lint --strict /r/charts/munus -f /r/charts/munus/ci/directory-values.yaml",
            "helm template munus /r/charts/munus -f /r/charts/munus/ci/directory-values.yaml",
        ]
    );
    assert_eq!(
        fake.lines("config check"),
        [
            "cargo run --quiet -p munus --locked -- config check --config /r/target/xtask/chart/directory-values.toml"
        ]
    );
    assert_eq!(
        fake.found("config check", "MUNUS_DOORS_TOKEN"),
        [Some("/r/target/xtask/chart/token-file".to_owned())]
    );
    assert_eq!(
        fake.found("config check", "MUNUS_STORE_PASSWORD_FILE"),
        [None]
    );
}

/// Where the settings name a password file, the server's check is given one
/// of the stage's own, as the pod mounts the database's Secret.
///
/// Scenario: outside git, helm renders the tree's settings with
/// `store.password_file` added, `/etc/munus/password/password`.
///
/// Expected behavior:
/// - `verify --tests` exits 0;
/// - the check found `MUNUS_STORE_PASSWORD_FILE` set to the stage's own file.
#[test]
fn where_the_settings_name_a_password_file_the_check_is_given_one() {
    let named = planted(
        "    data = \"/data/munus\"\n",
        "    data = \"/data/munus\"\n    password_file = \"/etc/munus/password/password\"\n",
    );
    let fake = Fake::clean().answering("helm template", exits(0, &named));

    let ran = run("verify --tests", &fake);

    assert_eq!(ran.exit, Exit::Clean, "{:?}", ran.out);
    assert_eq!(
        fake.found("config check", "MUNUS_STORE_PASSWORD_FILE"),
        [Some("/r/target/xtask/chart/password-file".to_owned())]
    );
}

/// A change to the server's settings runs the chart, and one elsewhere does
/// not, its note saying why.
///
/// Scenario: in git, first a change to the settings' table alone, then a
/// change to a stage of the tool alone.
///
/// Expected behavior:
/// - with the settings changed, helm ran;
/// - with the stage changed, helm did not run, and a note says that `chart`
///   did not run, since the change touches nothing under `charts/` or the
///   server's settings.
#[test]
fn a_change_to_the_settings_runs_the_chart_and_one_elsewhere_does_not() {
    let settings = Fake::clean().in_git("M\0crates/cli/cli/src/serve/settings/table.rs\0", "");
    let elsewhere = Fake::clean().in_git("M\0tools/xtask/src/stages/format.rs\0", "");

    run("verify --tests", &settings);
    let skipped = run("verify --tests", &elsewhere);

    assert!(settings.ran("helm template"));
    assert!(!elsewhere.ran("helm"));
    assert!(skipped.err.contains(
        &"note: `chart` did not run. The change touches nothing under `charts/` or the server's settings, `crates/cli/cli/src/serve/`."
            .to_owned()
    ));
}

/// Values that the schema must refuse are a finding where the chart renders
/// them, and pass where its schema refuses them.
///
/// Scenario: outside git, the chart holds `ci/refused/tag.yaml`; helm first
/// renders it over the directory's values, then refuses it by the schema,
/// then refuses it for a template's fault.
///
/// Expected behavior:
/// - rendered, the file is the one finding, asserted whole;
/// - refused by the schema, `verify --tests` exits 0;
/// - refused otherwise, the file is a finding that says so.
#[test]
fn values_the_schema_must_refuse_and_renders_are_a_finding() {
    let refused = "/r/charts/munus/ci/refused/tag.yaml";
    let with = |answer: Answer| {
        Fake::clean()
            .with_file(refused, "")
            .answering("refused/tag.yaml", answer)
    };
    let rendered = with(exits(0, RENDERED));
    let schema = with(Answer::Exits(
        1,
        String::new(),
        "Error: values don't meet the specifications of the schema(s) in the following chart(s):\nmunus:\n- at '/image/repository': does not match pattern\n".to_owned(),
    ));
    let other = with(Answer::Exits(
        1,
        String::new(),
        "Error: template: munus/templates/deployment.yaml:9: function \"nope\" not defined\n"
            .to_owned(),
    ));

    let found = run("verify --tests", &rendered);
    let passed = run("verify --tests", &schema);
    let elsewhere = run("verify --tests", &other);

    assert_eq!(
        found.out,
        [
            "[chart] charts/munus/ci/refused/tag.yaml:1: The chart renders these values, which its schema must refuse. — fix: Refuse the value in `values.schema.json`, as the comment at the file's head says why."
        ]
    );
    assert_eq!(passed.exit, Exit::Clean, "{:?}", passed.out);
    assert!(
        elsewhere.out.iter().any(|line| line.starts_with(
            "[chart] charts/munus/ci/refused/tag.yaml:1: The chart refuses these values, but not by its schema:"
        )),
        "{:?}",
        elsewhere.out
    );
}

/// The server's pod as the chart renders it holds every need, and each need
/// lost is a finding at its template.
///
/// Scenario: the tree's rendering, then the same with one line changed for
/// each case: a `preStop` hook; a grace of 20 seconds against a drain of 5;
/// a readiness probe waited for one second; an image by tag; two replicas;
/// the store at the volume's root; the kubelet's walk of the volume at every
/// mount; a liveness probe on `/readyz`.
///
/// Expected behavior:
/// - the tree's rendering is no finding;
/// - each case is one finding at `charts/munus/templates/deployment.yaml`,
///   whose message begins as stated.
#[test]
fn each_need_of_the_server_s_pod_lost_is_a_finding_at_its_template() {
    let cases = [
        (
            "          imagePullPolicy: IfNotPresent\n          args:\n            - serve",
            "          imagePullPolicy: IfNotPresent\n          lifecycle:\n            preStop:\n              sleep:\n                seconds: 5\n          args:\n            - serve",
            "A container has a `preStop` hook",
        ),
        (
            "terminationGracePeriodSeconds: 25",
            "terminationGracePeriodSeconds: 20",
            "The pod's grace is 20 seconds",
        ),
        (
            "              path: /readyz\n              port: http\n            periodSeconds: 5\n            timeoutSeconds: 2",
            "              path: /readyz\n              port: http\n            periodSeconds: 5\n            timeoutSeconds: 1",
            "The readiness probe is not `/readyz`",
        ),
        (
            "image: registry.example/munus@sha256:",
            "image: registry.example/munus:1.0@sha256:",
            "The image `registry.example/munus:1.0@sha256:",
        ),
        (
            "  replicas: 1",
            "  replicas: 2",
            "The server's `Deployment` runs other than one replica",
        ),
        (
            "data = \"/data/munus\"",
            "data = \"/data\"",
            "`store.data` is /data, not a folder below the volume's root",
        ),
        (
            "fsGroupChangePolicy: OnRootMismatch",
            "fsGroupChangePolicy: Always",
            "The pod's `securityContext.fsGroupChangePolicy` is not `OnRootMismatch`",
        ),
        (
            "          livenessProbe:\n            httpGet:\n              path: /livez",
            "          livenessProbe:\n            httpGet:\n              path: /readyz",
            "The `livenessProbe` is not on `/livez`",
        ),
    ];

    let clean = findings_of(RENDERED);

    assert_eq!(clean, Vec::<String>::new());
    for (from, to, said) in cases {
        let found = findings_of(&planted(from, to));
        let head = format!("[chart] charts/munus/templates/deployment.yaml:1: {said}");
        assert!(
            found.len() == 1 && found.iter().all(|line| line.starts_with(&head)),
            "{said}: {found:?}"
        );
    }
}

/// The server receives the doors' token, the pod's own projected for an
/// audience, in a volume it mounts whole, and runs as the chart's account; a
/// rendering that loses either is a finding.
///
/// Scenario: the tree's rendering, which projects the `ServiceAccount` `munus`'s
/// token for the audience `doors` in the volume `door-token`, mounted at
/// `/etc/munus/doors`, and sets `doors.token` to its file; then the same with
/// the setting gone, the mount gone, the volume mounted by `subPath`, the
/// volume a Secret's, the projection with no audience, and, apart, the pod's
/// `serviceAccountName` gone.
///
/// Expected behavior:
/// - the tree's rendering is no finding;
/// - each token case is the one finding that `doors.token` is not the file of
///   the pod's projected token that the server's container mounts whole;
/// - with no `serviceAccountName`, the one finding is that the pod runs as the
///   namespace's `default`, not a `ServiceAccount` the chart renders.
#[test]
fn the_server_receives_its_own_projected_token_mounted_whole_and_runs_as_the_chart_s_account() {
    let mount = "            - name: door-token\n              mountPath: /etc/munus/doors\n              readOnly: true\n";
    let projected = "          projected:\n            sources:\n              - serviceAccountToken:\n                  audience: \"doors\"\n";
    let cases = [
        ("    token = \"/etc/munus/doors/token\"\n", "", "not given"),
        (mount, "", "/etc/munus/doors/token"),
        (
            mount,
            "            - name: door-token\n              mountPath: /etc/munus/doors\n              subPath: token\n              readOnly: true\n",
            "/etc/munus/doors/token",
        ),
        (
            "          projected:\n",
            "          secret:\n",
            "/etc/munus/doors/token",
        ),
        (
            projected,
            "          projected:\n            sources:\n              - serviceAccountToken:\n                  audience: \"\"\n",
            "/etc/munus/doors/token",
        ),
    ];

    let clean = findings_of(RENDERED);
    let unnamed = findings_of(&planted("      serviceAccountName: munus\n", ""));

    assert_eq!(clean, Vec::<String>::new());
    for (from, to, token) in cases {
        let found = findings_of(&planted(from, to));
        assert_eq!(
            found,
            [format!(
                "[chart] charts/munus/templates/deployment.yaml:1: `doors.token` is {token}, not the file of the pod's token projected for an audience, which the server's container mounts whole. — fix: Project the ServiceAccount's token for `doors.token.audience` in a volume the server mounts whole, and set `doors.token` to its file: a door that checks its caller refuses a bell without the token, and the kubelet rotates it in place."
            )],
            "{token}"
        );
    }
    assert_eq!(
        unnamed,
        [
            "[chart] charts/munus/templates/deployment.yaml:1: The pod runs as the namespace's `default`, not a ServiceAccount the chart renders. — fix: Render the chart's ServiceAccount and name it in the pod's `serviceAccountName`: a door knows the bell's sender by it."
        ]
    );
}

/// The pods carry the `PriorityClass` that the values name, and a rendering
/// that loses it, or names another, is a finding at its template.
///
/// Scenario: the tree's values name the `PriorityClass` `stores`; helm renders
/// the tree's chart, then the same with the pod's `priorityClassName` gone,
/// then with it `other`.
///
/// Expected behavior:
/// - the tree's rendering is no finding;
/// - each case is the one finding that the pod's `priorityClassName` is not
///   the values', at `charts/munus/templates/deployment.yaml`.
#[test]
fn the_pods_carry_the_priority_class_the_values_name() {
    let line = "      priorityClassName: stores\n";
    let cases = [
        ("", "not given"),
        ("      priorityClassName: other\n", "other"),
    ];

    let clean = findings_of(RENDERED);

    assert_eq!(clean, Vec::<String>::new());
    for (to, class) in cases {
        let found = findings_of(&planted(line, to));
        assert_eq!(
            found,
            [format!(
                "[chart] charts/munus/templates/deployment.yaml:1: The pod's `priorityClassName` is {class}, where the values name stores. — fix: Render `priorityClassName` in each pod from the values, as `_helpers.tpl`'s `munus.podAccount` does."
            )],
            "{class}"
        );
    }
}

/// Settings that the server refuses are a finding at the values they were
/// rendered from.
///
/// Scenario: outside git, `munus config check` refuses the rendered settings,
/// naming `doors.token` and the change it needs.
///
/// Expected behavior:
/// - `verify --tests` exits 1;
/// - the one finding, at `ci/directory-values.yaml`, names the setting and
///   the change.
#[test]
fn settings_the_server_refuses_are_a_finding_at_their_values() {
    let refusal = r#"{"ok":false,"command":"config check","error":{"code":"generic","reason":"settings_refused","details":{"setting":"doors.token","source":"file","change":"Name a file this server can read."}}}"#;
    let fake = Fake::clean().answering("config check --config", exits(1, refusal));

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::Findings);
    assert_eq!(
        run.out,
        [
            "[chart] charts/munus/ci/directory-values.yaml:1: `munus config check` refuses the settings the chart renders from these values, `doors.token`: Name a file this server can read. — fix: Render the setting as the server reads it (`docs/settings.md`), and refuse in `values.schema.json` each value that the server refuses."
        ]
    );
}

/// A missing helm is a tool failure, with the pin's fix.
///
/// Scenario: outside git, `helm` is not on `PATH`.
///
/// Expected behavior:
/// - `verify --tests` exits 2;
/// - its one tool line says that `helm` was not found on `PATH`, with the fix
///   to install helm at its pin.
#[test]
fn a_missing_helm_is_a_failed_tool_with_the_pin_s_fix() {
    let fake = Fake::clean().answering("helm lint", Answer::Missing);

    let run = run("verify --tests", &fake);

    assert_eq!(run.exit, Exit::ToolFailed);
    assert_eq!(
        tool_lines(&run.err),
        [
            "tool `helm` failed: The program `helm` was not found on `PATH`. — fix: Install helm 4.3.2 and put it on `PATH`; `cargo xtask doctor` shows the version."
        ]
    );
}
