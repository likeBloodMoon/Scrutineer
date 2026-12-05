use std::collections::HashSet;
use std::fs;
use std::net::{SocketAddr, TcpStream, ToSocketAddrs};
use std::path::Path;
use std::time::{Duration, Instant};

use rayon::prelude::*;
use serde::{Deserialize, Serialize};

const LOBBY_HOSTS: [&str; 2] = ["http://93.57.10.21", "https://lobby.assettocorsa.net"];
const KUNOS_USER_AGENT: &str = "Assetto Corsa Launcher";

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
}

/// One car slot from a server's live `http://<ip>:<cport>/JSON|` response.
#[derive(Debug, Clone)]
pub struct ServerSlot {
    pub model: String,
    pub skin: String,
    pub driver_name: String,
    pub connected: bool,
}

/// Live players and car-slot availability fetched on-demand when inspecting a server.
#[derive(Debug, Clone)]
pub struct ServerLiveDetails {
    pub server_key: String,
    pub slots: Vec<ServerSlot>,
    pub ping_ms: Option<u32>,
    pub error: Option<String>,
}

impl ServerInfo {
    pub fn key(&self) -> String {
        format!("{}:{}", self.ip, self.cport)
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
    let servers: Vec<ServerInfo> = serde_json::from_str(&raw).ok()?;
    (!servers.is_empty()).then_some(servers)
}

/// Fetch servers from Kunos lobby, caching results locally and falling back gracefully if offline.
///
/// Kunos's lobby requires `User-Agent: Assetto Corsa Launcher` and `?guid=<steam64_id>`.
pub fn fetch_servers(cache_path: Option<&Path>, steam_id: Option<&str>) -> OnlineFetchResult {
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(10))
        .user_agent(KUNOS_USER_AGENT)
        .build();

