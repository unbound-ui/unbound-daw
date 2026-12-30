use std::f64::consts::TAU;

use super::params::PavaTestSignalMode;

const STIPA_BAND_COUNT: usize = 7;
const STIPA_CARRIERS_HZ: [f64; STIPA_BAND_COUNT] =
    [125.0, 250.0, 500.0, 1000.0, 2000.0, 4000.0, 8000.0];
const STIPA_MOD_FREQS_HZ: [[f64; 2]; STIPA_BAND_COUNT] = [
    [1.6, 8.0],
    [1.0, 5.0],
    [0.63, 3.15],
    [2.0, 10.0],
    [1.25, 6.25],
    [0.8, 4.0],
    [2.5, 12.5],
];
const PILOT_TONE_HZ: f64 = 20_000.0;
const CHIME_LOW_HZ: f64 = 880.0;
const CHIME_HIGH_HZ: f64 = 1108.73;

#[derive(Debug, Clone, Copy)]
pub struct PilotOscillator {
    phase: f64,
    phase_inc: f64,
}

impl Default for PilotOscillator {
    fn default() -> Self {
        Self {
            phase: 0.0,
            phase_inc: 0.0,
        }
    }
}

impl PilotOscillator {
    pub fn configure(&mut self, sample_rate_hz: f32) {
        let sr = f64::from(sample_rate_hz.max(1.0));
        let freq = PILOT_TONE_HZ.min(sr * 0.49);
        self.phase_inc = freq / sr;
    }

    pub fn reset(&mut self) {
        self.phase = 0.0;
    }

    #[inline]
    pub fn next_sample(&mut self) -> f32 {
        let value = (self.phase * TAU).sin() as f32;
        self.phase += self.phase_inc;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
        value
    }
}

#[derive(Debug, Clone, Copy)]
pub struct TestSignalSynth {
    sample_rate_hz: f64,
    carrier_phases: [f64; STIPA_BAND_COUNT],
    mod_low_phases: [f64; STIPA_BAND_COUNT],
    mod_high_phases: [f64; STIPA_BAND_COUNT],
    pilot_phase: f64,
    chime_phase: f64,
    chime_frame: u64,
}

impl Default for TestSignalSynth {
    fn default() -> Self {
        Self {
            sample_rate_hz: 48_000.0,
            carrier_phases: [0.0; STIPA_BAND_COUNT],
            mod_low_phases: [0.0; STIPA_BAND_COUNT],
            mod_high_phases: [0.0; STIPA_BAND_COUNT],
            pilot_phase: 0.0,
            chime_phase: 0.0,
            chime_frame: 0,
        }
    }
}

impl TestSignalSynth {
    pub fn configure(&mut self, sample_rate_hz: f32) {
        self.sample_rate_hz = f64::from(sample_rate_hz.max(1.0));
    }

    pub fn reset(&mut self) {
        self.carrier_phases = [0.0; STIPA_BAND_COUNT];
        self.mod_low_phases = [0.0; STIPA_BAND_COUNT];
        self.mod_high_phases = [0.0; STIPA_BAND_COUNT];
        self.pilot_phase = 0.0;
        self.chime_phase = 0.0;
        self.chime_frame = 0;
    }

    #[inline]
    pub fn next_sample(&mut self, mode: PavaTestSignalMode) -> f32 {
        match mode {
            PavaTestSignalMode::Off => 0.0,
            PavaTestSignalMode::PilotTone20kHz => {
                let freq = PILOT_TONE_HZ.min(self.sample_rate_hz * 0.49);
                let out = (self.pilot_phase * TAU).sin() as f32;
                self.pilot_phase += freq / self.sample_rate_hz;
                if self.pilot_phase >= 1.0 {
                    self.pilot_phase -= 1.0;
                }
                out
            }
            PavaTestSignalMode::StipaSevenBandModulated => {
                let mut sum = 0.0_f64;
                let mut active = 0usize;
                let nyquist_limit = self.sample_rate_hz * 0.45;
                let inv_sr = 1.0 / self.sample_rate_hz;
                let mut band = 0usize;
                while band < STIPA_BAND_COUNT {
                    let carrier_hz = STIPA_CARRIERS_HZ[band];
                    if carrier_hz < nyquist_limit {
                        let m_low = (self.mod_low_phases[band] * TAU).sin();
                        let m_high = (self.mod_high_phases[band] * TAU).sin();
                        let env = 0.5 + 0.25 * (m_low + m_high);
                        let carrier = (self.carrier_phases[band] * TAU).sin();
                        sum += carrier * env;
                        active += 1;

                        self.carrier_phases[band] += carrier_hz * inv_sr;
                        if self.carrier_phases[band] >= 1.0 {
                            self.carrier_phases[band] -= 1.0;
                        }
                        self.mod_low_phases[band] += STIPA_MOD_FREQS_HZ[band][0] * inv_sr;
                        if self.mod_low_phases[band] >= 1.0 {
                            self.mod_low_phases[band] -= 1.0;
                        }
                        self.mod_high_phases[band] += STIPA_MOD_FREQS_HZ[band][1] * inv_sr;
                        if self.mod_high_phases[band] >= 1.0 {
                            self.mod_high_phases[band] -= 1.0;
                        }
                    }
                    band += 1;
                }
                if active == 0 {
                    0.0
                } else {
                    (sum / active as f64) as f32
                }
            }
            PavaTestSignalMode::EmergencyAlertChime => {
                let period_frames = (self.sample_rate_hz * 1.0).max(1.0) as u64;
                let half_frames = (period_frames / 2).max(1);
                let pos = self.chime_frame % period_frames;
                let freq = if pos < half_frames {
                    CHIME_LOW_HZ
                } else {
                    CHIME_HIGH_HZ
                };
                let seg_pos = (pos % half_frames) as f64 / half_frames as f64;
                let env = (1.0 - seg_pos * 0.7).clamp(0.0, 1.0);
                let out = ((self.chime_phase * TAU).sin() * env) as f32;
                self.chime_phase += freq / self.sample_rate_hz;
                if self.chime_phase >= 1.0 {
                    self.chime_phase -= 1.0;
                }
                self.chime_frame = self.chime_frame.wrapping_add(1);
                out
            }
        }
    }
}
