//! Tidying a transcript by fixed rules, before it is shown or summarised.
//!
//! A model that writes a summary copies what the transcript says, mishearings included, and a
//! small one garbles a figure spelt in words. So what a rule can settle is settled here, the
//! same way every time, and nothing of it is left to a model:
//!
//! - [`Glossary`]: the user's own list of what is heard wrong and how it is written (a product's
//!   name written five ways becomes one);
//! - [`digits`]: Indonesian figures spelt in words become digits ("satu juta lima puluh ribu"
//!   becomes "1.050.000"), where the words can mean one figure only;
//! - [`strip_leaks`]: the instructions a speech model was given, which it sometimes writes out
//!   over a silent stretch, are taken out;
//! - [`numbers`]: where the figures are, for the interface to mark them: they are what a reader
//!   should check against the recording.

use std::ops::Range;

/// At most this many entries are kept, each with at most [`MAX_HEARD`] spellings of at most
/// [`MAX_WORD`] characters: a list typed by a person, not a file of any size.
pub const MAX_ENTRIES: usize = 500;
pub const MAX_HEARD: usize = 16;
pub const MAX_WORD: usize = 64;

/// One line of the glossary: the spellings heard, and the one to write.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Entry {
    pub heard: Vec<String>,
    pub written: String,
}

/// The user's list of mishearings. As text, a line an entry: `ECSA, CSA, Edesa => E-Cesa`.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Glossary {
    pub entries: Vec<Entry>,
}

/// What separates the spellings heard from the one written, in the glossary's text.
const ARROW: &str = "=>";

fn clip(s: &str) -> String {
    s.trim().chars().take(MAX_WORD).collect()
}

impl Glossary {
    /// Reads the glossary's text. Lines without `=>`, without a spelling heard or without one to
    /// write are left out, as is what is beyond the limits.
    pub fn parse(text: &str) -> Glossary {
        let mut entries = Vec::new();
        for line in text.lines() {
            if entries.len() >= MAX_ENTRIES {
                break;
            }
            let Some((heard, written)) = line.split_once(ARROW) else { continue };
            let written = clip(written);
            let heard: Vec<String> = heard.split(',').map(clip).filter(|h| !h.is_empty()).take(MAX_HEARD).collect();
            if written.is_empty() || heard.is_empty() {
                continue;
            }
            entries.push(Entry { heard, written });
        }
        Glossary { entries }
    }

