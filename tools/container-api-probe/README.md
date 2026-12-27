# Bollard container API probe

A small Rust program to validate Docker Engine API transport, version negotiation and read-only container listing. It does not change Docker contexts or issue container mutations.

## Build

Windows, from the NexusOps root:

~~~powershell
cargo build --manifest-path tools/container-api-probe/Cargo.toml
~~~

Kubuntu, from the NexusOps root:

~~~bash
cargo build --manifest-path tools/container-api-probe/Cargo.toml
~~~

## Run with explicit endpoints

Windows named pipes:

~~~powershell
cargo run --manifest-path tools/container-api-probe/Cargo.toml -- docker 'npipe:////./pipe/dockerDesktopLinuxEngine'
cargo run --manifest-path tools/container-api-probe/Cargo.toml -- kiri 'npipe:////./pipe/kiri'
~~~

Kubuntu Unix sockets:

~~~bash
cargo run --manifest-path tools/container-api-probe/Cargo.toml -- docker 'unix:///var/run/docker.sock'
cargo run --manifest-path tools/container-api-probe/Cargo.toml -- kiri 'unix:///run/kiri/docker.sock'
~~~

The program requests API 1.41 as its starting client version, calls Bollard negotiate_version, then requests server version and all containers. JSON includes the label, endpoint, negotiated client API, server and minimum API versions, count and container IDs. IDs are printed for direct local comparison. Do not paste real IDs into public logs or commits.

## Current Windows result

The initial probe found both pipes unavailable while the engines were stopped. With both engines running, Bollard 0.22.0 negotiated API 1.41 over named pipes. All six Docker Desktop IDs and five Kiri IDs matched Docker CLI. See the [H1 results](../../docs/MVP.md#motor-inaccesible-y-recuperación) for the interactive checks on Windows and Kubuntu.

## Kubuntu comparison

From Windows PowerShell, copy only the source probe directory to your SSH target. Replace the destination with your existing SSH alias:

~~~powershell
scp -r .\tools\container-api-probe charm@kubuntu:~/container-api-probe
~~~

Then connect and run the script from the copied directory:

~~~bash
ssh charmandiox9@kubuntu
cd ~/container-api-probe
bash check-kubuntu.sh
~~~

If you normally connect with an SSH config alias, use that alias in both commands. Do not copy the target build directory; the script builds on Kubuntu.

The script first checks that the contexts still resolve to the previously observed sockets. It then runs Bollard and Docker CLI against each context, compares sorted ID sets locally, and prints only endpoint, negotiated/server versions, counts, and whether the ID sets match. It exits non-zero on an endpoint mismatch, connection failure, or inventory mismatch. No IDs are printed by the script.

For manual diagnosis, compare each endpoint with Docker CLI in separate calls:

~~~bash
docker --context default version --format '{{.Server.Version}} {{.Server.APIVersion}}'
docker --context default container ls -a -q --no-trunc
docker --context kiri version --format '{{.Server.Version}} {{.Server.APIVersion}}'
docker --context kiri container ls -a -q --no-trunc
~~~

Compare sorted ID sets locally. Contexts may alias the same socket, and the listed sockets were observed previously. Confirm each context endpoint before attributing results to a distinct engine. The former 22-container Kiri count is historical, not an acceptance constant.

## H1 CLI smoke test on Kubuntu

To build and exercise the actual NexusOps workspace/selection CLI, copy the current source workspace from Windows. From the NexusOps root in PowerShell:

~~~powershell
ssh charmandiox9@192.168.3.8 "mkdir -p ~/nexusops-h1"
scp -r .\Cargo.toml .\Cargo.lock .\apps .\crates .\tools\container-api-probe\check-h1-kubuntu.sh charmandiox9@192.168.3.8:~/nexusops-h1
~~~

Then on Kubuntu:

~~~bash
cd ~/nexusops-h1
bash check-h1-kubuntu.sh
~~~

This builds the workspace, creates a fresh temporary workspace under /tmp, registers the two observed sockets, selects Docker Engine and then Kiri, and queries each inventory. The temporary path is printed and remains available for inspection. Output includes selected engine, negotiated/server API, version and count without container IDs.

## Interactive H1 integration check

With both engines running, copy the current workspace sources and Python script from PowerShell to the existing Kubuntu checkout.

~~~powershell
scp -r .\Cargo.toml .\Cargo.lock .\apps .\crates .\tools\container-api-probe\check-interactive.py charmandiox9@192.168.3.8:~/nexusops-h1/
~~~

From the Kubuntu SSH shell run the following commands.

~~~bash
cd ~/nexusops-h1
python3 check-interactive.py
~~~

From a full checkout on Windows or Kubuntu run `python tools/container-api-probe/check-interactive.py` with Python 3. The script builds the locked CLI, uses a temporary workspace and compares full IDs locally against each explicit Docker endpoint. Keep inventories stable during the comparison. It checks selection in memory and on disk after selecting a missing endpoint and retrying, then checks recovery with Kiri. On Kubuntu it also holds a request open on a private Unix socket and requires cancellation when switching back to Docker. Success ends with `PASS context unchanged`. A failed check exits nonzero. No engine needs to be stopped.
