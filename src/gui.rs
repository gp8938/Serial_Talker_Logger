use std::path::PathBuf;
use std::time::{Duration, Instant};

use eframe::egui;

use crate::autolog::AutoLog;
use crate::baud;
use crate::config::{self, Config};
use crate::export;
use crate::formatter::{self, DisplayMode};
use crate::history::CommandHistory;
use crate::serial::{self, RxEvent, SerialManager};

const TITLE: &str = "Serial Communication GUI";
const NO_PORTS: &str = "No COM ports found";
const BAUD_OPTIONS: [&str; 7] = ["9600", "14400", "19200", "28800", "38400", "57600", "115200"];
const PARITY_OPTIONS: [&str; 5] = ["None", "Odd", "Even", "Mark", "Space"];
const DISPLAY_MODE_OPTIONS: [&str; 3] = ["ASCII", "HEX", "HEX and ASCII"];
const LINE_ENDING_OPTIONS: [&str; 4] = ["None", "CR (\\r)", "LF (\\n)", "CRLF (\\r\\n)"];

fn line_ending_string(mode: i64) -> &'static str {
    match mode {
        1 => "\r",
        2 => "\n",
        3 => "\r\n",
        _ => "",
    }
}

enum ExportKind {
    Csv,
    Json,
}

/// Draft values for the settings dialog; repopulated each time it opens,
/// committed on OK (like Java's showSettingsDialog).
#[derive(Default)]
struct SettingsDraft {
    baud: usize,
    data_bits: String,
    stop_bits: String,
    parity: usize,
    display_mode: usize,
    line_ending: usize,
    auto_log: bool,
    log_path: String,
}

pub struct SerialGuiApp {
    config: Config,
    manager: SerialManager,
    auto_log: AutoLog,
    history: CommandHistory,
    display_mode: DisplayMode,
    baud_rate: i64,
    data_bits: i64,
    stop_bits: i64,
    parity: i64,
    auto_negotiate: bool,
    hex_mode: bool,
    scroll_locked: bool,
    /// Formatted log lines, rendered one per row.
    lines: Vec<String>,
    /// Formatted RX lines held back while Scroll Lock is active.
    buffered: Vec<String>,
    input_text: String,
    ports: Vec<String>,
    selected_port: String,
    last_port_refresh: Instant,
    no_ports_warning_shown: bool,
    connection_status: String,
    error: Option<String>,
    settings_open: bool,
    settings: SettingsDraft,
    search_open: bool,
    search_term: String,
    search_result: String,
    /// Indices into `lines` containing the searched term (first hit per line).
    search_matches: Vec<usize>,
    search_cursor: usize,
    search_matched_term: String,
    search_highlight: bool,
    /// One-shot request to scroll the log to a line (search jump / unlock flush).
    pending_jump: Option<usize>,
    started: Instant,
}

impl SerialGuiApp {
    fn new(config: Config) -> Self {
        let display_mode =
            DisplayMode::from_name(&config.get_str(config::KEY_DISPLAY_MODE, "ASCII"));
        let mut manager = SerialManager::new();
        manager.set_line_ending(line_ending_string(
            config.get_int(config::KEY_LINE_ENDING, 0),
        ));

        let mut auto_log = AutoLog::new();
        let log_path = config.get_str(config::KEY_AUTO_LOG_PATH, "serial.log");
        if config.get_bool(config::KEY_AUTO_LOG_ENABLED, false) && !log_path.is_empty() {
            auto_log.enable(PathBuf::from(&log_path));
        }

        let mut app = Self {
            config,
            manager,
            auto_log,
            history: CommandHistory::new(),
            display_mode,
            baud_rate: 0,
            data_bits: 0,
            stop_bits: 0,
            parity: 0,
            auto_negotiate: false,
            hex_mode: false,
            scroll_locked: false,
            lines: Vec::new(),
            buffered: Vec::new(),
            input_text: String::new(),
            ports: Vec::new(),
            selected_port: String::new(),
            last_port_refresh: Instant::now() - Duration::from_secs(2), // refresh on first frame
            no_ports_warning_shown: false,
            connection_status: "Disconnected".to_string(),
            error: None,
            settings_open: false,
            settings: SettingsDraft::default(),
            search_open: false,
            search_term: String::new(),
            search_result: "Enter search term".to_string(),
            search_matches: Vec::new(),
            search_cursor: 0,
            search_matched_term: String::new(),
            search_highlight: false,
            pending_jump: None,
            started: Instant::now(),
        };
        app.restore_configuration();
        app.refresh_ports();
        app
    }

