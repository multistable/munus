// SPDX-License-Identifier: Apache-2.0
//! The script that copies CI's images, `.github/ci-images.sh`, run by bash
//! with a fake `skopeo` first on its `PATH`, which writes each call it is
//! given as a line and answers from the copies that its folder says the
//! registry holds: a run that finds every copy logs in nowhere; an absent
//! copy is copied whole after one login and read back; a copy that reads
//! only with the login, a copy that does not read at all, and an upstream
//! that refuses each fail the run with their move, the other rows done.

use std::fs::{self, Permissions};
use std::io;
use std::os::unix::fs::PermissionsExt as _;
use std::path::{Path, PathBuf};
use std::process::{Command, Output};

/// `skopeo` as the script calls it: each call a line of `calls`; a
/// `docker://` reference that holds both a tag and a digest refused, in
/// skopeo's own words and exit, as skopeo 1.13.3 and its library,
/// containers/image, refuse one; a login's
/// password, read from its input, in `password`, and its file written; each
/// copy made a line `<copy>@<digest>` of `made`; a read with no login
/// answered from `present` and, unless `FAKE_PRIVATE` is set, `made`; one
/// with the login from both. `FAKE_REFUSED` names an upstream, by its name
/// at its digest, whose pull is refused, `FAKE_LOST` one whose copy is said
/// made but is not.
const SKOPEO: &str = r#"#!/bin/bash
set -eu
printf '%s\n' "$*" >> "$FAKE_DIR/calls"
for one in "$@"; do
  name=${one#docker://}
  path=${name%%@*}
  if [ "$name" != "$one" ] && [ "$path" != "$name" ] && [[ "${path##*/}" == *:* ]]; then
    which=source
    if [ "$one" = "${*: -1}" ]; then which=destination; fi
    if [ "$1" = copy ]; then
      said="Invalid $which name $one"
    else
      said="Error parsing image name \\\"$one\\\""
    fi
    echo "time=\"x\" level=fatal msg=\"$said: Docker references with both a tag and digest are currently not supported\"" >&2
    exit 1
  fi
done
last=""
before=""
for one in "$@"; do before=$last; last=$one; done
case "$1" in
  login)
    cat > "$FAKE_DIR/password"
    while [ "$#" -gt 0 ]; do
      if [ "$1" = "--authfile" ]; then printf '{}' > "$2"; fi
      shift
    done
    ;;
  copy)
    if [ "$before" = "docker://${FAKE_REFUSED:-}" ]; then
      echo "time=x level=info msg=\"Getting image source signatures\"" >&2
      echo "time=x level=fatal msg=\"initializing source $before: toomanyrequests: Rate exceeded\"" >&2
      exit 1
    fi
    if [ "$before" != "docker://${FAKE_LOST:-}" ]; then
      to=${last#docker://}
      printf '%s@%s\n' "${to%:*}" "${before##*@}" >> "$FAKE_DIR/made"
    fi
    ;;
  inspect)
    wanted=${last#docker://}
    case " $* " in
      *" --no-creds "*)
        grep -qxF "$wanted" "$FAKE_DIR/present" \
          || { [ -z "${FAKE_PRIVATE:-}" ] && grep -qxF "$wanted" "$FAKE_DIR/made"; } ;;
      *) grep -qxF "$wanted" "$FAKE_DIR/present" "$FAKE_DIR/made" ;;
    esac
    ;;
esac
"#;

/// The token the run is given.
const TOKEN: &str = "the-run-s-token";

/// A list of two images, neither of which the registry holds a copy of.
const TWO: &str = "# Two images.\n\nregistry.invalid/library/one:1@sha256:1111111111111111111111111111111111111111111111111111111111111111 ghcr.io/multistable/munus-ci/library/one\nregistry.invalid/library/two:2@sha256:2222222222222222222222222222222222222222222222222222222222222222 ghcr.io/multistable/munus-ci/library/two\n";

/// The first image of [`TWO`], and its copy at its digest.
const ONE: (&str, &str) = (
    "registry.invalid/library/one:1@sha256:1111111111111111111111111111111111111111111111111111111111111111",
    "ghcr.io/multistable/munus-ci/library/one@sha256:1111111111111111111111111111111111111111111111111111111111111111",
);

/// The second image of [`TWO`], and its copy at its digest.
const SECOND: (&str, &str) = (
    "registry.invalid/library/two:2@sha256:2222222222222222222222222222222222222222222222222222222222222222",
    "ghcr.io/multistable/munus-ci/library/two@sha256:2222222222222222222222222222222222222222222222222222222222222222",
);

/// One run of the script over a list, as the fake registry saw it.
struct Run {
    output: Output,
    calls: Vec<String>,
    password: Option<String>,
    temp: PathBuf,
}

