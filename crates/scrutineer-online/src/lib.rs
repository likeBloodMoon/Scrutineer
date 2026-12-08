use std::borrow::Borrow;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::hash::Hash;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::Path;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

const LOBBY_HOSTS: [&str; 1] = ["http://93.57.10.21"];
const KUNOS_USER_AGENT: &str = "Assetto Corsa Launcher";

/// Single shared synchronous HTTP agent (reuses TCP keep-alive connections with zero Tokio/async overhead).
fn http_agent() -> &'static ureq::Agent {
    static AGENT: OnceLock<ureq::Agent> = OnceLock::new();
    AGENT.get_or_init(|| {
        let cfg = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(10)))
            .user_agent(KUNOS_USER_AGENT)
            .http_status_as_error(false)
            .build();
        ureq::Agent::new_with_config(cfg)
    })
}

fn short_http_agent() -> &'static ureq::Agent {
    static SHORT: OnceLock<ureq::Agent> = OnceLock::new();
    SHORT.get_or_init(|| {
        let cfg = ureq::Agent::config_builder()
            .timeout_global(Some(Duration::from_secs(4)))
            .user_agent(KUNOS_USER_AGENT)
            .http_status_as_error(false)
            .build();
        ureq::Agent::new_with_config(cfg)
    })
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ServerInfo {
    pub ip: String,
    pub port: u16,
    pub cport: u16,
    pub tport: u16,
    pub name: String,
    pub track_raw: String,
    pub track_id: String,
    pub layout_id: String,
    pub cars: Vec<String>,
    pub clients: u32,
    pub max_clients: u32,
    pub password: bool,
    pub country: String,
    pub ping_ms: Option<u32>,
    pub time_left_secs: u64,
    /// Minimum Custom Shaders Patch build encoded in `csp/<ver>/../<track>`, if present.
    #[serde(default)]
    pub min_csp: Option<u32>,
    /// Pre-lowercased haystack (`name + track + layout + cars`) for zero-allocation search.
    #[serde(skip)]
    pub search_haystack: String,
}

/// One car slot from a server's live `http://<ip>:<cport>/JSON|` response.
#[derive(Debug, Clone)]
pub struct ServerSlot {
    pub model: String,
    pub skin: String,
    pub driver_name: String,
    pub connected: bool,
}

/// Live players, car-slot availability, and optional CSP `/api/details` metadata
/// fetched on-demand when inspecting a server.
#[derive(Debug, Clone)]
pub struct ServerLiveDetails {
    pub server_key: String,
    pub slots: Vec<ServerSlot>,
    pub ping_ms: Option<u32>,
    pub error: Option<String>,
    /// True when the server advertises CSP Extended Server Physics / AssettoServer extensions.
    pub extended_physics: bool,
    /// Optional CSP features string (`__FEATURES` in `[REMOTE]`).
    pub csp_features: Option<String>,
    /// Server description / rules text from `/api/details`.
    pub description: Option<String>,
    /// Optional download URLs keyed by car/track ID (or `"track"` / `"pack"`).
    pub download_links: HashMap<String, String>,
    /// Weather / temperature summary from `/api/details`, if available.
    pub weather_summary: Option<String>,
}

impl ServerLiveDetails {
    fn empty_err(server_key: String, ping_ms: Option<u32>, error: String) -> Self {
        Self {
            server_key,
            slots: Vec::new(),
            ping_ms,
            error: Some(error),
            extended_physics: false,
            csp_features: None,
            description: None,
            download_links: HashMap::new(),
            weather_summary: None,
        }
    }
}

impl ServerInfo {
    pub fn key(&self) -> String {
        format!("{}:{}", self.ip, self.cport)
    }

