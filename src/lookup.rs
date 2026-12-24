use crate::config::Config;
use crate::live::{agent, err_text};
use crate::sim;
use serde_json::{json, Value};
use std::net::{IpAddr, ToSocketAddrs};
use std::time::{SystemTime, UNIX_EPOCH};

#[derive(PartialEq, Clone, Copy)]
enum Kind {
    Ip,
    Domain,
    Url,
}

impl Kind {
    fn label(self) -> &'static str {
        match self {
            Kind::Ip => "IP",
            Kind::Domain => "DOMAIN",
            Kind::Url => "URL",
        }
    }
}

struct Parsed {
    kind: Kind,
    host: String,
    raw_url: Option<String>,
    ip: Option<String>,
    port: Option<u16>,
}

struct Src {
    name: &'static str,
    hit: bool,
    detail: String,
    skip: bool,
    error: bool,
}

impl Src {
    fn json(&self) -> Value {
        json!({ "name": self.name, "hit": self.hit, "detail": self.detail, "skip": self.skip, "error": self.error })
    }
}

fn clip(s: &str, n: usize) -> String {
    s.chars().take(n).collect()
}

fn valid_host(h: &str) -> bool {
    if h.is_empty() || h.len() > 253 || h.contains(' ') {
        return false;
    }
    let labels: Vec<&str> = h.split('.').collect();
    if labels.len() < 2 {
        return false;
    }
    labels.iter().all(|l| {
        !l.is_empty()
            && l.len() <= 63
            && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
            && !l.starts_with('-')
            && !l.ends_with('-')
    })
}

fn split_host_port(s: &str) -> (String, Option<u16>) {
    if let Some(rest) = s.strip_prefix('[') {
        if let Some(end) = rest.find(']') {
            let host = &rest[..end];
            let after = &rest[end + 1..];
            let port = after.strip_prefix(':').and_then(|p| p.parse::<u16>().ok());
            return (host.to_string(), port);
        }
    }
    if s.parse::<IpAddr>().is_ok() {
        return (s.to_string(), None);
    }
    if let Some(idx) = s.rfind(':') {
        let (h, p) = s.split_at(idx);
        if let Ok(port) = p[1..].parse::<u16>() {
            return (h.to_string(), Some(port));
        }
    }
    (s.to_string(), None)
}

fn parse_input(input: &str) -> Option<Parsed> {
    let raw = input.trim();
    if raw.is_empty() || raw.len() > 2048 {
        return None;
    }
    let lower = raw.to_lowercase();
    if lower.starts_with("http://") || lower.starts_with("https://") {
        let after = &raw[raw.find("://").unwrap() + 3..];
        let hostpart = after.split(|c| c == '/' || c == '?' || c == '#').next().unwrap_or("");
        let hostport = hostpart.rsplit('@').next().unwrap_or(hostpart);
        let (host, port) = split_host_port(hostport);
        if host.parse::<IpAddr>().is_ok() {
            return Some(Parsed { kind: Kind::Url, host: host.clone(), raw_url: Some(raw.to_string()), ip: Some(host), port });
        }
        let host = host.to_lowercase();
        if valid_host(&host) {
            return Some(Parsed { kind: Kind::Url, host, raw_url: Some(raw.to_string()), ip: None, port });
        }
        return None;
    }
    let (h, port) = split_host_port(raw);
    if let Ok(ip) = h.parse::<IpAddr>() {
        return Some(Parsed { kind: Kind::Ip, host: ip.to_string(), raw_url: None, ip: Some(ip.to_string()), port });
    }
    let hostpart = raw.split(|c| c == '/' || c == '?' || c == '#').next().unwrap_or("");
    let (host, port) = split_host_port(hostpart);
    let host = host.to_lowercase();
    if valid_host(&host) {
        if raw.contains('/') || raw.contains('?') {
            return Some(Parsed { kind: Kind::Url, host, raw_url: Some(format!("http://{}", raw)), ip: None, port });
        }
        return Some(Parsed { kind: Kind::Domain, host, raw_url: None, ip: None, port });
    }
    None
}

fn resolve(host: &str) -> Option<String> {
    if let Ok(ip) = host.parse::<IpAddr>() {
        return Some(ip.to_string());
    }
    let addrs: Vec<IpAddr> = (host, 80).to_socket_addrs().ok()?.map(|a| a.ip()).collect();
    addrs.iter().find(|a| a.is_ipv4()).or_else(|| addrs.first()).map(|a| a.to_string())
}

