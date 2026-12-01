//! A bounded log of tool output, stored as lines so only visible rows are drawn.

use std::collections::VecDeque;

const MAX_LINES: usize = 20_000;
const MAX_LINE: usize = 1_000;

#[derive(Default)]
pub struct Output {
    pub lines: VecDeque<String>,
    /// The last line has not ended yet.
    open: bool,
}

impl Output {
    pub fn push(&mut self, text: &str) {
        for piece in text.split_inclusive('\n') {
            let body = piece.trim_end_matches('\n');
            if !self.open {
                self.lines.push_back(String::new());
            }
            for c in body.chars() {
                // `len` is in bytes, which is a good enough limit here.
                if self.lines.back().is_some_and(|l| l.len() >= MAX_LINE) {
                    self.lines.push_back(String::new());
                }
                if let Some(line) = self.lines.back_mut() {
                    line.push(c);
                }
            }
            self.open = !piece.ends_with('\n');
        }
        while self.lines.len() > MAX_LINES {
            self.lines.pop_front();
        }
    }

    pub fn clear(&mut self) {
        *self = Self::default();
    }

    pub fn text(&self) -> String {
        self.lines.iter().map(String::as_str).collect::<Vec<_>>().join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn joins_chunks_and_stays_bounded() {
        let mut o = Output::default();
        o.push("ab");
        o.push("c\n\nd\n");
        assert_eq!(o.text(), "abc\n\nd");
        o.push(&"x\n".repeat(MAX_LINES + 5));
        assert_eq!(o.lines.len(), MAX_LINES);
    }
}