    pub fn populate_search_haystack(&mut self) {
        let mut s = String::with_capacity(
            self.name.len() + self.track_id.len() + self.layout_id.len() + self.cars.len() * 16 + 8,
        );
        s.push_str(&self.name.to_ascii_lowercase());
        s.push(' ');
        s.push_str(&self.track_id.to_ascii_lowercase());
        if !self.layout_id.is_empty() {
            s.push(' ');
            s.push_str(&self.layout_id.to_ascii_lowercase());
        }
        for c in &self.cars {
            s.push(' ');
            s.push_str(&c.to_ascii_lowercase());
        }
        self.search_haystack = s;
    }
}

#[derive(Debug, Clone, Default)]
pub struct ContentCheck {
    pub missing_cars: Vec<String>,
    pub missing_track: Option<String>,
    pub ready: bool,
}

#[derive(Debug, Clone)]
pub struct OnlineFetchResult {
    pub servers: Vec<ServerInfo>,
    pub from_cache: bool,
    pub notice: Option<String>,
}

/// Load previously cached servers from disk for instant display while refreshing.
pub fn load_cached_servers(cache_path: &Path) -> Option<Vec<ServerInfo>> {
    let raw = fs::read_to_string(cache_path).ok()?;
    let mut servers: Vec<ServerInfo> = serde_json::from_str(&raw).ok()?;
    if servers.is_empty() {
        return None;
    }
    servers.par_iter_mut().for_each(|s| {
        let (clean, hint_port) = split_cm_port_hint(&s.name);
        s.name = clean;
        if s.cport == 0
            && let Some(p) = hint_port
        {
            s.cport = p;
        }
        s.populate_search_haystack();
    });
    Some(servers)
}

/// Fetch servers from Kunos lobby, caching results locally and falling back gracefully if offline.
///
/// Kunos's lobby requires `User-Agent: Assetto Corsa Launcher` and `?guid=<steam64_id>`.
pub fn fetch_servers(cache_path: Option<&Path>, steam_id: Option<&str>) -> OnlineFetchResult {
    let agent = http_agent();

    if let Some(guid) = steam_id.filter(|s| !s.trim().is_empty()) {
        for host in LOBBY_HOSTS {
            let url = format!("{host}/lobby.ashx/list?guid={}", guid.trim());
            if let Ok(mut resp) = agent.get(&url).call()
                && resp.status().is_success()
                && let Ok(body) = resp.body_mut().read_to_string()
                && let Ok(mut servers) = parse_lobby_json(&body)
                && !servers.is_empty()
            {
                servers.sort_unstable_by(|a, b| {
                    b.clients.cmp(&a.clients).then_with(|| a.name.cmp(&b.name))
                });
                if let Some(cp) = cache_path {
                    if let Some(parent) = cp.parent() {
                        let _ = fs::create_dir_all(parent);
                    }
                    if let Ok(json) = serde_json::to_string(&servers) {
                        let tmp = cp.with_extension("json.tmp");
                        if fs::write(&tmp, json).is_ok() {
                            let _ = fs::rename(&tmp, cp);
                        }
                    }
                }
                return OnlineFetchResult {
                    servers,
                    from_cache: false,
                    notice: None,
                };
            }
        }
    }

    // Fallback to cached server list if available.
    if let Some(cp) = cache_path
        && let Some(servers) = load_cached_servers(cp)
    {
        return OnlineFetchResult {
            servers,
            from_cache: true,
            notice: Some("Couldn't reach the Kunos lobby. Showing cached server list.".into()),
        };
    }

    let notice = if steam_id.is_none() {
        "Couldn't detect a Steam ID from Steam's loginusers.vdf (required by the Kunos lobby). Sign in to Steam, or add a server directly by IP:HTTP_PORT."
    } else {
        "Couldn't reach the Kunos lobby. You can still add and join any server directly by IP:HTTP_PORT."
    };

    OnlineFetchResult {
        servers: Vec::new(),
        from_cache: false,
        notice: Some(notice.into()),
    }
}

