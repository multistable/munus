#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Copies each image of the list given, `.github/ci-images.txt`, whose copy
# does not read at its digest with no login, then reads each copy it made
# back by its digest: with the job's login, then with none. The job `copy` of
# `.github/workflows/ci-images.yml` runs it, with the run's token in `TOKEN`,
# its actor in `ACTOR`, and the runner's `RUNNER_TEMP` for the login's file.
# Each copy is its upstream's image, unmodified, at the digest its row names
# (the list's header says more). skopeo takes no reference that holds both a
# tag and a digest, so it reads the upstream by its name at the digest, and
# writes the copy at the tag; every read of a copy is by its digest alone.
#
# The token is read only where an anonymous read has missed: a run that finds
# every copy logs in nowhere. A copy keeps every platform and the digest, or
# fails (`skopeo copy --all --preserve-digests`). A row whose copy fails, an
# upstream that refused the pull among them, is said, the other rows go on,
# and the run fails at the end with its move: re-run the job once, and where
# the same failure comes again, the row or this script is at fault, and a
# pull request mends it. A copy that reads with the login and not without it
# is a private package, which an owner of the organisation makes public once,
# on the page the words name.

set -euo pipefail

list=$1
authfile="$RUNNER_TEMP/ci-images-auth.json"
logged_in=""
made=""
failed=0
again="Re-run this job once (Re-run failed jobs): where it fails the same way again, the row or this script is at fault, and a pull request mends it."

while read -r from copy <&3; do
  case "$from" in "" | "#"*) continue ;; esac
  digest=${from##*@}
  tagged=${from%@*}
  tag=${tagged##*:}
  upstream="${tagged%:*}@$digest"
  if skopeo inspect --raw --no-creds "docker://$copy@$digest" > /dev/null 2>&1; then
    echo "The copy \`$copy@$digest\` reads with no login: there is nothing to copy."
    continue
  fi
  if [ -z "$logged_in" ]; then
    printf '%s' "$TOKEN" | skopeo login --authfile "$authfile" ghcr.io --username "$ACTOR" --password-stdin
    logged_in=yes
  fi
  if ! said=$(skopeo copy --all --preserve-digests --authfile "$authfile" "docker://$upstream" "docker://$copy:$tag" 2>&1); then
    echo "skopeo did not copy \`$upstream\` to \`$copy:$tag\`, and printed: $(printf '%s\n' "$said" | tail -n 1). $again" >&2
    failed=1
    continue
  fi
  if ! skopeo inspect --raw --authfile "$authfile" "docker://$copy@$digest" > /dev/null 2>&1; then
    echo "skopeo copied \`$upstream\`, but \`$copy@$digest\` does not read with the job's login: the copy failed. $again" >&2
    failed=1
    continue
  fi
  echo "Copied \`$upstream\` to \`$copy:$tag\`."
  made="$made $copy@$digest"
done 3< "$list"

rm -f "$authfile"
for one in $made; do
  if ! skopeo inspect --raw --no-creds "docker://$one" > /dev/null 2>&1; then
    copy=${one%@*}
    owner=${copy#ghcr.io/}
    package=${owner#*/}
    owner=${owner%%/*}
    echo "The copy \`$copy\` is in the registry but reads only with a login: its package is private. An owner of the organisation makes it public once: github.com/orgs/$owner/packages → \`$package\` → Package settings → Danger Zone → Change visibility → Public, type the name, confirm; then re-run this job." >&2
    failed=1
  fi
done
exit "$failed"
