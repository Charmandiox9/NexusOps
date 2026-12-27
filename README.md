# NexusOps

**NexusOps** is a local-first DevOps workspace tool with a Rust core. Its first working milestone connects to the Docker Engine API exposed by Docker Desktop, Docker Engine and Kiri. It provides container inventory, Compose grouping, inspection, bounded logs and confirmed lifecycle actions.

The repository is an early CLI MVP. It does not yet include a desktop UI, daemon, secret vault or workflow engine.

## Current state

| Area | Status |
| --- | --- |
| Rust workspace and local workspace configuration | Implemented |
| Explicit Docker and Kiri engine selection | Implemented |
| Inventory and Compose project grouping | Implemented |
| Container inspection by full ID | Implemented |
| Bounded log tail and cancellable follow | Implemented |
| Confirmed start, stop and restart | Implemented |
| Windows and Kubuntu lifecycle checks | Passed |
| Inspection, logs and streaming benchmark | Passed in Windows and Kubuntu |
| Tauri desktop UI | Planned |
| API Studio, workflows, Agent Studio, Secrets Vault and Infrastructure | Planned |

Read the [work plan](docs/plan.md), [MVP record](docs/MVP.md), [H3 API Studio proposal](docs/architecture/api-studio-h3.md), [H1 benchmark](docs/benchmark-h1.md), and [H2.5 benchmark](docs/benchmark-h25.md) for scope, evidence, limitations and open decisions.

Contributors and coding agents should read [AGENTS.md](AGENTS.md) and the [Git workflow policy](docs/git-workflow.md) before changing the repository.

## Prerequisites

- Rust toolchain compatible with edition 2024
- Docker CLI
- A locally running engine exposed through an explicit endpoint
- Python 3 for benchmark and integration scripts
- Docker Compose v2 for the H2.5 Compose benchmark

On Windows, observed endpoints are:

~~~text
npipe:////./pipe/dockerDesktopLinuxEngine
npipe:////./pipe/kiri
~~~

On Kubuntu:

~~~text
unix:///var/run/docker.sock
unix:///run/kiri/docker.sock
~~~

## Build and test

Run from the repository root:

~~~powershell
cargo build --locked -p nexus
cargo test --workspace --locked
cargo fmt --all -- --check
cargo clippy --workspace --all-targets --locked -- -D warnings
~~~

Use `cargo build --release --locked -p nexus` for an optimized binary.

## Create a workspace and select an engine

~~~powershell
cargo run -p nexus -- workspace init C:\work\my-project "My Project"
cargo run -p nexus -- engine add C:\work\my-project docker "npipe:////./pipe/dockerDesktopLinuxEngine"
cargo run -p nexus -- engine add C:\work\my-project kiri "npipe:////./pipe/kiri"
cargo run -p nexus -- engine select C:\work\my-project docker
~~~

Kubuntu example:

~~~bash
cargo run -p nexus -- workspace init ~/work/my-project "My Project"
cargo run -p nexus -- engine add ~/work/my-project docker unix:///var/run/docker.sock
cargo run -p nexus -- engine add ~/work/my-project kiri unix:///run/kiri/docker.sock
cargo run -p nexus -- engine select ~/work/my-project docker
~~~

The shared `nexusops.toml` stores workspace metadata. Engine profiles and the selected engine stay in `.nexusops/local.toml`, ignored by Git.

## Container commands

~~~text
nexus containers list <workspace>
nexus containers projects <workspace>
nexus containers inspect <workspace> <full-container-id>
nexus containers logs <workspace> <full-container-id> [--tail 0..5000] [--follow]
nexus containers start <workspace> <full-container-id>
nexus containers stop <workspace> <full-container-id>
nexus containers restart <workspace> <full-container-id>
nexus containers interactive <workspace>
~~~

The interactive command accepts `use <engine-id>`, `refresh`, `list` and `quit`. A selection change cancels the pending client task and starts a query for the new engine. `Ctrl+C` stops log follow. Lifecycle changes require typing an exact confirmation that includes the engine, endpoint, action and full container ID.

The CLI uses an explicit endpoint from the selected workspace profile and does not change the global Docker context. Inventory endpoints are redacted in CLI output. Log streams filter terminal controls and stop at a 4 MiB client-side byte budget.

## Reproduce the checks

Run the read-only H2 audit from the repository root:

~~~powershell
python tools/container-api-probe/check-h2.py --logs
~~~

It validates project grouping, IDs, states, Compose labels and optional one-line log reads. It discards log output.

Run the H2 lifecycle check on Windows:

~~~powershell
python -m pip install --target target/h2-python pywinpty==3.1.2
python tools/container-api-probe/check-h2-lifecycle.py
python tools/container-api-probe/check-h2-lifecycle.py --tty
~~~

The lifecycle check creates uniquely labelled, isolated disposable containers from local images. It exercises confirmation, start, follow cancellation, restart, stop and stopped logs, then removes only fixtures whose ID and unique label match the current run. It does not publish ports or mount host files.

On Kubuntu, install `python3-ptyprocess`, then use local BusyBox:

~~~bash
python3 -c 'import ptyprocess' || sudo apt install python3-ptyprocess
python3 check-h2-lifecycle.py --docker-image busybox:1.37 --kiri-image busybox:1.37
python3 check-h2-lifecycle.py --docker-image busybox:1.37 --kiri-image busybox:1.37 --tty
~~~

Run the performance suite with:

~~~powershell
python tools/container-api-probe/benchmark-h25.py
~~~

It builds release mode, creates a temporary Compose project in each engine, benchmarks inspect and 100/1,000/5,000 log lines, measures 30 seconds of parallel log streaming and client RSS, then cleans fixtures. See [the detailed methodology and results](docs/benchmark-h25.md).

## Repository map

~~~text
apps/nexus-cli/              nexus command-line application
crates/nexus-core/           workspace, engine and container use cases
tools/container-api-probe/   cross-platform probes and H1/H2 benchmarks
tools/orca-cli-probe/        Orca CLI integration probe
docs/research/               Kiri, Bruno, Orca and Docker audits
docs/plan.md                 project phases, responsibilities and exit criteria
~~~

## License

No NexusOps product license has been selected yet. Third-party crate licenses and distribution obligations remain tracked in [architecture decisions](docs/architecture/pending-decisions.md).
