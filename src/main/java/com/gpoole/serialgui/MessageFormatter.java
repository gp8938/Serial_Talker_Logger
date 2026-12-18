package com.gpoole.serialgui;

import java.time.LocalTime;
import java.time.format.DateTimeFormatter;

/**
 * Handles formatting of serial messages with timestamps and display mode conversion.
 * 
 * Features:
 * - Adds [HH:mm:ss.SSS] timestamp to each message
 * - Supports three display modes: ASCII (plain text), HEX (hex codes), HEX_AND_ASCII (both)
 * - Prefixes with TX (transmitted) or RX (received) indicator
 * 
 * Example output: "[12:34:56.789] RX: Hello World"
 */
public class MessageFormatter {
    private static final DateTimeFormatter TIME_FORMAT = DateTimeFormatter.ofPattern("HH:mm:ss.SSS");
    private DisplayMode displayMode;

    /**
     * Enumeration of supported message display modes.
     */
    public enum DisplayMode {
        /** Display as plain ASCII text. */
        ASCII,
        /** Display as hexadecimal values. */
        HEX,
        /** Display both ASCII and hexadecimal representations. */
        HEX_AND_ASCII
    }

    /**
     * Creates a new MessageFormatter with the specified display mode.
     *
     * @param displayMode The initial display mode
     */
    public MessageFormatter(DisplayMode displayMode) {
        this.displayMode = displayMode;
    }

    /**
     * Formats a message with timestamp and converts to appropriate display format.
     *
     * @param message The message to format
     * @param isReceived true if message was received, false if sent
     * @return Formatted message with timestamp and display mode conversion
     */
    public String format(String message, boolean isReceived) {
        return format(message, isReceived, null);
    }

    /**
     * Formats a message with timestamp and converts to appropriate display format.
     * For HEX mode, the rawBytes parameter should be provided to avoid character encoding issues.
     *
     * @param message The decoded message string
     * @param isReceived true if message was received, false if sent
     * @param rawBytes The original raw bytes (required for accurate HEX display of bytes >= 0x80)
     * @return Formatted message with timestamp and display mode conversion
     */
    public String format(String message, boolean isReceived, byte[] rawBytes) {
        String timestamp = "[" + LocalTime.now().format(TIME_FORMAT) + "]";
        String direction = isReceived ? "RX" : "TX";
        String formattedMessage = convertToDisplayMode(message, rawBytes);
        return timestamp + " " + direction + ": " + formattedMessage;
    }

    /**
     * Converts message to the current display mode.
     *
     * @param message The message to convert
     * @param rawBytes The original raw bytes (used for HEX modes)
     * @return Message in current display mode
     */
    private String convertToDisplayMode(String message, byte[] rawBytes) {
        return switch (displayMode) {
            case ASCII -> message;
            case HEX -> {
                String hex = bytesToHex(rawBytes);
                // Fallback to stringToHex if rawBytes not provided
                yield hex.isEmpty() && message != null ? stringToHex(message) : hex;
            }
            case HEX_AND_ASCII -> {
                String hex = bytesToHex(rawBytes);
                String hexPart = hex.isEmpty() && message != null ? stringToHex(message) : hex;
                yield hexPart + " (" + message + ")";
            }
        };
    }

    /**
     * Converts raw bytes to their hexadecimal representation.
     *
     * @param bytes The bytes to convert
     * @return Hexadecimal representation
     */
    private String bytesToHex(byte[] bytes) {
        if (bytes == null || bytes.length == 0) {
            return "";
        }
        StringBuilder hex = new StringBuilder();
        for (byte b : bytes) {
            hex.append(String.format("%02X ", b & 0xFF));
        }
        return hex.toString().trim();
    }

    /**
     * @deprecated Use bytesToHex(byte[]) instead. This method incorrectly converts
     * characters to hex, corrupting bytes >= 0x80 due to UTF-16 encoding.
     */
    @Deprecated
    private String stringToHex(String input) {
        if (input == null || input.isEmpty()) {
            return "";
        }
        StringBuilder hex = new StringBuilder();
        for (char c : input.toCharArray()) {
            hex.append(String.format("%02X ", (int) c));
        }
        return hex.toString().trim();
    }

    /**
     * Changes the display mode.
     *
     * @param mode The new display mode
     */
    public void setDisplayMode(DisplayMode mode) {
        this.displayMode = mode;
    }

    /**
     * Gets the current display mode.
     *
     * @return Current display mode
     */
    public DisplayMode getDisplayMode() {
        return displayMode;
    }
}
