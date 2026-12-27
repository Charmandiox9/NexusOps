use super::*;

pub fn challenge(workspace: &Workspace, action: &str, id: &str) -> Result<String, CoreError> {
    validate_container_id(id)?;
    if !matches!(action, "start" | "stop" | "restart") {
        return Err(CoreError::Provider("unsupported action".into()));
    }
    let engine = workspace
        .selected_engine()
        .ok_or(CoreError::NoEngineSelected)?;
    let profile = workspace
        .engine_profiles()
        .get(engine)
        .ok_or_else(|| CoreError::UnknownEngine(engine.into()))?;
    validate_endpoint(&profile.endpoint)?;
    if engine.is_empty() || engine.chars().any(|c| c.is_control() || c.is_whitespace()) {
        return Err(CoreError::Provider(
            "invalid engine name for confirmation".into(),
        ));
    }
    Ok(format!(
        "NEXUSOPS {engine} {} {action} {id}",
        profile.endpoint
    ))
}

pub async fn execute(
    workspace: &Workspace,
    action: &str,
    id: &str,
    confirmation: &str,
) -> Result<(), CoreError> {
    let persisted = Workspace::open(workspace.root())?;
    if challenge(workspace, action, id)? != confirmation
        || challenge(&persisted, action, id)? != confirmation
    {
        return Err(CoreError::Provider(
            "confirmation or target mismatch".into(),
        ));
    }
    let (_, client) = persisted.selected_client().await?;
    // Docker also resolves names. Refuse a name that happens to look like an ID.
    let details = client
        .inspect_container(id, None)
        .await
        .map_err(|e| operation_error("inspect", e))?;
    if details.id.as_deref() != Some(id)
        || challenge(&Workspace::open(workspace.root())?, action, id)? != confirmation
    {
        return Err(CoreError::Provider("container or target changed".into()));
    }
    match action {
        "start" => client.start_container(id, None).await.map(|_| ()),
        "stop" => client.stop_container(id, None).await.map(|_| ()),
        "restart" => client.restart_container(id, None).await.map(|_| ()),
        _ => unreachable!(),
    }
    .map_err(|e| operation_error(action, e))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn confirmation_is_bound_to_target_and_action() {
        let dir = tempfile::tempdir().unwrap();
        let mut ws = Workspace::init(dir.path(), "audit").unwrap();
        let prefix = if cfg!(windows) {
            "npipe:////./pipe/"
        } else {
            "unix:///tmp/"
        };
        for name in ["a", "b"] {
            ws.add_engine(
                name,
                EngineProfile {
                    endpoint: format!("{prefix}nexus-fixture-{name}"),
                    api_major: 1,
                    api_minor: 41,
                },
            )
            .unwrap();
        }
        ws.select_engine("a").unwrap();
        let id = "a".repeat(64);
        let token = challenge(&ws, "start", &id).unwrap();
        assert!(challenge(&ws, "start", &id[..12]).is_err());
        assert!(challenge(&ws, "remove", &id).is_err());
        assert!(validate_endpoint("tcp://localhost:2375").is_err());
        assert!(validate_endpoint("npipe:////remote/pipe/test").is_err());
        let runtime = tokio::runtime::Builder::new_current_thread()
            .build()
            .unwrap();
        let rejected = |action, id: &str| {
            let err = runtime
                .block_on(execute(&ws, action, id, &token))
                .unwrap_err();
            assert!(
                matches!(err, CoreError::Provider(reason) if reason == "confirmation or target mismatch")
            );
        };
        rejected("restart", &id);
        rejected("start", &"b".repeat(64));
        let mut changed = Workspace::open(dir.path()).unwrap();
        changed.select_engine("b").unwrap();
        rejected("start", &id);
        changed.select_engine("a").unwrap();
        changed
            .add_engine("a", ws.engine_profiles()["b"].clone())
            .unwrap();
        rejected("start", &id);
    }
}
