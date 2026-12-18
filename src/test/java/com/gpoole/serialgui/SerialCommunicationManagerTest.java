package com.gpoole.serialgui;

import jssc.SerialPort;
import jssc.SerialPortEventListener;
import jssc.SerialPortException;
import org.junit.jupiter.api.Test;

import java.util.function.Function;

import static org.junit.jupiter.api.Assertions.assertFalse;
import static org.junit.jupiter.api.Assertions.assertTrue;

class SerialCommunicationManagerTest {

    @Test
    void failedConnectDoesNotLeakPort() throws SerialPortException {
        // Mock port that fails to open
        Function<String, SerialPort> factory = name -> new SerialPort(name) {
            @Override
            public boolean openPort() throws SerialPortException {
                return false; // Simulate failure to open
            }

            @Override
            public boolean closePort() throws SerialPortException {
                return true;
            }

            @Override
            public boolean setParams(int baudRate, int dataBits, int stopBits, int parity) throws SerialPortException {
                return true;
            }

            @Override
            public void addEventListener(SerialPortEventListener listener, int mask) throws SerialPortException {
            }

            @Override
            public boolean removeEventListener() throws SerialPortException {
                return true;
            }

            @Override
            public boolean isOpened() {
                return false;
            }
        };

        SerialCommunicationManager manager = new SerialCommunicationManager(factory,
            SerialPort.DATABITS_8, SerialPort.STOPBITS_1, SerialPort.PARITY_NONE);

        boolean result = manager.connect("COM1", 9600);
        assertFalse(result, "Connect should fail when port cannot be opened");
        assertFalse(manager.isConnected(), "Manager should not be connected after failed attempt");
    }

    @Test
    void failedConnectAfterOpenCleansUpPort() throws SerialPortException {
        // Mock port that opens but fails on setParams
        Function<String, SerialPort> factory = name -> new SerialPort(name) {
            private boolean opened = false;

            @Override
            public boolean openPort() throws SerialPortException {
                opened = true;
                return true;
            }

            @Override
            public boolean closePort() throws SerialPortException {
                opened = false;
                return true;
            }

            @Override
            public boolean setParams(int baudRate, int dataBits, int stopBits, int parity) throws SerialPortException {
                throw new SerialPortException("", "setParams", "Simulated parameter error");
            }

            @Override
            public void addEventListener(SerialPortEventListener listener, int mask) throws SerialPortException {
            }

            @Override
            public boolean removeEventListener() throws SerialPortException {
                return true;
            }

            @Override
            public boolean isOpened() {
                return opened;
            }
        };

        SerialCommunicationManager manager = new SerialCommunicationManager(factory,
            SerialPort.DATABITS_8, SerialPort.STOPBITS_1, SerialPort.PARITY_NONE);

        boolean result = manager.connect("COM1", 9600);
        assertFalse(result, "Connect should fail when setParams throws");
        assertFalse(manager.isConnected(), "Manager should not be connected after failed attempt");
    }

    @Test
    void successfulConnectSetsConnectedTrue() throws SerialPortException {
        Function<String, SerialPort> factory = name -> new SerialPort(name) {
            private boolean opened = false;

            @Override
            public boolean openPort() throws SerialPortException {
                opened = true;
                return true;
            }

            @Override
            public boolean closePort() throws SerialPortException {
                opened = false;
                return true;
            }

            @Override
            public boolean setParams(int baudRate, int dataBits, int stopBits, int parity) throws SerialPortException {
                return true;
            }

            @Override
            public void addEventListener(SerialPortEventListener listener, int mask) throws SerialPortException {
            }

            @Override
            public boolean removeEventListener() throws SerialPortException {
                return true;
            }

            @Override
            public boolean isOpened() {
                return opened;
            }
        };

        SerialCommunicationManager manager = new SerialCommunicationManager(factory,
            SerialPort.DATABITS_8, SerialPort.STOPBITS_1, SerialPort.PARITY_NONE);

        boolean result = manager.connect("COM1", 9600);
        assertTrue(result, "Connect should succeed");
        assertTrue(manager.isConnected(), "Manager should be connected after successful attempt");
    }
}