/// Query a single Assetto Corsa server directly via `http://<ip>:<http_port>/INFO`.
pub fn probe_direct_server(ip: &str, http_port: u16) -> Result<ServerInfo, String> {
    let ip = ip.trim();
    if ip.is_empty() {
        return Err("Enter a server IP or hostname.".into());
    }
    let url = format!("http://{ip}:{http_port}/INFO");
    let t0 = Instant::now();
    let mut resp = short_http_agent()
        .get(&url)
        .call()
        .map_err(|e| format!("Couldn't reach {ip}:{http_port} ({e})"))?;
    let ping_ms = t0.elapsed().as_millis().min(9999) as u32;
    let body = resp
        .body_mut()
        .read_to_string()
        .map_err(|e| format!("Couldn't read server response: {e}"))?;

    let raw: RawLobbyServer =
        serde_json::from_str(&body).map_err(|e| format!("Invalid /INFO JSON: {e}"))?;
    let mut info = raw.into_server_info(Some(ip), Some(http_port));
    info.ping_ms = Some(ping_ms);
    Ok(info)
}

/// Fetch live connected players and car slots from `http://<ip>:<cport>/JSON|`,
/// plus optional CSP extended metadata & download links from `http://<ip>:<cport>/api/details`.
pub fn fetch_server_details(ip: &str, cport: u16, steam_id: Option<&str>) -> ServerLiveDetails {
    let server_key = format!("{ip}:{cport}");
    let agent = short_http_agent();
    let url = format!("http://{ip}:{cport}/JSON|");
    let t0 = Instant::now();
    let mut resp = match agent.get(&url).call() {
        Ok(r) if r.status().is_success() => r,
        Ok(r) => {
            return ServerLiveDetails::empty_err(
                server_key,
                None,
                format!("Server returned HTTP {}", r.status().as_u16()),
            );
        }
        Err(_) => {
            return ServerLiveDetails::empty_err(
                server_key,
                None,
                "Server didn't respond to live slot query (/JSON|).".into(),
            );
        }
    };
    let ping_ms = Some(t0.elapsed().as_millis().min(9999) as u32);
    let body = match resp.body_mut().read_to_string() {
        Ok(b) => b,
        Err(e) => {
            return ServerLiveDetails::empty_err(server_key, ping_ms, format!("Read error: {e}"));
        }
    };
    let mut details = match parse_server_json_slots(&body) {
        Ok(slots) => ServerLiveDetails {
            server_key,
            slots,
            ping_ms,
            error: None,
            extended_physics: false,
            csp_features: None,
            description: None,
            download_links: HashMap::new(),
            weather_summary: None,
        },
        Err(e) => {
            return ServerLiveDetails::empty_err(
                server_key,
                ping_ms,
                format!("Invalid live JSON: {e}"),
            );
        }
    };

    // Best-effort CSP / AssettoServer `/api/details` query.
    let guid = steam_id.unwrap_or("-1");
    let details_url = format!("http://{ip}:{cport}/api/details?guid={guid}");
    if let Ok(mut dresp) = agent.get(&details_url).call()
        && dresp.status().is_success()
        && let Ok(dtext) = dresp.body_mut().read_to_string()
    {
        apply_csp_details(&dtext, &mut details);
    }

    details
}