struct Geo {
    country: String,
    cc: String,
    city: String,
    region: String,
    org: String,
    asn: u64,
    lat: Option<f64>,
    lon: Option<f64>,
}

fn geo(ag: &ureq::Agent, ip: &str) -> Option<Geo> {
    let resp = ag.get(&format!("https://ipwho.is/{ip}")).set("Accept", "application/json").call().ok()?;
    let v: Value = resp.into_json().ok()?;
    if v.get("success").and_then(|x| x.as_bool()) != Some(true) {
        return None;
    }
    Some(Geo {
        country: v.get("country").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        cc: v.get("country_code").and_then(|x| x.as_str()).unwrap_or("").to_uppercase(),
        city: v.get("city").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        region: v.get("region").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        org: v.pointer("/connection/org").and_then(|x| x.as_str()).unwrap_or("").to_string(),
        asn: v.pointer("/connection/asn").and_then(|x| x.as_u64()).unwrap_or(0),
        lat: v.get("latitude").and_then(|x| x.as_f64()),
        lon: v.get("longitude").and_then(|x| x.as_f64()),
    })
}

struct FeodoHit {
    detail: String,
    cc: String,
}

fn feodo_check(ag: &ureq::Agent, ip: &str) -> Result<Option<FeodoHit>, String> {
    let resp = ag
        .get("https://feodotracker.abuse.ch/downloads/ipblocklist.json")
        .set("Accept", "application/json")
        .call()
        .map_err(err_text)?;
    let v: Value = resp.into_json().map_err(|e| format!("respons bukan JSON valid: {e}"))?;
    let arr = v.as_array().ok_or("format respons Feodo tidak dikenali")?;
    for item in arr {
        if item.get("ip_address").and_then(|x| x.as_str()) == Some(ip) {
            let malware = item.get("malware").and_then(|x| x.as_str()).unwrap_or("Unknown");
            let status = item.get("status").and_then(|x| x.as_str()).unwrap_or("offline");
            let port = item.get("port").and_then(|x| x.as_u64()).unwrap_or(0);
            let as_name = item.get("as_name").and_then(|x| x.as_str()).unwrap_or("unknown ASN");
            let first = item.get("first_seen").and_then(|x| x.as_str()).unwrap_or("-");
            let cc = item.get("country").and_then(|x| x.as_str()).unwrap_or("").to_uppercase();
            return Ok(Some(FeodoHit {
                detail: format!("C2 {} · port {} · status {} · {} · first seen {}", malware, port, status, as_name, first),
                cc,
            }));
        }
    }
    Ok(None)
}

struct AbuseInfo {
    score: u32,
    detail: String,
    cc: String,
}

fn abuseipdb_check(ag: &ureq::Agent, key: &str, ip: &str) -> Result<AbuseInfo, String> {
    let resp = ag
        .get(&format!("https://api.abuseipdb.com/api/v2/check?ipAddress={ip}&maxAgeInDays=90&verbose=false"))
        .set("Key", key)
        .set("Accept", "application/json")
        .call()
        .map_err(err_text)?;
    let v: Value = resp.into_json().map_err(|e| format!("respons bukan JSON valid: {e}"))?;
    let d = v.get("data").ok_or("format respons AbuseIPDB tidak dikenali")?;
    let score = d.get("abuseConfidenceScore").and_then(|x| x.as_u64()).unwrap_or(0) as u32;
    let reports = d.get("totalReports").and_then(|x| x.as_u64()).unwrap_or(0);
    let users = d.get("numDistinctUsers").and_then(|x| x.as_u64()).unwrap_or(0);
    let usage = d.get("usageType").and_then(|x| x.as_str()).unwrap_or("unknown");
    let isp = d.get("isp").and_then(|x| x.as_str()).unwrap_or("");
    let white = d.get("isWhitelisted").and_then(|x| x.as_bool()).unwrap_or(false);
    let last = d.get("lastReportedAt").and_then(|x| x.as_str()).unwrap_or("-");
    let cc = d.get("countryCode").and_then(|x| x.as_str()).unwrap_or("").to_uppercase();
    Ok(AbuseInfo {
        score,
        detail: format!(
            "confidence {}% · {} reports / {} users · {}{} · {} · last report {}",
            score,
            reports,
            users,
            usage,
            if white { " · WHITELISTED" } else { "" },
            isp,
            last
        ),
        cc,
    })
}

