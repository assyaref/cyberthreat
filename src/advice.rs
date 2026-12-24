use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};

fn vector_tip(name: &str) -> (&'static str, &'static str) {
    match name {
        "DDoS / Volumetric" => (
            "Aktifkan rate limiting & mitigasi DDoS",
            "Pasang rate limiting di edge/WAF, aktifkan layanan anti-DDoS/scrubbing, dan siapkan failover BGP/anycast. Uji runbook eskalasi dan kapasitas uplink.",
        ),
        "Ransomware Deployment" => (
            "Verifikasi backup offline & isolasi segmen terdampak",
            "Pastikan backup 3-2-1 immutable dapat direstore, uji prosedur pemulihan sekarang, blokir SMB/RDP dari internet, dan terapkan segmentasi jaringan.",
        ),
        "Spear-Phishing Campaign" => (
            "Perketat filter email & deteksi lampiran berbahaya",
            "Aktifkan DMARC/DKIM/SPF, sandbox lampiran & tautan, blokir makro Office dari internet, lalu jalankan simulasi phishing untuk pengguna berisiko.",
        ),
        "SQL Injection" => (
            "Audit validasi input & aktifkan proteksi WAF",
            "Review query agar memakai parameterized statement, aktifkan WAF OWASP CRS mode blocking, patch framework/CMS, dan batasi hak akses akun database.",
        ),
        "Zero-Day Exploitation" => (
            "Terapkan virtual patching & threat hunting",
            "Pasang aturan virtual patching di WAF/IPS, pantau advisory vendor untuk IoC, siapkan rollback, dan kurangi attack surface dengan menonaktifkan layanan tak perlu.",
        ),
        "Credential Stuffing" => (
            "Wajibkan MFA & deteksi lonjakan login gagal",
            "Aktifkan MFA di semua akun penting, rate limit login, blokir IP dengan banyak percobaan gagal, dan pantau kebocoran kredensial karyawan.",
        ),
        "Botnet C2 Beacon" => (
            "Blokir IOC C2 & perketat egress filtering",
            "Tambahkan IP/domain C2 (Feodo/AbuseIPDB) ke firewall, DNS sinkhole, dan blocklist endpoint. Batasi koneksi keluar dan pantau beacon periodik ke port non-standar.",
        ),
        "Supply Chain Compromise" => (
            "Audit dependensi & verifikasi integritas pasokan",
            "Aktifkan SBOM dan signature verification, tinjau paket/update pihak ketiga, batasi akses vendor ke sistem internal, dan pin versi dependensi.",
        ),
        "APT Lateral Movement" => (
            "Segmentasi jaringan & least privilege",
            "Kurangi hak akses (least privilege), nonaktifkan RDP/SMB terbuka, gunakan jump host + MFA, dan pantau anomali autentikasi antar-segmen.",
        ),
        "DNS Tunneling" => (
            "Pantau query DNS anomali & batasi resolver",
            "Log seluruh query DNS, batasi resolver keluar hanya ke server internal, deteksi volume/TXT record besar atau subdomain acak yang mencurigakan.",
        ),
        "Adversary-in-the-Middle" => (
            "Paksa enkripsi end-to-end & certificate pinning",
            "Aktifkan HTTPS/HSTS dan certificate pinning, deteksi ARP spoofing/rogue AP, serta perketat keamanan Wi-Fi dan segmen jaringan tamu.",
        ),
        "Insider Data Exfiltration" => (
            "Terapkan DLP & pantau perilaku akses data",
            "Aktifkan DLP, batasi transfer data keluar (USB/cloud), pantau akses atipikal dan volume unduhan besar, serta terapkan pemisahan tugas.",
        ),
        _ => (
            "Tinjau kontrol keamanan terkait vektor ini",
            "Validasi aturan deteksi, perketat konfigurasi layanan yang terpapar, dan pastikan tim SOC menindaklanjuti temuan.",
        ),
    }
}

