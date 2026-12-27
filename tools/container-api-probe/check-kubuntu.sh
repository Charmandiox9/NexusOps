#!/usr/bin/env bash
set -u

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
manifest="$script_dir/Cargo.toml"
probe() {
  local label="$1"
  local endpoint="$2"
  cargo run --quiet --manifest-path "$manifest" -- "$label" "$endpoint"
}

compare_context() {
  local context="$1"
  local endpoint="$2"
  local probe_json cli_ids
  probe_json="$(probe "$context" "$endpoint")" || {
    printf '%s\n' "$probe_json"
    return 1
  }
  cli_ids="$(docker --context "$context" container ls -a -q --no-trunc)" || return 1

  PROBE_JSON="$probe_json" CLI_IDS="$cli_ids" python3 - "$context" <<'PY'
import json, os, sys
context = sys.argv[1]
probe = json.loads(os.environ["PROBE_JSON"])
cli_ids = sorted(x for x in os.environ["CLI_IDS"].splitlines() if x)
rust_ids = sorted(probe.get("container_ids", []))
print(json.dumps({
    "context": context,
    "endpoint": probe.get("endpoint"),
    "client_api_version": probe.get("client_api_version"),
    "server_version": probe.get("server_version"),
    "server_api_version": probe.get("server_api_version"),
    "container_count_bollard": len(rust_ids),
    "container_count_cli": len(cli_ids),
    "ids_match": rust_ids == cli_ids,
}, ensure_ascii=False))
if rust_ids != cli_ids:
    sys.exit(1)
PY
}

cargo build --quiet --manifest-path "$manifest" || exit $?
default_host="$(docker context inspect default --format '{{.Endpoints.docker.Host}}')" || exit $?
kiri_host="$(docker context inspect kiri --format '{{.Endpoints.docker.Host}}')" || exit $?
printf 'default endpoint: %s\nkiri endpoint: %s\n' "$default_host" "$kiri_host"
if [ "$default_host" != "unix:///var/run/docker.sock" ] || [ "$kiri_host" != "unix:///run/kiri/docker.sock" ]; then
  echo "Context endpoints differ from the previously observed local sockets. Inspect and update the probe invocation before testing." >&2
  exit 2
fi
compare_context default unix:///var/run/docker.sock || exit $?
compare_context kiri unix:///run/kiri/docker.sock
