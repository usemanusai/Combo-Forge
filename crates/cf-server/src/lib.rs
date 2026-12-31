use axum::extract::{Path as AxPath, Query, State};
use axum::http::{HeaderMap, StatusCode};
use axum::routing::{get, post};
use axum::{Json, Router};
use cf_core::config::Config;
use cf_core::ports::pick_free_port_on;
use cf_core::{CfError, Result};
use cf_pipeline::runner::run_once_with_cancel;
use cf_pipeline::RunRequest;
use cf_store::Store;
use serde::Deserialize;
use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::Mutex as AsyncMutex;

pub struct ActiveRun {
    pub label: String,
    pub cancel: Arc<AtomicBool>,
}

pub struct ServerState {
    pub cfg: Arc<Config>,
    pub store: Arc<Store>,
    pub active: AsyncMutex<Option<ActiveRun>>,
    pub port: u16,
}

fn check_auth(st: &ServerState, headers: &HeaderMap) -> std::result::Result<(), StatusCode> {
    match &st.cfg.server.token {
        None => Ok(()),
        Some(tok) => {
            let got = headers
                .get("authorization")
                .and_then(|v| v.to_str().ok())
                .map(|v| v.strip_prefix("Bearer ").unwrap_or(v).to_string());
            match got {
                Some(g) if g == *tok => Ok(()),
                _ => Err(StatusCode::UNAUTHORIZED),
            }
        }
    }
}

async fn health(State(st): State<Arc<ServerState>>) -> Json<Value> {
    Json(json!({"status": "ok", "version": cf_core::VERSION, "port": st.port}))
}

async fn api_status(State(st): State<Arc<ServerState>>, headers: HeaderMap) -> std::result::Result<Json<Value>, StatusCode> {
    check_auth(&st, &headers)?;
    let (pending, done, failed) = st.store.inbox_counts().unwrap_or((0, 0, 0));
    let creds = st.store.total_credentials().unwrap_or(0);
    let runs = st.store.total_runs().unwrap_or(0);
    let last = st.store.runs(5).unwrap_or_default();
    Ok(Json(json!({
        "pending_inbox": pending,
        "inbox_done": done,
        "inbox_failed": failed,
        "credentials": creds,
        "runs": runs,
        "last_runs": last,
    })))
}

async fn api_runs(
    State(st): State<Arc<ServerState>>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> std::result::Result<Json<Value>, StatusCode> {
    check_auth(&st, &headers)?;
    let limit = q.get("limit").and_then(|v| v.parse().ok()).unwrap_or(20);
    let runs = st.store.runs(limit).map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(json!({"runs": runs})))
}

async fn api_run_detail(
    State(st): State<Arc<ServerState>>,
    headers: HeaderMap,
    AxPath(id): AxPath<i64>,
) -> std::result::Result<Json<Value>, StatusCode> {
    check_auth(&st, &headers)?;
    let run = st
        .store
        .run_by_id(id)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?
        .ok_or(StatusCode::NOT_FOUND)?;
    let creds = st
        .store
        .query_credentials_by_run(id, 10_000, 0, None)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    let rows: Vec<Value> = creds
        .into_iter()
        .map(|c| json!({"login": c.login, "password": c.password, "strength": c.strength}))
        .collect();
    Ok(Json(json!({"run": run, "credentials": rows})))
}

async fn api_credentials(
    State(st): State<Arc<ServerState>>,
    headers: HeaderMap,
    Query(q): Query<HashMap<String, String>>,
) -> std::result::Result<Json<Value>, StatusCode> {
    check_auth(&st, &headers)?;
    let limit = q.get("limit").and_then(|v| v.parse().ok()).unwrap_or(100);
    let offset = q.get("offset").and_then(|v| v.parse().ok()).unwrap_or(0);
    let needle = q.get("q").map(|s| s.as_str());
    let rows = st
        .store
        .query_credentials(limit, offset, needle)
        .map_err(|_| StatusCode::INTERNAL_SERVER_ERROR)?;
    Ok(Json(json!({"count": rows.len(), "credentials": rows})))
}

