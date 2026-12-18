package com.gpoole.serialgui;

import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.assertTrue;

class MessageFormatterTest {

    @Test
    void formatAsciiIncludesTimestampAndDirection() {
        MessageFormatter formatter = new MessageFormatter(MessageFormatter.DisplayMode.ASCII);
        String result = formatter.format("hello", false);
        assertTrue(result.contains("TX: hello"));
        assertTrue(result.startsWith("["));
    }

    @Test
    void formatHexConvertsToHex() {
        MessageFormatter formatter = new MessageFormatter(MessageFormatter.DisplayMode.HEX);
        String result = formatter.format("AB", true);
        assertTrue(result.contains("RX"));
        assertTrue(result.contains("41 42"));
    }

    @Test
    void formatHexWithRawBytesHandlesHighBytes() {
        // Test that bytes >= 0x80 are correctly displayed in HEX mode
        MessageFormatter formatter = new MessageFormatter(MessageFormatter.DisplayMode.HEX);
        byte[] rawBytes = new byte[] {(byte) 0x80, (byte) 0xFF, (byte) 0xAB, (byte) 0xCD};
        // The decoded string will be garbage, but we pass raw bytes for HEX display
        String result = formatter.format(new String(rawBytes), true, rawBytes);
        assertTrue(result.contains("RX"));
        assertTrue(result.contains("80 FF AB CD"));
    }

    @Test
    void formatHexAndAsciiShowsBoth() {
        MessageFormatter formatter = new MessageFormatter(MessageFormatter.DisplayMode.HEX_AND_ASCII);
        String result = formatter.format("AB", false);
        assertTrue(result.contains("41 42"));
        assertTrue(result.contains("(AB)"));
    }

    @Test
    void formatHexAndAsciiWithRawBytesShowsBoth() {
        MessageFormatter formatter = new MessageFormatter(MessageFormatter.DisplayMode.HEX_AND_ASCII);
        byte[] rawBytes = new byte[] {(byte) 0x80, (byte) 0xFF};
        String result = formatter.format(new String(rawBytes), false, rawBytes);
        assertTrue(result.contains("80 FF"));
        assertTrue(result.contains("("));
    }

    @Test
    void formatHandlesNull() {
        MessageFormatter formatter = new MessageFormatter(MessageFormatter.DisplayMode.ASCII);
        String result = formatter.format(null, true);
        assertTrue(result.contains("RX"));
    }

    @Test
    void formatEmptyString() {
        MessageFormatter formatter = new MessageFormatter(MessageFormatter.DisplayMode.HEX);
        String result = formatter.format("", false);
        assertTrue(result.contains("TX"));
    }
}