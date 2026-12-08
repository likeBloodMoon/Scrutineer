use std::path::{Path, PathBuf};

pub const AC_STEAM_APP_ID: &str = "244210";
pub const EVO_STEAM_APP_ID: &str = "3058630";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcPaths {
    pub install_dir: PathBuf,
}

impl AcPaths {
    /// Validate an Assetto Corsa install directory by checking for `content/`.
    pub fn from_install_dir(install_dir: PathBuf) -> Option<Self> {
        if install_dir.join("content").is_dir() {
            Some(Self { install_dir })
        } else {
            None
        }
    }

    /// Auto-detect the Assetto Corsa installation from Steam's `libraryfolders.vdf`.
    pub fn detect() -> Option<Self> {
        find_steam_game_dir(AC_STEAM_APP_ID, "assettocorsa").and_then(Self::from_install_dir)
    }

    pub fn cars_dir(&self) -> PathBuf {
        self.install_dir.join("content").join("cars")
    }

    pub fn tracks_dir(&self) -> PathBuf {
        self.install_dir.join("content").join("tracks")
    }

    /// Locate AC's Documents folder (native Documents on Windows, Proton prefix on Linux).
    pub fn documents_dir(&self) -> Option<PathBuf> {
        #[cfg(windows)]
        {
            let home = std::env::var_os("USERPROFILE")?;
            let path = PathBuf::from(home).join("Documents").join("Assetto Corsa");
            path.is_dir().then_some(path)
        }
        #[cfg(not(windows))]
        {
            // `install_dir` is `<steam_lib>/steamapps/common/assettocorsa`.
            let steamapps = self.install_dir.parent()?.parent()?;
            let pfx_docs = steamapps
                .join("compatdata")
                .join(AC_STEAM_APP_ID)
                .join("pfx/drive_c/users/steamuser/Documents/Assetto Corsa");
            pfx_docs.is_dir().then_some(pfx_docs)
        }
    }
}

/// Whether the Steam client is running (the game's Steam API needs it).
///
/// Steam's `ActiveProcess\pid` registry value is not cleared reliably when Steam exits,
/// so this asks the OS for a live `steam.exe` process instead. Returns `None` when it
/// cannot tell (non-Windows, or the query failed).
pub fn steam_running() -> Option<bool> {
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        let out = std::process::Command::new("tasklist")
            .args(["/FI", "IMAGENAME eq steam.exe", "/FO", "CSV", "/NH"])
            .creation_flags(CREATE_NO_WINDOW)
            .output()
            .ok()?;
        let text = String::from_utf8_lossy(&out.stdout).to_ascii_lowercase();
        Some(text.contains("\"steam.exe\""))
    }
    #[cfg(not(windows))]
    {
        None
    }
}

/// Return all detected Steam root directories on this machine.
pub fn steam_roots() -> Vec<PathBuf> {
    let mut roots = Vec::new();

    #[cfg(windows)]
    {
        use winreg::{RegKey, enums::HKEY_CURRENT_USER};
        if let Ok(hkcu) = RegKey::predef(HKEY_CURRENT_USER).open_subkey("Software\\Valve\\Steam")
            && let Ok(path) = hkcu.get_value::<String, _>("SteamPath")
        {
            roots.push(PathBuf::from(path));
        }
        for fallback in [r"C:\Program Files (x86)\Steam", r"C:\Steam"] {
            let p = PathBuf::from(fallback);
            if !roots
                .iter()
                .any(|r| r.as_os_str().eq_ignore_ascii_case(p.as_os_str()))
            {
                roots.push(p);
            }
        }
    }

    #[cfg(not(windows))]
    {
        if let Some(home) = std::env::var_os("HOME").map(PathBuf::from) {
            roots.push(home.join(".steam/steam"));
            roots.push(home.join(".local/share/Steam"));
            roots.push(home.join(".var/app/com.valvesoftware.Steam/.local/share/Steam"));
        }
    }

    roots
        .into_iter()
        .filter(|p| Path::new(p).is_dir())
        .collect()
}

