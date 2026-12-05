//! Assetto Corsa EVO `.kspkg` car mod manager.
//!
//! Deliberately manages `.kspkg` car mods in `Saved Games/ACE/mods` only.
//! EVO track mods require patching the game's core `content.kspkg` archive and are out of scope.

use std::fs;
use std::path::{Path, PathBuf};
use std::time::UNIX_EPOCH;

#[derive(Debug, Clone)]
pub struct EvoMod {
    pub file_name: String,
    pub display_name: String,
    pub path: PathBuf,
    pub size_bytes: u64,
    pub modified_secs: u64,
    pub enabled: bool,
    /// True when the mod's mtime predates the detected EVO game executable build date.
    pub build_mismatch: bool,
}

/// Auto-detect the AC EVO mods folder (`Saved Games/ACE/mods`).
pub fn detect_evo_mods_dir() -> Option<PathBuf> {
    #[cfg(windows)]
    {
        let home = std::env::var_os("USERPROFILE")?;
        let base = PathBuf::from(home).join("Saved Games").join("ACE");
        if base.is_dir() {
            return Some(base.join("mods"));
        }
        None
    }
    #[cfg(not(windows))]
    {
        let home = std::env::var_os("HOME")?;
        let candidates = [
            PathBuf::from(&home)
                .join(".steam/steam/steamapps/compatdata/3058630/pfx/drive_c/users/steamuser/Saved Games/ACE"),
            PathBuf::from(&home)
                .join(".local/share/Steam/steamapps/compatdata/3058630/pfx/drive_c/users/steamuser/Saved Games/ACE"),
        ];
        candidates
            .into_iter()
            .find(|p| p.is_dir())
            .map(|p| p.join("mods"))
    }
}

/// Detect the modified timestamp (Unix seconds) of the installed AC EVO executable, if present.
pub fn detect_evo_build_mtime() -> Option<u64> {
    let candidates = [
        PathBuf::from(
            r"C:\Program Files (x86)\Steam\steamapps\common\Assetto Corsa EVO\AssettoCorsaEVO.exe",
        ),
        PathBuf::from(r"C:\Steam\steamapps\common\Assetto Corsa EVO\AssettoCorsaEVO.exe"),
    ];
    for exe in candidates {
        if let Ok(meta) = fs::metadata(&exe)
            && let Ok(m) = meta.modified()
            && let Ok(d) = m.duration_since(UNIX_EPOCH)
        {
            return Some(d.as_secs());
        }
    }
    None
}

fn disabled_dir(mods_dir: &Path) -> PathBuf {
    mods_dir.parent().unwrap_or(mods_dir).join("mods_disabled")
}

/// List all `.kspkg` car mods in `mods_dir` and its sibling `mods_disabled` folder.
pub fn scan_evo_mods(mods_dir: &Path, evo_build_mtime: Option<u64>) -> Vec<EvoMod> {
    let mut out = Vec::new();
    collect_kspkg(mods_dir, true, evo_build_mtime, &mut out);
    collect_kspkg(&disabled_dir(mods_dir), false, evo_build_mtime, &mut out);
    out.sort_unstable_by(|a, b| {
        b.enabled.cmp(&a.enabled).then_with(|| {
            a.display_name
                .to_ascii_lowercase()
                .cmp(&b.display_name.to_ascii_lowercase())
        })
    });
    out
}

fn collect_kspkg(dir: &Path, enabled: bool, evo_build_mtime: Option<u64>, out: &mut Vec<EvoMod>) {
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if !path.is_file() {
            continue;
        }
        let is_kspkg = path
            .extension()
            .and_then(|s| s.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("kspkg"));
        if !is_kspkg {
            continue;
        }
        let file_name = entry.file_name().to_string_lossy().into_owned();
        if file_name.eq_ignore_ascii_case("content.kspkg") {
            continue;
        }
        let display_name = path
            .file_stem()
            .map(|s| s.to_string_lossy().replace(['_', '-'], " "))
            .unwrap_or_else(|| file_name.clone());
        let meta = entry.metadata().ok();
        let size_bytes = meta.as_ref().map(|m| m.len()).unwrap_or(0);
        let modified_secs = meta
            .and_then(|m| m.modified().ok())
            .and_then(|t| t.duration_since(UNIX_EPOCH).ok())
            .map(|d| d.as_secs())
            .unwrap_or(0);
        let build_mismatch =
            evo_build_mtime.is_some_and(|build| modified_secs > 0 && modified_secs < build);
        out.push(EvoMod {
            file_name,
            display_name,
            path,
            size_bytes,
            modified_secs,
            enabled,
            build_mismatch,
        });
    }
}

