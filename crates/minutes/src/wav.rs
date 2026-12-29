//! A piece of sound as a WAV file in memory: 16 kHz, one channel, 16 bits.

/// Samples a second, as the speech models take them.
pub const RATE: usize = 16_000;

/// `samples` (-1 to 1, 16 kHz, mono) as the bytes of a WAV file.
pub fn encode(samples: &[f32]) -> Vec<u8> {
    let rate = RATE as u32;
    let data = (samples.len() as u32).saturating_mul(2);
    let mut out = Vec::with_capacity(44 + samples.len() * 2);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data.to_le_bytes());
    for s in samples {
        let v = if s.is_finite() { (s.clamp(-1.0, 1.0) * 32767.0) as i16 } else { 0 };
        out.extend_from_slice(&v.to_le_bytes());
    }
    out
}

/// Where to cut `samples` so that a piece is at most `max` long: at the quietest tenth of a
/// second in its last fifth, so a word is seldom cut in two. All of it when it is short enough.
pub fn cut(samples: &[f32], max: usize) -> usize {
    if samples.len() <= max {
        return samples.len();
    }
    let window = (RATE / 10).max(1);
    let from = max - max / 5;
    let mut best = (f32::INFINITY, max);
    let mut at = from;
    while at + window <= max {
        let energy: f32 = samples.get(at..at + window).map(|w| w.iter().map(|s| s * s).sum()).unwrap_or(f32::INFINITY);
        if energy < best.0 {
            best = (energy, at + window / 2);
        }
        at += window / 2;
    }
    best.1
}
