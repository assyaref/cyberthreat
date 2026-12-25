use serde_json::{json, Value};
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

const MAX_HISTORY: usize = 5000;

#[derive(Clone, Debug)]
pub struct HistoryEvent {
    pub id: u64,
    pub ts: u64,
    pub vector: String,
    pub mitre: String,
    pub sev: u8,
    pub port: u16,
    pub proto: String,
    pub sector: String,
    pub status: String,
    pub source_name: String,
    pub source_city: String,
    pub source_cc: String,
    pub source_lat: f64,
    pub source_lon: f64,
    pub target_name: String,
    pub target_city: String,
    pub target_cc: String,
    pub target_lat: f64,
    pub target_lon: f64,
    pub sip: String,
    pub dip: String,
    pub conf: u32,
}

impl HistoryEvent {
    pub fn from_event_json(ev: &Value) -> Option<Self> {
        let get_str = |v: &Value, k: &str| v.get(k).and_then(|x| x.as_str()).unwrap_or("").to_string();
        let get_u64 = |v: &Value, k: &str| v.get(k).and_then(|x| x.as_u64()).unwrap_or(0);
        let get_u32 = |v: &Value, k: &str| v.get(k).and_then(|x| x.as_u64()).unwrap_or(0) as u32;
        let get_f64 = |v: &Value, k: &str| v.get(k).and_then(|x| x.as_f64()).unwrap_or(0.0);

        let target = ev.get("target")?;
        let source = ev.get("source")?;
        Some(HistoryEvent {
            id: get_u64(ev, "id"),
            ts: get_u64(ev, "ts"),
            vector: get_str(ev, "vector"),
            mitre: get_str(ev, "mitre"),
            sev: get_u32(ev, "sev") as u8,
            port: get_u32(ev, "port") as u16,
            proto: get_str(ev, "proto"),
            sector: get_str(ev, "sector"),
            status: get_str(ev, "status"),
            source_name: get_str(source, "name"),
            source_city: get_str(source, "city"),
            source_cc: get_str(source, "cc"),
            source_lat: get_f64(source, "lat"),
            source_lon: get_f64(source, "lon"),
            target_name: get_str(target, "name"),
            target_city: get_str(target, "city"),
            target_cc: get_str(target, "cc"),
            target_lat: get_f64(target, "lat"),
            target_lon: get_f64(target, "lon"),
            sip: get_str(ev, "sip"),
            dip: get_str(ev, "dip"),
            conf: get_u32(ev, "conf"),
        })
    }

    pub fn json(&self) -> Value {
        json!({
            "id": self.id,
            "ts": self.ts,
            "vector": self.vector,
            "mitre": self.mitre,
            "sev": self.sev,
            "port": self.port,
            "proto": self.proto,
            "sector": self.sector,
            "status": self.status,
            "source": {
                "name": self.source_name,
                "city": self.source_city,
                "cc": self.source_cc,
                "lat": self.source_lat,
                "lon": self.source_lon,
            },
            "target": {
                "name": self.target_name,
                "city": self.target_city,
                "cc": self.target_cc,
                "lat": self.target_lat,
                "lon": self.target_lon,
            },
            "sip": self.sip,
            "dip": self.dip,
            "conf": self.conf,
        })
    }
}

pub struct HistoryStore {
    events: Vec<HistoryEvent>,
    by_target: HashMap<String, Vec<usize>>,
}

impl HistoryStore {
    pub fn new() -> Self {
        HistoryStore {
            events: Vec::with_capacity(MAX_HISTORY),
            by_target: HashMap::new(),
        }
    }

    pub fn push(&mut self, ev: HistoryEvent) {
        let idx = self.events.len();
        self.events.push(ev);
        if self.events.len() > MAX_HISTORY {
            self.events.remove(0);
            self.rebuild_index();
            return;
        }
        let key = self.events[idx].target_cc.clone();
        self.by_target.entry(key).or_default().push(idx);
    }

    fn rebuild_index(&mut self) {
        self.by_target.clear();
        for (i, ev) in self.events.iter().enumerate() {
            self.by_target.entry(ev.target_cc.clone()).or_default().push(i);
        }
    }

    pub fn query(
        &self,
        target_cc: Option<&str>,
        date_ymd: Option<&str>,
        input: Option<&str>,
    ) -> Vec<&HistoryEvent> {
        let mut result: Vec<&HistoryEvent> = Vec::new();

        let indices: Vec<usize> = match target_cc {
            Some(cc) => self.by_target.get(cc).cloned().unwrap_or_default(),
            None => (0..self.events.len()).collect(),
        };

        let input_l = input.map(|s| s.to_lowercase());

        for idx in indices {
            let ev = &self.events[idx];
            if let Some(d) = date_ymd {
                if !Self::date_matches(ev, d) {
                    continue;
                }
            }
            if let Some(ref needle) = input_l {
                let haystack = format!(
                    "{} {} {} {} {} {}",
                    ev.sip, ev.dip, ev.target_name, ev.target_city, ev.target_cc, ev.vector
                )
                .to_lowercase();
                if !haystack.contains(needle) {
                    continue;
                }
            }
            result.push(ev);
            if result.len() >= 200 {
                break;
            }
        }

        result.sort_by(|a, b| b.ts.cmp(&a.ts));
        result
    }

    fn date_matches(ev: &HistoryEvent, date_ymd: &str) -> bool {
        let sec = ev.ts / 1000;
        let dt = match date_ymd.parse::<chrono::NaiveDate>() {
            Ok(d) => d,
            Err(_) => return false,
        };
        let dt_utc = match chrono::DateTime::from_timestamp(sec as i64, 0) {
            Some(d) => d,
            None => return false,
        };
        dt_utc.date_naive() == dt
    }

}

#[derive(Clone)]
pub struct History {
    pub store: Arc<Mutex<HistoryStore>>,
}

impl History {
    pub fn new() -> Self {
        History {
            store: Arc::new(Mutex::new(HistoryStore::new())),
        }
    }

    pub fn push_event(&self, ev_json: &Value) {
        if let Some(ev) = HistoryEvent::from_event_json(ev_json) {
            let mut store = self.store.lock().unwrap();
            store.push(ev);
        }
    }

    pub fn query_json(
        &self,
        target_cc: Option<&str>,
        date_ymd: Option<&str>,
        input: Option<&str>,
    ) -> Value {
        let store = self.store.lock().unwrap();
        let results = store.query(target_cc, date_ymd, input);
        let arr: Vec<Value> = results.iter().map(|e| e.json()).collect();
        json!({ "ok": true, "count": arr.len(), "events": arr })
    }
}
