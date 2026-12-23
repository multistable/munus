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

/// What `helm template munus charts/munus -f charts/munus/ci/postgres-values.yaml`
/// printed of the tree's chart: a store on Postgres, its migration's Job last.
const POSTGRES: &str = include_str!("../verify/cases/chart/rendered-postgres.txt");

/// The tree's values of a store on Postgres, as the fake lists them.
const POSTGRES_VALUES: &str = "/r/charts/munus/ci/postgres-values.yaml";

/// The line that opens the migration's Job in a rendering.
const JOB: &str = "# Source: munus/templates/job.yaml";

/// `text`, a rendering of a store on Postgres, with `from` replaced by `to`
/// once in the migration's Job alone.
fn in_job(text: &str, from: &str, to: &str) -> String {
    let (head, job) = text.split_once(JOB).unwrap_or_default();
    assert_eq!(job.matches(from).count(), 1, "{from}");
    format!("{head}{JOB}{}", job.replacen(from, to, 1))
}

/// The machine with the values of a store on Postgres beside the
/// directory's, which helm renders as `rendered`.
fn on_postgres(rendered: &str) -> Fake {
    Fake::clean()
        .with_file(POSTGRES_VALUES, "store:\n  kind: postgres\n")
        .answering("postgres-values.yaml", exits(0, rendered))
}

/// The lines of the stage's findings in `verify --tests` on `fake`.
fn chart_findings(fake: &Fake) -> Vec<String> {
    run("verify --tests", fake)
        .out
        .into_iter()
        .filter(|line| line.starts_with("[chart]"))
        .collect()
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
/// - helm ran four times, each command whole: `helm lint --strict` of the
///   chart over the values, then `helm template` of it released as `munus`,
///   and as each of two names of 53 characters, the longest Helm admits, the
///   first without `munus` and the second holding it;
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
            "helm template a-release-named-as-long-as-helm-admits-a-release-name /r/charts/munus -f /r/charts/munus/ci/directory-values.yaml",
            "helm template munus-of-a-release-named-as-long-as-helm-admits-names /r/charts/munus -f /r/charts/munus/ci/directory-values.yaml",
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
    let refusal = r#"{"ok":false,"command":"config check","error":{"code":"generic","reason":"settings_refused","answers":"operator","details":{"setting":"doors.token","source":"file","change":"Name a file this server can read."}}}"#;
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
            "tool `helm` failed: The program `helm` was not found on `PATH`. — fix: Install helm 4.3.3 and put it on `PATH`; `cargo xtask doctor` shows the version."
        ]
    );
}

/// The store's claim outlives the release, and the server listens where the
/// kubelet's probes reach it; a rendering that loses either is a finding.
///
/// Scenario: the tree's rendering, then the same with the claim's
/// `helm.sh/resource-policy: keep` gone; with `listen.address` `127.0.0.1`;
/// and with `listen.address` gone.
///
/// Expected behavior:
/// - the claim's case is the one finding at `persistentvolumeclaim.yaml`,
///   asserted whole;
/// - each address's case is the one finding at `deployment.yaml` that the
///   probes do not reach it, naming `` `127.0.0.1` ``, then `not given`.
#[test]
fn the_claim_outlives_the_release_and_the_server_listens_where_its_probes_reach() {
    let unkept = findings_of(&planted("    helm.sh/resource-policy: keep\n", ""));
    let looped = findings_of(&planted(
        "    address = \"0.0.0.0\"\n",
        "    address = \"127.0.0.1\"\n",
    ));
    let unsaid = findings_of(&planted("    address = \"0.0.0.0\"\n", ""));

    assert_eq!(
        unkept,
        [
            "[chart] charts/munus/templates/persistentvolumeclaim.yaml:1: The store's claim `munus` is not annotated `helm.sh/resource-policy: keep`, so an uninstall deletes it, and the store with it where its class reclaims by `Delete`. — fix: Annotate the claim `helm.sh/resource-policy: keep`, as `persistentvolumeclaim.yaml` does: the store outlives the release."
        ]
    );
    for (found, address) in [(looped, "`127.0.0.1`"), (unsaid, "not given, `127.0.0.1`")] {
        let head = format!(
            "[chart] charts/munus/templates/deployment.yaml:1: `listen.address` is {address}, which the kubelet's probes, sent to the pod's own address, do not reach"
        );
        assert!(
            found.len() == 1 && found[0].starts_with(&head),
            "{address}: {found:?}"
        );
    }
}

