mod advice;
mod config;
mod history;
mod live;
mod lookup;
mod sim;

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use tokio::sync::broadcast;

use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Json, State,
    },
    http::header,
    response::{IntoResponse, Response},
    routing::{get, post},
    Router,
};
use serde_json::{json, Value};

const INDEX_HTML: &str = include_str!("../static/index.html");
const STYLE_CSS: &str = include_str!("../static/style.css");
const APP_JS: &str = include_str!("../static/app.js");
const THREE_JS: &str = include_str!("../static/vendor/three.module.js");
const EARTH_JPG: &[u8] = include_bytes!("../static/textures/earth_atmos_2048.jpg");
const LIGHTS_PNG: &[u8] = include_bytes!("../static/textures/earth_lights_2048.png");

#[derive(Clone)]
struct AppState {
    tx: broadcast::Sender<String>,
    sim: Arc<Mutex<sim::Sim>>,
    cfg: Arc<Mutex<config::Config>>,
    live: Arc<Mutex<live::LiveState>>,
    history: history::History,
}

fn asset(content_type: &'static str, body: &'static [u8]) -> Response {
    (
        [
            (header::CONTENT_TYPE, content_type),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body,
    )
        .into_response()
}

fn json_resp(v: Value) -> Response {
    (
        [
            (header::CONTENT_TYPE, "application/json; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        v.to_string(),
    )
        .into_response()
}

async fn index() -> Response {
    asset("text/html; charset=utf-8", INDEX_HTML.as_bytes())
}
async fn style() -> Response {
    asset("text/css; charset=utf-8", STYLE_CSS.as_bytes())
}
async fn app_js() -> Response {
    asset("text/javascript; charset=utf-8", APP_JS.as_bytes())
}
async fn three_js() -> Response {
    asset("text/javascript; charset=utf-8", THREE_JS.as_bytes())
}
async fn earth_jpg() -> Response {
    asset("image/jpeg", EARTH_JPG)
}
async fn lights_png() -> Response {
    asset("image/png", LIGHTS_PNG)
}

async fn api_stats(State(state): State<AppState>) -> Response {
    let body = {
        let mut sim = state.sim.lock().unwrap();
        format!("{{\"type\":\"stats\",\"stats\":{{{}}}}}", sim.stats_body())
    };
    (
        [
            (header::CONTENT_TYPE, "application/json"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body,
    )
        .into_response()
}

fn live_status_json(state: &AppState) -> Value {
    let ls = state.live.lock().unwrap();
    json!({
        "provider": ls.provider,
        "ok": ls.last_ok.is_some() && ls.last_error.is_none(),
        "error": ls.last_error,
        "iocs": ls.buffer.len(),
        "seen": ls.seen,
        "lastFetch": live::unix_secs(ls.last_ok),
        "fetching": ls.fetching
    })
}

async fn api_config_get(State(state): State<AppState>) -> Response {
    let c = state.cfg.lock().unwrap().clone();
    let countries: Vec<Value> = sim::COUNTRIES.iter().map(|c| json!({ "cc": c.cc, "name": c.name })).collect();
    json_resp(json!({
        "providers": [
            {
                "id": "feodo",
                "name": "Feodo Tracker",
                "org": "abuse.ch",
                "needsKey": false,
                "url": "https://feodotracker.abuse.ch/",
                "desc": "Server C2 botnet & malware (IP, port, negara, keluarga malware). Publik, tanpa API key."
            },
            {
                "id": "abuseipdb",
                "name": "AbuseIPDB Blacklist",
                "org": "AbuseIPDB",
                "needsKey": true,
                "url": "https://www.abuseipdb.com/api",
                "desc": "Host berbahaya dengan confidence tinggi (≥ 90). Butuh API key gratis (1.000 cek/hari)."
            }
        ],
        "config": c.public_json(),
        "countries": countries,
        "live": live_status_json(&state)
    }))
}

async fn api_config_post(State(state): State<AppState>, Json(body): Json<Value>) -> Response {
    let res = {
        let mut c = state.cfg.lock().unwrap();
        c.apply(&body).map(|_| c.clone())
    };
    match res {
        Ok(newc) => {
            newc.save();
            {
                let mut ls = state.live.lock().unwrap();
                ls.reset();
            }
            json_resp(json!({ "ok": true, "config": newc.public_json() }))
        }
        Err(e) => json_resp(json!({ "ok": false, "error": e })),
    }
}

async fn api_test(State(state): State<AppState>, Json(body): Json<Value>) -> Response {
    let provider = body.get("provider").and_then(|x| x.as_str()).unwrap_or("feodo").to_string();
    let body_key = body.get("apiKey").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
    let key = if provider == "abuseipdb" {
        if !body_key.is_empty() {
            body_key
        } else {
            state.cfg.lock().unwrap().api_key.clone()
        }
    } else {
        String::new()
    };
    let prov = provider.clone();
    let res = tokio::task::spawn_blocking(move || live::fetch(&prov, &key))
        .await
        .unwrap_or_else(|e| Err(format!("task error: {e}")));
    match res {
        Ok(iocs) => json_resp(json!({
            "ok": true,
            "provider": provider,
            "count": iocs.len(),
            "sample": live::iocs_json(&iocs, 4)
        })),
        Err(e) => json_resp(json!({ "ok": false, "provider": provider, "error": e })),
    }
}

async fn api_recommendations(State(state): State<AppState>) -> Response {
    let body = {
        let mut sim = state.sim.lock().unwrap();
        sim.recommendations_json()
    };
    (
        [
            (header::CONTENT_TYPE, "application/json; charset=utf-8"),
            (header::CACHE_CONTROL, "no-store"),
        ],
        body,
    )
        .into_response()
}

async fn api_history(State(state): State<AppState>, Json(body): Json<Value>) -> Response {
    let target = body.get("target").and_then(|x| x.as_str()).map(|s| {
        if s == "GLOBAL" || s.is_empty() { None } else { Some(s.to_string()) }
    }).flatten();
    let date = body.get("date").and_then(|x| x.as_str()).map(|s| {
        if s.is_empty() { None } else { Some(s.to_string()) }
    }).flatten();
    let input = body.get("input").and_then(|x| x.as_str()).map(|s| {
        if s.is_empty() { None } else { Some(s.to_string()) }
    }).flatten();
    let target_ref = target.as_deref();
    let date_ref = date.as_deref();
    let input_ref = input.as_deref();
    json_resp(state.history.query_json(target_ref, date_ref, input_ref))
}

async fn api_lookup(State(state): State<AppState>, Json(body): Json<Value>) -> Response {
    let input: String = body.get("input").and_then(|x| x.as_str()).unwrap_or("").trim().chars().take(2048).collect();
    if input.is_empty() {
        return json_resp(json!({ "ok": false, "error": "Masukkan IP, domain, atau URL yang ingin dicek." }));
    }
    let cfg = state.cfg.lock().unwrap().clone();
    let res = tokio::task::spawn_blocking(move || lookup::lookup(&input, &cfg)).await;
    match res {
        Ok(v) => json_resp(v),
        Err(e) => json_resp(json!({ "ok": false, "error": format!("lookup error: {e}") })),
    }
}

async fn ws_handler(ws: WebSocketUpgrade, State(state): State<AppState>) -> Response {
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

async fn handle_socket(mut socket: WebSocket, state: AppState) {
    let mut rx = state.tx.subscribe();

    let hello = {
        let mut sim = state.sim.lock().unwrap();
        format!("{{\"type\":\"hello\",\"stats\":{{{}}}}}", sim.stats_body())
    };
    if socket.send(Message::Text(hello)).await.is_err() {
        return;
    }

    loop {
        tokio::select! {
            msg = rx.recv() => {
                match msg {
                    Ok(text) => {
                        if socket.send(Message::Text(text)).await.is_err() {
                            break;
                        }
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
            incoming = socket.recv() => {
                match incoming {
                    Some(Ok(Message::Close(_))) | None => break,
                    Some(Err(_)) => break,
                    _ => {}
                }
            }
        }
    }
}

#[tokio::main]
async fn main() {
    let port: u16 = std::env::var("PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(8787);

    let cfg = Arc::new(Mutex::new(config::Config::load()));
    let live_state = Arc::new(Mutex::new(live::LiveState::new()));
    let (tx, _) = broadcast::channel::<String>(512);
    let sim = Arc::new(Mutex::new(sim::Sim::new()));
    let history = Arc::new(history::History::new());
    sim::spawn(tx.clone(), sim.clone(), cfg.clone(), live_state.clone(), history.clone());

    let start_mode = cfg.lock().unwrap().mode.clone();
    let start_provider = cfg.lock().unwrap().provider.clone();

    let state = AppState { tx, sim, cfg, live: live_state, history: (*history).clone() };

    let app = Router::new()
        .route("/", get(index))
        .route("/index.html", get(index))
        .route("/style.css", get(style))
        .route("/app.js", get(app_js))
        .route("/vendor/three.module.js", get(three_js))
        .route("/textures/earth_atmos_2048.jpg", get(earth_jpg))
        .route("/textures/earth_lights_2048.png", get(lights_png))
        .route("/api/stats", get(api_stats))
        .route("/api/config", get(api_config_get).post(api_config_post))
        .route("/api/test", post(api_test))
        .route("/api/recommendations", get(api_recommendations))
        .route("/api/lookup", post(api_lookup))
        .route("/api/history", post(api_history))
        .route("/ws", get(ws_handler))
        .with_state(state);

    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let listener = match tokio::net::TcpListener::bind(addr).await {
        Ok(l) => l,
        Err(e) => {
            eprintln!("[SENTINEL] failed to bind {addr}: {e}");
            std::process::exit(1);
        }
    };

    println!("SENTINEL // GLOBAL CYBER THREAT GRID");
    println!("  uplink   : http://{addr}");
    println!("  websocket: ws://{addr}/ws");
    if start_mode == "live" {
        println!("  feed     : LIVE ({start_provider})");
    } else {
        println!("  feed     : simulated SIGINT stream (atur ke LIVE lewat menu DATA SOURCE)");
    }
    let _ = axum::serve(listener, app).await;
}
