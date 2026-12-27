# Orca CLI probe (Rust)

This standalone prototype tests a narrow process boundary between NexusOps and an installed Orca CLI. It is not part of a product Cargo workspace and does not use Orca private databases or configuration files.

## Requirements

- Windows with Orca CLI available on PATH
- Orca runtime already open for status, launch, observe, and interrupt
- Rust toolchain installed

The probe never starts Orca with open or serve. Run launch only against a disposable worktree you control.

## Build

From the NexusOps repository root:

~~~powershell
cargo build --manifest-path tools/orca-cli-probe/Cargo.toml
~~~

Executable:

~~~text
tools/orca-cli-probe/target/debug/orca-cli-probe.exe
~~~

## Commands

### Discover Orca

~~~powershell
.\tools\orca-cli-probe\target\debug\orca-cli-probe.exe discover
~~~

Prints availability and version as JSON.

### Check runtime status

~~~powershell
.\tools\orca-cli-probe\target\debug\orca-cli-probe.exe status
~~~

Runs orca status --json, then emits a reduced object with runtime state, reachability and version. It omits runtime identifiers and capability lists.

### Launch an agent

~~~powershell
$worktree = 'C:\path\to\disposable-worktree'
$prompt = 'Create one file named PROBE.md containing: Rust CLI probe OK. Do not access the network.'
.\tools\orca-cli-probe\target\debug\orca-cli-probe.exe launch $worktree codex $prompt
~~~

The prompt is passed as one process argument through Orca’s --prompt option. The command selects terminal surface and emits the handle, receipt, operation ID and worktree ID. An agent starts only when launch is explicitly run.

### Observe an agent terminal

~~~powershell
$handle = 'paste-handle-suffix-here'
.\tools\orca-cli-probe\target\debug\orca-cli-probe.exe observe $handle
~~~

Pass the UUID portion after term_. The probe lists terminals and waits up to 30 seconds for tui-idle. That means the agent turn is idle. The terminal process may remain open. It reports the terminal live verdict where available.

### Interrupt an agent

~~~powershell
.\tools\orca-cli-probe\target\debug\orca-cli-probe.exe interrupt $handle
~~~

Pass the UUID portion after term_. Sends an interrupt to that Orca terminal. The result reports whether Orca accepted it. A later observation is needed to confirm the agent became idle.

### Verify a UTF-8 file

~~~powershell
$expected = 'Prueba Rust Unicode ñ, espacios y comillas dobles OK.'
.\tools\orca-cli-probe\target\debug\orca-cli-probe.exe verify-file $worktree\ORCA_RUST_PROMPT.md $expected
~~~

Reads the file as strict UTF-8 and compares it with the expected text after trimming trailing line endings. It prints utf8_valid, matches and byte length without echoing file contents. The earlier apparent Ã± came from PowerShell display decoding. The file bytes contained UTF-8 C3 B1 and matched the expected ñ.

## Observed Windows integration

Against Orca 1.4.324 and the disposable worktree nexusops-integration-probe:

- discover returned version 1.4.324.
- status reported the local runtime ready.
- launch returned ok true, terminal outcome and a handle.
- observe reported terminal_status live and tui_idle true after the task completed.
- interrupt returned accepted true. During an active long task Orca displayed Conversation interrupted, and the requested large file was not created.
- verify-file returned utf8_valid true, matches true and byte_length 55 for the Unicode fixture.

## Errors and limits

Errors exit with status 2 and a concise message. Selected stderr lines containing token, pairing-code or authorization are redacted. Orca JSON responses are reduced before printing.

This prototype does not impose a process timeout around orca itself. observe asks Orca for a 30-second wait. Remote environments, cross-version compatibility, interruption of non-terminal processes and non-Windows encoding remain unverified.