/// Return all Steam library roots (the Steam install root(s) plus every path listed in `libraryfolders.vdf`).
pub fn steam_library_roots() -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut push_unique = |p: PathBuf| {
        if !p.is_dir() {
            return;
        }
        #[cfg(windows)]
        let exists = out
            .iter()
            .any(|r: &PathBuf| r.as_os_str().eq_ignore_ascii_case(p.as_os_str()));
        #[cfg(not(windows))]
        let exists = out.iter().any(|r: &PathBuf| r == &p);
        if !exists {
            out.push(p);
        }
    };

    for root in steam_roots() {
        let vdf_path = root.join("steamapps").join("libraryfolders.vdf");
        if let Ok(content) = std::fs::read_to_string(&vdf_path) {
            for (lib, _) in parse_library_folders(&content) {
                push_unique(lib);
            }
        }
        push_unique(root);
    }
    out
}

/// Locate a Steam game directory (`<lib>/steamapps/common/<folder_name>`) across all Steam libraries,
/// prioritizing the library whose `libraryfolders.vdf` lists `app_id`.
pub fn find_steam_game_dir(app_id: &str, folder_name: &str) -> Option<PathBuf> {
    for steam_root in steam_roots() {
        let vdf_path = steam_root.join("steamapps").join("libraryfolders.vdf");
        if let Ok(content) = std::fs::read_to_string(&vdf_path) {
            let mut libs = parse_library_folders_for_app(&content, app_id);
            libs.sort_by_key(|(_, has_app)| !*has_app);
            for (lib, _) in libs {
                let candidate = lib.join("steamapps").join("common").join(folder_name);
                if candidate.is_dir() {
                    return Some(candidate);
                }
            }
        }
        let direct = steam_root
            .join("steamapps")
            .join("common")
            .join(folder_name);
        if direct.is_dir() {
            return Some(direct);
        }
    }
    None
}

/// Auto-detect the Assetto Corsa EVO installation directory from Steam's `libraryfolders.vdf`.
pub fn detect_evo_install_dir() -> Option<PathBuf> {
    find_steam_game_dir(EVO_STEAM_APP_ID, "Assetto Corsa EVO")
}

/// Parse Steam's `libraryfolders.vdf` into `(library_path, contains_ac)` pairs.
pub fn parse_library_folders(vdf: &str) -> Vec<(PathBuf, bool)> {
    parse_library_folders_for_app(vdf, AC_STEAM_APP_ID)
}

/// Parse Steam's `libraryfolders.vdf` into `(library_path, contains_app)` pairs for any Steam App ID.
pub fn parse_library_folders_for_app(vdf: &str, app_id: &str) -> Vec<(PathBuf, bool)> {
    let tokens = tokenize_vdf(vdf);
    let mut libraries = Vec::new();
    let mut depth = 0usize;
    let mut in_apps = false;
    let mut current_path: Option<PathBuf> = None;
    let mut current_has_app = false;
    let mut i = 0;

    while i < tokens.len() {
        match tokens[i].as_str() {
            "{" => {
                depth += 1;
                if depth == 3 && i > 0 && tokens[i - 1].eq_ignore_ascii_case("apps") {
                    in_apps = true;
                }
                i += 1;
            }
            "}" => {
                if depth == 3 {
                    in_apps = false;
                } else if depth == 2 {
                    if let Some(path) = current_path.take() {
                        libraries.push((path, current_has_app));
                    }
                    current_has_app = false;
                }
                depth = depth.saturating_sub(1);
                i += 1;
            }
            key if i + 1 < tokens.len() && tokens[i + 1] != "{" && tokens[i + 1] != "}" => {
                let val = &tokens[i + 1];
                if depth == 2 && key.eq_ignore_ascii_case("path") && !val.is_empty() {
                    current_path = Some(PathBuf::from(val));
                } else if in_apps && key == app_id {
                    current_has_app = true;
                }
                i += 2;
            }
            _ => i += 1,
        }
    }

    libraries
}

