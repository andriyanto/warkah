//! Notes from a transcript: the model drafts them a stretch at a time under fixed headings,
//! and what it wrote is read and put together here, by rule.

/// What was recorded.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Kind {
    #[default]
    Meeting,
    Talk,
}

/// What the notes are about.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Brief {
    pub kind: Kind,
    /// Who chaired; empty when not given.
    pub leader: String,
    /// The recording's language (`en`: the notes are asked for in English; otherwise in
    /// Indonesian).
    pub language: String,
}

/// As much transcript as goes to the model at once, in characters: with the question and the
/// answer it stays inside the context the trials ran with.
pub const STRETCH: usize = 14_000;

/// The most the model writes for one stretch, in tokens.
pub const ANSWER: u32 = 1200;

impl Brief {
    fn english(&self) -> bool {
        self.language == "en"
    }

    /// The headings the model is asked to write under, in the order of the notes.
    pub fn headings(&self) -> [&'static str; 4] {
        match (self.english(), self.kind) {
            (false, Kind::Meeting) => ["Pokok bahasan", "Keputusan", "Tindak lanjut", "Angka penting"],
            (false, Kind::Talk) => ["Pokok bahasan", "Angka penting", "Tanya jawab", "Tindak lanjut"],
            (true, Kind::Meeting) => ["Matters discussed", "Decisions", "Follow-up", "Key figures"],
            (true, Kind::Talk) => ["Matters discussed", "Key figures", "Questions and answers", "Follow-up"],
        }
    }

    /// The question for stretch `n` of `total`, to be followed by that stretch.
    pub fn prompt(&self, n: usize, total: usize) -> String {
        let leader = self.leader.trim();
        if self.english() {
            let what = if self.kind == Kind::Meeting { "a meeting" } else { "a talk" };
            let led = if leader.is_empty() { String::new() } else { format!(" led by {leader}") };
            let third = if self.kind == Kind::Meeting {
                "Decisions: only what was decided or agreed. If there is none, write \"none\".\n"
            } else {
                "Questions and answers: one item for each question from the audience, with the question and its answer in brief. If there is none, write \"none\".\n"
            };
            return format!(
                "The text below is part {n} of {total} of an automatic transcript of {what}{led}. It may hold misheard words and broken sentences. Leave out what cannot be understood.\n\
                 Write a summary of this part in four sections headed: {}.\n\
                 Write each section as a bulleted list, one matter to an item.\n\
                 Matters discussed: eight items at most.\n\
                 {third}\
                 Follow-up: what was asked to be done, as \"Who - what - when\". If no time was said, write \"no time given\".\n\
                 Key figures: only figures said in the transcript, with their units. If there is none, write \"none\".\n\
                 Add nothing that is not in the transcript.\n\nTRANSCRIPT\n",
                self.headings().join(", ")
            );
        }
        let what = if self.kind == Kind::Meeting { "sebuah rapat" } else { "sebuah acara paparan" };
        let led = if leader.is_empty() { String::new() } else { format!(" yang dipimpin oleh {leader}") };
        let third = if self.kind == Kind::Meeting {
            "Keputusan: hanya hal yang diputuskan atau disepakati. Bila tidak ada, tulis \"tidak ada\".\n"
        } else {
            "Tanya jawab: satu butir per pertanyaan peserta, berisi pertanyaan dan jawabannya secara singkat. Bila tidak ada, tulis \"tidak ada\".\n"
        };
        format!(
            "Teks berikut adalah bagian {n} dari {total} transkrip otomatis {what}{led}. Transkrip bisa mengandung salah dengar dan kalimat terpotong. Abaikan bagian yang tidak bisa dipahami.\n\
             Susun ringkasan bagian ini dalam empat bagian berjudul: {}.\n\
             Tulis tiap bagian sebagai daftar berbutir, satu hal per butir.\n\
             Pokok bahasan: paling banyak 8 butir.\n\
             {third}\
             Tindak lanjut: hal yang diminta untuk dikerjakan, dengan format \"Siapa - apa - kapan\". Bila waktunya tidak disebut, tulis \"waktu tidak disebut\".\n\
             Angka penting: hanya angka yang disebut di transkrip, dengan satuannya. Bila tidak ada, tulis \"tidak ada\".\n\
             Jangan menambahkan hal yang tidak ada di transkrip.\n\nTRANSKRIP\n",
            self.headings().join(", ")
        )
    }
}

