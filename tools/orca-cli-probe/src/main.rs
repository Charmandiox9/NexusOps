use serde_json::Value;
use std::env;
use std::path::Path;
use std::process::{Command, Output};

#[derive(Debug)]
enum ProbeError {
    Io(std::io::Error),
    Failed {
        command: String,
        code: Option<i32>,
        stderr: String,
    },
    Json {
        command: String,
        message: String,
    },
    Usage(String),
}

impl std::fmt::Display for ProbeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Io(e) => write!(f, "process I/O: {e}"),
            Self::Failed {
                command,
                code,
                stderr,
            } => write!(f, "{command} exited {code:?}: {}", redact(stderr)),
            Self::Json { command, message } => {
                write!(f, "{command} returned invalid JSON: {message}")
            }
            Self::Usage(s) => f.write_str(s),
        }
    }
}

impl From<std::io::Error> for ProbeError {
    fn from(value: std::io::Error) -> Self {
        Self::Io(value)
    }
}

fn redact(s: &str) -> String {
    let mut out = String::new();
    for line in s.lines().take(20) {
        if line.to_ascii_lowercase().contains("token")
            || line.to_ascii_lowercase().contains("pairing-code")
            || line.to_ascii_lowercase().contains("authorization")
        {
            out.push_str("[redacted]\n");
        } else {
            out.push_str(line);
            out.push('\n');
        }
    }
    out
}

fn run(args: &[&str]) -> Result<Output, ProbeError> {
    Ok(Command::new("orca").args(args).output()?)
}

fn json(args: &[&str]) -> Result<Value, ProbeError> {
    let label = args.join(" ");
    let output = run(args)?;
    if !output.status.success() {
        return Err(ProbeError::Failed {
            command: label,
            code: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        });
    }
    serde_json::from_slice(&output.stdout).map_err(|e| ProbeError::Json {
        command: label,
        message: e.to_string(),
    })
}

fn json_allow_timeout(args: &[&str]) -> Result<Value, ProbeError> {
    let label = args.join(" ");
    let output = run(args)?;
    match serde_json::from_slice(&output.stdout) {
        Ok(value) => Ok(value),
        Err(_) if !output.status.success() => Err(ProbeError::Failed {
            command: label,
            code: output.status.code(),
            stderr: String::from_utf8_lossy(&output.stderr).into_owned(),
        }),
        Err(e) => Err(ProbeError::Json {
            command: label,
            message: e.to_string(),
        }),
    }
}

fn result(v: &Value) -> &Value {
    v.get("result").unwrap_or(v)
}

fn main() {
    if let Err(e) = entry() {
        eprintln!("{e}");
        std::process::exit(2);
    }
}

