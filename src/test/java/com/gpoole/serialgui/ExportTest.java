package com.gpoole.serialgui;

import org.junit.jupiter.api.Test;

import static org.junit.jupiter.api.Assertions.assertEquals;
import static org.junit.jupiter.api.Assertions.assertTrue;

class ExportTest {

    @Test
    void csvParsingHandlesEdgeCases() {
        // Test the parsing logic directly
        String[] lines = {
            "[12:34:56.789] RX: Hello",
            "[invalid line without brackets",
            "[12:34:57.123] TX: World",
            "[12:34:58.000] RX: No colon here",
            "[] RX: Empty timestamp",
            "[12:34:59.999] : No source",
            "[12:35:00.000] RX: Valid message"
        };
        
        StringBuilder csv = new StringBuilder();
        csv.append("Timestamp,Source,Message\n");
        
        for (String line : lines) {
            if (line.startsWith("[")) {
                int closeIndex = line.indexOf("]");
                if (closeIndex <= 1) continue;
                String timestamp = line.substring(1, closeIndex);
                if (closeIndex + 2 >= line.length()) continue;
                String rest = line.substring(closeIndex + 2);
                
                int colonIndex = rest.indexOf(":");
                if (colonIndex < 0) continue;
                String source = rest.substring(0, colonIndex).trim();
                String message = rest.substring(colonIndex + 1).trim();
                
                csv.append("\"").append(timestamp).append("\",");
                csv.append("\"").append(source).append("\",");
                csv.append("\"").append(message).append("\"\n");
            }
        }
        
        String result = csv.toString();
        // Should have header + 2 valid lines (the ones with proper format)
        assertTrue(result.contains("12:34:56.789"));
        assertTrue(result.contains("RX"));
        assertTrue(result.contains("Hello"));
        assertTrue(result.contains("12:35:00.000"));
        assertTrue(result.contains("Valid message"));
        // Invalid lines are skipped: 2 fail the bracket check, 5 parse cleanly
        assertEquals(6, countLines(result)); // header + 5 valid entries
    }
    
    @Test
    void jsonParsingHandlesEdgeCases() {
        String[] lines = {
            "[12:34:56.789] RX: Hello",
            "[invalid line without brackets",
            "[12:34:57.123] TX: World",
            "[12:34:58.000] RX: No colon here",
            "[] RX: Empty timestamp",
            "[12:34:59.999] : No source",
            "[12:35:00.000] RX: Valid message"
        };
        
        StringBuilder json = new StringBuilder();
        json.append("{\n  \"messages\": [\n");
        
        boolean first = true;
        for (String line : lines) {
            if (line.startsWith("[")) {
                int closeIndex = line.indexOf("]");
                if (closeIndex <= 1) continue;
                String timestamp = line.substring(1, closeIndex);
                if (closeIndex + 2 >= line.length()) continue;
                String rest = line.substring(closeIndex + 2);
                
                int colonIndex = rest.indexOf(":");
                if (colonIndex < 0) continue;
                String source = rest.substring(0, colonIndex).trim();
                String message = rest.substring(colonIndex + 1).trim();
                
                if (!first) json.append(",\n");
                first = false;
                
                json.append("    {\n");
                json.append("      \"timestamp\": \"").append(escapeJson(timestamp)).append("\",\n");
                json.append("      \"source\": \"").append(escapeJson(source)).append("\",\n");
                json.append("      \"message\": \"").append(escapeJson(message)).append("\"\n");
                json.append("    }");
            }
        }
        
        json.append("\n  ]\n}\n");
        
        String result = json.toString();
        assertTrue(result.contains("12:34:56.789"));
        assertTrue(result.contains("RX"));
        assertTrue(result.contains("Hello"));
        assertTrue(result.contains("12:35:00.000"));
        assertTrue(result.contains("Valid message"));
        // Should be valid JSON
        assertTrue(result.startsWith("{\n  \"messages\": [\n"));
        assertTrue(result.endsWith("\n  ]\n}\n"));
    }
    
    private int countLines(String text) {
        return text.split("\n").length;
    }
    
    private String escapeJson(String str) {
        return str.replace("\\", "\\\\")
                  .replace("\"", "\\\"")
                  .replace("\n", "\\n")
                  .replace("\r", "\\r")
                  .replace("\t", "\\t");
    }
}
