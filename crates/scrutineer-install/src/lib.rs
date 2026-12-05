use std::collections::BTreeMap;
use std::fs::{self, File};
use std::io;
use std::path::{Component, Path, PathBuf};

use scrutineer_paths::AcPaths;
use zip::ZipArchive;

#[derive(Copy, Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ModKind {
    Car,
    Track,
    App,
}

impl ModKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Car => "Car",
            Self::Track => "Track",
            Self::App => "App",
        }
    }
}

#[derive(Debug, Clone)]
pub struct DetectedMod {
    pub kind: ModKind,
    pub id: String,
    /// Normalized forward-slash prefix inside the archive mapping to the mod folder root.
    pub archive_prefix: String,
    pub unpacked_bytes: u64,
    pub already_installed: bool,
    pub selected: bool,
}

#[derive(Debug, Clone)]
pub struct ArchivePreview {
    pub archive_path: PathBuf,
    pub file_name: String,
    pub total_bytes: u64,
    pub items: Vec<DetectedMod>,
    /// First 200 archive paths, shown when an archive isn't recognized as an AC mod.
    pub file_tree: Vec<String>,
}

#[derive(Debug, Clone)]
pub struct DisabledMod {
    pub kind: ModKind,
    pub id: String,
    pub dir: PathBuf,
}

#[derive(Debug, Clone)]
pub enum UndoOp {
    /// Re-enable a mod that was just disabled.
    ReEnable { kind: ModKind, id: String },
    /// Move newly installed mods to their disabled folder.
    DisableInstalled(Vec<(ModKind, String)>),
}

struct ArchiveEntryMeta {
    norm_path: String,
    size: u64,
}

/// Inspect a `.zip` or `.7z` archive without extracting it, detecting cars, tracks, and apps.
pub fn inspect_archive(archive_path: &Path, paths: &AcPaths) -> Result<ArchivePreview, String> {
    let ext = archive_path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    let entries = match ext.as_str() {
        "zip" => list_zip_entries(archive_path)?,
        "7z" => list_7z_entries(archive_path)?,
        other => {
            return Err(format!(
                "Unsupported archive format '.{other}'. Drop a .zip or .7z file."
            ));
        }
    };

    let mut detected: BTreeMap<(ModKind, String), DetectedMod> = BTreeMap::new();
    let mut file_tree = Vec::with_capacity(entries.len().min(200));

    for entry in &entries {
        if file_tree.len() < 200 {
            file_tree.push(entry.norm_path.clone());
        }
        let parts: Vec<&str> = entry
            .norm_path
            .split('/')
            .filter(|s| !s.is_empty())
            .collect();
        if parts.is_empty() {
            continue;
        }

        // Car: <prefix>/<id>/ui/ui_car.json
        if parts.len() >= 3
            && parts
                .last()
                .is_some_and(|p| p.eq_ignore_ascii_case("ui_car.json"))
            && parts[parts.len() - 2].eq_ignore_ascii_case("ui")
        {
            let id = parts[parts.len() - 3].to_string();
            let prefix = parts[..parts.len() - 2].join("/");
            let already_installed = active_dir(paths, ModKind::Car).join(&id).is_dir();
            detected
                .entry((ModKind::Car, id.clone()))
                .or_insert(DetectedMod {
                    kind: ModKind::Car,
                    id,
                    archive_prefix: prefix,
                    unpacked_bytes: 0,
                    already_installed,
                    selected: !already_installed,
                });
            continue;
        }

        // Track: <prefix>/<id>/ui/ui_track.json or <prefix>/<id>/ui/<layout>/ui_track.json
        if parts.len() >= 3
            && parts
                .last()
                .is_some_and(|p| p.eq_ignore_ascii_case("ui_track.json"))
        {
            let ui_idx = if parts[parts.len() - 2].eq_ignore_ascii_case("ui") {
                Some(parts.len() - 2)
            } else if parts.len() >= 4 && parts[parts.len() - 3].eq_ignore_ascii_case("ui") {
                Some(parts.len() - 3)
            } else {
                None
            };
            if let Some(idx) = ui_idx
                && idx >= 1
            {
                let id = parts[idx - 1].to_string();
                let prefix = parts[..idx].join("/");
                let already_installed = active_dir(paths, ModKind::Track).join(&id).is_dir();
                detected
                    .entry((ModKind::Track, id.clone()))
                    .or_insert(DetectedMod {
                        kind: ModKind::Track,
                        id,
                        archive_prefix: prefix,
                        unpacked_bytes: 0,
                        already_installed,
                        selected: !already_installed,
                    });
                continue;
            }
        }

        // Python app: apps/python/<id>/<id>.py (or any file inside apps/python/<id>/)
        if let Some(pos) = parts
            .windows(2)
            .position(|w| w[0].eq_ignore_ascii_case("apps") && w[1].eq_ignore_ascii_case("python"))
            && parts.len() >= pos + 4
        {
            let id = parts[pos + 2].to_string();
            let prefix = parts[..=pos + 2].join("/");
            let already_installed = active_dir(paths, ModKind::App).join(&id).is_dir();
            detected
                .entry((ModKind::App, id.clone()))
                .or_insert(DetectedMod {
                    kind: ModKind::App,
                    id,
                    archive_prefix: prefix,
                    unpacked_bytes: 0,
                    already_installed,
                    selected: !already_installed,
                });
        }
    }

    // Sum unpacked bytes per detected mod.
    let mut items: Vec<DetectedMod> = detected.into_values().collect();
    for entry in &entries {
        for item in &mut items {
            let prefix_slash = format!("{}/", item.archive_prefix);
            if entry.norm_path.starts_with(&prefix_slash) {
                item.unpacked_bytes = item.unpacked_bytes.saturating_add(entry.size);
            }
        }
    }
    // If all detected items conflict, default them to selected so the user sees what will overwrite.
    if !items.is_empty() && items.iter().all(|i| !i.selected) {
        for item in &mut items {
            item.selected = true;
        }
    }

    let total_bytes = items.iter().map(|i| i.unpacked_bytes).sum();
    let file_name = archive_path
        .file_name()
        .map(|s| s.to_string_lossy().into_owned())
        .unwrap_or_else(|| "archive".into());

    Ok(ArchivePreview {
        archive_path: archive_path.to_path_buf(),
        file_name,
        total_bytes,
        items,
        file_tree,
    })
}

