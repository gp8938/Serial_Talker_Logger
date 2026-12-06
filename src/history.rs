/// Command history for the message input, ported 1:1 from Java's CommandHistory:
/// max 50 entries, blank commands skipped, consecutive duplicates at the end
/// rejected, up/down navigation with index -1 meaning "fresh input".
pub struct CommandHistory {
    entries: Vec<String>,
    index: isize,
}

const MAX_HISTORY: usize = 50;

impl CommandHistory {
    pub fn new() -> Self {
        Self {
            entries: Vec::new(),
            index: -1,
        }
    }

    pub fn add(&mut self, command: &str) {
        if command.trim().is_empty() {
            return;
        }
        if self.entries.last().map(|e| e == command).unwrap_or(false) {
            return;
        }
        self.entries.push(command.to_string());
        if self.entries.len() > MAX_HISTORY {
            self.entries.remove(0);
        }
        self.index = -1;
    }

    pub fn previous(&mut self) -> &str {
        if self.entries.is_empty() {
            return "";
        }
        if self.index < 0 {
            self.index = self.entries.len() as isize - 1;
        } else if self.index > 0 {
            self.index -= 1;
        }
        self.entries.get(self.index as usize).map(String::as_str).unwrap_or("")
    }

    pub fn next(&mut self) -> &str {
        if self.entries.is_empty() {
            return "";
        }
        if self.index >= 0 && (self.index as usize) + 1 < self.entries.len() {
            self.index += 1;
            self.entries[self.index as usize].as_str()
        } else if self.index == self.entries.len() as isize - 1 {
            self.index = -1;
            ""
        } else {
            ""
        }
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.entries.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn navigation_walks_back_then_forward() {
        let mut h = CommandHistory::new();
        assert_eq!(h.previous(), "");
        h.add("one");
        h.add("two");
        h.add("three");
        assert_eq!(h.previous(), "three");
        assert_eq!(h.previous(), "two");
        assert_eq!(h.previous(), "one");
        assert_eq!(h.previous(), "one"); // stuck at beginning, like Java
        assert_eq!(h.next(), "two");
        assert_eq!(h.next(), "three");
        assert_eq!(h.next(), ""); // past the end resets to fresh
        assert_eq!(h.next(), "");
        assert_eq!(h.previous(), "three"); // navigation works again
    }

    #[test]
    fn add_resets_navigation() {
        let mut h = CommandHistory::new();
        h.add("one");
        h.add("two");
        assert_eq!(h.previous(), "two");
        h.add("three"); // reset index
        assert_eq!(h.previous(), "three");
    }

    #[test]
    fn skips_blank_and_consecutive_duplicates() {
        let mut h = CommandHistory::new();
        h.add("");
        h.add("   ");
        assert_eq!(h.len(), 0);
        h.add("cmd");
        h.add("cmd"); // duplicate at end rejected
        h.add("other");
        h.add("cmd"); // not consecutive anymore, allowed
        assert_eq!(h.len(), 3);
    }

    #[test]
    fn caps_at_fifty() {
        let mut h = CommandHistory::new();
        for i in 0..60 {
            h.add(&format!("cmd{i}"));
        }
        assert_eq!(h.len(), 50);
        // Oldest kept is cmd10 (cmd0..cmd9 evicted from the front).
        for _ in 0..50 {
            h.previous();
        }
        assert_eq!(h.previous(), "cmd10");
    }
}