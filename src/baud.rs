use serialport::SerialPort;
use std::io::{Read, Write};
use std::time::Duration;

/// Same order as Java's BaudRateNegotiator: tried in this sequence.
pub const COMMON_BAUD_RATES: [u32; 10] = [
    9600, 115200, 19200, 38400, 57600, 14400, 28800, 4800, 2400, 1200,
];

const NEGOTIATE_COMMAND: &[u8] = b"AT\r\n";
const TIMEOUT: Duration = Duration::from_millis(500);

/// Tries each common baud rate: sends "AT\r\n", waits up to 500ms for a
/// response. Returns the first baud rate that produced any bytes, or -1 if
/// none did (Java's contract). The port must already be open with the
/// desired data bits / stop bits / parity.
pub fn negotiate(port: &mut Box<dyn SerialPort>) -> i64 {
    if port.set_timeout(TIMEOUT).is_err() {
        return -1;
    }
    for baud in COMMON_BAUD_RATES {
        if port.set_baud_rate(baud).is_err() {
            continue;
        }
        if port.write_all(NEGOTIATE_COMMAND).is_err() {
            continue;
        }
        let mut buf = vec![0u8; 1024];
        // Java sleeps 500ms then checks the input buffer; the read timeout
        // gives the same wait without blocking longer than needed.
        if let Ok(n) = port.read(&mut buf) {
            if n > 0 {
                return baud as i64;
            }
        }
    }
    -1
}