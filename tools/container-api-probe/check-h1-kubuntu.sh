#!/usr/bin/env bash
set -eu

script_dir="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")" && pwd)"
if [ -f "$script_dir/Cargo.toml" ] && [ -d "$script_dir/crates/nexus-core" ]; then
  repo_root="$script_dir"
else
  repo_root="$(cd -- "$script_dir/../.." && pwd)"
fi
cd "$repo_root"

cargo build --workspace
workspace="$(mktemp -d "${TMPDIR:-/tmp}/nexusops-h1-kubuntu.XXXXXX")"
printf 'temporary_workspace=%s\n' "$workspace"

run_inventory() {
  local engine="$1"
  local endpoint="$2"
  cargo run --quiet -p nexus -- engine add "$workspace" "$engine" "$endpoint"
  cargo run --quiet -p nexus -- engine select "$workspace" "$engine"
  local output
  output="$(cargo run --quiet -p nexus -- containers list "$workspace")"
  printf '%s\n' "$output" | awk 'NR == 1 {print; next} NR == 2 {next} {count++} END {print "container_count=" count+0}'
}

cargo run --quiet -p nexus -- workspace init "$workspace" "NexusOps H1 Kubuntu smoke"
run_inventory docker unix:///var/run/docker.sock
run_inventory kiri unix:///run/kiri/docker.sock
cargo run --quiet -p nexus -- engine list "$workspace"
