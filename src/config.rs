use std::collections::HashMap;
use std::fs;
use std::path::{Path, PathBuf};

// Key names match the Java app's config.properties so an existing config file loads as-is.
pub const KEY_BAUD_RATE: &str = "serial.baudrate";
pub const KEY_DATA_BITS: &str = "serial.databits";
pub const KEY_STOP_BITS: &str = "serial.stopbits";
pub const KEY_PARITY: &str = "serial.parity";
pub const KEY_LAST_PORT: &str = "ui.lastport";
pub const KEY_WINDOW_WIDTH: &str = "ui.window.width";
pub const KEY_WINDOW_HEIGHT: &str = "ui.window.height";
pub const KEY_WINDOW_X: &str = "ui.window.x";
pub const KEY_WINDOW_Y: &str = "ui.window.y";
pub const KEY_AUTO_NEGOTIATE: &str = "serial.autonegotiate";
pub const KEY_DISPLAY_MODE: &str = "ui.displaymode";
pub const KEY_LINE_ENDING: &str = "serial.lineending";
pub const KEY_HEX_MODE: &str = "serial.hexmode";
pub const KEY_AUTO_LOG_ENABLED: &str = "log.auto.enabled";
pub const KEY_AUTO_LOG_PATH: &str = "log.auto.path";

/// Simple `key=value` properties file at ~/.serialtalker/config.properties,
/// same location and format as the Java app.
pub struct Config {
    values: HashMap<String, String>,
    path: PathBuf,
}

impl Config {
    pub fn load() -> Self {
        Self::load_from(&config_path())
    }

    fn load_from(path: &Path) -> Self {
        let values = fs::read_to_string(path)
            .map(|text| {
                text.lines()
                    .filter_map(|line| line.split_once('='))
                    .map(|(key, value)| (key.trim().to_string(), value.to_string()))
                    .collect()
            })
            .unwrap_or_default();
        Config {
            values,
            path: path.to_path_buf(),
        }
    }

    pub fn get_str(&self, key: &str, default: &str) -> String {
        self.values
            .get(key)
            .cloned()
            .unwrap_or_else(|| default.to_string())
    }

    pub fn get_int(&self, key: &str, default: i64) -> i64 {
        self.values
            .get(key)
            .and_then(|v| v.trim().parse().ok())
            .unwrap_or(default)
    }

    pub fn get_bool(&self, key: &str, default: bool) -> bool {
        // Mirrors Java's Boolean.parseBoolean: only "true" is true, anything else is false.
        self.values
            .get(key)
            .map(|v| v.eq_ignore_ascii_case("true"))
            .unwrap_or(default)
    }

    pub fn set_str(&mut self, key: &str, value: &str) {
        self.values.insert(key.to_string(), value.to_string());
    }

    pub fn set_int(&mut self, key: &str, value: i64) {
        self.values.insert(key.to_string(), value.to_string());
    }

    pub fn set_bool(&mut self, key: &str, value: bool) {
        self.values.insert(key.to_string(), value.to_string());
    }

    pub fn save(&self) {
        let mut keys: Vec<_> = self.values.keys().collect();
        keys.sort();
        let mut text = String::from("# Serial Talker Logger configuration\n");
        for key in keys {
            text.push_str(&format!("{}={}\n", key, self.values[key]));
        }
        if let Some(parent) = self.path.parent() {
            if let Err(e) = fs::create_dir_all(parent).and_then(|_| fs::write(&self.path, text)) {
                eprintln!("Failed to save configuration: {e}");
            }
        }
    }
}

fn config_path() -> PathBuf {
    let home = std::env::var_os("HOME")
        .or_else(|| std::env::var_os("USERPROFILE"))
        .unwrap_or_else(|| ".".into());
    PathBuf::from(home)
        .join(".serialtalker")
        .join("config.properties")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn round_trip() {
        let path = std::env::temp_dir().join("stl-config-test.properties");
        let _ = fs::remove_file(&path);
        {
            let mut config = Config::load_from(&path);
            config.set_int(KEY_BAUD_RATE, 115200);
            config.set_bool(KEY_HEX_MODE, true);
            config.set_str(KEY_LAST_PORT, "/dev/ttyUSB0");
            config.save();
        }
        let config = Config::load_from(&path);
        assert_eq!(config.get_int(KEY_BAUD_RATE, 9600), 115200);
        assert!(config.get_bool(KEY_HEX_MODE, false));
        assert_eq!(config.get_str(KEY_LAST_PORT, ""), "/dev/ttyUSB0");
        // Missing keys fall back to defaults; garbage numbers too.
        assert_eq!(config.get_int("nope", 42), 42);
        fs::remove_file(&path).ok();
    }

    #[test]
    fn missing_file_gives_defaults() {
        let config = Config::load_from(Path::new("/nonexistent/dir/config.properties"));
        assert_eq!(config.get_int(KEY_BAUD_RATE, 9600), 9600);
        assert!(!config.get_bool(KEY_AUTO_NEGOTIATE, false));
        assert_eq!(config.get_str(KEY_DISPLAY_MODE, "ASCII"), "ASCII");
    }
}
