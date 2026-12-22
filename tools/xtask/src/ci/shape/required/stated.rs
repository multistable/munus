// SPDX-License-Identifier: Apache-2.0
//! What the workflow that holds `ci-ok` is held to, stated once: each step
//! whose failure is a verdict, whole, and what every step of it runs under.

/// One step held whole: its name, its script line for line, and its `env:`,
/// each exactly.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Held {
    /// The step's `name`.
    pub name: &'static str,
    /// Its `run`, a line at a time.
    pub script: &'static [&'static str],
    /// Its `env:`, each name with its value as the workflow writes it.
    pub env: &'static [(&'static str, &'static str)],
}

/// For each job that `ci-ok` waits for, and for `ci-ok`, the steps whose
/// failure is a verdict, or that make what one judges with, in their order:
/// the build of the tool, the plan and the tool's hash; the check of every
/// tool against its pin, the lines that run a hook, the shape, the workflow lint, the scan with its
/// self-check, `verify`, and the TypeScript client's suite on the oldest Node
/// it promises; the check of the fetched tool's hash, the pins
/// it reads, the lists at the base and in the change, and their judgement;
/// the crates' advisories and the site's audit;
/// the check of the fetched tool's hash, the rules of `main` read and held;
/// the walk of the model and the kernel; the plan's answer, the check of the hash, the run's own list of jobs, and
/// the verdict.
pub const REQUIRED: [(&str, &[Held]); 7] = [
    (
        "plan",
        &[
            Held {
                name: "Build the tool",
                script: &["cargo build --locked --quiet --package xtask"],
                env: &[],
            },
            Held {
                name: "Plan what the run is due",
                script: &[
                    "target/debug/xtask ci plan --event \"$EVENT\" --ref \"$REF\" --base \"$BASE\" | tee -a \"$GITHUB_OUTPUT\" \"$GITHUB_STEP_SUMMARY\"",
                ],
                env: &[
                    ("EVENT", "${{ github.event_name }}"),
                    ("REF", "${{ github.ref }}"),
                    (
                        "BASE",
                        "${{ github.event.pull_request.base.sha || github.event.before }}",
                    ),
                ],
            },
            Held {
                name: "Take the tool's SHA-256",
                script: &[
                    "echo \"sha256=$(sha256sum target/debug/xtask | cut -d' ' -f1)\" | tee -a \"$GITHUB_OUTPUT\"",
                ],
                env: &[],
            },
        ],
    ),
    (
        "verify",
        &[
            Held {
                name: "Check every tool against its pin",
                script: &["cargo xtask doctor"],
                env: &[],
            },
            Held {
                name: "Run each hook's line, with no tool and with one",
                script: &["bash .github/hook-lines.sh"],
                env: &[],
            },
            Held {
                name: "Hold the workflows to their shape",
                script: &["cargo xtask ci shape"],
                env: &[],
            },
            Held {
                name: "Lint the workflows",
                script: &["zizmor --offline --config .github/zizmor.yml ."],
                env: &[],
            },
            Held {
                name: "Scan the change's commits and messages for secrets",
                script: &[
                    "waivers=\"$RUNNER_TEMP/no-waivers\"",
                    "mkdir -p \"$waivers\"",
                    "strict=(--redact --ignore-gitleaks-allow --gitleaks-ignore-path \"$waivers\" --config .github/betterleaks.toml)",
                    "bash .github/secrets-canary.sh \"$RUNNER_TEMP/canary\" \"${strict[@]}\"",
                    "rm -f .gitleaksignore .betterleaksignore",
                    "if [ \"$EVENT\" = pull_request ] || { [ -n \"$BASE\" ] && [ \"$BASE\" != 0000000000000000000000000000000000000000 ]; }; then",
                    "  range=\"$BASE..HEAD\"",
                    "else",
                    "  range=HEAD",
                    "fi",
                    "echo \"The scan reads $(git rev-list --count \"$range\") commit(s): $range.\"",
                    "messages=\"$RUNNER_TEMP/messages\"",
                    "mkdir -p \"$messages\"",
                    "git log --format='%H%n%B' \"$range\" > \"$messages/messages.txt\"",
                    "if ! betterleaks git . \"${strict[@]}\" --log-opts=\"--diff-merges=first-parent $range\" \\",
                    "  || ! betterleaks dir \"$messages\" \"${strict[@]}\"; then",
                    "  echo \"::error title=secrets::betterleaks found a secret in the change's commits or messages, or could not run: the step's log says which, redacted. Rotate a real secret, then take it out of every commit of the branch.\"",
                    "  exit 1",
                    "fi",
                ],
                env: &[
                    ("EVENT", "${{ github.event_name }}"),
                    (
                        "BASE",
                        "${{ github.event.pull_request.base.sha || github.event.before }}",
                    ),
                ],
            },
            Held {
                name: "Verify every stage, the change against its base",
                script: &[
                    "cargo xtask verify --all --base \"$AGAINST\" | tee \"$RUNNER_TEMP/findings\"",
                ],
                env: &[("AGAINST", "${{ needs.plan.outputs.against }}")],
            },
            Held {
                name: "Run the TypeScript client's suite on the floor's Node",
                script: &["cargo xtask ci floor"],
                env: &[],
            },
        ],
    ),
    (
        "advisories",
        &[
            Held {
                name: "Check the advisories",
                script: &["cargo deny --config deny.toml check advisories"],
                env: &[],
            },
            Held {
                name: "Audit the site's lockfile",
                script: &[
                    "if ! pnpm --dir site audit; then",
                    "  echo \"::error title=advisories::pnpm audit found a package of site/pnpm-lock.yaml with a known advisory, or could not ask the registry: the step's log names each. Update the package, or override it in site/pnpm-workspace.yaml past the advisory.\"",
                    "  exit 1",
                    "fi",
                ],
                env: &[],
            },
            Held {
                name: "Audit the TypeScript client's lockfile",
                script: &[
                    "if ! pnpm --dir sdk/typescript audit; then",
                    "  echo \"::error title=advisories::pnpm audit found a package of sdk/typescript/pnpm-lock.yaml with a known advisory, or could not ask the registry: the step's log names each. Update the package, or override it in sdk/typescript/pnpm-workspace.yaml past the advisory.\"",
                    "  exit 1",
                    "fi",
                ],
                env: &[],
            },
        ],
    ),
    (
        "rules",
        &[
            Held {
                name: "Check the tool against the hash that plan took",
                script: &[
                    "found=$(find \"$RUNNER_TEMP/fetched\" -type f -name xtask)",
                    "if [ \"$(printf '%s\\n' \"$found\" | grep -c .)\" != 1 ] \\",
                    "  || ! echo \"$SHA256  $found\" | sha256sum --check --strict --quiet; then",
                    "  echo \"::error title=ci-ok::the tool fetched from the run's artefacts is not the one plan built (its SHA-256 differs, or it is missing): nothing it says can be trusted\"",
                    "  exit 1",
                    "fi",
                    "install -m 0755 \"$found\" \"$RUNNER_TEMP/judge\"",
                ],
                env: &[("SHA256", "${{ needs.plan.outputs.sha256 }}")],
            },
            Held {
                name: "Read the rules of main",
                script: &[
                    "gh api \"repos/$GITHUB_REPOSITORY/rules/branches/main\" > \"$RUNNER_TEMP/rules.json\"",
                ],
                env: &[("GH_TOKEN", "${{ github.token }}")],
            },
            Held {
                name: "Hold the rules of main to what the repository expects",
                script: &["\"$RUNNER_TEMP/judge\" ci rules --rules \"$RUNNER_TEMP/rules.json\""],
                env: &[],
            },
        ],
    ),
    (
        "walk",
        &[Held {
            name: "Walk the model and the kernel from fresh seeds",
            script: &[
                "cargo run --locked --quiet --release --package replay -- --walk \"$((RUN * 100))-$((RUN * 100 + 99))\" --steps 60 --record \"$RUNNER_TEMP/walks\"",
            ],
            env: &[("RUN", "${{ github.run_number }}")],
        }],
    ),
    (
        "kept",
        &[
            Held {
                name: "Check the tool against the hash that plan took",
                script: &[
                    "found=$(find \"$RUNNER_TEMP/fetched\" -type f -name xtask)",
                    "if [ \"$(printf '%s\\n' \"$found\" | grep -c .)\" != 1 ] \\",
                    "  || ! echo \"$SHA256  $found\" | sha256sum --check --strict --quiet; then",
                    "  echo \"::error title=ci-ok::the tool fetched from the run's artefacts is not the one plan built (its SHA-256 differs, or it is missing): nothing it says can be trusted\"",
                    "  exit 1",
                    "fi",
                    "install -m 0755 \"$found\" \"$RUNNER_TEMP/judge\"",
                ],
                env: &[("SHA256", "${{ needs.plan.outputs.sha256 }}")],
            },
            Held {
                name: "Read the pins",
                script: &["\"$RUNNER_TEMP/judge\" ci pins | tee -a \"$GITHUB_OUTPUT\""],
                env: &[],
            },
            Held {
                name: "List the tests at the base",
                script: &[
                    "git checkout --quiet --detach \"$BASE\"",
                    "lists=\"$RUNNER_TEMP/lists/base\"",
                    "mkdir -p \"$lists/models\" \"$lists/sdk\"",
                    "git rev-parse HEAD > \"$lists/commit\"",
                    "env -u SNAPSHOTS cargo nextest list --workspace --profile verify --config-file tools/xtask/nextest.toml --user-config-file none --message-format json --locked --config 'env.SNAPSHOTS=\"\"' > \"$lists/nextest.json\"",
                    "for project in models/*/pyproject.toml sdk/*/pyproject.toml; do",
                    "  model=$(dirname \"$project\")",
                    "  (cd \"$model\" && env -u PYTEST_ADDOPTS -u PYTEST_PLUGINS UV_PROJECT_ENVIRONMENT=\"$RUNNER_TEMP/venv/${model//\\//-}\" HYPOTHESIS_STORAGE_DIRECTORY=\"$RUNNER_TEMP/hypothesis/${model//\\//-}\" PYTHONDONTWRITEBYTECODE=1 uv run --locked pytest -q -p no:cacheprovider -o junit_family=xunit1 --collect-only -c pyproject.toml --rootdir .) > \"$lists/$model.txt\"",
                    "done",
                ],
                env: &[("BASE", "${{ needs.plan.outputs.against }}")],
            },
            Held {
                name: "List the tests in the change",
                script: &[
                    "git checkout --quiet --detach \"$CHANGE\"",
                    "lists=\"$RUNNER_TEMP/lists/change\"",
                    "mkdir -p \"$lists/models\" \"$lists/sdk\"",
                    "git rev-parse HEAD > \"$lists/commit\"",
                    "env -u SNAPSHOTS cargo nextest list --workspace --profile verify --config-file tools/xtask/nextest.toml --user-config-file none --message-format json --locked --config 'env.SNAPSHOTS=\"\"' > \"$lists/nextest.json\"",
                    "for project in models/*/pyproject.toml sdk/*/pyproject.toml; do",
                    "  model=$(dirname \"$project\")",
                    "  (cd \"$model\" && env -u PYTEST_ADDOPTS -u PYTEST_PLUGINS UV_PROJECT_ENVIRONMENT=\"$RUNNER_TEMP/venv/${model//\\//-}\" HYPOTHESIS_STORAGE_DIRECTORY=\"$RUNNER_TEMP/hypothesis/${model//\\//-}\" PYTHONDONTWRITEBYTECODE=1 uv run --locked pytest -q -p no:cacheprovider -o junit_family=xunit1 --collect-only -c pyproject.toml --rootdir .) > \"$lists/$model.txt\"",
                    "done",
                ],
                env: &[("CHANGE", "${{ github.sha }}")],
            },
            Held {
                name: "Find each test that the base runs and the change does not",
                script: &[
                    "\"$RUNNER_TEMP/judge\" ci kept --base \"$RUNNER_TEMP/lists/base\" --change \"$RUNNER_TEMP/lists/change\" --against \"$BASE\" | tee \"$RUNNER_TEMP/lost\"",
                ],
                env: &[("BASE", "${{ needs.plan.outputs.against }}")],
            },
        ],
    ),
    (
        "ci-ok",
        &[
            Held {
                name: "The plan answered",
                script: &[
                    "if [ \"$PLAN\" != success ]; then",
                    "  echo \"::error title=ci-ok::the job plan ended ${PLAN:-with nothing}: with no plan nothing is known to be due, so nothing has passed\"",
                    "  echo \"## ci-ok: red. The job \\`plan\\` ended \\`${PLAN:-nothing}\\`: read its log.\" >> \"$GITHUB_STEP_SUMMARY\"",
                    "  exit 1",
                    "fi",
                ],
                env: &[("PLAN", "${{ needs.plan.result }}")],
            },
            Held {
                name: "Check the tool against the hash that plan took",
                script: &[
                    "found=$(find \"$RUNNER_TEMP/fetched\" -type f -name xtask)",
                    "if [ \"$(printf '%s\\n' \"$found\" | grep -c .)\" != 1 ] \\",
                    "  || ! echo \"$SHA256  $found\" | sha256sum --check --strict --quiet; then",
                    "  echo \"::error title=ci-ok::the tool fetched from the run's artefacts is not the one plan built (its SHA-256 differs, or it is missing): nothing it says can be trusted\"",
                    "  exit 1",
                    "fi",
                    "install -m 0755 \"$found\" \"$RUNNER_TEMP/judge\"",
                ],
                env: &[("SHA256", "${{ needs.plan.outputs.sha256 }}")],
            },
            Held {
                name: "Read this attempt's jobs",
                script: &[
                    "mkdir -p \"$RUNNER_TEMP/ci-ok\"",
                    "printf '%s\\n' \"$DUE\" > \"$RUNNER_TEMP/ci-ok/due.txt\"",
                    "gh api --paginate \\",
                    "  \"repos/$GITHUB_REPOSITORY/actions/runs/$GITHUB_RUN_ID/attempts/$GITHUB_RUN_ATTEMPT/jobs?per_page=100\" \\",
                    "  --jq '.jobs[] | {name, conclusion}' | jq --slurp '{jobs: .}' > \"$RUNNER_TEMP/ci-ok/jobs.json\"",
                ],
                env: &[
                    ("GH_TOKEN", "${{ github.token }}"),
                    ("DUE", "${{ needs.plan.outputs.due }}"),
                ],
            },
            Held {
                name: "Judge the run",
                script: &[
                    "status=0",
                    "\"$RUNNER_TEMP/judge\" ci verdict --due \"$DUE\" --jobs \"$RUNNER_TEMP/ci-ok/jobs.json\" \\",
                    "  > \"$RUNNER_TEMP/ci-ok/verdict.txt\" 2>&1 || status=$?",
                    "cat \"$RUNNER_TEMP/ci-ok/verdict.txt\"",
                    "if [ \"$status\" = 0 ]; then",
                    "  echo \"## ci-ok: green. Every job the run was due succeeded: ${DUE#due=}.\" >> \"$GITHUB_STEP_SUMMARY\"",
                    "else",
                    "  red=$(grep -o 'The job `[^`]*`' \"$RUNNER_TEMP/ci-ok/verdict.txt\" | tr -d '`' | cut -d' ' -f3 | sort -u | tr '\\n' ' ')",
                    "  echo \"::error title=ci-ok::not green: ${red:-the verdict could not be reached}. Each job's own summary says what to read.\"",
                    "  {",
                    "    echo \"## ci-ok: red\"",
                    "    echo \"Each line names a job the run was due that did not succeed, or one that ran and failed. Open that job: its summary says what to read.\"",
                    "    echo '```'",
                    "    cat \"$RUNNER_TEMP/ci-ok/verdict.txt\"",
                    "    echo '```'",
                    "  } >> \"$GITHUB_STEP_SUMMARY\"",
                    "fi",
                    "exit \"$status\"",
                ],
                env: &[("DUE", "${{ needs.plan.outputs.due }}")],
            },
        ],
    ),
];