fn sector_tip(name: &str) -> (&'static str, &'static str) {
    match name {
        "Finance & Banking" => (
            "Perketat kontrol transaksi & anti-fraud",
            "Target utama sektor keuangan: perkuat MFA transaksi, monitor fraud real-time, dan uji prosedur tanggap insiden pembayaran.",
        ),
        "Government" => (
            "Kunci akun istimewa & lindungi data publik",
            "Target utama sektor pemerintahan: audit hak akses admin, terapkan MFA ketat, dan segmenkan sistem layanan publik dari jaringan internal.",
        ),
        "Cloud & SaaS" => (
            "Audit IAM, kunci API & bucket terekspos",
            "Tinjau izin IAM berlebihan, rotasi kunci API yang bocor, aktifkan logging cloud trail, dan pastikan storage/object tidak terbuka publik.",
        ),
        "Energy & Utilities" => (
            "Review keamanan OT/ICS & isolasi jaringan kontrol",
            "Target utama sektor energi: isolasi jaringan OT dari IT, pantau protokol industrial, dan siapkan rencana kontinjensi operasional.",
        ),
        "Defense & Aerospace" => (
            "Perketat perlindungan data rahasia & rantai pasok",
            "Terapkan kontrol akses berbasis klasifikasi, audit vendor/partner, dan pantau exfiltrasi data sensitif.",
        ),
        "Healthcare" => (
            "Lindungi data pasien & segmen perangkat medis",
            "Terapkan enkripsi data rekam medis, segmen perangkat medis/IIoT, dan siapkan prosedur darurat bila sistem layanan terganggu.",
        ),
        "Telecom" => (
            "Amankan infrastruktur inti & signaling",
            "Pantau anomali jaringan inti, perketat akses ke perangkat jaringan, dan terapkan filtering pada layanan signaling.",
        ),
        "Industrial / OT" => (
            "Terapkan zona & konduit pada jaringan OT",
            "Pisahkan jaringan kontrol dari internet, pasang firewall industri, dan pantau perubahan konfigurasi PLC/SCADA.",
        ),
        "Transport & Logistics" => (
            "Amankan sistem operasional & rantai pengiriman",
            "Segmentasi sistem pemesanan/pelacakan, pantau akses mitra logistik, dan siapkan fallback operasional manual.",
        ),
        "Education & Research" => (
            "Amankan akun riset & perangkat kampus",
            "Perketat keamanan akun akademik (MFA), patching perangkat bersama, dan blokir akses ke data riset sensitif.",
        ),
        _ => (
            "Tinjau kontrol keamanan sektor target",
            "Perkuat kontrol akses, segmentasi, dan pemantauan pada sektor yang paling banyak menjadi target.",
        ),
    }
}

pub fn for_posture(
    threat: &str,
    defcon: u8,
    vectors: &[(&str, u64, &str)],
    sectors: &[(&str, u64)],
    active: usize,
    breaches: usize,
) -> Value {
    let mut items: Vec<(u8, u64, Value)> = Vec::new();
    let mut push = |rank: u8, score: u64, priority: &str, title: &str, detail: String, mitre: &str, source: &str, hits: u64| {
        items.push((
            rank,
            score,
            json!({
                "priority": priority,
                "title": title,
                "detail": detail,
                "mitre": mitre,
                "source": source,
                "hits": hits
            }),
        ));
    };

    let crisis = breaches > 0 || threat == "CRITICAL" || threat == "SEVERE" || defcon <= 2;

    if breaches > 0 {
        push(
            0,
            1000,
            "CRITICAL",
            "Aktifkan Incident Response sekarang",
            format!(
                "{} insiden BREACH terdeteksi dalam 60 detik terakhir. Isolasi host terdampak, aktifkan prosedur eskalasi SOC, dan mulai pencatatan forensik.",
                breaches
            ),
            "",
            "posture",
            breaches as u64,
        );
    } else if active >= 5 || threat == "CRITICAL" || defcon <= 2 {
        push(
            0,
            900,
            "HIGH",
            "Tingkatkan postur pertahanan",
            format!(
                "{} insiden ACTIVE dengan status {} (DEFCON {}). Aktifkan heightened monitoring, perketat aturan firewall sementara, dan siagakan tim on-call.",
                active, threat, defcon
            ),
            "",
            "posture",
            active as u64,
        );
    } else {
        push(
            2,
            60,
            "MEDIUM",
            "Pertahankan higiene keamanan dasar",
            "Tidak ada breach aktif terdeteksi. Lanjutkan patch rutin, tinjau log autentikasi, dan pastikan backup teruji secara berkala."
                .to_string(),
            "",
            "posture",
            0,
        );
    }

    for (i, (name, count, mitre)) in vectors.iter().filter(|(_, c, _)| *c > 0).take(4).enumerate() {
        let (title, detail) = vector_tip(name);
        let pri = if i == 0 {
            if crisis {
                "CRITICAL"
            } else {
                "HIGH"
            }
        } else if i == 1 {
            "HIGH"
        } else {
            "MEDIUM"
        };
        let rank = match pri {
            "CRITICAL" => 0,
            "HIGH" => 1,
            _ => 2,
        };
        push(rank, *count, pri, title, detail.to_string(), mitre, "vector", *count);
    }

    if let Some((name, count)) = sectors.iter().find(|(_, c)| *c > 0) {
        let (title, detail) = sector_tip(name);
        push(2, (*count).min(900), "MEDIUM", title, detail.to_string(), "", "sector", *count);
    }

    items.sort_by(|a, b| a.0.cmp(&b.0).then(b.1.cmp(&a.1)));
    let list: Vec<Value> = items.into_iter().take(8).map(|(_, _, v)| v).collect();

    let now = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
    json!({
        "generatedAt": now,
        "posture": { "defcon": defcon, "threat": threat, "active": active, "breaches": breaches },
        "items": list
    })
}

