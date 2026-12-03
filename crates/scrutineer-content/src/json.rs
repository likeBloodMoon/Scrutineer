use serde::de::DeserializeOwned;

/// Parse JSON with a fast strict path, falling back to a single-pass sanitizer
/// for common Assetto Corsa mod quirks (UTF-8 BOM, raw control chars in strings,
/// trailing commas).
pub fn parse_lenient<T: DeserializeOwned>(raw: &str) -> Result<T, serde_json::Error> {
    let trimmed = raw.strip_prefix('\u{feff}').unwrap_or(raw);
    if let Ok(val) = serde_json::from_str(trimmed) {
        return Ok(val);
    }
    let cleaned = sanitize_json(trimmed);
    serde_json::from_str(&cleaned)
}

fn sanitize_json(input: &str) -> String {
    let mut out = String::with_capacity(input.len() + 32);
    let mut chars = input.chars().peekable();
    let mut in_string = false;
    let mut escaped = false;

    while let Some(c) = chars.next() {
        if in_string {
            if escaped {
                // Only valid JSON escapes stay as-is; invalid ones (e.g. Windows paths) get escaped.
                if matches!(c, '"' | '\\' | '/' | 'b' | 'f' | 'n' | 'r' | 't' | 'u') {
                    out.push(c);
                } else {
                    out.push('\\');
                    out.push(c);
                }
                escaped = false;
            } else {
                match c {
                    '\\' => {
                        out.push('\\');
                        escaped = true;
                    }
                    '"' => {
                        out.push('"');
                        in_string = false;
                    }
                    '\n' => out.push_str("\\n"),
                    '\r' => out.push_str("\\r"),
                    '\t' => out.push_str("\\t"),
                    c if (c as u32) < 0x20 => {
                        // Drop stray non-printable control bytes inside strings.
                    }
                    other => out.push(other),
                }
            }
            continue;
        }

        match c {
            '"' => {
                in_string = true;
                out.push('"');
            }
            ',' => {
                // Strip trailing comma if the next non-whitespace char closes an object/array.
                let mut lookahead = chars.clone();
                let next_sig = lookahead.find(|ch| !ch.is_whitespace());
                if !matches!(next_sig, Some('}') | Some(']')) {
                    out.push(',');
                }
            }
            other => out.push(other),
        }
    }

    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde::Deserialize;

    #[derive(Debug, Deserialize, PartialEq)]
    struct Sample {
        name: String,
        #[serde(default)]
        description: String,
        #[serde(default)]
        tags: Vec<String>,
    }

    #[test]
    fn parses_kunos_raw_newlines_and_trailing_commas() {
        let raw = "\u{feff}{\n\t\"name\": \"Abarth 500\",\n\t\"description\": \"Line 1\n\tLine 2\",\n\t\"tags\": [\"street\", \"italy\",],\n}";
        let parsed: Sample = parse_lenient(raw).expect("lenient parse should succeed");
        assert_eq!(parsed.name, "Abarth 500");
        assert_eq!(parsed.description, "Line 1\n\tLine 2");
        assert_eq!(parsed.tags, vec!["street", "italy"]);
    }

    #[test]
    fn rejects_genuinely_broken_json() {
        let err = parse_lenient::<Sample>("{ not valid at all").unwrap_err();
        assert!(!err.to_string().is_empty());
    }
}