/// The folder of the test `name`, empty, holding the fake `skopeo` under
/// `bin/`, `present` with `present`'s lines, an empty `made` and `temp/`.
fn folder(name: &str, present: &[String]) -> io::Result<PathBuf> {
    let own = Path::new(env!("CARGO_TARGET_TMPDIR")).join(format!("ci-images-{name}"));
    let _ = fs::remove_dir_all(&own);
    fs::create_dir_all(own.join("bin"))?;
    fs::create_dir_all(own.join("temp"))?;
    let skopeo = own.join("bin").join("skopeo");
    fs::write(&skopeo, SKOPEO)?;
    fs::set_permissions(&skopeo, Permissions::from_mode(0o755))?;
    let mut lines = present.join("\n");
    lines.push('\n');
    fs::write(own.join("present"), lines)?;
    fs::write(own.join("made"), "")?;
    Ok(own)
}

/// The script run over the list `list` in `own`, with `fake` set beside the
/// run's own variables.
fn run(own: &Path, list: &Path, fake: &[(&str, &str)]) -> io::Result<Run> {
    let script = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/ci-images.sh");
    let temp = own.join("temp");
    let output = Command::new("bash")
        .arg(&script)
        .arg(list)
        .env_clear()
        .env(
            "PATH",
            format!("{}:/usr/bin:/bin", own.join("bin").display()),
        )
        .env("FAKE_DIR", own)
        .env("RUNNER_TEMP", &temp)
        .env("TOKEN", TOKEN)
        .env("ACTOR", "the-actor")
        .envs(fake.iter().copied())
        .output()?;
    let calls = fs::read_to_string(own.join("calls")).unwrap_or_default();
    Ok(Run {
        output,
        calls: calls.lines().map(str::to_owned).collect(),
        password: fs::read_to_string(own.join("password")).ok(),
        temp,
    })
}

/// The script run over [`TWO`], written in `own`.
fn over_two(own: &Path, fake: &[(&str, &str)]) -> io::Result<Run> {
    let list = own.join("list.txt");
    fs::write(&list, TWO)?;
    run(own, &list, fake)
}

/// What the run wrote to its error output.
fn said(run: &Run) -> String {
    String::from_utf8_lossy(&run.output.stderr).into_owned()
}

/// The file the run's login is written to.
fn auth(run: &Run) -> PathBuf {
    run.temp.join("ci-images-auth.json")
}

/// The run's one login, to GitHub's registry, its token on its input.
fn login(run: &Run) -> String {
    let auth = auth(run);
    let auth = auth.display();
    format!("login --authfile {auth} ghcr.io --username the-actor --password-stdin")
}

/// Returns the upstream of the row `from`, `name:tag@digest`, as skopeo is
/// given it: its name at its digest, the tag taken off.
fn upstream(from: &str) -> String {
    let (tagged, digest) = from.split_once('@').unwrap_or_default();
    let name = tagged.rsplit_once(':').map_or(tagged, |(name, _)| name);
    format!("{name}@{digest}")
}

/// The calls of one row whose copy is absent, then copied, the login aside:
/// the read with no login, the copy from the upstream's name at its digest,
/// and the read with the login.
fn copied(run: &Run, (from, copy): (&str, &str)) -> Vec<String> {
    let auth = auth(run);
    let auth = auth.display();
    let (repository, digest) = copy.split_once('@').unwrap_or_default();
    let tag = from
        .split_once('@')
        .unwrap_or_default()
        .0
        .rsplit(':')
        .next()
        .unwrap_or_default();
    vec![
        format!("inspect --raw --no-creds docker://{copy}"),
        format!(
            "copy --all --preserve-digests --authfile {auth} docker://{} docker://{repository}:{tag}",
            upstream(from)
        ),
        format!("inspect --raw --authfile {auth} docker://{repository}@{digest}"),
    ]
}

/// A run over the committed list, where the registry holds every copy, reads
/// each with no login and does nothing else: the token is never read.
///
/// Scenario: `.github/ci-images.txt` as committed, and a registry that holds
/// the copy of each of its rows at its digest.
///
/// Expected behavior:
/// - the run exits 0;
/// - its calls are, in the list's order, one read of each copy at its digest
///   with `--no-creds`, and no other: no login, no copy;
/// - no password was given.
#[test]
fn where_every_copy_reads_with_no_login_the_run_logs_in_nowhere() {
    let list = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../.github/ci-images.txt");
    let text = fs::read_to_string(&list).unwrap();
    let copies: Vec<String> = text
        .lines()
        .filter(|line| !line.is_empty() && !line.starts_with('#'))
        .map(|line| {
            let (from, copy) = line.split_once(' ').unwrap();
            format!("{copy}@{}", from.split_once('@').unwrap().1)
        })
        .collect();
    let own = folder("present", &copies).unwrap();

    let run = run(&own, &list, &[]).unwrap();

    assert_eq!(run.output.status.code(), Some(0), "{}", said(&run));
    let reads: Vec<String> = (copies.iter())
        .map(|copy| format!("inspect --raw --no-creds docker://{copy}"))
        .collect();
    assert_eq!(run.calls, reads);
    assert_eq!(run.password, None);
}

