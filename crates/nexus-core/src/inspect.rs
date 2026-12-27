use super::*;

/// A deliberately small, allowlisted view of a container inspection.
/// No environment, command arguments, labels, mount paths, or daemon error
/// details are retained here because those fields may contain credentials.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ContainerDetails {
    pub engine_id: String,
    pub id: String,
    pub name: String,
    pub image: String,
    pub state: String,
    pub restart_count: Option<i64>,
    pub exit_code: Option<i64>,
    pub oom_killed: Option<bool>,
}

impl ContainerDetails {
    /// Format the safe fields for terminal display.
    pub fn render(&self) -> String {
        let mut output = format!(
            "Container {}\n  Engine: {}\n  Name: {}\n  Image: {}\n  State: {}\n",
            self.id,
            display_safe(&self.engine_id),
            display_safe(&self.name),
            display_safe(&self.image),
            display_safe(&self.state)
        );
        if let Some(count) = self.restart_count {
            output.push_str(&format!("  Restarts: {count}\n"));
        }
        if let Some(code) = self.exit_code {
            output.push_str(&format!("  Exit code: {code}\n"));
        }
        if let Some(killed) = self.oom_killed {
            output.push_str(&format!("  OOM killed: {killed}\n"));
        }
        output
    }
}

fn display_safe(value: &str) -> String {
    value
        .chars()
        .map(|character| {
            if character.is_control() {
                '\u{fffd}'
            } else {
                character
            }
        })
        .collect()
}

/// Inspect a container by its complete 64-character hexadecimal Docker ID.
pub async fn inspect(workspace: &Workspace, id: &str) -> Result<ContainerDetails, CoreError> {
    validate_container_id(id)?;

    let (engine_id, client) = workspace.selected_client().await?;
    let container = client
        .inspect_container(id, None)
        .await
        .map_err(|e| operation_error("inspect", e))?;

    let actual_id = container
        .id
        .filter(|value| value.len() == 64 && value.eq_ignore_ascii_case(id))
        .ok_or_else(|| {
            CoreError::Provider("container inspection returned an unexpected ID".into())
        })?;
    let state = container.state;
    let name = container
        .name
        .unwrap_or_else(|| actual_id.chars().take(12).collect())
        .trim_start_matches('/')
        .to_owned();

    Ok(ContainerDetails {
        engine_id,
        id: actual_id,
        name,
        image: container
            .config
            .and_then(|config| config.image)
            .unwrap_or_default(),
        state: state
            .as_ref()
            .and_then(|value| value.status.as_ref())
            .map(|value| format!("{value:?}").to_ascii_lowercase())
            .unwrap_or_else(|| "unknown".into()),
        restart_count: container.restart_count,
        exit_code: state.as_ref().and_then(|value| value.exit_code),
        oom_killed: state.and_then(|value| value.oom_killed),
    })
}
