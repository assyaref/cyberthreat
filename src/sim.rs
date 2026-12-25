use crate::config::Config;
use crate::live::{self, LiveIoc, LiveState};
use serde_json;
use std::sync::{Arc, Mutex};
use std::time::{Instant, SystemTime, UNIX_EPOCH};
use tokio::sync::broadcast;

pub fn country_index(cc: &str) -> Option<usize> {
    COUNTRIES.iter().position(|c| c.cc == cc)
}

pub fn find_vector_index(name: &str) -> usize {
    VECTORS.iter().position(|v| v.name == name).unwrap_or(6)
}

pub fn json_escape(s: &str) -> String {
    let mut out = String::with_capacity(s.len() + 8);
    for c in s.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
            c => out.push(c),
        }
    }
    out
}

pub struct Country {
    pub name: &'static str,
    pub city: &'static str,
    pub cc: &'static str,
    pub lat: f64,
    pub lon: f64,
    pub sw: u32,
    pub dw: u32,
}

pub struct Vector {
    pub name: &'static str,
    pub mitre: &'static str,
    pub port: u16,
    pub proto: &'static str,
    pub sev_min: u8,
    pub sev_max: u8,
    pub mb_max: u32,
    pub w: u32,
}

pub struct Sector {
    pub name: &'static str,
    pub w: u32,
}

