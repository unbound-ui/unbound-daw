use std::f64::consts::TAU;

use crate::nodes::midi_note_to_hz;

use super::PhysModelFamily;
use super::primitives::{BiquadFilter, ModalResonator, soft_saturate};

const BODY_MODE_COUNT: usize = 6;
const SYMPATHETIC_COUNT: usize = 12;

const PIANO_BODY_MODES: [(f64, f64, f64); BODY_MODE_COUNT] = [
    (92.0, 0.24, 0.34),
    (185.0, 0.20, 0.30),
    (340.0, 0.16, 0.26),
    (610.0, 0.13, 0.22),
    (1180.0, 0.09, 0.16),
    (2450.0, 0.06, 0.11),
];

const EPIANO_BODY_MODES: [(f64, f64, f64); BODY_MODE_COUNT] = [
    (120.0, 0.14, 0.25),
    (290.0, 0.11, 0.24),
    (580.0, 0.09, 0.20),
    (1050.0, 0.08, 0.18),
    (2100.0, 0.06, 0.15),
    (3600.0, 0.04, 0.10),
];

const STRING_BODY_MODES: [(f64, f64, f64); BODY_MODE_COUNT] = [
    (112.0, 0.18, 0.36),
    (265.0, 0.16, 0.34),
    (460.0, 0.13, 0.26),
    (820.0, 0.10, 0.20),
    (1650.0, 0.07, 0.18),
    (2750.0, 0.05, 0.14),
];

const WIND_BODY_MODES: [(f64, f64, f64); BODY_MODE_COUNT] = [
    (240.0, 0.10, 0.24),
    (520.0, 0.09, 0.26),
    (960.0, 0.08, 0.22),
    (1680.0, 0.06, 0.18),
    (2850.0, 0.05, 0.14),
    (4100.0, 0.04, 0.10),
];

#[derive(Debug, Clone)]
pub(crate) struct BodyResonatorBank {
    sample_rate_hz: f64,
    family: PhysModelFamily,
    modes_l: [ModalResonator; BODY_MODE_COUNT],
    modes_r: [ModalResonator; BODY_MODE_COUNT],
    sympathetic: [ModalResonator; SYMPATHETIC_COUNT],
    bell_hp_l: BiquadFilter,
    bell_hp_r: BiquadFilter,
    tremolo_phase: f64,
}

impl BodyResonatorBank {
    pub(crate) fn new(family: PhysModelFamily, sample_rate_hz: f64) -> Self {
        let modes_l = [ModalResonator::new(200.0, 0.1, 0.2, sample_rate_hz); BODY_MODE_COUNT];
        let modes_r = [ModalResonator::new(200.0, 0.1, 0.2, sample_rate_hz); BODY_MODE_COUNT];
        let mut sympathetic =
            [ModalResonator::new(220.0, 1.4, 0.06, sample_rate_hz); SYMPATHETIC_COUNT];
        for (idx, mode) in sympathetic.iter_mut().enumerate() {
            let pitch = 48_u8 + (idx as u8);
            let hz = midi_note_to_hz(pitch);
            mode.configure(hz, 1.6, 0.055, sample_rate_hz);
        }
        let mut bank = Self {
            sample_rate_hz,
            family,
            modes_l,
            modes_r,
            sympathetic,
            bell_hp_l: BiquadFilter::highpass(260.0, 0.72, sample_rate_hz),
            bell_hp_r: BiquadFilter::highpass(260.0, 0.72, sample_rate_hz),
            tremolo_phase: 0.0,
        };
        bank.configure_family(family);
        bank
    }

    pub(crate) fn configure_family(&mut self, family: PhysModelFamily) {
        self.family = family;
        let table = match family {
            PhysModelFamily::AcousticPiano => &PIANO_BODY_MODES,
            PhysModelFamily::ElectricPiano => &EPIANO_BODY_MODES,
            PhysModelFamily::BowedString | PhysModelFamily::PluckedString => &STRING_BODY_MODES,
            PhysModelFamily::Woodwind | PhysModelFamily::Brass => &WIND_BODY_MODES,
        };
        for i in 0..BODY_MODE_COUNT {
            let (freq, decay, gain) = table[i];
            let spread = 1.0 + ((i as f64) - 2.5) * 0.004;
            self.modes_l[i].configure(freq * spread, decay, gain, self.sample_rate_hz);
            self.modes_r[i].configure(freq / spread, decay, gain, self.sample_rate_hz);
        }
    }

    pub(crate) fn reset(&mut self) {
        for m in &mut self.modes_l {
            m.reset();
        }
        for m in &mut self.modes_r {
            m.reset();
        }
        for s in &mut self.sympathetic {
            s.reset();
        }
        self.bell_hp_l.reset();
        self.bell_hp_r.reset();
        self.tremolo_phase = 0.0;
    }

    #[inline]
    #[expect(clippy::too_many_arguments)]
    pub(crate) fn process_stereo(
        &mut self,
        in_l: f64,
        in_r: f64,
        body_mix: f64,
        sympathetic_mix: f64,
        damper_pedal: f64,
        tremolo_depth: f64,
        stereo_width: f64,
    ) -> (f64, f64) {
        let mut res_l = 0.0;
        let mut res_r = 0.0;
        if body_mix > 1e-6 {
            for i in 0..BODY_MODE_COUNT {
                res_l += self.modes_l[i].process(in_l);
                res_r += self.modes_r[i].process(in_r);
            }
        }

        let mut symp_l = 0.0;
        let mut symp_r = 0.0;
        let symp_drive = (sympathetic_mix * (0.25 + 0.75 * damper_pedal)).clamp(0.0, 1.0);
        if symp_drive > 1e-6 {
            let mono = 0.5 * (in_l + in_r) * 0.08;
            for (idx, mode) in self.sympathetic.iter_mut().enumerate() {
                let s = mode.process(mono);
                if idx % 2 == 0 {
                    symp_l += s;
                    symp_r += s * 0.75;
                } else {
                    symp_l += s * 0.75;
                    symp_r += s;
                }
            }
        }

        let mut out_l = in_l + body_mix * 0.42 * res_l + symp_drive * 0.48 * symp_l;
        let mut out_r = in_r + body_mix * 0.42 * res_r + symp_drive * 0.48 * symp_r;

        if self.family == PhysModelFamily::Brass {
            let rad_l = self.bell_hp_l.process(out_l);
            let rad_r = self.bell_hp_r.process(out_r);
            out_l = 0.65 * out_l + 0.35 * rad_l;
            out_r = 0.65 * out_r + 0.35 * rad_r;
        }

        if self.family == PhysModelFamily::ElectricPiano {
            out_l = soft_saturate(out_l * 1.18 + 0.04 * out_l * out_l, 0.96);
            out_r = soft_saturate(out_r * 1.18 + 0.04 * out_r * out_r, 0.96);
            if tremolo_depth > 1e-6 {
                let rate_hz = 4.6;
                self.tremolo_phase =
                    (self.tremolo_phase + rate_hz / self.sample_rate_hz.max(1.0)).rem_euclid(1.0);
                let lfo = (TAU * self.tremolo_phase).sin();
                let depth = tremolo_depth.clamp(0.0, 1.0) * 0.45;
                out_l *= 1.0 + depth * lfo;
                out_r *= 1.0 - depth * lfo;
            }
        }

        let mid = 0.5 * (out_l + out_r);
        let side = 0.5 * (out_l - out_r) * (0.35 + 0.95 * stereo_width.clamp(0.0, 1.0));
        (mid + side, mid - side)
    }
}
