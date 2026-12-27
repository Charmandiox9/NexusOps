use nexus_core::{Workspace, actions, inspect, logs};
use std::io::{self, IsTerminal, Write};

pub const USAGE: &str = "usage: nexus containers list|interactive|projects <workspace>\n       nexus containers inspect|start|stop|restart <workspace> <full-id>\n       nexus containers logs <workspace> <full-id> [--tail 0..5000] [--follow]";

pub async fn run(command: &str, args: Vec<String>) -> Result<(), Box<dyn std::error::Error>> {
    let Some((path, rest)) = args.split_first() else {
        return Err(USAGE.into());
    };
    let ws = Workspace::open(path)?;
    match (command, rest) {
        ("projects", []) => {
            let inventory = ws.inventory(None).await?;
            println!("PROJECT\tSERVICE\tID\tNAME\tSTATE");
            for ((project, service), rows) in inventory.projects() {
                for row in rows {
                    let field = |s: &str| s.replace(char::is_control, " ");
                    println!(
                        "{}\t{}\t{}\t{}\t{}",
                        field(project),
                        field(service),
                        field(&row.id),
                        field(&row.name),
                        field(&row.state)
                    );
                }
            }
        }
        ("inspect", [id]) => print!("{}", inspect::inspect(&ws, id).await?.render()),
        ("logs", [id, flags @ ..]) => {
            let mut tail = None;
            let mut follow = false;
            let mut options = flags.iter();
            while let Some(flag) = options.next() {
                match flag.as_str() {
                    "--follow" if !follow => follow = true,
                    "--tail" if tail.is_none() => {
                        let n = options.next().ok_or(USAGE)?.parse::<u32>()?;
                        if n > 5000 {
                            return Err(USAGE.into());
                        }
                        tail = Some(n);
                    }
                    _ => return Err(USAGE.into()),
                }
            }
            let mut stdout = io::stdout().lock();
            tokio::select! {
                result = logs::logs(&ws, id, tail.unwrap_or(100), follow, |s| {
                    stdout.write_all(s.as_bytes())?;
                    stdout.flush()
                }) => result?,
                result = tokio::signal::ctrl_c() => result?,
            }
        }
        ("start" | "stop" | "restart", [id]) => {
            let challenge = actions::challenge(&ws, command, id)?;
            if !io::stdin().is_terminal() || !io::stderr().is_terminal() {
                return Err("interactive terminal required for confirmation".into());
            }
            eprintln!(
                "Type the exact line below to confirm, or press Enter to cancel:\n{challenge}"
            );
            let mut answer = String::new();
            io::stdin().read_line(&mut answer)?;
            let confirmation = answer.trim_end_matches(['\r', '\n']);
            if confirmation != challenge {
                return Err("cancelled".into());
            }
            actions::execute(&ws, command, id, confirmation).await?;
            println!("Engine accepted {command} for {id}");
        }
        _ => return Err(USAGE.into()),
    }
    Ok(())
}