/// Parse CSP / AssettoServer `/api/details` JSON into `ServerLiveDetails`.
pub fn apply_csp_details(raw: &str, out: &mut ServerLiveDetails) {
    let Ok(val) = serde_json::from_str::<serde_json::Value>(raw) else {
        return;
    };
    if let Some(desc) = val.get("description").and_then(|v| v.as_str()) {
        let trimmed = desc.trim();
        if !trimmed.is_empty() {
            out.description = Some(trimmed.to_string());
        }
    }
    if val
        .get("cspRequired")
        .and_then(|v| v.as_bool())
        .unwrap_or(false)
        || val.get("cspExtraOptions").is_some()
        || val.get("features").is_some()
    {
        out.extended_physics = true;
    }
    if let Some(feat) = val.get("features").and_then(|v| v.as_str())
        && !feat.trim().is_empty()
    {
        out.csp_features = Some(feat.trim().to_string());
    }
    // Extract download URLs from `content.cars.<id>.url`, `content.track.url`, or top-level `downloadUrl`.
    if let Some(pack_url) = val
        .get("downloadUrl")
        .or_else(|| val.get("downloadURL"))
        .and_then(|v| v.as_str())
        .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
    {
        out.download_links
            .insert("pack".into(), pack_url.to_string());
    }
    if let Some(content) = val.get("content") {
        if let Some(track_url) = content
            .get("track")
            .and_then(|t| t.get("url"))
            .and_then(|v| v.as_str())
            .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
        {
            out.download_links
                .insert("track".into(), track_url.to_string());
        }
        if let Some(cars_map) = content.get("cars").and_then(|c| c.as_object()) {
            for (car_id, info) in cars_map {
                if let Some(url) = info
                    .get("url")
                    .and_then(|v| v.as_str())
                    .filter(|u| u.starts_with("http://") || u.starts_with("https://"))
                {
                    out.download_links.insert(car_id.clone(), url.to_string());
                }
            }
        }
    }
    // Optional ambient/road temperature or weather label
    let amb = val.get("ambientTemperature").and_then(|v| v.as_f64());
    let road = val.get("roadTemperature").and_then(|v| v.as_f64());
    let weather = val
        .get("weather")
        .and_then(|v| v.as_str())
        .map(str::trim)
        .filter(|s| !s.is_empty());
    let mut parts = Vec::new();
    if let Some(w) = weather {
        parts.push(w.to_string());
    }
    if let Some(a) = amb {
        parts.push(format!("{a:.0} °C air"));
    }
    if let Some(r) = road {
        parts.push(format!("{r:.0} °C road"));
    }
    if !parts.is_empty() {
        out.weather_summary = Some(parts.join(" · "));
    }
}

#[derive(Deserialize)]
struct RawServerCarsDoc {
    #[serde(rename = "Cars", default)]
    cars: Vec<RawServerSlot>,
}

#[derive(Deserialize)]
struct RawServerSlot {
    #[serde(rename = "Model", default)]
    model: String,
    #[serde(rename = "Skin", default)]
    skin: String,
    #[serde(rename = "DriverName", default)]
    driver_name: String,
    #[serde(rename = "IsConnected", default)]
    is_connected: bool,
}

pub fn parse_server_json_slots(raw: &str) -> Result<Vec<ServerSlot>, serde_json::Error> {
    let doc: RawServerCarsDoc = serde_json::from_str(raw)?;
    Ok(doc
        .cars
        .into_iter()
        .map(|s| ServerSlot {
            model: s.model,
            skin: s.skin,
            driver_name: s.driver_name,
            connected: s.is_connected,
        })
        .collect())
}

/// Probe TCP connect RTT for a single server (`ip:cport`).
pub fn probe_ping(ip: &str, cport: u16) -> Option<u32> {
    let addr_str = format!("{ip}:{cport}");
    let mut addrs = addr_str.to_socket_addrs().ok()?;
    let addr: SocketAddr = addrs.next()?;
    let t0 = Instant::now();
    TcpStream::connect_timeout(&addr, Duration::from_millis(450))
        .ok()
        .map(|_| t0.elapsed().as_millis().min(9999) as u32)
}

/// Probe TCP connect RTT in parallel across the top `limit` servers, streaming batches of 16
/// via `on_batch` so the UI shows pings within ~40 ms instead of waiting for all probes.
pub fn probe_pings_streaming(
    servers: &[ServerInfo],
    limit: usize,
    mut on_batch: impl FnMut(Vec<(String, u32)>),
) {
    let end = servers.len().min(limit);
    for chunk in servers[..end].chunks(16) {
        let batch: Vec<(String, u32)> = chunk
            .par_iter()
            .filter_map(|srv| probe_ping(&srv.ip, srv.cport).map(|ms| (srv.key(), ms)))
            .collect();
        if !batch.is_empty() {
            on_batch(batch);
        }
    }
}

