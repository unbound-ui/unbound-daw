use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_SAMPLE_RATE_HZ: f64 = 8000.0;
const MAX_SAMPLE_RATE_HZ: f64 = 768_000.0;
const MIN_TEMPO_BPM: f64 = 20.0;
const MAX_TEMPO_BPM: f64 = 999.0;
const MIN_LFO_HZ: f64 = 0.01;
const MAX_LFO_HZ: f64 = 100.0;
const MIN_ATTACK_MS: f64 = 0.05;
const MAX_ATTACK_MS: f64 = 5000.0;
const MIN_RELEASE_MS: f64 = 1.0;
const MAX_RELEASE_MS: f64 = 10_000.0;
const MIN_THRESHOLD_DB: f64 = -96.0;
const MAX_THRESHOLD_DB: f64 = 12.0;
const MIN_GAIN_DB: f64 = -48.0;
const MAX_GAIN_DB: f64 = 48.0;
const MIN_HPF_HZ: f64 = 20.0;
const MAX_HPF_HZ: f64 = 2000.0;
const MAX_SMOOTHING_MS: f64 = 500.0;
const DB_FLOOR_LINEAR: f64 = 1e-6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ModulationFusionMode {
    Additive,
    Multiplicative,
    MaxDominant,
    SidechainDuckLfo,
    SidechainDriveLfo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    SawUp,
    SawDown,
    Square,
    SampleHold,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LfoSyncMode {
    FreeHz {
        rate_hz: f64,
    },
    TempoSynced {
        beat_division_numerator: u32,
        beat_division_denominator: u32,
    },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum LfoPhasePolarity {
    Bipolar,
    UnipolarPositive,
    UnipolarNegative,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SidechainChannelMode {
    MonoSum,
    PeakMax,
    LeftOnly,
    RightOnly,
    Mid,
    Side,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SidechainDetectorCurve {
    Linear,
    SoftKneeQuadratic,
    LogarithmicDb,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TargetParameterClampPolicy {
    Clamp,
    FoldBack,
    HoldLastValid,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ModulationLinkError {
    InvalidRange { field: String, reason: String },
    InvalidSampleRate { sample_rate_hz: f64 },
    InvalidTempoBpm { bpm: f64 },
    NonFiniteValue { field: String },
    LinkNotFound { link_id: u64 },
    DuplicateLinkId { link_id: u64 },
    CycleDetected { link_id: u64 },
    InvalidBeatDivision { numerator: u32, denominator: u32 },
    EmptyName { field: String },
}

impl fmt::Display for ModulationLinkError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRange { field, reason } => {
                write!(f, "字段“{field}”取值超出有效范围：{reason}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率 {sample_rate_hz} Hz 无效，必须在 {MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz 之间"
                )
            }
            Self::InvalidTempoBpm { bpm } => {
                write!(
                    f,
                    "速度 {bpm} BPM 无效，必须在 {MIN_TEMPO_BPM} 至 {MAX_TEMPO_BPM} BPM 之间"
                )
            }
            Self::NonFiniteValue { field } => {
                write!(f, "字段“{field}”包含非有限浮点数值（NaN 或无穷大）")
            }
            Self::LinkNotFound { link_id } => {
                write!(f, "未找到编号为 {link_id} 的参数调制链路")
            }
            Self::DuplicateLinkId { link_id } => {
                write!(f, "参数调制链路编号 {link_id} 已存在，无法重复注册")
            }
            Self::CycleDetected { link_id } => {
                write!(f, "参数调制链路 {link_id} 存在循环依赖，禁止注册")
            }
            Self::InvalidBeatDivision {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "节拍同步比例 {numerator}/{denominator} 无效，分子与分母均必须大于 0"
                )
            }
            Self::EmptyName { field } => {
                write!(f, "字段“{field}”不能为空字符串")
            }
        }
    }
}

impl Error for ModulationLinkError {}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoBaselineConfig {
    pub enabled: bool,
    pub waveform: LfoWaveform,
    pub sync_mode: LfoSyncMode,
    pub polarity: LfoPhasePolarity,
    pub phase_offset_cycles: f64,
    pub strength: f64,
    pub baseline_offset: f64,
    pub retrigger_on_transport_start: bool,
}

impl Default for LfoBaselineConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            waveform: LfoWaveform::Sine,
            sync_mode: LfoSyncMode::FreeHz { rate_hz: 1.0 },
            polarity: LfoPhasePolarity::Bipolar,
            phase_offset_cycles: 0.0,
            strength: 0.5,
            baseline_offset: 0.0,
            retrigger_on_transport_start: true,
        }
    }
}