    /// Java's restoreConfiguration: load every persisted setting.
    fn restore_configuration(&mut self) {
        self.baud_rate = self.config.get_int(config::KEY_BAUD_RATE, 9600);
        self.data_bits = self.config.get_int(config::KEY_DATA_BITS, 8);
        self.stop_bits = self.config.get_int(config::KEY_STOP_BITS, 1);
        self.parity = self.config.get_int(config::KEY_PARITY, 0);
        self.auto_negotiate = self.config.get_bool(config::KEY_AUTO_NEGOTIATE, false);
        self.hex_mode = self.config.get_bool(config::KEY_HEX_MODE, false);
    }

    /// Java's saveConfiguration, called when the window closes.
    fn save_configuration(&mut self, frame: &eframe::Frame) {
        self.config.set_int(config::KEY_BAUD_RATE, self.baud_rate);
        self.config.set_int(config::KEY_DATA_BITS, self.data_bits);
        self.config.set_int(config::KEY_STOP_BITS, self.stop_bits);
        self.config.set_int(config::KEY_PARITY, self.parity);
        self.config.set_bool(config::KEY_AUTO_NEGOTIATE, self.auto_negotiate);
        if let Some(window) = frame.winit_window() {
            // Java stores logical points; convert from physical pixels.
            // (outer_position is Err on Wayland, which doesn't allow it.)
            let scale = window.scale_factor();
            if let Ok(pos) = window.outer_position() {
                self.config.set_int(config::KEY_WINDOW_X, (pos.x as f64 / scale) as i64);
                self.config.set_int(config::KEY_WINDOW_Y, (pos.y as f64 / scale) as i64);
            }
            let size = window.outer_size();
            self.config
                .set_int(config::KEY_WINDOW_WIDTH, (size.width as f64 / scale) as i64);
            self.config
                .set_int(config::KEY_WINDOW_HEIGHT, (size.height as f64 / scale) as i64);
        }
        if !self.selected_port.is_empty() && self.selected_port != NO_PORTS {
            self.config
                .set_str(config::KEY_LAST_PORT, &self.selected_port);
        }
        self.config.save();
    }

    /// Java's refreshPortList.
    fn refresh_ports(&mut self) {
        self.last_port_refresh = Instant::now();
        let ports: Vec<String> = serialport::available_ports()
            .map(|infos| infos.into_iter().map(|info| info.port_name).collect())
            .unwrap_or_default();
        if ports.is_empty() {
            if !self.no_ports_warning_shown {
                self.error = Some("Warning: No COM ports found".to_string());
                self.no_ports_warning_shown = true;
            }
            self.ports = ports;
            return;
        }
        self.no_ports_warning_shown = false;
        if !ports.contains(&self.selected_port) {
            self.selected_port = ports[0].clone();
        }
        self.ports = ports;
    }

    fn toggle_connection(&mut self, ctx: &egui::Context) {
        if self.manager.is_connected() {
            self.manager.disconnect();
            self.connection_status = "Disconnected".to_string();
            // Java's disconnect() fires onDisconnected("Disconnected"), so the log
            // literally reads "Disconnected: Disconnected" - kept for parity.
            self.append_tx("Disconnected: Disconnected");
        } else {
            self.connect(ctx);
        }
    }