/// `text` in stretches of at most `max` characters, cut between lines (a line longer than
/// that is cut between words).
pub fn stretches(text: &str, max: usize) -> Vec<String> {
    let max = max.max(1);
    let mut out: Vec<String> = Vec::new();
    let mut now = String::new();
    let mut count = 0usize;
    let push = |piece: &str, now: &mut String, count: &mut usize, out: &mut Vec<String>| {
        let n = piece.chars().count();
        if *count > 0 && *count + n + 1 > max {
            out.push(std::mem::take(now));
            *count = 0;
        }
        if *count > 0 {
            now.push(if piece.contains(' ') || n > 40 { '\n' } else { ' ' });
            *count += 1;
        }
        now.push_str(piece);
        *count += n;
    };
    for line in text.lines().map(str::trim).filter(|l| !l.is_empty()) {
        if line.chars().count() <= max {
            push(line, &mut now, &mut count, &mut out);
            continue;
        }
        let mut part = String::new();
        for word in line.split_whitespace() {
            if !part.is_empty() && part.chars().count() + word.chars().count() + 1 > max {
                push(&std::mem::take(&mut part), &mut now, &mut count, &mut out);
            }
            if !part.is_empty() {
                part.push(' ');
            }
            part.push_str(word);
        }
        push(&part, &mut now, &mut count, &mut out);
    }
    if !now.is_empty() {
        out.push(now);
    }
    out
}

/// Notes: under each heading, its items.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Notes {
    pub sections: Vec<(String, Vec<String>)>,
}

impl Notes {
    pub fn is_empty(&self) -> bool {
        self.sections.iter().all(|s| s.1.is_empty())
    }
}

/// A line without the marks a model puts around headings and items.
fn bare(line: &str) -> &str {
    let line = line.trim().trim_start_matches(['#', '*', '-', '•', '–', '—', '>', ' ']);
    // "1." and "2)" before an item.
    let digits = line.chars().take_while(char::is_ascii_digit).count();
    let line = match line.get(digits..) {
        // Only before a space: `1.050.000 rupiah` is a figure, not item 1.
        Some(rest) if digits > 0 && digits < 4 && (rest.starts_with(". ") || rest.starts_with(") ")) => rest.get(1..).unwrap_or_default(),
        _ => line,
    };
    line.trim().trim_matches(['*', '_', '`']).trim()
}

/// Letters and digits only, in lower case: what makes two items the same.
fn key(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

/// An item that only says there is nothing.
fn nothing(item: &str) -> bool {
    matches!(key(item).as_str(), "" | "tidakada" | "none" | "na" | "nihil" | "tidakadayangdisebut" | "nothing")
}

/// Reads what the model wrote for one stretch under `headings`. Lines before the first heading
/// and under headings nobody asked for are left out.
pub fn read(answer: &str, headings: &[&str]) -> Notes {
    let mut notes = Notes { sections: headings.iter().map(|h| ((*h).to_string(), Vec::new())).collect() };
    let mut at: Option<usize> = None;
    for line in answer.lines() {
        let text = bare(line);
        if text.is_empty() {
            continue;
        }
        // A heading alone on its line, or with its first item after a colon.
        let (head, rest) = text.split_once(':').map_or((text, ""), |(h, r)| (h, r));
        if let Some(i) = headings.iter().position(|h| key(h) == key(head)) {
            at = Some(i);
            let rest = bare(rest);
            if !nothing(rest)
                && let Some(section) = notes.sections.get_mut(i)
            {
                section.1.push(rest.to_string());
            }
            continue;
        }
        // Another heading (a short line that ends in a colon): what follows is not asked for.
        if text.ends_with(':') && text.chars().count() < 40 && !line.trim_start().starts_with(['-', '*', '•']) {
            at = None;
            continue;
        }
        if let Some(section) = at.and_then(|i| notes.sections.get_mut(i))
            && !nothing(text)
        {
            section.1.push(text.to_string());
        }
    }
    notes
}

/// The notes of the stretches as one: every item in order, the same item once.
pub fn join(parts: &[Notes], headings: &[&str]) -> Notes {
    let mut out = Notes { sections: headings.iter().map(|h| ((*h).to_string(), Vec::new())).collect() };
    for (i, section) in out.sections.iter_mut().enumerate() {
        let mut seen: Vec<String> = Vec::new();
        for item in parts.iter().filter_map(|p| p.sections.get(i)).flat_map(|s| s.1.iter()) {
            let k = key(item);
            if !seen.contains(&k) {
                seen.push(k);
                section.1.push(item.clone());
            }
        }
    }
    out
}