fn threatfox(ag: &ureq::Agent, key: &str, term: &str) -> Result<Option<(String, u32)>, String> {
    let body = json!({ "query": "search_ioc", "search_term": term });
    let resp = ag
        .post("https://threatfox-api.abuse.ch/api/v1/")
        .set("Auth-Key", key)
        .set("Accept", "application/json")
        .send_json(body)
        .map_err(err_text)?;
    let v: Value = resp.into_json().map_err(|e| format!("respons bukan JSON valid: {e}"))?;
    let status = v.get("query_status").and_then(|x| x.as_str()).unwrap_or("");
    match status {
        "ok" => {
            let data = match v.get("data").and_then(|x| x.as_array()) {
                Some(d) if !d.is_empty() => d,
                _ => return Ok(None),
            };
            let d0 = &data[0];
            let malware = d0.get("malware").and_then(|x| x.as_str()).unwrap_or("unknown");
            let threat = d0.get("threat_type").and_then(|x| x.as_str()).unwrap_or("ioc");
            let conf = d0.get("confidence_level").and_then(|x| x.as_u64()).unwrap_or(80) as u32;
            let first = d0.get("first_seen").and_then(|x| x.as_str()).unwrap_or("-");
            let detail = format!("{} IOC · {} · {} · confidence {}% · first seen {}", data.len(), threat, malware, conf, clip(first, 19));
            Ok(Some((detail, conf)))
        }
        "no_results" => Ok(None),
        other => Err(format!("query_status: {}", clip(other, 60))),
    }
}

fn urlhaus(ag: &ureq::Agent, key: &str, p: &Parsed) -> Result<Option<(String, u32)>, String> {
    if p.kind == Kind::Url {
        let url = p.raw_url.clone().unwrap_or_default();
        let resp = ag
            .post("https://urlhaus-api.abuse.ch/v1/url/")
            .set("Auth-Key", key)
            .set("Accept", "application/json")
            .send_form(&[("url", url.as_str())])
            .map_err(err_text)?;
        let v: Value = resp.into_json().map_err(|e| format!("respons bukan JSON valid: {e}"))?;
        let status = v.get("query_status").and_then(|x| x.as_str()).unwrap_or("");
        if status == "ok" {
            let url_status = v.get("url_status").and_then(|x| x.as_str()).unwrap_or("unknown");
            let threat = v.get("threat").and_then(|x| x.as_str()).unwrap_or("unknown");
            let nbl = v.get("blacklists").map(|b| b.as_object().map(|o| o.len()).unwrap_or(0)).unwrap_or(0);
            let score = if url_status == "online" { 92 } else { 80 };
            return Ok(Some((format!("url_status {} · threat {} · listed in {} blacklists", url_status, threat, nbl), score)));
        }
        if status == "no_results" {
            return Ok(None);
        }
        return Err(format!("query_status: {}", clip(status, 60)));
    }
    let host = p.host.clone();
    let resp = ag
        .post("https://urlhaus-api.abuse.ch/v1/host/")
        .set("Auth-Key", key)
        .set("Accept", "application/json")
        .send_form(&[("host", host.as_str())])
        .map_err(err_text)?;
    let v: Value = resp.into_json().map_err(|e| format!("respons bukan JSON valid: {e}"))?;
    let status = v.get("query_status").and_then(|x| x.as_str()).unwrap_or("");
    if status == "ok" || v.get("urls").is_some() {
        let urls = v.get("urls").and_then(|x| x.as_array()).cloned().unwrap_or_default();
        let online = urls.iter().filter(|u| u.get("url_status").and_then(|x| x.as_str()) == Some("online")).count();
        let threat = urls
            .first()
            .and_then(|u| u.get("threat").and_then(|x| x.as_str()))
            .unwrap_or("unknown");
        if urls.is_empty() {
            return Ok(None);
        }
        let score = if online > 0 { 90 } else { 70 };
        return Ok(Some((format!("{} malicious URLs ({} online) · threat {}", urls.len(), online, threat), score)));
    }
    if status == "no_results" {
        return Ok(None);
    }
    Err(format!("query_status: {}", clip(status, 60)))
}

