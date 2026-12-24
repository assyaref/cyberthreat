use crate::sim;
use serde_json::{json, Value};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

#[derive(Clone)]
pub struct LiveIoc {
    pub cc: String,
    pub ip: String,
    pub port: u16,
    pub proto: String,
    pub vector_idx: usize,
    pub sev: u8,
    pub note: String,
    pub source: String,
}

pub struct LiveState {
    pub buffer: Vec<LiveIoc>,
    pub last_attempt: Option<Instant>,
    pub last_ok: Option<SystemTime>,
    pub last_error: Option<String>,
    pub fetching: bool,
    pub provider: String,
    pub seen: usize,
    pub generation: u64,
}

impl LiveState {
    pub fn new() -> Self {
        LiveState {
            buffer: Vec::new(),
            last_attempt: None,
            last_ok: None,
            last_error: None,
            fetching: false,
            provider: "feodo".into(),
            seen: 0,
            generation: 0,
        }
    }

    pub fn reset(&mut self) {
        self.buffer.clear();
        self.last_attempt = None;
        self.last_ok = None;
        self.last_error = None;
        self.seen = 0;
        self.generation = self.generation.wrapping_add(1);
    }
}

pub fn agent(timeout_secs: u64) -> ureq::Agent {
    let mut b = ureq::AgentBuilder::new()
        .timeout(Duration::from_secs(timeout_secs))
        .user_agent("Sentinel-GTG/2.4 (threat-monitor)");
    if let Ok(tls) = native_tls::TlsConnector::builder().build() {
        b = b.tls_connector(std::sync::Arc::new(tls));
    }
    b.build()
}

pub fn err_text(e: ureq::Error) -> String {
    match e {
        ureq::Error::Status(code, resp) => {
            let body = resp.into_string().unwrap_or_default();
            let msg = serde_json::from_str::<Value>(&body)
                .ok()
                .and_then(|v| {
                    v.pointer("/errors/0/detail")
                        .and_then(|x| x.as_str())
                        .map(|s| s.to_string())
                        .or_else(|| v.get("error").and_then(|x| x.as_str()).map(|s| s.to_string()))
                        .or_else(|| v.get("detail").and_then(|x| x.as_str()).map(|s| s.to_string()))
                        .or_else(|| v.get("message").and_then(|x| x.as_str()).map(|s| s.to_string()))
                })
                .unwrap_or_else(|| body.chars().take(120).collect());
            format!("HTTP {code}: {msg}")
        }
        ureq::Error::Transport(t) => format!("network: {t}"),
    }
}

pub fn printable(cc: &str) -> Option<String> {
    let cc = cc.trim().to_uppercase();
    if cc.len() == 2 && sim::country_index(&cc).is_some() {
        Some(cc)
    } else {
        None
    }
}

pub fn fetch(provider: &str, api_key: &str) -> Result<Vec<LiveIoc>, String> {
    match provider {
        "feodo" => fetch_feodo(),
        "abuseipdb" => fetch_abuseipdb(api_key),
        other => Err(format!("provider tidak dikenal: {other}")),
    }
}