pub static COUNTRIES: &[Country] = &[
    Country { name: "United States", city: "Washington D.C.", cc: "US", lat: 38.90, lon: -77.04, sw: 9, dw: 20 },
    Country { name: "Canada", city: "Ottawa", cc: "CA", lat: 45.42, lon: -75.70, sw: 2, dw: 5 },
    Country { name: "Mexico", city: "Mexico City", cc: "MX", lat: 19.43, lon: -99.13, sw: 2, dw: 3 },
    Country { name: "Brazil", city: "Brasilia", cc: "BR", lat: -15.79, lon: -47.88, sw: 4, dw: 4 },
    Country { name: "Argentina", city: "Buenos Aires", cc: "AR", lat: -34.60, lon: -58.38, sw: 1, dw: 2 },
    Country { name: "Colombia", city: "Bogota", cc: "CO", lat: 4.71, lon: -74.07, sw: 2, dw: 1 },
    Country { name: "Chile", city: "Santiago", cc: "CL", lat: -33.45, lon: -70.67, sw: 1, dw: 1 },
    Country { name: "United Kingdom", city: "London", cc: "GB", lat: 51.51, lon: -0.13, sw: 3, dw: 9 },
    Country { name: "Ireland", city: "Dublin", cc: "IE", lat: 53.35, lon: -6.26, sw: 1, dw: 3 },
    Country { name: "Germany", city: "Berlin", cc: "DE", lat: 52.52, lon: 13.40, sw: 3, dw: 9 },
    Country { name: "France", city: "Paris", cc: "FR", lat: 48.86, lon: 2.35, sw: 2, dw: 6 },
    Country { name: "Netherlands", city: "Amsterdam", cc: "NL", lat: 52.37, lon: 4.90, sw: 3, dw: 5 },
    Country { name: "Spain", city: "Madrid", cc: "ES", lat: 40.42, lon: -3.70, sw: 2, dw: 3 },
    Country { name: "Italy", city: "Rome", cc: "IT", lat: 41.90, lon: 12.50, sw: 2, dw: 3 },
    Country { name: "Sweden", city: "Stockholm", cc: "SE", lat: 59.33, lon: 18.07, sw: 1, dw: 3 },
    Country { name: "Norway", city: "Oslo", cc: "NO", lat: 59.91, lon: 10.75, sw: 1, dw: 2 },
    Country { name: "Finland", city: "Helsinki", cc: "FI", lat: 60.17, lon: 24.94, sw: 1, dw: 2 },
    Country { name: "Poland", city: "Warsaw", cc: "PL", lat: 52.23, lon: 21.01, sw: 1, dw: 3 },
    Country { name: "Switzerland", city: "Zurich", cc: "CH", lat: 47.38, lon: 8.54, sw: 1, dw: 3 },
    Country { name: "Romania", city: "Bucharest", cc: "RO", lat: 44.43, lon: 26.10, sw: 4, dw: 1 },
    Country { name: "Ukraine", city: "Kyiv", cc: "UA", lat: 50.45, lon: 30.52, sw: 3, dw: 4 },
    Country { name: "Russia", city: "Moscow", cc: "RU", lat: 55.75, lon: 37.62, sw: 15, dw: 4 },
    Country { name: "Turkey", city: "Ankara", cc: "TR", lat: 39.93, lon: 32.85, sw: 3, dw: 2 },
    Country { name: "Israel", city: "Tel Aviv", cc: "IL", lat: 32.08, lon: 34.78, sw: 2, dw: 4 },
    Country { name: "Egypt", city: "Cairo", cc: "EG", lat: 30.04, lon: 31.24, sw: 2, dw: 2 },
    Country { name: "Nigeria", city: "Lagos", cc: "NG", lat: 6.52, lon: 3.38, sw: 4, dw: 1 },
    Country { name: "South Africa", city: "Johannesburg", cc: "ZA", lat: -26.20, lon: 28.05, sw: 1, dw: 2 },
    Country { name: "UAE", city: "Dubai", cc: "AE", lat: 25.20, lon: 55.27, sw: 2, dw: 4 },
    Country { name: "Saudi Arabia", city: "Riyadh", cc: "SA", lat: 24.71, lon: 46.68, sw: 1, dw: 4 },
    Country { name: "Iran", city: "Tehran", cc: "IR", lat: 35.69, lon: 51.39, sw: 8, dw: 2 },
    Country { name: "India", city: "New Delhi", cc: "IN", lat: 28.61, lon: 77.21, sw: 5, dw: 5 },
    Country { name: "Pakistan", city: "Islamabad", cc: "PK", lat: 33.68, lon: 73.05, sw: 3, dw: 1 },
    Country { name: "Kazakhstan", city: "Astana", cc: "KZ", lat: 51.17, lon: 71.43, sw: 2, dw: 1 },
    Country { name: "China", city: "Beijing", cc: "CN", lat: 39.90, lon: 116.41, sw: 17, dw: 6 },
    Country { name: "Hong Kong", city: "Hong Kong", cc: "HK", lat: 22.32, lon: 114.17, sw: 3, dw: 3 },
    Country { name: "South Korea", city: "Seoul", cc: "KR", lat: 37.57, lon: 126.98, sw: 2, dw: 7 },
    Country { name: "North Korea", city: "Pyongyang", cc: "KP", lat: 39.04, lon: 125.76, sw: 6, dw: 1 },
    Country { name: "Japan", city: "Tokyo", cc: "JP", lat: 35.68, lon: 139.69, sw: 1, dw: 7 },
    Country { name: "Taiwan", city: "Taipei", cc: "TW", lat: 25.03, lon: 121.57, sw: 1, dw: 5 },
    Country { name: "Singapore", city: "Singapore", cc: "SG", lat: 1.35, lon: 103.82, sw: 2, dw: 5 },
    Country { name: "Indonesia", city: "Jakarta", cc: "ID", lat: -6.21, lon: 106.85, sw: 3, dw: 2 },
    Country { name: "Thailand", city: "Bangkok", cc: "TH", lat: 13.76, lon: 100.50, sw: 1, dw: 2 },
    Country { name: "Vietnam", city: "Hanoi", cc: "VN", lat: 21.03, lon: 105.85, sw: 5, dw: 2 },
    Country { name: "Philippines", city: "Manila", cc: "PH", lat: 14.60, lon: 120.98, sw: 2, dw: 2 },
    Country { name: "Australia", city: "Sydney", cc: "AU", lat: -33.87, lon: 151.21, sw: 1, dw: 6 },
    Country { name: "New Zealand", city: "Auckland", cc: "NZ", lat: -36.85, lon: 174.76, sw: 1, dw: 2 },
];

