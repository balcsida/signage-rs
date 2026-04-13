use anyhow::{Context, Result};
use clap::Parser;
use futures_util::{SinkExt, StreamExt};
use protocol::{AgentMessage, CommandKind, ControlMessage};
use rand::Rng;
use serde::Deserialize;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Mutex;
use tokio_tungstenite::tungstenite::client::IntoClientRequest;
use tokio_tungstenite::tungstenite::protocol::Message;
use tokio_tungstenite::Connector;
use tracing::{error, info, warn};

#[derive(Debug, Parser)]
#[command(name = "agent", version)]
struct Cli {
    /// Path to agent.toml
    #[arg(long, default_value = "./agent.toml")]
    config: PathBuf,
}

#[derive(Debug, Deserialize, Clone)]
struct DeviceCfg {
    id: String,
    host: String,
    #[serde(default)]
    mac: Option<String>,
    client_key: String,
    #[serde(default = "default_ssl")]
    ssl: bool,
}

fn default_ssl() -> bool {
    true
}

#[derive(Debug, Deserialize, Clone)]
struct AgentCfg {
    control_plane_url: String,
    agent_id: String,
    token: String,
    #[serde(default)]
    ca_cert_path: Option<PathBuf>,
    #[serde(default)]
    devices: Vec<DeviceCfg>,
}

type DeviceMap = Arc<Mutex<HashMap<String, lgtv::LgtvRemote>>>;

#[tokio::main]
async fn main() -> Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();

    let cli = Cli::parse();
    let cfg_raw = std::fs::read_to_string(&cli.config)
        .with_context(|| format!("reading config {}", cli.config.display()))?;
    let cfg: AgentCfg = toml::from_str(&cfg_raw).context("parsing agent.toml")?;

    // Build (but don't connect) devices. We connect lazily on first command
    // so an offline TV doesn't prevent the agent from joining the control-plane.
    let mut devs = HashMap::new();
    for d in &cfg.devices {
        match lgtv::LgtvRemote::new(
            &d.id,
            Some(&d.host),
            d.mac.as_deref(),
            Some(&d.client_key),
            None,
            d.ssl,
        ) {
            Ok(remote) => {
                devs.insert(d.id.clone(), remote);
            }
            Err(e) => warn!(device = %d.id, error = %e, "skipping device (init failed)"),
        }
    }
    let devices: DeviceMap = Arc::new(Mutex::new(devs));

    let mut backoff_ms: u64 = 1000;
    loop {
        match run_once(&cfg, devices.clone()).await {
            Ok(()) => {
                info!("control-plane connection closed cleanly, reconnecting");
                backoff_ms = 1000;
            }
            Err(e) => error!(error = ?e, "control-plane connection failed"),
        }
        let jitter: u64 = rand::thread_rng().gen_range(0..500);
        let wait = backoff_ms + jitter;
        info!(wait_ms = wait, "reconnecting after backoff");
        tokio::time::sleep(Duration::from_millis(wait)).await;
        backoff_ms = (backoff_ms * 2).min(30_000);
    }
}

fn build_tls_connector(ca_cert_path: Option<&PathBuf>) -> Result<Connector> {
    let mut roots = rustls::RootCertStore::empty();

    // webpki-roots
    roots.extend(webpki_roots::TLS_SERVER_ROOTS.iter().cloned());

    // OS native certs (best effort)
    if let Ok(native) = rustls_native_certs::load_native_certs() {
        for cert in native {
            let _ = roots.add(cert);
        }
    }

    // If a user CA is provided, collect its certs so we can pin them via a
    // custom verifier (this handles self-signed end-entity dev certs which
    // rustls otherwise rejects as `CaUsedAsEndEntity`).
    let pinned: Option<Vec<rustls_pki_types::CertificateDer<'static>>> =
        if let Some(path) = ca_cert_path {
            let data = std::fs::read(path)
                .with_context(|| format!("reading ca cert {}", path.display()))?;
            let mut rd = &data[..];
            let mut certs = Vec::new();
            for pem in rustls_pemfile::certs(&mut rd) {
                certs.push(pem.context("parsing ca cert PEM")?);
            }
            Some(certs)
        } else {
            None
        };

    let builder = rustls::ClientConfig::builder();

    let cfg = if let Some(pinned) = pinned {
        builder
            .dangerous()
            .with_custom_certificate_verifier(Arc::new(PinnedVerifier { pinned }))
            .with_no_client_auth()
    } else {
        builder
            .with_root_certificates(roots)
            .with_no_client_auth()
    };

    Ok(Connector::Rustls(Arc::new(cfg)))
}

/// A verifier that trusts any TLS server whose leaf cert bytes exactly
/// match one of a pinned set of certificates. Used for dev self-signed
/// certs (`ca_cert_path` in `agent.toml`).
#[derive(Debug)]
struct PinnedVerifier {
    pinned: Vec<rustls_pki_types::CertificateDer<'static>>,
}