#[derive(Deserialize)]
struct RunBody {
    inputs: Vec<String>,
    label: Option<String>,
    output: Option<String>,
}

async fn api_run(
    State(st): State<Arc<ServerState>>,
    headers: HeaderMap,
    Json(body): Json<RunBody>,
) -> std::result::Result<Json<Value>, (StatusCode, Json<Value>)> {
    check_auth(&st, &headers).map_err(|c| (c, Json(json!({"error": "unauthorized"}))))?;
    if body.inputs.is_empty() {
        return Err((StatusCode::BAD_REQUEST, Json(json!({"error": "inputs is required"}))));
    }
    let label = body.label.unwrap_or_else(|| "api-run".to_string());
    let cancel = Arc::new(AtomicBool::new(false));
    {
        let mut active = st.active.lock().await;
        if active.is_some() {
            return Err((StatusCode::CONFLICT, Json(json!({"error": "a run is already active"}))));
        }
        *active = Some(ActiveRun { label: label.clone(), cancel: cancel.clone() });
    }
    let req = RunRequest {
        label: label.clone(),
        inputs: body.inputs,
        output: body.output.map(std::path::PathBuf::from),
        format: None,
        resume: false,
        record_store: true,
        cancelled_out: None,
    };
    let cfg = st.cfg.clone();
    let store = st.store.clone();
    let state = st.clone();
    let cancel_run = cancel.clone();
    let joined =
        tokio::task::spawn_blocking(move || run_once_with_cancel(cfg, Some(store), req, None, cancel_run)).await;
    {
        let mut active = state.active.lock().await;
        *active = None;
    }
    match joined {
        Ok(Ok(rep)) => Ok(Json(json!({
            "ok": true,
            "run_id": rep.run_id,
            "label": rep.label,
            "output_lines": rep.stats.output_lines,
            "input_lines": rep.stats.total_input,
            "duplicates_removed": rep.stats.duplicates_removed,
            "elapsed_ms": rep.stats.elapsed_ms,
            "cancelled": rep.cancelled,
        }))),
        Ok(Err(e)) => Err((StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"error": e.to_string()})))),
        Err(e) => Err((StatusCode::INTERNAL_SERVER_ERROR, Json(json!({"error": e.to_string()})))),
    }
}

async fn api_cancel(State(st): State<Arc<ServerState>>, headers: HeaderMap) -> std::result::Result<Json<Value>, StatusCode> {
    check_auth(&st, &headers)?;
    let active = st.active.lock().await;
    match active.as_ref() {
        Some(run) => {
            run.cancel.store(true, Ordering::SeqCst);
            Ok(Json(json!({"ok": true, "cancel": true, "active": true, "label": run.label})))
        }
        None => Ok(Json(json!({
            "ok": true,
            "cancel": false,
            "active": false,
            "message": "no active run"
        }))),
    }
}

fn build_router(state: Arc<ServerState>) -> Router {
    Router::new()
        .route("/health", get(health))
        .route("/api/status", get(api_status))
        .route("/api/runs", get(api_runs))
        .route("/api/runs/{id}", get(api_run_detail))
        .route("/api/credentials", get(api_credentials))
        .route("/api/run", post(api_run))
        .route("/api/cancel", post(api_cancel))
        .with_state(state)
}

pub async fn serve(cfg: Arc<Config>) -> Result<u16> {
    let store = Store::open(&cfg.store.path)?;
    let port = pick_free_port_on(&cfg.server.host, cfg.server.preferred_port)?;
    let state = Arc::new(ServerState {
        cfg: cfg.clone(),
        store,
        active: AsyncMutex::new(None),
        port,
    });
    let app = build_router(state);
    let addr = format!("{}:{}", cfg.server.host, port);
    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .map_err(|e| CfError::Server(format!("bind {addr}: {e}")))?;
    let actual = listener.local_addr().map_err(|e| CfError::Server(e.to_string()))?.port();
    tracing::info!("combo-forge api listening on http://{}:{}", cfg.server.host, actual);
    axum::serve(listener, app).await.map_err(|e| CfError::Server(e.to_string()))?;
    Ok(actual)
}