/// Probe TCP connect RTT in parallel across the top `limit` servers, returning `(server_key, ping_ms)`.
pub fn probe_pings_list(servers: &[ServerInfo], limit: usize) -> Vec<(String, u32)> {
    let end = servers.len().min(limit);
    servers[..end]
        .par_iter()
        .filter_map(|srv| probe_ping(&srv.ip, srv.cport).map(|ms| (srv.key(), ms)))
        .collect()
}

/// Check which cars and track a server requires that are missing from the local library.
pub fn check_missing_content<S: Borrow<str> + Eq + Hash>(
    server: &ServerInfo,
    installed_cars: &HashSet<S>,
    installed_tracks: &HashSet<S>,
) -> ContentCheck {
    let missing_cars: Vec<String> = server
        .cars
        .iter()
        .filter(|c| !installed_cars.contains(c.as_str()))
        .cloned()
        .collect();

    let has_track = installed_tracks.contains(server.track_id.as_str())
        || installed_tracks.contains(server.track_raw.as_str());
    let missing_track =
        (!has_track && !server.track_id.is_empty()).then(|| server.track_id.clone());

    let ready = missing_cars.is_empty() && missing_track.is_none();
    ContentCheck {
        missing_cars,
        missing_track,
        ready,
    }
}

pub fn parse_lobby_json(raw: &str) -> Result<Vec<ServerInfo>, serde_json::Error> {
    let items: Vec<RawLobbyServer> = serde_json::from_str(raw)?;
    let mut seen = HashSet::with_capacity(items.len());
    let mut out = Vec::with_capacity(items.len());
    for r in items {
        let info = r.into_server_info(None, None);
        if seen.insert((info.ip.clone(), info.cport)) {
            out.push(info);
        }
    }
    Ok(out)
}

/// Parse AC's track string — handling `"track-layout"`, `"csp/<ver>/../track-layout"`,
/// and multi-segment CSP prefixes like `"csp/4293/d/../charlotte_motor_speedway-oval"`.
pub fn parse_track_spec(raw: &str) -> (String, String, Option<u32>) {
    let mut s = raw.trim();
    let mut min_csp = None;
    if let Some(rest) = s.strip_prefix("csp/")
        && let Some((ver, after_ver)) = rest.split_once('/')
    {
        min_csp = ver.parse::<u32>().ok();
        s = after_ver
            .rsplit_once("/../")
            .map(|(_, t)| t)
            .or_else(|| after_ver.strip_prefix("../"))
            .unwrap_or(after_ver);
    }
    let (track, layout) = split_track_and_layout(s);
    (track, layout, min_csp)
}

/// Strip non-printable ASCII control characters (e.g. `\u{0004}`) AND Content Manager's
/// `ⓘ<port>` HTTP-port hint suffix (`"assettocis.com ⓘ18000"` → `("assettocis.com", Some(18000))`).
pub fn split_cm_port_hint(raw: &str) -> (String, Option<u16>) {
    let no_ctrl: String = raw.chars().filter(|c| !c.is_control()).collect();
    // Look for Unicode CIRCLED LATIN SMALL LETTER I (`ⓘ`, U+24D8) followed by port digits.
    if let Some(pos) = no_ctrl.find('\u{24D8}') {
        let before = no_ctrl[..pos].trim_end();
        let after = &no_ctrl[pos + '\u{24D8}'.len_utf8()..];
        let digits: String = after.chars().take_while(|c| c.is_ascii_digit()).collect();
        let parsed_port = digits.parse::<u16>().ok();
        let tail = after[digits.len()..].trim_start();
        let cleaned = if tail.is_empty() {
            before.trim().to_string()
        } else {
            format!("{before} {tail}").trim().to_string()
        };
        return (cleaned, parsed_port);
    }
    (no_ctrl.trim().to_string(), None)
}

/// Strip non-printable control characters and CM `ⓘ<port>` hints from server names.
pub fn clean_server_name(raw: &str) -> String {
    split_cm_port_hint(raw).0
}

