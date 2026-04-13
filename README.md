# signage-rs

A Rust digital signage management platform for LG WebOS TVs. This repo contains
the **transport foundation**: a TLS-secured control-plane that a fleet of
on-prem agents dials into over WebSocket. Agents accept commands and translate
them into LG WebOS TV control calls via the [`lgtv`](../lgtv-rs) crate.

The slide editor UI and the TV-side player are a **sibling sub-project** and
live outside this repo; the control-plane exposes clean router extension
points (`src/main.rs`) where those pieces will mount their own routes later.

## Architecture

Three crates in a Cargo workspace:

- `protocol` — serde-tagged `AgentMessage` / `ControlMessage` / `CommandKind`
  types exchanged over the WebSocket. Pure data, unit-tested round-trips.
- `agent` — on-prem binary. Reads `agent.toml`, dials the control-plane over
  `wss://` with a bearer token, maintains the session with heartbeat and
  exponential-backoff reconnect, and routes `Command` frames to LG TVs.
- `control-plane` — `axum` + `axum-server` TLS server. Accepts agent WS
  upgrades, fans REST `POST /api/command` requests into the correct agent
  session via `oneshot` correlation, and tracks sessions in a `dashmap`.

## Quick start

```sh
./scripts/gen-dev-certs.sh

# copy + tweak the example configs
cp examples/control-plane.toml control-plane.toml
cp examples/agent.toml agent.toml

# terminal 1
cargo run -p control-plane -- --config control-plane.toml

# terminal 2
cargo run -p agent -- --config agent.toml

# terminal 3
curl -k -X POST https://localhost:8443/api/command \
  -H 'content-type: application/json' \
  -d '{"agent_id":"office-a","kind":"Ping"}'
```

A successful `Ping` returns `{"status":"ok","result":{"pong":true}}`.

## Layout

```
crates/protocol       shared wire types
crates/agent          on-prem binary (WS client, talks to lgtv TVs)
crates/control-plane  cloud/HQ server (WS upgrade + REST)
examples/             starter configs
scripts/              dev cert generator
```
