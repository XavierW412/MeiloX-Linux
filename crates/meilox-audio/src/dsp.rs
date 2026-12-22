//! 10-band peaking biquad equalizer and RMS energy meter (pure safe Rust).

use std::f64::consts::PI;

use crate::{EQ_BAND_FREQUENCIES_HZ, EqualizerState};

#[derive(Debug, Clone, Copy)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    fn peaking(freq_hz: f64, sample_rate: f64, q: f64, gain_db: f64) -> Self {
        if gain_db.abs() < 0.05 || freq_hz >= sample_rate * 0.45 {
            return Self {
                b0: 1.0,
                b1: 0.0,
                b2: 0.0,
                a1: 0.0,
                a2: 0.0,
            };
        }
        let a = 10_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz / sample_rate;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q);

        let b0 = 1.0 + alpha * a;
        let b1 = -2.0 * cos_w0;
        let b2 = 1.0 - alpha * a;
        let a0 = 1.0 + alpha / a;
        let a1 = -2.0 * cos_w0;
        let a2 = 1.0 - alpha / a;

        Self {
            b0: b0 / a0,
            b1: b1 / a0,
            b2: b2 / a0,
            a1: a1 / a0,
            a2: a2 / a0,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct BiquadChannelState {
    z1: f64,
    z2: f64,
}

impl BiquadChannelState {
    fn process(&mut self, x: f64, c: BiquadCoeffs) -> f64 {
        let y = c.b0 * x + self.z1;
        self.z1 = c.b1 * x - c.a1 * y + self.z2;
        self.z2 = c.b2 * x - c.a2 * y;
        y
    }
}

/// Stereo 10-band parametric equalizer bank.
#[derive(Debug, Clone)]
pub struct EqualizerBank {
    enabled: bool,
    sample_rate: f64,
    coeffs: [BiquadCoeffs; 10],
    left: [BiquadChannelState; 10],
    right: [BiquadChannelState; 10],
}

impl EqualizerBank {
    pub fn new(sample_rate: u32, state: &EqualizerState) -> Self {
        let sr = f64::from(sample_rate.max(8_000));
        let coeffs = compute_coeffs(sr, &state.gains_db);
        Self {
            enabled: state.enabled,
            sample_rate: sr,
            coeffs,
            left: [BiquadChannelState::default(); 10],
            right: [BiquadChannelState::default(); 10],
        }
    }

    pub fn update(&mut self, state: &EqualizerState) {
        self.enabled = state.enabled;
        self.coeffs = compute_coeffs(self.sample_rate, &state.gains_db);
    }

    #[allow(clippy::cast_possible_truncation)]
    pub fn process_stereo(&mut self, left: f32, right: f32) -> (f32, f32) {
        if !self.enabled {
            return (left, right);
        }
        let mut l = f64::from(left);
        let mut r = f64::from(right);
        for band in 0..10 {
            let c = self.coeffs[band];
            l = self.left[band].process(l, c);
            r = self.right[band].process(r, c);
        }
        ((l as f32).clamp(-1.0, 1.0), (r as f32).clamp(-1.0, 1.0))
    }
}

fn compute_coeffs(sample_rate: f64, gains_db: &[f32; 10]) -> [BiquadCoeffs; 10] {
    let mut out = [BiquadCoeffs::peaking(1000.0, sample_rate, 1.4, 0.0); 10];
    for (idx, &freq) in EQ_BAND_FREQUENCIES_HZ.iter().enumerate() {
        let clamped_db = f64::from(gains_db[idx].clamp(-12.0, 12.0));
        out[idx] = BiquadCoeffs::peaking(f64::from(freq), sample_rate, 1.41, clamped_db);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn flat_eq_preserves_signal_and_boost_remains_finite() {
        let mut bank = EqualizerBank::new(48_000, &EqualizerState::default());
        let (l, r) = bank.process_stereo(0.5, -0.25);
        assert!((l - 0.5).abs() < 1e-6);
        assert!((r + 0.25).abs() < 1e-6);

        let boosted = EqualizerState {
            enabled: true,
            gains_db: [6.0, 4.0, 2.0, 0.0, 0.0, -2.0, 0.0, 3.0, 5.0, 6.0],
        };
        bank.update(&boosted);
        for i in 0..256 {
            let s = (f64::from(i) * 0.1).sin();
            #[allow(clippy::cast_possible_truncation)]
            let sample = (s * 0.4) as f32;
            let (ol, or) = bank.process_stereo(sample, sample);
            assert!(ol.is_finite() && (-1.0..=1.0).contains(&ol));
            assert!(or.is_finite() && (-1.0..=1.0).contains(&or));
        }
    }
}
