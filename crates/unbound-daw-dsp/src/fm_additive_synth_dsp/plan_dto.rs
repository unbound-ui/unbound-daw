pub const FM_MAX_VOICES: usize = 32;
pub const FM_OPERATOR_COUNT: usize = 8;
pub const ADDITIVE_HARMONIC_COUNT: usize = 128;
pub const MSEG_CHANNEL_COUNT: usize = 8;
pub const MSEG_MAX_POINTS: usize = 32;
pub const LISSAJOUS_SCOPE_POINTS: usize = 64;
pub const BANDLIMITED_MIP_LEVELS: usize = 10;
pub const BANDLIMITED_TABLE_SIZE: usize = 1024;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum FmModulationMode {
    PhaseMod,
    ThruZeroLinearFm,
    RingMod,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperatorWaveform {
    Sine,
    BandlimitedSaw,
    BandlimitedSquare,
    Triangle,
    HalfSine,
    AbsSine,
    EvenHarmonicSine,
    OddHarmonicPulse,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OperatorFreqMode {
    Ratio,
    FixedHz,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FmOperatorPlan {
    pub enabled: bool,
    pub waveform: OperatorWaveform,
    pub mod_mode: FmModulationMode,
    pub freq_mode: OperatorFreqMode,
    pub ratio: f32,
    pub fixed_hz: f32,
    pub detune_cents: f32,
    pub phase_offset_norm: f32,
    pub output_level: f32,
    pub pan: f32,
    pub self_feedback: f32,
    pub feedback_damping: f32,
    pub velocity_sensitivity: f32,
    pub key_tracking: f32,
}

impl Default for FmOperatorPlan {
    fn default() -> Self {
        Self {
            enabled: false,
            waveform: OperatorWaveform::Sine,
            mod_mode: FmModulationMode::PhaseMod,
            freq_mode: OperatorFreqMode::Ratio,
            ratio: 1.0,
            fixed_hz: 440.0,
            detune_cents: 0.0,
            phase_offset_norm: 0.0,
            output_level: 1.0,
            pan: 0.0,
            self_feedback: 0.0,
            feedback_damping: 1.2,
            velocity_sensitivity: 0.5,
            key_tracking: 1.0,
        }
    }
}

impl FmOperatorPlan {
    pub fn sanitized(self) -> Self {
        Self {
            enabled: self.enabled,
            waveform: self.waveform,
            mod_mode: self.mod_mode,
            freq_mode: self.freq_mode,
            ratio: sanitize_range(self.ratio, 0.0625, 32.0, 1.0),
            fixed_hz: sanitize_range(self.fixed_hz, 0.1, 20000.0, 440.0),
            detune_cents: sanitize_range(self.detune_cents, -1200.0, 1200.0, 0.0),
            phase_offset_norm: sanitize_unit_wrap(self.phase_offset_norm),
            output_level: sanitize_range(self.output_level, 0.0, 2.0, 1.0),
            pan: sanitize_range(self.pan, -1.0, 1.0, 0.0),
            self_feedback: sanitize_range(self.self_feedback, -4.0, 4.0, 0.0),
            feedback_damping: sanitize_range(self.feedback_damping, 0.5, 2.5, 1.2),
            velocity_sensitivity: sanitize_range(self.velocity_sensitivity, 0.0, 1.0, 0.5),
            key_tracking: sanitize_range(self.key_tracking, 0.0, 2.0, 1.0),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FmRoutingMatrixPlan {
    pub mod_depths: [[f32; FM_OPERATOR_COUNT]; FM_OPERATOR_COUNT],
    pub carrier_mix: [f32; FM_OPERATOR_COUNT],
}

impl Default for FmRoutingMatrixPlan {
    fn default() -> Self {
        let mut carrier_mix = [0.0; FM_OPERATOR_COUNT];
        carrier_mix[0] = 1.0;
        Self {
            mod_depths: [[0.0; FM_OPERATOR_COUNT]; FM_OPERATOR_COUNT],
            carrier_mix,
        }
    }
}

impl FmRoutingMatrixPlan {
    pub fn sanitized(mut self) -> Self {
        for row in &mut self.mod_depths {
            for val in row.iter_mut() {
                *val = sanitize_range(*val, -8.0, 8.0, 0.0);
            }
        }
        for val in &mut self.carrier_mix {
            *val = sanitize_range(*val, 0.0, 2.0, 0.0);
        }
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct AdditiveHarmonicPlan {
    pub enabled: bool,
    pub mix_level: f32,
    pub amplitudes: [f32; ADDITIVE_HARMONIC_COUNT],
    pub phases_norm: [f32; ADDITIVE_HARMONIC_COUNT],
    pub prism_amount: f32,
    pub inharmonicity: f32,
    pub formant_shift_semitones: f32,
    pub formant_q: f32,
    pub tilt_db_per_oct: f32,
    pub odd_even_balance: f32,
}

impl Default for AdditiveHarmonicPlan {
    fn default() -> Self {
        let mut amplitudes = [0.0; ADDITIVE_HARMONIC_COUNT];
        amplitudes[0] = 1.0;
        Self {
            enabled: false,
            mix_level: 0.5,
            amplitudes,
            phases_norm: [0.0; ADDITIVE_HARMONIC_COUNT],
            prism_amount: 0.0,
            inharmonicity: 0.0,
            formant_shift_semitones: 0.0,
            formant_q: 1.0,
            tilt_db_per_oct: 0.0,
            odd_even_balance: 0.0,
        }
    }
}

impl AdditiveHarmonicPlan {
    pub fn sanitized(mut self) -> Self {
        self.mix_level = sanitize_range(self.mix_level, 0.0, 2.0, 0.5);
        for amp in &mut self.amplitudes {
            *amp = sanitize_range(*amp, 0.0, 1.0, 0.0);
        }
        for ph in &mut self.phases_norm {
            *ph = sanitize_unit_wrap(*ph);
        }
        self.prism_amount = sanitize_range(self.prism_amount, -1.0, 1.0, 0.0);
        self.inharmonicity = sanitize_range(self.inharmonicity, 0.0, 1.0, 0.0);
        self.formant_shift_semitones =
            sanitize_range(self.formant_shift_semitones, -24.0, 24.0, 0.0);
        self.formant_q = sanitize_range(self.formant_q, 0.25, 8.0, 1.0);
        self.tilt_db_per_oct = sanitize_range(self.tilt_db_per_oct, -18.0, 18.0, 0.0);
        self.odd_even_balance = sanitize_range(self.odd_even_balance, -1.0, 1.0, 0.0);
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MsegLoopMode {
    OneShot,
    SustainLoop,
    FreeLoop,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MsegPoint {
    pub time_sec: f32,
    pub level: f32,
    pub tension: f32,
}

impl Default for MsegPoint {
    fn default() -> Self {
        Self {
            time_sec: 0.0,
            level: 0.0,
            tension: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MsegTarget {
    OperatorLevel(u8),
    OperatorPitch(u8),
    MatrixDepth { src: u8, dst: u8 },
    AdditiveMix,
    HarmonicPrism,
    FormantShift,
    MasterGain,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MsegChannelPlan {
    pub enabled: bool,
    pub loop_mode: MsegLoopMode,
    pub tempo_sync: bool,
    pub point_count: u8,
    pub loop_start_idx: u8,
    pub loop_end_idx: u8,
    pub release_idx: u8,
    pub points: [MsegPoint; MSEG_MAX_POINTS],
    pub target: MsegTarget,
    pub depth: f32,
}

impl Default for MsegChannelPlan {
    fn default() -> Self {
        let mut points = [MsegPoint::default(); MSEG_MAX_POINTS];
        points[0] = MsegPoint {
            time_sec: 0.0,
            level: 0.0,
            tension: 0.0,
        };
        points[1] = MsegPoint {
            time_sec: 0.005,
            level: 1.0,
            tension: 0.0,
        };
        points[2] = MsegPoint {
            time_sec: 0.12,
            level: 0.8,
            tension: 0.0,
        };
        points[3] = MsegPoint {
            time_sec: 0.35,
            level: 0.0,
            tension: 0.0,
        };
        Self {
            enabled: false,
            loop_mode: MsegLoopMode::OneShot,
            tempo_sync: false,
            point_count: 4,
            loop_start_idx: 1,
            loop_end_idx: 2,
            release_idx: 2,
            points,
            target: MsegTarget::MasterGain,
            depth: 1.0,
        }
    }
}

impl MsegChannelPlan {
    pub fn sanitized(mut self) -> Self {
        let count = (self.point_count as usize).clamp(2, MSEG_MAX_POINTS);
        self.point_count = count as u8;
        let mut prev_t = 0.0_f32;
        for (i, p) in self.points.iter_mut().enumerate().take(count) {
            let raw_t = sanitize_range(p.time_sec, 0.0, 60.0, prev_t);
            let t = if i == 0 { 0.0 } else { raw_t.max(prev_t) };
            p.time_sec = t;
            p.level = sanitize_range(p.level, 0.0, 1.0, 0.0);
            p.tension = sanitize_range(p.tension, -1.0, 1.0, 0.0);
            prev_t = t;
        }
        let max_idx = (count - 1) as u8;
        let mut ls = self.loop_start_idx.min(max_idx);
        let mut le = self.loop_end_idx.min(max_idx);
        if le <= ls {
            ls = 0;
            le = max_idx;
        }
        self.loop_start_idx = ls;
        self.loop_end_idx = le;
        self.release_idx = self.release_idx.min(max_idx);
        self.depth = sanitize_range(self.depth, -2.0, 2.0, 1.0);
        self
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum OversampleFactor {
    X1,
    X2,
    X4,
}

impl OversampleFactor {
    pub const fn factor(self) -> usize {
        match self {
            Self::X1 => 1,
            Self::X2 => 2,
            Self::X4 => 4,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct FmAdditiveCompiledPlan {
    pub oversample: OversampleFactor,
    pub polyphony_limit: u8,
    pub master_gain_db: f32,
    pub tempo_bpm: f32,
    pub operators: [FmOperatorPlan; FM_OPERATOR_COUNT],
    pub matrix: FmRoutingMatrixPlan,
    pub additive: AdditiveHarmonicPlan,
    pub mseg_channels: [MsegChannelPlan; MSEG_CHANNEL_COUNT],
    pub nyquist_rolloff_hz: f32,
    pub plan_hash_fnv1a64: u64,
}

impl Default for FmAdditiveCompiledPlan {
    fn default() -> Self {
        let mut operators = [FmOperatorPlan::default(); FM_OPERATOR_COUNT];
        operators[0].enabled = true;
        let mut mseg_channels = [MsegChannelPlan::default(); MSEG_CHANNEL_COUNT];
        mseg_channels[0].enabled = true;
        mseg_channels[0].target = MsegTarget::MasterGain;
        mseg_channels[0].depth = 1.0;
        Self {
            oversample: OversampleFactor::X1,
            polyphony_limit: FM_MAX_VOICES as u8,
            master_gain_db: -3.0,
            tempo_bpm: 120.0,
            operators,
            matrix: FmRoutingMatrixPlan::default(),
            additive: AdditiveHarmonicPlan::default(),
            mseg_channels,
            nyquist_rolloff_hz: 21600.0,
            plan_hash_fnv1a64: 0,
        }
    }
}

impl FmAdditiveCompiledPlan {
    pub fn sanitized(&self) -> Self {
        let mut operators = self.operators;
        for op in &mut operators {
            *op = op.sanitized();
        }
        let mut mseg_channels = self.mseg_channels;
        for ch in &mut mseg_channels {
            *ch = ch.sanitized();
        }
        Self {
            oversample: self.oversample,
            polyphony_limit: self.polyphony_limit.clamp(1, FM_MAX_VOICES as u8),
            master_gain_db: sanitize_range(self.master_gain_db, -60.0, 12.0, -3.0),
            tempo_bpm: sanitize_range(self.tempo_bpm, 20.0, 300.0, 120.0),
            operators,
            matrix: self.matrix.sanitized(),
            additive: self.additive.sanitized(),
            mseg_channels,
            nyquist_rolloff_hz: sanitize_range(self.nyquist_rolloff_hz, 1000.0, 96000.0, 21600.0),
            plan_hash_fnv1a64: self.plan_hash_fnv1a64,
        }
    }
}

#[inline]
pub fn sanitize_range(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

#[inline]
pub fn sanitize_unit_wrap(value: f32) -> f32 {
    if value.is_finite() {
        value.rem_euclid(1.0)
    } else {
        0.0
    }
}
