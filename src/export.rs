/// Parses a log line "[HH:mm:ss.SSS] SRC: message" into its parts,
/// using the same slicing as the Java exporter. Lines that don't match
/// are skipped (Java would throw; skipping is the safe equivalent).
fn parse_line(line: &str) -> Option<(String, String, String)> {
    let line = line.strip_prefix('[')?;
    let close = line.find(']')?;
    let timestamp = &line[..close];
    let rest = line.get(close + 2..)?; // skip "] "
    let colon = rest.find(':')?;
    let source = rest[..colon].trim().to_string();
    let message = rest[colon + 1..].trim().to_string();
    Some((timestamp.to_string(), source, message))
}

fn escape_json(s: &str) -> String {
    s.replace('\\', "\\\\")
        .replace('"', "\\\"")
        .replace('\n', "\\n")
        .replace('\r', "\\r")
        .replace('\t', "\\t")
}

/// CSV export, byte-identical to Java's exportAsCSV (fields are quoted but
/// not escaped, same as the Java app).
pub fn to_csv(text: &str) -> String {
    let mut out = String::from("Timestamp,Source,Message\n");
    for line in text.lines() {
        if let Some((timestamp, source, message)) = parse_line(line) {
            out.push_str(&format!("\"{timestamp}\",\"{source}\",\"{message}\"\n"));
        }
    }
    out
}

/// JSON export, byte-identical to Java's exportAsJSON layout.
pub fn to_json(text: &str) -> String {
    let mut out = String::from("{\n  \"messages\": [\n");
    let mut first = true;
    for line in text.lines() {
        if let Some((timestamp, source, message)) = parse_line(line) {
            if !first {
                out.push_str(",\n");
            }
            first = false;
            out.push_str(&format!(
                "    {{\n      \"timestamp\": \"{}\",\n      \"source\": \"{}\",\n      \"message\": \"{}\"\n    }}",
                escape_json(&timestamp),
                escape_json(&source),
                escape_json(&message)
            ));
        }
    }
    out.push_str("\n  ]\n}\n");
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const LOG: &str = "[12:34:56.789] TX: Hello\n[12:34:57.001] RX: World\nnot a log line";

    #[test]
    fn csv_export() {
        assert_eq!(
            to_csv(LOG),
            "Timestamp,Source,Message\n\
             \"12:34:56.789\",\"TX\",\"Hello\"\n\
             \"12:34:57.001\",\"RX\",\"World\"\n"
        );
    }

    #[test]
    fn json_export() {
        assert_eq!(
            to_json(LOG),
            "{\n  \"messages\": [\n    {\n      \"timestamp\": \"12:34:56.789\",\n      \"source\": \"TX\",\n      \"message\": \"Hello\"\n    },\n    {\n      \"timestamp\": \"12:34:57.001\",\n      \"source\": \"RX\",\n      \"message\": \"World\"\n    }\n  ]\n}\n"
        );
    }

    #[test]
    fn empty_log_still_has_structure() {
        assert_eq!(to_csv(""), "Timestamp,Source,Message\n");
        assert_eq!(to_json(""), "{\n  \"messages\": [\n\n  ]\n}\n");
    }

    #[test]
    fn json_escaping() {
        let out = to_json("[12:00:00.000] TX: say \"hi\"\t\r\n");
        assert!(out.contains("say \\\"hi\\\""), "{out}");
    }
}