pub fn lookup(input: &str, cfg: &Config) -> Value {
    let raw = input.trim();
    let parsed = match parse_input(raw) {
        Some(p) => p,
        None => {
            return json!({
                "ok": false,
                "error": "Format tidak dikenali. Gunakan IP (mis. 50.16.16.211), domain (mis. example.com), atau URL (https://example.com/path)."
            })
        }
    };

    let ag = agent(14);
    let mut sources: Vec<Value> = Vec::new();
    let mut scores: Vec<u32> = Vec::new();
    let mut intel_checked = false;
    let mut malicious = false;

    let ip: Option<String> = match &parsed.ip {
        Some(i) => Some(i.clone()),
        None => resolve(&parsed.host),
    };

    if parsed.kind != Kind::Ip {
        match &ip {
            Some(i) => sources.push(Src { name: "DNS RESOLVE", hit: true, detail: format!("{} → {}", parsed.host, i), skip: false, error: false }.json()),
            None => sources.push(
                Src { name: "DNS RESOLVE", hit: false, detail: format!("{} tidak dapat di-resolve (NXDOMAIN / DNS gagal)", parsed.host), skip: false, error: true }.json(),
            ),
        }
    }

    let mut geo_v: Option<Geo> = None;
    if let Some(i) = &ip {
        if let Some(g) = geo(&ag, i) {
            let detail = format!(
                "{}, {}{} · {} · AS{}",
                if g.city.is_empty() { "-" } else { &g.city },
                if g.country.is_empty() { "-" } else { &g.country },
                if g.region.is_empty() { String::new() } else { format!(" ({})", g.region) },
                if g.org.is_empty() { "unknown org" } else { &g.org },
                g.asn
            );
            sources.push(Src { name: "IP GEOLOCATION · ipwho.is", hit: true, detail, skip: false, error: false }.json());
            geo_v = Some(g);
        } else {
            sources.push(Src { name: "IP GEOLOCATION · ipwho.is", hit: false, detail: format!("geolokasi untuk {} tidak tersedia", i), skip: false, error: true }.json());
        }
    }

    let mut cc_hint = String::new();

    if let Some(ipv) = &ip {
        match feodo_check(&ag, ipv) {
            Ok(Some(h)) => {
                intel_checked = true;
                malicious = true;
                scores.push(95);
                if !h.cc.is_empty() {
                    cc_hint = h.cc.clone();
                }
                sources.push(Src { name: "FEODO TRACKER · abuse.ch", hit: true, detail: h.detail, skip: false, error: false }.json());
            }
            Ok(None) => {
                intel_checked = true;
                sources.push(Src { name: "FEODO TRACKER · abuse.ch", hit: false, detail: "tidak terdaftar sebagai botnet/malware C2".into(), skip: false, error: false }.json());
            }
            Err(e) => sources.push(Src { name: "FEODO TRACKER · abuse.ch", hit: false, detail: e, skip: false, error: true }.json()),
        }
    }

    if let Some(ipv) = &ip {
        if cfg.api_key.trim().is_empty() {
            sources.push(
                Src { name: "ABUSEIPDB", hit: false, detail: "butuh API key — atur di menu DATA SOURCE (opsional)".into(), skip: true, error: false }.json(),
            );
        } else {
            match abuseipdb_check(&ag, cfg.api_key.trim(), ipv) {
                Ok(info) => {
                    intel_checked = true;
                    scores.push(info.score);
                    if info.score >= 75 {
                        malicious = true;
                    }
                    if cc_hint.is_empty() && !info.cc.is_empty() {
                        cc_hint = info.cc.clone();
                    }
                    let hit = info.score >= 25;
                    sources.push(Src { name: "ABUSEIPDB", hit, detail: info.detail, skip: false, error: false }.json());
                }
                Err(e) => sources.push(Src { name: "ABUSEIPDB", hit: false, detail: e, skip: false, error: true }.json()),
            }
        }
    }

    if cfg.abuse_key.trim().is_empty() {
        sources.push(
            Src {
                name: "THREATFOX / URLHAUS · abuse.ch",
                hit: false,
                detail: "butuh Auth-Key gratis dari auth.abuse.ch — atur di menu DATA SOURCE (opsional)".into(),
                skip: true,
                error: false,
            }
            .json(),
        );
    } else {
        let key = cfg.abuse_key.trim();
        let term = match parsed.kind {
            Kind::Url => parsed.raw_url.clone().unwrap_or_else(|| parsed.host.clone()),
            _ => ip.clone().unwrap_or_else(|| parsed.host.clone()),
        };
        match threatfox(&ag, key, &term) {
            Ok(Some((detail, conf))) => {
                intel_checked = true;
                malicious = true;
                scores.push(conf.max(75));
                scores.push(conf);
                sources.push(Src { name: "THREATFOX · abuse.ch", hit: true, detail, skip: false, error: false }.json());
            }
            Ok(None) => {
                intel_checked = true;
                sources.push(Src { name: "THREATFOX · abuse.ch", hit: false, detail: "tidak ada IOC yang cocok".into(), skip: false, error: false }.json());
            }
            Err(e) => sources.push(Src { name: "THREATFOX · abuse.ch", hit: false, detail: e, skip: false, error: true }.json()),
        }
        match urlhaus(&ag, key, &parsed) {
            Ok(Some((detail, sc))) => {
                intel_checked = true;
                malicious = true;
                scores.push(sc);
                sources.push(Src { name: "URLHAUS · abuse.ch", hit: true, detail, skip: false, error: false }.json());
            }
            Ok(None) => {
                intel_checked = true;
                sources.push(Src { name: "URLHAUS · abuse.ch", hit: false, detail: "tidak terdaftar dalam URLhaus".into(), skip: false, error: false }.json());
            }
            Err(e) => sources.push(Src { name: "URLHAUS · abuse.ch", hit: false, detail: e, skip: false, error: true }.json()),
        }
    }

    let score = scores.iter().copied().max().unwrap_or(0);
    let (verdict, sev) = if malicious || score >= 75 {
        ("MALICIOUS", 5)
    } else if score >= 25 {
        ("SUSPICIOUS", 4)
    } else if intel_checked {
        ("NO THREAT FOUND", 2)
    } else {
        ("INCONCLUSIVE", 3)
    };

    let mut country = String::new();
    let mut city = String::new();
    let mut region = String::new();
    let mut org = String::new();
    let mut asn: u64 = 0;
    let mut lat: Option<f64> = None;
    let mut lon: Option<f64> = None;

    if let Some(g) = &geo_v {
        country = g.country.clone();
        city = g.city.clone();
        region = g.region.clone();
        org = g.org.clone();
        asn = g.asn;
        lat = g.lat;
        lon = g.lon;
        if cc_hint.is_empty() && !g.cc.is_empty() {
            cc_hint = g.cc.clone();
        }
    }
    if let Some(ci) = sim::country_index(&cc_hint) {
        let c = &sim::COUNTRIES[ci];
        if country.is_empty() {
            country = c.name.to_string();
        }
        if city.is_empty() {
            city = c.city.to_string();
        }
        if lat.is_none() {
            lat = Some(c.lat);
            lon = Some(c.lon);
        }
    }
    if country.is_empty() && !cc_hint.is_empty() {
        country = cc_hint.clone();
    }

    let plot = match (lat, lon) {
        (Some(la), Some(lo)) => json!({
            "lat": la,
            "lon": lo,
            "cc": cc_hint,
            "city": if city.is_empty() { country.clone() } else { city.clone() },
            "country": country
        }),
        _ => Value::Null,
    };

    let target = match parsed.kind {
        Kind::Url => parsed.raw_url.clone().unwrap_or_else(|| parsed.host.clone()),
        _ => ip.clone().unwrap_or_else(|| parsed.host.clone()),
    };
    let recos = crate::advice::for_lookup(parsed.kind.label(), verdict, &target, intel_checked);

    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);

    json!({
        "recommendations": recos,
        "ok": true,
        "input": raw,
        "kind": parsed.kind.label(),
        "host": parsed.host,
        "ip": ip,
        "port": parsed.port,
        "country": if country.is_empty() { Value::Null } else { json!(country) },
        "cc": if cc_hint.is_empty() { Value::Null } else { json!(cc_hint) },
        "city": if city.is_empty() { Value::Null } else { json!(city) },
        "region": if region.is_empty() { Value::Null } else { json!(region) },
        "org": if org.is_empty() { Value::Null } else { json!(org) },
        "asn": if asn == 0 { Value::Null } else { json!(asn) },
        "lat": lat,
        "lon": lon,
        "verdict": verdict,
        "sev": sev,
        "score": score,
        "intelChecked": intel_checked,
        "sources": sources,
        "checkedAt": now,
        "plot": plot
    })
}
