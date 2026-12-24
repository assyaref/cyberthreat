# SENTINEL // Global Cyber Threat Grid

> Built by **ASSYAREF.DEV**

Aplikasi pemantauan serangan cyber global real-time dengan tampilan 3D ala command center intelijen.

- **Backend**: Rust (Axum + Tokio) - simulator SIGINT global, feed data nyata, REST API, WebSocket streaming.
- **Frontend**: WebGL 3D (Three.js) - globe interaktif, lintasan serangan animasi, HUD klasifikasi.
- **Data**: mode SIMULATION (simulasi internal) atau LIVE FEED (data nyata: Feodo Tracker / AbuseIPDB), 46 negara, 12 vektor serangan, 10 sektor industri.
- **TRACE / IOC Lookup**: cek IP, domain, atau URL langsung dari UI - hasil + lokasi dipetakan ke globe.
- **Rekomendasi Mitigasi**: panel `MITIGATION ADVISORY` + modal playbook berisi rekomendasi prioritas (CRITICAL/HIGH/MEDIUM) dari postur, vektor serangan, dan sektor target; setiap hasil TRACE juga menyertakan rekomendasi tindak lanjut.

## Menjalankan

```powershell
# dari root project
.\target\release\sentinel.exe
```

Lalu buka: **http://127.0.0.1:8787**

Port bisa diganti: `$env:PORT=9000; .\target\release\sentinel.exe`

Build ulang (jika mengubah kode):

```powershell
cargo build --release
```

## Sumber Data Nyata

Klik tombol **`SOURCE: SIM`** di kanan atas untuk membuka modal **SIGINT DATA SOURCE CONFIGURATION**:

- **Operation mode**: `SIMULATION` atau `LIVE FEED`. Saat `LIVE`, semua event di globe berasal dari feed nyata penyedia (bukan simulasi).
- **Provider**:
  - **Feodo Tracker** (abuse.ch) - server C2 botnet & malware (IP, port, negara, keluarga malware). Publik, tanpa API key.
  - **AbuseIPDB Blacklist** - host berbahaya dengan confidence >= 90. Butuh API key gratis dari abuseipdb.com.
- **Abuse.ch Auth-Key** (opsional) - untuk lookup ThreatFox & URLhaus di fitur TRACE. Gratis di auth.abuse.ch.
- **Protected target** - negara yang menjadi target serangan (atau `GLOBAL` untuk target acak).
- **Poll interval** dan **event rate** bisa diatur.
- Tombol **TEST CONNECTION** mengecek provider sebelum diterapkan; **APPLY & ACTIVATE** langsung mengaktifkan tanpa restart.

Konfigurasi disimpan di `sentinel-config.json` di folder yang sama dengan executable.

## TRACE / IOC Lookup

Di bar **TRACE** (bawah tengah), masukkan:

- IP address, mis. `50.16.16.211`
- Domain, mis. `example.com`
- URL, mis. `https://example.com/path`

Tekan ENTER / ANALYZE. Sistem me-resolve DNS, mencari geolokasi (ipwho.is), mencocokkan daftar Feodo Tracker, dan bila API key / Auth-Key tersedia juga cek AbuseIPDB, ThreatFox, dan URLhaus. Hasil menampilkan verdict (`MALICIOUS` / `SUSPICIOUS` / `NO THREAT FOUND` / `INCONCLUSIVE`), threat score, detail per sumber, lalu memplot lokasinya di globe dengan target lock dan lintasan serangan.

Deep-link untuk pengujian: `#source` membuka modal, `#trace=50.16.16.211` menjalankan lookup otomatis.

## Fitur

- Globe 3D berputar (drag untuk rotasi, scroll untuk zoom) dengan tekstur bumi, city lights, dan grid lat/lon.
- Lintasan serangan berupa busur 3D berwarna sesuai severity, paket berjalan, ping sumber, dan ring dampak di target.
- Panel postur: DEFCON/threat level, total ancaman, serangan/menit, % intersepsi, insiden aktif, grafik tempo 60 detik.
- Bar peringkat: vektor serangan, sektor target, negara target, negara asal.
- Feed SIGINT live dengan filter severity, pause, klik baris untuk fokus kamera ke target. Event LIVE menampilkan detail indikator (mis. `QakBot · AMAZON-AES · C2 ONLINE`).
- Ticker intelijen berjalan, jam Zulu (UTC), boot sequence, dan alert audio opsional (WebAudio).
- Semua aset (HTML/CSS/JS, Three.js, tekstur) di-embed ke binary - single executable.

## Endpoint

| Path | Keterangan |
| --- | --- |
| `GET /` | Aplikasi web |
| `GET /api/stats` | Snapshot statistik + status feed live (JSON) |
| `GET /api/config` | Konfigurasi sumber data + daftar provider & negara target |
| `POST /api/config` | Ubah konfigurasi (`mode`, `provider`, `apiKey`, `abuseKey`, `pollSecs`, `target`, `rate`) |
| `POST /api/test` | Test koneksi provider (`{ "provider": "feodo" \| "abuseipdb", "apiKey"?: "..." }`) |
| `GET /api/recommendations` | Rekomendasi mitigasi prioritas dari postur & serangan terkini |
| `POST /api/lookup` | Cek IP / domain / URL (`{ "input": "..." }`) - termasuk rekomendasi tindak lanjut |
| `GET /ws` | WebSocket: pesan `hello`, `event`, `stats` |

## Struktur

```
Cargo.toml
src/main.rs        # server Axum, routing, WebSocket, embedded assets
src/sim.rs         # simulator + mode live + agregasi statistik
src/config.rs      # konfigurasi sumber data (persisted ke sentinel-config.json)
src/live.rs        # feed nyata: Feodo Tracker, AbuseIPDB
src/lookup.rs      # TRACE: DNS, geo ipwho.is, Feodo, AbuseIPDB, ThreatFox, URLhaus
src/advice.rs      # aturan rekomendasi mitigasi (postur, vektor, sektor, lookup)
static/index.html  # markup HUD
static/style.css   # tema command center
static/app.js      # scene Three.js, arcs, UI, WebSocket client
static/vendor/     # three.module.js
static/textures/   # tekstur bumi & city lights
```
