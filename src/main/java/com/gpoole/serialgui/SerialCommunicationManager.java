package com.gpoole.serialgui;

import jssc.SerialPort;
import jssc.SerialPortEvent;
import jssc.SerialPortEventListener;
import jssc.SerialPortException;
import org.slf4j.Logger;
import org.slf4j.LoggerFactory;
import java.util.function.BiConsumer;
import java.util.function.Consumer;
import java.util.function.Function;

/**
 * Manages serial port communication independently from the GUI.
 * Handles connection, disconnection, data sending/receiving, and event notifications.
 */
public class SerialCommunicationManager {
    private static final Logger logger = LoggerFactory.getLogger(SerialCommunicationManager.class);
    private final Function<String, SerialPort> serialPortFactory;
    private final int defaultDataBits;
    private final int defaultStopBits;
    private final int defaultParity;
    
    private SerialPort activePort;
    private SerialPortEventListener portListener;
    private boolean connected = false;
    private long bytesSent = 0;
    private long bytesReceived = 0;
    private long connectionStartTime = 0;
    private String lineEnding = "";

    private Consumer<String> onDataReceived;
    private BiConsumer<String, byte[]> onDataReceivedWithBytes;
    private Consumer<String> onError;
    private Consumer<String> onConnected;
    private Consumer<String> onDisconnected;

    /**
     * Creates a new SerialCommunicationManager.
     */
    public SerialCommunicationManager(Function<String, SerialPort> serialPortFactory,
                                     int defaultDataBits,
                                     int defaultStopBits,
                                     int defaultParity) {
        this.serialPortFactory = serialPortFactory;
        this.defaultDataBits = defaultDataBits;
        this.defaultStopBits = defaultStopBits;
        this.defaultParity = defaultParity;
        this.onDataReceived = str -> {};
        this.onDataReceivedWithBytes = (str, bytes) -> {};
        this.onError = str -> {};
        this.onConnected = str -> {};
        this.onDisconnected = str -> {};
    }

    /**
     * Connects to a serial port using the default serial parameters.
     *
     * @param portName The name of the port (e.g., "COM1")
     * @param baudRate The baud rate
     * @return True if connection was successful
     */
    public boolean connect(String portName, int baudRate) {
        return connect(portName, baudRate, defaultDataBits, defaultStopBits, defaultParity);
    }

    /**
     * Sets the callback for when data is received.
     */
    public SerialCommunicationManager onDataReceived(Consumer<String> callback) {
        this.onDataReceived = callback;
        return this;
    }

    /**
     * Sets the callback for when data is received with raw bytes.
     * This is preferred for HEX display mode to avoid character encoding issues.
     */
    public SerialCommunicationManager onDataReceived(BiConsumer<String, byte[]> callback) {
        this.onDataReceivedWithBytes = callback;
        return this;
    }

    /**
     * Sets the callback for when an error occurs.
     */
    public SerialCommunicationManager onError(Consumer<String> callback) {
        this.onError = callback;
        return this;
    }

    /**
     * Sets the callback for when successfully connected.
     */
    public SerialCommunicationManager onConnected(Consumer<String> callback) {
        this.onConnected = callback;
        return this;
    }

    /**
     * Sets the callback for when disconnected.
     */
    public SerialCommunicationManager onDisconnected(Consumer<String> callback) {
        this.onDisconnected = callback;
        return this;
    }

    /**
     * Sets the line ending to append to sent messages.
     */
    public void setLineEnding(String ending) {
        this.lineEnding = ending;
    }