/// The migration's pod holds no token of the chart's account: it rings no
/// door, and a projected token there is one that doors accept as munus.
///
/// Scenario: the tree's rendering of a store on Postgres, then the same with
/// the server's projected token added to the Job's volumes, its last key.
///
/// Expected behavior:
/// - the tree's rendering is no finding;
/// - the token added is the one finding at `job.yaml`, asserted whole.
#[test]
fn the_migration_s_pod_holds_no_token() {
    let tokened = format!(
        "{POSTGRES}        - name: door-token\n          projected:\n            sources:\n              - serviceAccountToken:\n                  audience: \"https://doors.example\"\n                  expirationSeconds: 3600\n                  path: token\n"
    );

    let clean = chart_findings(&on_postgres(POSTGRES));
    let found = chart_findings(&on_postgres(&tokened));

    assert_eq!(clean, Vec::<String>::new());
    assert_eq!(
        found,
        [
            "[chart] charts/munus/templates/job.yaml:1: The migration's pod holds a projected token of the chart's account, which doors accept as munus, though a migration rings no door. — fix: Project the doors' token in the server's pod alone, as `_helpers.tpl`'s `munus.doorVolume` is: `munus migrate` reads no workload token."
        ]
    );
}

/// Each revision is rendered over each file of test values, as an upgrade
/// from the one to the other: the migration's Job renamed with its pod
/// passes; its name kept over a changed pod, or over changed settings with
/// the server's pod unchanged, is a finding; so are a revision that changes
/// nothing and one the chart does not render.
///
/// Scenario: beside the tree's two files of values, the revision
/// `ci/revisions/resources.yaml`; helm renders each file of values as
/// recorded, and the revision over the directory's values as the directory's,
/// unchanged; over the values of a store on Postgres it renders, apart: the
/// Job's resources changed and the Job renamed; the Job's resources changed
/// and its name kept; the settings changed alone, the Job's name and the
/// server's pod kept; the recorded rendering, unchanged; and a refusal by the
/// schema.
///
/// Expected behavior:
/// - helm renders the revision once over each file of values, each command
///   whole;
/// - the Job renamed is no finding;
/// - its name kept is the one finding at `job.yaml`, asserted whole;
/// - the settings changed alone are two findings, the server's at
///   `deployment.yaml` and the Job's at `job.yaml`;
/// - the unchanged rendering is the one finding at the revision, asserted
///   whole;
/// - the refusal is the one finding at the revision, naming the values of a
///   store on Postgres.
#[test]
fn an_upgrade_renames_the_migration_s_job_with_its_pod_and_replaces_the_server_with_its_settings() {
    let revision = "/r/charts/munus/ci/revisions/resources.yaml";
    let revised = |answer: Answer| {
        on_postgres(POSTGRES).with_file(revision, "").answering(
            "postgres-values.yaml -f /r/charts/munus/ci/revisions/resources.yaml",
            answer,
        )
    };
    let resourced = in_job(
        POSTGRES,
        "              cpu: 100m\n",
        "              cpu: 250m\n",
    );
    let renamed = resourced.replacen(
        "  name: munus-migrate-6635c5e9b4\n",
        "  name: munus-migrate-0123456789\n",
        1,
    );
    let resettled = POSTGRES.replacen(
        "    allow = [\"10.0.0.0/8\"]\n",
        "    allow = [\"192.168.0.0/16\"]\n",
        1,
    );
    let refusal = Answer::Exits(
        1,
        String::new(),
        "Error: values don't meet the specifications of the schema(s) in the following chart(s):\nmunus:\n- at '/resources': got string, want object\n".to_owned(),
    );
    let ran = revised(exits(0, &renamed));

    let clean = chart_findings(&ran);
    let kept = chart_findings(&revised(exits(0, &resourced)));
    let settled = chart_findings(&revised(exits(0, &resettled)));
    let unchanged = chart_findings(&revised(exits(0, POSTGRES)));
    let refused = chart_findings(&revised(refusal));

    assert_eq!(
        ran.lines("revisions/"),
        [
            "helm template munus /r/charts/munus -f /r/charts/munus/ci/directory-values.yaml -f /r/charts/munus/ci/revisions/resources.yaml",
            "helm template munus /r/charts/munus -f /r/charts/munus/ci/postgres-values.yaml -f /r/charts/munus/ci/revisions/resources.yaml",
        ]
    );
    assert_eq!(clean, Vec::<String>::new());
    assert_eq!(
        kept,
        [
            "[chart] charts/munus/templates/job.yaml:1: The migration's Job keeps its name `munus-migrate-6635c5e9b4` over `charts/munus/ci/revisions/resources.yaml`, which changes its pod: Kubernetes refuses a Job's pod changed in place, so the upgrade fails and leaves the release failed, as every upgrade after it. — fix: Name the Job from a hash of its whole rendered pod, as `job.yaml` does, so that any value its pod reads renames it."
        ]
    );
    assert_eq!(settled.len(), 2, "{settled:?}");
    assert!(
        settled[0].starts_with("[chart] charts/munus/templates/deployment.yaml:1: The server's pod is unchanged over `charts/munus/ci/revisions/resources.yaml`, which changes the settings"),
        "{settled:?}"
    );
    assert!(
        settled[1].starts_with("[chart] charts/munus/templates/job.yaml:1: The migration's Job keeps its name `munus-migrate-6635c5e9b4` over `charts/munus/ci/revisions/resources.yaml`, which changes the settings"),
        "{settled:?}"
    );
    assert_eq!(
        unchanged,
        [
            "[chart] charts/munus/ci/revisions/resources.yaml:1: The revision changes nothing the chart renders over any file of test values, so it holds nothing. — fix: Change one value that a pod reads, which `values.schema.json` admits, as the file's head says."
        ]
    );
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(
        refused[0].starts_with("[chart] charts/munus/ci/revisions/resources.yaml:1: The chart does not render `charts/munus/ci/postgres-values.yaml` with this revision layered over it:"),
        "{refused:?}"
    );
}

