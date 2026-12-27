use bollard::{Docker, query_parameters::ListContainersOptions};

use serde_json::json;
use std::{env, time::Duration};

fn default_endpoint() -> &'static str {
    if cfg!(windows) {
        "npipe:////./pipe/kiri"
    } else {
        "unix:///run/kiri/docker.sock"
    }
}

#[tokio::main]
async fn main() {
    let mut args = env::args().skip(1);
    let label = args.next().unwrap_or_else(|| "selected".to_owned());
    let endpoint = args.next().unwrap_or_else(|| default_endpoint().to_owned());
    let result = probe(&label, &endpoint).await;
    match result {
        Ok(out) => println!("{}", out),
        Err(error) => {
            println!(
                "{}",
                json!({"label": label, "endpoint": endpoint, "ok": false, "error": error})
            );
            std::process::exit(1);
        }
    }
}

async fn probe(label: &str, endpoint: &str) -> Result<serde_json::Value, String> {
    let client = Docker::connect_with_local(
        endpoint,
        10,
        &bollard::ClientVersion {
            major_version: 1,
            minor_version: 41,
        },
    )
    .map_err(|e| format!("connect: {e}"))?
    .with_timeout(Duration::from_secs(15))
    .negotiate_version()
    .await
    .map_err(|e| format!("version negotiation: {e}"))?;

    let info = client
        .version()
        .await
        .map_err(|e| format!("version: {e}"))?;
    let containers = client
        .list_containers(Some(ListContainersOptions {
            all: true,
            ..Default::default()
        }))
        .await
        .map_err(|e| format!("container list: {e}"))?;

    let ids: Vec<_> = containers.iter().filter_map(|c| c.id.as_deref()).collect();
    Ok(json!({
        "label": label,
        "endpoint": endpoint,
        "ok": true,
        "client_api_version": client.client_version().to_string(),
        "server_version": info.version,
        "server_api_version": info.api_version,
        "minimum_api_version": info.min_api_version,
        "container_count": ids.len(),
        "container_ids": ids,
    }))
}