    /// Java's connectToSerialPort, including baud negotiation.
    fn connect(&mut self, ctx: &egui::Context) {
        if self.selected_port.is_empty() || self.selected_port == NO_PORTS {
            self.error = Some("No port selected".to_string());
            return;
        }
        let port = self.selected_port.clone();
        let mut baud = self.baud_rate;

        if self.auto_negotiate {
            let probe = serialport::new(&port, baud.max(1) as u32)
                .data_bits(serial::data_bits(self.data_bits))
                .stop_bits(serial::stop_bits(self.stop_bits))
                .parity(serial::parity(self.parity))
                .open();
            let actual = match probe {
                Ok(mut probe_port) => baud::negotiate(&mut probe_port),
                Err(_) => {
                    self.error = Some(format!("Failed to open port for negotiation: {port}"));
                    self.baud_rate
                }
            };
            if actual > 0 {
                self.append_tx(&format!("Auto-negotiated baud rate: {actual}"));
                baud = actual;
            } else {
                self.error = Some(format!(
                    "Failed to negotiate baud rate. Using default: {}",
                    self.baud_rate
                ));
                baud = self.baud_rate;
            }
        }

        self.baud_rate = baud;
        match self.manager.connect(
            &port,
            baud.max(1) as u32,
            self.data_bits,
            self.stop_bits,
            serial::parity(self.parity),
            ctx.clone(),
        ) {
            Ok(()) => {
                self.connection_status = format!("Connected to {port} @ {baud} baud");
                self.append_tx(&format!("Connected to {port}"));
            }
            Err(e) => self.error = Some(format!("Error opening port: {e}")),
        }
    }

    /// Java's sendSerialMessage + the button/shortcut handler that follows it:
    /// the input is cleared and added to history even when sending fails.
    fn send_from_input(&mut self) {
        self.send_message();
        if !self.input_text.trim().is_empty() {
            self.history.add(&self.input_text);
        }
        self.input_text.clear();
    }

    fn send_message(&mut self) {
        if !self.manager.is_connected() {
            self.error = Some("Not connected to any port".to_string());
            return;
        }
        let message = self.input_text.clone();
        if self.hex_mode {
            match formatter::parse_hex(&message) {
                Some(bytes) => {
                    if let Err(e) = self.manager.send(bytes) {
                        self.error = Some(format!("Error sending data: {e}"));
                        return;
                    }
                    let logged = format!("[Hex] {message}");
                    self.append_tx(&logged);
                    self.auto_log.log("TX", &logged);
                }
                None => {
                    self.error = Some(
                        "Invalid hex format. Use space-separated pairs (e.g., 48 65 6C 6C 6F)"
                            .to_string(),
                    );
                }
            }
        } else if let Err(e) = self.manager.send_text(&message) {
            self.error = Some(format!("Error sending data: {e}"));
        } else {
            self.append_tx(&message);
            self.auto_log.log("TX", &message);
        }
    }

    /// Java's onDataReceived: format on arrival; Scroll Lock buffers the
    /// already-formatted line and skips the auto-log (as Java does).
    fn poll_events(&mut self) {
        for event in self.manager.poll() {
            match event {
                RxEvent::Data(text) => {
                    let formatted = formatter::format(&text, true, self.display_mode);
                    if self.scroll_locked {
                        self.buffered.push(formatted);
                    } else {
                        self.lines.push(formatted);
                        self.auto_log.log("RX", &text);
                    }
                }
                RxEvent::Disconnected(reason) => {
                    self.manager.disconnect();
                    self.connection_status = "Disconnected".to_string();
                    self.append_tx(&format!("Disconnected: {reason}"));
                }
            }
        }
    }

    fn append_tx(&mut self, message: &str) {
        self.lines
            .push(formatter::format(message, false, self.display_mode));
    }

