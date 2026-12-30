#[cfg(test)]
mod tests;

use std::collections::BTreeMap;
use std::f64::consts::TAU;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const WAVETABLE_BANK_EXTENSION_KEY: &str = "wavetable_bank_v1";
pub const WAVETABLE_BANK_SCHEMA_VERSION: u32 = 1;
pub const WAVETABLE_FRAME_COUNT_MIN: usize = 1;
pub const WAVETABLE_FRAME_COUNT_MAX: usize = 256;
pub const WAVETABLE_DEFAULT_FRAME_COUNT: usize = 16;
pub const WAVETABLE_FRAME_SAMPLES_MIN: usize = 64;
pub const WAVETABLE_FRAME_SAMPLES_MAX: usize = 4096;
pub const WAVETABLE_DEFAULT_FRAME_SAMPLES: usize = 2048;
pub const WAVETABLE_MORPH_MIN: f64 = 0.0;
pub const WAVETABLE_MORPH_MAX: f64 = 1.0;
pub const WAVETABLE_SAMPLE_MIN: f64 = -1.0;
pub const WAVETABLE_SAMPLE_MAX: f64 = 1.0;
pub const WAVETABLE_PHASE_MIN: f64 = 0.0;
pub const WAVETABLE_PHASE_MAX: f64 = 1.0;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Error)]
pub enum WavetableBankError {
    #[error("不支持的波表库架构版本：当前 {found}，期望 {expected}")]
    UnsupportedSchemaVersion { found: u32, expected: u32 },
    #[error("必填文本字段为空：{field}")]
    EmptyField { field: &'static str },
    #[error("波表帧数超出合法范围：当前 {found}，允许 [{min}, {max}]")]
    InvalidFrameCount {
        found: usize,
        min: usize,
        max: usize,
    },
    #[error("波表每帧采样点数非法：当前 {found}，允许 [{min}, {max}] 且必须为 2 的整数次幂")]
    InvalidFrameSamplesSpec {
        found: usize,
        min: usize,
        max: usize,
    },
    #[error("第 {frame_index} 帧采样点数不匹配：当前 {found}，期望 {expected}")]
    InvalidSampleCount {
        frame_index: usize,
        found: usize,
        expected: usize,
    },
    #[error("波表帧索引不连续：期望 {expected}，实际 {found}")]
    NonContiguousFrameIndex { expected: usize, found: usize },
    #[error("波表帧索引越界：索引 {index}，总帧数 {count}")]
    FrameIndexOutOfBounds { index: usize, count: usize },
    #[error("参数存在非有限浮点值：{field}")]
    NonFiniteValue { field: String },
    #[error("参数超出合法闭区间：{field}={value}，允许 [{min}, {max}]")]
    OutOfRange {
        field: String,
        value: f64,
        min: f64,
        max: f64,
    },
    #[error("波表库序列化失败：{0}")]
    Serialization(String),
    #[error("波表库反序列化失败：{0}")]
    Deserialization(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize, Default)]
#[serde(rename_all = "snake_case")]
pub enum FrameInterpolationMode {
    Step,
    #[default]
    Linear,
    Cubic,
}

impl FrameInterpolationMode {
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Step => "阶跃保持",
            Self::Linear => "线性插值",
            Self::Cubic => "三次插值",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WavetableBankSpec {
    pub frame_count: usize,
    pub samples_per_frame: usize,
}

impl WavetableBankSpec {
    pub const fn new(frame_count: usize, samples_per_frame: usize) -> Self {
        Self {
            frame_count,
            samples_per_frame,
        }
    }