    /// The glossary as text, which [`Glossary::parse`] reads back.
    pub fn to_text(&self) -> String {
        let mut out = String::new();
        for e in &self.entries {
            out.push_str(&e.heard.join(", "));
            out.push(' ');
            out.push_str(ARROW);
            out.push(' ');
            out.push_str(&e.written);
            out.push('\n');
        }
        out
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// `text` with every spelling heard replaced by the one written. A spelling counts where it
    /// stands as a word of its own, whatever its capitals; where two could start at the same
    /// place the longer is taken, and what was written is not looked at again.
    pub fn apply(&self, text: &str) -> String {
        // (spelling in lower case, as characters; what to write), longest first.
        let mut spellings: Vec<(Vec<char>, &str)> = Vec::new();
        for e in &self.entries {
            for h in &e.heard {
                let lower: Vec<char> = h.chars().flat_map(char::to_lowercase).collect();
                if !lower.is_empty() {
                    spellings.push((lower, e.written.as_str()));
                }
            }
        }
        if spellings.is_empty() {
            return text.to_string();
        }
        spellings.sort_by_key(|s| std::cmp::Reverse(s.0.len()));
        let chars: Vec<char> = text.chars().collect();
        let lower: Vec<Vec<char>> = chars.iter().map(|c| c.to_lowercase().collect()).collect();
        let mut out = String::with_capacity(text.len());
        let mut i = 0;
        while let Some(&c) = chars.get(i) {
            let found = if i == 0 || chars.get(i - 1).is_some_and(|p| !joins(*p)) {
                spellings.iter().find_map(|(spelling, written)| ends_at(&lower, &chars, i, spelling).map(|end| (end, *written)))
            } else {
                None
            };
            match found {
                Some((end, written)) => {
                    out.push_str(written);
                    i = end;
                }
                None => {
                    out.push(c);
                    i += 1;
                }
            }
        }
        out
    }
}

/// A character that makes what is beside it part of the same word: `CSA` inside `E-CSA` is
/// not the word `CSA`.
fn joins(c: char) -> bool {
    c.is_alphanumeric() || c == '-' || c == '_'
}

/// Where `spelling` ends when it stands at `at` as a word of its own, in characters.
fn ends_at(lower: &[Vec<char>], chars: &[char], at: usize, spelling: &[char]) -> Option<usize> {
    let mut i = at;
    let mut s = 0;
    while s < spelling.len() {
        let here = lower.get(i)?;
        let next = spelling.get(s..s + here.len())?;
        if next != here.as_slice() {
            return None;
        }
        s += here.len();
        i += 1;
    }
    // A full stop may follow (the end of a sentence); a letter, digit or hyphen may not, and
    // neither may a full stop with a letter after it (an address: `ecsa.id`).
    let inside = chars.get(i) == Some(&'.') && chars.get(i + 1).is_some_and(|c| c.is_alphanumeric());
    if inside || chars.get(i).is_some_and(|c| joins(*c)) {
        return None;
    }
    Some(i)
}

/// What a speech model was told, which it sometimes writes out in place of a silent stretch.
const LEAKS: [&str; 4] = [
    "Follow these specific instructions for formatting the answer:",
    "Only output the transcription, with no newlines.",
    "When transcribing numbers, write the digits, i.e. write 1.7 and not one point seven, and write 3 instead of three.",
    "Transcribe the audio exactly as spoken. Output only the spoken words.",
];

/// `text` without the instructions a speech model was given ([`LEAKS`]), and without the extra
/// spaces their going leaves.
pub fn strip_leaks(text: &str) -> String {
    let mut out = text.to_string();
    let mut found = false;
    for leak in LEAKS {
        if out.contains(leak) {
            out = out.replace(leak, " ");
            found = true;
        }
    }
    if !found {
        return out;
    }
    // One space where several were left; line breaks stay.
    let mut tidy = String::with_capacity(out.len());
    let mut space = false;
    for c in out.chars() {
        if c == ' ' {
            if !space && !tidy.ends_with('\n') {
                tidy.push(' ');
            }
            space = true;
        } else {
            if c == '\n' && tidy.ends_with(' ') {
                tidy.pop();
            }
            tidy.push(c);
            space = false;
        }
    }
    tidy.trim().to_string()
}

/// A word of an Indonesian figure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Word {
    /// satu … sembilan.
    Unit(u64),
    /// sepuluh, sebelas.
    Teen(u64),
    Belas,
    Puluh,
    Ratus,
    /// seratus.
    Hundred,
    /// ribu, juta, miliar, triliun: the power of a thousand.
    Scale(u32),
    /// seribu, sejuta, semiliar: one of that scale.
    One(u32),
}

fn word(w: &str) -> Option<Word> {
    Some(match w {
        "satu" => Word::Unit(1),
        "dua" => Word::Unit(2),
        "tiga" => Word::Unit(3),
        "empat" => Word::Unit(4),
        "lima" => Word::Unit(5),
        "enam" => Word::Unit(6),
        "tujuh" => Word::Unit(7),
        "delapan" => Word::Unit(8),
        "sembilan" => Word::Unit(9),
        "sepuluh" => Word::Teen(10),
        "sebelas" => Word::Teen(11),
        "belas" => Word::Belas,
        "puluh" => Word::Puluh,
        "ratus" => Word::Ratus,
        "seratus" => Word::Hundred,
        "ribu" => Word::Scale(1),
        "juta" => Word::Scale(2),
        "miliar" | "milyar" => Word::Scale(3),
        "triliun" => Word::Scale(4),
        "seribu" => Word::One(1),
        "sejuta" => Word::One(2),
        "semiliar" | "semilyar" => Word::One(3),
        _ => return None,
    })
}