pub static VECTORS: &[Vector] = &[
    Vector { name: "DDoS / Volumetric", mitre: "T1498", port: 443, proto: "TCP", sev_min: 2, sev_max: 4, mb_max: 920, w: 14 },
    Vector { name: "Ransomware Deployment", mitre: "T1486", port: 445, proto: "SMB", sev_min: 4, sev_max: 5, mb_max: 80, w: 12 },
    Vector { name: "Spear-Phishing Campaign", mitre: "T1566", port: 587, proto: "SMTP", sev_min: 2, sev_max: 4, mb_max: 3, w: 13 },
    Vector { name: "SQL Injection", mitre: "T1190", port: 443, proto: "HTTPS", sev_min: 3, sev_max: 4, mb_max: 40, w: 10 },
    Vector { name: "Zero-Day Exploitation", mitre: "T1203", port: 8443, proto: "HTTPS", sev_min: 4, sev_max: 5, mb_max: 60, w: 6 },
    Vector { name: "Credential Stuffing", mitre: "T1110", port: 443, proto: "HTTPS", sev_min: 1, sev_max: 3, mb_max: 2, w: 10 },
    Vector { name: "Botnet C2 Beacon", mitre: "T1071", port: 6667, proto: "IRC", sev_min: 2, sev_max: 3, mb_max: 20, w: 8 },
    Vector { name: "Supply Chain Compromise", mitre: "T1195", port: 443, proto: "HTTPS", sev_min: 4, sev_max: 5, mb_max: 120, w: 5 },
    Vector { name: "APT Lateral Movement", mitre: "T1021", port: 3389, proto: "RDP", sev_min: 3, sev_max: 5, mb_max: 300, w: 7 },
    Vector { name: "DNS Tunneling", mitre: "T1071.004", port: 53, proto: "UDP", sev_min: 2, sev_max: 3, mb_max: 8, w: 5 },
    Vector { name: "Adversary-in-the-Middle", mitre: "T1557", port: 80, proto: "HTTP", sev_min: 3, sev_max: 4, mb_max: 50, w: 4 },
    Vector { name: "Insider Data Exfiltration", mitre: "T1041", port: 21, proto: "FTP", sev_min: 3, sev_max: 5, mb_max: 450, w: 6 },
];

pub static SECTORS: &[Sector] = &[
    Sector { name: "Finance & Banking", w: 14 },
    Sector { name: "Government", w: 14 },
    Sector { name: "Cloud & SaaS", w: 12 },
    Sector { name: "Energy & Utilities", w: 10 },
    Sector { name: "Defense & Aerospace", w: 10 },
    Sector { name: "Healthcare", w: 10 },
    Sector { name: "Telecom", w: 8 },
    Sector { name: "Industrial / OT", w: 7 },
    Sector { name: "Transport & Logistics", w: 6 },
    Sector { name: "Education & Research", w: 5 },
];

const IP_FIRST: &[u8] = &[23, 31, 45, 52, 64, 77, 91, 103, 113, 118, 142, 151, 162, 176, 184, 185, 193, 198, 203, 210, 212];

pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Rng(seed | 1)
    }
    pub fn next(&mut self) -> u64 {
        let mut x = self.0;
        x ^= x >> 12;
        x ^= x << 25;
        x ^= x >> 27;
        self.0 = x;
        x.wrapping_mul(0x2545F4914F6CDD1D)
    }
    pub fn f(&mut self) -> f64 {
        (self.next() >> 11) as f64 / (1u64 << 53) as f64
    }
    pub fn range(&mut self, lo: u32, hi: u32) -> u32 {
        if hi <= lo {
            return lo;
        }
        lo + (self.next() % (hi - lo + 1) as u64) as u32
    }
    pub fn pick(&mut self, weights: &[u32]) -> usize {
        let total: u32 = weights.iter().sum();
        let mut r = (self.next() % total as u64) as u32;
        for (i, w) in weights.iter().enumerate() {
            if r < *w {
                return i;
            }
            r -= w;
        }
        weights.len() - 1
    }
}