pub fn fetch_feodo() -> Result<Vec<LiveIoc>, String> {
    let ag = agent(25);
    let resp = ag
        .get("https://feodotracker.abuse.ch/downloads/ipblocklist.json")
        .set("Accept", "application/json")
        .call()
        .map_err(err_text)?;
    let v: Value = resp.into_json().map_err(|e| format!("respons bukan JSON valid: {e}"))?;
    let arr = v.as_array().ok_or("format respons Feodo tidak dikenali")?;

    let vi = sim::find_vector_index("Botnet C2 Beacon");
    let mut out: Vec<LiveIoc> = Vec::new();
    for item in arr {
        let ip = item.get("ip_address").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
        if ip.is_empty() || out.iter().any(|o| o.ip == ip) {
            continue;
        }
        let cc = match printable(item.get("country").and_then(|x| x.as_str()).unwrap_or("")) {
            Some(c) => c,
            None => continue,
        };
        let online = item.get("status").and_then(|x| x.as_str()).unwrap_or("offline") == "online";
        let malware = item.get("malware").and_then(|x| x.as_str()).unwrap_or("Unknown");
        let as_name = item.get("as_name").and_then(|x| x.as_str()).unwrap_or("unknown ASN");
        out.push(LiveIoc {
            cc,
            ip: ip.clone(),
            port: item.get("port").and_then(|x| x.as_u64()).unwrap_or(443).min(65535) as u16,
            proto: "TCP".into(),
            vector_idx: vi,
            sev: if online { 4 } else { 3 },
            note: format!("{} · {} · {}", malware, as_name, if online { "C2 ONLINE" } else { "C2 OFFLINE" }),
            source: "Feodo Tracker".into(),
        });
        if out.len() >= 200 {
            break;
        }
    }
    if out.is_empty() {
        return Err("feed Feodo tidak mengembalikan indikator yang bisa dipetakan".into());
    }
    Ok(out)
}

pub fn fetch_abuseipdb(api_key: &str) -> Result<Vec<LiveIoc>, String> {
    let key = api_key.trim();
    if key.is_empty() {
        return Err("API key AbuseIPDB belum diisi (daftar gratis di abuseipdb.com)".into());
    }
    let ag = agent(25);
    let resp = ag
        .get("https://api.abuseipdb.com/api/v2/blacklist?confidenceMinimum=90&limit=150&plaintext=0")
        .set("Key", key)
        .set("Accept", "application/json")
        .call()
        .map_err(err_text)?;
    let v: Value = resp.into_json().map_err(|e| format!("respons bukan JSON valid: {e}"))?;
    let arr = v.get("data").and_then(|x| x.as_array()).ok_or("format respons AbuseIPDB tidak dikenali")?;

    let mut out: Vec<LiveIoc> = Vec::new();
    for item in arr {
        let ip = item.get("ipAddress").and_then(|x| x.as_str()).unwrap_or("").trim().to_string();
        if ip.is_empty() || out.iter().any(|o| o.ip == ip) {
            continue;
        }
        let cc = match printable(item.get("countryCode").and_then(|x| x.as_str()).unwrap_or("")) {
            Some(c) => c,
            None => continue,
        };
        let score = item.get("abuseConfidenceScore").and_then(|x| x.as_u64()).unwrap_or(90);
        let reports = item.get("totalReports").and_then(|x| x.as_u64()).unwrap_or(1);
        let usage = item.get("usageType").and_then(|x| x.as_str()).unwrap_or("Unknown");
        let (vector_idx, port, proto, sev) = if score >= 95 {
            (sim::find_vector_index("APT Lateral Movement"), 3389, "RDP", 5)
        } else if score >= 88 {
            (sim::find_vector_index("Botnet C2 Beacon"), 443, "TCP", 4)
        } else {
            (sim::find_vector_index("Credential Stuffing"), 443, "HTTPS", 3)
        };
        out.push(LiveIoc {
            cc,
            ip,
            port,
            proto: proto.into(),
            vector_idx,
            sev,
            note: format!("{} · {} reports · confidence {}%", usage, reports, score),
            source: "AbuseIPDB".into(),
        });
        if out.len() >= 150 {
            break;
        }
    }
    if out.is_empty() {
        return Err("feed AbuseIPDB tidak mengembalikan indikator yang bisa dipetakan".into());
    }
    Ok(out)
}

pub fn iocs_json(iocs: &[LiveIoc], n: usize) -> Value {
    let list: Vec<Value> = iocs
        .iter()
        .take(n)
        .map(|i| {
            json!({
                "ip": i.ip,
                "cc": i.cc,
                "port": i.port,
                "sev": i.sev,
                "vector": sim::VECTORS[i.vector_idx].name,
                "note": i.note
            })
        })
        .collect();
    Value::Array(list)
}

pub fn unix_secs(t: Option<SystemTime>) -> Option<u64> {
    t.and_then(|x| x.duration_since(UNIX_EPOCH).ok()).map(|d| d.as_secs())
}
