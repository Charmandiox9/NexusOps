mod containers;
use nexus_core::{
    CoreError, EngineProfile, Inventory, RequestToken, RequestTracker, Workspace, sanitize_endpoint,
};
use std::{
    env,
    future::Future,
    io::{self, Write},
    path::PathBuf,
    process::ExitCode,
};
use tokio::{io::AsyncBufReadExt, task::JoinSet};

struct InventoryCompletion {
    token: RequestToken,
    result: Result<Inventory, CoreError>,
}

async fn fetch_inventory<F, Fut>(token: RequestToken, fetch: F) -> InventoryCompletion
where
    F: FnOnce(String) -> Fut,
    Fut: Future<Output = Result<Inventory, CoreError>>,
{
    let result = fetch(token.engine_id.clone()).await;
    InventoryCompletion { token, result }
}

fn current_result(
    tracker: &RequestTracker,
    completion: InventoryCompletion,
) -> Option<Result<Inventory, CoreError>> {
    tracker.filter_result(&completion.token, completion.result)
}

async fn cancel_inventory(tasks: &mut JoinSet<InventoryCompletion>) {
    tasks.abort_all();
    // Drain even if completion raced with abort. Never publish the old result.
    while let Some(result) = tasks.join_next().await {
        let Err(error) = result else { continue };
        if error.is_cancelled() {
            eprintln!("Cancelled pending inventory request.");
        } else {
            eprintln!("nexus: {error}");
        }
    }
}

async fn start_inventory_request(
    workspace: &Workspace,
    tracker: &RequestTracker,
    tasks: &mut JoinSet<InventoryCompletion>,
) {
    let Some(token) = tracker.begin_request() else {
        eprintln!("nexus: no engine selected, use <engine> first");
        return;
    };
    cancel_inventory(tasks).await;
    let workspace = workspace.clone();
    tasks.spawn(fetch_inventory(token, move |engine_id| async move {
        workspace.inventory(Some(&engine_id)).await
    }));
}

fn main() -> ExitCode {
    match run() {
        Ok(()) => ExitCode::SUCCESS,
        Err(error) => {
            eprintln!("nexus: {error}");
            ExitCode::FAILURE
        }
    }
}

