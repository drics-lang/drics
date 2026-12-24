//! LSP positions: a line and a column counted in UTF-16 code units (the default), or
//! in bytes when the client accepts `utf-8` (LSP 3.17, `general.positionEncodings`).
//! The compiler works in byte offsets (`src/diag.rs`); these two functions convert.
//! A line ends at `\n`; a `\r` before it is part of the line break.

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Enc {
    #[default]
    Utf16,
    Utf8,
}

impl Enc {
    pub fn name(self) -> &'static str {
        match self {
            Enc::Utf16 => "utf-16",
            Enc::Utf8 => "utf-8",
        }
    }

    fn width(self, c: char) -> usize {
        match self {
            Enc::Utf16 => c.len_utf16(),
            Enc::Utf8 => c.len_utf8(),
        }
    }
}

/// The 0-based line and column of byte `offset` of `text`. An offset past the end, or
/// inside a character, is taken back to the nearest character start.
pub fn to_pos(text: &str, offset: usize, enc: Enc) -> (u32, u32) {
    let mut offset = offset.min(text.len());
    while !text.is_char_boundary(offset) {
        offset -= 1;
    }
    let before = &text[..offset];
    let line = before.matches('\n').count();
    let start = before.rfind('\n').map_or(0, |i| i + 1);
    let col: usize = text[start..offset].chars().map(|c| enc.width(c)).sum();
    (line as u32, col as u32)
}

/// The byte offset of a 0-based line and column. A line past the end is the end of
/// the text; a column past the end of its line is the end of the line (before its
/// line break); a column inside a character is that character's start.
pub fn to_offset(text: &str, line: u32, col: u32, enc: Enc) -> usize {
    let mut start = 0;
    for _ in 0..line {
        match text[start..].find('\n') {
            Some(i) => start += i + 1,
            None => return text.len(),
        }
    }
    let rest = &text[start..];
    let line_text = rest.split('\n').next().unwrap_or("");
    let line_text = line_text.strip_suffix('\r').unwrap_or(line_text);
    let mut units = 0usize;
    for (i, c) in line_text.char_indices() {
        let w = enc.width(c);
        if units + w > col as usize {
            return start + i;
        }
        units += w;
    }
    start + line_text.len()
}

/// The position just past the end of `text`.
pub fn end_pos(text: &str, enc: Enc) -> (u32, u32) {
    to_pos(text, text.len(), enc)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn utf16_columns_count_surrogate_pairs_as_two() {
        let text = "let s = \"é😀\"\nx";
        // `é` is 2 bytes and 1 UTF-16 unit; `😀` is 4 bytes and 2 units.
        let quote = text.find('"').unwrap();
        let after_emoji = quote + 1 + 2 + 4;
        assert_eq!(to_pos(text, after_emoji, Enc::Utf16), (0, 12));
        assert_eq!(to_pos(text, after_emoji, Enc::Utf8), (0, 15));
        assert_eq!(to_offset(text, 0, 12, Enc::Utf16), after_emoji);
        assert_eq!(to_offset(text, 0, 15, Enc::Utf8), after_emoji);
        // Inside the pair: the start of the emoji.
        assert_eq!(to_offset(text, 0, 11, Enc::Utf16), quote + 3);
        assert_eq!(to_pos(text, text.len(), Enc::Utf16), (1, 1));
        assert_eq!(to_offset(text, 1, 0, Enc::Utf16), text.len() - 1);
    }

    #[test]
    fn positions_past_the_end_are_clamped() {
        let text = "ab\r\ncd";
        assert_eq!(to_offset(text, 0, 99, Enc::Utf16), 2);
        assert_eq!(to_offset(text, 9, 0, Enc::Utf16), text.len());
        assert_eq!(to_pos(text, 99, Enc::Utf16), (1, 2));
        assert_eq!(to_pos("é", 1, Enc::Utf16), (0, 0));
    }
}
