//! `Text`, the value of a `Str`: shared until changed, like a list, and with its length in
//! characters kept, so that `.len()` is O(1), and indexing and `.slice()` are O(1) on an
//! ASCII string and take at most `STEP` steps on any other (DOGFOOD.md, F3).
//!
//! A string that only one variable holds is changed in place: `s += x` appends to it
//! without copying it.

use std::fmt;
use std::hash::{Hash, Hasher};
use std::ops::Deref;
use std::sync::{Arc, OnceLock};

/// Characters between two entries of a non-ASCII string's offset table.
const STEP: usize = 32;

/// Strings of at most this many bytes are kept as they are, and their characters are
/// counted when asked: that is as fast as the count, and they are copied as cheaply as
/// they are shared. Longer ones are shared, and their count is kept.
const SMALL: usize = 64;

#[derive(Clone)]
pub struct Text(Repr);

/// The empty string, which holds no object.
impl Default for Text {
    fn default() -> Text {
        Text(Repr::Small(String::new()))
    }
}

#[derive(Clone)]
enum Repr {
    Small(String),
    Big(Arc<Buf>),
}

#[derive(Clone)]
struct Buf {
    s: String,
    /// The number of characters of `s`: equal to its length in bytes when it is ASCII.
    chars: usize,
    /// For a non-ASCII string, made on its first index: the byte offset of every
    /// `STEP`th character.
    marks: OnceLock<Vec<usize>>,
}

impl Buf {
    fn new(s: String) -> Buf {
        Buf {
            chars: crate::text::char_count(&s),
            s,
            marks: OnceLock::new(),
        }
    }

    fn is_ascii(&self) -> bool {
        self.chars == self.s.len()
    }

    /// The byte offset of character `i`, which must be at most the length.
    fn offset(&self, i: usize) -> usize {
        if self.is_ascii() {
            return i;
        }
        if i >= self.chars {
            return self.s.len();
        }
        let s = &self.s;
        let marks = self
            .marks
            .get_or_init(|| s.char_indices().step_by(STEP).map(|(b, _)| b).collect());
        let b = marks[i / STEP];
        match s[b..].char_indices().nth(i % STEP) {
            Some((k, _)) => b + k,
            None => s.len(),
        }
    }
}

impl Text {
    /// The object a `Str` holds, for `rcstats.rs`: its address, and its count of references
    /// when it is shared; None for the empty string, which holds none.
    pub(super) fn object(&self) -> Option<(usize, Option<usize>)> {
        match &self.0 {
            Repr::Small(s) if s.capacity() == 0 => None,
            Repr::Small(s) => Some((s.as_ptr() as usize, None)),
            Repr::Big(b) => Some((
                Arc::as_ptr(b).cast::<u8>() as usize,
                Some(Arc::strong_count(b)),
            )),
        }
    }

    #[inline]
    pub fn new(s: String) -> Text {
        if s.len() <= SMALL {
            Text(Repr::Small(s))
        } else {
            Text(Repr::Big(Arc::new(Buf::new(s))))
        }
    }

    #[inline]
    pub fn as_str(&self) -> &str {
        match &self.0 {
            Repr::Small(s) => s,
            Repr::Big(b) => &b.s,
        }
    }

    /// The number of characters, which `.len()` counts.
    #[inline]
    pub fn char_len(&self) -> usize {
        match &self.0 {
            Repr::Small(s) => crate::text::char_count(s),
            Repr::Big(b) => b.chars,
        }
    }

    /// The byte range of the character `i`, if there is one (as `text::char_at`).
    pub fn char_at(&self, i: i64) -> Option<(usize, usize)> {
        match &self.0 {
            Repr::Small(s) => crate::text::char_at(s, i),
            Repr::Big(b) => {
                let i = usize::try_from(i).ok()?;
                if i >= b.chars {
                    return None;
                }
                let k = b.offset(i);
                let n = b.s[k..].chars().next().map_or(0, char::len_utf8);
                Some((k, k + n))
            }
        }
    }

    /// The byte range of the characters `from..to`, which must be in bounds (as
    /// `text::char_range`).
    pub fn char_range(&self, from: usize, to: usize) -> (usize, usize) {
        match &self.0 {
            Repr::Small(s) => crate::text::char_range(s, from, to),
            Repr::Big(b) => {
                let end = b.offset(to.min(b.chars));
                (b.offset(from.min(b.chars)).min(end), end)
            }
        }
    }

    /// Appends `t`, copying the string first only when another value shares it.
    #[inline]
    pub fn push_str(&mut self, t: &str) {
        // `--profile`'s memory statistics follow the object if its bytes move (rcstats.rs).
        let before = if super::rcstats::on() {
            match self.object() {
                Some((p, None | Some(1))) => Some(p),
                _ => None,
            }
        } else {
            None
        };
        match &mut self.0 {
            Repr::Small(s) => {
                s.push_str(t);
                if s.len() > SMALL {
                    let s = std::mem::take(s);
                    self.0 = Repr::Big(Arc::new(Buf::new(s)));
                }
            }
            Repr::Big(b) => {
                let b = super::rcstats::make_mut(b, super::rcstats::K_STR);
                b.chars += crate::text::char_count(t);
                b.s.push_str(t);
                b.marks = OnceLock::new();
            }
        }
        if let (Some(from), Some((to, _))) = (before, self.object()) {
            super::rcstats::moved(from, to);
        }
    }