pub struct Sim {
    rng: Rng,
    next_id: u64,
    tick: u64,
    rate: f64,
    total: u64,
    blocked: u64,
    mitigated: u64,
    vector_counts: Vec<u64>,
    target_counts: Vec<u64>,
    source_counts: Vec<u64>,
    sector_counts: Vec<u64>,
    history: [u32; 60],
    cur_sec: u32,
    active_times: Vec<f64>,
    breach_times: Vec<f64>,
    li_mode: &'static str,
    li_provider: String,
    li_ok: bool,
    li_error: Option<String>,
    li_iocs: usize,
    li_seen: usize,
    li_last: Option<u64>,
    li_fetching: bool,
    li_poll: u64,
}

impl Sim {
    pub fn new() -> Self {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E3779B97F4A7C15);
        Sim {
            rng: Rng::new(seed),
            next_id: 0,
            tick: 0,
            rate: 2.0,
            total: 0,
            blocked: 0,
            mitigated: 0,
            vector_counts: vec![0; VECTORS.len()],
            target_counts: vec![0; COUNTRIES.len()],
            source_counts: vec![0; COUNTRIES.len()],
            sector_counts: vec![0; SECTORS.len()],
            history: [0; 60],
            cur_sec: 0,
            active_times: Vec::new(),
            breach_times: Vec::new(),
            li_mode: "sim",
            li_provider: String::new(),
            li_ok: false,
            li_error: None,
            li_iocs: 0,
            li_seen: 0,
            li_last: None,
            li_fetching: false,
            li_poll: 30,
        }
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_live_status(
        &mut self,
        mode: &'static str,
        provider: &str,
        ok: bool,
        error: Option<String>,
        iocs: usize,
        seen: usize,
        last: Option<u64>,
        fetching: bool,
        poll: u64,
    ) {
        self.li_mode = mode;
        self.li_provider.clear();
        self.li_provider.push_str(provider);
        self.li_ok = ok;
        self.li_error = error;
        self.li_iocs = iocs;
        self.li_seen = seen;
        self.li_last = last;
        self.li_fetching = fetching;
        self.li_poll = poll;
    }

    fn random_ip(&mut self) -> String {
        let a = IP_FIRST[(self.next_idx(IP_FIRST.len() as u32)) as usize];
        format!("{}.{}.{}.{}", a, self.rng.range(0, 255), self.rng.range(0, 255), self.rng.range(1, 254))
    }

    fn next_idx(&mut self, len: u32) -> u32 {
        self.rng.range(0, len - 1)
    }

