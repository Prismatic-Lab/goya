//! Minimal WAV reader for the self-test (PCM 16-bit or float 32-bit, any rate / channels -> 16 kHz mono).
pub fn read_16k_mono(path: &str) -> Result<Vec<f32>, String> {
    let b = std::fs::read(path).map_err(|e| format!("{path}: {e}"))?;
    if b.len() < 12 || &b[0..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err("not a WAV file".into());
    }
    let (mut fmt, mut ch, mut rate, mut bits) = (0u16, 1u16, 16000u32, 16u16);
    let mut i = 12;
    while i + 8 <= b.len() {
        let id = &b[i..i + 4];
        let n = u32::from_le_bytes(b[i + 4..i + 8].try_into().unwrap()) as usize;
        let body = &b[i + 8..(i + 8 + n).min(b.len())];
        if id == b"fmt " {
            fmt = u16::from_le_bytes([body[0], body[1]]);
            ch = u16::from_le_bytes([body[2], body[3]]);
            rate = u32::from_le_bytes(body[4..8].try_into().unwrap());
            bits = u16::from_le_bytes([body[14], body[15]]);
            if fmt == 0xFFFE && body.len() >= 26 {
                fmt = u16::from_le_bytes([body[24], body[25]]);
            }
        } else if id == b"data" {
            let x: Vec<f32> = match (fmt, bits) {
                (1, 16) => body.chunks_exact(2).map(|s| i16::from_le_bytes([s[0], s[1]]) as f32 / 32768.0).collect(),
                (3, 32) => body.chunks_exact(4).map(|s| f32::from_le_bytes(s.try_into().unwrap())).collect(),
                _ => return Err(format!("unsupported WAV format {fmt}/{bits}")),
            };
            let mut r = crate::resample::Resampler::new(rate);
            let mut out = r.push(&x, ch as usize);
            out.extend(r.push(&vec![0.0; ch as usize * 64], ch as usize));
            return Ok(out);
        }
        i += 8 + n + (n & 1);
    }
    Err("no data chunk".into())
}