fn entry() -> Result<(), ProbeError> {
    let mut args = env::args().skip(1);
    let command = args.next().ok_or_else(|| ProbeError::Usage(
        "usage: orca-cli-probe discover|status|launch <worktree> <agent> <prompt>|observe <handle>|interrupt <handle>".into()
    ))?;
    match command.as_str() {
        "discover" => {
            let out = run(&["--version"])?;
            if !out.status.success() {
                return Err(ProbeError::Failed {
                    command: "orca --version".into(),
                    code: out.status.code(),
                    stderr: String::from_utf8_lossy(&out.stderr).into_owned(),
                });
            }
            println!(
                "{{\"available\":true,\"version\":\"{}\"}}",
                String::from_utf8_lossy(&out.stdout).trim()
            );
        }
        "status" => {
            let v = json(&["status", "--json"])?;
            let r = result(&v);
            let app = r.get("app");
            let runtime = r.get("runtime");
            println!(
                "{}",
                serde_json::json!({
                    "ok": v.get("ok").and_then(Value::as_bool).unwrap_or(false),
                    "app_running": app.and_then(|x| x.get("running")).and_then(Value::as_bool),
                    "runtime_state": runtime.and_then(|x| x.get("state")).and_then(Value::as_str),
                    "runtime_reachable": runtime.and_then(|x| x.get("reachable")).and_then(Value::as_bool),
                    "version": runtime.and_then(|x| x.get("appVersion")).and_then(Value::as_str)
                })
            );
        }
        "launch" => {
            let path = args.next().ok_or_else(|| {
                ProbeError::Usage("launch requires worktree path, agent id and prompt".into())
            })?;
            let agent = args
                .next()
                .ok_or_else(|| ProbeError::Usage("launch requires agent id and prompt".into()))?;
            let prompt = args
                .next()
                .ok_or_else(|| ProbeError::Usage("launch requires prompt".into()))?;
            if !Path::new(&path).is_dir() {
                return Err(ProbeError::Usage("worktree path does not exist".into()));
            }
            let worktree = format!("path:{path}");
            let v = json(&[
                "agent",
                "launch",
                "--agent",
                &agent,
                "--surface",
                "terminal",
                "--worktree",
                &worktree,
                "--prompt",
                &prompt,
                "--json",
            ])?;
            let r = result(&v);
            println!(
                "{}",
                serde_json::json!({
                    "ok": v.get("ok").and_then(Value::as_bool).unwrap_or(false),
                    "kind": r.pointer("/outcome/kind"),
                    "handle": r.pointer("/outcome/handle"),
                    "worktree_id": r.get("worktreeId"),
                    "prompt_delivery": r.pointer("/prompt/outcome"),
                    "receipt": r.pointer("/receipt/detail"),
                    "operation_id": r.get("operationId")
                })
            );
        }
        "observe" => {
            let handle = args
                .next()
                .ok_or_else(|| ProbeError::Usage("observe requires terminal handle".into()))?;
            let t = format!("term_{handle}");
            let v = json(&["terminal", "list", "--json"])?;
            let rows = result(&v)
                .pointer("/terminals/terminals")
                .and_then(Value::as_array)
                .or_else(|| result(&v).get("terminals").and_then(Value::as_array));
            let found = rows
                .and_then(|xs| {
                    xs.iter()
                        .find(|x| x.get("handle").and_then(Value::as_str) == Some(&t))
                })
                .ok_or_else(|| {
                    ProbeError::Usage("terminal handle not found on the local runtime".into())
                })?;
            let status = found
                .get("verdict")
                .and_then(Value::as_str)
                .or_else(|| found.get("status").and_then(Value::as_str));
            let wait = json_allow_timeout(&[
                "terminal",
                "wait",
                "--terminal",
                &t,
                "--for",
                "tui-idle",
                "--timeout-ms",
                "30000",
                "--json",
            ])?;
            println!(
                "{}",
                serde_json::json!({
                    "handle": t,
                    "terminal_status": status,
                    "tui_idle": result(&wait).pointer("/wait/satisfied"),
                    "note": "tui-idle describes agent turn state, not process exit"
                })
            );
        }
        "interrupt" => {
            let handle = args
                .next()
                .ok_or_else(|| ProbeError::Usage("interrupt requires terminal handle".into()))?;
            let t = format!("term_{handle}");
            let v = json(&[
                "terminal",
                "send",
                "--terminal",
                &t,
                "--interrupt",
                "--json",
            ])?;
            let r = result(&v);
            println!(
                "{}",
                serde_json::json!({"handle":t,"accepted":r.pointer("/send/accepted")})
            );
        }
        "verify-file" => {
            let path = args.next().ok_or_else(|| {
                ProbeError::Usage("verify-file requires path and expected text".into())
            })?;
            let expected = args
                .next()
                .ok_or_else(|| ProbeError::Usage("verify-file requires expected text".into()))?;
            let bytes = std::fs::read(&path)?;
            let actual = std::str::from_utf8(&bytes).map_err(|e| ProbeError::Json {
                command: "read UTF-8 file".into(),
                message: e.to_string(),
            })?;
            let matches = actual.trim_end_matches(['\r', '\n']) == expected;
            println!(
                "{}",
                serde_json::json!({
                    "utf8_valid": true,
                    "matches": matches,
                    "byte_length": bytes.len()
                })
            );
            if !matches {
                return Err(ProbeError::Usage(
                    "file content differs from expected UTF-8 text".into(),
                ));
            }
        }
        _ => return Err(ProbeError::Usage(format!("unknown operation {command}"))),
    }
    Ok(())
}
