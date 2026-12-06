use std::io::{Read, Write};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::mpsc::{self, Receiver, Sender, RecvTimeoutError};
use std::sync::Arc;
use std::time::{Duration, Instant};

use serialport::{DataBits, Parity, SerialPort, StopBits};

/// Events the reader thread sends to the GUI.
pub enum RxEvent {
    Data(String),
    Disconnected(String),
}

/// Commands the GUI sends to the reader thread.
enum Cmd {
    Write(Vec<u8>),
    Disconnect,
}

/// Maps the Java/jssc-style integer settings (stored in the config file)
/// onto the serialport crate's enums.
pub fn data_bits(n: i64) -> DataBits {
    match n {
        5 => DataBits::Five,
        6 => DataBits::Six,
        7 => DataBits::Seven,
        _ => DataBits::Eight,
    }
}

pub fn stop_bits(n: i64) -> StopBits {
    if n >= 2 {
        StopBits::Two
    } else {
        StopBits::One
    }
}

// shortcut: serialport crate has no Mark/Space parity; Java config values 3/4 map to None, upgrade if the crate ever adds them
pub fn parity(n: i64) -> Parity {
    match n {
        1 => Parity::Odd,
        2 => Parity::Even,
        _ => Parity::None,
    }
}

/// Owns the serial connection. A reader thread owns the port and forwards
/// received data over a channel; the GUI polls it each frame. Byte counters
/// are atomics shared with the thread; uptime is measured on the GUI side.
pub struct SerialManager {
    tx: Option<Sender<Cmd>>,
    rx: Option<Receiver<RxEvent>>,
    bytes_sent: Arc<AtomicU64>,
    bytes_received: Arc<AtomicU64>,
    connected: bool,
    started: Option<Instant>,
    line_ending: String,
}

impl SerialManager {
    pub fn new() -> Self {
        Self {
            tx: None,
            rx: None,
            bytes_sent: Arc::new(AtomicU64::new(0)),
            bytes_received: Arc::new(AtomicU64::new(0)),
            connected: false,
            started: None,
            line_ending: String::new(),
        }
    }

    pub fn set_line_ending(&mut self, ending: &str) {
        self.line_ending = ending.to_string();
    }

    pub fn is_connected(&self) -> bool {
        self.connected
    }

    pub fn bytes_sent(&self) -> u64 {
        self.bytes_sent.load(Ordering::Relaxed)
    }

    pub fn bytes_received(&self) -> u64 {
        self.bytes_received.load(Ordering::Relaxed)
    }

    pub fn uptime_seconds(&self) -> u64 {
        self.started.map(|t| t.elapsed().as_secs()).unwrap_or(0)
    }

    pub fn connect(
        &mut self,
        port_name: &str,
        baud: u32,
        databits: i64,
        stopbits: i64,
        parity: Parity,
        ctx: eframe::egui::Context,
    ) -> Result<(), String> {
        if self.connected {
            return Ok(());
        }
        let port = serialport::new(port_name, baud)
            .data_bits(data_bits(databits))
            .stop_bits(stop_bits(stopbits))
            .parity(parity)
            .open()
            .map_err(|e| e.to_string())?;

        let (ctrl_tx, ctrl_rx) = mpsc::channel::<Cmd>();
        let (evt_tx, evt_rx) = mpsc::channel::<RxEvent>();
        let sent = Arc::new(AtomicU64::new(0));
        let received = Arc::new(AtomicU64::new(0));
        let (sent_thread, received_thread) = (Arc::clone(&sent), Arc::clone(&received));
        std::thread::spawn(move || reader_thread(port, ctrl_rx, evt_tx, sent_thread, received_thread, ctx));

        self.tx = Some(ctrl_tx);
        self.rx = Some(evt_rx);
        self.bytes_sent = sent;
        self.bytes_received = received;
        self.connected = true;
        self.started = Some(Instant::now());
        Ok(())
    }

    pub fn disconnect(&mut self) {
        if let Some(tx) = self.tx.take() {
            let _ = tx.send(Cmd::Disconnect);
        }
        self.rx = None;
        self.connected = false;
        self.started = None;
    }

    /// Sends a text message with the configured line ending appended,
    /// like Java's sendMessage.
    pub fn send_text(&mut self, message: &str) -> Result<(), String> {
        let data = format!("{message}{}", self.line_ending);
        self.send(data.into_bytes())
    }

    /// Sends raw bytes, like Java's sendBytes (no line ending).
    pub fn send(&mut self, data: Vec<u8>) -> Result<(), String> {
        if !self.connected {
            return Err("Not connected to any port".into());
        }
        self.tx
            .as_ref()
            .ok_or("Not connected to any port")?
            .send(Cmd::Write(data))
            .map_err(|e| e.to_string())
    }