/// A figure read from the start of `words`: its value, how many words it took, and whether it
/// may be written as digits.
struct Read {
    value: u64,
    words: usize,
    /// More than a lone "satu" … "sembilan", and no ending that people shorten.
    sure: bool,
}

/// The hundreds, tens and units at the start of `words` (1 to 999): the value, the words taken,
/// and whether its last word is a bare unit.
fn group(words: &[Word]) -> Option<(u64, usize, bool)> {
    let mut i = 0;
    let mut value = 0;
    let mut bare = false;
    match (words.first(), words.get(1)) {
        (Some(Word::Unit(n)), Some(Word::Ratus)) => {
            value = n * 100;
            i = 2;
        }
        (Some(Word::Hundred), _) => {
            value = 100;
            i = 1;
        }
        _ => {}
    }
    match (words.get(i), words.get(i + 1)) {
        (Some(Word::Unit(n)), Some(Word::Puluh)) => {
            value += n * 10;
            i += 2;
            if let Some(Word::Unit(u)) = words.get(i) {
                // "dua puluh lima ratus" is not a figure: the unit belongs to what follows.
                if !matches!(words.get(i + 1), Some(Word::Ratus | Word::Puluh | Word::Belas)) {
                    value += u;
                    i += 1;
                }
            }
        }
        (Some(Word::Unit(n)), Some(Word::Belas)) => {
            value += n + 10;
            i += 2;
        }
        (Some(Word::Teen(n)), _) => {
            value += n;
            i += 1;
        }
        (Some(Word::Unit(n)), _) => {
            value += n;
            i += 1;
            bare = true;
        }
        _ => {}
    }
    (i > 0).then_some((value, i, bare))
}

/// The longest figure at the start of `words`.
fn read(words: &[Word]) -> Option<Read> {
    let mut i = 0;
    let mut value: u64 = 0;
    // The scale of the last group read; the next must be smaller.
    let mut last = u32::MAX;
    let mut multiplier = false;
    // Whether "ribu" was said, and what stands after the last scale word.
    let mut thousands = false;
    let mut tail: Option<(u64, bool)> = None;
    loop {
        let rest = words.get(i..).unwrap_or_default();
        let (n, taken, bare, scale) = match rest.first() {
            Some(Word::One(s)) => (1, 1, false, *s),
            _ => {
                let Some((n, taken, bare)) = group(rest) else { break };
                match rest.get(taken) {
                    Some(Word::Scale(s)) => (n, taken + 1, false, *s),
                    _ => (n, taken, bare, 0),
                }
            }
        };
        if scale >= last {
            break;
        }
        let Some(part) = 1000u64.checked_pow(scale).and_then(|p| p.checked_mul(n)) else { break };
        let Some(sum) = value.checked_add(part) else { break };
        value = sum;
        multiplier |= scale > 0 || n >= 10;
        thousands |= scale == 1;
        tail = (scale == 0).then_some((n, bare));
        last = scale;
        i += taken;
        if scale == 0 {
            break;
        }
    }
    if i == 0 {
        return None;
    }
    // What people shorten: "satu juta dua ratus" is said for 1.200.000 and "dua ribu lima" for
    // 2.500. Such an ending after a larger scale is left in words.
    let shortened = match tail {
        Some(_) if last == 0 && value >= 1_000_000 && !thousands => true,
        Some((_, bare)) if last == 0 && value >= 1_000 => bare,
        _ => false,
    };
    Some(Read { value, words: i, sure: multiplier && !shortened })
}

