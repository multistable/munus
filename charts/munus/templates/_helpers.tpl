{{- /*
SPDX-License-Identifier: Apache-2.0
*/ -}}

{{- /* The name of every object: the release's, with `munus` after it unless
it holds it already, held to 52 characters, within a Kubernetes name of 63
with a short suffix. A name with a longer suffix cuts this one further, as
the migration's Job does. */ -}}
{{- define "munus.fullname" -}}
{{- if contains .Chart.Name .Release.Name -}}
{{- .Release.Name | trunc 52 | trimSuffix "-" -}}
{{- else -}}
{{- printf "%s-%s" .Release.Name .Chart.Name | trunc 52 | trimSuffix "-" -}}
{{- end -}}
{{- end -}}

{{- define "munus.selector" -}}
app.kubernetes.io/name: {{ .Chart.Name }}
app.kubernetes.io/instance: {{ .Release.Name }}
{{- end -}}

{{- define "munus.labels" -}}
{{ include "munus.selector" . }}
app.kubernetes.io/version: {{ .Chart.AppVersion | quote }}
app.kubernetes.io/managed-by: {{ .Release.Service }}
helm.sh/chart: {{ printf "%s-%s" .Chart.Name .Chart.Version | replace "+" "_" }}
{{- end -}}

{{- /* The image, by its digest alone. */ -}}
{{- define "munus.image" -}}
{{- printf "%s@%s" .Values.image.repository .Values.image.digest -}}
{{- end -}}

{{- /* Where the pod reads its settings, and where the store's volume is
mounted; the server keeps its store in a folder of that volume it makes
itself, so that the folder's mode is the server's, not the volume's. */ -}}
{{- define "munus.config" -}}/etc/munus/munus.toml{{- end -}}
{{- define "munus.volume" -}}/data{{- end -}}
{{- define "munus.data" -}}/data/munus{{- end -}}
{{- define "munus.ca" -}}/etc/munus/ca{{- end -}}
{{- define "munus.password" -}}/etc/munus/password{{- end -}}
{{- define "munus.doors" -}}/etc/munus/doors{{- end -}}

{{- /* The ServiceAccount the pods run as, the chart's own: a door knows the
bell's sender by its name, under the cluster's issuer. */ -}}
{{- define "munus.account" -}}
{{- include "munus.fullname" . -}}
{{- end -}}

{{- /* The claim of the store's volume: one made beforehand, or the chart's. */ -}}
{{- define "munus.claim" -}}
{{- .Values.store.volume.existingClaim | default (include "munus.fullname" .) -}}
{{- end -}}

{{- /* The settings, `munus.toml`, as `munus serve` reads them: production's
alone, every text written as JSON writes it, which TOML reads alike. */ -}}
{{- define "munus.settings" -}}
mode = "production"
space = {{ .Values.space | toJson }}
owner = {{ .Values.owner | toJson }}

[listen]
address = "0.0.0.0"
port = {{ .Values.listen.port | int }}
drain = {{ .Values.listen.drain | int }}
{{- with .Values.a2a }}
{{- if .publicUrl }}

[a2a]
public_url = {{ .publicUrl | toJson }}
port = {{ .port | int }}
public_cards = {{ .publicCards }}
{{- with .root }}
root = {{ . | toJson }}
{{- end }}
{{- with .callers }}

[a2a.callers]
{{- range $principal, $seat := . }}
{{ $principal | toJson }} = {{ $seat | toJson }}
{{- end }}
{{- end }}
{{- end }}
{{- end }}

[store]
kind = {{ .Values.store.kind | toJson }}
data = {{ include "munus.data" . | toJson }}
{{- if eq .Values.store.kind "postgres" }}
{{- with .Values.store.postgres }}
url = {{ .url | toJson }}
{{- with .migrateUrl }}
migrate_url = {{ . | toJson }}
{{- end }}
schema = {{ .schema | toJson }}
pool = {{ .pool | int }}
timeout = {{ .timeout | int }}
{{- if .ca.configMap }}
ca = {{ printf "%s/%s" (include "munus.ca" $) .ca.key | toJson }}
{{- end }}
{{- if .password.secret }}
password_file = {{ printf "%s/%s" (include "munus.password" $) .password.key | toJson }}
{{- end }}
{{- end }}
{{- end }}

[identity]
kind = "oidc"
{{- range .Values.identity.issuers }}

