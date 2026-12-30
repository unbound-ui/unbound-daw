use serde::{Deserialize, Serialize};

use crate::fm_harmonic_resynth_planner::error::FmHarmonicResynthError;

pub const FM_OPERATOR_COUNT: usize = 8;
pub const ADDITIVE_HARMONIC_COUNT: usize = 128;
pub const MSEG_CHANNEL_COUNT: usize = 8;
pub const MSEG_MAX_POINTS: usize = 32;
pub const FM_ADDITIVE_SCHEMA_VERSION: u32 = 1;

mod serde_f32_128 {
    use super::ADDITIVE_HARMONIC_COUNT;
    use serde::de::{SeqAccess, Visitor};
    use serde::ser::SerializeSeq;
    use serde::{Deserializer, Serializer};

    pub fn serialize<S>(
        values: &[f32; ADDITIVE_HARMONIC_COUNT],
        serializer: S,
    ) -> Result<S::Ok, S::Error>
    where
        S: Serializer,
    {
        let mut seq = serializer.serialize_seq(Some(ADDITIVE_HARMONIC_COUNT))?;
        for &v in values {
            seq.serialize_element(&v)?;
        }
        seq.end()
    }

    pub fn deserialize<'de, D>(deserializer: D) -> Result<[f32; ADDITIVE_HARMONIC_COUNT], D::Error>
    where
        D: Deserializer<'de>,
    {
        struct Array128Visitor;

        impl<'de> Visitor<'de> for Array128Visitor {
            type Value = [f32; ADDITIVE_HARMONIC_COUNT];

            fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                formatter.write_str("an array of 128 f32 values")
            }

            fn visit_seq<A>(self, mut seq: A) -> Result<Self::Value, A::Error>
            where
                A: SeqAccess<'de>,
            {
                let mut out = [0.0_f32; ADDITIVE_HARMONIC_COUNT];
                for (idx, slot) in out.iter_mut().enumerate() {
                    let Some(val) = seq.next_element::<f32>()? else {
                        return Err(serde::de::Error::invalid_length(idx, &self));
                    };
                    *slot = val;
                }
                Ok(out)
            }
        }