fn run() -> Result<(), Box<dyn std::error::Error>> {
    let mut args = env::args().skip(1);
    match args.next().as_deref() {
        Some("workspace") => match args.next().as_deref() {
            Some("init") => {
                let path = PathBuf::from(args.next().ok_or("workspace init requires path")?);
                let name = args.next().ok_or("workspace init requires name")?;
                let ws = Workspace::init(&path, &name)?;
                println!(
                    "Initialized workspace {} at {}",
                    ws.name(),
                    ws.root().display()
                );
            }
            Some("show") => {
                let ws = Workspace::open(args.next().ok_or("workspace show requires path")?)?;
                println!(
                    "name: {}\nroot: {}\nselected engine: {}",
                    ws.name(),
                    ws.root().display(),
                    ws.selected_engine().unwrap_or("(none)")
                );
            }
            _ => return Err("usage: nexus workspace init <path> <name> | show <path>".into()),
        },
        Some("engine") => match args.next().as_deref() {
            Some("add") => {
                let path = args.next().ok_or("engine add requires workspace path")?;
                let id = args.next().ok_or("engine add requires id")?;
                let endpoint = args.next().ok_or("engine add requires endpoint")?;
                let mut ws = Workspace::open(path)?;
                ws.add_engine(
                    &id,
                    EngineProfile {
                        endpoint,
                        api_major: 1,
                        api_minor: 41,
                    },
                )?;
                println!("Added local engine profile {id}");
            }
            Some("select") => {
                let path = args.next().ok_or("engine select requires workspace path")?;
                let id = args.next().ok_or("engine select requires id")?;
                let mut ws = Workspace::open(path)?;
                ws.select_engine(&id)?;
                println!("Selected engine {id} for {}", ws.name());
            }
            Some("list") => {
                let ws =
                    Workspace::open(args.next().ok_or("engine list requires workspace path")?)?;
                for (id, profile) in ws.engine_profiles() {
                    println!(
                        "{}\t{}",
                        terminal_safe(id),
                        display_endpoint(&profile.endpoint)
                    );
                }
                println!(
                    "selected\t{}",
                    terminal_safe(ws.selected_engine().unwrap_or("(none)"))
                );
            }
            _ => return Err("usage: nexus engine add|select|list ...".into()),
        },
        Some("containers") => match args.next().as_deref() {
            Some("--help" | "help") => println!("{}", containers::USAGE),
            Some("list") => {
                let path = args
                    .next()
                    .ok_or("containers list requires workspace path")?;
                let ws = Workspace::open(path)?;
                let tracker = RequestTracker::default();
                if let Some(engine_id) = ws.selected_engine() {
                    tracker.select_engine(engine_id);
                }
                let inventory = tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()?
                    .block_on(async {
                        let token = tracker
                            .begin_request()
                            .ok_or("no engine selected for this workspace")?;
                        let completion = fetch_inventory(token, |engine_id| async move {
                            ws.inventory(Some(&engine_id)).await
                        })
                        .await;
                        current_result(&tracker, completion)
                            .ok_or("inventory response discarded because the request became stale")
                    })??;
                print_inventory(&inventory);
            }
            Some("interactive") => {
                let path = args
                    .next()
                    .ok_or("containers interactive requires workspace path")?;
                let workspace = Workspace::open(path)?;
                tokio::runtime::Builder::new_multi_thread()
                    .enable_all()
                    .build()?
                    .block_on(interactive_containers(workspace))?;
            }
            Some(command) => {
                tokio::runtime::Builder::new_current_thread()
                    .enable_all()
                    .build()?
                    .block_on(containers::run(command, args.collect()))?;
            }
            None => return Err(containers::USAGE.into()),
        },
        _ => {
            return Err("usage: nexus workspace ... | engine ... | containers ...".into());
        }
    }
    Ok(())
}

fn print_inventory(inventory: &Inventory) {
    println!(
        "workspace={} engine={} endpoint={} api={}/{} server={}",
        terminal_safe(&inventory.workspace),
        terminal_safe(&inventory.engine_id),
        display_endpoint(&inventory.endpoint),
        terminal_safe(&inventory.client_api_version),
        terminal_safe(&inventory.server_api_version),
        terminal_safe(&inventory.server_version)
    );
    println!("ID\tNAME\tIMAGE\tSTATE\tSTATUS\tCOMPOSE_PROJECT\tCOMPOSE_SERVICE");
    for c in &inventory.containers {
        println!(
            "{}\t{}\t{}\t{}\t{}\t{}\t{}",
            terminal_safe(&c.id),
            terminal_safe(&c.name),
            terminal_safe(&c.image),
            terminal_safe(&c.state),
            terminal_safe(&c.status),
            terminal_safe(c.compose_project.as_deref().unwrap_or_default()),
            terminal_safe(c.compose_service.as_deref().unwrap_or_default())
        );
    }
}