/// Extract all selected items in `preview` into the AC install folder.
/// Returns `(installed_count, newly_installed_for_undo)`.
pub fn install_preview(
    preview: &ArchivePreview,
    paths: &AcPaths,
) -> Result<(usize, Vec<(ModKind, String)>), String> {
    let targets: Vec<(String, PathBuf, ModKind, String, bool)> = preview
        .items
        .iter()
        .filter(|i| i.selected)
        .map(|i| {
            let dst = active_dir(paths, i.kind).join(&i.id);
            (
                format!("{}/", i.archive_prefix),
                dst,
                i.kind,
                i.id.clone(),
                i.already_installed,
            )
        })
        .collect();

    if targets.is_empty() {
        return Err("No items selected to install.".into());
    }

    for (_, dst, _, _, _) in &targets {
        fs::create_dir_all(dst).map_err(|e| format!("Failed to create {}: {e}", dst.display()))?;
    }

    let ext = preview
        .archive_path
        .extension()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase())
        .unwrap_or_default();

    match ext.as_str() {
        "zip" => extract_zip(&preview.archive_path, &targets)?,
        "7z" => extract_7z(&preview.archive_path, &targets)?,
        other => return Err(format!("Unsupported archive format '.{other}'")),
    }

    let newly_installed: Vec<(ModKind, String)> = targets
        .iter()
        .filter(|(_, _, _, _, existed)| !*existed)
        .map(|(_, _, kind, id, _)| (*kind, id.clone()))
        .collect();

    Ok((targets.len(), newly_installed))
}

/// Move a mod safely between its active folder and its `*_disabled` folder.
pub fn set_mod_enabled(
    paths: &AcPaths,
    kind: ModKind,
    id: &str,
    enabled: bool,
) -> Result<(), String> {
    validate_id(id)?;
    let (src_root, dst_root) = if enabled {
        (disabled_dir(paths, kind), active_dir(paths, kind))
    } else {
        (active_dir(paths, kind), disabled_dir(paths, kind))
    };
    let src = src_root.join(id);
    if !src.is_dir() {
        return Err(format!("Folder not found: {}", src.display()));
    }
    fs::create_dir_all(&dst_root)
        .map_err(|e| format!("Failed to create {}: {e}", dst_root.display()))?;
    let dst = dst_root.join(id);
    if dst.exists() {
        return Err(format!("Destination already exists: {}", dst.display()));
    }
    fs::rename(&src, &dst).map_err(|e| format!("Failed to move {}: {e}", src.display()))
}