impl rustls::client::danger::ServerCertVerifier for PinnedVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &rustls_pki_types::CertificateDer<'_>,
        _intermediates: &[rustls_pki_types::CertificateDer<'_>],
        _server_name: &rustls_pki_types::ServerName<'_>,
        _ocsp_response: &[u8],
        _now: rustls_pki_types::UnixTime,
    ) -> std::result::Result<rustls::client::danger::ServerCertVerified, rustls::Error> {
        if self.pinned.iter().any(|p| p.as_ref() == end_entity.as_ref()) {
            Ok(rustls::client::danger::ServerCertVerified::assertion())
        } else {
            Err(rustls::Error::General("pinned cert mismatch".into()))
        }
    }

    fn verify_tls12_signature(
        &self,
        _message: &[u8],
        _cert: &rustls_pki_types::CertificateDer<'_>,
        _dss: &rustls::DigitallySignedStruct,
    ) -> std::result::Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }

    fn verify_tls13_signature(
        &self,
        _message: &[u8],
        _cert: &rustls_pki_types::CertificateDer<'_>,
        _dss: &rustls::DigitallySignedStruct,
    ) -> std::result::Result<rustls::client::danger::HandshakeSignatureValid, rustls::Error> {
        Ok(rustls::client::danger::HandshakeSignatureValid::assertion())
    }

    fn supported_verify_schemes(&self) -> Vec<rustls::SignatureScheme> {
        use rustls::SignatureScheme::*;
        vec![
            RSA_PKCS1_SHA256,
            RSA_PKCS1_SHA384,
            RSA_PKCS1_SHA512,
            ECDSA_NISTP256_SHA256,
            ECDSA_NISTP384_SHA384,
            ECDSA_NISTP521_SHA512,
            RSA_PSS_SHA256,
            RSA_PSS_SHA384,
            RSA_PSS_SHA512,
            ED25519,
        ]
    }
}

async fn run_once(cfg: &AgentCfg, devices: DeviceMap) -> Result<()> {
    let connector = build_tls_connector(cfg.ca_cert_path.as_ref())?;

    let mut request = cfg
        .control_plane_url
        .clone()
        .into_client_request()
        .context("invalid control_plane_url")?;
    request.headers_mut().insert(
        "Authorization",
        format!("Bearer {}", cfg.token).parse().unwrap(),
    );
    request.headers_mut().insert(
        "X-Agent-Id",
        cfg.agent_id.parse().unwrap(),
    );

    info!(url = %cfg.control_plane_url, "connecting to control-plane");
    let (ws, _resp) = tokio_tungstenite::connect_async_tls_with_config(
        request,
        None,
        false,
        Some(connector),
    )
    .await
    .context("ws connect")?;
    info!("connected");

    let (mut tx, mut rx) = ws.split();

    // Send Hello
    let hello = protocol::encode(&AgentMessage::Hello {
        agent_id: cfg.agent_id.clone(),
        version: env!("CARGO_PKG_VERSION").to_string(),
    })?;
    tx.send(Message::Text(hello)).await?;

    let tx = Arc::new(Mutex::new(tx));

    // 90s idle timeout: if no frame in 90s, return Ok to trigger reconnect
    loop {
        let next = tokio::time::timeout(Duration::from_secs(90), rx.next()).await;
        let msg = match next {
            Err(_) => {
                warn!("no frame in 90s, reconnecting");
                return Ok(());
            }
            Ok(None) => return Ok(()),
            Ok(Some(Err(e))) => return Err(e.into()),
            Ok(Some(Ok(m))) => m,
        };

        match msg {
            Message::Text(text) => {
                let parsed: ControlMessage = match protocol::decode(&text) {
                    Ok(v) => v,
                    Err(e) => {
                        warn!(error = %e, payload = %text, "bad frame");
                        continue;
                    }
                };
                handle_control(parsed, tx.clone(), devices.clone()).await;
            }
            Message::Ping(p) => {
                let mut t = tx.lock().await;
                let _ = t.send(Message::Pong(p)).await;
            }
            Message::Close(_) => return Ok(()),
            _ => {}
        }
    }
}

async fn handle_control(
    msg: ControlMessage,
    tx: Arc<Mutex<futures_util::stream::SplitSink<
        tokio_tungstenite::WebSocketStream<
            tokio_tungstenite::MaybeTlsStream<tokio::net::TcpStream>,
        >,
        Message,
    >>>,
    devices: DeviceMap,
) {
    match msg {
        ControlMessage::Welcome { session_id } => {
            info!(session_id, "welcomed");
        }
        ControlMessage::Ping => {
            let out = protocol::encode(&AgentMessage::Pong).unwrap();
            let mut t = tx.lock().await;
            let _ = t.send(Message::Text(out)).await;
        }
        ControlMessage::Command { cmd_id, kind, .. } => {
            let result = execute(kind, devices).await;
            let frame = protocol::encode(&AgentMessage::CommandResult {
                cmd_id,
                result,
            })
            .unwrap();
            let mut t = tx.lock().await;
            let _ = t.send(Message::Text(frame)).await;
        }
    }
}

async fn execute(
    kind: CommandKind,
    devices: DeviceMap,
) -> Result<serde_json::Value, String> {
    match kind {
        CommandKind::Ping => Ok(serde_json::json!({"pong": true})),
        CommandKind::PowerOff { device_id } => {
            let mut map = devices.lock().await;
            let r = map
                .get_mut(&device_id)
                .ok_or_else(|| format!("unknown device_id {device_id}"))?;
            r.connect().await.map_err(|e| e.to_string())?;
            r.off().await.map_err(|e| e.to_string())
        }
        CommandKind::SetVolume { device_id, level } => {
            let mut map = devices.lock().await;
            let r = map
                .get_mut(&device_id)
                .ok_or_else(|| format!("unknown device_id {device_id}"))?;
            r.connect().await.map_err(|e| e.to_string())?;
            r.set_volume(level as u32).await.map_err(|e| e.to_string())
        }
        CommandKind::GetVolume { device_id } => {
            let mut map = devices.lock().await;
            let r = map
                .get_mut(&device_id)
                .ok_or_else(|| format!("unknown device_id {device_id}"))?;
            r.connect().await.map_err(|e| e.to_string())?;
            r.audio_volume().await.map_err(|e| e.to_string())
        }
    }
}