/// Split AC's `"track-layout"` format (`ks_nordschleife-touristenfahrten`) into `(track, layout)`.
pub fn split_track_and_layout(raw: &str) -> (String, String) {
    match raw.split_once('-') {
        Some((t, l)) => (t.to_string(), l.to_string()),
        None => (raw.to_string(), String::new()),
    }
}

#[derive(Deserialize)]
struct RawLobbyServer {
    #[serde(default)]
    ip: String,
    #[serde(default)]
    port: u16,
    #[serde(default)]
    cport: u16,
    #[serde(default)]
    tport: u16,
    #[serde(default)]
    name: String,
    #[serde(default)]
    track: String,
    #[serde(default)]
    cars: Vec<String>,
    #[serde(default)]
    clients: u32,
    #[serde(default)]
    maxclients: u32,
    #[serde(default)]
    pass: bool,
    #[serde(default)]
    timeleft: u64,
    #[serde(default)]
    country: Vec<String>,
}

impl RawLobbyServer {
    fn into_server_info(
        self,
        fallback_ip: Option<&str>,
        fallback_cport: Option<u16>,
    ) -> ServerInfo {
        let ip = if self.ip.is_empty() {
            fallback_ip.unwrap_or_default().to_string()
        } else {
            self.ip
        };
        let (clean_name, hint_port) = split_cm_port_hint(&self.name);
        let cport = if self.cport == 0 {
            hint_port.or(fallback_cport).unwrap_or(8081)
        } else {
            self.cport
        };
        let (track_id, layout_id, min_csp) = parse_track_spec(&self.track);
        let country = self.country.first().cloned().unwrap_or_default();
        let mut info = ServerInfo {
            ip,
            port: self.port,
            cport,
            tport: self.tport,
            name: clean_name,
            track_raw: self.track,
            track_id,
            layout_id,
            cars: self.cars,
            clients: self.clients,
            max_clients: self.maxclients,
            password: self.pass,
            country,
            ping_ms: None,
            time_left_secs: self.timeleft,
            min_csp,
            search_haystack: String::new(),
        };
        info.populate_search_haystack();
        info
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_kunos_lobby_json_and_checks_missing_content() {
        let raw = r#"[{
            "ip": "81.183.79.253",
            "port": 9601,
            "cport": 8082,
            "tport": 9601,
            "name": "Nordschleife Track Day",
            "track": "ks_nordschleife-touristenfahrten",
            "cars": ["ks_porsche_911_gt3_r_2016", "missing_mod_car"],
            "clients": 14,
            "maxclients": 24,
            "pass": false,
            "timeleft": 1800,
            "country": ["Hungary", "HU"]
        }]"#;