/// Permanently delete a mod from the disabled folder (requires explicit user confirmation in UI).
pub fn delete_disabled_mod(paths: &AcPaths, kind: ModKind, id: &str) -> Result<(), String> {
    validate_id(id)?;
    let target = disabled_dir(paths, kind).join(id);
    if !target.is_dir() {
        return Err(format!("Disabled folder not found: {}", target.display()));
    }
    fs::remove_dir_all(&target).map_err(|e| format!("Failed to delete {}: {e}", target.display()))
}

/// List all mods currently sitting in `cars_disabled`, `tracks_disabled`, and `apps/python_disabled`.
pub fn list_disabled_mods(paths: &AcPaths) -> Vec<DisabledMod> {
    let mut out = Vec::new();
    for kind in [ModKind::Car, ModKind::Track, ModKind::App] {
        let root = disabled_dir(paths, kind);
        let Ok(entries) = fs::read_dir(root) else {
            continue;
        };
        for entry in entries.flatten() {
            if entry.file_type().map(|ft| ft.is_dir()).unwrap_or(false) {
                let id = entry.file_name().to_string_lossy().into_owned();
                out.push(DisabledMod {
                    kind,
                    id,
                    dir: entry.path(),
                });
            }
        }
    }
    out.sort_unstable_by(|a, b| a.kind.cmp(&b.kind).then_with(|| a.id.cmp(&b.id)));
    out
}

/// Execute an Undo operation (re-enable a disabled mod, or disable newly installed mods).
pub fn apply_undo(paths: &AcPaths, op: &UndoOp) -> Result<String, String> {
    match op {
        UndoOp::ReEnable { kind, id } => {
            set_mod_enabled(paths, *kind, id, true)?;
            Ok(format!("Re-enabled '{}' ({})", id, kind.label()))
        }
        UndoOp::DisableInstalled(items) => {
            for (kind, id) in items {
                set_mod_enabled(paths, *kind, id, false)?;
            }
            Ok(format!(
                "Moved {} newly installed item(s) to disabled mods",
                items.len()
            ))
        }
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = 1024.0 * 1024.0;
    const GB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GB {
        format!("{:.2} GB", b / GB)
    } else if b >= MB {
        format!("{:.1} MB", b / MB)
    } else if b >= KB {
        format!("{:.0} KB", b / KB)
    } else {
        format!("{bytes} B")
    }
}

fn active_dir(paths: &AcPaths, kind: ModKind) -> PathBuf {
    match kind {
        ModKind::Car => paths.cars_dir(),
        ModKind::Track => paths.tracks_dir(),
        ModKind::App => paths.install_dir.join("apps").join("python"),
    }
}

fn disabled_dir(paths: &AcPaths, kind: ModKind) -> PathBuf {
    match kind {
        ModKind::Car => paths.install_dir.join("content").join("cars_disabled"),
        ModKind::Track => paths.install_dir.join("content").join("tracks_disabled"),
        ModKind::App => paths.install_dir.join("apps").join("python_disabled"),
    }
}

fn validate_id(id: &str) -> Result<(), String> {
    if id.is_empty() || id.contains('/') || id.contains('\\') || id == "." || id == ".." {
        return Err(format!("Invalid mod id: '{id}'"));
    }
    Ok(())
}

/// Sanitize a relative path from an archive, rejecting `..`, root prefixes, and empty paths.
fn safe_rel_path(raw: &str) -> Option<PathBuf> {
    let mut out = PathBuf::new();
    for part in raw.replace('\\', "/").split('/') {
        if part.is_empty() || part == "." {
            continue;
        }
        if part == ".." || part.contains(':') {
            return None;
        }
        out.push(part);
    }
    (!out.as_os_str().is_empty()).then_some(out)
}

fn normalize_zip_path(path: &Path) -> String {
    path.components()
        .filter_map(|c| match c {
            Component::Normal(s) => Some(s.to_string_lossy().into_owned()),
            _ => None,
        })
        .collect::<Vec<_>>()
        .join("/")
}

fn list_zip_entries(archive_path: &Path) -> Result<Vec<ArchiveEntryMeta>, String> {
    let file = File::open(archive_path).map_err(|e| format!("Cannot open archive: {e}"))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("Invalid .zip archive: {e}"))?;
    let mut out = Vec::with_capacity(archive.len());
    for i in 0..archive.len() {
        let Ok(entry) = archive.by_index(i) else {
            continue;
        };
        if entry.is_dir() {
            continue;
        }
        let Some(enclosed) = entry.enclosed_name() else {
            continue;
        };
        out.push(ArchiveEntryMeta {
            norm_path: normalize_zip_path(&enclosed),
            size: entry.size(),
        });
    }
    Ok(out)
}