/// Each absent copy is copied with every platform and its digest, after one
/// login whose token is given on its input, and read back with the login and
/// then with none; the login's file is gone at the end.
///
/// Scenario: a list of two images, of neither of which the registry holds a
/// copy; the copies once made read with no login.
///
/// Expected behavior:
/// - the run exits 0;
/// - its calls are, for each row in order, the read with no login, the
///   login before the first copy alone, `copy --all --preserve-digests` to
///   the copy at the upstream's tag, and the read of the copy at its digest
///   with the login; then each copy read again with no login;
/// - the token was given on the login's input, and is in no call;
/// - nothing is left under `RUNNER_TEMP`.
#[test]
fn each_absent_copy_is_copied_whole_after_one_login_and_read_back() {
    let own = folder("absent", &[]).unwrap();

    let run = over_two(&own, &[]).unwrap();

    assert_eq!(run.output.status.code(), Some(0), "{}", said(&run));
    let mut calls = copied(&run, ONE);
    calls.insert(1, login(&run));
    calls.extend(copied(&run, SECOND));
    calls.push(format!("inspect --raw --no-creds docker://{}", ONE.1));
    calls.push(format!("inspect --raw --no-creds docker://{}", SECOND.1));
    assert_eq!(run.calls, calls);
    assert_eq!(run.password.as_deref(), Some(TOKEN));
    assert!(run.calls.iter().all(|call| !call.contains(TOKEN)));
    assert_eq!(fs::read_dir(&run.temp).unwrap().count(), 0);
}

/// A copy that reads with the login and not without it fails the run, which
/// names the package and the page where an owner makes it public.
///
/// Scenario: the list of two, neither copy held; the copies once made read
/// only with a login.
///
/// Expected behavior:
/// - the run exits 1, after both rows are copied;
/// - its error output says of each copy that it reads only with a login, and
///   names `github.com/orgs/multistable/packages`, the package
///   `munus-ci/library/one` and the button `Change visibility`.
#[test]
fn a_copy_that_reads_only_with_a_login_fails_the_run_naming_its_page() {
    let own = folder("private", &[]).unwrap();

    let run = over_two(&own, &[("FAKE_PRIVATE", "1")]).unwrap();

    let said = said(&run);
    assert_eq!(run.output.status.code(), Some(1), "{said}");
    assert!(run.calls.iter().any(|call| call.ends_with("library/two:2")));
    for package in ["munus-ci/library/one", "munus-ci/library/two"] {
        assert!(
            said.contains(&format!("github.com/orgs/multistable/packages → `{package}` → Package settings → Danger Zone → Change visibility → Public")),
            "{said}"
        );
    }
    assert!(
        said.contains("reads only with a login: its package is private"),
        "{said}"
    );
}

/// An upstream that refuses the pull fails the run once the other rows are
/// done, naming it with skopeo's last line and the move, and is not asked
/// again; a copy said made that does not read with the login fails it too.
///
/// Scenario: the list of two, neither copy held; the first upstream refuses
/// the pull; then the second's copy is said made but is not.
///
/// Expected behavior:
/// - the first run exits 1, the second row copied and read back, the first
///   asked to copy once; its error output names the first upstream, holds
///   skopeo's last line, ``toomanyrequests: Rate exceeded``, and
///   ``Re-run this job (Re-run failed jobs) once the registry answers``;
/// - the second exits 1, and says that the second copy does not read with
///   the job's login.
#[test]
fn a_refused_upstream_or_a_lost_copy_fails_the_run_after_the_other_rows() {
    let refused = folder("refused", &[]).unwrap();
    let lost = folder("lost", &[]).unwrap();

    let first = over_two(&refused, &[("FAKE_REFUSED", &upstream(ONE.0))]).unwrap();
    let second = over_two(&lost, &[("FAKE_LOST", &upstream(SECOND.0))]).unwrap();

    let said_first = said(&first);
    assert_eq!(first.output.status.code(), Some(1), "{said_first}");
    let copies: Vec<&String> = (first.calls.iter())
        .filter(|call| call.starts_with("copy "))
        .collect();
    assert_eq!(copies.len(), 2, "{:?}", first.calls);
    assert!(
        (first.calls.iter())
            .any(|call| call == &format!("inspect --raw --no-creds docker://{}", SECOND.1))
    );
    assert!(
        said_first.contains(&format!("`{}`", upstream(ONE.0))),
        "{said_first}"
    );
    assert!(
        said_first.contains("toomanyrequests: Rate exceeded"),
        "{said_first}"
    );
    assert!(
        said_first.contains("Re-run this job once (Re-run failed jobs): where it fails the same way again, the row or this script is at fault, and a pull request mends it."),
        "{said_first}"
    );
    let said_second = said(&second);
    assert_eq!(second.output.status.code(), Some(1), "{said_second}");
    assert!(
        said_second.contains(&format!(
            "`{}` does not read with the job's login",
            SECOND.1
        )),
        "{said_second}"
    );
}