    fn save_output_to_file(&mut self) {
        if let Some(path) = rfd::FileDialog::new().save_file() {
            let mut text = String::new();
            for line in &self.lines {
                text.push_str(line);
                text.push('\n');
            }
            if let Err(e) = std::fs::write(&path, text) {
                self.error = Some(format!("Error saving file: {e}"));
            }
        }
    }

    fn export_log(&mut self, kind: ExportKind) {
        let text = self.lines.join("\n");
        let (content, default_name, label) = match kind {
            ExportKind::Csv => (export::to_csv(&text), "output.csv", "CSV"),
            ExportKind::Json => (export::to_json(&text), "output.json", "JSON"),
        };
        if let Some(path) = rfd::FileDialog::new().set_file_name(default_name).save_file() {
            if let Err(e) = std::fs::write(&path, content) {
                self.error = Some(format!("Error exporting {label}: {e}"));
            }
        }
    }

    fn open_settings(&mut self) {
        self.settings = SettingsDraft {
            baud: BAUD_OPTIONS
                .iter()
                .position(|b| *b == self.baud_rate.to_string())
                .unwrap_or(0),
            data_bits: self.data_bits.to_string(),
            stop_bits: self.stop_bits.to_string(),
            parity: self.parity.clamp(0, 4) as usize,
            display_mode: match self.display_mode {
                DisplayMode::Ascii => 0,
                DisplayMode::Hex => 1,
                DisplayMode::HexAndAscii => 2,
            },
            line_ending: self.config.get_int(config::KEY_LINE_ENDING, 0).clamp(0, 3) as usize,
            auto_log: self.auto_log.is_enabled(),
            log_path: self.config.get_str(config::KEY_AUTO_LOG_PATH, "serial.log"),
        };
        self.settings_open = true;
    }

    /// Java's settings dialog OK handler. Invalid numbers show an error and
    /// nothing is applied.
    fn apply_settings(&mut self, ctx: &egui::Context) {
        let baud = BAUD_OPTIONS[self.settings.baud]
            .parse::<i64>()
            .unwrap_or(self.baud_rate);
        let Ok(data_bits) = self.settings.data_bits.trim().parse::<i64>() else {
            self.error = Some("Invalid number format in settings".to_string());
            self.settings_open = false;
            return;
        };
        let Ok(stop_bits) = self.settings.stop_bits.trim().parse::<i64>() else {
            self.error = Some("Invalid number format in settings".to_string());
            self.settings_open = false;
            return;
        };

        self.baud_rate = baud;
        self.data_bits = data_bits;
        self.stop_bits = stop_bits;
        self.parity = self.settings.parity as i64;

        let mode = [
            DisplayMode::Ascii,
            DisplayMode::Hex,
            DisplayMode::HexAndAscii,
        ][self.settings.display_mode];
        self.config.set_str(config::KEY_DISPLAY_MODE, mode.name());
        self.display_mode = mode;

        let line_ending = self.settings.line_ending as i64;
        self.config.set_int(config::KEY_LINE_ENDING, line_ending);
        self.manager.set_line_ending(line_ending_string(line_ending));

        let auto_log_enabled = self.settings.auto_log;
        let log_path = self.settings.log_path.trim().to_string();
        self.config
            .set_bool(config::KEY_AUTO_LOG_ENABLED, auto_log_enabled);
        self.config.set_str(config::KEY_AUTO_LOG_PATH, &log_path);
        if auto_log_enabled && !log_path.is_empty() {
            self.auto_log.enable(PathBuf::from(&log_path));
        } else {
            self.auto_log.disable();
        }

        self.settings_open = false;
        if self.manager.is_connected() {
            // Java reconnects with the new settings after a manual disconnect.
            self.manager.disconnect();
            self.connection_status = "Disconnected".to_string();
            self.append_tx("Disconnected: Disconnected");
            self.connect(ctx);
        }
    }

    // ---- search ----