    /**
     * Connects to a serial port with specified parameters.
     *
     * @param portName The name of the port (e.g., "COM1")
     * @param baudRate The baud rate
     * @param dataBits Number of data bits
     * @param stopBits Number of stop bits
     * @param parity Parity setting
     * @return True if connection was successful
     */
    public boolean connect(String portName, int baudRate, int dataBits, int stopBits, int parity) {
        SerialPort port = null;
        try {
            logger.info("Opening serial port: {} at {} baud", portName, baudRate);
            port = serialPortFactory.apply(portName);
            if (!port.openPort()) {
                logger.error("Failed to open port: {}", portName);
                onError.accept("Failed to open port: " + portName);
                return false;
            }
            port.setParams(baudRate, dataBits, stopBits, parity);

            setupEventListener();
            port.addEventListener(portListener, SerialPort.MASK_RXCHAR);

            bytesSent = 0;
            bytesReceived = 0;
            connectionStartTime = System.currentTimeMillis();
            activePort = port;
            connected = true;

            logger.info("Successfully connected to port: {}", portName);
            onConnected.accept(portName);
            return true;
        } catch (SerialPortException ex) {
            logger.error("Error opening port: {}", ex.getMessage(), ex);
            onError.accept("Error opening port: " + ex.getMessage());
            // Clean up port on failure
            if (port != null) {
                try {
                    port.closePort();
                } catch (SerialPortException closeEx) {
                    logger.warn("Failed to close port after connection error: {}", closeEx.getMessage());
                }
            }
            return false;
        }
    }

    /**
     * Sets up the event listener for receiving data.
     */
    private void setupEventListener() {
        portListener = (SerialPortEvent event) -> {
            if (event.isRXCHAR() && event.getEventValue() > 0) {
                try {
                    byte[] receivedBytes = activePort.readBytes(event.getEventValue());
                    if (receivedBytes != null && receivedBytes.length > 0) {
                        String receivedData = new String(receivedBytes);
                        bytesReceived += receivedBytes.length;
                        onDataReceived.accept(receivedData);
                        onDataReceivedWithBytes.accept(receivedData, receivedBytes);
                    }
                } catch (SerialPortException ex) {
                    onError.accept("Error reading from port: " + ex.getMessage());
                }
            }
        };
    }

    /**
     * Disconnects from the serial port.
     */
    public void disconnect() {
        if (activePort != null) {
            try {
                logger.info("Closing serial port");
                if (portListener != null) {
                    activePort.removeEventListener();
                }
                activePort.closePort();
            } catch (SerialPortException ex) {
                logger.error("Error closing port: {}", ex.getMessage(), ex);
            } finally {
                activePort = null;
                portListener = null;
                connected = false;
            }
        }
        onDisconnected.accept("Disconnected");
    }

    /**
     * Sends a message through the serial port.
     *
     * @param message The message to send
     * @throws SerialPortException If not connected or write fails
     */
    public void sendMessage(String message) throws SerialPortException {
        if (!connected || activePort == null) {
            throw new SerialPortException("", "", "Not connected to any port");
        }
        String fullMessage = message + lineEnding;
        activePort.writeString(fullMessage);
        bytesSent += fullMessage.length();
    }

    /**
     * Sends raw bytes through the serial port.
     *
     * @param data The bytes to send
     * @throws SerialPortException If not connected or write fails
     */
    public void sendBytes(byte[] data) throws SerialPortException {
        if (!connected || activePort == null) {
            throw new SerialPortException("", "", "Not connected to any port");
        }
        activePort.writeBytes(data);
        bytesSent += data.length;
    }

    /**
     * Gets the number of bytes sent in current session.
     *
     * @return Bytes sent
     */
    public long getBytesSent() {
        return bytesSent;
    }

    /**
     * Gets the number of bytes received in current session.
     *
     * @return Bytes received
     */
    public long getBytesReceived() {
        return bytesReceived;
    }

    /**
     * Gets the connection uptime in seconds.
     *
     * @return Uptime in seconds, or 0 if not connected
     */
    public long getUptimeSeconds() {
        if (!connected || connectionStartTime == 0) {
            return 0;
        }
        return (System.currentTimeMillis() - connectionStartTime) / 1000;
    }

    /**
     * Checks if currently connected to a port.
     *
     * @return True if connected
     */
    public boolean isConnected() {
        return connected;
    }
}