/// Copy a `.kspkg` car mod file into `mods_dir` atomically via `.tmp` + rename.
pub fn install_kspkg(src: &Path, mods_dir: &Path) -> Result<String, String> {
    let file_name = src
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| "Invalid .kspkg file name.".to_string())?;
    validate_file_name(file_name)?;
    if file_name.eq_ignore_ascii_case("content.kspkg") {
        return Err("Refusing to overwrite core game archive 'content.kspkg'.".into());
    }
    fs::create_dir_all(mods_dir)
        .map_err(|e| format!("Failed creating {}: {e}", mods_dir.display()))?;
    let dst = mods_dir.join(file_name);
    let tmp = mods_dir.join(format!("{file_name}.scrutineer-tmp"));
    fs::copy(src, &tmp).map_err(|e| format!("Failed copying {file_name}: {e}"))?;
    fs::rename(&tmp, &dst).map_err(|e| {
        let _ = fs::remove_file(&tmp);
        format!("Failed installing {file_name}: {e}")
    })?;
    Ok(file_name.to_string())
}

/// Move a `.kspkg` file between `mods/` and `mods_disabled/`.
pub fn set_evo_mod_enabled(mods_dir: &Path, file_name: &str, enabled: bool) -> Result<(), String> {
    validate_file_name(file_name)?;
    let (src_dir, dst_dir) = if enabled {
        (disabled_dir(mods_dir), mods_dir.to_path_buf())
    } else {
        (mods_dir.to_path_buf(), disabled_dir(mods_dir))
    };
    let src = src_dir.join(file_name);
    if !src.is_file() {
        return Err(format!("EVO mod not found: {}", src.display()));
    }
    fs::create_dir_all(&dst_dir)
        .map_err(|e| format!("Failed creating {}: {e}", dst_dir.display()))?;
    let dst = dst_dir.join(file_name);
    if dst.exists() {
        return Err(format!("Destination already exists: {}", dst.display()));
    }
    fs::rename(&src, &dst).map_err(|e| format!("Failed moving {file_name}: {e}"))
}

/// Permanently delete a disabled `.kspkg` file.
pub fn delete_disabled_evo_mod(mods_dir: &Path, file_name: &str) -> Result<(), String> {
    validate_file_name(file_name)?;
    let target = disabled_dir(mods_dir).join(file_name);
    if !target.is_file() {
        return Err(format!("Disabled EVO mod not found: {}", target.display()));
    }
    fs::remove_file(&target).map_err(|e| format!("Failed deleting {file_name}: {e}"))
}

fn validate_file_name(name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.contains('/')
        || name.contains('\\')
        || name.contains("..")
        || !name.to_ascii_lowercase().ends_with(".kspkg")
    {
        return Err(format!("Invalid .kspkg file name: '{name}'"));
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::SystemTime;

    #[test]
    fn installs_scans_toggles_and_deletes_kspkg_car_mod() {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("scrutineer_evo_{unique}"));
        let mods_dir = root.join("ACE").join("mods");
        fs::create_dir_all(&mods_dir).unwrap();

        let src = root.join("porsche_992_cup.kspkg");
        fs::write(&src, b"KSPKG_MOCK").unwrap();

        assert!(install_kspkg(&root.join("content.kspkg"), &mods_dir).is_err());
        install_kspkg(&src, &mods_dir).unwrap();

        let mods = scan_evo_mods(&mods_dir, Some(u64::MAX));
        assert_eq!(mods.len(), 1);
        assert!(mods[0].enabled);
        assert!(mods[0].build_mismatch);
        assert_eq!(mods[0].display_name, "porsche 992 cup");

        set_evo_mod_enabled(&mods_dir, "porsche_992_cup.kspkg", false).unwrap();
        let mods2 = scan_evo_mods(&mods_dir, None);
        assert_eq!(mods2.len(), 1);
        assert!(!mods2[0].enabled);

        delete_disabled_evo_mod(&mods_dir, "porsche_992_cup.kspkg").unwrap();
        assert!(scan_evo_mods(&mods_dir, None).is_empty());

        let _ = fs::remove_dir_all(&root);
    }
}