        deserializer.deserialize_seq(Array128Visitor)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlannerModulationMode {
    PhaseMod,
    ThruZeroLinearFm,
    RingMod,
}

impl PlannerModulationMode {
    pub const fn discriminant_u8(self) -> u8 {
        match self {
            Self::PhaseMod => 0,
            Self::ThruZeroLinearFm => 1,
            Self::RingMod => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlannerOperatorWaveform {
    Sine,
    BandlimitedSaw,
    BandlimitedSquare,
    Triangle,
    HalfSine,
    AbsSine,
    EvenHarmonicSine,
    OddHarmonicPulse,
}

impl PlannerOperatorWaveform {
    pub const fn discriminant_u8(self) -> u8 {
        match self {
            Self::Sine => 0,
            Self::BandlimitedSaw => 1,
            Self::BandlimitedSquare => 2,
            Self::Triangle => 3,
            Self::HalfSine => 4,
            Self::AbsSine => 5,
            Self::EvenHarmonicSine => 6,
            Self::OddHarmonicPulse => 7,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlannerOperatorFreqMode {
    Ratio,
    FixedHz,
}

impl PlannerOperatorFreqMode {
    pub const fn discriminant_u8(self) -> u8 {
        match self {
            Self::Ratio => 0,
            Self::FixedHz => 1,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlannerFmOperatorSpec {
    pub enabled: bool,
    pub waveform: PlannerOperatorWaveform,
    pub mod_mode: PlannerModulationMode,
    pub freq_mode: PlannerOperatorFreqMode,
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

impl Default for PlannerFmOperatorSpec {
    fn default() -> Self {
        Self {
            enabled: false,
            waveform: PlannerOperatorWaveform::Sine,
            mod_mode: PlannerModulationMode::PhaseMod,
            freq_mode: PlannerOperatorFreqMode::Ratio,
            ratio: 1.0,
            fixed_hz: 440.0,
            detune_cents: 0.0,
            phase_offset_norm: 0.0,
            output_level: 0.8,
            pan: 0.0,
            self_feedback: 0.0,
            feedback_damping: 0.5,
            velocity_sensitivity: 0.5,
            key_tracking: 1.0,
        }
    }
}

impl PlannerFmOperatorSpec {
    pub fn sanitize(&mut self) {
        self.ratio = clamp_finite(self.ratio, 0.0625, 32.0, 1.0);
        self.fixed_hz = clamp_finite(self.fixed_hz, 1.0, 20_000.0, 440.0);
        self.detune_cents = clamp_finite(self.detune_cents, -1200.0, 1200.0, 0.0);
        self.phase_offset_norm = wrap_unit_finite(self.phase_offset_norm);
        self.output_level = clamp_finite(self.output_level, 0.0, 2.0, 0.0);
        self.pan = clamp_finite(self.pan, -1.0, 1.0, 0.0);
        self.self_feedback = clamp_finite(self.self_feedback, -4.0, 4.0, 0.0);
        self.feedback_damping = clamp_finite(self.feedback_damping, 0.0, 1.0, 0.5);
        self.velocity_sensitivity = clamp_finite(self.velocity_sensitivity, 0.0, 1.0, 0.5);
        self.key_tracking = clamp_finite(self.key_tracking, 0.0, 2.0, 1.0);
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlannerFmRoutingMatrix {
    pub mod_depths: [[f32; FM_OPERATOR_COUNT]; FM_OPERATOR_COUNT],
    pub carrier_mix: [f32; FM_OPERATOR_COUNT],
}

impl Default for PlannerFmRoutingMatrix {
    fn default() -> Self {
        let mut carrier_mix = [0.0_f32; FM_OPERATOR_COUNT];
        carrier_mix[0] = 1.0;
        Self {
            mod_depths: [[0.0_f32; FM_OPERATOR_COUNT]; FM_OPERATOR_COUNT],
            carrier_mix,
        }
    }
}

impl PlannerFmRoutingMatrix {
    pub fn sanitize(&mut self) {
        for row in &mut self.mod_depths {
            for cell in row.iter_mut() {
                *cell = clamp_finite(*cell, -4.0, 4.0, 0.0);
            }
        }
        for gain in &mut self.carrier_mix {
            *gain = clamp_finite(*gain, 0.0, 2.0, 0.0);
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlannerAdditiveHarmonicTemplate {
    pub enabled: bool,
    pub mix_level: f32,
    #[serde(with = "serde_f32_128")]
    pub amplitudes: [f32; ADDITIVE_HARMONIC_COUNT],
    #[serde(with = "serde_f32_128")]
    pub phases_norm: [f32; ADDITIVE_HARMONIC_COUNT],
    pub prism_amount: f32,
    pub inharmonicity: f32,
    pub formant_shift_semitones: f32,
    pub formant_q: f32,
    pub tilt_db_per_oct: f32,
    pub odd_even_balance: f32,
}

impl Default for PlannerAdditiveHarmonicTemplate {
    fn default() -> Self {
        let mut amplitudes = [0.0_f32; ADDITIVE_HARMONIC_COUNT];
        amplitudes[0] = 1.0;
        Self {
            enabled: false,
            mix_level: 0.0,
            amplitudes,
            phases_norm: [0.0_f32; ADDITIVE_HARMONIC_COUNT],
            prism_amount: 0.0,
            inharmonicity: 0.0,
            formant_shift_semitones: 0.0,
            formant_q: 2.0,
            tilt_db_per_oct: 0.0,
            odd_even_balance: 0.0,
        }
    }
}

impl PlannerAdditiveHarmonicTemplate {
    pub fn sanitize(&mut self) {
        self.mix_level = clamp_finite(self.mix_level, 0.0, 2.0, 0.0);
        for amp in &mut self.amplitudes {
            *amp = clamp_finite(*amp, 0.0, 1.0, 0.0);
        }
        for phase in &mut self.phases_norm {
            *phase = wrap_unit_finite(*phase);
        }
        self.prism_amount = clamp_finite(self.prism_amount, -1.0, 1.0, 0.0);
        self.inharmonicity = clamp_finite(self.inharmonicity, 0.0, 1.0, 0.0);
        self.formant_shift_semitones = clamp_finite(self.formant_shift_semitones, -24.0, 24.0, 0.0);
        self.formant_q = clamp_finite(self.formant_q, 0.25, 16.0, 2.0);
        self.tilt_db_per_oct = clamp_finite(self.tilt_db_per_oct, -18.0, 18.0, 0.0);
        self.odd_even_balance = clamp_finite(self.odd_even_balance, -1.0, 1.0, 0.0);
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlannerMsegLoopMode {
    OneShot,
    SustainLoop,
    FreeLoop,
}

impl PlannerMsegLoopMode {
    pub const fn discriminant_u8(self) -> u8 {
        match self {
            Self::OneShot => 0,
            Self::SustainLoop => 1,
            Self::FreeLoop => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlannerMsegPoint {
    pub time_sec: f32,
    pub level: f32,
    pub tension: f32,
}

impl Default for PlannerMsegPoint {
    fn default() -> Self {
        Self {
            time_sec: 0.0,
            level: 0.0,
            tension: 0.0,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlannerMsegTarget {
    OperatorLevel(u8),
    OperatorPitch(u8),
    MatrixDepth { src: u8, dst: u8 },
    AdditiveMix,
    HarmonicPrism,
    FormantShift,
    MasterGain,
}

impl PlannerMsegTarget {
    pub fn sanitize(&mut self) {
        let max_op = (FM_OPERATOR_COUNT - 1) as u8;
        match self {
            Self::OperatorLevel(op) | Self::OperatorPitch(op) => {
                if *op > max_op {
                    *op = max_op;
                }
            }
            Self::MatrixDepth { src, dst } => {
                if *src > max_op {
                    *src = max_op;
                }
                if *dst > max_op {
                    *dst = max_op;
                }
            }
            Self::AdditiveMix | Self::HarmonicPrism | Self::FormantShift | Self::MasterGain => {}
        }
    }

    pub const fn encode_bytes(self) -> [u8; 3] {
        match self {
            Self::OperatorLevel(op) => [0, op, 0],
            Self::OperatorPitch(op) => [1, op, 0],
            Self::MatrixDepth { src, dst } => [2, src, dst],
            Self::AdditiveMix => [3, 0, 0],
            Self::HarmonicPrism => [4, 0, 0],
            Self::FormantShift => [5, 0, 0],
            Self::MasterGain => [6, 0, 0],
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlannerMsegChannelSpec {
    pub enabled: bool,
    pub loop_mode: PlannerMsegLoopMode,
    pub tempo_sync: bool,
    pub point_count: u8,
    pub loop_start_idx: u8,
    pub loop_end_idx: u8,
    pub release_idx: u8,
    pub points: [PlannerMsegPoint; MSEG_MAX_POINTS],
    pub target: PlannerMsegTarget,
    pub depth: f32,
}

impl Default for PlannerMsegChannelSpec {
    fn default() -> Self {
        let mut points = [PlannerMsegPoint::default(); MSEG_MAX_POINTS];
        points[0] = PlannerMsegPoint {
            time_sec: 0.0,
            level: 0.0,
            tension: 0.0,
        };
        points[1] = PlannerMsegPoint {
            time_sec: 0.01,
            level: 1.0,
            tension: -0.2,
        };
        points[2] = PlannerMsegPoint {
            time_sec: 0.4,
            level: 0.7,
            tension: 0.1,
        };
        points[3] = PlannerMsegPoint {
            time_sec: 0.9,
            level: 0.0,
            tension: 0.2,
        };
        Self {
            enabled: false,
            loop_mode: PlannerMsegLoopMode::OneShot,
            tempo_sync: false,
            point_count: 4,
            loop_start_idx: 1,
            loop_end_idx: 2,
            release_idx: 2,
            points,
            target: PlannerMsegTarget::MasterGain,
            depth: 1.0,
        }
    }
}

impl PlannerMsegChannelSpec {
    pub fn sanitize(&mut self) {
        let count = (self.point_count as usize).clamp(2, MSEG_MAX_POINTS);
        self.point_count = count as u8;
        let max_idx = (count - 1) as u8;
        self.loop_start_idx = self.loop_start_idx.min(max_idx);
        self.loop_end_idx = self.loop_end_idx.max(self.loop_start_idx).min(max_idx);
        self.release_idx = self.release_idx.min(max_idx);
        self.target.sanitize();
        self.depth = clamp_finite(self.depth, -2.0, 2.0, 0.0);

        let mut prev_t = 0.0_f32;
        for (idx, pt) in self.points.iter_mut().enumerate() {
            pt.level = clamp_finite(pt.level, 0.0, 1.0, 0.0);
            pt.tension = clamp_finite(pt.tension, -1.0, 1.0, 0.0);
            if idx == 0 {
                pt.time_sec = 0.0;
                prev_t = 0.0;
            } else if idx < count {
                let raw_t = clamp_finite(pt.time_sec, 0.0, 60.0, prev_t);
                pt.time_sec = raw_t.max(prev_t);
                prev_t = pt.time_sec;
            } else {
                pt.time_sec = clamp_finite(pt.time_sec, 0.0, 60.0, prev_t).max(prev_t);
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum PlannerOversampleFactor {
    X1,
    X2,
    X4,
}

impl PlannerOversampleFactor {
    pub const fn discriminant_u8(self) -> u8 {
        match self {
            Self::X1 => 0,
            Self::X2 => 1,
            Self::X4 => 2,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct PlannerFmPatch {
    pub schema_version: u32,
    pub patch_id: String,
    pub patch_name: String,
    pub category: String,
    pub oversample: PlannerOversampleFactor,
    pub polyphony_limit: u8,
    pub master_gain_db: f32,
    pub operators: [PlannerFmOperatorSpec; FM_OPERATOR_COUNT],
    pub matrix: PlannerFmRoutingMatrix,
    pub additive: PlannerAdditiveHarmonicTemplate,
    pub mseg_channels: [PlannerMsegChannelSpec; MSEG_CHANNEL_COUNT],
    pub morph_position: f32,
}

impl Default for PlannerFmPatch {
    fn default() -> Self {
        let mut operators = [PlannerFmOperatorSpec::default(); FM_OPERATOR_COUNT];
        operators[0].enabled = true;
        let mut mseg_channels = std::array::from_fn(|idx| PlannerMsegChannelSpec {
            target: PlannerMsegTarget::OperatorLevel(idx as u8),
            ..Default::default()
        });
        mseg_channels[0].enabled = true;
        Self {
            schema_version: FM_ADDITIVE_SCHEMA_VERSION,
            patch_id: String::from("fm_default_init"),
            patch_name: String::from("默认初始化音色"),
            category: String::from("电钢琴"),
            oversample: PlannerOversampleFactor::X2,
            polyphony_limit: 16,
            master_gain_db: -3.0,
            operators,
            matrix: PlannerFmRoutingMatrix::default(),
            additive: PlannerAdditiveHarmonicTemplate::default(),
            mseg_channels,
            morph_position: 0.0,
        }
    }
}

impl PlannerFmPatch {
    pub fn sanitize(&mut self) {
        self.schema_version = FM_ADDITIVE_SCHEMA_VERSION;
        if self.patch_id.trim().is_empty() {
            self.patch_id = String::from("fm_unnamed_patch");
        }
        if self.patch_name.trim().is_empty() {
            self.patch_name = String::from("未命名音色");
        }
        if self.category.trim().is_empty() {
            self.category = String::from("未分类");
        }
        self.polyphony_limit = self.polyphony_limit.clamp(1, 32);
        self.master_gain_db = clamp_finite(self.master_gain_db, -60.0, 12.0, -3.0);
        for op in &mut self.operators {
            op.sanitize();
        }
        self.matrix.sanitize();
        self.additive.sanitize();
        for ch in &mut self.mseg_channels {
            ch.sanitize();
        }
        self.morph_position = clamp_finite(self.morph_position, 0.0, 1.0, 0.0);
    }

    pub fn sanitized(&self) -> Self {
        let mut copy = self.clone();
        copy.sanitize();
        copy
    }

    pub fn validate(&self) -> Result<(), FmHarmonicResynthError> {
        if self.patch_id.trim().is_empty() {
            return Err(FmHarmonicResynthError::EmptyPatchId);
        }
        if self.patch_name.trim().is_empty() {
            return Err(FmHarmonicResynthError::EmptyPatchName);
        }
        if self.category.trim().is_empty() {
            return Err(FmHarmonicResynthError::EmptyPatchCategory);
        }
        if !self.master_gain_db.is_finite() {
            return Err(FmHarmonicResynthError::NonFiniteParameter("master_gain_db"));
        }
        if !self.morph_position.is_finite() {
            return Err(FmHarmonicResynthError::NonFiniteParameter("morph_position"));
        }
        for op in &self.operators {
            if !op.ratio.is_finite()
                || !op.fixed_hz.is_finite()
                || !op.detune_cents.is_finite()
                || !op.phase_offset_norm.is_finite()
                || !op.output_level.is_finite()
                || !op.pan.is_finite()
                || !op.self_feedback.is_finite()
                || !op.feedback_damping.is_finite()
                || !op.velocity_sensitivity.is_finite()
                || !op.key_tracking.is_finite()
            {
                return Err(FmHarmonicResynthError::NonFiniteParameter("operators"));
            }
        }
        for row in &self.matrix.mod_depths {
            for &cell in row {
                if !cell.is_finite() {
                    return Err(FmHarmonicResynthError::NonFiniteParameter(
                        "matrix.mod_depths",
                    ));
                }
            }
        }
        for &gain in &self.matrix.carrier_mix {
            if !gain.is_finite() {
                return Err(FmHarmonicResynthError::NonFiniteParameter(
                    "matrix.carrier_mix",
                ));
            }
        }
        if !self.additive.mix_level.is_finite()
            || !self.additive.prism_amount.is_finite()
            || !self.additive.inharmonicity.is_finite()
            || !self.additive.formant_shift_semitones.is_finite()
            || !self.additive.formant_q.is_finite()
            || !self.additive.tilt_db_per_oct.is_finite()
            || !self.additive.odd_even_balance.is_finite()
        {
            return Err(FmHarmonicResynthError::NonFiniteParameter("additive"));
        }
        for (&a, &p) in self
            .additive
            .amplitudes
            .iter()
            .zip(self.additive.phases_norm.iter())
        {
            if !a.is_finite() || !p.is_finite() {
                return Err(FmHarmonicResynthError::NonFiniteParameter(
                    "additive.harmonics",
                ));
            }
        }
        for (idx, ch) in self.mseg_channels.iter().enumerate() {
            if ch.point_count < 2 || (ch.point_count as usize) > MSEG_MAX_POINTS {
                return Err(FmHarmonicResynthError::InvalidMsegPointCount {
                    channel: idx,
                    count: ch.point_count,
                });
            }
            if !ch.depth.is_finite() {
                return Err(FmHarmonicResynthError::NonFiniteParameter("mseg.depth"));
            }
            for pt in &ch.points {
                if !pt.time_sec.is_finite() || !pt.level.is_finite() || !pt.tension.is_finite() {
                    return Err(FmHarmonicResynthError::NonFiniteParameter("mseg.points"));
                }
            }
        }
        Ok(())
    }
}

pub(crate) fn clamp_finite(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback.clamp(min, max)
    }
}

pub(crate) fn wrap_unit_finite(value: f32) -> f32 {
    if !value.is_finite() {
        return 0.0;
    }
    let wrapped = value.rem_euclid(1.0);
    if wrapped >= 1.0 || !wrapped.is_finite() {
        0.0
    } else {
        wrapped
    }
}
