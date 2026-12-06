# Serial_Talker_Logger

A modern serial communication tool built in Rust with an egui-based GUI. This application provides a clean, efficient interface for serial device communication, with real-time data logging and visualization, CSV/JSON export, command history, hex mode, and auto-logging with file rotation. It is an ideal choice for developers and engineers working with serial devices.

## Features
- **Modern Rust Implementation:** Built with Rust (edition 2024), GUI rendered with egui/eframe
- **Efficient Serial Communication:** Cross-platform serial device communication via the serialport crate, with no system library dependencies
- **Real-Time Port Detection:** Automatic detection and updating of available serial ports
- **Data Logging:** Save communication logs to files, export as CSV or JSON, and automatic logging to a file with size-based rotation
- **Configurable Settings:** Easy configuration of serial parameters:
  - Baud Rate
  - Data Bits
  - Stop Bits
  - Parity
  - Display Mode (ASCII, HEX, HEX and ASCII)
  - Line Ending (None, CR, LF, CRLF)
- **Command History:** Walk previous commands with the Up/Down arrow keys
- **Hex Input Mode:** Send raw bytes as space-separated hex pairs
- **Auto-Baud Rate Negotiation:** Probes common baud rates with an AT handshake
- **Log Search:** Find terms in the log with match highlighting and jump-to-match
- **Scroll Lock:** Freeze the log view while incoming data is buffered
- **Persistent Configuration:** Settings are saved to `~/.serialtalker/config.properties` and reloaded on startup

## Requirements
- Rust 1.85 or higher (edition 2024; developed with cargo 1.100)
- No system library dependencies — the serialport crate is built without libudev

## Getting Started

1. **Clone the Repository:**
   ```bash
   git clone https://github.com/geoffop/Serial_Talker_Logger.git
   cd Serial_Talker_Logger
   ```

2. **Build the Project:**
   ```bash
   cargo build --release
   ```

3. **Run the Application:**
   ```bash
   ./target/release/serialtalkerlogger
   ```

## Usage

1. Launch the application
2. Select your serial port from the dropdown list
3. Click "Connect" to establish communication
4. Type a message and press Ctrl+Enter (or click "Send") to transmit
5. Use the File menu to save the log as text or export it as CSV/JSON
6. Access Settings through the menu to configure serial parameters

## Configuration

Settings are stored as `key=value` pairs in `~/.serialtalker/config.properties` — the same file and keys used by the Java version, so existing configurations carry over as-is.

## Testing Without Hardware

You can test the app with a virtual serial pair created by [socat](https://www.dest-unreach.org/socat/):

```bash
socat -d -d pty,raw,echo=0 pty,raw,echo=0
```

Connect the application to one end, then write to the other (e.g. `echo hello > /dev/pts/N`). On Linux, port enumeration uses `/sys/class/tty`, which covers USB serial adapters (`ttyUSB*`/`ttyACM*`).

## Known Limitations

- Parity is limited to None, Odd, and Even; Mark and Space can be selected and are stored in the configuration, but behave as None (the serialport crate does not support them yet).

## Development

The project uses Cargo for dependency management and building. Key dependencies:

- eframe/egui: GUI framework
- serialport: Serial port communication
- rfd: Native file dialogs
- chrono: Timestamps

To modify the project:

1. Make your changes in the `src` directory
2. Run tests: `cargo test`
3. Build: `cargo build --release`

## License

This project is licensed under the MIT License - see the [LICENSE](LICENSE) file for details.

## Contributing

1. Fork the repository
2. Create your feature branch
3. Commit your changes
4. Push to the branch
5. Create a new Pull Request