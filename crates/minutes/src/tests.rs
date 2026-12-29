use crate::notes::{Brief, Kind, Notes, join, read, stretches};
use crate::{pins, wav};

#[test]
fn a_piece_is_a_wav_file_and_is_cut_where_it_is_quiet() {
    let bytes = wav::encode(&[0.0, 0.5, -1.0, 2.0, f32::NAN]);
    assert_eq!(&bytes[..4], b"RIFF");
    assert_eq!(&bytes[8..16], b"WAVEfmt ");
    assert_eq!(u32::from_le_bytes([bytes[24], bytes[25], bytes[26], bytes[27]]), 16_000);
    assert_eq!(bytes.len(), 44 + 10);
    assert_eq!(&bytes[44..], &[0, 0, 0xFF, 0x3F, 0x01, 0x80, 0xFF, 0x7F, 0, 0], "clamped, and what is not a number is silence");

    // Loud all the way, but for a quiet tenth of a second 27 seconds in: cut there.
    let mut sound = vec![0.5f32; 40 * wav::RATE];
    let quiet = 27 * wav::RATE;
    sound[quiet..quiet + wav::RATE / 10].fill(0.0);
    let at = wav::cut(&sound, 30 * wav::RATE);
    assert!((quiet..=quiet + wav::RATE / 10).contains(&at), "{at}");
    assert_eq!(wav::cut(&sound[..1000], 30 * wav::RATE), 1000, "short enough: all of it");
    assert!(wav::cut(&vec![0.5; 40 * wav::RATE], 30 * wav::RATE) <= 30 * wav::RATE);
}

#[test]
fn the_pins_are_whole() {
    assert_eq!(pins::MODEL.id.len(), 12);
    assert!(pins::MODEL.id.bytes().all(|b| b.is_ascii_hexdigit()));
    if let Some(engine) = pins::engine() {
        assert!(engine.sha256.len() == 64 && engine.url.contains(engine.version) && engine.size > 0);
    }
}

#[test]
fn a_transcript_goes_to_the_model_in_stretches() {
    let text = "satu dua tiga\n\nempat lima\nenam tujuh delapan sembilan sepuluh";
    assert_eq!(stretches(text, 1000), ["satu dua tiga\nempat lima\nenam tujuh delapan sembilan sepuluh"]);
    assert_eq!(stretches(text, 24), ["satu dua tiga\nempat lima", "enam tujuh delapan", "sembilan sepuluh"]);
    assert!(stretches("", 10).is_empty());
    assert!(stretches(&"kata ".repeat(10_000), 14_000).iter().all(|s| s.chars().count() <= 14_000));
}

#[test]
fn the_question_names_what_was_recorded() {
    let brief = Brief { kind: Kind::Meeting, leader: "Bu Rina".into(), language: "id".into() };
    let asked = brief.prompt(2, 4);
    assert!(asked.contains("bagian 2 dari 4") && asked.contains("sebuah rapat yang dipimpin oleh Bu Rina"));
    assert!(asked.contains("Pokok bahasan, Keputusan, Tindak lanjut, Angka penting") && asked.ends_with("TRANSKRIP\n"));
    let talk = Brief { kind: Kind::Talk, leader: String::new(), language: "en".into() };
    let asked = talk.prompt(1, 1);
    assert!(asked.contains("part 1 of 1") && asked.contains("a talk.") && asked.contains("Questions and answers"));
}

#[test]
fn what_the_model_wrote_is_read_under_its_headings_and_joined_by_rule() {
    let brief = Brief::default();
    let headings = brief.headings();
    let first = "Berikut ringkasannya:\n\n## Pokok bahasan\n- Persiapan kunjungan ke dua lokasi\n* Jembatan ditunda\n\n**Keputusan:**\n1. Berangkat Rabu 10 Februari pukul 07.30\n\nTindak lanjut: Pak Aldi - memesan mobil - Selasa\n\nAngka penting\n- tidak ada\n\nCatatan:\n- ini tidak diminta";
    let read_first = read(first, &headings);
    assert_eq!(
        read_first.sections,
        [
            ("Pokok bahasan".to_string(), vec!["Persiapan kunjungan ke dua lokasi".to_string(), "Jembatan ditunda".to_string()]),
            ("Keputusan".to_string(), vec!["Berangkat Rabu 10 Februari pukul 07.30".to_string()]),
            ("Tindak lanjut".to_string(), vec!["Pak Aldi - memesan mobil - Selasa".to_string()]),
            ("Angka penting".to_string(), vec![]),
        ]
    );
    let second = "POKOK BAHASAN:\n- Jembatan ditunda.\n- Anggaran perjalanan\nKeputusan: Tidak ada.\nAngka penting:\n- Rp1.050.000 total anggaran\n- 1.200 peserta\n2) 9 orang";
    let joined = join(&[read_first, read(second, &headings)], &headings);
    assert_eq!(joined.sections[0].1, ["Persiapan kunjungan ke dua lokasi", "Jembatan ditunda", "Anggaran perjalanan"], "the same item once");
    assert_eq!(joined.sections[1].1.len(), 1);
    assert_eq!(joined.sections[3].1, ["Rp1.050.000 total anggaran", "1.200 peserta", "9 orang"], "a figure is not an item's number");
    assert!(read("Saya tidak bisa membantu.", &headings).is_empty() && Notes::default().is_empty());
}

#[test]
fn sound_from_a_microphone_becomes_a_16_khz_file() {
    use crate::mic::Writer;
    // Three seconds at 48 kHz, in pieces as a microphone gives them.
    let mut writer = Writer::new(std::io::Cursor::new(Vec::new()), 48_000).unwrap();
    let sound: Vec<f32> = (0..3 * 48_000).map(|i| (i as f32 * 0.01).sin() * 0.5).collect();
    for piece in sound.chunks(4_801) {
        writer.push(piece).unwrap();
    }
    writer.push(&[f32::NAN, 9.0, -9.0]).unwrap();
    assert_eq!(writer.written(), 3 * 16_000 + 1);
    let bytes = writer.finish().unwrap().into_inner();
    assert_eq!(bytes.len(), 44 + 2 * (3 * 16_000 + 1));
    let data = u32::from_le_bytes([bytes[40], bytes[41], bytes[42], bytes[43]]);
    let riff = u32::from_le_bytes([bytes[4], bytes[5], bytes[6], bytes[7]]);
    assert_eq!((data as usize, riff as usize), (bytes.len() - 44, bytes.len() - 8), "the header says how long it is");
    // Not silence, and not clipped: the tone came through.
    let peak = bytes[44..].chunks(2).map(|b| i16::from_le_bytes([b[0], b[1]]).unsigned_abs()).max().unwrap();
    assert!((12_000..=17_000).contains(&peak), "{peak}");
    // 44.1 kHz does not divide evenly: the length is right to a sample.
    let mut odd = Writer::new(std::io::Cursor::new(Vec::new()), 44_100).unwrap();
    odd.push(&vec![0.1; 44_100]).unwrap();
    assert!((15_999..=16_001).contains(&odd.written()));
    assert!(Writer::new(std::io::Cursor::new(Vec::new()), 10).is_err());
    #[cfg(not(windows))]
    assert!(crate::mic::open(std::path::Path::new("/nowhere/x.wav")).is_err());
}
