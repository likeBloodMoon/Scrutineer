//! Dynamic parser for Custom Shaders Patch's self-describing `extension/config/*.ini`
//! schema files, overlaid with user overrides from `Documents/Assetto Corsa/cfg/extension/*.ini`.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use crate::settings::{parse_ini, patch_ini_file};

/// A single CSP module loaded from `<ac>/extension/config/<file>` + user overrides.
#[derive(Debug, Clone, PartialEq)]
pub struct CspModuleSchema {
    /// Filename, e.g. `"weather_fx.ini"`.
    pub file: String,
    /// Category prefix from `FULLNAME` (e.g. `"Graphics"`, `"Camera"`, `"General"`).
    pub category: String,
    /// Display name (e.g. `"Weather FX"`, `"Extra FX"`, `"Cockpit (Neck FX)"`).
    pub name: String,
    pub short_description: String,
    pub description: String,
    pub order: f32,
    /// Whether the module has a user-toggleable `[BASIC] ENABLED` flag.
    pub has_enabled_toggle: bool,
    /// Effective enabled state (default from CSP config, overridden by user cfg).
    pub enabled: bool,
    pub default_enabled: bool,
    /// Ordered list of visible sections and their settings.
    pub sections: Vec<CspSection>,
}

impl CspModuleSchema {
    /// Number of settings whose current value differs from CSP's default.
    pub fn modified_count(&self) -> usize {
        let mut n = usize::from(self.has_enabled_toggle && self.enabled != self.default_enabled);
        for sec in &self.sections {
            for item in &sec.items {
                if item.is_modified() {
                    n += 1;
                }
            }
        }
        n
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct CspSection {
    pub id: String,
    pub title: String,
    pub hint: String,
    pub items: Vec<CspItem>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum CspControl {
    Bool,
    Range {
        min: f32,
        max: f32,
        is_percent: bool,
        unit: String,
        step: Option<f32>,
    },
    /// `(value, display_label)` pairs.
    Enum(Vec<(String, String)>),
    Text,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CspItem {
    pub section: String,
    pub key: String,
    pub label: String,
    pub tooltip: String,
    pub default_value: String,
    pub value: String,
    pub control: CspControl,
    /// Simple visibility condition `(key_in_same_section, expected_value)` when present.
    pub visible_when: Option<(String, String)>,
}

impl CspItem {
    pub fn is_modified(&self) -> bool {
        self.value.trim() != self.default_value.trim()
    }

    pub fn as_bool(&self) -> bool {
        let v = self.value.trim();
        v == "1" || v.eq_ignore_ascii_case("true")
    }

    pub fn as_f32(&self) -> f32 {
        self.value
            .trim()
            .parse::<f32>()
            .or_else(|_| self.default_value.trim().parse::<f32>())
            .unwrap_or(0.0)
    }
}

/// Load every user-facing CSP module from `<ac_install>/extension/config/*.ini`,
/// merging user overrides from `<docs>/cfg/extension/*.ini`.
pub fn load_csp_modules(ac_install: &Path, docs_dir: Option<&Path>) -> Vec<CspModuleSchema> {
    let config_dir = ac_install.join("extension").join("config");
    let Ok(entries) = fs::read_dir(&config_dir) else {
        return Vec::new();
    };
    let user_ext_dir = docs_dir.map(|d| d.join("cfg").join("extension"));

    let mut modules = Vec::new();
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("ini") {
            continue;
        }
        let Some(file_name) = path.file_name().and_then(|n| n.to_str()) else {
            continue;
        };
        // Skip internal CSP lookup tables (`data_*.ini`).
        if file_name.starts_with("data_") {
            continue;
        }
        let Ok(raw) = fs::read_to_string(&path) else {
            continue;
        };
        let overrides = user_ext_dir
            .as_deref()
            .and_then(|d| fs::read_to_string(d.join(file_name)).ok())
            .map(|s| parse_ini(&s))
            .unwrap_or_default();

        if let Some(m) = parse_csp_module(file_name, &raw, &overrides, ac_install) {
            modules.push(m);
        }
    }

    modules.sort_by(|a, b| {
        a.category
            .cmp(&b.category)
            .then_with(|| {
                a.order
                    .partial_cmp(&b.order)
                    .unwrap_or(std::cmp::Ordering::Equal)
            })
            .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
    });
    modules
}

/// Persist a single CSP setting `(section, key) = value` into
/// `Documents/Assetto Corsa/cfg/extension/<file>` losslessly.
pub fn save_csp_setting(
    docs_dir: &Path,
    file: &str,
    section: &str,
    key: &str,
    value: &str,
) -> std::io::Result<()> {
    // Prevent path traversal in module filenames.
    if file.contains('/') || file.contains('\\') || file.contains("..") {
        return Err(std::io::Error::new(
            std::io::ErrorKind::InvalidInput,
            "invalid CSP module filename",
        ));
    }
    let path = docs_dir.join("cfg").join("extension").join(file);
    patch_ini_file(&path, &[(section, key, value.to_string())])
}

/// Parse a single CSP `extension/config/<file>` schema and overlay user overrides.
pub fn parse_csp_module(
    file_name: &str,
    raw: &str,
    overrides: &HashMap<String, HashMap<String, String>>,
    ac_install: &Path,
) -> Option<CspModuleSchema> {
    let mut in_meta = false;
    let mut has_meta = false;
    let mut full_name = String::new();
    let mut description = String::new();
    let mut short_description = String::new();
    let mut order = 0.0f32;

    let mut cur_sec_id = String::new();
    let mut cur_sec_title = String::new();
    let mut cur_sec_hint = String::new();
    let mut cur_sec_hidden = false;
    let mut cur_items: Vec<CspItem> = Vec::new();
    let mut sections: Vec<CspSection> = Vec::new();

    let mut has_enabled_toggle = false;
    let mut default_enabled = true;
    let mut enabled = true;

    let flush_section = |sections: &mut Vec<CspSection>,
                         id: &mut String,
                         title: &mut String,
                         hint: &mut String,
                         hidden: &mut bool,
                         items: &mut Vec<CspItem>| {
        if !id.is_empty() && !*hidden && !items.is_empty() {
            let display_title = if title.is_empty() {
                humanize_key(id)
            } else {
                title.clone()
            };
            sections.push(CspSection {
                id: id.clone(),
                title: display_title,
                hint: clean_csp_markup(hint),
                items: std::mem::take(items),
            });
        } else {
            items.clear();
        }
        id.clear();
        title.clear();
        hint.clear();
        *hidden = false;
    };

    for raw_line in raw.lines() {
        let line = raw_line.trim().trim_start_matches('\u{feff}');
        if line.is_empty() {
            continue;
        }
        // Section header
        if let Some(sec) = line.strip_prefix('[').and_then(|s| s.strip_suffix(']')) {
            flush_section(
                &mut sections,
                &mut cur_sec_id,
                &mut cur_sec_title,
                &mut cur_sec_hint,
                &mut cur_sec_hidden,
                &mut cur_items,
            );
            let sec_trim = sec.trim();
            if sec_trim == "ℹ" || sec_trim.eq_ignore_ascii_case("INFO") {
                in_meta = true;
                has_meta = true;
            } else {
                in_meta = false;
                cur_sec_id = sec_trim.to_string();
            }
            continue;
        }

        if in_meta {
            if line.starts_with(';') || line.starts_with('#') {
                continue;
            }
            if let Some((k, v)) = line.split_once('=') {
                let k = k.trim();
                let v = v.trim();
                match k {
                    "FULLNAME" => full_name = v.to_string(),
                    "DESCRIPTION" => description = clean_csp_markup(v),
                    "SHORT_DESCRIPTION" => short_description = clean_csp_markup(v),
                    "ORDER" => {
                        if let Ok(o) = v.parse::<f32>() {
                            order = o;
                        }
                    }
                    _ => {}
                }
            }
            continue;
        }

        if cur_sec_id.is_empty() {
            continue;
        }

        // Section-level comments immediately after `[SECTION]`
        if let Some(comment) = line.strip_prefix(';') {
            let c = comment.trim();
            if cur_items.is_empty() {
                if c.eq_ignore_ascii_case("hidden") {
                    cur_sec_hidden = true;
                } else if cur_sec_title.is_empty()
                    && !c.starts_with(';')
                    && !c.starts_with('[')
                    && !c.contains('=')
                {
                    cur_sec_title = c.to_string();
                }
            }
            continue;
        }

        if cur_sec_hidden {
            continue;
        }

        // Key=Value ; Label ; Spec ; ...
        let Some((key_raw, rest)) = line.split_once('=') else {
            continue;
        };
        let key = key_raw.trim();
        if key.is_empty() {
            continue;
        }
        if key == "__HINT_BOTTOM" || key == "__HINT_TOP" {
            let hint_val = rest.split(";;").next().unwrap_or(rest).trim();
            if !hint_val.is_empty() {
                cur_sec_hint = hint_val.to_string();
            }
            continue;
        }
        if key.starts_with("__") {
            continue;
        }

        let (val_part, comment_part) = split_value_and_comment(rest);
        let default_val = val_part.trim().to_string();

        // Check user override
        let current_val = overrides
            .get(&cur_sec_id.to_ascii_uppercase())
            .and_then(|m| m.get(&key.to_ascii_uppercase()))
            .cloned()
            .unwrap_or_else(|| default_val.clone());

        let meta_parts: Vec<&str> = comment_part
            .map(|c| c.split(';').map(str::trim).collect())
            .unwrap_or_default();

        // Skip explicitly hidden keys
        if meta_parts
            .iter()
            .any(|p| p.eq_ignore_ascii_case("hidden") || p.starts_with("hidden "))
        {
            // Still capture [BASIC] ENABLED even if BASIC is hidden (e.g. graphics_adjustments)
            if cur_sec_id.eq_ignore_ascii_case("BASIC") && key.eq_ignore_ascii_case("ENABLED") {
                default_enabled = default_val == "1";
                enabled = current_val == "1";
            }
            continue;
        }

        // Handle `[BASIC] ENABLED` as the module's top-level toggle
        if cur_sec_id.eq_ignore_ascii_case("BASIC") && key.eq_ignore_ascii_case("ENABLED") {
            has_enabled_toggle = true;
            default_enabled = default_val == "1";
            enabled = current_val == "1";
            continue;
        }

        // Keys with no metadata comment at all are usually internal constants
        if comment_part.is_none() {
            continue;
        }

        let raw_label = meta_parts.first().copied().unwrap_or("");
        let (label, tooltip) = split_label_and_tooltip(raw_label, key);
        let spec = meta_parts.get(1).copied().unwrap_or("");

        // Parse simple `visible with KEY=VAL` or `visible with KEY:VAL`
        let visible_when = meta_parts.iter().skip(2).find_map(|p| {
            let cond = p.strip_prefix("visible with ")?;
            // Only handle simple single-key equality cleanly; complex boolean expressions stay visible
            if cond.contains(" and ") || cond.contains(" or ") || cond.contains('/') {
                return None;
            }
            let (ck, cv) = cond.split_once('=').or_else(|| cond.split_once(':'))?;
            Some((ck.trim().to_string(), cv.trim().to_string()))
        });

        let control = parse_control_spec(spec, &default_val, ac_install);

        cur_items.push(CspItem {
            section: cur_sec_id.clone(),
            key: key.to_string(),
            label,
            tooltip,
            default_value: default_val,
            value: current_val,
            control,
            visible_when,
        });
    }

    flush_section(
        &mut sections,
        &mut cur_sec_id,
        &mut cur_sec_title,
        &mut cur_sec_hint,
        &mut cur_sec_hidden,
        &mut cur_items,
    );

    if !has_meta || full_name.is_empty() {
        return None;
    }

    let (category, name) = match full_name.split_once(':') {
        Some((cat, rest)) => (cat.trim().to_string(), rest.trim().to_string()),
        None => ("General".to_string(), full_name.trim().to_string()),
    };

    Some(CspModuleSchema {
        file: file_name.to_string(),
        category,
        name,
        short_description,
        description,
        order,
        has_enabled_toggle,
        enabled,
        default_enabled,
        sections,
    })
}

fn split_value_and_comment(s: &str) -> (&str, Option<&str>) {
    let mut in_quotes = false;
    for (i, ch) in s.char_indices() {
        if ch == '"' {
            in_quotes = !in_quotes;
        } else if ch == ';' && !in_quotes {
            return (&s[..i], Some(&s[i + 1..]));
        }
    }
    (s, None)
}

fn split_label_and_tooltip(raw: &str, fallback_key: &str) -> (String, String) {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return (humanize_key(fallback_key), String::new());
    }
    if let Some(open) = trimmed.find('(')
        && trimmed.ends_with(')')
        && open > 0
    {
        let label = trimmed[..open].trim().to_string();
        let tip = trimmed[open + 1..trimmed.len() - 1].trim().to_string();
        return (label, tip);
    }
    (trimmed.to_string(), String::new())
}

fn humanize_key(key: &str) -> String {
    let mut out = String::with_capacity(key.len());
    for (i, part) in key.split('_').filter(|s| !s.is_empty()).enumerate() {
        if i > 0 {
            out.push(' ');
        }
        let mut chars = part.chars();
        if let Some(first) = chars.next() {
            for c in first.to_uppercase() {
                out.push(c);
            }
            for c in chars {
                for lc in c.to_lowercase() {
                    out.push(lc);
                }
            }
        }
    }
    out
}

fn clean_csp_markup(s: &str) -> String {
    // Strip simple CM BBCode / HTML hints like `<br>` and `<url="...">...</url>`
    let s = s.replace("<br>", "\n");
    let mut out = String::with_capacity(s.len());
    let mut in_tag = false;
    for ch in s.chars() {
        if ch == '<' {
            in_tag = true;
        } else if ch == '>' {
            in_tag = false;
        } else if !in_tag {
            out.push(ch);
        }
    }
    out.trim().to_string()
}

fn parse_control_spec(spec: &str, default_val: &str, ac_install: &Path) -> CspControl {
    let s = spec.trim();
    if s.eq_ignore_ascii_case("1 or 0") || s.eq_ignore_ascii_case("0 or 1") {
        return CspControl::Bool;
    }

    // `look for <script.lua> in <rel_dir>`
    if let Some(rest) = s.strip_prefix("look for ")
        && let Some((file_pat, dir_rel)) = rest.split_once(" in ")
    {
        let file_pat = file_pat.trim();
        let dir_rel = dir_rel.trim();
        let mut opts = Vec::new();
        let base = ac_install.join(dir_rel);
        if let Ok(rd) = fs::read_dir(&base) {
            let mut names: Vec<String> = rd
                .flatten()
                .filter_map(|e| {
                    let p = e.path();
                    if p.is_dir() && p.join(file_pat).is_file() {
                        p.file_name()?.to_str().map(String::from)
                    } else {
                        None
                    }
                })
                .collect();
            names.sort();
            for n in names {
                let label = humanize_key(&n);
                opts.push((n, label));
            }
        }
        if !opts.is_empty() {
            return CspControl::Enum(opts);
        }
    }

    // `from <min>[unit] to <max>[, perc.][, round to <step>]`
    if let Some(rest) = s.strip_prefix("from ")
        && let Some((min_raw, after_to)) = rest.split_once(" to ")
    {
        let (min_num, unit) = parse_num_and_unit(min_raw.trim());
        let mut parts = after_to.split(',');
        let max_raw = parts.next().unwrap_or("").trim();
        let (max_num, max_unit) = parse_num_and_unit(max_raw);
        let mut is_percent = false;
        let mut step = None;
        for extra in parts {
            let e = extra.trim();
            if e.starts_with("perc") {
                is_percent = true;
            } else if let Some(st) = e.strip_prefix("round to ") {
                step = st.trim().parse::<f32>().ok();
            }
        }
        if let (Some(min), Some(max)) = (min_num, max_num)
            && max > min
        {
            let final_unit = if !unit.is_empty() { unit } else { max_unit };
            return CspControl::Range {
                min,
                max,
                is_percent,
                unit: final_unit,
                step,
            };
        }
    }

    // Enum options: `0 for Low, 1 for Medium` OR `Always is 0, "Exterior view" is 1`
    if s.contains(" for ") || s.contains(" is ") {
        let mut opts = Vec::new();
        for chunk in split_csv_respecting_quotes(s) {
            let c = chunk.trim();
            if c.is_empty() || c == "__separator__" {
                continue;
            }
            if let Some((val, lbl)) = c.split_once(" for ") {
                opts.push((val.trim().to_string(), unquote(lbl.trim())));
            } else if let Some((lbl, val)) = c.rsplit_once(" is ") {
                opts.push((val.trim().to_string(), unquote(lbl.trim())));
            }
        }
        if opts.len() >= 2 {
            return CspControl::Enum(opts);
        }
    }

    // Fallback: if default is purely 0/1 and spec is empty, keep as Text unless clearly bool
    let _ = default_val;
    CspControl::Text
}

fn parse_num_and_unit(s: &str) -> (Option<f32>, String) {
    let mut end = 0;
    for (i, ch) in s.char_indices() {
        if ch.is_ascii_digit() || ch == '.' || (i == 0 && (ch == '-' || ch == '+')) {
            end = i + ch.len_utf8();
        } else {
            break;
        }
    }
    let num = s[..end].parse::<f32>().ok();
    let unit = s[end..].trim().to_string();
    (num, unit)
}

fn split_csv_respecting_quotes(s: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut start = 0;
    let mut in_quotes = false;
    for (i, ch) in s.char_indices() {
        if ch == '"' {
            in_quotes = !in_quotes;
        } else if ch == ',' && !in_quotes {
            out.push(&s[start..i]);
            start = i + 1;
        }
    }
    if start <= s.len() {
        out.push(&s[start..]);
    }
    out
}

fn unquote(s: &str) -> String {
    let t = s.trim();
    t.strip_prefix('"')
        .and_then(|r| r.strip_suffix('"'))
        .unwrap_or(t)
        .to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_csp_schema_and_applies_user_overrides() {
        let schema = r#"
[ℹ]
FULLNAME=Graphics: Extra FX
DESCRIPTION=Adds a secondary rendering pass.
SHORT_DESCRIPTION=More post-processing
ORDER=-1.6

[BASIC]
; Extension
ENABLED=1 ; Active; 1 or 0
EXTERIOR_ONLY=0 ; Enable condition; Always is 0, "Exterior view" is 1, "Replays only" is 2

[SSLR]
; Local reflections (SSLR)
ENABLED=1 ; Active; 1 or 0
SCALE=1 ; Resolution; from 0.5 to 1, perc.
TRACING_QUALITY3=3 ; Quality; 0 for "Low (Old)", 3 for "Simple (New)"
USE_TAA=0 ; Internal; hidden

[SECRET]
; hidden
FOO=1 ; Hidden; 1 or 0
"#;
        let user_ini = "[BASIC]\nENABLED=0\n[SSLR]\nSCALE=0.75\n";
        let overrides = parse_ini(user_ini);
        let m = parse_csp_module("extra_fx.ini", schema, &overrides, Path::new(".")).unwrap();

        assert_eq!(m.category, "Graphics");
        assert_eq!(m.name, "Extra FX");
        assert!(m.has_enabled_toggle);
        assert!(m.default_enabled);
        assert!(
            !m.enabled,
            "user override ENABLED=0 must override default 1"
        );
        assert_eq!(m.sections.len(), 2, "hidden [SECRET] must be skipped");
        assert_eq!(m.sections[1].title, "Local reflections (SSLR)");
        assert_eq!(m.sections[1].items.len(), 3, "hidden USE_TAA skipped");
        assert_eq!(m.sections[1].items[1].value, "0.75");
        assert!(m.sections[1].items[1].is_modified());
        assert_eq!(m.modified_count(), 2);
    }
}
