use crate::sim;
use serde_json::{json, Value};
use std::path::PathBuf;

#[derive(Clone)]
pub struct Config {
    pub mode: String,
    pub provider: String,
    pub api_key: String,
    pub abuse_key: String,
    pub poll_secs: u64,
    pub target: String,
    pub rate: f64,
}

pub const PROVIDER_IDS: &[&str] = &["feodo", "abuseipdb"];

impl Config {
    pub fn default() -> Self {
        Config {
            mode: "sim".into(),
            provider: "feodo".into(),
            api_key: String::new(),
            abuse_key: String::new(),
            poll_secs: 30,
            target: "GLOBAL".into(),
            rate: 1.2,
        }
    }

    fn path() -> Option<PathBuf> {
        std::env::current_exe()
            .ok()
            .and_then(|p| p.parent().map(|d| d.join("sentinel-config.json")))
    }

    pub fn load() -> Self {
        let mut c = Config::default();
        if let Some(p) = Self::path() {
            if let Ok(text) = std::fs::read_to_string(&p) {
                if let Ok(v) = serde_json::from_str::<Value>(&text) {
                    let _ = c.apply(&v);
                }
            }
        }
        c
    }

    pub fn save(&self) {
        if let Some(p) = Self::path() {
            let v = json!({
                "mode": self.mode,
                "provider": self.provider,
                "apiKey": self.api_key,
                "abuseKey": self.abuse_key,
                "pollSecs": self.poll_secs,
                "target": self.target,
                "rate": self.rate
            });
            let _ = std::fs::write(p, v.to_string());
        }
    }

    pub fn apply(&mut self, v: &Value) -> Result<(), String> {
        if let Some(m) = v.get("mode").and_then(|x| x.as_str()) {
            if m != "sim" && m != "live" {
                return Err("mode harus 'sim' atau 'live'".into());
            }
            self.mode = m.to_string();
        }
        if let Some(p) = v.get("provider").and_then(|x| x.as_str()) {
            if !PROVIDER_IDS.contains(&p) {
                return Err("provider tidak dikenal".into());
            }
            self.provider = p.to_string();
        }
        if let Some(k) = v.get("apiKey").and_then(|x| x.as_str()) {
            let k = k.trim();
            if !k.is_empty() {
                self.api_key = k.chars().take(200).collect();
            }
        }
        if v.get("clearApiKey").and_then(|x| x.as_bool()).unwrap_or(false) {
            self.api_key.clear();
        }
        if let Some(k) = v.get("abuseKey").and_then(|x| x.as_str()) {
            let k = k.trim();
            if !k.is_empty() {
                self.abuse_key = k.chars().take(200).collect();
            }
        }
        if v.get("clearAbuseKey").and_then(|x| x.as_bool()).unwrap_or(false) {
            self.abuse_key.clear();
        }
        if let Some(p) = v.get("pollSecs").and_then(|x| x.as_f64()) {
            self.poll_secs = (p.round() as i64).clamp(5, 600) as u64;
        }
        if let Some(t) = v.get("target").and_then(|x| x.as_str()) {
            self.target = if t == "GLOBAL" || sim::country_index(t).is_some() { t.to_string() } else { "GLOBAL".into() };
        }
        if let Some(r) = v.get("rate").and_then(|x| x.as_f64()) {
            self.rate = ((r * 10.0).round() / 10.0).clamp(0.3, 3.0);
        }
        Ok(())
    }

    pub fn public_json(&self) -> Value {
        json!({
            "mode": self.mode,
            "provider": self.provider,
            "apiKeySet": !self.api_key.is_empty(),
            "abuseKeySet": !self.abuse_key.is_empty(),
            "pollSecs": self.poll_secs,
            "target": self.target,
            "rate": self.rate
        })
    }
}