[[identity.issuers]]
issuer = {{ .issuer | toJson }}
jwks = {{ .jwks | toJson }}
audience = {{ .audience | toJson }}
prefix = {{ .prefix | toJson }}
{{- with .org }}
org = {{ . | toJson }}
{{- end }}
{{- end }}

[doors]
allow = {{ .Values.doors.allow | toJson }}
token = {{ printf "%s/token" (include "munus.doors" .) | toJson }}
{{- range .Values.charter.roles }}

[[charter.roles]]
name = {{ .name | toJson }}
match = {{ .match | toJson }}
lease = {{ .lease | toJson }}
scope = {{ .scope | toJson }}
eligible = {{ .eligible | toJson }}
{{- end }}
{{- with .Values.charter.limits }}

[charter.limits]
{{- range $line, $value := . }}
{{ $line | toJson }} = {{ $value | toJson }}
{{- end }}
{{- end }}
{{ end -}}

{{- /* What the server's pod and the migration's both mount: the settings,
`/tmp`, and, on Postgres, the CA and the password; each Secret whole, never
by `subPath`, so that the kubelet's update of a rotated one reaches the file
the server reads. The doors' token is the server's alone (`munus.doorMount`):
`munus migrate` rings no door, and holds readable only the password's file. */ -}}
{{- define "munus.mounts" -}}
- name: settings
  mountPath: /etc/munus/munus.toml
  subPath: munus.toml
  readOnly: true
- name: tmp
  mountPath: /tmp
{{- if eq .Values.store.kind "postgres" }}
{{- if .Values.store.postgres.ca.configMap }}
- name: ca
  mountPath: {{ include "munus.ca" . }}
  readOnly: true
{{- end }}
{{- if .Values.store.postgres.password.secret }}
- name: password
  mountPath: {{ include "munus.password" . }}
  readOnly: true
{{- end }}
{{- end }}
{{- end -}}

{{- define "munus.volumes" -}}
- name: settings
  configMap:
    name: {{ include "munus.fullname" . }}
- name: tmp
  emptyDir:
    sizeLimit: 64Mi
{{- if eq .Values.store.kind "postgres" }}
{{- with .Values.store.postgres.ca }}
{{- if .configMap }}
- name: ca
  configMap:
    name: {{ .configMap }}
    items:
      - key: {{ .key }}
        path: {{ .key }}
{{- end }}
{{- end }}
{{- with .Values.store.postgres.password }}
{{- if .secret }}
- name: password
  secret:
    secretName: {{ .secret }}
    defaultMode: 0440
    items:
      - key: {{ .key }}
        path: {{ .key }}
{{- end }}
{{- end }}
{{- end }}
{{- end -}}

{{- /* The doors' token, the server's pod's alone: its own token for the
doors' audience, which the Kubernetes API refuses, mounted whole, so that
the kubelet's rotation reaches the file. The kubelet writes a new one when
four fifths of its hour have passed, into a new folder it links in place of
the old. */ -}}
{{- define "munus.doorMount" -}}
- name: door-token
  mountPath: {{ include "munus.doors" . }}
  readOnly: true
{{- end -}}

{{- define "munus.doorVolume" -}}
- name: door-token
  projected:
    sources:
      - serviceAccountToken:
          audience: {{ .Values.doors.token.audience | toJson }}
          expirationSeconds: 3600
          path: token
{{- end -}}

{{- /* Who the pod runs as, and before what it is preempted: the chart's
ServiceAccount, whose token is mounted only where the doors' volume projects
it, and the PriorityClass named. */ -}}
{{- define "munus.podAccount" -}}
serviceAccountName: {{ include "munus.account" . }}
automountServiceAccountToken: false
{{- with .Values.priorityClassName }}
priorityClassName: {{ . }}
{{- end }}
{{- end -}}

{{- /* The pod's security, the `restricted` profile's: the image's user
65532, owning the store's volume through `fsGroup`. */ -}}
{{- define "munus.podSecurity" -}}
runAsNonRoot: true
runAsUser: 65532
runAsGroup: 65532
fsGroup: 65532
{{- /* The kubelet gives the volume to the group at its first mount and
leaves it as it is after: at every mount, `Always` would make each folder
on it group-writable, the store's among them, which the server refuses. */}}
fsGroupChangePolicy: OnRootMismatch
seccompProfile:
  type: RuntimeDefault
{{- end -}}

{{- define "munus.containerSecurity" -}}
allowPrivilegeEscalation: false
readOnlyRootFilesystem: true
capabilities:
  drop:
    - ALL
{{- end -}}
