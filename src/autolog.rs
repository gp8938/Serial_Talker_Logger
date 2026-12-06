use std::fs::{self, OpenOptions};
use std::io::Write;
use std::path::PathBuf;

use chrono::Local;

const MAX_LOG_SIZE: u64 = 10 * 1024 * 1024; // 10MB, same as Java

/// Appends "[yyyy-MM-dd_HH-mm-ss] DIR: message" lines to a log file,
/// rotating to "<file>.<timestamp>.old" when it passes the size limit.
/// Port of Java's AutoLogManager.
pub struct AutoLog {
    file: Option<PathBuf>,
    current_size: u64,
    max_size: u64,
}

impl AutoLog {
    pub fn new() -> Self {
        Self {
            file: None,
            current_size: 0,
            max_size: MAX_LOG_SIZE,
        }
    }

    #[cfg(test)]
    fn with_max_size(max_size: u64) -> Self {
        Self {
            file: None,
            current_size: 0,
            max_size,
        }
    }

    pub fn enable(&mut self, file: PathBuf) {
        self.current_size = fs::metadata(&file).map(|m| m.len()).unwrap_or(0);
        self.file = Some(file);
    }

    pub fn disable(&mut self) {
        self.file = None;
    }

    pub fn is_enabled(&self) -> bool {
        self.file.is_some()
    }

    pub fn log(&mut self, direction: &str, message: &str) {
        if self.file.is_none() {
            return;
        }
        let timestamp = Local::now().format("%Y-%m-%d_%H-%M-%S").to_string();
        let entry = format!("[{timestamp}] {direction}: {message}\n");

        if self.current_size + entry.len() as u64 > self.max_size {
            if let Err(e) = self.rotate(&timestamp) {
                eprintln!("Auto-log rotation failed: {e}");
                return;
            }
        }

        if let Some(file) = self.file.as_ref() {
            match OpenOptions::new().create(true).append(true).open(file) {
                Ok(mut f) => {
                    if let Err(e) = f.write_all(entry.as_bytes()) {
                        eprintln!("Auto-log write failed: {e}");
                        return;
                    }
                    self.current_size += entry.len() as u64;
                }
                Err(e) => eprintln!("Auto-log open failed: {e}"),
            }
        }
    }

    fn rotate(&mut self, timestamp: &str) -> std::io::Result<()> {
        let file = self.file.as_deref().expect("rotate called without a file");
        let name = format!(
            "{}.{}.old",
            file.file_name().and_then(|n| n.to_str()).unwrap_or("serial.log"),
            timestamp
        );
        let rotated = file.with_file_name(name);
        fs::rename(file, &rotated)?;
        self.current_size = 0;
        Ok(())
    }
}

impl Default for AutoLog {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn appends_timestamped_entries() {
        let dir = std::env::temp_dir().join("stl-autolog-test");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("serial.log");
        let mut log = AutoLog::new();
        log.enable(file.clone());
        assert!(log.is_enabled());
        log.log("TX", "hello");
        log.log("RX", "world");
        log.disable();
        log.log("TX", "dropped"); // disabled: nothing appended

        let text = fs::read_to_string(&file).unwrap();
        let lines: Vec<&str> = text.lines().collect();
        assert_eq!(lines.len(), 2);
        assert!(lines[0].contains("TX: hello"), "{}", lines[0]);
        assert!(lines[1].contains("RX: world"), "{}", lines[1]);
        assert!(lines[0].starts_with('['));
        fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn rotates_when_over_size_limit() {
        let dir = std::env::temp_dir().join("stl-autolog-rotate");
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        let file = dir.join("serial.log");
        let mut log = AutoLog::with_max_size(100);
        log.enable(file.clone());
        for i in 0..20 {
            log.log("TX", &format!("message number {i} with some padding"));
        }
        // Rotation happened: an .old sibling exists and the live file is small.
        let old: Vec<_> = fs::read_dir(&dir)
            .unwrap()
            .filter_map(|e| e.ok())
            .filter(|e| e.file_name().to_string_lossy().ends_with(".old"))
            .collect();
        assert!(!old.is_empty(), "expected a rotated .old file");
        assert!(fs::metadata(&file).unwrap().len() <= 100);
        fs::remove_dir_all(&dir).ok();
    }
}