fn terminal_safe(value: &str) -> String {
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

fn display_endpoint(endpoint: &str) -> String {
    terminal_safe(&sanitize_endpoint(endpoint))
}

async fn interactive_containers(
    mut workspace: Workspace,
) -> Result<(), Box<dyn std::error::Error>> {
    let tracker = RequestTracker::default();
    if let Some(engine_id) = workspace.selected_engine() {
        tracker.select_engine(engine_id);
    }
    let mut tasks = JoinSet::new();
    if workspace.selected_engine().is_some() {
        start_inventory_request(&workspace, &tracker, &mut tasks).await;
    }

    println!("Interactive container inventory");
    println!("Commands: use <engine>, refresh, list, quit");
    let mut lines = tokio::io::BufReader::new(tokio::io::stdin()).lines();
    print!("nexus> ");
    io::stdout().flush()?;

    loop {
        tokio::select! {
            line = lines.next_line() => {
                let Some(line) = line? else { break };
                let mut parts = line.split_whitespace();
                match parts.next() {
                    Some("use") => {
                        let Some(engine_id) = parts.next() else {
                            println!("usage: use <engine>");
                            print!("nexus> ");
                            io::stdout().flush()?;
                            continue;
                        };
                        match workspace.select_engine(engine_id) {
                            Ok(()) => {
                                tracker.select_engine(engine_id);
                                println!(
                                    "Selected {}; querying inventory...",
                                    terminal_safe(engine_id)
                                );
                                start_inventory_request(&workspace, &tracker, &mut tasks).await;
                            }
                            Err(error) => println!("nexus: {error}"),
                        }
                    }
                    Some("refresh") => {
                        start_inventory_request(&workspace, &tracker, &mut tasks).await;
                    }
                    Some("list") => {
                        for (id, profile) in workspace.engine_profiles() {
                            let selected = if workspace.selected_engine() == Some(id.as_str()) { " *" } else { "" };
                            println!(
                                "{}\t{}{selected}",
                                terminal_safe(id),
                                display_endpoint(&profile.endpoint)
                            );
                        }
                    }
                    Some("quit" | "exit") => break,
                    Some("") | None => {}
                    Some(other) => println!("unknown command: {other}"),
                }
                print!("nexus> ");
                io::stdout().flush()?;
            }
            Some(completion) = tasks.join_next(), if !tasks.is_empty() => {
                if let Some(result) = current_result(&tracker, completion?) {
                    println!();
                    match result {
                        Ok(inventory) => print_inventory(&inventory),
                        Err(error) => println!("nexus: {error}"),
                    }
                    print!("nexus> ");
                    io::stdout().flush()?;
                }
            }
        }
    }
    cancel_inventory(&mut tasks).await;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use tokio::sync::oneshot;

    #[tokio::test]
    async fn cancellation_drops_in_flight_fetch_before_returning() {
        let mut tasks = JoinSet::new();
        let tracker = RequestTracker::default();
        tracker.select_engine("docker");
        let (started, ready) = oneshot::channel();
        let (release, blocked) = oneshot::channel();
        tasks.spawn(fetch_inventory(
            tracker.begin_request().unwrap(),
            move |id| async move {
                started.send(()).unwrap();
                blocked.await.unwrap();
                Ok(inventory(&id))
            },
        ));
        ready.await.unwrap();
        tracker.select_engine("kiri");
        tokio::time::timeout(
            std::time::Duration::from_secs(2),
            cancel_inventory(&mut tasks),
        )
        .await
        .unwrap();
        assert!(tasks.is_empty());
        assert!(release.send(()).is_err());
    }

    fn inventory(engine_id: &str) -> Inventory {
        Inventory {
            workspace: "cli-test".into(),
            engine_id: engine_id.into(),
            endpoint: "simulated".into(),
            client_api_version: "1.41".into(),
            server_version: "test".into(),
            server_api_version: "1.41".into(),
            containers: Vec::new(),
        }
    }

    #[tokio::test]
    async fn cli_discards_inventory_that_finishes_after_engine_switch() {
        let tracker = RequestTracker::default();
        tracker.select_engine("docker");
        let token = tracker.begin_request().unwrap();
        let (started_tx, started_rx) = oneshot::channel();
        let (release_tx, release_rx) = oneshot::channel();
        let pending = tokio::spawn(async move {
            fetch_inventory(token, move |engine_id| async move {
                started_tx.send(()).unwrap();
                release_rx.await.unwrap();
                Ok(inventory(&engine_id))
            })
            .await
        });

        started_rx.await.unwrap();
        tracker.select_engine("kiri");
        release_tx.send(()).unwrap();
        let completion = pending.await.unwrap();
        assert!(current_result(&tracker, completion).is_none());
    }

    #[tokio::test]
    async fn cli_keeps_inventory_for_current_engine() {
        let tracker = RequestTracker::default();
        tracker.select_engine("kiri");
        let token = tracker.begin_request().unwrap();

        let completion =
            fetch_inventory(token, |engine_id| async move { Ok(inventory(&engine_id)) }).await;
        let result = current_result(&tracker, completion).unwrap().unwrap();

        assert_eq!(result.engine_id, "kiri");
    }
}