/// For each job of [`REQUIRED`], the words by which a line names one of its
/// commands, or what one is given: a word that ends in `=` names an
/// assignment to that name.
pub const NAMES: [(&str, &[&[&str]]); 7] = [
    (
        "plan",
        &[&["ci", "plan"], &["cargo", "build"], &["sha256sum"]],
    ),
    (
        "verify",
        &[
            &["xtask", "doctor"],
            &[".github/hook-lines.sh"],
            &["ci", "shape"],
            &["zizmor"],
            &["strict="],
            &[".github/secrets-canary.sh"],
            &["betterleaks"],
            &["xtask", "verify"],
        ],
    ),
    ("advisories", &[&["cargo", "deny"], &["pnpm"]]),
    (
        "rules",
        &[
            &["found="],
            &["sha256sum"],
            &["$RUNNER_TEMP/judge"],
            &["$RUNNER_TEMP/rules.json"],
        ],
    ),
    ("walk", &[&["--walk"]]),
    (
        "kept",
        &[
            &["found="],
            &["sha256sum"],
            &["$RUNNER_TEMP/judge"],
            &["git", "checkout"],
            &["rev-parse"],
            &["nextest", "list"],
            &["--collect-only"],
        ],
    ),
    (
        "ci-ok",
        &[
            &["found="],
            &["sha256sum"],
            &["$RUNNER_TEMP/judge"],
            &["$RUNNER_TEMP/ci-ok/jobs.json"],
            &["status="],
        ],
    ),
];

/// The workflow's own `env:`, which every step reads.
pub const WORKFLOW_ENV: [(&str, &str); 2] =
    [("CARGO_TERM_COLOR", "never"), ("CARGO_INCREMENTAL", "0")];

/// The runner that each job of [`REQUIRED`] runs on.
pub const RUNNER: &str = "ubuntu-24.04";