fn tokenize_vdf(input: &str) -> Vec<String> {
    let mut tokens = Vec::new();
    let mut chars = input.chars().peekable();

    while let Some(&c) = chars.peek() {
        match c {
            c if c.is_whitespace() => {
                chars.next();
            }
            '/' => {
                chars.next();
                if chars.peek() == Some(&'/') {
                    for ch in chars.by_ref() {
                        if ch == '\n' {
                            break;
                        }
                    }
                }
            }
            '{' | '}' => {
                tokens.push(c.to_string());
                chars.next();
            }
            '"' => {
                chars.next();
                let mut s = String::new();
                while let Some(ch) = chars.next() {
                    match ch {
                        '"' => break,
                        '\\' => {
                            if let Some(escaped) = chars.next() {
                                s.push(escaped);
                            }
                        }
                        other => s.push(other),
                    }
                }
                tokens.push(s);
            }
            _ => {
                let mut s = String::new();
                while let Some(&ch) = chars.peek() {
                    if ch.is_whitespace() || ch == '{' || ch == '}' || ch == '"' {
                        break;
                    }
                    s.push(ch);
                    chars.next();
                }
                tokens.push(s);
            }
        }
    }

    tokens
}

/// Detect the most recently signed-in 64-bit Steam ID from Steam's `config/loginusers.vdf`.
/// Needed by Kunos's public AC lobby (`/lobby.ashx/list?guid=<steam64>`).
pub fn detect_steam_id() -> Option<String> {
    for root in steam_roots() {
        let vdf = root.join("config").join("loginusers.vdf");
        if let Ok(content) = std::fs::read_to_string(&vdf)
            && let Some(id) = parse_login_users_steam_id(&content)
        {
            return Some(id);
        }
    }
    None
}

/// Parse Steam's `config/loginusers.vdf`, preferring the entry with `"MostRecent" "1"`.
pub fn parse_login_users_steam_id(vdf: &str) -> Option<String> {
    let tokens = tokenize_vdf(vdf);
    let mut depth = 0usize;
    let mut current_id: Option<String> = None;
    let mut current_recent = false;
    let mut fallback: Option<String> = None;
    let mut i = 0;

    while i < tokens.len() {
        match tokens[i].as_str() {
            "{" => {
                depth += 1;
                if depth == 2
                    && i > 0
                    && tokens[i - 1].len() == 17
                    && tokens[i - 1].chars().all(|c| c.is_ascii_digit())
                {
                    current_id = Some(tokens[i - 1].clone());
                    current_recent = false;
                }
                i += 1;
            }
            "}" => {
                if depth == 2
                    && let Some(id) = current_id.take()
                {
                    if current_recent {
                        return Some(id);
                    }
                    if fallback.is_none() {
                        fallback = Some(id);
                    }
                }
                depth = depth.saturating_sub(1);
                i += 1;
            }
            key => {
                if depth == 2
                    && key.eq_ignore_ascii_case("MostRecent")
                    && i + 1 < tokens.len()
                    && tokens[i + 1] == "1"
                {
                    current_recent = true;
                    i += 2;
                    continue;
                }
                i += 1;
            }
        }
    }
    fallback
}

/// Detect Steam's configured Proton / compatibility tool name for `app_id` from `config/config.vdf`.
pub fn detect_steam_compat_tool(app_id: &str) -> Option<String> {
    for root in steam_roots() {
        let vdf = root.join("config").join("config.vdf");
        if let Ok(content) = std::fs::read_to_string(&vdf)
            && let Some(tool) = parse_steam_compat_tool(&content, app_id)
        {
            return Some(tool);
        }
    }
    None
}