        let servers = parse_lobby_json(raw).unwrap();
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].track_id, "ks_nordschleife");
        assert_eq!(servers[0].layout_id, "touristenfahrten");
        assert_eq!(servers[0].country, "Hungary");

        let cars = HashSet::from(["ks_porsche_911_gt3_r_2016"]);
        let tracks = HashSet::from(["ks_nordschleife"]);
        let check = check_missing_content(&servers[0], &cars, &tracks);
        assert!(!check.ready);
        assert!(check.missing_track.is_none());
        assert_eq!(check.missing_cars, vec!["missing_mod_car"]);

        // CSP track prefix `csp/<ver>/../<track>` must strip cleanly.
        assert_eq!(
            parse_track_spec("csp/3465/../spa"),
            ("spa".into(), String::new(), Some(3465))
        );
        assert_eq!(
            parse_track_spec("csp/2699/../la_canyons-freeroam"),
            ("la_canyons".into(), "freeroam".into(), Some(2699))
        );
        assert_eq!(
            parse_track_spec("csp/4293/d/../charlotte_motor_speedway-oval"),
            ("charlotte_motor_speedway".into(), "oval".into(), Some(4293))
        );
        assert_eq!(
            clean_server_name("\u{0004}\u{0004}A\u{0004}!\u{0004} | EuroRacers"),
            "A! | EuroRacers"
        );

        // Live /JSON| slot parsing
        let slots = parse_server_json_slots(
            r#"{"Cars":[{"Model":"ks_ferrari_488_gt3","Skin":"00_red","DriverName":"Alice","IsConnected":true}]}"#,
        )
        .unwrap();
        assert_eq!(slots.len(), 1);
        assert!(slots[0].connected);
        assert_eq!(slots[0].driver_name, "Alice");

        // CSP /api/details parsing
        let mut details =
            ServerLiveDetails::empty_err("1.2.3.4:8081".into(), Some(25), String::new());
        details.error = None;
        apply_csp_details(
            r#"{
                "description": "Clean GT3 racing",
                "cspRequired": true,
                "features": "extended-physics",
                "ambientTemperature": 22.0,
                "roadTemperature": 31.0,
                "content": {
                    "track": {"url": "https://example.com/track.zip"},
                    "cars": {"mod_gt3": {"url": "https://example.com/gt3.zip"}}
                }
            }"#,
            &mut details,
        );
        assert!(details.extended_physics);
        assert_eq!(details.csp_features.as_deref(), Some("extended-physics"));
        assert_eq!(details.description.as_deref(), Some("Clean GT3 racing"));
        assert_eq!(
            details.download_links.get("mod_gt3").map(String::as_str),
            Some("https://example.com/gt3.zip")
        );
        assert_eq!(
            details.download_links.get("track").map(String::as_str),
            Some("https://example.com/track.zip")
        );

        // CM `ⓘ<port>` port-hint stripping and parsing
        let (clean, port) = split_cm_port_hint("AC CIS | Saint-Petersburg | assettocis.com ⓘ18000");
        assert_eq!(clean, "AC CIS | Saint-Petersburg | assettocis.com");
        assert_eq!(port, Some(18000));
    }

    #[test]
    fn deduplicates_lobby_servers_and_applies_cm_port_hint() {
        let raw = r#"[
            {
                "ip": "10.0.0.1",
                "port": 9600,
                "cport": 0,
                "tport": 9600,
                "name": "Trackday ⓘ18000",
                "track": "monza",
                "cars": ["ks_ferrari_488_gt3"],
                "clients": 5,
                "maxclients": 20,
                "pass": false
            },
            {
                "ip": "10.0.0.1",
                "port": 9600,
                "cport": 18000,
                "tport": 9600,
                "name": "Duplicate Entry",
                "track": "monza",
                "cars": ["ks_ferrari_488_gt3"],
                "clients": 5,
                "maxclients": 20,
                "pass": false
            }
        ]"#;
        let servers = parse_lobby_json(raw).unwrap();
        assert_eq!(servers.len(), 1);
        assert_eq!(servers[0].name, "Trackday");
        assert_eq!(servers[0].cport, 18000);
    }

    #[test]
    fn missing_content_reports_ready_and_missing_track() {
        let raw = r#"[{
            "ip": "10.0.0.2",
            "port": 9600,
            "cport": 8081,
            "tport": 9600,
            "name": "Spa GT3",
            "track": "spa",
            "cars": ["car_a", "car_b"],
            "clients": 1,
            "maxclients": 16,
            "pass": false
        }]"#;
        let servers = parse_lobby_json(raw).unwrap();
        let all_cars = HashSet::from(["car_a", "car_b"]);
        let all_tracks = HashSet::from(["spa"]);
        let ok = check_missing_content(&servers[0], &all_cars, &all_tracks);
        assert!(ok.ready);
        assert!(ok.missing_track.is_none());
        assert!(ok.missing_cars.is_empty());

        let no_tracks: HashSet<&str> = HashSet::new();
        let miss = check_missing_content(&servers[0], &all_cars, &no_tracks);
        assert!(!miss.ready);
        assert_eq!(miss.missing_track.as_deref(), Some("spa"));
    }
}