    fn collect_search_matches(&mut self) {
        self.search_matched_term = self.search_term.clone();
        self.search_matches = self
            .lines
            .iter()
            .enumerate()
            .filter(|(_, line)| line.contains(&self.search_term))
            .map(|(i, _)| i)
            .collect();
    }

    /// Java's performSearch. `from_start` mirrors the Enter key (restart at
    /// the top); otherwise advance to the next match, wrapping like Java.
    fn run_search(&mut self, from_start: bool) {
        if self.search_term.is_empty() {
            self.search_result = "Enter search term".to_string();
            self.search_matches.clear();
            self.search_matched_term.clear();
            return;
        }
        if from_start {
            self.search_cursor = 0;
        } else if self.search_cursor + 1 < self.search_matches.len()
            && self.search_term == self.search_matched_term
        {
            self.search_cursor += 1;
        } else {
            self.search_cursor = 0; // wrap to the first match
        }
        if self.search_term != self.search_matched_term {
            self.collect_search_matches();
        }
        if self.search_matches.is_empty() {
            self.search_result = "No matches found".to_string();
            return;
        }
        if self.search_cursor >= self.search_matches.len() {
            self.search_cursor = 0;
        }
        self.goto_match();
    }

    /// Java's Previous button: no wrap-around. With a term that hasn't been
    /// searched yet there is no position to go back from, so it does nothing
    /// (matching Java's negative `lastIndexOf` start).
    fn search_previous(&mut self) {
        if self.search_term.is_empty() || self.search_term != self.search_matched_term {
            return;
        }
        if self.search_cursor > 0 && !self.search_matches.is_empty() {
            self.search_cursor -= 1;
            self.goto_match();
        }
    }

    fn goto_match(&mut self) {
        let Some(&line) = self.search_matches.get(self.search_cursor) else {
            return;
        };
        // Character position in the whole log text, like Java's report.
        let mut pos: usize = 0;
        for earlier in &self.lines[..line] {
            pos += earlier.chars().count() + 1; // +1 for the newline
        }
        if let Some(byte_idx) = self.lines[line].find(&self.search_term) {
            pos += self.lines[line][..byte_idx].chars().count();
        }
        self.search_result = format!("Match found at position {pos}");
        self.pending_jump = Some(line);
    }

    // ---- shortcuts ----

    fn handle_shortcuts(&mut self, ctx: &egui::Context) {
        let input_id = egui::Id::unique("message_input");
        // Up/down arrows walk the command history while the input has focus,
        // consuming the keys so the TextEdit doesn't move its cursor.
        if ctx.memory(|m| m.has_focus(input_id)) {
            for (key, pick) in [
                (egui::Key::ArrowUp, true),
                (egui::Key::ArrowDown, false),
            ] {
                if ctx.input(|i| i.key_pressed(key)) {
                    self.input_text = if pick {
                        self.history.previous().to_string()
                    } else {
                        self.history.next().to_string()
                    };
                    ctx.input_mut(|i| {
                        i.events.retain(|e| {
                            !matches!(e, egui::Event::Key { key: k, pressed: true, .. } if *k == key)
                        });
                    });
                }
            }
        }

        let ctrl = ctx.input(|i| i.modifiers.command);
        if ctrl
            && !self.settings_open
            && !self.search_open
            && ctx.input(|i| i.key_pressed(egui::Key::Enter))
        {
            self.send_from_input();
        }
        if ctrl && ctx.input(|i| i.key_pressed(egui::Key::L)) {
            self.lines.clear();
        }
        if ctrl && ctx.input(|i| i.key_pressed(egui::Key::S)) {
            self.save_output_to_file();
        }
        if ctrl && ctx.input(|i| i.key_pressed(egui::Key::F)) {
            self.search_open = true;
        }
    }
}