pub fn for_lookup(kind: &str, verdict: &str, target: &str, intel_checked: bool) -> Vec<Value> {
    let mut out: Vec<Value> = Vec::new();
    let mut add = |priority: &str, title: &str, detail: String| {
        out.push(json!({ "priority": priority, "title": title, "detail": detail }));
    };
    match verdict {
        "MALICIOUS" => {
            add(
                "CRITICAL",
                "Blokir segera di semua perimetri",
                format!(
                    "Tambahkan {} ke firewall/edge, DNS sinkhole, dan blocklist web proxy. Jika berupa URL, blokir juga di email gateway dan peringatkan pengguna.",
                    target
                ),
            );
            add(
                "HIGH",
                "Cari & isolasi host yang sudah berkomunikasi",
                "Telusuri log firewall/EDR/DHCP untuk koneksi keluar ke alamat ini (30 hari terakhir); isolasi host terdampak dan ambil bukti forensik."
                    .to_string(),
            );
            add(
                "HIGH",
                "Laporkan IoC & rotasi kredensial",
                "Laporkan indikator ini ke AbuseIPDB / abuse.ch / tim CERT. Jika host internal sempat terhubung, rotasi kredensial dan sesi yang terkait."
                    .to_string(),
            );
            if kind == "URL" || kind == "DOMAIN" {
                add(
                    "MEDIUM",
                    "Telusuri domain induk & pola kampanye",
                    "Cek domain/URL serupa yang mungkin dipakai kampanye yang sama, lalu tambahkan ke aturan deteksi phishing."
                        .to_string(),
                );
            }
        }
        "SUSPICIOUS" => {
            add(
                "HIGH",
                "Pantau koneksi & aktifkan logging tambahan",
                format!("Awasi lalu lintas keluar/masuk ke {} dan aktifkan log DNS/firewall pada host yang terlibat.", target),
            );
            add(
                "MEDIUM",
                "Verifikasi reputasi lanjutan",
                "Cek silang di VirusTotal, AbuseIPDB, dan sumber intel lain; konfirmasi apakah host memang sah melayani alamat ini."
                    .to_string(),
            );
            add(
                "MEDIUM",
                "Batasi akses sementara",
                "Terapkan allowlist egress sementara untuk host yang berkomunikasi dengan alamat ini sampai keyakinan meningkat."
                    .to_string(),
            );
        }
        "NO THREAT FOUND" => {
            add(
                "LOW",
                "Tidak ada indikasi berbahaya dari sumber yang dicek",
                "DNS, geolokasi, dan sumber reputasi yang aktif tidak menemukan indikasi berbahaya. Tetap pantau berkala — reputasi IP dapat berubah."
                    .to_string(),
            );
            if intel_checked {
                add(
                    "LOW",
                    "Lengkapi sumber intel untuk keyakinan lebih tinggi",
                    "Tambahkan API key AbuseIPDB dan Auth-Key abuse.ch di menu DATA SOURCE agar pengecekan reputasi lebih lengkap."
                        .to_string(),
                );
            }
        }
        _ => {
            add(
                "HIGH",
                "Lakukan verifikasi manual",
                "Tidak ada sumber reputasi yang menjawab. Cek manual di VirusTotal / AbuseIPDB / URLhaus dan pastikan apakah host memang sah melayani alamat ini."
                    .to_string(),
            );
            add(
                "MEDIUM",
                "Lengkapi kredensial intel",
                "Atur API key AbuseIPDB dan Auth-Key abuse.ch di menu DATA SOURCE agar pengecekan reputasi berjalan otomatis."
                    .to_string(),
            );
        }
    }
    out
}
