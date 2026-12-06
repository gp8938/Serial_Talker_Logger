use chrono::Local;

/// Mirrors Java's MessageFormatter.DisplayMode. Names match the Java enum so the
/// config file stays compatible.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DisplayMode {
    Ascii,
    Hex,
    HexAndAscii,
}

impl DisplayMode {
    /// Java's valueOf is case-sensitive and falls back to ASCII on garbage.
    pub fn from_name(name: &str) -> Self {
        match name {
            "HEX" => Self::Hex,
            "HEX_AND_ASCII" => Self::HexAndAscii,
            _ => Self::Ascii,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Ascii => "ASCII",
            Self::Hex => "HEX",
            Self::HexAndAscii => "HEX_AND_ASCII",
        }
    }
}

/// Formats a message as "[HH:mm:ss.SSS] TX/RX: <converted message>", like Java.
pub fn format(message: &str, is_received: bool, mode: DisplayMode) -> String {
    let timestamp = Local::now().format("%H:%M:%S%.3f");
    let direction = if is_received { "RX" } else { "TX" };
    let body = match mode {
        DisplayMode::Ascii => message.to_string(),
        DisplayMode::Hex => string_to_hex(message),
        DisplayMode::HexAndAscii => format!("{} ({})", string_to_hex(message), message),
    };
    format!("[{timestamp}] {direction}: {body}")
}

/// Java's stringToHex: "%02X " per char, trailing space trimmed.
pub fn string_to_hex(input: &str) -> String {
    let mut hex = String::new();
    for c in input.chars() {
        hex.push_str(&format!("{:02X} ", c as u32));
    }
    hex.trim_end().to_string()
}

/// Parses hex input like "48 65 6C 6C 6F" into bytes. Empty input is invalid,
/// matching Java (which errors on a blank hex field).
pub fn parse_hex(input: &str) -> Option<Vec<u8>> {
    let tokens: Vec<&str> = input.split_whitespace().collect();
    if tokens.is_empty() {
        return None;
    }
    let mut out = Vec::with_capacity(tokens.len());
    for token in tokens {
        if token.len() != 2 || !token.chars().all(|c| c.is_ascii_hexdigit()) {
            return None;
        }
        out.push(u8::from_str_radix(token, 16).ok()?);
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_conversion() {
        assert_eq!(string_to_hex("Hello"), "48 65 6C 6C 6F");
        assert_eq!(string_to_hex(""), "");
    }

    #[test]
    fn hex_parsing() {
        assert_eq!(parse_hex("48 65 6C 6C 6F").unwrap(), vec![0x48, 0x65, 0x6C, 0x6C, 0x6F]);
        assert_eq!(parse_hex("  48  65 ").unwrap(), vec![0x48, 0x65]);
        assert_eq!(parse_hex(""), None);
        assert_eq!(parse_hex("   "), None);
        assert_eq!(parse_hex("48 6"), None); // odd-length token
        assert_eq!(parse_hex("48 6g"), None); // not hex
        assert_eq!(parse_hex("486 65"), None); // token too long
    }

    #[test]
    fn format_shapes() {
        let ascii = format("Hello", false, DisplayMode::Ascii);
        assert!(ascii.contains("TX: Hello"), "{ascii}");
        assert!(ascii.starts_with('['));
        let timestamp = ascii.trim_start_matches('[').split(']').next().unwrap();
        assert_eq!(timestamp.len(), 12, "HH:mm:ss.SSS: {timestamp}");

        let rx = format("Hi", true, DisplayMode::Ascii);
        assert!(rx.contains("RX: Hi"), "{rx}");

        let hex = format("AB", false, DisplayMode::Hex);
        assert!(hex.ends_with("TX: 41 42"), "{hex}");

        let both = format("AB", false, DisplayMode::HexAndAscii);
        assert!(both.ends_with("TX: 41 42 (AB)"), "{both}");
    }

    #[test]
    fn display_mode_names_round_trip() {
        for mode in [DisplayMode::Ascii, DisplayMode::Hex, DisplayMode::HexAndAscii] {
            assert_eq!(DisplayMode::from_name(mode.name()), mode);
        }
        assert_eq!(DisplayMode::from_name("garbage"), DisplayMode::Ascii);
    }
}