    /// The string, without a copy when this is its only holder.
    #[inline]
    pub fn into_string(self) -> String {
        match self.0 {
            Repr::Small(s) => s,
            Repr::Big(b) => match Arc::try_unwrap(b) {
                Ok(b) => b.s,
                Err(a) => a.s.clone(),
            },
        }
    }
}

impl Deref for Text {
    type Target = str;
    #[inline]
    fn deref(&self) -> &str {
        self.as_str()
    }
}

impl AsRef<str> for Text {
    fn as_ref(&self) -> &str {
        self.as_str()
    }
}

/// The one-character ASCII strings, made once and shared (0.9.26), as CPython shares its
/// one-character strings: `chars()` and `s[i]` then copy a reference instead of making a
/// string. A shared string is copied before it is changed, like any other.
static ASCII: OnceLock<Vec<Text>> = OnceLock::new();

impl Text {
    /// `Text::new(s.to_string())`, with a one-character ASCII `s` shared.
    #[inline]
    pub fn piece(s: &str) -> Text {
        match s.as_bytes() {
            [b] if b.is_ascii() => ASCII.get_or_init(|| {
                (0u8..128)
                    .map(|c| Text(Repr::Big(Arc::new(Buf::new((c as char).to_string())))))
                    .collect()
            })[*b as usize]
                .clone(),
            _ => Text::new(s.to_string()),
        }
    }
}

impl From<String> for Text {
    #[inline]
    fn from(s: String) -> Text {
        Text::new(s)
    }
}

impl From<&str> for Text {
    fn from(s: &str) -> Text {
        Text::new(s.to_string())
    }
}

impl PartialEq for Text {
    #[inline]
    fn eq(&self, other: &Text) -> bool {
        match (&self.0, &other.0) {
            (Repr::Big(a), Repr::Big(b)) if Arc::ptr_eq(a, b) => true,
            _ => self.as_str() == other.as_str(),
        }
    }
}

impl Eq for Text {}

impl PartialOrd for Text {
    fn partial_cmp(&self, other: &Text) -> Option<std::cmp::Ordering> {
        Some(self.cmp(other))
    }
}

impl Ord for Text {
    #[inline]
    fn cmp(&self, other: &Text) -> std::cmp::Ordering {
        self.as_str().cmp(other.as_str())
    }
}

impl Hash for Text {
    fn hash<H: Hasher>(&self, h: &mut H) {
        self.as_str().hash(h);
    }
}

impl fmt::Debug for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Debug::fmt(self.as_str(), f)
    }
}

impl fmt::Display for Text {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        fmt::Display::fmt(self.as_str(), f)
    }
}

impl AsRef<[u8]> for Text {
    fn as_ref(&self) -> &[u8] {
        self.as_str().as_bytes()
    }
}

impl AsRef<std::path::Path> for Text {
    fn as_ref(&self) -> &std::path::Path {
        self.as_str().as_ref()
    }
}

impl AsRef<std::ffi::OsStr> for Text {
    fn as_ref(&self) -> &std::ffi::OsStr {
        self.as_str().as_ref()
    }
}

impl FromIterator<char> for Text {
    fn from_iter<I: IntoIterator<Item = char>>(it: I) -> Text {
        Text::new(it.into_iter().collect())
    }
}

impl<'a> FromIterator<&'a char> for Text {
    fn from_iter<I: IntoIterator<Item = &'a char>>(it: I) -> Text {
        Text::new(it.into_iter().collect())
    }
}

#[cfg(test)]
mod tests {
    use super::Text;

    #[test]
    fn indexes_agree_with_a_scan() {
        for s in [
            "",
            "abc",
            "héllo wörld",
            &"aé😀".repeat(50),
            &"x".repeat(100),
        ] {
            let t = Text::from(s);
            let n = s.chars().count();
            assert_eq!(t.char_len(), n);
            for i in -1..=n as i64 + 1 {
                assert_eq!(t.char_at(i), crate::text::char_at(s, i), "{s:?} {i}");
            }
            for a in 0..=n {
                for b in a..=n {
                    assert_eq!(t.char_range(a, b), crate::text::char_range(s, a, b));
                }
            }
        }
    }

    #[test]
    fn push_str_copies_only_a_shared_string() {
        let mut a = Text::from("ab".repeat(40).as_str());
        let b = a.clone();
        a.push_str("é");
        assert_eq!((b.char_len(), a.char_len()), (80, 81));
        assert!(a.as_str().ends_with("abé") && b.as_str().ends_with("ab"));
        drop(b);
        if let super::Repr::Big(b) = &mut a.0 {
            std::sync::Arc::make_mut(b).s.reserve(8);
        }
        let p2 = a.as_ptr();
        a.push_str("c");
        assert_eq!(a.char_at(81), Some((82, 83)));
        assert_eq!(a.as_ptr(), p2, "an unshared string is changed in place");
    }

    #[test]
    fn small_strings_grow_into_shared_ones() {
        let mut a = Text::from("");
        for i in 0..200 {
            a.push_str(if i % 3 == 0 { "é" } else { "x" });
            assert_eq!(a.char_len(), i + 1);
        }
        assert_eq!(a.char_at(199), crate::text::char_at(a.as_str(), 199));
        assert_eq!(std::mem::size_of::<Text>(), std::mem::size_of::<String>());
    }
}