    pub fn gen_event(&mut self) -> String {
        self.next_id += 1;
        let vw: Vec<u32> = VECTORS.iter().map(|v| v.w).collect();
        let vi = self.rng.pick(&vw);
        let v = &VECTORS[vi];
        let sev = self.rng.range(v.sev_min as u32, v.sev_max as u32) as u8;

        let cw_s: Vec<u32> = COUNTRIES.iter().map(|c| c.sw).collect();
        let cw_d: Vec<u32> = COUNTRIES.iter().map(|c| c.dw).collect();
        let si = self.rng.pick(&cw_s);
        let mut di = self.rng.pick(&cw_d);
        let mut guard = 0;
        while di == si && guard < 12 {
            di = self.rng.pick(&cw_d);
            guard += 1;
        }

        let sec_w: Vec<u32> = SECTORS.iter().map(|s| s.w).collect();
        let seci = self.rng.pick(&sec_w);

        let roll = self.rng.range(0, 99);
        let status = match sev {
            5 => {
                if roll < 22 {
                    "BREACH"
                } else if roll < 40 {
                    "ACTIVE"
                } else if roll < 70 {
                    "MITIGATED"
                } else {
                    "BLOCKED"
                }
            }
            4 => {
                if roll < 6 {
                    "ACTIVE"
                } else if roll < 36 {
                    "MITIGATED"
                } else {
                    "BLOCKED"
                }
            }
            3 => {
                if roll < 20 {
                    "MITIGATED"
                } else {
                    "BLOCKED"
                }
            }
            _ => {
                if roll < 12 {
                    "MITIGATED"
                } else {
                    "BLOCKED"
                }
            }
        };

        let mb = match sev {
            5 => self.rng.range(v.mb_max / 3 + 1, v.mb_max),
            _ => 1 + (self.rng.range(0, 999) as u64 * self.rng.range(0, 999) as u64 / 999) as u32 % v.mb_max.max(1),
        };
        let conf = self.rng.range(82, 99);
        let sip = self.random_ip();
        let dip = self.random_ip();

        self.total += 1;
        match status {
            "BLOCKED" => self.blocked += 1,
            "MITIGATED" => self.mitigated += 1,
            _ => {}
        }
        self.vector_counts[vi] += 1;
        self.source_counts[si] += 1;
        self.target_counts[di] += 1;
        self.sector_counts[seci] += 1;
        self.cur_sec += 1;

        let now_s = self.tick as f64 * 0.1;
        if status == "ACTIVE" || status == "BREACH" {
            self.active_times.push(now_s);
        }
        if status == "BREACH" {
            self.breach_times.push(now_s);
        }
        let cutoff = now_s - 30.0;
        self.active_times.retain(|t| *t >= cutoff);
        self.breach_times.retain(|t| *t >= cutoff);

        let ts = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        let s = &COUNTRIES[si];
        let d = &COUNTRIES[di];

        format!(
            "{{\"type\":\"event\",\"event\":{{\"id\":{},\"ts\":{},\"vector\":\"{}\",\"mitre\":\"{}\",\"sev\":{},\"port\":{},\"proto\":\"{}\",\"sector\":\"{}\",\"status\":\"{}\",\"source\":{{\"name\":\"{}\",\"city\":\"{}\",\"cc\":\"{}\",\"lat\":{:.3},\"lon\":{:.3}}},\"target\":{{\"name\":\"{}\",\"city\":\"{}\",\"cc\":\"{}\",\"lat\":{:.3},\"lon\":{:.3}}},\"sip\":\"{}\",\"dip\":\"{}\",\"devices\":{},\"conf\":{}}}}}",
            self.next_id, ts, v.name, v.mitre, sev, v.port, v.proto, SECTORS[seci].name, status,
            s.name, s.city, s.cc, s.lat, s.lon, d.name, d.city, d.cc, d.lat, d.lon,
            sip, dip, mb, conf
        )
    }

    pub fn gen_live_event(&mut self, ioc: &LiveIoc, target_cc: &str) -> String {
        self.next_id += 1;
        let vi = ioc.vector_idx.min(VECTORS.len() - 1);
        let v = &VECTORS[vi];
        let sev = ioc.sev.clamp(1, 5);

        let si = country_index(&ioc.cc).unwrap_or(0);
        let cw_d: Vec<u32> = COUNTRIES.iter().map(|c| c.dw).collect();
        let mut di = if target_cc != "GLOBAL" { country_index(target_cc).unwrap_or(0) } else { self.rng.pick(&cw_d) };
        if di == si {
            di = self.rng.pick(&cw_d);
        }
        let mut guard = 0;
        while di == si && guard < 12 {
            di = self.rng.pick(&cw_d);
            guard += 1;
        }
        if di == si {
            di = (si + 1) % COUNTRIES.len();
        }
        let sec_w: Vec<u32> = SECTORS.iter().map(|s| s.w).collect();
        let seci = self.rng.pick(&sec_w);

        let roll = self.rng.range(0, 99);
        let status = match sev {
            5 => {
                if roll < 8 {
                    "BREACH"
                } else if roll < 28 {
                    "ACTIVE"
                } else if roll < 62 {
                    "MITIGATED"
                } else {
                    "BLOCKED"
                }
            }
            4 => {
                if roll < 5 {
                    "ACTIVE"
                } else if roll < 34 {
                    "MITIGATED"
                } else {
                    "BLOCKED"
                }
            }
            3 => {
                if roll < 18 {
                    "MITIGATED"
                } else {
                    "BLOCKED"
                }
            }
            _ => {
                if roll < 10 {
                    "MITIGATED"
                } else {
                    "BLOCKED"
                }
            }
        };

        let conf = self.rng.range(86, 99);
        let dip = self.random_ip();

        self.total += 1;
        match status {
            "BLOCKED" => self.blocked += 1,
            "MITIGATED" => self.mitigated += 1,
            _ => {}
        }
        self.vector_counts[vi] += 1;
        self.source_counts[si] += 1;
        self.target_counts[di] += 1;
        self.sector_counts[seci] += 1;
        self.cur_sec += 1;

        let now_s = self.tick as f64 * 0.1;
        if status == "ACTIVE" || status == "BREACH" {
            self.active_times.push(now_s);
        }
        if status == "BREACH" {
            self.breach_times.push(now_s);
        }
        let cutoff = now_s - 30.0;
        self.active_times.retain(|t| *t >= cutoff);
        self.breach_times.retain(|t| *t >= cutoff);

        let ts = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis() as u64).unwrap_or(0);
        let s = &COUNTRIES[si];
        let d = &COUNTRIES[di];

