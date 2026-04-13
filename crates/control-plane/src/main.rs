mod api;
mod state;
mod tls;
mod transport;

use anyhow::{Context, Result};
use axum::Router;
use clap::Parser;
use serde::Deserialize;
use state::AppState;
use std::collections::HashMap;
use std::net::SocketAddr;
use std::path::PathBuf;
use tracing::info;

#[derive(Debug, Parser)]
#[command(name = "control-plane", version)]
struct Cli {
    #[arg(long, default_value = "./control-plane.toml")]
    config: PathBuf,
}

#[derive(Debug, Deserialize)]
struct AgentEntry {
    id: String,
    token: String,
}

#[derive(Debug, Deserialize)]
struct Config {
    listen_addr: SocketAddr,
    cert_path: PathBuf,
    key_path: PathBuf,
    #[serde(default)]
    agents: Vec<AgentEntry>,
}

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info,control_plane=debug")),
        )
        .init();

    let cli = Cli::parse();
    let cfg_raw = std::fs::read_to_string(&cli.config)
        .with_context(|| format!("reading config {}", cli.config.display()))?;
    let cfg: Config = toml::from_str(&cfg_raw).context("parsing control-plane.toml")?;

    let tokens: HashMap<String, String> = cfg
        .agents
        .into_iter()
        .map(|a| (a.id, a.token))
        .collect();
    let state = AppState::new(tokens);

    let tls_cfg = tls::load_tls(&cfg.cert_path, &cfg.key_path).await?;

    let app: Router = Router::new()
        .merge(transport::router(state.clone()))
        .merge(api::router(state.clone()));
    // TODO: .merge(slides::router(state.clone())) — added by slide-editor integration
    // TODO: .merge(player::router(state.clone())) — added by slide-editor integration

    info!(addr = %cfg.listen_addr, "starting TLS server");
    axum_server::bind_rustls(cfg.listen_addr, tls_cfg)
        .serve(app.into_make_service())
        .await
        .context("server error")?;

    Ok(())
}