impl eframe::App for SerialGuiApp {
    fn ui(&mut self, ui: &mut egui::Ui, frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        if ctx.input(|i| i.viewport().close_requested()) {
            self.save_configuration(frame);
            self.manager.disconnect();
        }

        if self.last_port_refresh.elapsed() >= Duration::from_secs(2) {
            self.refresh_ports();
        }
        self.poll_events();
        self.handle_shortcuts(&ctx);

        // Panels: first added is outermost, CentralPanel last.
        self.show_menu_bar(ui, &ctx);
        self.show_status_bar(ui);
        self.show_input_bar(ui);
        self.show_log(ui, &ctx);
        self.show_error_window(&ctx);
        self.show_settings_window(&ctx);
        self.show_search_window(&ctx);

        // Java ticks the status bar once per second.
        ctx.request_repaint_after(Duration::from_secs(1));
    }
}

impl SerialGuiApp {
    fn show_menu_bar(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::Panel::top("menu_bar").show(ui, |ui| {
            ui.menu_button("File", |ui| {
                if ui.button("Save as Text").clicked() {
                    self.save_output_to_file();
                }
                if ui.button("Export as CSV").clicked() {
                    self.export_log(ExportKind::Csv);
                }
                if ui.button("Export as JSON").clicked() {
                    self.export_log(ExportKind::Json);
                }
                ui.separator();
                if ui.button("Exit").clicked() {
                    ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                }
            });
            ui.menu_button("Settings", |ui| {
                if ui.button("Settings").clicked() {
                    self.open_settings();
                }
                ui.separator();
                let before = self.auto_negotiate;
                ui.checkbox(&mut self.auto_negotiate, "Auto-Negotiate Speed");
                if self.auto_negotiate != before {
                    self.config
                        .set_bool(config::KEY_AUTO_NEGOTIATE, self.auto_negotiate);
                }
            });
        });
    }