/// Every name and label the chart renders fits what Kubernetes admits for
/// every release name Helm admits: the stage renders the chart released under
/// two names of 53 characters, and a name or a label past its limit there is
/// a finding, as is a rendering the chart refuses.
///
/// Scenario: beside the tree's values, those of a store on Postgres; helm
/// renders each as recorded, but where the release is the 53-character name
/// holding `munus`: over the values of a store on Postgres, apart, the
/// migration's Job named in 64 bytes; over the directory's, the server's pod
/// labelled `app.kubernetes.io/instance` with 64 bytes; and over the
/// directory's, a refusal.
///
/// Expected behavior:
/// - the Job's name is the one finding at `job.yaml`, asserted whole;
/// - the label is the one finding at `deployment.yaml`, naming its key and
///   its 64 bytes;
/// - the refusal is the one finding at the directory's values, naming the
///   release.
#[test]
fn a_name_or_a_label_past_what_kubernetes_admits_under_a_long_release_name_is_a_finding() {
    let release = "munus-of-a-release-named-as-long-as-helm-admits-names";
    let long = "x".repeat(64);
    let over = |values: &str| {
        format!("helm template {release} /r/charts/munus -f /r/charts/munus/ci/{values}")
    };
    let job = format!("{}-migrate-0123456789", "x".repeat(45));
    let named = in_job(
        POSTGRES,
        "  name: munus-migrate-6635c5e9b4\n",
        &format!("  name: {job}\n"),
    );
    let labelled = planted(
        "        app.kubernetes.io/instance: munus\n",
        &format!("        app.kubernetes.io/instance: {long}\n"),
    );
    let refusal = Answer::Exits(1, String::new(), "Error: a template failed\n".to_owned());

    let jobbed = chart_findings(
        &on_postgres(POSTGRES).answering(&over("postgres-values.yaml"), exits(0, &named)),
    );
    let labels = chart_findings(
        &Fake::clean().answering(&over("directory-values.yaml"), exits(0, &labelled)),
    );
    let refused = chart_findings(&Fake::clean().answering(&over("directory-values.yaml"), refusal));

    assert_eq!(
        jobbed,
        [format!(
            "[chart] charts/munus/templates/job.yaml:1: Released as `{release}`, a name Helm admits, the Job's name `{job}` is 64 bytes, past the 63 that Kubernetes admits of a Job's name, which labels its pods, so the release fails. — fix: Cut the name's base so that the whole fits 63 bytes for every release name of 53 characters, then trim a trailing `-`, as `job.yaml` cuts the Job's."
        )]
    );
    assert_eq!(labels.len(), 1, "{labels:?}");
    assert!(
        labels[0].starts_with(&format!(
            "[chart] charts/munus/templates/deployment.yaml:1: Released as `{release}`, a name Helm admits, the Deployment `munus` has the label `app.kubernetes.io/instance` of 64 bytes"
        )),
        "{labels:?}"
    );
    assert_eq!(refused.len(), 1, "{refused:?}");
    assert!(
        refused[0].starts_with(&format!(
            "[chart] charts/munus/ci/directory-values.yaml:1: The chart does not render these values released as `{release}`, a name Helm admits:"
        )),
        "{refused:?}"
    );
}