/// `value` as Indonesian writes it: a full stop between thousands from ten thousand up.
fn written(value: u64) -> String {
    let digits = value.to_string();
    if value < 10_000 {
        return digits;
    }
    let mut out = String::with_capacity(digits.len() + digits.len() / 3);
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i).is_multiple_of(3) {
            out.push('.');
        }
        out.push(c);
    }
    out
}

/// `text` with the Indonesian figures spelt in words written as digits, for the languages that
/// spell them so (`id`, `ms`); any other language's text is returned as it is.
///
/// A figure is written as digits only where the words mean one figure: a lone "satu" to
/// "sembilan" stays (it is as often not a figure: "salah satu"), and so does an ending that
/// people shorten ("satu juta dua ratus", said for 1.200.000).
pub fn digits(text: &str, language: &str) -> String {
    if !matches!(language, "id" | "ms") {
        return text.to_string();
    }
    // The words, with where each starts and ends in `text`. A word is letters only: what is
    // beside it (a comma, a full stop) stays where it is.
    let mut spans: Vec<(Range<usize>, Option<Word>, bool)> = Vec::new();
    let mut start = None;
    for (i, c) in text.char_indices() {
        match (c.is_alphabetic(), start) {
            (true, None) => start = Some(i),
            (false, Some(s)) => {
                spans.push((s..i, None, false));
                start = None;
            }
            _ => {}
        }
    }
    if let Some(s) = start {
        spans.push((s..text.len(), None, false));
    }
    for i in 0..spans.len() {
        let Some((range, _, _)) = spans.get(i).cloned() else { break };
        let lower = text.get(range.clone()).unwrap_or_default().to_lowercase();
        // The next word goes on the same figure when only spaces stand between them.
        let joined = spans.get(i + 1).is_some_and(|(next, _, _)| {
            let between = text.get(range.end..next.start).unwrap_or_default();
            !between.is_empty() && between.chars().all(|c| c == ' ')
        });
        if let Some(span) = spans.get_mut(i) {
            span.1 = word(&lower);
            span.2 = joined;
        }
    }
    let mut out = String::with_capacity(text.len());
    let mut copied = 0;
    let mut i = 0;
    while i < spans.len() {
        // The run of figure words from here, each joined to the next by spaces.
        let mut run = Vec::new();
        let mut j = i;
        while let Some((_, Some(w), joined)) = spans.get(j) {
            run.push(*w);
            j += 1;
            if !joined {
                break;
            }
        }
        match read(&run) {
            Some(r) if r.sure => {
                let (Some(first), Some(last)) = (spans.get(i), spans.get(i + r.words - 1)) else { break };
                out.push_str(text.get(copied..first.0.start).unwrap_or_default());
                out.push_str(&written(r.value));
                copied = last.0.end;
                i += r.words;
            }
            // Not a figure to write as digits: its words stay, and are not read again.
            Some(r) => i += r.words,
            None => i += 1,
        }
    }
    out.push_str(text.get(copied..).unwrap_or_default());
    out
}

/// Where the figures are in `text`, as byte ranges: digits, with the full stops, commas and
/// colons inside them (`1.050.000`, `3,65`, `07.30`, `1:02`).
pub fn numbers(text: &str) -> Vec<Range<usize>> {
    let bytes = text.as_bytes();
    let mut out = Vec::new();
    let mut i = 0;
    while let Some(&b) = bytes.get(i) {
        if !b.is_ascii_digit() {
            i += 1;
            continue;
        }
        let start = i;
        while let Some(&c) = bytes.get(i) {
            let inside = matches!(c, b'.' | b',' | b':') && bytes.get(i + 1).is_some_and(u8::is_ascii_digit);
            if c.is_ascii_digit() || inside {
                i += 1;
            } else {
                break;
            }
        }
        out.push(start..i);
    }
    out
}

/// A transcript made ready: the leaked instructions out, the glossary's spellings in, and the
/// figures of `language` as digits.
pub fn clean(text: &str, glossary: &Glossary, language: &str) -> String {
    digits(&glossary.apply(&strip_leaks(text)), language)
}
