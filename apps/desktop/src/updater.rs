//! Lightweight non-blocking GitHub Releases update check.
//!
//! Uses the OS-bundled `curl` binary (`System32\curl.exe` on Windows 10/11, `curl` on Linux)
//! on a background thread so Scrutineer keeps its ~7 MB release footprint with zero TLS crate bloat.

use std::process::Command;

use serde::Deserialize;

const RELEASES_API: &str = "https://api.github.com/repos/likeBloodMoon/Scrutineer/releases/latest";
const ALLOWED_URL_PREFIX: &str = "https://github.com/likeBloodMoon/Scrutineer/";

pub const CURRENT_VERSION: &str = env!("CARGO_PKG_VERSION");

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UpdateCheckOutcome {
    UpToDate,
    Available {
        version: String,
        url: String,
    },
    /// No release published yet (HTTP 404) or offline/unavailable.
    Unavailable(String),
}

/// Perform a blocking check against GitHub Releases. Always call from a background thread.
pub fn check_latest_release() -> UpdateCheckOutcome {
    let mut cmd = Command::new("curl");
    cmd.args([
        "-sSL",
        "--max-time",
        "6",
        "-w",
        "\n%{http_code}",
        "-H",
        "Accept: application/vnd.github+json",
        "-H",
        &format!("User-Agent: Scrutineer/{CURRENT_VERSION}"),
        RELEASES_API,
    ]);
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        cmd.creation_flags(CREATE_NO_WINDOW);
    }

    let Ok(out) = cmd.output() else {
        return UpdateCheckOutcome::Unavailable("Could not run system curl.".into());
    };
    if !out.status.success() {
        return UpdateCheckOutcome::Unavailable("Could not reach GitHub Releases.".into());
    }

    let full = String::from_utf8_lossy(&out.stdout);
    let (body, status_str) = match full.trim_end().rsplit_once('\n') {
        Some((b, code)) => (b, code.trim()),
        None => ("", full.trim()),
    };
    if status_str == "404" {
        return UpdateCheckOutcome::UpToDate;
    }
    if status_str != "200" {
        return UpdateCheckOutcome::Unavailable(format!("GitHub returned HTTP {status_str}."));
    }

    parse_github_release_json(body, CURRENT_VERSION)
}

#[derive(Deserialize)]
struct GitHubRelease {
    #[serde(default)]
    tag_name: String,
    #[serde(default)]
    html_url: String,
    #[serde(default)]
    draft: bool,
    #[serde(default)]
    prerelease: bool,
}

/// Parse GitHub's `/releases/latest` JSON payload and compare it against `current_version`.
pub fn parse_github_release_json(raw: &str, current_version: &str) -> UpdateCheckOutcome {
    let Ok(rel) = serde_json::from_str::<GitHubRelease>(raw) else {
        return UpdateCheckOutcome::Unavailable("Unexpected response from GitHub Releases.".into());
    };
    if rel.draft || rel.prerelease || rel.tag_name.trim().is_empty() {
        return UpdateCheckOutcome::UpToDate;
    }
    if !rel.html_url.starts_with(ALLOWED_URL_PREFIX) {
        return UpdateCheckOutcome::Unavailable("Release URL failed origin check.".into());
    }
    if is_newer_version(current_version, &rel.tag_name) {
        let clean_ver = rel.tag_name.trim().trim_start_matches('v').to_string();
        UpdateCheckOutcome::Available {
            version: clean_ver,
            url: rel.html_url,
        }
    } else {
        UpdateCheckOutcome::UpToDate
    }
}

/// Returns true if `latest` represents a strictly newer semver than `current`.
/// Handles optional `v` prefix and pre-release suffixes (`0.2.0-beta.1 < 0.2.0`).
pub fn is_newer_version(current: &str, latest: &str) -> bool {
    let Some(cur) = parse_semver(current) else {
        return false;
    };
    let Some(lat) = parse_semver(latest) else {
        return false;
    };
    match lat.core.cmp(&cur.core) {
        std::cmp::Ordering::Greater => true,
        std::cmp::Ordering::Less => false,
        std::cmp::Ordering::Equal => match (cur.pre, lat.pre) {
            // Stable release is newer than a pre-release of the same version.
            (Some(_), None) => true,
            (None, Some(_)) => false,
            (Some(a), Some(b)) => b > a,
            (None, None) => false,
        },
    }
}

struct SemVer<'a> {
    core: (u32, u32, u32),
    pre: Option<&'a str>,
}

fn parse_semver(raw: &str) -> Option<SemVer<'_>> {
    let s = raw.trim().strip_prefix('v').unwrap_or(raw.trim());
    let (core, pre) = match s.split_once('-') {
        Some((c, p)) => (c, Some(p)),
        None => (s, None),
    };
    let mut parts = core.split('.');
    let major = parts.next()?.parse().ok()?;
    let minor = parts.next().unwrap_or("0").parse().ok()?;
    let patch = parts.next().unwrap_or("0").parse().ok()?;
    Some(SemVer {
        core: (major, minor, patch),
        pre,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn semver_comparison_handles_v_prefix_and_prereleases() {
        assert!(is_newer_version("0.1.0", "v0.2.0"));
        assert!(is_newer_version("0.1.0", "0.1.1"));
        assert!(is_newer_version("0.2.0-beta.1", "v0.2.0"));
        assert!(!is_newer_version("0.2.0", "v0.2.0"));
        assert!(!is_newer_version("0.2.0", "v0.1.9"));
        assert!(!is_newer_version("0.2.0", "v0.2.0-beta.2"));
    }

    #[test]
    fn parses_github_release_and_rejects_untrusted_url() {
        let json = r#"{
            "tag_name": "v0.2.0",
            "html_url": "https://github.com/likeBloodMoon/Scrutineer/releases/tag/v0.2.0",
            "draft": false,
            "prerelease": false
        }"#;
        assert_eq!(
            parse_github_release_json(json, "0.1.0"),
            UpdateCheckOutcome::Available {
                version: "0.2.0".into(),
                url: "https://github.com/likeBloodMoon/Scrutineer/releases/tag/v0.2.0".into(),
            }
        );
        assert_eq!(
            parse_github_release_json(json, "0.2.0"),
            UpdateCheckOutcome::UpToDate
        );

        let evil = r#"{
            "tag_name": "v9.9.9",
            "html_url": "https://evil.example/download",
            "draft": false,
            "prerelease": false
        }"#;
        assert!(matches!(
            parse_github_release_json(evil, "0.1.0"),
            UpdateCheckOutcome::Unavailable(_)
        ));
    }
}