impl LfoBaselineConfig {
    pub fn validate(&self) -> Result<(), ModulationLinkError> {
        ensure_finite(self.phase_offset_cycles, "lfo.phase_offset_cycles")?;
        ensure_finite(self.strength, "lfo.strength")?;
        ensure_finite(self.baseline_offset, "lfo.baseline_offset")?;
        if !(0.0..=1.0).contains(&self.phase_offset_cycles) {
            return Err(ModulationLinkError::InvalidRange {
                field: String::from("lfo.phase_offset_cycles"),
                reason: String::from("相位偏移必须在 0.0 至 1.0 之间"),
            });
        }
        if !(0.0..=1.0).contains(&self.strength) {
            return Err(ModulationLinkError::InvalidRange {
                field: String::from("lfo.strength"),
                reason: String::from("调制强度必须在 0.0 至 1.0 之间"),
            });
        }
        if !(-1.0..=1.0).contains(&self.baseline_offset) {
            return Err(ModulationLinkError::InvalidRange {
                field: String::from("lfo.baseline_offset"),
                reason: String::from("基线偏移必须在 -1.0 至 1.0 之间"),
            });
        }
        match self.sync_mode {
            LfoSyncMode::FreeHz { rate_hz } => {
                ensure_finite(rate_hz, "lfo.sync_mode.rate_hz")?;
                if !(MIN_LFO_HZ..=MAX_LFO_HZ).contains(&rate_hz) {
                    return Err(ModulationLinkError::InvalidRange {
                        field: String::from("lfo.sync_mode.rate_hz"),
                        reason: format!("自由频率必须在 {MIN_LFO_HZ} 至 {MAX_LFO_HZ} Hz 之间"),
                    });
                }
            }
            LfoSyncMode::TempoSynced {
                beat_division_numerator,
                beat_division_denominator,
            } => {
                if beat_division_numerator == 0 || beat_division_denominator == 0 {
                    return Err(ModulationLinkError::InvalidBeatDivision {
                        numerator: beat_division_numerator,
                        denominator: beat_division_denominator,
                    });
                }
            }
        }
        Ok(())
    }