        format!(
            "{{\"type\":\"event\",\"event\":{{\"id\":{},\"ts\":{},\"vector\":\"{}\",\"mitre\":\"{}\",\"sev\":{},\"port\":{},\"proto\":\"{}\",\"sector\":\"{}\",\"status\":\"{}\",\"source\":{{\"name\":\"{}\",\"city\":\"{}\",\"cc\":\"{}\",\"lat\":{:.3},\"lon\":{:.3}}},\"target\":{{\"name\":\"{}\",\"city\":\"{}\",\"cc\":\"{}\",\"lat\":{:.3},\"lon\":{:.3}}},\"sip\":\"{}\",\"dip\":\"{}\",\"conf\":{},\"note\":\"{}\",\"feed\":\"{}\",\"live\":true}}}}",
            self.next_id,
            ts,
            v.name,
            v.mitre,
            sev,
            ioc.port,
            json_escape(&ioc.proto),
            SECTORS[seci].name,
            status,
            s.name,
            s.city,
            s.cc,
            s.lat,
            s.lon,
            d.name,
            d.city,
            d.cc,
            d.lat,
            d.lon,
            json_escape(&ioc.ip),
            dip,
            conf,
            json_escape(&ioc.note),
            json_escape(&ioc.source)
        )
    }

    fn advance_second(&mut self) {
        self.history.copy_within(1..60, 0);
        self.history[59] = self.cur_sec;
        self.cur_sec = 0;
    }

    pub fn stats_body(&mut self) -> String {
        let per_min: u32 = self.history.iter().sum::<u32>() + self.cur_sec;
        let blocked_pct = if self.total > 0 {
            ((self.blocked + self.mitigated) as f64 / self.total as f64) * 100.0
        } else {
            0.0
        };

        let now_s = self.tick as f64 * 0.1;
        let active_recent = self.active_times.iter().filter(|t| **t >= now_s - 12.0).count();
        let breaches_recent = self.breach_times.iter().filter(|t| **t >= now_s - 60.0).count();
        let (defcon, threat) = if active_recent >= 10 {
            (1, "CRITICAL")
        } else if active_recent >= 6 {
            (2, "SEVERE")
        } else if active_recent >= 3 {
            (3, "ELEVATED")
        } else if active_recent >= 1 {
            (4, "GUARDED")
        } else {
            (5, "NORMAL")
        };

        let mut vectors: Vec<(&str, u64)> = VECTORS.iter().zip(self.vector_counts.iter()).map(|(v, c)| (v.name, *c)).collect();
        vectors.sort_by(|a, b| b.1.cmp(&a.1));
        let vectors_json: Vec<String> = vectors.iter().take(6).map(|(n, c)| format!("{{\"n\":\"{}\",\"c\":{}}}", n, c)).collect();

        let mut targets: Vec<(&str, &str, u64)> = COUNTRIES.iter().zip(self.target_counts.iter()).map(|(c, n)| (c.cc, c.name, *n)).collect();
        targets.sort_by(|a, b| b.2.cmp(&a.2));
        let targets_json: Vec<String> = targets
            .iter()
            .take(8)
            .map(|(cc, n, c)| format!("{{\"cc\":\"{}\",\"name\":\"{}\",\"c\":{}}}", cc, n, c))
            .collect();

        let mut sources: Vec<(&str, &str, u64)> = COUNTRIES.iter().zip(self.source_counts.iter()).map(|(c, n)| (c.cc, c.name, *n)).collect();
        sources.sort_by(|a, b| b.2.cmp(&a.2));
        let sources_json: Vec<String> = sources
            .iter()
            .take(6)
            .map(|(cc, n, c)| format!("{{\"cc\":\"{}\",\"name\":\"{}\",\"c\":{}}}", cc, n, c))
            .collect();

        let mut sectors: Vec<(&str, u64)> = SECTORS.iter().zip(self.sector_counts.iter()).map(|(s, c)| (s.name, *c)).collect();
        sectors.sort_by(|a, b| b.1.cmp(&a.1));
        let sectors_json: Vec<String> = sectors.iter().take(6).map(|(n, c)| format!("{{\"n\":\"{}\",\"c\":{}}}", n, c)).collect();

        let hist_json: Vec<String> = self.history.iter().map(|v| v.to_string()).collect();

        let live_error = match &self.li_error {
            Some(e) => format!("\"{}\"", json_escape(e)),
            None => "null".to_string(),
        };
        let live_last = match self.li_last {
            Some(t) => t.to_string(),
            None => "null".to_string(),
        };

        format!(
            "\"total\":{},\"perMin\":{},\"active\":{},\"breaches\":{},\"blocked\":{},\"blockedPct\":{:.1},\"defcon\":{},\"threat\":\"{}\",\"rate\":{:.2},\"vectors\":[{}],\"targets\":[{}],\"sources\":[{}],\"sectors\":[{}],\"history\":[{}],\"live\":{{\"mode\":\"{}\",\"provider\":\"{}\",\"ok\":{},\"error\":{},\"iocs\":{},\"seen\":{},\"lastFetch\":{},\"fetching\":{},\"poll\":{}}}",
            self.total,
            per_min,
            active_recent,
            breaches_recent,
            self.blocked + self.mitigated,
            blocked_pct,
            defcon,
            threat,
            self.rate,
            vectors_json.join(","),
            targets_json.join(","),
            sources_json.join(","),
            sectors_json.join(","),
            hist_json.join(","),
            self.li_mode,
            json_escape(&self.li_provider),
            self.li_ok,
            live_error,
            self.li_iocs,
            self.li_seen,
            live_last,
            self.li_fetching,
            self.li_poll
        )
    }

    pub fn recommendations_json(&mut self) -> String {
        let now_s = self.tick as f64 * 0.1;
        let active_recent = self.active_times.iter().filter(|t| **t >= now_s - 12.0).count();
        let breaches_recent = self.breach_times.iter().filter(|t| **t >= now_s - 60.0).count();
        let (defcon, threat) = if active_recent >= 10 {
            (1, "CRITICAL")
        } else if active_recent >= 6 {
            (2, "SEVERE")
        } else if active_recent >= 3 {
            (3, "ELEVATED")
        } else if active_recent >= 1 {
            (4, "GUARDED")
        } else {
            (5, "NORMAL")
        };
        let mut vectors: Vec<(&str, u64, &str)> = VECTORS.iter().zip(self.vector_counts.iter()).map(|(v, c)| (v.name, *c, v.mitre)).collect();
        vectors.sort_by(|a, b| b.1.cmp(&a.1));
        let mut sectors: Vec<(&str, u64)> = SECTORS.iter().zip(self.sector_counts.iter()).map(|(s, c)| (s.name, *c)).collect();
        sectors.sort_by(|a, b| b.1.cmp(&a.1));
        crate::advice::for_posture(threat, defcon, &vectors, &sectors, active_recent, breaches_recent).to_string()
    }

    pub fn stats_message(&mut self) -> String {
        format!("{{\"type\":\"stats\",\"stats\":{{{}}}}}", self.stats_body())
    }
}