    if let (Ok(client), Some(guid)) = (client, steam_id.filter(|s| !s.trim().is_empty())) {
        for host in LOBBY_HOSTS {
            let url = format!("{host}/lobby.ashx/list?guid={}", guid.trim());
            if let Ok(resp) = client.get(&url).send()
                && resp.status().is_success()
                && let Ok(body) = resp.text()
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
                        let _ = fs::write(cp, json);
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
        && let Ok(raw) = fs::read_to_string(cp)
        && let Ok(servers) = serde_json::from_str::<Vec<ServerInfo>>(&raw)
        && !servers.is_empty()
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
    let client = reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(5))
        .build()
        .map_err(|e| format!("HTTP client error: {e}"))?;

    let url = format!("http://{ip}:{http_port}/INFO");
    let t0 = Instant::now();
    let resp = client
        .get(&url)
        .send()
        .map_err(|e| format!("Couldn't reach {ip}:{http_port} ({e})"))?;
    let ping_ms = t0.elapsed().as_millis().min(9999) as u32;
    let body = resp
        .text()
        .map_err(|e| format!("Couldn't read server response: {e}"))?;

    let raw: RawLobbyServer =
        serde_json::from_str(&body).map_err(|e| format!("Invalid /INFO JSON: {e}"))?;
    let mut info = raw.into_server_info(Some(ip), Some(http_port));
    info.ping_ms = Some(ping_ms);
    Ok(info)
}

/// Fetch live connected players and car slots from `http://<ip>:<cport>/JSON|`.
pub fn fetch_server_details(ip: &str, cport: u16) -> ServerLiveDetails {
    let server_key = format!("{ip}:{cport}");
    let client = match reqwest::blocking::Client::builder()
        .timeout(Duration::from_secs(4))
        .build()
    {
        Ok(c) => c,
        Err(e) => {
            return ServerLiveDetails {
                server_key,
                slots: Vec::new(),
                ping_ms: None,
                error: Some(format!("HTTP error: {e}")),
            };
        }
    };
    let url = format!("http://{ip}:{cport}/JSON|");
    let t0 = Instant::now();
    let resp = match client.get(&url).send() {
        Ok(r) if r.status().is_success() => r,
        Ok(r) => {
            return ServerLiveDetails {
                server_key,
                slots: Vec::new(),
                ping_ms: None,
                error: Some(format!("Server returned HTTP {}", r.status().as_u16())),
            };
        }
        Err(_) => {
            return ServerLiveDetails {
                server_key,
                slots: Vec::new(),
                ping_ms: None,
                error: Some("Server didn't respond to live slot query (/JSON|).".into()),
            };
        }
    };
    let ping_ms = Some(t0.elapsed().as_millis().min(9999) as u32);
    let body = match resp.text() {
        Ok(b) => b,
        Err(e) => {
            return ServerLiveDetails {
                server_key,
                slots: Vec::new(),
                ping_ms,
                error: Some(format!("Read error: {e}")),
            };
        }
    };
    match parse_server_json_slots(&body) {
        Ok(slots) => ServerLiveDetails {
            server_key,
            slots,
            ping_ms,
            error: None,
        },
        Err(e) => ServerLiveDetails {
            server_key,
            slots: Vec::new(),
            ping_ms,
            error: Some(format!("Invalid live JSON: {e}")),
        },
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

/// Probe TCP connect RTT in parallel across the top `limit` servers, returning `(server_key, ping_ms)`.
pub fn probe_pings_list(servers: &[ServerInfo], limit: usize) -> Vec<(String, u32)> {
    let end = servers.len().min(limit);
    servers[..end]
        .par_iter()
        .filter_map(|srv| {
            let addr_str = format!("{}:{}", srv.ip, srv.cport);
            let mut addrs = addr_str.to_socket_addrs().ok()?;
            let addr: SocketAddr = addrs.next()?;
            let t0 = Instant::now();
            if TcpStream::connect_timeout(&addr, Duration::from_millis(450)).is_ok() {
                Some((srv.key(), t0.elapsed().as_millis().min(9999) as u32))
            } else {
                None
            }
        })
        .collect()
}

/// Probe TCP connect RTT in parallel across the top `limit` servers.
pub fn probe_pings(servers: &mut [ServerInfo], limit: usize) {
    let end = servers.len().min(limit);
    let slice = &mut servers[..end];
    slice.par_iter_mut().for_each(|srv| {
        let addr_str = format!("{}:{}", srv.ip, srv.cport);
        let Ok(mut addrs) = addr_str.to_socket_addrs() else {
            return;
        };
        let Some(addr): Option<SocketAddr> = addrs.next() else {
            return;
        };
        let t0 = Instant::now();
        if TcpStream::connect_timeout(&addr, Duration::from_millis(450)).is_ok() {
            srv.ping_ms = Some(t0.elapsed().as_millis().min(9999) as u32);
        }
    });
}

/// Check which cars and track a server requires that are missing from the local library.
pub fn check_missing_content(
    server: &ServerInfo,
    installed_cars: &HashSet<&str>,
    installed_tracks: &HashSet<&str>,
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
    Ok(items
        .into_iter()
        .map(|r| r.into_server_info(None, None))
        .collect())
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

/// Strip non-printable ASCII control characters (e.g. `\u{0004}` used to force-sort server names)
/// that otherwise render as missing-glyph boxes.
pub fn clean_server_name(raw: &str) -> String {
    let cleaned: String = raw.chars().filter(|c| !c.is_control()).collect();
    cleaned.trim().to_string()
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
        let cport = if self.cport == 0 {
            fallback_cport.unwrap_or(8081)
        } else {
            self.cport
        };
        let (track_id, layout_id, min_csp) = parse_track_spec(&self.track);
        let country = self.country.first().cloned().unwrap_or_default();
        ServerInfo {
            ip,
            port: self.port,
            cport,
            tport: self.tport,
            name: clean_server_name(&self.name),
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
        }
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
    }
}