/// Handle to an API server running on its own thread. Dropping or calling
/// [`ServerHandle::stop`] triggers a graceful shutdown.
pub struct ServerHandle {
    pub host: String,
    pub port: u16,
    stop: Arc<AtomicBool>,
    join: Option<std::thread::JoinHandle<()>>,
}

impl ServerHandle {
    pub fn url(&self) -> String {
        format!("http://{}:{}", self.host, self.port)
    }

    pub fn stop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        if let Some(j) = self.join.take() {
            let _ = j.join();
        }
    }

    pub fn is_running(&self) -> bool {
        self.join.as_ref().map(|j| !j.is_finished()).unwrap_or(false)
    }
}

impl Drop for ServerHandle {
    fn drop(&mut self) {
        self.stop();
    }
}

/// Bind the API server on a free port and serve it on a dedicated thread.
/// Returns once the listener is bound and the router is ready to accept.
pub fn spawn_server(cfg: Arc<Config>) -> Result<ServerHandle> {
    let store = Store::open(&cfg.store.path)?;
    let port = pick_free_port_on(&cfg.server.host, cfg.server.preferred_port)?;
    let addr = format!("{}:{}", cfg.server.host, port);
    let std_listener = std::net::TcpListener::bind(&addr)
        .map_err(|e| CfError::Server(format!("bind {addr}: {e}")))?;
    std_listener
        .set_nonblocking(true)
        .map_err(|e| CfError::Server(format!("nonblocking {addr}: {e}")))?;
    let actual = std_listener
        .local_addr()
        .map_err(|e| CfError::Server(e.to_string()))?
        .port();
    let stop = Arc::new(AtomicBool::new(false));
    let stop_thread = stop.clone();
    let cfg_thread = cfg.clone();
    let host = cfg.server.host.clone();
    let (tx, rx) = std::sync::mpsc::channel::<Result<u16>>();
    let join = std::thread::Builder::new()
        .name("cf-server".into())
        .spawn(move || {
            let rt = match tokio::runtime::Builder::new_multi_thread().enable_all().build() {
                Ok(rt) => rt,
                Err(e) => {
                    let _ = tx.send(Err(CfError::Server(format!("runtime: {e}"))));
                    return;
                }
            };
            rt.block_on(async move {
                let listener = match tokio::net::TcpListener::from_std(std_listener) {
                    Ok(l) => l,
                    Err(e) => {
                        let _ = tx.send(Err(CfError::Server(format!("listener: {e}"))));
                        return;
                    }
                };
                let state = Arc::new(ServerState {
                    cfg: cfg_thread.clone(),
                    store,
                    active: AsyncMutex::new(None),
                    port: actual,
                });
                let app = build_router(state);
                tracing::info!("combo-forge api listening on http://{}:{}", cfg_thread.server.host, actual);
                let _ = tx.send(Ok(actual));
                let stop_loop = stop_thread.clone();
                let shutdown = async move {
                    while !stop_loop.load(Ordering::SeqCst) {
                        tokio::time::sleep(std::time::Duration::from_millis(100)).await;
                    }
                };
                if let Err(e) = axum::serve(listener, app).with_graceful_shutdown(shutdown).await {
                    tracing::error!("api server stopped with error: {e}");
                }
            });
        })
        .map_err(|e| CfError::Server(format!("spawn server thread: {e}")))?;
    match rx.recv() {
        Ok(Ok(port)) => Ok(ServerHandle { host, port, stop, join: Some(join) }),
        Ok(Err(e)) => Err(e),
        Err(e) => Err(CfError::Server(format!("server thread exited: {e}"))),
    }
}
