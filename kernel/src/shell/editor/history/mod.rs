use super::line::Line;

const HISTORY: usize = 8;

/// The last [`HISTORY`] lines run in a Terminal, kept as a ring, and the position Up and Down have reached in them.
pub struct History {
    lines: [Line; HISTORY],
    newest: usize,
    count: usize,
    /// How many lines back the recalled one is; 0 for the draft.
    back: usize,
    draft: Line,
}

impl History {
    /// An empty history with nothing recalled; `const` so it can live in a `static`.
    pub const fn new() -> Self {
        Self {
            lines: [Line::EMPTY; HISTORY],
            newest: 0,
            count: 0,
            back: 0,
            draft: Line::EMPTY,
        }
    }

    /// Adds a line just run, unless it is empty or the same as the newest; the oldest
    /// goes once [`HISTORY`] are kept. Up starts from the newest again.
    pub fn push(&mut self, line: &str) {
        self.back = 0;
        if line.trim().is_empty() || (self.count > 0 && self.lines[self.newest].as_str() == line) {
            return;
        }
        self.newest = (self.newest + 1) % HISTORY;
        self.lines[self.newest].set(line);
        self.count = (self.count + 1).min(HISTORY);
    }

    /// Up: the line before the one recalled, or `None` at the oldest. The first Up keeps
    /// `current` as the draft.
    pub fn older(&mut self, current: &str) -> Option<&str> {
        if self.back == self.count {
            return None;
        }
        if self.back == 0 {
            self.draft.set(current);
        }
        self.back += 1;
        Some(self.recalled())
    }

    /// Down: the line after the one recalled, the draft past the newest, or `None`
    /// on the draft.
    pub fn newer(&mut self) -> Option<&str> {
        self.back = self.back.checked_sub(1)?;
        Some(self.recalled())
    }

    fn recalled(&self) -> &str {
        match self.back {
            0 => self.draft.as_str(),
            back => self.lines[(self.newest + HISTORY + 1 - back) % HISTORY].as_str(),
        }
    }
}

#[cfg(test)]
mod tests;