    pub fn effective_rate_hz(&self, tempo_bpm: f64) -> Result<f64, ModulationLinkError> {
        ensure_valid_tempo(tempo_bpm)?;
        match self.sync_mode {
            LfoSyncMode::FreeHz { rate_hz } => {
                ensure_finite(rate_hz, "lfo.sync_mode.rate_hz")?;
                if !(MIN_LFO_HZ..=MAX_LFO_HZ).contains(&rate_hz) {
                    return Err(ModulationLinkError::InvalidRange {
                        field: String::from("lfo.sync_mode.rate_hz"),
                        reason: format!("自由频率必须在 {MIN_LFO_HZ} 至 {MAX_LFO_HZ} Hz 之间"),
                    });
                }
                Ok(rate_hz)
            }
            LfoSyncMode::TempoSynced {
                beat_division_numerator,
                beat_division_denominator,
            } => {
                if beat_division_numerator == 0 || beat_division_denominator == 0 {
                    return Err(ModulationLinkError::InvalidBeatDivision {
                        numerator: beat_division_numerator,
                        denominator: beat_division_denominator,
                    });
                }
                let beats_per_second = tempo_bpm / 60.0;
                let cycle_beats =
                    f64::from(beat_division_numerator) / f64::from(beat_division_denominator);
                Ok(beats_per_second / cycle_beats)
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AudioSidechainConfig {
    pub enabled: bool,
    pub source_bus_id: u64,
    pub channel_mode: SidechainChannelMode,
    pub detector_curve: SidechainDetectorCurve,
    pub attack_ms: f64,
    pub release_ms: f64,
    pub threshold_db: f64,
    pub gain_db: f64,
    pub direction: f64,
    pub min_envelope: f64,
    pub max_envelope: f64,
    pub high_pass_hz: Option<f64>,
}

impl Default for AudioSidechainConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            source_bus_id: 1,
            channel_mode: SidechainChannelMode::MonoSum,
            detector_curve: SidechainDetectorCurve::Linear,
            attack_ms: 5.0,
            release_ms: 80.0,
            threshold_db: -24.0,
            gain_db: 0.0,
            direction: 1.0,
            min_envelope: 0.0,
            max_envelope: 1.0,
            high_pass_hz: None,
        }
    }
}

impl AudioSidechainConfig {
    pub fn validate(&self) -> Result<(), ModulationLinkError> {
        ensure_finite(self.attack_ms, "sidechain.attack_ms")?;
        ensure_finite(self.release_ms, "sidechain.release_ms")?;
        ensure_finite(self.threshold_db, "sidechain.threshold_db")?;
        ensure_finite(self.gain_db, "sidechain.gain_db")?;
        ensure_finite(self.direction, "sidechain.direction")?;
        ensure_finite(self.min_envelope, "sidechain.min_envelope")?;
        ensure_finite(self.max_envelope, "sidechain.max_envelope")?;
        if !(MIN_ATTACK_MS..=MAX_ATTACK_MS).contains(&self.attack_ms) {
            return Err(ModulationLinkError::InvalidRange {
                field: String::from("sidechain.attack_ms"),
                reason: format!("启动时间必须在 {MIN_ATTACK_MS} 至 {MAX_ATTACK_MS} ms 之间"),
            });
        }
        if !(MIN_RELEASE_MS..=MAX_RELEASE_MS).contains(&self.release_ms) {
            return Err(ModulationLinkError::InvalidRange {
                field: String::from("sidechain.release_ms"),
                reason: format!("释放时间必须在 {MIN_RELEASE_MS} 至 {MAX_RELEASE_MS} ms 之间"),
            });
        }
        if !(MIN_THRESHOLD_DB..=MAX_THRESHOLD_DB).contains(&self.threshold_db) {
            return Err(ModulationLinkError::InvalidRange {
                field: String::from("sidechain.threshold_db"),
                reason: format!("检测阈值必须在 {MIN_THRESHOLD_DB} 至 {MAX_THRESHOLD_DB} dB 之间"),
            });
        }
        if !(MIN_GAIN_DB..=MAX_GAIN_DB).contains(&self.gain_db) {
            return Err(ModulationLinkError::InvalidRange {
                field: String::from("sidechain.gain_db"),
                reason: format!("侧链增益必须在 {MIN_GAIN_DB} 至 {MAX_GAIN_DB} dB 之间"),
            });
        }
        if !(-1.0..=1.0).contains(&self.direction) {
            return Err(ModulationLinkError::InvalidRange {
                field: String::from("sidechain.direction"),
                reason: String::from("侧链方向系数必须在 -1.0 至 1.0 之间"),
            });
        }
        if !(0.0..=1.0).contains(&self.min_envelope)
            || !(0.0..=1.0).contains(&self.max_envelope)
            || self.min_envelope > self.max_envelope
        {
            return Err(ModulationLinkError::InvalidRange {
                field: String::from("sidechain.min_envelope..=max_envelope"),
                reason: String::from("包络下限与上限必须位于 0.0 至 1.0 之间，且下限不高于上限"),
            });
        }
        if let Some(hpf_hz) = self.high_pass_hz {
            ensure_finite(hpf_hz, "sidechain.high_pass_hz")?;
            if !(MIN_HPF_HZ..=MAX_HPF_HZ).contains(&hpf_hz) {
                return Err(ModulationLinkError::InvalidRange {
                    field: String::from("sidechain.high_pass_hz"),
                    reason: format!("侧链高通截止频率必须在 {MIN_HPF_HZ} 至 {MAX_HPF_HZ} Hz 之间"),
                });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterModulationLinkSpec {
    pub link_id: u64,
    pub target_plugin_id: u64,
    pub target_parameter_id: u64,
    pub label: String,
    pub base_value_normalized: f64,
    pub fusion_mode: ModulationFusionMode,
    pub clamp_policy: TargetParameterClampPolicy,
    pub lfo: LfoBaselineConfig,
    pub sidechain: AudioSidechainConfig,
    pub smoothing_ms: f64,
    pub bypass: bool,
    pub priority_order: u32,
}

impl ParameterModulationLinkSpec {
    pub fn validate(&self) -> Result<(), ModulationLinkError> {
        if self.label.trim().is_empty() {
            return Err(ModulationLinkError::EmptyName {
                field: String::from("label"),
            });
        }
        ensure_finite(self.base_value_normalized, "base_value_normalized")?;
        if !(0.0..=1.0).contains(&self.base_value_normalized) {
            return Err(ModulationLinkError::InvalidRange {
                field: String::from("base_value_normalized"),
                reason: String::from("归一化基线值必须在 0.0 至 1.0 之间"),
            });
        }
        ensure_finite(self.smoothing_ms, "smoothing_ms")?;
        if !(0.0..=MAX_SMOOTHING_MS).contains(&self.smoothing_ms) {
            return Err(ModulationLinkError::InvalidRange {
                field: String::from("smoothing_ms"),
                reason: format!("输出平滑时间必须在 0.0 至 {MAX_SMOOTHING_MS} ms 之间"),
            });
        }
        self.lfo.validate()?;
        self.sidechain.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModulationSampleInput {
    pub sample_rate_hz: f64,
    pub tempo_bpm: f64,
    pub sample_position: u64,
    pub left_sample: f64,
    pub right_sample: f64,
    pub transport_retriggered: bool,
    pub base_value_override: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModulationEvaluationFrame {
    pub link_id: u64,
    pub lfo_raw: f64,
    pub lfo_weighted: f64,
    pub sidechain_envelope: f64,
    pub sidechain_weighted: f64,
    pub fused_raw: f64,
    pub output_normalized: f64,
    pub was_clamped: bool,
    pub bypassed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ParameterModulationRuntime {
    spec: ParameterModulationLinkSpec,
    lfo_phase_cycles: f64,
    envelope_state: f64,
    smoothed_output: f64,
    last_valid_output: f64,
    sample_hold_value: f64,
    last_wrap_counter: u64,
    hpf_prev_input: f64,
    hpf_prev_output: f64,
    processed_frames: u64,
}

impl ParameterModulationRuntime {
    pub fn new(spec: ParameterModulationLinkSpec) -> Result<Self, ModulationLinkError> {
        spec.validate()?;
        let base = spec.base_value_normalized;
        let phase = spec.lfo.phase_offset_cycles;
        Ok(Self {
            spec,
            lfo_phase_cycles: phase,
            envelope_state: 0.0,
            smoothed_output: base,
            last_valid_output: base,
            sample_hold_value: 0.0,
            last_wrap_counter: 0,
            hpf_prev_input: 0.0,
            hpf_prev_output: 0.0,
            processed_frames: 0,
        })
    }

    pub fn spec(&self) -> &ParameterModulationLinkSpec {
        &self.spec
    }

    pub fn processed_frames(&self) -> u64 {
        self.processed_frames
    }

    pub fn reset(&mut self) {
        self.lfo_phase_cycles = self.spec.lfo.phase_offset_cycles;
        self.envelope_state = 0.0;
        self.smoothed_output = self.spec.base_value_normalized;
        self.last_valid_output = self.spec.base_value_normalized;
        self.sample_hold_value = 0.0;
        self.last_wrap_counter = 0;
        self.hpf_prev_input = 0.0;
        self.hpf_prev_output = 0.0;
        self.processed_frames = 0;
    }

    pub fn update_spec(
        &mut self,
        spec: ParameterModulationLinkSpec,
    ) -> Result<(), ModulationLinkError> {
        spec.validate()?;
        self.spec = spec;
        Ok(())
    }

    pub fn process_sample(
        &mut self,
        input: &ModulationSampleInput,
    ) -> Result<ModulationEvaluationFrame, ModulationLinkError> {
        ensure_valid_sample_rate(input.sample_rate_hz)?;
        ensure_valid_tempo(input.tempo_bpm)?;
        ensure_finite(input.left_sample, "left_sample")?;
        ensure_finite(input.right_sample, "right_sample")?;

        let base_value = match input.base_value_override {
            Some(v) => {
                ensure_finite(v, "base_value_override")?;
                v.clamp(0.0, 1.0)
            }
            None => self.spec.base_value_normalized,
        };

        if self.spec.bypass {
            self.smoothed_output = base_value;
            self.last_valid_output = base_value;
            self.processed_frames = self.processed_frames.saturating_add(1);
            return Ok(ModulationEvaluationFrame {
                link_id: self.spec.link_id,
                lfo_raw: 0.0,
                lfo_weighted: 0.0,
                sidechain_envelope: self.envelope_state,
                sidechain_weighted: 0.0,
                fused_raw: base_value,
                output_normalized: base_value,
                was_clamped: false,
                bypassed: true,
            });
        }

        if input.transport_retriggered && self.spec.lfo.retrigger_on_transport_start {
            self.lfo_phase_cycles = self.spec.lfo.phase_offset_cycles;
            self.last_wrap_counter = 0;
        }

        let (lfo_raw, lfo_weighted) = if self.spec.lfo.enabled {
            let rate_hz = self.spec.lfo.effective_rate_hz(input.tempo_bpm)?;
            let phase_increment = rate_hz / input.sample_rate_hz;
            let raw = self.evaluate_lfo_waveform(self.lfo_phase_cycles, input.sample_position);
            let polarized = apply_lfo_polarity(raw, self.spec.lfo.polarity);
            let weighted = polarized * self.spec.lfo.strength + self.spec.lfo.baseline_offset;
            let next_phase = self.lfo_phase_cycles + phase_increment;
            if next_phase >= 1.0 {
                self.last_wrap_counter = self.last_wrap_counter.saturating_add(1);
            }
            self.lfo_phase_cycles = next_phase.rem_euclid(1.0);
            (polarized, weighted)
        } else {
            (0.0, self.spec.lfo.baseline_offset)
        };

        let (sidechain_envelope, sidechain_weighted) = if self.spec.sidechain.enabled {
            let detected_raw = select_sidechain_channel(
                self.spec.sidechain.channel_mode,
                input.left_sample,
                input.right_sample,
            );
            let filtered = self.apply_sidechain_hpf(detected_raw, input.sample_rate_hz);
            let abs_level = filtered.abs();
            let attack_coeff =
                time_ms_to_coeff(self.spec.sidechain.attack_ms, input.sample_rate_hz);
            let release_coeff =
                time_ms_to_coeff(self.spec.sidechain.release_ms, input.sample_rate_hz);
            let coeff = if abs_level > self.envelope_state {
                attack_coeff
            } else {
                release_coeff
            };
            self.envelope_state = coeff * self.envelope_state + (1.0 - coeff) * abs_level;
            let mapped = map_detector_curve(
                self.envelope_state,
                self.spec.sidechain.threshold_db,
                self.spec.sidechain.gain_db,
                self.spec.sidechain.detector_curve,
            );
            let bounded = mapped.clamp(
                self.spec.sidechain.min_envelope,
                self.spec.sidechain.max_envelope,
            );
            (bounded, bounded * self.spec.sidechain.direction)
        } else {
            (0.0, 0.0)
        };

        let fused_raw = fuse_modulation(
            self.spec.fusion_mode,
            base_value,
            lfo_weighted,
            sidechain_envelope,
            sidechain_weighted,
        );

        let (bounded_target, was_clamped) =
            apply_clamp_policy(self.spec.clamp_policy, fused_raw, self.last_valid_output);

        let smooth_coeff = time_ms_to_coeff(self.spec.smoothing_ms, input.sample_rate_hz);
        let output_normalized = if self.spec.smoothing_ms <= 0.0 {
            bounded_target
        } else {
            smooth_coeff * self.smoothed_output + (1.0 - smooth_coeff) * bounded_target
        }
        .clamp(0.0, 1.0);

        self.smoothed_output = output_normalized;
        self.last_valid_output = output_normalized;
        self.processed_frames = self.processed_frames.saturating_add(1);

        Ok(ModulationEvaluationFrame {
            link_id: self.spec.link_id,
            lfo_raw,
            lfo_weighted,
            sidechain_envelope,
            sidechain_weighted,
            fused_raw,
            output_normalized,
            was_clamped,
            bypassed: false,
        })
    }

    pub fn process_block(
        &mut self,
        inputs: &[ModulationSampleInput],
    ) -> Result<Vec<ModulationEvaluationFrame>, ModulationLinkError> {
        let mut frames = Vec::with_capacity(inputs.len());
        for input in inputs {
            frames.push(self.process_sample(input)?);
        }
        Ok(frames)
    }

    fn evaluate_lfo_waveform(&mut self, phase_cycles: f64, sample_position: u64) -> f64 {
        let p = phase_cycles.rem_euclid(1.0);
        match self.spec.lfo.waveform {
            LfoWaveform::Sine => (p * core::f64::consts::TAU).sin(),
            LfoWaveform::Triangle => {
                if p < 0.25 {
                    p * 4.0
                } else if p < 0.75 {
                    2.0 - p * 4.0
                } else {
                    p * 4.0 - 4.0
                }
            }
            LfoWaveform::SawUp => p * 2.0 - 1.0,
            LfoWaveform::SawDown => 1.0 - p * 2.0,
            LfoWaveform::Square => {
                if p < 0.5 {
                    1.0
                } else {
                    -1.0
                }
            }
            LfoWaveform::SampleHold => {
                let step = self.last_wrap_counter.wrapping_add(sample_position & 0);
                if step == 0 && self.processed_frames == 0 {
                    self.sample_hold_value = deterministic_bipolar_sample(self.spec.link_id, 0);
                } else if p < 0.0001 {
                    self.sample_hold_value =
                        deterministic_bipolar_sample(self.spec.link_id, self.last_wrap_counter);
                }
                self.sample_hold_value
            }
        }
    }

    fn apply_sidechain_hpf(&mut self, sample: f64, sample_rate_hz: f64) -> f64 {
        let Some(cutoff_hz) = self.spec.sidechain.high_pass_hz else {
            return sample;
        };
        let rc = 1.0 / (core::f64::consts::TAU * cutoff_hz);
        let dt = 1.0 / sample_rate_hz;
        let alpha = rc / (rc + dt);
        let y = alpha * (self.hpf_prev_output + sample - self.hpf_prev_input);
        self.hpf_prev_input = sample;
        self.hpf_prev_output = y;
        y
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct ParameterModulationRegistry {
    links: BTreeMap<u64, ParameterModulationLinkSpec>,
    source_bus_index: BTreeMap<u64, BTreeSet<u64>>,
}

impl ParameterModulationRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_link(
        &mut self,
        spec: ParameterModulationLinkSpec,
    ) -> Result<(), ModulationLinkError> {
        spec.validate()?;
        if self.links.contains_key(&spec.link_id) {
            return Err(ModulationLinkError::DuplicateLinkId {
                link_id: spec.link_id,
            });
        }
        if spec.sidechain.enabled && spec.sidechain.source_bus_id == spec.target_plugin_id {
            return Err(ModulationLinkError::CycleDetected {
                link_id: spec.link_id,
            });
        }
        let link_id = spec.link_id;
        let source_bus_id = spec.sidechain.source_bus_id;
        self.links.insert(link_id, spec);
        self.source_bus_index
            .entry(source_bus_id)
            .or_default()
            .insert(link_id);
        Ok(())
    }

    pub fn unregister_link(
        &mut self,
        link_id: u64,
    ) -> Result<ParameterModulationLinkSpec, ModulationLinkError> {
        let removed = self
            .links
            .remove(&link_id)
            .ok_or(ModulationLinkError::LinkNotFound { link_id })?;
        if let Some(bucket) = self
            .source_bus_index
            .get_mut(&removed.sidechain.source_bus_id)
        {
            bucket.remove(&link_id);
            if bucket.is_empty() {
                self.source_bus_index
                    .remove(&removed.sidechain.source_bus_id);
            }
        }
        Ok(removed)
    }

    pub fn get_link(&self, link_id: u64) -> Option<&ParameterModulationLinkSpec> {
        self.links.get(&link_id)
    }

    pub fn link_count(&self) -> usize {
        self.links.len()
    }

    pub fn list_links_for_parameter(
        &self,
        target_plugin_id: u64,
        target_parameter_id: u64,
    ) -> Vec<&ParameterModulationLinkSpec> {
        let mut items: Vec<&ParameterModulationLinkSpec> = self
            .links
            .values()
            .filter(|item| {
                item.target_plugin_id == target_plugin_id
                    && item.target_parameter_id == target_parameter_id
            })
            .collect();
        items.sort_by_key(|item| (item.priority_order, item.link_id));
        items
    }

    pub fn list_links_by_source_bus(&self, source_bus_id: u64) -> Vec<u64> {
        match self.source_bus_index.get(&source_bus_id) {
            Some(ids) => ids.iter().copied().collect(),
            None => Vec::new(),
        }
    }

    pub fn clear(&mut self) {
        self.links.clear();
        self.source_bus_index.clear();
    }

    pub fn build_audit_report(
        &self,
        frames: &[ModulationEvaluationFrame],
    ) -> ModulationAuditReport {
        let active_link_count = self.links.values().filter(|link| !link.bypass).count();
        let bypassed_link_count = self.links.len().saturating_sub(active_link_count);
        let mut clamped_frame_count: usize = 0;
        let mut max_envelope_reached: f64 = 0.0;
        let mut max_abs_fusion_deviation: f64 = 0.0;
        let mut checksum: u64 = 0xcbf2_9ce4_8422_2325;

        for frame in frames {
            if frame.was_clamped {
                clamped_frame_count = clamped_frame_count.saturating_add(1);
            }
            if frame.sidechain_envelope > max_envelope_reached {
                max_envelope_reached = frame.sidechain_envelope;
            }
            let deviation = (frame.fused_raw - frame.output_normalized).abs();
            if deviation > max_abs_fusion_deviation {
                max_abs_fusion_deviation = deviation;
            }
            checksum ^= frame.link_id;
            checksum = checksum.wrapping_mul(0x0100_0000_01b3);
            checksum ^= frame.output_normalized.to_bits();
            checksum = checksum.wrapping_mul(0x0100_0000_01b3);
        }

        ModulationAuditReport {
            active_link_count,
            bypassed_link_count,
            evaluated_frame_count: frames.len(),
            clamped_frame_count,
            max_envelope_reached,
            max_abs_fusion_deviation,
            determinism_checksum: checksum,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ModulationAuditReport {
    pub active_link_count: usize,
    pub bypassed_link_count: usize,
    pub evaluated_frame_count: usize,
    pub clamped_frame_count: usize,
    pub max_envelope_reached: f64,
    pub max_abs_fusion_deviation: f64,
    pub determinism_checksum: u64,
}

fn ensure_finite(value: f64, field: &str) -> Result<(), ModulationLinkError> {
    if !value.is_finite() {
        return Err(ModulationLinkError::NonFiniteValue {
            field: String::from(field),
        });
    }
    Ok(())
}

fn ensure_valid_sample_rate(sample_rate_hz: f64) -> Result<(), ModulationLinkError> {
    if !sample_rate_hz.is_finite()
        || !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz)
    {
        return Err(ModulationLinkError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn ensure_valid_tempo(bpm: f64) -> Result<(), ModulationLinkError> {
    if !bpm.is_finite() || !(MIN_TEMPO_BPM..=MAX_TEMPO_BPM).contains(&bpm) {
        return Err(ModulationLinkError::InvalidTempoBpm { bpm });
    }
    Ok(())
}

fn apply_lfo_polarity(raw_bipolar: f64, polarity: LfoPhasePolarity) -> f64 {
    match polarity {
        LfoPhasePolarity::Bipolar => raw_bipolar.clamp(-1.0, 1.0),
        LfoPhasePolarity::UnipolarPositive => ((raw_bipolar + 1.0) * 0.5).clamp(0.0, 1.0),
        LfoPhasePolarity::UnipolarNegative => ((raw_bipolar - 1.0) * 0.5).clamp(-1.0, 0.0),
    }
}

fn select_sidechain_channel(mode: SidechainChannelMode, left: f64, right: f64) -> f64 {
    match mode {
        SidechainChannelMode::MonoSum => (left + right) * 0.5,
        SidechainChannelMode::PeakMax => {
            if left.abs() >= right.abs() {
                left
            } else {
                right
            }
        }
        SidechainChannelMode::LeftOnly => left,
        SidechainChannelMode::RightOnly => right,
        SidechainChannelMode::Mid => (left + right) * core::f64::consts::FRAC_1_SQRT_2,
        SidechainChannelMode::Side => (left - right) * core::f64::consts::FRAC_1_SQRT_2,
    }
}

fn time_ms_to_coeff(time_ms: f64, sample_rate_hz: f64) -> f64 {
    if time_ms <= 0.0 {
        return 0.0;
    }
    let time_sec = time_ms * 0.001;
    (-1.0 / (time_sec * sample_rate_hz)).exp()
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn map_detector_curve(
    envelope_linear: f64,
    threshold_db: f64,
    gain_db: f64,
    curve: SidechainDetectorCurve,
) -> f64 {
    let threshold_lin = db_to_linear(threshold_db);
    let gain_lin = db_to_linear(gain_db);
    let scaled = (envelope_linear * gain_lin).max(0.0);
    if scaled <= threshold_lin {
        return 0.0;
    }
    let denom = (1.0 - threshold_lin).max(DB_FLOOR_LINEAR);
    let normalized = ((scaled - threshold_lin) / denom).clamp(0.0, 1.0);
    match curve {
        SidechainDetectorCurve::Linear => normalized,
        SidechainDetectorCurve::SoftKneeQuadratic => normalized * normalized,
        SidechainDetectorCurve::LogarithmicDb => {
            let db = 20.0 * scaled.max(DB_FLOOR_LINEAR).log10();
            let span = (0.0 - threshold_db).max(1.0);
            ((db - threshold_db) / span).clamp(0.0, 1.0)
        }
    }
}

fn fuse_modulation(
    mode: ModulationFusionMode,
    base_value: f64,
    lfo_weighted: f64,
    sidechain_envelope: f64,
    sidechain_weighted: f64,
) -> f64 {
    match mode {
        ModulationFusionMode::Additive => base_value + lfo_weighted + sidechain_weighted,
        ModulationFusionMode::Multiplicative => {
            base_value * (1.0 + lfo_weighted) * (1.0 + sidechain_weighted)
        }
        ModulationFusionMode::MaxDominant => {
            let delta = if lfo_weighted.abs() >= sidechain_weighted.abs() {
                lfo_weighted
            } else {
                sidechain_weighted
            };
            base_value + delta
        }
        ModulationFusionMode::SidechainDuckLfo => {
            let duck = (1.0 - sidechain_envelope).clamp(0.0, 1.0);
            base_value + lfo_weighted * duck
        }
        ModulationFusionMode::SidechainDriveLfo => {
            base_value + lfo_weighted * sidechain_envelope.clamp(0.0, 1.0)
        }
    }
}

fn apply_clamp_policy(
    policy: TargetParameterClampPolicy,
    fused_raw: f64,
    last_valid: f64,
) -> (f64, bool) {
    if (0.0..=1.0).contains(&fused_raw) {
        return (fused_raw, false);
    }
    let resolved = match policy {
        TargetParameterClampPolicy::Clamp => fused_raw.clamp(0.0, 1.0),
        TargetParameterClampPolicy::FoldBack => {
            let wrapped = fused_raw.rem_euclid(2.0);
            if wrapped <= 1.0 {
                wrapped
            } else {
                2.0 - wrapped
            }
        }
        TargetParameterClampPolicy::HoldLastValid => last_valid.clamp(0.0, 1.0),
    };
    (resolved, true)
}

fn deterministic_bipolar_sample(seed: u64, step: u64) -> f64 {
    let mut x = seed ^ step.wrapping_mul(0x9e37_79b9_7f4a_7c15);
    x ^= x >> 30;
    x = x.wrapping_mul(0xbf58_476d_1ce4_e5b9);
    x ^= x >> 27;
    x = x.wrapping_mul(0x94d0_49bb_1331_11eb);
    x ^= x >> 31;
    let unit = (x as f64) / (u64::MAX as f64);
    unit * 2.0 - 1.0
}

#[cfg(test)]
mod tests;
