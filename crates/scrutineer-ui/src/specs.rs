fn is_placeholder_spec(raw: &str) -> bool {
    let t = raw.trim();
    if t.is_empty() {
        return true;
    }
    let lower = t.to_ascii_lowercase();
    if matches!(lower.as_str(), "n/a" | "na" | "none" | "unknown" | "tbd") {
        return true;
    }
    !t.chars().any(|c| c.is_alphanumeric())
}

/// Normalize car spec values from `ui_car.json` into consistent, readable units
/// (e.g. `"570 bhp"`, `"1,250 kg"`, `"2.19 kg/hp"`, `"480 Nm"`, `"310 km/h"`).
pub fn normalize_bhp(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if is_placeholder_spec(raw) {
        return None;
    }
    if let Some(n) = extract_number(raw) {
        Some(format!("{} bhp", format_int_commas(n.round() as i64)))
    } else {
        Some(raw.to_string())
    }
}

pub fn normalize_torque(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if is_placeholder_spec(raw) {
        return None;
    }
    if let Some(n) = extract_number(raw) {
        Some(format!("{} Nm", format_int_commas(n.round() as i64)))
    } else {
        Some(raw.to_string())
    }
}

pub fn normalize_weight(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if is_placeholder_spec(raw) {
        return None;
    }
    if let Some(n) = extract_number(raw) {
        Some(format!("{} kg", format_int_commas(n.round() as i64)))
    } else {
        Some(raw.to_string())
    }
}

pub fn normalize_topspeed(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if is_placeholder_spec(raw) {
        return None;
    }
    if let Some(n) = extract_number(raw) {
        let lower = raw.to_ascii_lowercase();
        let unit = if lower.contains("mph") { "mph" } else { "km/h" };
        Some(format!("{} {unit}", format_int_commas(n.round() as i64)))
    } else {
        Some(raw.to_string())
    }
}

pub fn normalize_pwratio(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if is_placeholder_spec(raw) {
        return None;
    }
    if let Some(n) = extract_number(raw) {
        Some(format!("{n:.2} kg/hp"))
    } else {
        Some(raw.to_string())
    }
}

pub fn normalize_accel(raw: &str) -> Option<String> {
    let raw = raw.trim();
    if is_placeholder_spec(raw) {
        return None;
    }
    if let Some(n) = extract_number(raw) {
        Some(format!("{n:.1} s (0–100)"))
    } else {
        Some(raw.to_string())
    }
}

fn extract_number(s: &str) -> Option<f64> {
    let mut started = false;
    let mut buf = String::new();
    for c in s.chars() {
        if c.is_ascii_digit() || (c == '.' && started) {
            started = true;
            buf.push(c);
        } else if (c == ',' || c == ' ') && started {
            // Skip thousands separators inside a number.
        } else if started {
            break;
        }
    }
    buf.parse::<f64>().ok()
}

fn format_int_commas(n: i64) -> String {
    let neg = n < 0;
    let digits = n.unsigned_abs().to_string();
    let mut out = String::with_capacity(digits.len() + digits.len() / 3 + usize::from(neg));
    if neg {
        out.push('-');
    }
    for (i, ch) in digits.chars().enumerate() {
        let rem = digits.len() - i;
        if i > 0 && rem.is_multiple_of(3) {
            out.push(',');
        }
        out.push(ch);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn normalizes_common_ac_spec_strings() {
        assert_eq!(normalize_bhp("570bhp").as_deref(), Some("570 bhp"));
        assert_eq!(normalize_weight("1250kg").as_deref(), Some("1,250 kg"));
        assert_eq!(
            normalize_pwratio("2.19kg/hp").as_deref(),
            Some("2.19 kg/hp")
        );
        assert_eq!(normalize_torque("540Nm").as_deref(), Some("540 Nm"));
        assert_eq!(normalize_topspeed("320km/h").as_deref(), Some("320 km/h"));
        assert_eq!(
            normalize_accel("3.4s 0-100").as_deref(),
            Some("3.4 s (0–100)")
        );
        assert_eq!(normalize_bhp("  "), None);
        assert_eq!(normalize_accel("---"), None);
        assert_eq!(normalize_accel("--"), None);
        assert_eq!(normalize_topspeed("N/A"), None);
        assert_eq!(normalize_torque("?"), None);
    }
}
