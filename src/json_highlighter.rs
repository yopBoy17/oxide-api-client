use std::ops::Range;

use iced::advanced::text::Highlighter;
use iced::advanced::text::highlighter::Format;
use iced::{Font, Theme};

use crate::style;

#[derive(Debug, Clone, PartialEq)]
pub struct Settings {
    pub json: bool,
    pub search: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Highlight {
    Key,
    String,
    Number,
    Literal,
    Null,
    Punctuation,
    Search,
}

pub struct JsonHighlighter {
    settings: Settings,
    current_line: usize,
}

impl Highlighter for JsonHighlighter {
    type Settings = Settings;
    type Highlight = Highlight;
    type Iterator<'a> = std::vec::IntoIter<(Range<usize>, Highlight)>;

    fn new(settings: &Self::Settings) -> Self {
        Self {
            settings: settings.clone(),
            current_line: 0,
        }
    }

    fn update(&mut self, settings: &Self::Settings) {
        self.settings.clone_from(settings);
        self.current_line = 0;
    }

    fn change_line(&mut self, line: usize) {
        self.current_line = line;
    }

    fn highlight_line(&mut self, line: &str) -> Self::Iterator<'_> {
        let mut highlights = if self.settings.json {
            json_tokens(line)
        } else {
            Vec::new()
        };

        if !self.settings.search.is_empty() {
            for range in search_ranges(line, &self.settings.search) {
                overlay(&mut highlights, range, Highlight::Search);
            }
        }

        highlights.sort_by_key(|(range, _)| range.start);
        self.current_line += 1;
        highlights.into_iter()
    }

    fn current_line(&self) -> usize {
        self.current_line
    }
}

pub fn format(highlight: &Highlight, _theme: &Theme) -> Format<Font> {
    let color = match highlight {
        Highlight::Key => style::CYAN,
        Highlight::String => style::GREEN,
        Highlight::Number => style::AMBER,
        Highlight::Literal => style::BLUE,
        Highlight::Null => style::RED,
        Highlight::Punctuation => style::TEXT_MUTED,
        Highlight::Search => iced::Color::from_rgb8(255, 222, 89),
    };

    Format {
        color: Some(color),
        font: Some(style::MONO),
    }
}

fn json_tokens(line: &str) -> Vec<(Range<usize>, Highlight)> {
    let bytes = line.as_bytes();
    let mut tokens = Vec::new();
    let mut index = 0;

    while index < bytes.len() {
        match bytes[index] {
            b'"' => {
                let start = index;
                index += 1;
                while index < bytes.len() {
                    match bytes[index] {
                        b'\\' => index = (index + 2).min(bytes.len()),
                        b'"' => {
                            index += 1;
                            break;
                        }
                        _ => index += 1,
                    }
                }
                let is_key = bytes[index..]
                    .iter()
                    .copied()
                    .find(|byte| !byte.is_ascii_whitespace())
                    == Some(b':');
                tokens.push((
                    start..index,
                    if is_key {
                        Highlight::Key
                    } else {
                        Highlight::String
                    },
                ));
            }
            b'-' | b'0'..=b'9' => {
                let start = index;
                index += 1;
                while index < bytes.len()
                    && matches!(bytes[index], b'0'..=b'9' | b'.' | b'e' | b'E' | b'+' | b'-')
                {
                    index += 1;
                }
                tokens.push((start..index, Highlight::Number));
            }
            b't' if bytes[index..].starts_with(b"true") => {
                tokens.push((index..index + 4, Highlight::Literal));
                index += 4;
            }
            b'f' if bytes[index..].starts_with(b"false") => {
                tokens.push((index..index + 5, Highlight::Literal));
                index += 5;
            }
            b'n' if bytes[index..].starts_with(b"null") => {
                tokens.push((index..index + 4, Highlight::Null));
                index += 4;
            }
            b'{' | b'}' | b'[' | b']' | b':' | b',' => {
                tokens.push((index..index + 1, Highlight::Punctuation));
                index += 1;
            }
            _ => index += 1,
        }
    }

    tokens
}

fn search_ranges(line: &str, query: &str) -> Vec<Range<usize>> {
    let mut haystack = String::new();
    let mut boundaries = vec![(0, 0)];
    for (original_start, character) in line.char_indices() {
        haystack.extend(character.to_lowercase());
        boundaries.push((haystack.len(), original_start + character.len_utf8()));
    }
    let needle = query.to_lowercase();
    if needle.is_empty() {
        return Vec::new();
    }

    let mut ranges = Vec::new();
    let mut offset = 0;
    while let Some(index) = haystack[offset..].find(&needle) {
        let folded_start = offset + index;
        let folded_end = folded_start + needle.len();
        let original_start = boundaries
            .iter()
            .find_map(|(folded, original)| (*folded == folded_start).then_some(*original));
        let original_end = boundaries
            .iter()
            .find_map(|(folded, original)| (*folded == folded_end).then_some(*original));
        if let (Some(start), Some(end)) = (original_start, original_end) {
            ranges.push(start..end);
        }
        offset = folded_end;
    }
    ranges
}

fn overlay(
    highlights: &mut Vec<(Range<usize>, Highlight)>,
    overlay_range: Range<usize>,
    overlay_highlight: Highlight,
) {
    let mut split = Vec::with_capacity(highlights.len() + 1);
    for (range, highlight) in highlights.drain(..) {
        if range.end <= overlay_range.start || range.start >= overlay_range.end {
            split.push((range, highlight));
            continue;
        }
        if range.start < overlay_range.start {
            split.push((range.start..overlay_range.start, highlight));
        }
        if range.end > overlay_range.end {
            split.push((overlay_range.end..range.end, highlight));
        }
    }
    split.push((overlay_range, overlay_highlight));
    *highlights = split;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn distinguishes_json_keys_and_values() {
        let tokens = json_tokens(r#"{"name": "Oxide", "ok": true, "count": 3}"#);
        assert!(tokens.contains(&(1..7, Highlight::Key)));
        assert!(tokens.contains(&(9..16, Highlight::String)));
        assert!(tokens.iter().any(|(_, token)| *token == Highlight::Literal));
        assert!(tokens.iter().any(|(_, token)| *token == Highlight::Number));
    }

    #[test]
    fn search_overlay_splits_syntax_range() {
        let mut tokens = vec![(0..7, Highlight::String)];
        overlay(&mut tokens, 2..5, Highlight::Search);
        tokens.sort_by_key(|(range, _)| range.start);
        assert_eq!(
            tokens,
            vec![
                (0..2, Highlight::String),
                (2..5, Highlight::Search),
                (5..7, Highlight::String),
            ]
        );
    }
}
