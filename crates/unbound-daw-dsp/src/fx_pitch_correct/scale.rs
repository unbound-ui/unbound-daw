use super::yin::YinDetection;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NoteRoot {
    C,
    Cs,
    D,
    Ds,
    E,
    F,
    Fs,
    G,
    Gs,
    A,
    As,
    B,
}

impl NoteRoot {
    pub const fn semitone_offset(self) -> i32 {
        match self {
            Self::C => 0,
            Self::Cs => 1,
            Self::D => 2,
            Self::Ds => 3,
            Self::E => 4,
            Self::F => 5,
            Self::Fs => 6,
            Self::G => 7,
            Self::Gs => 8,
            Self::A => 9,
            Self::As => 10,
            Self::B => 11,
        }
    }

    pub const fn from_semitone(semitone: u8) -> Self {
        match semitone % 12 {
            0 => Self::C,
            1 => Self::Cs,
            2 => Self::D,
            3 => Self::Ds,
            4 => Self::E,
            5 => Self::F,
            6 => Self::Fs,
            7 => Self::G,
            8 => Self::Gs,
            9 => Self::A,
            10 => Self::As,
            _ => Self::B,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScalePreset {
    Chromatic,
    Major,
    NaturalMinor,
    HarmonicMinor,
    Pentatonic,
    Dorian,
    Mixolydian,
    Custom(u16),
}

impl ScalePreset {
    pub const fn bitmask(self) -> u16 {
        match self {
            Self::Chromatic => 0b1111_1111_1111,
            Self::Major => 0b1010_1011_0101,
            Self::NaturalMinor => 0b0101_1010_1101,
            Self::HarmonicMinor => 0b1001_1010_1101,
            Self::Pentatonic => 0b0010_1001_0101,
            Self::Dorian => 0b0110_1010_1101,
            Self::Mixolydian => 0b0110_1011_0101,
            Self::Custom(mask) => {
                let masked = mask & 0x0FFF;
                if masked == 0 { 0x0FFF } else { masked }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct QuantizeResult {
    pub input_midi: f64,
    pub target_midi: f64,
    pub target_hz: f64,
    pub cents_deviation: f64,
    pub correction_semitones: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScaleQuantizer {
    root: NoteRoot,
    scale: ScalePreset,
    reference_a4_hz: f64,
}

impl ScaleQuantizer {
    pub fn new(root: NoteRoot, scale: ScalePreset, reference_a4_hz: f64) -> Self {
        Self {
            root,
            scale,
            reference_a4_hz: reference_a4_hz.clamp(400.0, 480.0),
        }
    }

    pub fn set_root(&mut self, root: NoteRoot) {
        self.root = root;
    }

    pub fn set_scale(&mut self, scale: ScalePreset) {
        self.scale = scale;
    }

    pub fn hz_to_midi(&self, hz: f64) -> f64 {
        69.0 + 12.0 * (hz.max(1e-6) / self.reference_a4_hz).log2()
    }

    pub fn midi_to_hz(&self, midi: f64) -> f64 {
        self.reference_a4_hz * 2.0_f64.powf((midi - 69.0) / 12.0)
    }

    pub fn quantize(
        &self,
        fundamental_hz: f64,
        transpose_semitones: f64,
        detune_cents: f64,
    ) -> QuantizeResult {
        if !fundamental_hz.is_finite() || fundamental_hz <= 0.0 {
            return QuantizeResult::default();
        }
        let input_midi = self.hz_to_midi(fundamental_hz);
        let mask = self.scale.bitmask();
        let root_offset = self.root.semitone_offset();
        let center = input_midi.round() as i32;
        let mut best_note = center;
        let mut best_dist = f64::INFINITY;
        for note in (center - 12)..=(center + 12) {
            let pc = (note - root_offset).rem_euclid(12) as u16;
            if (mask & (1u16 << pc)) != 0 {
                let dist = (f64::from(note) - input_midi).abs();
                if dist < best_dist {
                    best_dist = dist;
                    best_note = note;
                }
            }
        }
        let base_target_midi = f64::from(best_note);
        let cents_deviation = (input_midi - base_target_midi) * 100.0;
        let target_midi = base_target_midi + transpose_semitones + detune_cents / 100.0;
        let target_hz = self.midi_to_hz(target_midi);
        let correction_semitones = target_midi - input_midi;
        QuantizeResult {
            input_midi,
            target_midi,
            target_hz,
            cents_deviation,
            correction_semitones,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RetuneStepParams {
    pub hop_duration_ms: f64,
    pub retune_speed_ms: f64,
    pub humanize: f64,
    pub correction_amount: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct RetuneEngine {
    current_shift_semitones: f64,
    vibrato_baseline_semitones: f64,
    has_baseline: bool,
}

impl RetuneEngine {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn reset(&mut self) {
        self.current_shift_semitones = 0.0;
        self.vibrato_baseline_semitones = 0.0;
        self.has_baseline = false;
    }

    pub fn current_shift_semitones(&self) -> f64 {
        self.current_shift_semitones
    }

    pub fn step(
        &mut self,
        detection: YinDetection,
        quantized: QuantizeResult,
        params: RetuneStepParams,
    ) -> f64 {
        let hop_ms = params.hop_duration_ms.max(0.1);
        if !detection.is_voiced {
            let release_ms = params.retune_speed_ms.clamp(5.0, 25.0);
            let alpha = 1.0 - (-hop_ms / release_ms).exp();
            self.current_shift_semitones += alpha * (0.0 - self.current_shift_semitones);
            if self.current_shift_semitones.abs() < 1e-4 {
                self.current_shift_semitones = 0.0;
            }
            self.has_baseline = false;
            return 2.0_f64
                .powf(self.current_shift_semitones / 12.0)
                .clamp(0.25, 4.0);
        }

        let amount = params.correction_amount.clamp(0.0, 1.0);
        let humanize = params.humanize.clamp(0.0, 1.0);
        let raw_shift = quantized.correction_semitones * amount;

        let effective_target = if humanize > 0.0 {
            if !self.has_baseline {
                self.vibrato_baseline_semitones = raw_shift;
                self.has_baseline = true;
            } else {
                let slow_alpha = 1.0 - (-hop_ms / 80.0).exp();
                self.vibrato_baseline_semitones +=
                    slow_alpha * (raw_shift - self.vibrato_baseline_semitones);
            }
            let vibrato_dev = raw_shift - self.vibrato_baseline_semitones;
            raw_shift - humanize * vibrato_dev * 0.75
        } else {
            self.vibrato_baseline_semitones = raw_shift;
            self.has_baseline = true;
            raw_shift
        };

        let speed_ms = params.retune_speed_ms.max(0.0);
        let alpha = if speed_ms <= 0.1 {
            1.0
        } else {
            1.0 - (-hop_ms / speed_ms).exp()
        };
        self.current_shift_semitones += alpha * (effective_target - self.current_shift_semitones);
        2.0_f64
            .powf(self.current_shift_semitones / 12.0)
            .clamp(0.25, 4.0)
    }
}
