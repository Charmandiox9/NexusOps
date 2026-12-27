use bollard::{Docker, query_parameters::ListContainersOptions};
use serde::{Deserialize, Serialize};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{Arc, Mutex},
    time::Duration,
};
use thiserror::Error;

pub mod actions;
pub mod inspect;
pub mod logs;

fn validate_container_id(id: &str) -> Result<(), CoreError> {
    if id.len() == 64
        && id
            .bytes()
            .all(|b| b.is_ascii_hexdigit() && !b.is_ascii_uppercase())
    {
        return Ok(());
    }
    Err(CoreError::Provider(
        "use the full lowercase 64-character container ID".into(),
    ))
}

fn validate_endpoint(endpoint: &str) -> Result<(), CoreError> {
    let local = if cfg!(windows) {
        endpoint
            .strip_prefix("npipe:////./pipe/")
            .is_some_and(|name| !name.is_empty() && !name.contains(['/', '\\', ':']))
    } else {
        endpoint.starts_with("unix:///") && !endpoint.starts_with("unix:////")
    };
    if !local || endpoint.chars().any(char::is_control) {
        return Err(CoreError::Provider("expected a local engine socket".into()));
    }
    Ok(())
}

fn operation_error(operation: &str, error: bollard::errors::Error) -> CoreError {
    use bollard::errors::Error::DockerResponseServerError;
    let reason = match error {
        DockerResponseServerError {
            status_code: 501, ..
        } => return CoreError::UnsupportedOperation(operation.to_owned()),
        DockerResponseServerError { status_code, .. } => format!("HTTP {status_code}"),
        _ => "request failed, check current state before retrying".into(),
    };
    CoreError::Provider(format!("{operation}: {reason}"))
}

