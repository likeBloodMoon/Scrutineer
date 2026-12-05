use std::path::{Path, PathBuf};

pub const AC_STEAM_APP_ID: &str = "244210";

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
        for steam_root in steam_roots() {
            let vdf_path = steam_root.join("steamapps").join("libraryfolders.vdf");
            if let Ok(content) = std::fs::read_to_string(&vdf_path) {
                let mut libs = parse_library_folders(&content);
                // Check the library claiming app 244210 first.
                libs.sort_by_key(|(_, has_ac)| !*has_ac);
                for (lib, _) in libs {
                    let candidate = lib.join("steamapps").join("common").join("assettocorsa");
                    if let Some(paths) = Self::from_install_dir(candidate) {
                        return Some(paths);
                    }
                }
            }
            let direct = steam_root
                .join("steamapps")
                .join("common")
                .join("assettocorsa");
            if let Some(paths) = Self::from_install_dir(direct) {
                return Some(paths);
            }
        }
        None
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

fn steam_roots() -> Vec<PathBuf> {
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

/// Parse Steam's `libraryfolders.vdf` into `(library_path, contains_ac)` pairs.
pub fn parse_library_folders(vdf: &str) -> Vec<(PathBuf, bool)> {
    let tokens = tokenize_vdf(vdf);
    let mut libraries = Vec::new();
    let mut depth = 0usize;
    let mut in_apps = false;
    let mut current_path: Option<PathBuf> = None;
    let mut current_has_ac = false;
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
                        libraries.push((path, current_has_ac));
                    }
                    current_has_ac = false;
                }
                depth = depth.saturating_sub(1);
                i += 1;
            }
            key if i + 1 < tokens.len() && tokens[i + 1] != "{" && tokens[i + 1] != "}" => {
                let val = &tokens[i + 1];
                if depth == 2 && key.eq_ignore_ascii_case("path") && !val.is_empty() {
                    current_path = Some(PathBuf::from(val));
                } else if in_apps && key == AC_STEAM_APP_ID {
                    current_has_ac = true;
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
}