    pub fn validate(&self) -> Result<(), WavetableBankError> {
        if self.frame_count < WAVETABLE_FRAME_COUNT_MIN
            || self.frame_count > WAVETABLE_FRAME_COUNT_MAX
        {
            return Err(WavetableBankError::InvalidFrameCount {
                found: self.frame_count,
                min: WAVETABLE_FRAME_COUNT_MIN,
                max: WAVETABLE_FRAME_COUNT_MAX,
            });
        }
        if self.samples_per_frame < WAVETABLE_FRAME_SAMPLES_MIN
            || self.samples_per_frame > WAVETABLE_FRAME_SAMPLES_MAX
            || !self.samples_per_frame.is_power_of_two()
        {
            return Err(WavetableBankError::InvalidFrameSamplesSpec {
                found: self.samples_per_frame,
                min: WAVETABLE_FRAME_SAMPLES_MIN,
                max: WAVETABLE_FRAME_SAMPLES_MAX,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WavetableMorphParams {
    pub morph_position: f64,
    pub interpolation: FrameInterpolationMode,
    pub phase_offset: f64,
}

impl WavetableMorphParams {
    pub const fn new(
        morph_position: f64,
        interpolation: FrameInterpolationMode,
        phase_offset: f64,
    ) -> Self {
        Self {
            morph_position,
            interpolation,
            phase_offset,
        }
    }

    pub const fn default_params() -> Self {
        Self {
            morph_position: WAVETABLE_MORPH_MIN,
            interpolation: FrameInterpolationMode::Linear,
            phase_offset: WAVETABLE_PHASE_MIN,
        }
    }

    pub fn validate(&self) -> Result<(), WavetableBankError> {
        validate_finite_in_range(
            "morph.morph_position",
            self.morph_position,
            WAVETABLE_MORPH_MIN,
            WAVETABLE_MORPH_MAX,
        )?;
        validate_finite_in_range(
            "morph.phase_offset",
            self.phase_offset,
            WAVETABLE_PHASE_MIN,
            WAVETABLE_PHASE_MAX,
        )?;
        Ok(())
    }

    pub fn sanitized(&self) -> Self {
        Self {
            morph_position: clamp_morph_position(self.morph_position),
            interpolation: self.interpolation,
            phase_offset: sanitize_finite_in_range(
                self.phase_offset,
                WAVETABLE_PHASE_MIN,
                WAVETABLE_PHASE_MIN,
                WAVETABLE_PHASE_MAX,
            ),
        }
    }
}

impl Default for WavetableMorphParams {
    fn default() -> Self {
        Self::default_params()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WavetableFrame {
    pub index: usize,
    pub label: String,
    pub samples: Vec<f64>,
}

impl WavetableFrame {
    pub fn new(
        index: usize,
        label: impl Into<String>,
        samples: Vec<f64>,
    ) -> Result<Self, WavetableBankError> {
        let frame = Self {
            index,
            label: label.into().trim().to_owned(),
            samples,
        };
        if frame.label.is_empty() {
            return Err(WavetableBankError::EmptyField {
                field: "frame.label",
            });
        }
        Ok(frame)
    }

    pub fn validate(
        &self,
        expected_index: usize,
        expected_samples: usize,
    ) -> Result<(), WavetableBankError> {
        if self.index != expected_index {
            return Err(WavetableBankError::NonContiguousFrameIndex {
                expected: expected_index,
                found: self.index,
            });
        }
        if self.label.trim().is_empty() {
            return Err(WavetableBankError::EmptyField {
                field: "frame.label",
            });
        }
        if self.samples.len() != expected_samples {
            return Err(WavetableBankError::InvalidSampleCount {
                frame_index: self.index,
                found: self.samples.len(),
                expected: expected_samples,
            });
        }
        for (sample_idx, value) in self.samples.iter().copied().enumerate() {
            if !value.is_finite() {
                return Err(WavetableBankError::NonFiniteValue {
                    field: format!("frames[{expected_index}].samples[{sample_idx}]"),
                });
            }
            if !(WAVETABLE_SAMPLE_MIN..=WAVETABLE_SAMPLE_MAX).contains(&value) {
                return Err(WavetableBankError::OutOfRange {
                    field: format!("frames[{expected_index}].samples[{sample_idx}]"),
                    value,
                    min: WAVETABLE_SAMPLE_MIN,
                    max: WAVETABLE_SAMPLE_MAX,
                });
            }
        }
        Ok(())
    }

    pub fn sanitized(&self) -> Self {
        let samples = self
            .samples
            .iter()
            .copied()
            .map(|v| {
                sanitize_finite_in_range(v, 0.0, WAVETABLE_SAMPLE_MIN, WAVETABLE_SAMPLE_MAX)
            })
            .collect();
        Self {
            index: self.index,
            label: self.label.trim().to_owned(),
            samples,
        }
    }

    pub fn sample_at_phase_linear(&self, normalized_phase: f64) -> f64 {
        let len = self.samples.len();
        if len == 0 {
            return 0.0;
        }
        let phase = wrap_unit_phase(normalized_phase);
        let scaled = phase * (len as f64);
        let base_idx = (scaled.floor() as usize) % len;
        let next_idx = (base_idx + 1) % len;
        let frac = scaled - scaled.floor();
        let a = match self.samples.get(base_idx) {
            Some(v) => *v,
            None => 0.0,
        };
        let b = match self.samples.get(next_idx) {
            Some(v) => *v,
            None => 0.0,
        };
        canonical_f64(a + (b - a) * frac)
    }

    pub fn peak_abs(&self) -> f64 {
        self.samples
            .iter()
            .copied()
            .filter(|v| v.is_finite())
            .fold(0.0_f64, |acc, v| acc.max(v.abs()))
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WavetableBankModel {
    pub schema_version: u32,
    pub bank_id: String,
    pub name: String,
    pub spec: WavetableBankSpec,
    pub morph: WavetableMorphParams,
    pub frames: Vec<WavetableFrame>,
    pub metadata: BTreeMap<String, String>,
}

impl WavetableBankModel {
    pub fn new(
        bank_id: impl Into<String>,
        name: impl Into<String>,
        spec: WavetableBankSpec,
        frames: Vec<WavetableFrame>,
        morph: WavetableMorphParams,
    ) -> Result<Self, WavetableBankError> {
        let model = Self {
            schema_version: WAVETABLE_BANK_SCHEMA_VERSION,
            bank_id: bank_id.into().trim().to_owned(),
            name: name.into().trim().to_owned(),
            spec,
            morph: morph.sanitized(),
            frames,
            metadata: BTreeMap::new(),
        };
        model.validate()?;
        Ok(model.sanitized())
    }

    pub fn basic_sine_to_saw(
        bank_id: impl Into<String>,
        name: impl Into<String>,
        frame_count: usize,
        samples_per_frame: usize,
    ) -> Result<Self, WavetableBankError> {
        let spec = WavetableBankSpec::new(frame_count, samples_per_frame);
        spec.validate()?;
        let denom = if frame_count > 1 {
            (frame_count - 1) as f64
        } else {
            1.0
        };
        let mut frames = Vec::with_capacity(frame_count);
        for frame_idx in 0..frame_count {
            let blend = (frame_idx as f64) / denom;
            let mut samples = Vec::with_capacity(samples_per_frame);
            for sample_idx in 0..samples_per_frame {
                let phase = (sample_idx as f64) / (samples_per_frame as f64);
                let sine = (TAU * phase).sin();
                let saw = 2.0 * phase - 1.0;
                let mixed = sine * (1.0 - blend) + saw * blend;
                samples.push(sanitize_finite_in_range(
                    mixed,
                    0.0,
                    WAVETABLE_SAMPLE_MIN,
                    WAVETABLE_SAMPLE_MAX,
                ));
            }
            let frame = WavetableFrame::new(
                frame_idx,
                format!("帧-{frame_idx:03}"),
                samples,
            )?;
            frames.push(frame);
        }
        Self::new(
            bank_id,
            name,
            spec,
            frames,
            WavetableMorphParams::default_params(),
        )
    }

    pub fn validate(&self) -> Result<(), WavetableBankError> {
        if self.schema_version != WAVETABLE_BANK_SCHEMA_VERSION {
            return Err(WavetableBankError::UnsupportedSchemaVersion {
                found: self.schema_version,
                expected: WAVETABLE_BANK_SCHEMA_VERSION,
            });
        }
        if self.bank_id.trim().is_empty() {
            return Err(WavetableBankError::EmptyField { field: "bank_id" });
        }
        if self.name.trim().is_empty() {
            return Err(WavetableBankError::EmptyField { field: "name" });
        }
        self.spec.validate()?;
        self.morph.validate()?;
        if self.frames.len() != self.spec.frame_count {
            return Err(WavetableBankError::InvalidFrameCount {
                found: self.frames.len(),
                min: self.spec.frame_count,
                max: self.spec.frame_count,
            });
        }
        for (expected_idx, frame) in self.frames.iter().enumerate() {
            frame.validate(expected_idx, self.spec.samples_per_frame)?;
        }
        for key in self.metadata.keys() {
            if key.trim().is_empty() {
                return Err(WavetableBankError::EmptyField {
                    field: "metadata.key",
                });
            }
        }
        Ok(())
    }

    pub fn sanitized(&self) -> Self {
        let frames = self.frames.iter().map(WavetableFrame::sanitized).collect();
        let metadata = self
            .metadata
            .iter()
            .map(|(k, v)| (k.trim().to_owned(), v.trim().to_owned()))
            .collect();
        Self {
            schema_version: self.schema_version,
            bank_id: self.bank_id.trim().to_owned(),
            name: self.name.trim().to_owned(),
            spec: self.spec.clone(),
            morph: self.morph.sanitized(),
            frames,
            metadata,
        }
    }

    pub fn set_morph_position(&mut self, position: f64) {
        self.morph.morph_position = clamp_morph_position(position);
    }

    pub fn frame(&self, index: usize) -> Result<&WavetableFrame, WavetableBankError> {
        self.frames
            .get(index)
            .ok_or(WavetableBankError::FrameIndexOutOfBounds {
                index,
                count: self.frames.len(),
            })
    }

    pub fn morph_frame_weights(&self, morph_position: f64) -> (usize, usize, f64) {
        let count = self.frames.len();
        if count <= 1 {
            return (0, 0, 0.0);
        }
        let clamped = clamp_morph_position(morph_position);
        let scaled = clamped * ((count - 1) as f64);
        let idx_a = (scaled.floor() as usize).min(count - 1);
        let idx_b = (idx_a + 1).min(count - 1);
        let frac = canonical_f64((scaled - (idx_a as f64)).clamp(0.0, 1.0));
        (idx_a, idx_b, frac)
    }

    pub fn sample_morphed(
        &self,
        normalized_phase: f64,
        morph_position: f64,
        mode: FrameInterpolationMode,
    ) -> Result<f64, WavetableBankError> {
        let count = self.frames.len();
        if count == 0 {
            return Err(WavetableBankError::InvalidFrameCount {
                found: 0,
                min: WAVETABLE_FRAME_COUNT_MIN,
                max: WAVETABLE_FRAME_COUNT_MAX,
            });
        }
        let phase = wrap_unit_phase(normalized_phase + self.morph.phase_offset);
        let (idx_a, idx_b, frac) = self.morph_frame_weights(morph_position);
        let s_a = self.frame(idx_a)?.sample_at_phase_linear(phase);
        let sample = match mode {
            FrameInterpolationMode::Step => {
                if frac >= 0.5 {
                    self.frame(idx_b)?.sample_at_phase_linear(phase)
                } else {
                    s_a
                }
            }
            FrameInterpolationMode::Linear => {
                let s_b = self.frame(idx_b)?.sample_at_phase_linear(phase);
                s_a + (s_b - s_a) * frac
            }
            FrameInterpolationMode::Cubic => {
                let prev_idx = idx_a.saturating_sub(1);
                let next_idx = (idx_b + 1).min(count - 1);
                let y0 = self.frame(prev_idx)?.sample_at_phase_linear(phase);
                let y1 = s_a;
                let y2 = self.frame(idx_b)?.sample_at_phase_linear(phase);
                let y3 = self.frame(next_idx)?.sample_at_phase_linear(phase);
                catmull_rom(y0, y1, y2, y3, frac)
            }
        };
        Ok(sanitize_finite_in_range(
            sample,
            0.0,
            WAVETABLE_SAMPLE_MIN,
            WAVETABLE_SAMPLE_MAX,
        ))
    }

    pub fn interpolate_frame(
        &self,
        morph_position: f64,
        mode: FrameInterpolationMode,
    ) -> Result<Vec<f64>, WavetableBankError> {
        let len = self.spec.samples_per_frame;
        if self.frames.is_empty() {
            return Err(WavetableBankError::InvalidFrameCount {
                found: 0,
                min: WAVETABLE_FRAME_COUNT_MIN,
                max: WAVETABLE_FRAME_COUNT_MAX,
            });
        }
        let mut out = Vec::with_capacity(len);
        let denom = len as f64;
        for sample_idx in 0..len {
            let phase = (sample_idx as f64) / denom;
            out.push(self.sample_morphed(phase, morph_position, mode)?);
        }
        Ok(out)
    }

    pub fn to_canonical_json(&self) -> Result<String, WavetableBankError> {
        encode_bank_canonical_json(self)
    }

    pub fn from_json(raw: &str) -> Result<Self, WavetableBankError> {
        decode_bank_json(raw)
    }

    pub fn checksum_fnv1a64(&self) -> Result<u64, WavetableBankError> {
        hash_bank_fnv1a64(self)
    }

    pub fn checksum_hex(&self) -> Result<String, WavetableBankError> {
        let hash = self.checksum_fnv1a64()?;
        Ok(format!("{hash:016x}"))
    }
}

pub fn clamp_morph_position(value: f64) -> f64 {
    sanitize_finite_in_range(
        value,
        WAVETABLE_MORPH_MIN,
        WAVETABLE_MORPH_MIN,
        WAVETABLE_MORPH_MAX,
    )
}

pub fn encode_bank_canonical_json(bank: &WavetableBankModel) -> Result<String, WavetableBankError> {
    bank.validate()?;
    let canonical = bank.sanitized();
    serde_json::to_string(&canonical)
        .map_err(|err| WavetableBankError::Serialization(err.to_string()))
}

pub fn decode_bank_json(raw: &str) -> Result<WavetableBankModel, WavetableBankError> {
    let parsed: WavetableBankModel = serde_json::from_str(raw)
        .map_err(|err| WavetableBankError::Deserialization(err.to_string()))?;
    parsed.validate()?;
    Ok(parsed.sanitized())
}

pub fn hash_bank_fnv1a64(bank: &WavetableBankModel) -> Result<u64, WavetableBankError> {
    let json = encode_bank_canonical_json(bank)?;
    Ok(fnv1a_64(json.as_bytes()))
}

pub fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn canonical_f64(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn sanitize_finite_in_range(value: f64, fallback: f64, min: f64, max: f64) -> f64 {
    let finite = if value.is_finite() { value } else { fallback };
    canonical_f64(finite.clamp(min, max))
}

fn validate_finite_in_range(
    field: &str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<(), WavetableBankError> {
    if !value.is_finite() {
        return Err(WavetableBankError::NonFiniteValue {
            field: field.to_owned(),
        });
    }
    if value < min || value > max {
        return Err(WavetableBankError::OutOfRange {
            field: field.to_owned(),
            value,
            min,
            max,
        });
    }
    Ok(())
}

fn wrap_unit_phase(phase: f64) -> f64 {
    if !phase.is_finite() {
        return 0.0;
    }
    canonical_f64(phase.rem_euclid(1.0))
}

fn catmull_rom(y0: f64, y1: f64, y2: f64, y3: f64, t: f64) -> f64 {
    let t2 = t * t;
    let t3 = t2 * t;
    let a = 2.0 * y1;
    let b = -y0 + y2;
    let c = 2.0 * y0 - 5.0 * y1 + 4.0 * y2 - y3;
    let d = -y0 + 3.0 * y1 - 3.0 * y2 + y3;
    0.5 * (a + b * t + c * t2 + d * t3)
}