#[derive(Debug, Error)]
pub enum CoreError {
    #[error("{0} unsupported by this engine or driver")]
    UnsupportedOperation(String),
    #[error("workspace config not found: {0}")]
    MissingWorkspace(PathBuf),
    #[error("workspace already initialized: {0}")]
    WorkspaceExists(PathBuf),
    #[error("local config not found: {0}")]
    MissingLocal(PathBuf),
    #[error("invalid config at {path}")]
    Config {
        path: PathBuf,
        source: Box<toml::de::Error>,
    },
    #[error("could not read {path}: {source}")]
    Read {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("could not write {path}: {source}")]
    Write {
        path: PathBuf,
        source: std::io::Error,
    },
    #[error("unknown engine profile: {0}")]
    UnknownEngine(String),
    #[error("no engine selected for this workspace")]
    NoEngineSelected,
    #[error("invalid workspace name")]
    InvalidWorkspaceName,
    #[error("container API failed: {0}")]
    Provider(String),
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorkspaceManifest {
    pub workspace: WorkspaceMetadata,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct WorkspaceMetadata {
    pub name: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq, Default)]
pub struct LocalConfig {
    #[serde(default)]
    pub selected_engine: Option<String>,
    #[serde(default)]
    pub engines: BTreeMap<String, EngineProfile>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct EngineProfile {
    pub endpoint: String,
    #[serde(default = "default_api_major")]
    pub api_major: usize,
    #[serde(default = "default_api_minor")]
    pub api_minor: usize,
}

fn default_api_major() -> usize {
    1
}
fn default_api_minor() -> usize {
    41
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct ContainerSummary {
    pub id: String,
    pub name: String,
    pub image: String,
    pub state: String,
    pub status: String,
    pub compose_project: Option<String>,
    pub compose_service: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
pub struct Inventory {
    pub workspace: String,
    pub engine_id: String,
    pub endpoint: String,
    pub client_api_version: String,
    pub server_version: String,
    pub server_api_version: String,
    pub containers: Vec<ContainerSummary>,
}

impl Inventory {
    /// Preserve every replica. Empty project and service denote standalone containers.
    pub fn projects(&self) -> BTreeMap<(&str, &str), Vec<&ContainerSummary>> {
        let mut groups = BTreeMap::new();
        for row in &self.containers {
            let key = (
                row.compose_project.as_deref().unwrap_or_default(),
                row.compose_service.as_deref().unwrap_or_default(),
            );
            groups.entry(key).or_insert_with(Vec::new).push(row);
        }
        groups
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RequestToken {
    pub sequence: u64,
    pub engine_id: String,
}

#[derive(Debug, Default)]
struct RequestState {
    sequence: u64,
    selected_engine: Option<String>,
}

/// Thread-safe guard for inventory requests that may finish out of order.
/// Selecting an engine or starting a newer request invalidates older tokens.
#[derive(Debug, Clone, Default)]
pub struct RequestTracker {
    state: Arc<Mutex<RequestState>>,
}

impl RequestTracker {
    pub fn select_engine(&self, engine_id: impl Into<String>) {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        state.sequence = state.sequence.wrapping_add(1);
        state.selected_engine = Some(engine_id.into());
    }

    pub fn begin_request(&self) -> Option<RequestToken> {
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        let engine_id = state.selected_engine.clone()?;
        state.sequence = state.sequence.wrapping_add(1);
        Some(RequestToken {
            sequence: state.sequence,
            engine_id,
        })
    }

    pub fn accepts_result(&self, token: &RequestToken) -> bool {
        let state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        state.sequence == token.sequence
            && state.selected_engine.as_deref() == Some(token.engine_id.as_str())
    }

    pub fn filter_result<T>(&self, token: &RequestToken, result: T) -> Option<T> {
        self.accepts_result(token).then_some(result)
    }
}

#[derive(Debug, Clone)]
pub struct Workspace {
    root: PathBuf,
    manifest: WorkspaceManifest,
    local: LocalConfig,
}

impl Workspace {
    pub fn init(root: impl AsRef<Path>, name: &str) -> Result<Self, CoreError> {
        if name.trim().is_empty() || name.contains(['/', '\\']) {
            return Err(CoreError::InvalidWorkspaceName);
        }
        let root = root.as_ref();
        let workspace_path = root.join("nexusops.toml");
        if workspace_path.exists() {
            return Err(CoreError::WorkspaceExists(workspace_path));
        }
        fs::create_dir_all(root).map_err(|source| CoreError::Write {
            path: root.to_owned(),
            source,
        })?;
        let control = root.join(".nexusops");
        fs::create_dir_all(&control).map_err(|source| CoreError::Write {
            path: control.clone(),
            source,
        })?;
        let ignore_path = control.join(".gitignore");
        if !ignore_path.exists() {
            fs::write(&ignore_path, "local.toml\n").map_err(|source| CoreError::Write {
                path: ignore_path,
                source,
            })?;
        }
        let manifest = WorkspaceManifest {
            workspace: WorkspaceMetadata {
                name: name.trim().to_owned(),
            },
        };
        write_toml(&workspace_path, &manifest)?;
        let local_path = control.join("local.toml");
        if !local_path.exists() {
            write_toml(&local_path, &LocalConfig::default())?;
        }
        Self::open(root)
    }

    pub fn open(root: impl AsRef<Path>) -> Result<Self, CoreError> {
        let root = root
            .as_ref()
            .canonicalize()
            .map_err(|source| CoreError::Read {
                path: root.as_ref().to_owned(),
                source,
            })?;
        let manifest_path = root.join("nexusops.toml");
        if !manifest_path.exists() {
            return Err(CoreError::MissingWorkspace(manifest_path));
        }
        let manifest: WorkspaceManifest = read_toml(&manifest_path)?;
        let local_path = root.join(".nexusops").join("local.toml");
        let local = if local_path.exists() {
            read_toml(&local_path)?
        } else {
            LocalConfig::default()
        };
        Ok(Self {
            root,
            manifest,
            local,
        })
    }

    pub fn name(&self) -> &str {
        &self.manifest.workspace.name
    }
    pub fn root(&self) -> &Path {
        &self.root
    }
    pub fn selected_engine(&self) -> Option<&str> {
        self.local.selected_engine.as_deref()
    }
    pub fn engine_profiles(&self) -> &BTreeMap<String, EngineProfile> {
        &self.local.engines
    }

    pub fn add_engine(&mut self, id: &str, profile: EngineProfile) -> Result<(), CoreError> {
        if id.trim().is_empty() || profile.endpoint.trim().is_empty() {
            return Err(CoreError::UnknownEngine(id.to_owned()));
        }
        validate_endpoint(&profile.endpoint)?;
        self.local.engines.insert(id.to_owned(), profile);
        self.save_local()
    }

    pub fn select_engine(&mut self, id: &str) -> Result<(), CoreError> {
        if !self.local.engines.contains_key(id) {
            return Err(CoreError::UnknownEngine(id.to_owned()));
        }
        self.local.selected_engine = Some(id.to_owned());
        self.save_local()
    }

    async fn selected_client(&self) -> Result<(String, Docker), CoreError> {
        let id = self.selected_engine().ok_or(CoreError::NoEngineSelected)?;
        Ok((id.to_owned(), self.client(id).await?))
    }

    async fn client(&self, engine_id: &str) -> Result<Docker, CoreError> {
        let profile = self
            .local
            .engines
            .get(engine_id)
            .ok_or_else(|| CoreError::UnknownEngine(engine_id.to_owned()))?;
        validate_endpoint(&profile.endpoint)?;
        Docker::connect_with_local(
            &profile.endpoint,
            10,
            &bollard::ClientVersion {
                major_version: profile.api_major,
                minor_version: profile.api_minor,
            },
        )
        .map_err(|e| CoreError::Provider(format!("connect: {e}")))?
        .with_timeout(Duration::from_secs(15))
        .negotiate_version()
        .await
        .map_err(|e| CoreError::Provider(format!("negotiate API: {e}")))
    }

    pub async fn inventory(&self, engine_override: Option<&str>) -> Result<Inventory, CoreError> {
        let engine_id = match engine_override {
            Some(id) => id,
            None => self
                .local
                .selected_engine
                .as_deref()
                .ok_or(CoreError::NoEngineSelected)?,
        };
        let profile = self
            .local
            .engines
            .get(engine_id)
            .ok_or_else(|| CoreError::UnknownEngine(engine_id.to_owned()))?;
        let client = self.client(engine_id).await?;
        let version = client
            .version()
            .await
            .map_err(|e| CoreError::Provider(format!("version: {e}")))?;
        let rows = client
            .list_containers(Some(ListContainersOptions {
                all: true,
                ..Default::default()
            }))
            .await
            .map_err(|e| CoreError::Provider(format!("list: {e}")))?;
        let containers = rows
            .into_iter()
            .filter_map(|row| {
                let id = row.id?;
                let labels = row.labels.unwrap_or_default();
                let name = row
                    .names
                    .unwrap_or_default()
                    .into_iter()
                    .next()
                    .unwrap_or_else(|| id.chars().take(12).collect());
                Some(ContainerSummary {
                    id,
                    name,
                    image: row.image.unwrap_or_default(),
                    state: row.state.map(|v| format!("{v:?}")).unwrap_or_default(),
                    status: row.status.unwrap_or_default(),
                    compose_project: labels.get("com.docker.compose.project").cloned(),
                    compose_service: labels.get("com.docker.compose.service").cloned(),
                })
            })
            .collect();
        Ok(Inventory {
            workspace: self.name().to_owned(),
            engine_id: engine_id.to_owned(),
            endpoint: sanitize_endpoint(&profile.endpoint),
            client_api_version: client.client_version().to_string(),
            server_version: version.version.unwrap_or_default(),
            server_api_version: version.api_version.unwrap_or_default(),
            containers,
        })
    }

    fn save_local(&self) -> Result<(), CoreError> {
        write_toml(&self.root.join(".nexusops").join("local.toml"), &self.local)
    }
}

pub fn sanitize_endpoint(endpoint: &str) -> String {
    if validate_endpoint(endpoint).is_ok() {
        return endpoint.to_owned();
    }
    if let Some((scheme, _)) = endpoint.split_once("://") {
        return format!("{scheme}://[redacted]");
    }
    "[redacted]".to_owned()
}

fn read_toml<T: for<'de> Deserialize<'de>>(path: &Path) -> Result<T, CoreError> {
    let contents = fs::read_to_string(path).map_err(|source| CoreError::Read {
        path: path.to_owned(),
        source,
    })?;
    toml::from_str(&contents).map_err(|source| CoreError::Config {
        path: path.to_owned(),
        source: Box::new(source),
    })
}

fn write_toml<T: Serialize>(path: &Path, value: &T) -> Result<(), CoreError> {
    let contents = toml::to_string_pretty(value).map_err(|e| CoreError::Provider(e.to_string()))?;
    fs::write(path, contents).map_err(|source| CoreError::Write {
        path: path.to_owned(),
        source,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_engine_selection_is_independent_of_shared_manifest() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::init(dir.path(), "sample").unwrap();
        ws.add_engine(
            "docker",
            EngineProfile {
                endpoint: test_endpoint("docker"),
                api_major: 1,
                api_minor: 41,
            },
        )
        .unwrap();
        ws.add_engine(
            "kiri",
            EngineProfile {
                endpoint: test_endpoint("kiri"),
                api_major: 1,
                api_minor: 41,
            },
        )
        .unwrap();
        ws.select_engine("kiri").unwrap();
        let reopened = Workspace::open(dir.path()).unwrap();
        assert_eq!(reopened.selected_engine(), Some("kiri"));
        let shared = fs::read_to_string(dir.path().join("nexusops.toml")).unwrap();
        assert!(!shared.contains(&test_endpoint("docker")));
        assert!(!shared.contains(&test_endpoint("kiri")));
    }

    #[test]
    fn rejects_remote_profile_on_add_and_after_manual_config_change() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::init(dir.path(), "local").unwrap();
        let profile = EngineProfile {
            endpoint: "tcp://example.invalid:2375".into(),
            api_major: 1,
            api_minor: 41,
        };
        assert!(ws.add_engine("remote", profile.clone()).is_err());
        assert!(ws.engine_profiles().is_empty());
        ws.local.engines.insert("remote".into(), profile);
        ws.select_engine("remote").unwrap();
        let reopened = Workspace::open(dir.path()).unwrap();
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let error = runtime.block_on(reopened.inventory(None)).unwrap_err();
        assert!(
            matches!(error, CoreError::Provider(reason) if reason == "expected a local engine socket")
        );
    }

    fn test_endpoint(name: &str) -> String {
        if cfg!(windows) {
            format!("npipe:////./pipe/nexus-test-{name}")
        } else {
            format!("unix:///tmp/nexus-test-{name}.sock")
        }
    }

    #[test]
    fn rejects_late_result_when_engine_changes_during_request() {
        use std::sync::mpsc;
        use std::thread;

        let tracker = RequestTracker::default();
        tracker.select_engine("docker");
        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let (accepted_tx, accepted_rx) = mpsc::channel();
        let request_tracker = tracker.clone();

        let request = thread::spawn(move || {
            let token = request_tracker.begin_request().unwrap();
            started_tx.send(()).unwrap();
            release_rx.recv().unwrap();
            // Simulate the old engine returning after the user switched away.
            accepted_tx
                .send(
                    request_tracker
                        .filter_result(&token, "late docker response")
                        .is_some(),
                )
                .unwrap();
        });

        started_rx.recv().unwrap();
        tracker.select_engine("kiri");
        release_tx.send(()).unwrap();
        assert!(!accepted_rx.recv().unwrap());
        request.join().unwrap();

        let current = tracker.begin_request().unwrap();
        assert_eq!(current.engine_id, "kiri");
        assert!(tracker.accepts_result(&current));
    }

    #[test]
    fn newer_request_discards_older_result_even_for_same_engine() {
        let tracker = RequestTracker::default();
        tracker.select_engine("kiri");
        let stale = tracker.begin_request().unwrap();
        let latest = tracker.begin_request().unwrap();
        assert!(!tracker.accepts_result(&stale));
        assert!(tracker.accepts_result(&latest));
    }

    #[test]
    fn init_does_not_overwrite_an_existing_workspace_manifest() {
        let dir = tempfile::tempdir().unwrap();
        Workspace::init(dir.path(), "original").unwrap();
        let error = Workspace::init(dir.path(), "replacement").unwrap_err();
        assert!(matches!(error, CoreError::WorkspaceExists(_)));
        assert_eq!(Workspace::open(dir.path()).unwrap().name(), "original");
    }
}