pub fn spawn(
    tx: broadcast::Sender<String>,
    shared: Arc<Mutex<Sim>>,
    cfg: Arc<Mutex<Config>>,
    live_state: Arc<Mutex<LiveState>>,
    history: Arc<crate::history::History>,
) {
    tokio::spawn(async move {
        let mut ticker = tokio::time::interval(std::time::Duration::from_millis(100));
        let mut acc = 0.0f64;
        loop {
            ticker.tick().await;
            let (mode, provider, api_key, poll_secs, target, live_rate) = {
                let c = cfg.lock().unwrap();
                (c.mode.clone(), c.provider.clone(), c.api_key.clone(), c.poll_secs, c.target.clone(), c.rate)
            };

            if mode == "live" {
                let start_fetch = {
                    let mut ls = live_state.lock().unwrap();
                    let due = match ls.last_attempt {
                        Some(t) => t.elapsed().as_secs_f64() >= poll_secs as f64,
                        None => true,
                    };
                    if due && !ls.fetching {
                        ls.fetching = true;
                        ls.last_attempt = Some(Instant::now());
                        true
                    } else {
                        false
                    }
                };
                if start_fetch {
                    let live_c = live_state.clone();
                    let prov = provider.clone();
                    let key = api_key.clone();
                    let gen = live_state.lock().unwrap().generation;
                    tokio::task::spawn_blocking(move || {
                        let res = live::fetch(&prov, &key);
                        let mut ls = live_c.lock().unwrap();
                        ls.fetching = false;
                        if ls.generation != gen {
                            return;
                        }
                        match res {
                            Ok(iocs) => {
                                ls.seen = iocs.len();
                                ls.buffer = iocs;
                                ls.last_ok = Some(SystemTime::now());
                                ls.last_error = None;
                                ls.provider = prov;
                            }
                            Err(e) => {
                                ls.last_error = Some(e);
                            }
                        }
                    });
                }
            }

            let mut sim = shared.lock().unwrap();
            sim.tick += 1;
            let mut events: Vec<String> = Vec::new();
            if mode == "live" {
                sim.rate = live_rate;
                acc += live_rate * 0.1;
                while acc >= 1.0 {
                    let ioc = {
                        let ls = live_state.lock().unwrap();
                        if ls.buffer.is_empty() {
                            None
                        } else {
                            let idx = (sim.rng.next() % ls.buffer.len() as u64) as usize;
                            Some(ls.buffer[idx].clone())
                        }
                    };
                    match ioc {
                        Some(i) => {
                            acc -= 1.0;
                            events.push(sim.gen_live_event(&i, &target));
                        }
                        None => break,
                    }
                }
                if acc > 5.0 {
                    acc = 0.0;
                }
            } else {
                let t = sim.tick as f64 * 0.1;
                let jitter = (sim.rng.f() - 0.5) * 0.9;
                sim.rate = (1.9 + 1.05 * (t / 13.0).sin() + 0.7 * (t / 4.3).sin() + jitter).clamp(0.5, 4.2);
                acc += sim.rate * 0.1;
                while acc >= 1.0 {
                    acc -= 1.0;
                    events.push(sim.gen_event());
                }
            }
            for e in events {
                if let Ok(ev) = serde_json::from_str::<serde_json::Value>(&e) {
                    if let Some(ev_obj) = ev.get("event") {
                        history.push_event(ev_obj);
                    }
                }
                let _ = tx.send(e);
            }
            if sim.tick % 10 == 0 {
                sim.advance_second();
                let (ok, err, iocs, seen, last, fetching, prov) = {
                    let ls = live_state.lock().unwrap();
                    (
                        ls.last_ok.is_some() && ls.last_error.is_none(),
                        ls.last_error.clone(),
                        ls.buffer.len(),
                        ls.seen,
                        live::unix_secs(ls.last_ok),
                        ls.fetching,
                        ls.provider.clone(),
                    )
                };
                let mode_static: &'static str = if mode == "live" { "live" } else { "sim" };
                let shown_provider = if mode == "live" { prov } else { provider.clone() };
                sim.set_live_status(mode_static, &shown_provider, ok, err, iocs, seen, last, fetching, poll_secs);
                let msg = sim.stats_message();
                let _ = tx.send(msg);
            }
        }
    });
}