fn list_7z_entries(archive_path: &Path) -> Result<Vec<ArchiveEntryMeta>, String> {
    let mut file = File::open(archive_path).map_err(|e| format!("Cannot open archive: {e}"))?;
    let len = file
        .metadata()
        .map_err(|e| format!("Cannot stat archive: {e}"))?
        .len();
    let reader = sevenz_rust::SevenZReader::new(&mut file, len, sevenz_rust::Password::empty())
        .map_err(|e| format!("Invalid .7z archive: {e}"))?;
    let mut out = Vec::new();
    for entry in &reader.archive().files {
        if entry.is_directory() {
            continue;
        }
        if let Some(safe) = safe_rel_path(entry.name()) {
            out.push(ArchiveEntryMeta {
                norm_path: normalize_zip_path(&safe),
                size: entry.size(),
            });
        }
    }
    Ok(out)
}

type ExtractTarget = (String, PathBuf, ModKind, String, bool);

fn extract_zip(archive_path: &Path, targets: &[ExtractTarget]) -> Result<(), String> {
    let file = File::open(archive_path).map_err(|e| format!("Cannot reopen archive: {e}"))?;
    let mut archive = ZipArchive::new(file).map_err(|e| format!("Invalid .zip archive: {e}"))?;

    for i in 0..archive.len() {
        let mut entry = archive
            .by_index(i)
            .map_err(|e| format!("Failed reading zip entry: {e}"))?;
        let Some(enclosed) = entry.enclosed_name() else {
            continue;
        };
        let norm = normalize_zip_path(&enclosed);
        let Some((dst_root, rel)) = match_target(&norm, targets) else {
            continue;
        };
        let Some(safe_rel) = safe_rel_path(rel) else {
            continue;
        };
        let out_path = dst_root.join(safe_rel);
        if entry.is_dir() {
            fs::create_dir_all(&out_path)
                .map_err(|e| format!("Failed creating {}: {e}", out_path.display()))?;
        } else {
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)
                    .map_err(|e| format!("Failed creating {}: {e}", parent.display()))?;
            }
            let mut out_file = File::create(&out_path)
                .map_err(|e| format!("Failed creating {}: {e}", out_path.display()))?;
            io::copy(&mut entry, &mut out_file)
                .map_err(|e| format!("Failed writing {}: {e}", out_path.display()))?;
        }
    }
    Ok(())
}

fn extract_7z(archive_path: &Path, targets: &[ExtractTarget]) -> Result<(), String> {
    let mut file = File::open(archive_path).map_err(|e| format!("Cannot reopen archive: {e}"))?;
    let len = file
        .metadata()
        .map_err(|e| format!("Cannot stat archive: {e}"))?
        .len();
    let mut reader = sevenz_rust::SevenZReader::new(&mut file, len, sevenz_rust::Password::empty())
        .map_err(|e| format!("Invalid .7z archive: {e}"))?;

    reader
        .for_each_entries(|entry, data| {
            if entry.is_directory() {
                return Ok(true);
            }
            let Some(safe_full) = safe_rel_path(entry.name()) else {
                return Ok(true);
            };
            let norm = normalize_zip_path(&safe_full);
            let Some((dst_root, rel)) = match_target(&norm, targets) else {
                return Ok(true);
            };
            let Some(safe_rel) = safe_rel_path(rel) else {
                return Ok(true);
            };
            let out_path = dst_root.join(safe_rel);
            if let Some(parent) = out_path.parent() {
                fs::create_dir_all(parent)?;
            }
            let mut out_file = File::create(&out_path)?;
            io::copy(data, &mut out_file)?;
            Ok(true)
        })
        .map_err(|e| format!("Failed extracting .7z archive: {e}"))
}

