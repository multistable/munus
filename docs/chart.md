# The chart

`charts/munus` is a Helm chart that runs one munus server on Kubernetes in production mode: one space, a call let in by an issuer's token alone, its store on a volume of its own or on Postgres. A deployment's values name its cluster, registry, issuers, the doors' audience and Secrets; the chart names none. Its values are `charts/munus/values.yaml`, each with what it says, and `charts/munus/values.schema.json` refuses an unknown key and every value the server would refuse at its start, but a role that `charter.roles` names twice, and an `a2a.port` that is `listen.port`, which no schema tells and the server refuses at its start.

```sh
helm install munus charts/munus --namespace munus -f values.yaml
```

From the tree, the chart's version is `0.0.0`: the program's version has one home, the root `Cargo.toml`.

## The values

| Value | What it says |
|---|---|
| `image.repository`, `image.digest` | The image, `<registry>/<path>` and `sha256:<64 hex>`. Both are required, and no value takes a tag: a tag can be pushed over, a digest cannot. |
| `replicas` | `1`, the one value taken: the chart mounts the volume on one pod, and `Recreate` stops the old pod before the next starts. |
| `space`, `owner` | The one space served, and its owner, a principal an issuer's token names, `<prefix>:<sub>`. |
| `listen.port`, `listen.drain` | The port the server and its Service listen on, and the seconds a stopped server serves on with `/readyz` failing. |
| `a2a.publicUrl`, `.port`, `.callers`, `.root`, `.publicCards` | [A2A](a2a.md), on a port of its own: the address clients call, the port, the address `<role>/<key>` each principal acts as, the one whose card the host's root gives, and whether anyone reads a card. With no `publicUrl`, the default, none is served, no port is opened for it, and no caller, root or public card is taken. |
| `identity.issuers` | The issuers whose tokens let a call in, as [the settings](settings.md) read `identity.issuers`: at least one. |
| `doors.allow` | The addresses that are not public which a door's bell may reach. |
| `doors.token.audience` | The audience of [the doors' token](#the-doors-token), the pod's own, which each bell carries as `authorization: Bearer`. Required: a door that checks its caller refuses a bell without it. |
| `charter.limits` | The lines of §6.7 the owner sets through the settings, as [the settings](settings.md) read `charter.limits`: a line's name to its value in its form, as `"limit for a pair": "200/24h"`. The server makes each stand at every start, before it listens, as it does the roles, and refuses any other `rule` of them; a line left out keeps the value the store holds. None by default: each line at its default. |
| `charter.roles` | The roles the owner declares through the settings, as [the settings](settings.md) read `charter.roles`: each `name`, `match`, `lease`, `scope` and `eligible`. The server makes each stand at every start, before it listens, and refuses any other `rule` of them; a role left out stays as it stands. None by default. A space that parties share declares its roles in the charter before it listens. A change restarts the pod, which applies it. |
| `store.kind` | `directory`, the embedded store on the pod's volume, or `postgres`. |
| `store.volume.size`, `.storageClassName`, `.existingClaim` | The volume at `/data`: the store, or beside a store on Postgres its anchor. The chart's claim is kept when the release is uninstalled. |
| `store.postgres.url`, `.migrateUrl`, `.schema`, `.pool`, `.timeout` | A store on Postgres: its address, the database's own address for a migration where `url` goes through a pooler, and the store's settings. Both addresses are written into the ConfigMap, so the schema refuses a password in either: in its user's part, which the server reads up to the last `@` before the path, so an address holds one `@` there; as `password=` in its query in any case, or under a key written in percent-encoding, which the server decodes. |
| `store.postgres.ca.configMap`, `.key` | The CA bundle the database's certificate is verified against, from a ConfigMap. |
| `store.postgres.password.secret`, `.key` | The database user's password, from a Secret made beforehand: the one place a password is given. |
| `resources`, `nodeSelector`, `tolerations`, `podLabels`, `podAnnotations` | The pod's resources, its placement, and what is added to it. |
| `priorityClassName` | A PriorityClass made beforehand, as a cluster gives a store of one replica that nothing should preempt; none by default. |
| `networkPolicy.enabled`, `.namespaces` | A NetworkPolicy that admits calls from the namespaces it names alone, at least one where it is on; off by default. |
| `alerts.enabled`, `.labels` | [Two alerts](#the-alerts) on the server's metrics, as a PrometheusRule, and the labels added to it; off by default, with no label, and no value sets their bounds. |

The chart renders the settings into `munus.toml`, in a ConfigMap. The server's settings are mounted by `subPath`, which the kubelet never updates, and it reads them at its start alone: so its pod carries the settings' SHA-256 as `checksum/config`, and a changed setting replaces the pod. The doors' token and each Secret are mounted whole as files, never by `subPath`, so a rotated one reaches the files: the server reads the doors' token again at every bell, and the password at each new connection. The chart makes no Secret, and takes no token or password as a value.

## The alerts

With `alerts.enabled` on, the chart makes a PrometheusRule of [the two alerts](install.md#collect-its-metrics), under the release's name and labels. The rule is the Prometheus operator's kind, so the cluster must hold it, or the install fails; with the value off, the default, the chart renders none and installs on any cluster as before. The operator's Prometheus loads the rule where its `ruleSelector` matches the rule's labels and its `ruleNamespaceSelector` the release's namespace: that selector picks namespaces by their labels, and unset, its default, loads rules from the collector's own namespace alone, so a release in another namespace needs it set. Where it selects by a label of its own, commonly one naming its release, as `release: prometheus`, give that label in `alerts.labels`: each is added to the chart's own labels, and one the chart sets itself, as `app.kubernetes.io/name`, is refused, since the rule would keep the chart's value and the collector would load no rule. The rule judges only what the collector already gathers, so it must already scrape the server's page with the owner's credential, as [Collect its metrics](install.md#collect-its-metrics) says; the chart makes no ServiceMonitor or PodMonitor. The alerts' bounds are those of `munus doctor`, and no value moves them: other bounds are a rule of the operator's own.

## Reaching munus from outside the cluster

The chart makes a ClusterIP Service alone: it publishes no host and holds no certificate, so TLS ends at your gateway. A client outside the cluster reaches the gateway's host over `https://`. The client calls a server written `http://` only at an address of its own machine or of a private network, so a caller inside the cluster may call the Service over `http://`, as its address is private, and so may a port-forward's `http://127.0.0.1:<port>`.

## The doors' token

A bell carries the server's own token, which a door verifies to know that munus rang it. The chart makes a ServiceAccount for the pods, with no role, and projects its token for `doors.token.audience` into `/etc/munus/doors/token` of the server's pod, the file `doors.token` names; the migration's pod, which rings no door, holds none. The token's `iss` is the cluster's issuer, its `aud` the audience, and its `sub` `system:serviceaccount:<namespace>:<name>`; a door checks all three against the cluster's published keys. The Kubernetes API refuses it, since its audience is not the API's.

The ServiceAccount is named as every object of the release: the release's name, with `-munus` after it unless the name holds `munus` already, cut to 52 characters. So the release `munus` in the namespace `munus` rings as `system:serviceaccount:munus:munus`, and the release `deals` in the namespace `stores` as `system:serviceaccount:stores:deals-munus`. A door trusts that subject exactly: a release renamed, or moved to another namespace, rings as another sender, which the door's trust must name before the move.

The token lives an hour. The kubelet writes a new one when four fifths of its life have passed, into a new folder it links in place of the old in one rename, and the server reads the file again at every bell, so a rotated token needs no restart. No Secret holds it, and none is made beforehand.

## The store's volume

The volume is mounted at `/data`, and the server keeps its store in `/data/munus`, a folder it makes itself, owner-only. The kubelet gives the volume to the pod's group, `fsGroup` 65532, by making its root, and at its first mount every file on it, group-writable; the server refuses a data directory, or a file in it, that its group or others can reach. So the chart sets `fsGroupChangePolicy: OnRootMismatch`: the kubelet changes the volume once, when its root is not yet the group's, and leaves the server's folder as the server made it after that, `drwx--S---`, the group's bit inherited.

Where the kubelet does change the whole volume again, as after a restore that changed the root's owner, the server refuses to start, with `data_unusable` and a note that names the folder or the file. Its mend is `chmod -R go-rwx /data/munus`, as the volume's owner.

The chart makes a claim where none of its name stands: at a first install, and again under another release name, in another namespace or on a new cluster. A server with `store.kind` `directory` on a new volume makes a new, empty store and says it is ready. So leave `store.volume.existingClaim` empty at a first install, unless you made the claim beforehand. Once the release holds a store you would miss, set it to that claim's name: Helm keeps the claim that stands, the chart makes no other, and a pod whose claim is gone waits until you make one.

## A store on Postgres

The server keeps its store in `store.postgres.schema` of the database, and its anchor on the volume. A Job runs `munus migrate` with the same settings, under no Helm hook, so a controller that applies the release runs it alike; of the files they name it reads the password's alone, and mounts no doors' token. The server refuses a schema the program does not read until the Job is done, and restarts until it is.

Kubernetes refuses a Job's pod changed in place, and an upgrade it refuses leaves the release failed, as every upgrade after it. So the Job's name is a hash of its whole rendered pod: the image, the settings through their SHA-256, the resources, the placement, the labels, the account and every volume it mounts. An upgrade that changes any value the pod reads renames the Job, which runs the migration again, and one that changes none keeps it, and runs nothing. Kubernetes labels the Job's pod with the Job's name, which a label's 63 bytes hold: so the name's base, the release's, is cut to 44 characters, and `<base>-migrate-<hash>` fits 63 for every release name Helm admits.

A rollback across a migration cannot start. `munus migrate` never moves a store back, and a server refuses a schema newer than its program reads, so the release's earlier revision restarts until a newer program serves it. Nor can a rollback across a release that has marked the store with a later spelling, though no schema moved, as from `0.2.0` to `0.1.1`: the earlier program refuses the store, `store_ahead`. Roll forward: a release that mends the fault, on the same schema and spelling or newer ones. To go back to an earlier release instead, follow [the store's page](store.md#a-store-across-releases): the volume holds the anchor in `/data/munus` beside a store in a directory, so put back from a snapshot of it the store's files alone and keep the anchor that stands; beside a store on Postgres the volume holds the anchor alone, so keep the volume as it is.

## A stop

`SIGTERM` makes the server fail `/readyz` for `listen.drain` seconds while it serves on, answering at the signal every call it holds as it then stands: a wait what is seen, `not_ended` where nothing came, and a held A2A send its task. From then on it holds no new call: a wait, a held send or a stream that comes during the drain is refused `busy` with a `Retry-After` of what is left of it, before anything is recorded, and every other call is served. Then it accepts no more calls, and gives each other call in flight ten seconds to end. The pod's grace is `listen.drain` and 20 seconds: the drain, the ten, and ten more. No `preStop` hook waits: the drain is the server's own. A server whose store a restore put back beside it ends itself in the same drain at the first call or reaction that finds it, and exits `1`, so the kubelet starts it again, and the start records the restore. The deployment is replaced by `Recreate`, so the old server stops before the next starts on the volume.

The probes:

- a startup probe and a liveness probe on `/livez`, which answers while the process serves;
- readiness on `/readyz`, which answers while the store and the anchor do, waited for two seconds, above the server's own one second.

## The pod's security

The pod meets the `restricted` Pod Security profile:

- it runs as the image's user, 65532, never as root;
- its seccomp profile is `RuntimeDefault`;
- it drops every capability and cannot escalate;
- its root is read-only, with an `emptyDir` at `/tmp`;
- it mounts no token for the Kubernetes API: the server's pod only its account's, projected for the doors' audience, and the migration's pod none;
- it listens on `0.0.0.0`, every address of the pod, where the kubelet's probes reach it; the NetworkPolicy, where it is on, bounds who calls.

## How the chart is checked

The stage `chart` of `cargo xtask verify` runs when a change touches `charts/` or the server's settings:

- for each `charts/munus/ci/<name>-values.yaml`, `helm lint --strict` and `helm template`;
- the rendered manifests are held to each need above: the replica, `Recreate`, the grace, no `preStop`, the probes, a listen address they reach, the image by digest, the security, the store's folder below the volume's root, the claim kept by an uninstall, the doors' token projected for an audience and mounted whole by the server's pod and by no other, the pod running as the chart's ServiceAccount, and the PriorityClass the values name;
- `munus config check` runs on the `munus.toml` they render;
- each `charts/munus/ci/revisions/<name>.yaml`, one value a pod reads, is layered over each file of values and rendered again, as an upgrade: the migration's Job must be renamed where its pod changed, and where the settings changed, and the server's pod must change with the settings; a revision that changes nothing over any file of values is a finding;
- each file of values is rendered again released under two names of 53 characters, the longest Helm admits, one holding `munus` and one not: every name must fit what Kubernetes admits of its kind, 63 bytes for a Service's and a Job's and 253 for any other, and every label's value 63 bytes;
- each `charts/munus/ci/refused/<name>.yaml`, layered over `directory-values.yaml`, must be refused by the schema.

What no rendering shows is how a kubelet leaves a real volume. A local cluster shows it, as with kind:

1. Create a cluster on `127.0.0.1`.
2. Make a `local` PersistentVolume, which takes `fsGroup`, as a `hostPath` volume does not.
3. Push the image to a registry the node reaches, and name it by its digest.
4. Install the chart.

Then:

- the server comes ready, with `/data/munus` at `2700`, owned by 65532;
- `munus config check --config /etc/munus/munus.toml`, run in the pod, passes, reading the doors' token the kubelet projected;
- after a restart the folder is as the server made it;
- on Postgres, an upgrade that changes one value the migration's pod reads, as `resources`, succeeds, its Job renamed;
- on Postgres, a release named in 53 characters, the longest Helm admits, installs.
