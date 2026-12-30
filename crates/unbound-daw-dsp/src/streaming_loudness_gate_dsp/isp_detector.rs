use crate::streaming_loudness_gate_dsp::MAX_PREFLIGHT_CHANNELS;

const TAPS_PER_PHASE: usize = 12;

const BS1770_PHASE_0: [f64; TAPS_PER_PHASE] = [
    0.001_708_984_375_0,
    -0.029_174_804_687_5,
    -0.018_920_898_437_5,
    -0.008_300_781_250_0,
    0.010_986_328_125_0,
    0.029_174_804_687_5,
    0.946_533_203_125_0,
    0.095_214_843_750_0,
    -0.029_174_804_687_5,
    0.010_986_328_125_0,
    -0.008_300_781_250_0,
    0.001_708_984_375_0,
];

const BS1770_PHASE_1: [f64; TAPS_PER_PHASE] = [
    -0.005_371_093_750_0,
    0.016_113_281_250_0,
    -0.027_832_031_250_0,
    0.056_152_343_750_0,
    -0.118_652_343_750_0,
    0.305_175_781_250_0,
    0.859_863_281_250_0,
    -0.141_601_562_500_0,
    0.072_265_625_000_0,
    -0.027_832_031_250_0,
    0.012_207_031_250_0,
    -0.003_906_250_000_0,
];

const BS1770_PHASE_2: [f64; TAPS_PER_PHASE] = [
    -0.006_347_656_250_0,
    0.022_949_218_750_0,
    -0.049_804_687_500_0,
    0.096_191_406_250_0,
    -0.175_781_250_000_0,
    0.612_792_968_750_0,
    0.612_792_968_750_0,
    -0.175_781_250_000_0,
    0.096_191_406_250_0,
    -0.049_804_687_500_0,
    0.022_949_218_750_0,
    -0.006_347_656_250_0,
];

const BS1770_PHASE_3: [f64; TAPS_PER_PHASE] = [
    -0.003_906_250_000_0,
    0.012_207_031_250_0,
    -0.027_832_031_250_0,
    0.072_265_625_000_0,
    -0.141_601_562_500_0,
    0.859_863_281_250_0,
    0.305_175_781_250_0,
    -0.118_652_343_750_0,
    0.056_152_343_750_0,
    -0.027_832_031_250_0,
    0.016_113_281_250_0,
    -0.005_371_093_750_0,
];

const fn sum_taps(taps: &[f64; TAPS_PER_PHASE]) -> f64 {
    let mut s = 0.0;
    let mut i = 0;
    while i < TAPS_PER_PHASE {
        s += taps[i];
        i += 1;
    }
    s
}

const PHASE_GAINS: [f64; 4] = [
    1.0 / sum_taps(&BS1770_PHASE_0),
    1.0 / sum_taps(&BS1770_PHASE_1),
    1.0 / sum_taps(&BS1770_PHASE_2),
    1.0 / sum_taps(&BS1770_PHASE_3),
];

#[derive(Clone, Copy, Debug)]
pub struct TruePeakIspDetector {
    delay_lines: [[f64; TAPS_PER_PHASE]; MAX_PREFLIGHT_CHANNELS],
    write_pos: usize,
    true_peak_linear: f32,
    intersample_peak_events: u64,
    in_isp_event: [bool; MAX_PREFLIGHT_CHANNELS],
}

impl TruePeakIspDetector {
    pub const fn new() -> Self {
        Self {
            delay_lines: [[0.0; TAPS_PER_PHASE]; MAX_PREFLIGHT_CHANNELS],
            write_pos: 0,
            true_peak_linear: 0.0,
            intersample_peak_events: 0,
            in_isp_event: [false; MAX_PREFLIGHT_CHANNELS],
        }
    }

    pub fn reset(&mut self) {
        self.delay_lines = [[0.0; TAPS_PER_PHASE]; MAX_PREFLIGHT_CHANNELS];
        self.write_pos = 0;
        self.true_peak_linear = 0.0;
        self.intersample_peak_events = 0;
        self.in_isp_event = [false; MAX_PREFLIGHT_CHANNELS];
    }

    pub fn process_frame(&mut self, frame: &[f32], channels: usize) {
        let wp = self.write_pos;
        let active_channels = channels.min(MAX_PREFLIGHT_CHANNELS).min(frame.len());
        let phases = [
            &BS1770_PHASE_0,
            &BS1770_PHASE_1,
            &BS1770_PHASE_2,
            &BS1770_PHASE_3,
        ];
        for ch in 0..active_channels {
            let sample = frame[ch];
            let sample_abs = sample.abs();
            self.delay_lines[ch][wp] = sample as f64;
            let mut max_interp = sample_abs as f64;
            for (phase_idx, taps) in phases.iter().enumerate() {
                let mut acc = 0.0_f64;
                let mut idx = wp;
                for &tap in taps.iter() {
                    acc += self.delay_lines[ch][idx] * tap;
                    idx = if idx == 0 {
                        TAPS_PER_PHASE - 1
                    } else {
                        idx - 1
                    };
                }
                let scaled = (acc * PHASE_GAINS[phase_idx]).abs();
                if scaled > max_interp {
                    max_interp = scaled;
                }
            }
            let peak_f32 = max_interp as f32;
            if peak_f32 > self.true_peak_linear {
                self.true_peak_linear = peak_f32;
            }
            let is_isp = peak_f32 > 1.0 && sample_abs <= 1.0;
            if is_isp && !self.in_isp_event[ch] {
                self.intersample_peak_events = self.intersample_peak_events.saturating_add(1);
                self.in_isp_event[ch] = true;
            } else if peak_f32 <= 0.995 {
                self.in_isp_event[ch] = false;
            }
        }
        self.write_pos = if wp + 1 >= TAPS_PER_PHASE { 0 } else { wp + 1 };
    }

    pub fn true_peak_linear(&self) -> f32 {
        self.true_peak_linear
    }

    pub fn true_peak_dbtp(&self) -> f32 {
        linear_to_db(self.true_peak_linear)
    }

    pub fn intersample_peak_events(&self) -> u64 {
        self.intersample_peak_events
    }
}

pub fn linear_to_db(linear: f32) -> f32 {
    if linear <= 1.0e-12 {
        -120.0
    } else {
        20.0 * linear.log10()
    }
}