fn match_target<'a>(norm: &'a str, targets: &'a [ExtractTarget]) -> Option<(&'a Path, &'a str)> {
    targets.iter().find_map(|(prefix, dst_root, _, _, _)| {
        norm.strip_prefix(prefix.as_str())
            .filter(|rel| !rel.is_empty())
            .map(|rel| (dst_root.as_path(), rel))
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Write;
    use std::time::{SystemTime, UNIX_EPOCH};
    use zip::write::SimpleFileOptions;

    fn temp_ac_root(tag: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let root = std::env::temp_dir().join(format!("scrutineer_install_{tag}_{unique}"));
        fs::create_dir_all(root.join("content/cars")).unwrap();
        fs::create_dir_all(root.join("content/tracks")).unwrap();
        root
    }

    #[test]
    fn inspects_installs_disables_undoes_and_deletes_zip_mod() {
        let root = temp_ac_root("zip");
        let zip_path = root.join("gt3_pack.zip");
        {
            let f = File::create(&zip_path).unwrap();
            let mut w = zip::ZipWriter::new(f);
            w.start_file(
                "content/cars/my_gt3/ui/ui_car.json",
                SimpleFileOptions::default(),
            )
            .unwrap();
            w.write_all(br#"{"name":"My GT3"}"#).unwrap();
            w.start_file(
                "content/tracks/spa_test/ui/gp/ui_track.json",
                SimpleFileOptions::default(),
            )
            .unwrap();
            w.write_all(br#"{"name":"Spa GP"}"#).unwrap();
            w.finish().unwrap();
        }

        let paths = AcPaths::from_install_dir(root.clone()).unwrap();
        let preview = inspect_archive(&zip_path, &paths).unwrap();
        assert_eq!(preview.items.len(), 2);
        assert!(
            preview
                .items
                .iter()
                .all(|i| !i.already_installed && i.selected)
        );

        let (count, undo_items) = install_preview(&preview, &paths).unwrap();
        assert_eq!(count, 2);
        assert_eq!(undo_items.len(), 2);
        assert!(root.join("content/cars/my_gt3/ui/ui_car.json").is_file());
        assert!(
            root.join("content/tracks/spa_test/ui/gp/ui_track.json")
                .is_file()
        );

        // Re-inspect detects conflicts
        let preview2 = inspect_archive(&zip_path, &paths).unwrap();
        assert!(preview2.items.iter().all(|i| i.already_installed));

        // Undo moves newly installed items to disabled
        apply_undo(&paths, &UndoOp::DisableInstalled(undo_items)).unwrap();
        assert_eq!(list_disabled_mods(&paths).len(), 2);

        // Re-enable car via Undo
        apply_undo(
            &paths,
            &UndoOp::ReEnable {
                kind: ModKind::Car,
                id: "my_gt3".into(),
            },
        )
        .unwrap();
        assert!(root.join("content/cars/my_gt3/ui/ui_car.json").is_file());

        // Permanent delete of disabled track
        delete_disabled_mod(&paths, ModKind::Track, "spa_test").unwrap();
        assert!(list_disabled_mods(&paths).is_empty());

        let _ = fs::remove_dir_all(&root);
    }

    #[test]
    fn unknown_archive_returns_file_tree_and_rejects_traversal() {
        let root = temp_ac_root("unknown");
        let zip_path = root.join("random.zip");
        {
            let f = File::create(&zip_path).unwrap();
            let mut w = zip::ZipWriter::new(f);
            w.start_file("readme.txt", SimpleFileOptions::default())
                .unwrap();
            w.write_all(b"hello").unwrap();
            w.finish().unwrap();
        }
        let paths = AcPaths::from_install_dir(root.clone()).unwrap();
        let preview = inspect_archive(&zip_path, &paths).unwrap();
        assert!(preview.items.is_empty());
        assert_eq!(preview.file_tree, vec!["readme.txt"]);
        assert!(safe_rel_path("../escape.txt").is_none());
        assert!(safe_rel_path("C:/windows/system32").is_none());

        let _ = fs::remove_dir_all(&root);
    }
}