    /// Drains pending reader events. Called once per GUI frame.
    pub fn poll(&mut self) -> Vec<RxEvent> {
        let Some(rx) = &self.rx else {
            return Vec::new();
        };
        let mut events = Vec::new();
        while let Ok(event) = rx.try_recv() {
            events.push(event);
        }
        events
    }
}

fn reader_thread(
    mut port: Box<dyn SerialPort>,
    ctrl: Receiver<Cmd>,
    evt: Sender<RxEvent>,
    sent: Arc<AtomicU64>,
    received: Arc<AtomicU64>,
    ctx: eframe::egui::Context,
) {
    // Reads block at most this long so the Disconnect command is noticed quickly.
    let _ = port.set_timeout(Duration::from_millis(100));
    let mut buf = vec![0u8; 4096];
    loop {
        match ctrl.recv_timeout(Duration::from_millis(50)) {
            Ok(Cmd::Write(data)) => {
                if port.write_all(&data).is_err() {
                    let _ = evt.send(RxEvent::Disconnected("Write failed".into()));
                    return;
                }
                sent.fetch_add(data.len() as u64, Ordering::Relaxed);
            }
            Ok(Cmd::Disconnect) => return,
            Err(RecvTimeoutError::Timeout) => {}
            Err(RecvTimeoutError::Disconnected) => return,
        }
        match port.read(&mut buf) {
            Ok(0) => continue, // read timeout, no data yet
            Ok(n) => {
                received.fetch_add(n as u64, Ordering::Relaxed);
                let text = String::from_utf8_lossy(&buf[..n]).into_owned();
                if evt.send(RxEvent::Data(text)).is_err() {
                    return;
                }
                ctx.request_repaint();
            }
            Err(e) => {
                let _ = evt.send(RxEvent::Disconnected(e.to_string()));
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::BufRead;

    /// Round-trips over a socat virtual serial pair: no hardware needed.
    /// Skipped when socat isn't installed (e.g. minimal containers).
    #[test]
    fn round_trip_over_virtual_serial_pair() {
        let Ok(mut socat) = std::process::Command::new("socat")
            .args(["-d", "-d", "pty,raw,echo=0", "pty,raw,echo=0"])
            .stderr(std::process::Stdio::piped())
            .spawn()
        else {
            eprintln!("socat not available, skipping");
            return;
        };

        // socat logs "N PTY is /dev/pts/N" lines to stderr; grab both paths.
        let mut ports = Vec::new();
        if let Some(stderr) = socat.stderr.take() {
            let mut reader = std::io::BufReader::new(stderr);
            for line in reader.by_ref().lines().map_while(|l| l.ok()) {
                if let Some(idx) = line.find("PTY is ") {
                    ports.push(line[idx + "PTY is ".len()..].trim().to_string());
                }
                if ports.len() == 2 {
                    break;
                }
            }
        }
        assert_eq!(ports.len(), 2, "socat did not report two PTYs");

        let ctx = eframe::egui::Context::default();
        let mut manager = SerialManager::new();
        manager
            .connect(&ports[0], 9600, 8, 1, serialport::Parity::None, ctx)
            .expect("connect to virtual port");

        // The other end of the pair, used as the "device".
        let mut peer = serialport::new(&ports[1], 9600).open().expect("open peer");
        peer.set_timeout(Duration::from_millis(200)).ok();
        let mut buf = [0u8; 64];

        // App -> device.
        manager.send_text("ping\n").expect("send");
        let mut got = Vec::new();
        let deadline = Instant::now() + Duration::from_secs(5);
        while !got.starts_with(b"ping") && Instant::now() < deadline {
            match peer.read(&mut buf) {
                Ok(0) => {}
                Ok(n) => got.extend_from_slice(&buf[..n]),
                Err(_) => break,
            }
        }
        assert_eq!(String::from_utf8_lossy(&got), "ping\n");
        assert_eq!(manager.bytes_sent(), 5);

        // Device -> app.
        peer.write_all(b"pong").expect("peer write");
        let mut received = String::new();
        let deadline = Instant::now() + Duration::from_secs(5);
        while received.is_empty() && Instant::now() < deadline {
            for event in manager.poll() {
                if let RxEvent::Data(text) = event {
                    received = text;
                }
            }
            if received.is_empty() {
                std::thread::sleep(Duration::from_millis(50));
            }
        }
        assert_eq!(received, "pong");
        assert_eq!(manager.bytes_received(), 4);

        manager.disconnect();
        assert!(!manager.is_connected());
        socat.kill().ok();
        socat.wait().ok();
    }
}