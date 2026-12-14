# The chart

`charts/munus` is a Helm chart that runs one munus server on Kubernetes in production mode: one space, a call let in by an issuer's token alone, its store on a volume of its own or on Postgres. A deployment's values name its cluster, registry, issuers and Secrets; the chart names none. Its values are `charts/munus/values.yaml`, each with what it says, and `charts/munus/values.schema.json` refuses an unknown key and every value the server would refuse at its start.

```sh
helm install munus charts/munus --namespace munus -f values.yaml
```

From the tree, the chart's version is `0.0.0`: the program's version has one home, the root `Cargo.toml`.

## The values

| Value | What it says |
|---|---|
| `image.repository`, `image.digest` | The image, `<registry>/<path>` and `sha256:<64 hex>`. Both are required, and no value takes a tag: a tag can be pushed over, a digest cannot. |
| `replicas` | `1`, the one value taken: a second server waits on the anchor's lock, which one volume holds. |
| `space`, `owner` | The one space served, and its owner, a principal an issuer's token names, `<prefix>:<sub>`. |
| `listen.port`, `listen.drain` | The port the server and its Service listen on, and the seconds a stopped server serves on with `/readyz` failing. |
| `identity.issuers` | The issuers whose tokens let a call in, as [the settings](settings.md) read `identity.issuers`: at least one. |
| `doors.allow` | The addresses that are not public which a door's bell may reach. |
| `doors.token.secret`, `doors.token.key` | The Secret, made beforehand, whose key holds the token each bell carries as `authorization: Bearer`. Required: a door that checks its caller refuses a bell without it. |
| `store.kind` | `directory`, the embedded store on the pod's volume, or `postgres`. |
| `store.volume.size`, `.storageClassName`, `.existingClaim` | The volume at `/data`: the store, or beside a store on Postgres its anchor. The chart's claim is kept when the release is uninstalled. |
| `store.postgres.url`, `.migrateUrl`, `.schema`, `.pool`, `.timeout` | A store on Postgres: its address with no password, the database's own address for a migration where `url` goes through a pooler, and the store's settings. |
| `store.postgres.ca.configMap`, `.key` | The CA bundle the database's certificate is verified against, from a ConfigMap. |
| `store.postgres.password.secret`, `.key` | The database user's password, from a Secret made beforehand. |
| `resources`, `nodeSelector`, `tolerations`, `podLabels`, `podAnnotations` | The pod's resources, its placement, and what is added to it. |
| `networkPolicy.enabled`, `.namespaces` | A NetworkPolicy that admits calls from the namespaces it names alone; off by default. |

The chart renders the settings into `munus.toml`, in a ConfigMap. The pod carries the settings' SHA-256 as `checksum/config`, so a changed setting replaces the pod, since the server reads its settings at its start alone. A Secret is mounted whole as files, never by `subPath`, so a rotated one reaches the files: the server reads the doors' token again at every bell, and the password at each new connection. The chart makes no Secret, and takes no token or password as a value.

## The store's volume

The volume is mounted at `/data`, and the server keeps its store in `/data/munus`, a folder it makes itself, owner-only. The kubelet gives the volume to the pod's group, `fsGroup` 65532, by making its root, and at its first mount every file on it, group-writable; the server refuses a data directory, or a file in it, that its group or others can reach. So the chart sets `fsGroupChangePolicy: OnRootMismatch`: the kubelet changes the volume once, when its root is not yet the group's, and leaves the server's folder as the server made it after that, `drwx--S---`, the group's bit inherited.

Where the kubelet does change the whole volume again, as after a restore that changed the root's owner, the server refuses to start, with `data_unusable` and a note that names the folder or the file. Its mend is `chmod -R go-rwx /data/munus`, as the volume's owner.

## A store on Postgres

The server keeps its store in `store.postgres.schema` of the database, and its anchor on the volume. A Job runs `munus migrate` with the same settings, under no Helm hook, so a controller that applies the release runs it alike. Its name changes with the image and the settings, so a change to either runs it again, and no Job is changed in place. The server refuses a schema the program does not read until the Job is done, and restarts until it is.

## A stop

`SIGTERM` makes the server fail `/readyz` for `listen.drain` seconds while it serves on, then accept no more calls and give each in flight ten seconds to end. The pod's grace is `listen.drain` and 20 seconds: the drain, the ten, and ten more. No `preStop` hook waits: the drain is the server's own. The deployment is replaced by `Recreate`, so the old server stops before the next starts on the volume.

The probes:

- a startup probe and a liveness probe on `/livez`, which answers while the process serves;
- readiness on `/readyz`, which answers while the store and the anchor do, waited for two seconds, above the server's own one second.

## The pod's security

The pod meets the `restricted` Pod Security profile:

- it runs as the image's user, 65532, never as root;
- its seccomp profile is `RuntimeDefault`;
- it drops every capability and cannot escalate;
- its root is read-only, with an `emptyDir` at `/tmp`;
- it mounts no service account token.

## How the chart is checked

The stage `chart` of `cargo xtask verify` runs when a change touches `charts/` or the server's settings:

- for each `charts/munus/ci/<name>-values.yaml`, `helm lint --strict` and `helm template`;
- the rendered manifests are held to each need above: the replica, `Recreate`, the grace, no `preStop`, the probes, the image by digest, the security, the store's folder below the volume's root, and the doors' token as a file of a Secret mounted whole;
- `munus config check` runs on the `munus.toml` they render;
- each `charts/munus/ci/refused/<name>.yaml`, layered over `directory-values.yaml`, must be refused by the schema.

What no rendering shows is how a kubelet leaves a real volume. A local cluster shows it, as with kind:

1. Create a cluster on `127.0.0.1`.
2. Make a `local` PersistentVolume, which takes `fsGroup`, as a `hostPath` volume does not.
3. Make the doors' token Secret.
4. Push the image to a registry the node reaches, and name it by its digest.
5. Install the chart.

Then:

- the server comes ready, with `/data/munus` at `2700`, owned by 65532;
- `munus config check --config /etc/munus/munus.toml`, run in the pod, passes, reading the doors' token from its Secret;
- after a restart the folder is as the server made it.