    fn show_status_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("status_bar").show(ui, |ui| {
            let status = if self.started.elapsed() >= Duration::from_secs(1) {
                let mut status = format!(
                    "Bytes Sent: {} | Bytes Received: {}",
                    self.manager.bytes_sent(),
                    self.manager.bytes_received()
                );
                if self.manager.is_connected() {
                    let secs = self.manager.uptime_seconds();
                    status += &format!(
                        " | Uptime: {:02}:{:02}:{:02}",
                        secs / 3600,
                        (secs % 3600) / 60,
                        secs % 60
                    );
                }
                status
            } else {
                "Ready".to_string()
            };
            ui.label(status);
        });
    }

    fn show_input_bar(&mut self, ui: &mut egui::Ui) {
        egui::Panel::bottom("input_bar").show(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Message:");
                let edit_width = (ui.available_width() - 160.0).max(60.0);
                ui.add(
                    egui::TextEdit::singleline(&mut self.input_text)
                        .id(egui::Id::unique("message_input"))
                        .desired_width(edit_width)
                        .hint_text(if self.hex_mode {
                            "Enter hex values (e.g., 48 65 6C 6C 6F)"
                        } else {
                            "Enter text message"
                        }),
                );
                if ui.button("Send (Ctrl+Enter)").clicked() {
                    self.send_from_input();
                }
            });
        });
    }

    fn show_log(&mut self, ui: &mut egui::Ui, ctx: &egui::Context) {
        egui::CentralPanel::default().show(ui, |ui| {
            // Control row: LED, status, port combo, connect, clear, locks.
            ui.horizontal(|ui| {
                let connected = self.manager.is_connected();
                let led = if connected {
                    egui::Color32::from_rgb(0, 255, 0)
                } else {
                    egui::Color32::from_rgb(255, 0, 0)
                };
                ui.label(egui::RichText::new("●").color(led).size(16.0));
                let status_color = if connected {
                    egui::Color32::from_rgb(0, 128, 0)
                } else {
                    egui::Color32::from_rgb(192, 0, 0)
                };
                ui.label(
                    egui::RichText::new(&self.connection_status)
                        .color(status_color),
                );
                ui.label("Port:");
                let port_label = if self.ports.is_empty() {
                    NO_PORTS.to_string()
                } else {
                    self.selected_port.clone()
                };
                egui::ComboBox::from_id_salt("port_combo")
                    .selected_text(port_label)
                    .width(160.0)
                    .show_ui(ui, |ui| {
                        for port in &self.ports {
                            ui.selectable_value(&mut self.selected_port, port.clone(), port);
                        }
                    });
                ui.add_enabled_ui(!self.ports.is_empty(), |ui| {
                    let label = if connected { "Disconnect" } else { "Connect" };
                    if ui.button(label).clicked() {
                        self.toggle_connection(ctx);
                    }
                });
                if ui.button("Clear").clicked() {
                    self.lines.clear();
                }
                ui.checkbox(&mut self.scroll_locked, "Scroll Lock");
                let before = self.hex_mode;
                ui.checkbox(&mut self.hex_mode, "Hex Input");
                if self.hex_mode != before {
                    self.config.set_bool(config::KEY_HEX_MODE, self.hex_mode);
                }
            });
            ui.separator();

            // Log rows, virtualized. shortcut: search tints whole lines and jumps
            // to them instead of selecting text inside a widget (egui has no
            // text-selection highlighter for a rendered list).
            let row_height = ui.text_style_height(&egui::TextStyle::Monospace);
            let pitch = row_height + ui.spacing().item_spacing.y;
            let mut scroll = egui::ScrollArea::vertical()
                .id_salt("log")
                .stick_to_bottom(!self.scroll_locked);
            if let Some(line) = self.pending_jump.take() {
                scroll = scroll.vertical_scroll_offset(line as f32 * pitch);
            }
            let lines = &self.lines;
            let highlight = self.search_highlight && !self.search_term.is_empty();
            // Scroll Lock tints the log area light yellow, like Java.
            let mut log_frame = egui::Frame::NONE;
            if self.scroll_locked {
                log_frame = log_frame.fill(egui::Color32::from_rgb(255, 255, 200));
            }
            log_frame.show(ui, |ui| {
                scroll.show_rows(ui, row_height, lines.len(), |ui, range| {
                    for i in range {
                        let mut text = egui::RichText::new(&lines[i]).monospace();
                        if highlight && self.search_matches.contains(&i) {
                            text = text.color(egui::Color32::YELLOW);
                        }
                        ui.label(text);
                    }
                });
            });
        });
    }

    fn show_error_window(&mut self, ctx: &egui::Context) {
        let Some(message) = self.error.clone() else {
            return;
        };
        let mut open = true;
        egui::Window::new("Error")
            .collapsible(false)
            .resizable(false)
            .default_width(360.0)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.label(&message);
                if ui.button("OK").clicked() {
                    self.error = None;
                }
            });
        if !open {
            self.error = None;
        }
    }

    fn show_settings_window(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }
        let mut open = true;
        egui::Window::new("Settings")
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                egui::Grid::new("settings_grid")
                    .num_columns(2)
                    .show(ui, |ui| {
                        ui.label("Baud Rate:");
                        egui::ComboBox::from_id_salt("baud_combo")
                            .selected_text(BAUD_OPTIONS[self.settings.baud])
                            .show_ui(ui, |ui| {
                                for (i, baud) in BAUD_OPTIONS.iter().enumerate() {
                                    ui.selectable_value(&mut self.settings.baud, i, *baud);
                                }
                            });
                        ui.end_row();

                        ui.label("Data Bits:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.settings.data_bits)
                                .desired_width(60.0),
                        );
                        ui.end_row();

                        ui.label("Stop Bits:");
                        ui.add(
                            egui::TextEdit::singleline(&mut self.settings.stop_bits)
                                .desired_width(60.0),
                        );
                        ui.end_row();

                        ui.label("Parity:");
                        egui::ComboBox::from_id_salt("parity_combo")
                            .selected_text(PARITY_OPTIONS[self.settings.parity])
                            .show_ui(ui, |ui| {
                                for (i, parity) in PARITY_OPTIONS.iter().enumerate() {
                                    ui.selectable_value(&mut self.settings.parity, i, *parity);
                                }
                            });
                        ui.end_row();

                        ui.label("Display Mode:");
                        egui::ComboBox::from_id_salt("display_mode_combo")
                            .selected_text(DISPLAY_MODE_OPTIONS[self.settings.display_mode])
                            .show_ui(ui, |ui| {
                                for (i, mode) in DISPLAY_MODE_OPTIONS.iter().enumerate() {
                                    ui.selectable_value(&mut self.settings.display_mode, i, *mode);
                                }
                            });
                        ui.end_row();

                        ui.label("Line Ending:");
                        egui::ComboBox::from_id_salt("line_ending_combo")
                            .selected_text(LINE_ENDING_OPTIONS[self.settings.line_ending])
                            .show_ui(ui, |ui| {
                                for (i, ending) in LINE_ENDING_OPTIONS.iter().enumerate() {
                                    ui.selectable_value(&mut self.settings.line_ending, i, *ending);
                                }
                            });
                        ui.end_row();

                        ui.label("Auto-Log:");
                        ui.checkbox(&mut self.settings.auto_log, "Enable Auto-Log");
                        ui.end_row();

                        ui.label("Log File:");
                        ui.add_enabled(
                            self.settings.auto_log,
                            egui::TextEdit::singleline(&mut self.settings.log_path)
                                .desired_width(160.0),
                        );
                        ui.end_row();
                    });
                ui.horizontal(|ui| {
                    if ui.button("OK").clicked() {
                        self.apply_settings(ctx);
                    }
                    if ui.button("Cancel").clicked() {
                        self.settings_open = false;
                    }
                });
            });
        if !open {
            self.settings_open = false;
        }
    }

    fn show_search_window(&mut self, ctx: &egui::Context) {
        if !self.search_open {
            return;
        }
        let mut open = true;
        let search_id = egui::Id::unique("search_term");
        egui::Window::new("Search")
            .collapsible(false)
            .resizable(false)
            .open(&mut open)
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    ui.label("Search:");
                    ui.add(
                        egui::TextEdit::singleline(&mut self.search_term)
                            .id(search_id)
                            .desired_width(200.0),
                    );
                });
                if ui.ctx().memory(|m| m.has_focus(search_id))
                    && ui.input(|i| i.key_pressed(egui::Key::Enter))
                {
                    self.run_search(true);
                }
                ui.horizontal(|ui| {
                    if ui.button("← Previous").clicked() {
                        self.search_previous();
                    }
                    if ui.button("Next (→)").clicked() {
                        self.run_search(false);
                    }
                    ui.checkbox(&mut self.search_highlight, "Highlight All");
                });
                ui.label(&self.search_result);
            });
        if !open {
            self.search_open = false;
        }
    }
}

pub fn run() -> eframe::Result {
    let config = Config::load();
    let width = config.get_int(config::KEY_WINDOW_WIDTH, 800).max(200) as f32;
    let height = config.get_int(config::KEY_WINDOW_HEIGHT, 600).max(150) as f32;
    let x = config.get_int(config::KEY_WINDOW_X, -1);
    let y = config.get_int(config::KEY_WINDOW_Y, -1);

    let mut viewport = egui::ViewportBuilder::default().with_inner_size([width, height]);
    if x >= 0 && y >= 0 {
        viewport = viewport.with_position([x as f32, y as f32]);
    }
    let options = eframe::NativeOptions {
        viewport,
        ..Default::default()
    };
    eframe::run_native(
        TITLE,
        options,
        Box::new(move |_cc| Ok(Box::new(SerialGuiApp::new(config)))),
    )
}