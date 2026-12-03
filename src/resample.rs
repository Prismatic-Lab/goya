//! Mono 16 kHz from whatever the microphone gives (used only when WASAPI cannot convert for us).
pub struct Resampler {
    step: f64, // input samples per output sample
    pos: f64,  // position of the next output sample, relative to `hist[0]`
    hist: Vec<f32>,
    acc: Vec<f32>,
}

impl Resampler {
    pub fn new(in_rate: u32) -> Resampler {
        Resampler { step: in_rate as f64 / 16000.0, pos: 0.0, hist: Vec::new(), acc: Vec::new() }
    }

    /// Takes interleaved frames (`ch` channels), returns 16 kHz mono.
    pub fn push(&mut self, x: &[f32], ch: usize) -> Vec<f32> {
        let ch = ch.max(1);
        // downmix
        for f in x.chunks_exact(ch) {
            self.acc.push(f.iter().sum::<f32>() / ch as f32);
        }
        if (self.step - 1.0).abs() < 1e-9 {
            return std::mem::take(&mut self.acc);
        }
        // box low-pass of ~step samples before decimating (enough for speech recognition), then linear interpolation
        let w = self.step.floor().max(1.0) as usize;
        let mut src = std::mem::take(&mut self.hist);
        let keep_from = src.len();
        src.extend_from_slice(&self.acc);
        self.acc.clear();
        let mut filt = Vec::with_capacity(src.len());
        let mut sum = 0.0f32;
        for i in 0..src.len() {
            sum += src[i];
            if i >= w {
                sum -= src[i - w];
            }
            filt.push(sum / (i + 1).min(w) as f32);
        }
        let _ = keep_from;
        let mut out = Vec::new();
        while self.pos + 1.0 < filt.len() as f64 {
            let i = self.pos as usize;
            let fr = (self.pos - i as f64) as f32;
            out.push(filt[i] * (1.0 - fr) + filt[i + 1] * fr);
            self.pos += self.step;
        }
        // keep the tail (w + 2 samples) for continuity
        let keep = (w + 2).min(src.len());
        let drop = src.len() - keep;
        self.pos -= drop as f64;
        self.hist = src[drop..].to_vec();
        out
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn rates() {
        let mut r = super::Resampler::new(48000);
        let x: Vec<f32> = (0..48000 * 2).map(|i| ((i / 2) as f32 * 0.01).sin()).collect();
        let mut n = 0;
        for c in x.chunks(960 * 2) {
            n += r.push(c, 2).len();
        }
        assert!((15990..=16000).contains(&n), "{n}");
        let mut r = super::Resampler::new(44100);
        let mut n = 0;
        for c in vec![0.0f32; 44100].chunks(441) {
            n += r.push(c, 1).len();
        }
        assert!((15990..=16000).contains(&n), "{n}");
    }
}