/// Parse Steam's `config/config.vdf` `CompatToolMapping` section for `app_id`,
/// falling back to Steam's global `"0"` entry if no per-app override is set.
pub fn parse_steam_compat_tool(vdf: &str, app_id: &str) -> Option<String> {
    let tokens = tokenize_vdf(vdf);
    let mut depth = 0usize;
    let mut compat_depth: Option<usize> = None;
    let mut current_entry: Option<String> = None;
    let mut app_match: Option<String> = None;
    let mut global_default: Option<String> = None;
    let mut i = 0;

    while i < tokens.len() {
        match tokens[i].as_str() {
            "{" => {
                depth += 1;
                if compat_depth.is_none()
                    && i > 0
                    && tokens[i - 1].eq_ignore_ascii_case("CompatToolMapping")
                {
                    compat_depth = Some(depth);
                } else if let Some(cd) = compat_depth
                    && depth == cd + 1
                    && i > 0
                {
                    current_entry = Some(tokens[i - 1].clone());
                }
                i += 1;
            }
            "}" => {
                if let Some(cd) = compat_depth {
                    if depth == cd + 1 {
                        current_entry = None;
                    } else if depth == cd {
                        compat_depth = None;
                    }
                }
                depth = depth.saturating_sub(1);
                i += 1;
            }
            key if i + 1 < tokens.len() && tokens[i + 1] != "{" && tokens[i + 1] != "}" => {
                if let Some(cd) = compat_depth
                    && depth == cd + 1
                    && key.eq_ignore_ascii_case("name")
                {
                    let val = tokens[i + 1].trim();
                    if !val.is_empty() {
                        match current_entry.as_deref() {
                            Some(e) if e == app_id => app_match = Some(val.to_string()),
                            Some("0") => global_default = Some(val.to_string()),
                            _ => {}
                        }
                    }
                }
                i += 2;
            }
            _ => i += 1,
        }
    }

    app_match.or(global_default)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_real_steam_vdf() {
        let vdf = r#"
"libraryfolders"
{
	"0"
	{
		"path"		"C:\\Steam"
		"apps"
		{
			"620"		"123"
			"244210"	"44949470831"
		}
	}
	"1"
	{
		"path"		"E:\\SteamLibrary"
		"apps"
		{
			"730"		"999"
		}
	}
}
"#;
        let libs = parse_library_folders(vdf);
        assert_eq!(libs.len(), 2);
        assert_eq!(libs[0], (PathBuf::from(r"C:\Steam"), true));
        assert_eq!(libs[1], (PathBuf::from(r"E:\SteamLibrary"), false));
    }

    #[test]
    fn handles_empty_or_malformed_vdf() {
        assert!(parse_library_folders("").is_empty());
        assert!(parse_library_folders("{{{ \"broken").is_empty());
    }

    #[test]
    fn parses_most_recent_steam_id_from_loginusers_vdf() {
        let vdf = r#"
"users"
{
	"76561198000000001"
	{
		"AccountName"		"older"
		"MostRecent"		"0"
	}
	"76561198000000002"
	{
		"AccountName"		"active"
		"MostRecent"		"1"
	}
}
"#;
        assert_eq!(
            parse_login_users_steam_id(vdf).as_deref(),
            Some("76561198000000002")
        );
        assert_eq!(parse_login_users_steam_id(""), None);
    }

    #[test]
    fn parses_library_folders_for_evo_and_compat_tool_mapping() {
        let libs_vdf = r#"
"libraryfolders"
{
	"0" { "path" "C:\\Steam" "apps" { "244210" "1" } }
	"1" { "path" "D:\\Games\\Steam" "apps" { "3058630" "1" } }
}
"#;
        let evo_libs = parse_library_folders_for_app(libs_vdf, EVO_STEAM_APP_ID);
        assert_eq!(evo_libs.len(), 2);
        assert_eq!(evo_libs[0], (PathBuf::from(r"C:\Steam"), false));
        assert_eq!(evo_libs[1], (PathBuf::from(r"D:\Games\Steam"), true));

        let config_vdf = r#"
"InstallConfigStore"
{
	"Software"
	{
		"Valve"
		{
			"Steam"
			{
				"CompatToolMapping"
				{
					"0"
					{
						"name"		"proton_experimental"
						"config"	""
						"priority"	"75"
					}
					"244210"
					{
						"name"		"GE-Proton9-20"
						"config"	""
						"priority"	"250"
					}
				}
			}
		}
	}
}
"#;
        assert_eq!(
            parse_steam_compat_tool(config_vdf, AC_STEAM_APP_ID).as_deref(),
            Some("GE-Proton9-20")
        );
        assert_eq!(
            parse_steam_compat_tool(config_vdf, EVO_STEAM_APP_ID).as_deref(),
            Some("proton_experimental")
        );
        assert_eq!(parse_steam_compat_tool("", AC_STEAM_APP_ID), None);
    }
}
