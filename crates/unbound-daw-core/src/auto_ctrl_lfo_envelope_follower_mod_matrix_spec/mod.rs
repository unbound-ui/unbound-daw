use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct PluginSlotId(pub u32);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ParamId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModSourceId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModTargetId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ModRouteId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MatrixRevision(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DomainUnit {
    Normalized,
    Decibels,
    Hertz,
    Milliseconds,
    Semitones,
    Percent,
    Pan,
    Ratio,
}

impl DomainUnit {
    pub fn display_name(self) -> &'static str {
        match self {
            Self::Normalized => "归一化",
            Self::Decibels => "分贝",
            Self::Hertz => "赫兹",
            Self::Milliseconds => "毫秒",
            Self::Semitones => "半音",
            Self::Percent => "百分比",
            Self::Pan => "声像",
            Self::Ratio => "比例",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ModPolarity {
    Unipolar,
    Bipolar,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ModCombineMode {
    Additive,
    Multiplicative,
    BipolarCenter,
    OverridePriority,
    SoftClipSum,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ModCurveKind {
    Linear,
    Exponential,
    Logarithmic,
    SCurve,
    StepQuantized,
    Sigmoid,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TrackRole {
    AudioTrack,
    InstrumentTrack,
    BusTrack,
    ReturnFxTrack,
    MasterTrack,
    GroupTrack,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LfoWaveform {
    Sine,
    Triangle,
    SawUp,
    SawDown,
    Square,
    SampleAndHold,
    SmoothRandom,
    CustomTable,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LfoSyncMode {
    FreeHz,
    TempoBeat,
    DottedBeat,
    TripletBeat,
    BarSync,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LfoTriggerMode {
    FreeRunning,
    TransportReset,
    NoteRetrig,
    OneShot,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DetectorTopology {
    Peak,
    Rms,
    TruePeakApprox,
    TransientWeighted,
    BandLimitedRms,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DetectorChannelMode {
    MonoSum,
    StereoMax,
    LeftOnly,
    RightOnly,
    MidOnly,
    SideOnly,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TargetSafetyTier {
    SafeContinuous,
    GainSensitive,
    PitchSensitive,
    FilterResonanceSensitive,
    BypassStepped,
    LockedByAutomation,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DepthClampMode {
    Reject,
    HardClamp,
    ProportionalScale,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RouteStatus {
    Active,
    Muted,
    Soloed,
    ClampedByPolicy,
    BlockedByCycle,
    BlockedByLock,
    DisabledBySource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DepthViolationKind {
    SingleRouteExceedsLimit,
    TargetSumExceedsLimit,
    TargetCustomDepthExceedsLimit,
    PitchRangeExceedsLimit,
    SlewTooFastForGainTarget,
    FanOutExceeded,
    FanInExceeded,
    TotalRoutesExceeded,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ModAuditEventKind {
    SourceRegistered,
    SourceUpdated,
    SourceRemoved,
    TargetRegistered,
    TargetUpdated,
    TargetRemoved,
    RouteAdded,
    RouteDepthUpdated,
    RouteFlagUpdated,
    RouteRemoved,
    DepthNormalized,
    ConfigUpdated,
    SnapshotRestored,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ModMatrixError {
    EmptyLabel(String),
    NonFiniteValue(String),
    InvalidSampleRate(u32),
    InvalidBlockFrames(usize),
    InvalidTempoBpm(String),
    InvalidLfoRate(String),
    InvalidTempoDivision {
        num: u16,
        den: u16,
    },
    InvalidPhaseDeg(String),
    InvalidDutyCycle(String),
    InvalidJitterAmount(String),
    InvalidTimingMs {
        field: String,
        value: String,
    },
    EmptyCustomTable,
    CustomTableTooLarge {
        len: usize,
        max: usize,
    },
    InvalidThresholdDb(String),
    InvalidRangeDb(String),
    InvalidSensitivity(String),
    InvalidHysteresisDb(String),
    InvalidSidechainCutoff {
        hpf_hz: String,
        lpf_hz: String,
    },
    InvalidTargetBounds {
        target_id: u64,
        reason: String,
    },
    DuplicateSourceId(u64),
    DuplicateTargetId(u64),
    DuplicateRouteId(u64),
    DuplicateRoutePair {
        source_id: u64,
        target_id: u64,
    },
    SourceNotFound(u64),
    TargetNotFound(u64),
    RouteNotFound(u64),
    SourceStillReferenced {
        source_id: u64,
        route_count: usize,
    },
    TargetStillReferenced {
        target_id: u64,
        route_count: usize,
    },
    TargetAutomationLocked(u64),
    CrossTrackForbidden(u64),
    SelfFeedbackForbidden {
        track_id: u64,
        route_id: u64,
    },
    MasterFeedbackFromSubmixForbidden {
        source_track_id: u64,
        target_track_id: u64,
    },
    CrossTrackCycleDetected {
        cycle_tracks: Vec<u64>,
    },
    CrossTrackHopLimitExceeded {
        hops: usize,
        max_hops: usize,
    },
    DepthConstraintViolated {
        kind: DepthViolationKind,
        detail: String,
    },
    CurveAmountOutOfRange(String),
    DeadzoneOutOfRange(String),
    ViaScaleOutOfRange(String),
    OffsetOutOfRange(String),
    SlewRateInvalid(String),
    EnvelopeInputLengthMismatch {
        left_len: usize,
        right_len: usize,
    },
    SnapshotRevisionConflict {
        expected: u64,
        found: u64,
    },
    SourceKindMismatch {
        source_id: u64,
        expected: String,
    },
    InvalidPolicy(String),
}

impl fmt::Display for ModMatrixError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLabel(kind) => write!(f, "{kind}名称不能为空"),
            Self::NonFiniteValue(field) => write!(f, "字段 {field} 包含非有限数值"),
            Self::InvalidSampleRate(rate) => write!(f, "无效采样率：{rate} Hz"),
            Self::InvalidBlockFrames(frames) => write!(f, "无效块大小：{frames} 帧"),
            Self::InvalidTempoBpm(bpm) => write!(f, "无效速度值：{bpm} BPM"),
            Self::InvalidLfoRate(rate) => write!(f, "低频振荡器频率超出范围：{rate} Hz"),
            Self::InvalidTempoDivision { num, den } => {
                write!(f, "无效拍值分频：{num}/{den}")
            }
            Self::InvalidPhaseDeg(deg) => write!(f, "相位角度超出范围：{deg}"),
            Self::InvalidDutyCycle(val) => write!(f, "占空比超出有效范围：{val}"),
            Self::InvalidJitterAmount(val) => write!(f, "抖动强度超出有效范围：{val}"),
            Self::InvalidTimingMs { field, value } => {
                write!(f, "时间参数 {field} 无效：{value} 毫秒")
            }
            Self::EmptyCustomTable => write!(f, "自定义波形查找表不能为空"),
            Self::CustomTableTooLarge { len, max } => {
                write!(f, "自定义波形查找表长度 {len} 超过上限 {max}")
            }
            Self::InvalidThresholdDb(val) => write!(f, "包络阈值无效：{val} dB"),
            Self::InvalidRangeDb(val) => write!(f, "包络动态范围无效：{val} dB"),
            Self::InvalidSensitivity(val) => write!(f, "包络灵敏度超出范围：{val}"),
            Self::InvalidHysteresisDb(val) => write!(f, "包络迟滞无效：{val} dB"),
            Self::InvalidSidechainCutoff { hpf_hz, lpf_hz } => {
                write!(
                    f,
                    "侧链滤波截止频率无效：高通 {hpf_hz} Hz，低通 {lpf_hz} Hz"
                )
            }
            Self::InvalidTargetBounds { target_id, reason } => {
                write!(f, "目标参数 {target_id} 边界无效：{reason}")
            }
            Self::DuplicateSourceId(id) => write!(f, "调制源编号重复：{id}"),
            Self::DuplicateTargetId(id) => write!(f, "调制目标编号重复：{id}"),
            Self::DuplicateRouteId(id) => write!(f, "调制路由编号重复：{id}"),
            Self::DuplicateRoutePair {
                source_id,
                target_id,
            } => write!(f, "调制路由已存在：源 {source_id} 到目标 {target_id}"),
            Self::SourceNotFound(id) => write!(f, "未找到调制源：{id}"),
            Self::TargetNotFound(id) => write!(f, "未找到调制目标：{id}"),
            Self::RouteNotFound(id) => write!(f, "未找到调制路由：{id}"),
            Self::SourceStillReferenced {
                source_id,
                route_count,
            } => write!(f, "调制源 {source_id} 仍被 {route_count} 条路由引用"),
            Self::TargetStillReferenced {
                target_id,
                route_count,
            } => write!(f, "调制目标 {target_id} 仍被 {route_count} 条路由引用"),
            Self::TargetAutomationLocked(id) => write!(f, "目标参数 {id} 已被自动化锁定"),
            Self::CrossTrackForbidden(id) => write!(f, "目标参数 {id} 禁止跨轨调制"),
            Self::SelfFeedbackForbidden { track_id, route_id } => {
                write!(
                    f,
                    "轨道 {track_id} 上的路由 {route_id} 触发禁止的自反馈环路"
                )
            }
            Self::MasterFeedbackFromSubmixForbidden {
                source_track_id,
                target_track_id,
            } => write!(
                f,
                "禁止子混音轨道 {source_track_id} 包络反向调制主母线目标轨道 {target_track_id}"
            ),
            Self::CrossTrackCycleDetected { cycle_tracks } => {
                write!(f, "检测到跨轨调制循环依赖：{cycle_tracks:?}")
            }
            Self::CrossTrackHopLimitExceeded { hops, max_hops } => {
                write!(f, "跨轨调制跳数 {hops} 超过上限 {max_hops}")
            }
            Self::DepthConstraintViolated { kind, detail } => {
                write!(f, "深度约束违规 ({kind:?})：{detail}")
            }
            Self::CurveAmountOutOfRange(val) => write!(f, "曲线弯曲度超出范围：{val}"),
            Self::DeadzoneOutOfRange(val) => write!(f, "死区比例超出范围：{val}"),
            Self::ViaScaleOutOfRange(val) => write!(f, "联动缩放系数超出范围：{val}"),
            Self::OffsetOutOfRange(val) => write!(f, "偏移量超出范围：{val}"),
            Self::SlewRateInvalid(val) => write!(f, "平滑斜率时间无效：{val} 毫秒"),
            Self::EnvelopeInputLengthMismatch {
                left_len,
                right_len,
            } => write!(
                f,
                "包络跟随器左右声道样本长度不一致：左 {left_len}，右 {right_len}"
            ),
            Self::SnapshotRevisionConflict { expected, found } => {
                write!(f, "快照版本冲突：预期 {expected}，实际 {found}")
            }
            Self::SourceKindMismatch {
                source_id,
                expected,
            } => write!(f, "调制源 {source_id} 类型不匹配，预期为 {expected}"),
            Self::InvalidPolicy(reason) => write!(f, "调制矩阵策略无效：{reason}"),
        }
    }
}

impl std::error::Error for ModMatrixError {}

fn ensure_finite(value: f64, field: &str) -> Result<f64, ModMatrixError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(ModMatrixError::NonFiniteValue(field.to_string()))
    }
}

fn ensure_non_empty_label(label: &str, kind: &str) -> Result<(), ModMatrixError> {
    if label.trim().is_empty() {
        Err(ModMatrixError::EmptyLabel(kind.to_string()))
    } else {
        Ok(())
    }
}

fn normalize_unit_phase(phase: f64) -> f64 {
    let wrapped = phase.rem_euclid(1.0);
    if wrapped >= 1.0 { 0.0 } else { wrapped }
}

fn deterministic_hash_step(seed: u64) -> f64 {
    let mut x = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    x = x ^ (x >> 31);
    let unit = (x as f64) / (u64::MAX as f64);
    (unit * 2.0) - 1.0
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn linear_to_db(linear: f64) -> f64 {
    if linear <= 1.0e-12 {
        -240.0
    } else {
        20.0 * linear.log10()
    }
}

fn one_pole_coeff(time_ms: f64, sample_rate_hz: u32) -> f64 {
    if time_ms <= 0.0 || sample_rate_hz == 0 {
        return 0.0;
    }
    let samples = (time_ms * 0.001) * (sample_rate_hz as f64);
    if samples <= 0.0 {
        0.0
    } else {
        (-1.0 / samples).exp()
    }
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), ModMatrixError> {
    if !(8_000..=384_000).contains(&sample_rate_hz) {
        Err(ModMatrixError::InvalidSampleRate(sample_rate_hz))
    } else {
        Ok(())
    }
}

fn validate_block_frames(block_frames: usize) -> Result<(), ModMatrixError> {
    if !(1..=16_384).contains(&block_frames) {
        Err(ModMatrixError::InvalidBlockFrames(block_frames))
    } else {
        Ok(())
    }
}

fn validate_bpm(bpm: f64) -> Result<(), ModMatrixError> {
    let val = ensure_finite(bpm, "速度")?;
    if !(20.0..=400.0).contains(&val) {
        Err(ModMatrixError::InvalidTempoBpm(format!("{val:.3}")))
    } else {
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct LfoSourceSpec {
    pub waveform: LfoWaveform,
    pub sync_mode: LfoSyncMode,
    pub trigger_mode: LfoTriggerMode,
    pub rate_hz: f64,
    pub tempo_division_num: u16,
    pub tempo_division_den: u16,
    pub phase_deg: f64,
    pub duty_cycle: f64,
    pub jitter_amount: f64,
    pub fade_in_ms: f64,
    pub smooth_ms: f64,
    pub polarity: ModPolarity,
    pub retrigger_quantize_ticks: u64,
    pub seed: u64,
    pub custom_table: Vec<f64>,
}

impl Default for LfoSourceSpec {
    fn default() -> Self {
        Self {
            waveform: LfoWaveform::Sine,
            sync_mode: LfoSyncMode::FreeHz,
            trigger_mode: LfoTriggerMode::FreeRunning,
            rate_hz: 1.0,
            tempo_division_num: 1,
            tempo_division_den: 4,
            phase_deg: 0.0,
            duty_cycle: 0.5,
            jitter_amount: 0.0,
            fade_in_ms: 0.0,
            smooth_ms: 0.0,
            polarity: ModPolarity::Bipolar,
            retrigger_quantize_ticks: 0,
            seed: 42,
            custom_table: Vec::new(),
        }
    }
}

impl LfoSourceSpec {
    pub fn validate(&self) -> Result<(), ModMatrixError> {
        let rate = ensure_finite(self.rate_hz, "低频振荡器频率")?;
        if !(0.001..=200.0).contains(&rate) {
            return Err(ModMatrixError::InvalidLfoRate(format!("{rate:.4}")));
        }
        if self.tempo_division_num == 0
            || self.tempo_division_den == 0
            || self.tempo_division_num > 64
            || self.tempo_division_den > 64
        {
            return Err(ModMatrixError::InvalidTempoDivision {
                num: self.tempo_division_num,
                den: self.tempo_division_den,
            });
        }
        let phase = ensure_finite(self.phase_deg, "相位角度")?;
        if !(-360.0..=360.0).contains(&phase) {
            return Err(ModMatrixError::InvalidPhaseDeg(format!("{phase:.2}")));
        }
        let duty = ensure_finite(self.duty_cycle, "占空比")?;
        if !(0.01..=0.99).contains(&duty) {
            return Err(ModMatrixError::InvalidDutyCycle(format!("{duty:.3}")));
        }
        let jitter = ensure_finite(self.jitter_amount, "抖动强度")?;
        if !(0.0..=1.0).contains(&jitter) {
            return Err(ModMatrixError::InvalidJitterAmount(format!("{jitter:.3}")));
        }
        let fade_in = ensure_finite(self.fade_in_ms, "淡入时间")?;
        if !(0.0..=60_000.0).contains(&fade_in) {
            return Err(ModMatrixError::InvalidTimingMs {
                field: "淡入时间".to_string(),
                value: format!("{fade_in:.2}"),
            });
        }
        let smooth = ensure_finite(self.smooth_ms, "平滑时间")?;
        if !(0.0..=5_000.0).contains(&smooth) {
            return Err(ModMatrixError::InvalidTimingMs {
                field: "平滑时间".to_string(),
                value: format!("{smooth:.2}"),
            });
        }
        if self.waveform == LfoWaveform::CustomTable {
            if self.custom_table.is_empty() {
                return Err(ModMatrixError::EmptyCustomTable);
            }
            if self.custom_table.len() > 4096 {
                return Err(ModMatrixError::CustomTableTooLarge {
                    len: self.custom_table.len(),
                    max: 4096,
                });
            }
            for sample in &self.custom_table {
                ensure_finite(*sample, "自定义波形采样点")?;
            }
        }
        Ok(())
    }

    pub fn effective_rate_hz(&self, bpm: f64) -> Result<f64, ModMatrixError> {
        self.validate()?;
        validate_bpm(bpm)?;
        let beats_per_sec = bpm / 60.0;
        let base_beats = (self.tempo_division_num as f64) / (self.tempo_division_den as f64);
        let rate = match self.sync_mode {
            LfoSyncMode::FreeHz => self.rate_hz,
            LfoSyncMode::TempoBeat => beats_per_sec / (base_beats * 4.0),
            LfoSyncMode::DottedBeat => beats_per_sec / (base_beats * 6.0),
            LfoSyncMode::TripletBeat => beats_per_sec / (base_beats * (8.0 / 3.0)),
            LfoSyncMode::BarSync => beats_per_sec / (base_beats * 16.0),
        };
        if rate <= 0.0 || !rate.is_finite() {
            return Err(ModMatrixError::InvalidLfoRate(format!("{rate:.6}")));
        }
        Ok(rate)
    }

    pub fn period_seconds(&self, bpm: f64) -> Result<f64, ModMatrixError> {
        Ok(1.0 / self.effective_rate_hz(bpm)?)
    }

    pub fn evaluate_at_sample(
        &self,
        sample_index: u64,
        sample_rate_hz: u32,
        bpm: f64,
        transport_running: bool,
    ) -> Result<f64, ModMatrixError> {
        validate_sample_rate(sample_rate_hz)?;
        let rate = self.effective_rate_hz(bpm)?;
        if !transport_running && self.trigger_mode != LfoTriggerMode::FreeRunning {
            return Ok(match self.polarity {
                ModPolarity::Bipolar => 0.0,
                ModPolarity::Unipolar => 0.0,
            });
        }
        let elapsed_sec = (sample_index as f64) / (sample_rate_hz as f64);
        let raw_cycles = elapsed_sec * rate;
        let effective_cycles = if self.trigger_mode == LfoTriggerMode::OneShot {
            raw_cycles.min(1.0)
        } else {
            raw_cycles
        };
        let phase_offset = self.phase_deg / 360.0;
        let phase = if self.trigger_mode == LfoTriggerMode::OneShot && raw_cycles >= 1.0 {
            normalize_unit_phase(1.0 - 1.0e-9 + phase_offset)
        } else {
            normalize_unit_phase(effective_cycles + phase_offset)
        };
        let cycle_idx = effective_cycles.floor() as u64;
        let mut bipolar = match self.waveform {
            LfoWaveform::Sine => (phase * core::f64::consts::TAU).sin(),
            LfoWaveform::Triangle => {
                if phase < 0.25 {
                    phase * 4.0
                } else if phase < 0.75 {
                    2.0 - (phase * 4.0)
                } else {
                    (phase * 4.0) - 4.0
                }
            }
            LfoWaveform::SawUp => (phase * 2.0) - 1.0,
            LfoWaveform::SawDown => 1.0 - (phase * 2.0),
            LfoWaveform::Square => {
                if phase < self.duty_cycle {
                    1.0
                } else {
                    -1.0
                }
            }
            LfoWaveform::SampleAndHold => {
                deterministic_hash_step(self.seed.wrapping_add(cycle_idx))
            }
            LfoWaveform::SmoothRandom => {
                let a = deterministic_hash_step(self.seed.wrapping_add(cycle_idx));
                let b = deterministic_hash_step(self.seed.wrapping_add(cycle_idx.wrapping_add(1)));
                let t = phase * phase * (3.0 - 2.0 * phase);
                a + (b - a) * t
            }
            LfoWaveform::CustomTable => {
                let len = self.custom_table.len();
                if len == 1 {
                    self.custom_table[0].clamp(-1.0, 1.0)
                } else {
                    let pos = phase * (len as f64);
                    let idx0 = (pos.floor() as usize) % len;
                    let idx1 = (idx0 + 1) % len;
                    let frac = pos - pos.floor();
                    let v0 = self.custom_table[idx0];
                    let v1 = self.custom_table[idx1];
                    (v0 + (v1 - v0) * frac).clamp(-1.0, 1.0)
                }
            }
        };
        if self.jitter_amount > 0.0 {
            let jitter =
                deterministic_hash_step(self.seed.wrapping_mul(31).wrapping_add(sample_index));
            bipolar = (bipolar + jitter * self.jitter_amount * 0.25).clamp(-1.0, 1.0);
        }
        if self.fade_in_ms > 0.0 {
            let fade_sec = self.fade_in_ms * 0.001;
            let fade = (elapsed_sec / fade_sec).clamp(0.0, 1.0);
            bipolar *= fade;
        }
        let value = match self.polarity {
            ModPolarity::Bipolar => bipolar.clamp(-1.0, 1.0),
            ModPolarity::Unipolar => ((bipolar + 1.0) * 0.5).clamp(0.0, 1.0),
        };
        Ok(value)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnvelopeFollowerSpec {
    pub source_track_id: TrackId,
    pub topology: DetectorTopology,
    pub channel_mode: DetectorChannelMode,
    pub pre_fader: bool,
    pub attack_ms: f64,
    pub hold_ms: f64,
    pub release_ms: f64,
    pub threshold_db: f64,
    pub range_db: f64,
    pub sensitivity: f64,
    pub hysteresis_db: f64,
    pub sidechain_hpf_hz: f64,
    pub sidechain_lpf_hz: f64,
    pub lookahead_ms: f64,
    pub polarity: ModPolarity,
    pub invert_output: bool,
}

impl Default for EnvelopeFollowerSpec {
    fn default() -> Self {
        Self {
            source_track_id: TrackId(1),
            topology: DetectorTopology::Rms,
            channel_mode: DetectorChannelMode::StereoMax,
            pre_fader: true,
            attack_ms: 5.0,
            hold_ms: 10.0,
            release_ms: 80.0,
            threshold_db: -36.0,
            range_db: 36.0,
            sensitivity: 1.0,
            hysteresis_db: 1.5,
            sidechain_hpf_hz: 20.0,
            sidechain_lpf_hz: 20_000.0,
            lookahead_ms: 0.0,
            polarity: ModPolarity::Unipolar,
            invert_output: false,
        }
    }
}

impl EnvelopeFollowerSpec {
    pub fn validate(&self) -> Result<(), ModMatrixError> {
        let attack = ensure_finite(self.attack_ms, "启动时间")?;
        if !(0.05..=2_000.0).contains(&attack) {
            return Err(ModMatrixError::InvalidTimingMs {
                field: "启动时间".to_string(),
                value: format!("{attack:.3}"),
            });
        }
        let hold = ensure_finite(self.hold_ms, "保持时间")?;
        if !(0.0..=5_000.0).contains(&hold) {
            return Err(ModMatrixError::InvalidTimingMs {
                field: "保持时间".to_string(),
                value: format!("{hold:.3}"),
            });
        }
        let release = ensure_finite(self.release_ms, "释放时间")?;
        if !(0.5..=10_000.0).contains(&release) {
            return Err(ModMatrixError::InvalidTimingMs {
                field: "释放时间".to_string(),
                value: format!("{release:.3}"),
            });
        }
        let lookahead = ensure_finite(self.lookahead_ms, "前瞻时间")?;
        if !(0.0..=50.0).contains(&lookahead) {
            return Err(ModMatrixError::InvalidTimingMs {
                field: "前瞻时间".to_string(),
                value: format!("{lookahead:.3}"),
            });
        }
        let threshold = ensure_finite(self.threshold_db, "阈值")?;
        if !(-96.0..=0.0).contains(&threshold) {
            return Err(ModMatrixError::InvalidThresholdDb(format!(
                "{threshold:.2}"
            )));
        }
        let range = ensure_finite(self.range_db, "动态范围")?;
        if !(1.0..=96.0).contains(&range) {
            return Err(ModMatrixError::InvalidRangeDb(format!("{range:.2}")));
        }
        let sensitivity = ensure_finite(self.sensitivity, "灵敏度")?;
        if !(0.05..=16.0).contains(&sensitivity) {
            return Err(ModMatrixError::InvalidSensitivity(format!(
                "{sensitivity:.3}"
            )));
        }
        let hysteresis = ensure_finite(self.hysteresis_db, "迟滞")?;
        if !(0.0..=18.0).contains(&hysteresis) {
            return Err(ModMatrixError::InvalidHysteresisDb(format!(
                "{hysteresis:.2}"
            )));
        }
        let hpf = ensure_finite(self.sidechain_hpf_hz, "侧链高通截止频率")?;
        let lpf = ensure_finite(self.sidechain_lpf_hz, "侧链低通截止频率")?;
        if !(10.0..=20_000.0).contains(&hpf) || !(20.0..=24_000.0).contains(&lpf) || hpf >= lpf {
            return Err(ModMatrixError::InvalidSidechainCutoff {
                hpf_hz: format!("{hpf:.1}"),
                lpf_hz: format!("{lpf:.1}"),
            });
        }
        Ok(())
    }

    pub fn detector_level(&self, left: f64, right: f64) -> f64 {
        let l = if left.is_finite() { left } else { 0.0 };
        let r = if right.is_finite() { right } else { 0.0 };
        match self.channel_mode {
            DetectorChannelMode::MonoSum => ((l + r) * 0.5).abs(),
            DetectorChannelMode::StereoMax => l.abs().max(r.abs()),
            DetectorChannelMode::LeftOnly => l.abs(),
            DetectorChannelMode::RightOnly => r.abs(),
            DetectorChannelMode::MidOnly => ((l + r) * core::f64::consts::FRAC_1_SQRT_2).abs(),
            DetectorChannelMode::SideOnly => ((l - r) * core::f64::consts::FRAC_1_SQRT_2).abs(),
        }
    }

    pub fn process_sample(
        &self,
        state: &mut EnvelopeFollowerState,
        left: f64,
        right: f64,
        sample_rate_hz: u32,
    ) -> Result<f64, ModMatrixError> {
        self.validate()?;
        validate_sample_rate(sample_rate_hz)?;
        let raw_level = self.detector_level(left, right);
        let energy = match self.topology {
            DetectorTopology::Peak => raw_level,
            DetectorTopology::Rms => raw_level * raw_level,
            DetectorTopology::TruePeakApprox => {
                let delta = (raw_level - state.prev_raw_level).abs();
                raw_level + delta * 0.25
            }
            DetectorTopology::TransientWeighted => {
                let rise = (raw_level - state.prev_raw_level).max(0.0);
                raw_level + rise * 1.5
            }
            DetectorTopology::BandLimitedRms => {
                let bw_factor =
                    ((self.sidechain_lpf_hz - self.sidechain_hpf_hz) / 20_000.0).clamp(0.1, 1.0);
                (raw_level * raw_level) * (0.5 + 0.5 * bw_factor)
            }
        };
        state.prev_raw_level = raw_level;
        let atk_c = one_pole_coeff(self.attack_ms, sample_rate_hz);
        let rel_c = one_pole_coeff(self.release_ms, sample_rate_hz);
        let hold_samples = ((self.hold_ms * 0.001) * (sample_rate_hz as f64)).round() as u64;
        if energy > state.envelope_lin {
            state.envelope_lin = atk_c * state.envelope_lin + (1.0 - atk_c) * energy;
            state.hold_remaining_samples = hold_samples;
        } else if state.hold_remaining_samples > 0 {
            state.hold_remaining_samples -= 1;
        } else {
            state.envelope_lin = rel_c * state.envelope_lin + (1.0 - rel_c) * energy;
        }
        let lin_mag = match self.topology {
            DetectorTopology::Rms | DetectorTopology::BandLimitedRms => {
                state.envelope_lin.max(0.0).sqrt()
            }
            _ => state.envelope_lin.max(0.0),
        };
        let db = linear_to_db(lin_mag);
        let close_threshold = self.threshold_db - self.hysteresis_db;
        let gate_open = if state.last_gate_open {
            db >= close_threshold
        } else {
            db >= self.threshold_db
        };
        state.last_gate_open = gate_open;
        let mut normalized = if gate_open {
            ((db - self.threshold_db) / self.range_db) * self.sensitivity
        } else {
            0.0
        };
        normalized = normalized.clamp(0.0, 1.0);
        if self.invert_output {
            normalized = 1.0 - normalized;
        }
        state.last_output = match self.polarity {
            ModPolarity::Unipolar => normalized,
            ModPolarity::Bipolar => (normalized * 2.0) - 1.0,
        };
        Ok(state.last_output)
    }

    pub fn process_block(
        &self,
        state: &mut EnvelopeFollowerState,
        left_block: &[f64],
        right_block: &[f64],
        sample_rate_hz: u32,
    ) -> Result<f64, ModMatrixError> {
        if left_block.len() != right_block.len() {
            return Err(ModMatrixError::EnvelopeInputLengthMismatch {
                left_len: left_block.len(),
                right_len: right_block.len(),
            });
        }
        let mut out = state.last_output;
        for (l, r) in left_block.iter().zip(right_block.iter()) {
            out = self.process_sample(state, *l, *r, sample_rate_hz)?;
        }
        Ok(out)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnvelopeFollowerState {
    pub envelope_lin: f64,
    pub prev_raw_level: f64,
    pub hold_remaining_samples: u64,
    pub last_gate_open: bool,
    pub last_output: f64,
}

impl Default for EnvelopeFollowerState {
    fn default() -> Self {
        Self {
            envelope_lin: 0.0,
            prev_raw_level: 0.0,
            hold_remaining_samples: 0,
            last_gate_open: false,
            last_output: 0.0,
        }
    }
}

impl EnvelopeFollowerState {
    pub fn reset(&mut self) {
        *self = Self::default();
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum ModSourceKind {
    Lfo(LfoSourceSpec),
    EnvelopeFollower(EnvelopeFollowerSpec),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModSourceSpec {
    pub source_id: ModSourceId,
    pub label: String,
    pub owner_track_id: TrackId,
    pub owner_track_role: TrackRole,
    pub enabled: bool,
    pub output_gain: f64,
    pub dc_offset: f64,
    pub kind: ModSourceKind,
}

impl ModSourceSpec {
    pub fn validate(&self) -> Result<(), ModMatrixError> {
        ensure_non_empty_label(&self.label, "调制源")?;
        let gain = ensure_finite(self.output_gain, "输出增益")?;
        if !(0.0..=4.0).contains(&gain) {
            return Err(ModMatrixError::ViaScaleOutOfRange(format!("{gain:.3}")));
        }
        let offset = ensure_finite(self.dc_offset, "直流偏移")?;
        if !(-1.0..=1.0).contains(&offset) {
            return Err(ModMatrixError::OffsetOutOfRange(format!("{offset:.3}")));
        }
        match &self.kind {
            ModSourceKind::Lfo(lfo) => lfo.validate(),
            ModSourceKind::EnvelopeFollower(env) => env.validate(),
        }
    }

    pub fn signal_origin_track(&self) -> TrackId {
        match &self.kind {
            ModSourceKind::Lfo(_) => self.owner_track_id,
            ModSourceKind::EnvelopeFollower(env) => env.source_track_id,
        }
    }

    pub fn is_envelope_follower(&self) -> bool {
        matches!(self.kind, ModSourceKind::EnvelopeFollower(_))
    }

    pub fn apply_output_trim(&self, raw: f64) -> f64 {
        if !self.enabled || !raw.is_finite() {
            return 0.0;
        }
        (raw * self.output_gain + self.dc_offset).clamp(-1.0, 1.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModTargetSpec {
    pub target_id: ModTargetId,
    pub track_id: TrackId,
    pub track_role: TrackRole,
    pub slot_id: PluginSlotId,
    pub param_id: ParamId,
    pub label: String,
    pub unit: DomainUnit,
    pub safety_tier: TargetSafetyTier,
    pub base_value: f64,
    pub min_value: f64,
    pub max_value: f64,
    pub safe_min_value: f64,
    pub safe_max_value: f64,
    pub max_abs_delta_per_block: f64,
    pub max_cumulative_depth: Option<f64>,
    pub automation_locked: bool,
    pub allow_cross_track: bool,
}

impl ModTargetSpec {
    pub fn validate(&self) -> Result<(), ModMatrixError> {
        ensure_non_empty_label(&self.label, "调制目标")?;
        let base = ensure_finite(self.base_value, "目标基准值")?;
        let min_v = ensure_finite(self.min_value, "目标最小值")?;
        let max_v = ensure_finite(self.max_value, "目标最大值")?;
        let safe_min = ensure_finite(self.safe_min_value, "目标安全下限")?;
        let safe_max = ensure_finite(self.safe_max_value, "目标安全上限")?;
        let max_delta = ensure_finite(self.max_abs_delta_per_block, "单块最大变化量")?;
        if min_v >= max_v {
            return Err(ModMatrixError::InvalidTargetBounds {
                target_id: self.target_id.0,
                reason: "最小值必须小于最大值".to_string(),
            });
        }
        if safe_min < min_v || safe_max > max_v || safe_min > safe_max {
            return Err(ModMatrixError::InvalidTargetBounds {
                target_id: self.target_id.0,
                reason: "安全范围必须位于硬边界内且下限不大于上限".to_string(),
            });
        }
        if base < min_v || base > max_v {
            return Err(ModMatrixError::InvalidTargetBounds {
                target_id: self.target_id.0,
                reason: "基准值必须位于最小与最大值之间".to_string(),
            });
        }
        if max_delta <= 0.0 {
            return Err(ModMatrixError::InvalidTargetBounds {
                target_id: self.target_id.0,
                reason: "单块最大变化量必须大于零".to_string(),
            });
        }
        if let Some(depth_cap) = self.max_cumulative_depth {
            let cap = ensure_finite(depth_cap, "目标累计深度上限")?;
            if !(0.05..=4.0).contains(&cap) {
                return Err(ModMatrixError::InvalidTargetBounds {
                    target_id: self.target_id.0,
                    reason: "目标累计深度上限超出 0.05 到 4.0 范围".to_string(),
                });
            }
        }
        Ok(())
    }

    pub fn span(&self) -> f64 {
        (self.max_value - self.min_value).max(1.0e-12)
    }

    pub fn safe_clamp(&self, value: f64) -> f64 {
        if !value.is_finite() {
            return self.base_value;
        }
        value.clamp(self.safe_min_value, self.safe_max_value)
    }

    pub fn is_locked(&self) -> bool {
        self.automation_locked || self.safety_tier == TargetSafetyTier::LockedByAutomation
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DepthConstraintPolicy {
    pub max_single_route_depth: f64,
    pub max_per_target_abs_depth_sum: f64,
    pub max_per_source_fan_out: usize,
    pub max_per_target_fan_in: usize,
    pub max_total_routes: usize,
    pub max_cross_track_hops: usize,
    pub forbid_self_track_env_feedback: bool,
    pub forbid_master_target_from_submix_env: bool,
    pub allow_cycle_via_delayed_tap: bool,
    pub min_slew_ms_for_gain_sensitive: f64,
    pub max_pitch_mod_semitones: f64,
    pub clamp_mode: DepthClampMode,
}

impl Default for DepthConstraintPolicy {
    fn default() -> Self {
        Self {
            max_single_route_depth: 1.0,
            max_per_target_abs_depth_sum: 1.5,
            max_per_source_fan_out: 16,
            max_per_target_fan_in: 8,
            max_total_routes: 256,
            max_cross_track_hops: 4,
            forbid_self_track_env_feedback: true,
            forbid_master_target_from_submix_env: true,
            allow_cycle_via_delayed_tap: true,
            min_slew_ms_for_gain_sensitive: 2.0,
            max_pitch_mod_semitones: 24.0,
            clamp_mode: DepthClampMode::Reject,
        }
    }
}

impl DepthConstraintPolicy {
    pub fn validate(&self) -> Result<(), ModMatrixError> {
        let single = ensure_finite(self.max_single_route_depth, "单路由最大深度")?;
        let sum = ensure_finite(self.max_per_target_abs_depth_sum, "单目标最大累计深度")?;
        let min_slew = ensure_finite(self.min_slew_ms_for_gain_sensitive, "增益敏感最小平滑时间")?;
        let max_pitch = ensure_finite(self.max_pitch_mod_semitones, "音高最大调制半音")?;
        if !(0.05..=2.0).contains(&single) {
            return Err(ModMatrixError::InvalidPolicy(
                "单路由最大深度必须位于 0.05 到 2.0 之间".to_string(),
            ));
        }
        if sum < single || sum > 8.0 {
            return Err(ModMatrixError::InvalidPolicy(
                "单目标最大累计深度必须不小于单路由上限且不超过 8.0".to_string(),
            ));
        }
        if self.max_per_source_fan_out == 0
            || self.max_per_target_fan_in == 0
            || self.max_total_routes == 0
            || self.max_cross_track_hops == 0
        {
            return Err(ModMatrixError::InvalidPolicy(
                "扇出、扇入、总路由数与跨轨跳数上限必须大于零".to_string(),
            ));
        }
        if !(0.0..=500.0).contains(&min_slew) {
            return Err(ModMatrixError::InvalidPolicy(
                "增益敏感最小平滑时间必须位于 0 到 500 毫秒之间".to_string(),
            ));
        }
        if !(0.5..=96.0).contains(&max_pitch) {
            return Err(ModMatrixError::InvalidPolicy(
                "音高最大调制半音必须位于 0.5 到 96 之间".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DepthViolation {
    pub kind: DepthViolationKind,
    pub route_id: Option<ModRouteId>,
    pub target_id: Option<ModTargetId>,
    pub source_id: Option<ModSourceId>,
    pub actual: f64,
    pub limit: f64,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DepthClampResult {
    pub route_id: ModRouteId,
    pub previous_depth: f64,
    pub clamped_depth: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModRouteSpec {
    pub route_id: ModRouteId,
    pub source_id: ModSourceId,
    pub target_id: ModTargetId,
    pub depth: f64,
    pub via_scale: f64,
    pub offset: f64,
    pub curve: ModCurveKind,
    pub curve_amount: f64,
    pub combine_mode: ModCombineMode,
    pub slew_ms: f64,
    pub deadzone: f64,
    pub priority: i16,
    pub enabled: bool,
    pub muted: bool,
    pub solo: bool,
    pub requires_delay_tap: bool,
    pub status: RouteStatus,
}

impl ModRouteSpec {
    pub fn validate(&self) -> Result<(), ModMatrixError> {
        let depth = ensure_finite(self.depth, "调制深度")?;
        if !(-2.0..=2.0).contains(&depth) {
            return Err(ModMatrixError::DepthConstraintViolated {
                kind: DepthViolationKind::SingleRouteExceedsLimit,
                detail: format!("绝对深度 {depth:.3} 超出绝对硬上限 2.0"),
            });
        }
        let via = ensure_finite(self.via_scale, "联动缩放系数")?;
        if !(0.0..=2.0).contains(&via) {
            return Err(ModMatrixError::ViaScaleOutOfRange(format!("{via:.3}")));
        }
        let offset = ensure_finite(self.offset, "路由偏移")?;
        if !(-1.0..=1.0).contains(&offset) {
            return Err(ModMatrixError::OffsetOutOfRange(format!("{offset:.3}")));
        }
        let curve_amount = ensure_finite(self.curve_amount, "曲线弯曲度")?;
        if !(0.0..=1.0).contains(&curve_amount) {
            return Err(ModMatrixError::CurveAmountOutOfRange(format!(
                "{curve_amount:.3}"
            )));
        }
        let deadzone = ensure_finite(self.deadzone, "死区比例")?;
        if !(0.0..=0.5).contains(&deadzone) {
            return Err(ModMatrixError::DeadzoneOutOfRange(format!("{deadzone:.3}")));
        }
        let slew = ensure_finite(self.slew_ms, "平滑斜率时间")?;
        if !(0.0..=5_000.0).contains(&slew) {
            return Err(ModMatrixError::SlewRateInvalid(format!("{slew:.2}")));
        }
        Ok(())
    }

    pub fn effective_abs_depth(&self) -> f64 {
        (self.depth * self.via_scale).abs()
    }
}

pub fn apply_mod_curve(input: f64, curve: ModCurveKind, amount: f64, deadzone: f64) -> f64 {
    if !input.is_finite() {
        return 0.0;
    }
    let clamped = input.clamp(-1.0, 1.0);
    let dz = deadzone.clamp(0.0, 0.5);
    let sign = if clamped < 0.0 { -1.0 } else { 1.0 };
    let mag = clamped.abs();
    let after_dz = if mag <= dz {
        0.0
    } else {
        ((mag - dz) / (1.0 - dz)).clamp(0.0, 1.0)
    };
    let k = amount.clamp(0.0, 1.0);
    let shaped = match curve {
        ModCurveKind::Linear => after_dz,
        ModCurveKind::Exponential => {
            let exp = 1.0 + k * 3.0;
            after_dz.powf(exp)
        }
        ModCurveKind::Logarithmic => {
            let exp = 1.0 / (1.0 + k * 3.0);
            after_dz.powf(exp)
        }
        ModCurveKind::SCurve => {
            let smooth = after_dz * after_dz * (3.0 - 2.0 * after_dz);
            after_dz + (smooth - after_dz) * k
        }
        ModCurveKind::StepQuantized => {
            let steps = (2.0 + (1.0 - k) * 14.0).round().max(2.0);
            (after_dz * steps).round() / steps
        }
        ModCurveKind::Sigmoid => {
            let gain = 2.0 + k * 8.0;
            let raw = 1.0 / (1.0 + (-(after_dz - 0.5) * gain).exp());
            let low = 1.0 / (1.0 + (0.5 * gain).exp());
            let high = 1.0 / (1.0 + (-0.5 * gain).exp());
            ((raw - low) / (high - low)).clamp(0.0, 1.0)
        }
    };
    (shaped * sign).clamp(-1.0, 1.0)
}

pub fn apply_slew_limit(
    current: f64,
    target: f64,
    slew_ms: f64,
    block_frames: usize,
    sample_rate_hz: u32,
) -> f64 {
    if !target.is_finite() {
        return current;
    }
    if !current.is_finite() || slew_ms <= 0.0 || sample_rate_hz == 0 || block_frames == 0 {
        return target;
    }
    let dt_ms = (block_frames as f64) * 1000.0 / (sample_rate_hz as f64);
    let alpha = (-dt_ms / slew_ms).exp();
    current * alpha + target * (1.0 - alpha)
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CrossTrackEdge {
    pub route_id: ModRouteId,
    pub source_track_id: TrackId,
    pub target_track_id: TrackId,
    pub delayed_tap: bool,
    pub is_envelope_follower: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TopologyReport {
    pub track_count: usize,
    pub active_edge_count: usize,
    pub delayed_cycle_edge_count: usize,
    pub max_cross_track_hops: usize,
    pub topological_order: Vec<TrackId>,
    pub detected_cycles: Vec<Vec<TrackId>>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModEvalFrameInput {
    pub sample_index: u64,
    pub transport_running: bool,
    pub env_audio_blocks: BTreeMap<ModSourceId, (Vec<f64>, Vec<f64>)>,
    pub target_base_overrides: BTreeMap<ModTargetId, f64>,
}

impl ModEvalFrameInput {
    pub fn empty(sample_index: u64, transport_running: bool) -> Self {
        Self {
            sample_index,
            transport_running,
            env_audio_blocks: BTreeMap::new(),
            target_base_overrides: BTreeMap::new(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModEvalTargetResult {
    pub target_id: ModTargetId,
    pub base_value: f64,
    pub raw_delta_norm: f64,
    pub final_value: f64,
    pub clamped_by_safe_range: bool,
    pub clamped_by_block_delta: bool,
    pub contributing_routes: Vec<ModRouteId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModEvalFrameReport {
    pub revision: MatrixRevision,
    pub sample_index: u64,
    pub source_outputs: BTreeMap<ModSourceId, f64>,
    pub target_results: BTreeMap<ModTargetId, ModEvalTargetResult>,
    pub active_route_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModAuditEntry {
    pub sequence: u64,
    pub revision: MatrixRevision,
    pub kind: ModAuditEventKind,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MatrixStats {
    pub source_count: usize,
    pub lfo_source_count: usize,
    pub env_follower_source_count: usize,
    pub target_count: usize,
    pub route_count: usize,
    pub enabled_route_count: usize,
    pub muted_route_count: usize,
    pub solo_route_count: usize,
    pub cross_track_route_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ModMatrixSnapshot {
    pub revision: MatrixRevision,
    pub sample_rate_hz: u32,
    pub block_frames: usize,
    pub bpm: f64,
    pub policy: DepthConstraintPolicy,
    pub sources: BTreeMap<ModSourceId, ModSourceSpec>,
    pub targets: BTreeMap<ModTargetId, ModTargetSpec>,
    pub routes: BTreeMap<ModRouteId, ModRouteSpec>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ModMatrixDiff {
    pub from_revision: MatrixRevision,
    pub to_revision: MatrixRevision,
    pub added_sources: BTreeSet<ModSourceId>,
    pub removed_sources: BTreeSet<ModSourceId>,
    pub added_targets: BTreeSet<ModTargetId>,
    pub removed_targets: BTreeSet<ModTargetId>,
    pub added_routes: BTreeSet<ModRouteId>,
    pub removed_routes: BTreeSet<ModRouteId>,
    pub modified_routes: BTreeSet<ModRouteId>,
}

pub fn diff_snapshots(prev: &ModMatrixSnapshot, next: &ModMatrixSnapshot) -> ModMatrixDiff {
    let prev_src: BTreeSet<ModSourceId> = prev.sources.keys().copied().collect();
    let next_src: BTreeSet<ModSourceId> = next.sources.keys().copied().collect();
    let prev_tgt: BTreeSet<ModTargetId> = prev.targets.keys().copied().collect();
    let next_tgt: BTreeSet<ModTargetId> = next.targets.keys().copied().collect();
    let prev_rt: BTreeSet<ModRouteId> = prev.routes.keys().copied().collect();
    let next_rt: BTreeSet<ModRouteId> = next.routes.keys().copied().collect();
    let mut modified_routes = BTreeSet::new();
    for route_id in prev_rt.intersection(&next_rt) {
        if prev.routes.get(route_id) != next.routes.get(route_id) {
            modified_routes.insert(*route_id);
        }
    }
    ModMatrixDiff {
        from_revision: prev.revision,
        to_revision: next.revision,
        added_sources: next_src.difference(&prev_src).copied().collect(),
        removed_sources: prev_src.difference(&next_src).copied().collect(),
        added_targets: next_tgt.difference(&prev_tgt).copied().collect(),
        removed_targets: prev_tgt.difference(&next_tgt).copied().collect(),
        added_routes: next_rt.difference(&prev_rt).copied().collect(),
        removed_routes: prev_rt.difference(&next_rt).copied().collect(),
        modified_routes,
    }
}

#[derive(Debug, Clone)]
pub struct ModMatrixSpec {
    revision: MatrixRevision,
    sample_rate_hz: u32,
    block_frames: usize,
    bpm: f64,
    policy: DepthConstraintPolicy,
    sources: BTreeMap<ModSourceId, ModSourceSpec>,
    targets: BTreeMap<ModTargetId, ModTargetSpec>,
    routes: BTreeMap<ModRouteId, ModRouteSpec>,
    env_states: BTreeMap<ModSourceId, EnvelopeFollowerState>,
    route_slew_states: BTreeMap<ModRouteId, f64>,
    target_prev_values: BTreeMap<ModTargetId, f64>,
    audit_log: Vec<ModAuditEntry>,
    next_audit_seq: u64,
}

impl ModMatrixSpec {
    pub fn new(
        policy: DepthConstraintPolicy,
        sample_rate_hz: u32,
        block_frames: usize,
        bpm: f64,
    ) -> Result<Self, ModMatrixError> {
        policy.validate()?;
        validate_sample_rate(sample_rate_hz)?;
        validate_block_frames(block_frames)?;
        validate_bpm(bpm)?;
        Ok(Self {
            revision: MatrixRevision(0),
            sample_rate_hz,
            block_frames,
            bpm,
            policy,
            sources: BTreeMap::new(),
            targets: BTreeMap::new(),
            routes: BTreeMap::new(),
            env_states: BTreeMap::new(),
            route_slew_states: BTreeMap::new(),
            target_prev_values: BTreeMap::new(),
            audit_log: Vec::new(),
            next_audit_seq: 1,
        })
    }

    pub fn default_matrix() -> Self {
        Self {
            revision: MatrixRevision(0),
            sample_rate_hz: 48_000,
            block_frames: 256,
            bpm: 120.0,
            policy: DepthConstraintPolicy::default(),
            sources: BTreeMap::new(),
            targets: BTreeMap::new(),
            routes: BTreeMap::new(),
            env_states: BTreeMap::new(),
            route_slew_states: BTreeMap::new(),
            target_prev_values: BTreeMap::new(),
            audit_log: Vec::new(),
            next_audit_seq: 1,
        }
    }

    pub fn revision(&self) -> MatrixRevision {
        self.revision
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn block_frames(&self) -> usize {
        self.block_frames
    }

    pub fn bpm(&self) -> f64 {
        self.bpm
    }

    pub fn policy(&self) -> &DepthConstraintPolicy {
        &self.policy
    }

    pub fn sources(&self) -> &BTreeMap<ModSourceId, ModSourceSpec> {
        &self.sources
    }

    pub fn targets(&self) -> &BTreeMap<ModTargetId, ModTargetSpec> {
        &self.targets
    }

    pub fn routes(&self) -> &BTreeMap<ModRouteId, ModRouteSpec> {
        &self.routes
    }

    pub fn audit_log(&self) -> &[ModAuditEntry] {
        &self.audit_log
    }

    fn record_audit(&mut self, kind: ModAuditEventKind, detail: String) {
        self.revision = MatrixRevision(self.revision.0 + 1);
        let entry = ModAuditEntry {
            sequence: self.next_audit_seq,
            revision: self.revision,
            kind,
            detail,
        };
        self.next_audit_seq += 1;
        self.audit_log.push(entry);
    }

    pub fn set_bpm(&mut self, bpm: f64) -> Result<(), ModMatrixError> {
        validate_bpm(bpm)?;
        self.bpm = bpm;
        self.record_audit(
            ModAuditEventKind::ConfigUpdated,
            format!("更新速度为 {bpm:.2} BPM"),
        );
        Ok(())
    }

    pub fn set_sample_rate(&mut self, sample_rate_hz: u32) -> Result<(), ModMatrixError> {
        validate_sample_rate(sample_rate_hz)?;
        self.sample_rate_hz = sample_rate_hz;
        self.record_audit(
            ModAuditEventKind::ConfigUpdated,
            format!("更新采样率为 {sample_rate_hz} Hz"),
        );
        Ok(())
    }

    pub fn set_block_frames(&mut self, block_frames: usize) -> Result<(), ModMatrixError> {
        validate_block_frames(block_frames)?;
        self.block_frames = block_frames;
        self.record_audit(
            ModAuditEventKind::ConfigUpdated,
            format!("更新块大小为 {block_frames} 帧"),
        );
        Ok(())
    }

    pub fn register_source(&mut self, source: ModSourceSpec) -> Result<(), ModMatrixError> {
        source.validate()?;
        if self.sources.contains_key(&source.source_id) {
            return Err(ModMatrixError::DuplicateSourceId(source.source_id.0));
        }
        let id = source.source_id;
        let label = source.label.clone();
        if source.is_envelope_follower() {
            self.env_states.insert(id, EnvelopeFollowerState::default());
        }
        self.sources.insert(id, source);
        self.record_audit(
            ModAuditEventKind::SourceRegistered,
            format!("注册调制源 {} ({label})", id.0),
        );
        Ok(())
    }

    pub fn update_source(&mut self, source: ModSourceSpec) -> Result<(), ModMatrixError> {
        source.validate()?;
        let id = source.source_id;
        if !self.sources.contains_key(&id) {
            return Err(ModMatrixError::SourceNotFound(id.0));
        }
        if source.is_envelope_follower() {
            self.env_states.entry(id).or_default();
        } else {
            self.env_states.remove(&id);
        }
        let label = source.label.clone();
        self.sources.insert(id, source);
        self.record_audit(
            ModAuditEventKind::SourceUpdated,
            format!("更新调制源 {} ({label})", id.0),
        );
        Ok(())
    }

    pub fn remove_source(
        &mut self,
        source_id: ModSourceId,
    ) -> Result<ModSourceSpec, ModMatrixError> {
        if !self.sources.contains_key(&source_id) {
            return Err(ModMatrixError::SourceNotFound(source_id.0));
        }
        let ref_count = self
            .routes
            .values()
            .filter(|r| r.source_id == source_id)
            .count();
        if ref_count > 0 {
            return Err(ModMatrixError::SourceStillReferenced {
                source_id: source_id.0,
                route_count: ref_count,
            });
        }
        self.env_states.remove(&source_id);
        let removed = self
            .sources
            .remove(&source_id)
            .ok_or(ModMatrixError::SourceNotFound(source_id.0))?;
        self.record_audit(
            ModAuditEventKind::SourceRemoved,
            format!("移除调制源 {}", source_id.0),
        );
        Ok(removed)
    }

    pub fn register_target(&mut self, target: ModTargetSpec) -> Result<(), ModMatrixError> {
        target.validate()?;
        if self.targets.contains_key(&target.target_id) {
            return Err(ModMatrixError::DuplicateTargetId(target.target_id.0));
        }
        let id = target.target_id;
        let label = target.label.clone();
        self.target_prev_values.insert(id, target.base_value);
        self.targets.insert(id, target);
        self.record_audit(
            ModAuditEventKind::TargetRegistered,
            format!("注册调制目标 {} ({label})", id.0),
        );
        Ok(())
    }

    pub fn update_target(&mut self, target: ModTargetSpec) -> Result<(), ModMatrixError> {
        target.validate()?;
        let id = target.target_id;
        if !self.targets.contains_key(&id) {
            return Err(ModMatrixError::TargetNotFound(id.0));
        }
        let label = target.label.clone();
        self.targets.insert(id, target);
        self.record_audit(
            ModAuditEventKind::TargetUpdated,
            format!("更新调制目标 {} ({label})", id.0),
        );
        Ok(())
    }

    pub fn remove_target(
        &mut self,
        target_id: ModTargetId,
    ) -> Result<ModTargetSpec, ModMatrixError> {
        if !self.targets.contains_key(&target_id) {
            return Err(ModMatrixError::TargetNotFound(target_id.0));
        }
        let ref_count = self
            .routes
            .values()
            .filter(|r| r.target_id == target_id)
            .count();
        if ref_count > 0 {
            return Err(ModMatrixError::TargetStillReferenced {
                target_id: target_id.0,
                route_count: ref_count,
            });
        }
        self.target_prev_values.remove(&target_id);
        let removed = self
            .targets
            .remove(&target_id)
            .ok_or(ModMatrixError::TargetNotFound(target_id.0))?;
        self.record_audit(
            ModAuditEventKind::TargetRemoved,
            format!("移除调制目标 {}", target_id.0),
        );
        Ok(removed)
    }

    pub fn add_route(&mut self, mut route: ModRouteSpec) -> Result<RouteStatus, ModMatrixError> {
        route.validate()?;
        if self.routes.contains_key(&route.route_id) {
            return Err(ModMatrixError::DuplicateRouteId(route.route_id.0));
        }
        let source = self
            .sources
            .get(&route.source_id)
            .ok_or(ModMatrixError::SourceNotFound(route.source_id.0))?
            .clone();
        let target = self
            .targets
            .get(&route.target_id)
            .ok_or(ModMatrixError::TargetNotFound(route.target_id.0))?
            .clone();
        if self
            .routes
            .values()
            .any(|r| r.source_id == route.source_id && r.target_id == route.target_id)
        {
            return Err(ModMatrixError::DuplicateRoutePair {
                source_id: route.source_id.0,
                target_id: route.target_id.0,
            });
        }
        if target.is_locked() {
            return Err(ModMatrixError::TargetAutomationLocked(target.target_id.0));
        }
        let src_track = source.signal_origin_track();
        let is_cross_track = src_track != target.track_id;
        if is_cross_track && !target.allow_cross_track {
            return Err(ModMatrixError::CrossTrackForbidden(target.target_id.0));
        }
        if source.is_envelope_follower()
            && self.policy.forbid_self_track_env_feedback
            && src_track == target.track_id
            && !route.requires_delay_tap
        {
            return Err(ModMatrixError::SelfFeedbackForbidden {
                track_id: target.track_id.0,
                route_id: route.route_id.0,
            });
        }
        if source.is_envelope_follower()
            && self.policy.forbid_master_target_from_submix_env
            && target.track_role == TrackRole::MasterTrack
            && source.owner_track_role != TrackRole::MasterTrack
        {
            return Err(ModMatrixError::MasterFeedbackFromSubmixForbidden {
                source_track_id: src_track.0,
                target_track_id: target.track_id.0,
            });
        }
        if self.routes.len() >= self.policy.max_total_routes {
            return Err(ModMatrixError::DepthConstraintViolated {
                kind: DepthViolationKind::TotalRoutesExceeded,
                detail: format!("总路由数已达上限 {}", self.policy.max_total_routes),
            });
        }
        let fan_out = self
            .routes
            .values()
            .filter(|r| r.source_id == route.source_id)
            .count();
        if fan_out >= self.policy.max_per_source_fan_out {
            return Err(ModMatrixError::DepthConstraintViolated {
                kind: DepthViolationKind::FanOutExceeded,
                detail: format!(
                    "调制源 {} 扇出数已达上限 {}",
                    route.source_id.0, self.policy.max_per_source_fan_out
                ),
            });
        }
        let fan_in = self
            .routes
            .values()
            .filter(|r| r.target_id == route.target_id)
            .count();
        if fan_in >= self.policy.max_per_target_fan_in {
            return Err(ModMatrixError::DepthConstraintViolated {
                kind: DepthViolationKind::FanInExceeded,
                detail: format!(
                    "调制目标 {} 扇入数已达上限 {}",
                    route.target_id.0, self.policy.max_per_target_fan_in
                ),
            });
        }
        if target.safety_tier == TargetSafetyTier::GainSensitive
            && route.slew_ms < self.policy.min_slew_ms_for_gain_sensitive
        {
            return Err(ModMatrixError::DepthConstraintViolated {
                kind: DepthViolationKind::SlewTooFastForGainTarget,
                detail: format!(
                    "增益敏感目标 {} 要求平滑斜率不少于 {:.2} 毫秒",
                    target.target_id.0, self.policy.min_slew_ms_for_gain_sensitive
                ),
            });
        }
        if target.safety_tier == TargetSafetyTier::PitchSensitive {
            let max_st = route.effective_abs_depth() * target.span();
            if target.unit == DomainUnit::Semitones && max_st > self.policy.max_pitch_mod_semitones
            {
                return Err(ModMatrixError::DepthConstraintViolated {
                    kind: DepthViolationKind::PitchRangeExceedsLimit,
                    detail: format!(
                        "音高调制幅度 {:.2} 半音超过上限 {:.2} 半音",
                        max_st, self.policy.max_pitch_mod_semitones
                    ),
                });
            }
        }
        let mut clamped = false;
        let single_cap = self.policy.max_single_route_depth;
        if route.depth.abs() > single_cap {
            match self.policy.clamp_mode {
                DepthClampMode::Reject => {
                    return Err(ModMatrixError::DepthConstraintViolated {
                        kind: DepthViolationKind::SingleRouteExceedsLimit,
                        detail: format!(
                            "路由 {} 深度 {:.3} 超过单路由上限 {:.3}",
                            route.route_id.0,
                            route.depth.abs(),
                            single_cap
                        ),
                    });
                }
                DepthClampMode::HardClamp | DepthClampMode::ProportionalScale => {
                    route.depth = route.depth.clamp(-single_cap, single_cap);
                    clamped = true;
                }
            }
        }
        let sum_limit = target
            .max_cumulative_depth
            .unwrap_or(self.policy.max_per_target_abs_depth_sum)
            .min(self.policy.max_per_target_abs_depth_sum);
        let existing_sum: f64 = self
            .routes
            .values()
            .filter(|r| r.target_id == route.target_id && r.enabled && !r.muted)
            .map(|r| r.effective_abs_depth())
            .sum();
        let incoming_eff = if route.enabled && !route.muted {
            route.effective_abs_depth()
        } else {
            0.0
        };
        if existing_sum + incoming_eff > sum_limit + 1.0e-9 {
            match self.policy.clamp_mode {
                DepthClampMode::Reject => {
                    return Err(ModMatrixError::DepthConstraintViolated {
                        kind: DepthViolationKind::TargetSumExceedsLimit,
                        detail: format!(
                            "目标 {} 累计深度 {:.3} 超过上限 {:.3}",
                            target.target_id.0,
                            existing_sum + incoming_eff,
                            sum_limit
                        ),
                    });
                }
                DepthClampMode::HardClamp => {
                    let remain = (sum_limit - existing_sum).max(0.0);
                    let safe_via = route.via_scale.max(1.0e-9);
                    let max_new_depth = remain / safe_via;
                    let sign = if route.depth < 0.0 { -1.0 } else { 1.0 };
                    route.depth = max_new_depth * sign;
                    clamped = true;
                }
                DepthClampMode::ProportionalScale => {
                    clamped = true;
                }
            }
        }
        let route_id = route.route_id;
        let target_id = route.target_id;
        route.status = if !source.enabled {
            RouteStatus::DisabledBySource
        } else if clamped {
            RouteStatus::ClampedByPolicy
        } else if route.solo {
            RouteStatus::Soloed
        } else if route.muted || !route.enabled {
            RouteStatus::Muted
        } else {
            RouteStatus::Active
        };
        self.routes.insert(route_id, route);
        self.route_slew_states.insert(route_id, 0.0);
        if let Err(err) = self.validate_topology() {
            self.routes.remove(&route_id);
            self.route_slew_states.remove(&route_id);
            return Err(err);
        }
        if clamped && self.policy.clamp_mode == DepthClampMode::ProportionalScale {
            let _ = self.normalize_target_depths(target_id)?;
        }
        let final_status = self
            .routes
            .get(&route_id)
            .map(|r| r.status)
            .unwrap_or(RouteStatus::Active);
        self.record_audit(
            ModAuditEventKind::RouteAdded,
            format!("新增调制路由 {} 指向目标 {}", route_id.0, target_id.0),
        );
        Ok(final_status)
    }

    pub fn update_route_depth(
        &mut self,
        route_id: ModRouteId,
        new_depth: f64,
    ) -> Result<f64, ModMatrixError> {
        let depth = ensure_finite(new_depth, "调制深度")?;
        if !(-2.0..=2.0).contains(&depth) {
            return Err(ModMatrixError::DepthConstraintViolated {
                kind: DepthViolationKind::SingleRouteExceedsLimit,
                detail: format!("绝对深度 {depth:.3} 超出绝对硬上限 2.0"),
            });
        }
        let (target_id, old_depth, via_scale, enabled, muted) = {
            let route = self
                .routes
                .get(&route_id)
                .ok_or(ModMatrixError::RouteNotFound(route_id.0))?;
            (
                route.target_id,
                route.depth,
                route.via_scale,
                route.enabled,
                route.muted,
            )
        };
        let target = self
            .targets
            .get(&target_id)
            .ok_or(ModMatrixError::TargetNotFound(target_id.0))?
            .clone();
        let single_cap = self.policy.max_single_route_depth;
        let mut applied_depth = depth;
        if applied_depth.abs() > single_cap {
            match self.policy.clamp_mode {
                DepthClampMode::Reject => {
                    return Err(ModMatrixError::DepthConstraintViolated {
                        kind: DepthViolationKind::SingleRouteExceedsLimit,
                        detail: format!(
                            "路由 {} 深度 {:.3} 超过单路由上限 {:.3}",
                            route_id.0,
                            applied_depth.abs(),
                            single_cap
                        ),
                    });
                }
                DepthClampMode::HardClamp | DepthClampMode::ProportionalScale => {
                    applied_depth = applied_depth.clamp(-single_cap, single_cap);
                }
            }
        }
        let sum_limit = target
            .max_cumulative_depth
            .unwrap_or(self.policy.max_per_target_abs_depth_sum)
            .min(self.policy.max_per_target_abs_depth_sum);
        let other_sum: f64 = self
            .routes
            .values()
            .filter(|r| r.route_id != route_id && r.target_id == target_id && r.enabled && !r.muted)
            .map(|r| r.effective_abs_depth())
            .sum();
        let new_eff = if enabled && !muted {
            (applied_depth * via_scale).abs()
        } else {
            0.0
        };
        if other_sum + new_eff > sum_limit + 1.0e-9 {
            match self.policy.clamp_mode {
                DepthClampMode::Reject => {
                    return Err(ModMatrixError::DepthConstraintViolated {
                        kind: DepthViolationKind::TargetSumExceedsLimit,
                        detail: format!(
                            "目标 {} 累计深度 {:.3} 超过上限 {:.3}",
                            target_id.0,
                            other_sum + new_eff,
                            sum_limit
                        ),
                    });
                }
                DepthClampMode::HardClamp => {
                    let remain = (sum_limit - other_sum).max(0.0);
                    let sign = if applied_depth < 0.0 { -1.0 } else { 1.0 };
                    applied_depth = (remain / via_scale.max(1.0e-9)) * sign;
                }
                DepthClampMode::ProportionalScale => {}
            }
        }
        if let Some(route) = self.routes.get_mut(&route_id) {
            route.depth = applied_depth;
            if (applied_depth - depth).abs() > 1.0e-9 {
                route.status = RouteStatus::ClampedByPolicy;
            }
        }
        if self.policy.clamp_mode == DepthClampMode::ProportionalScale
            && other_sum + new_eff > sum_limit + 1.0e-9
        {
            let _ = self.normalize_target_depths(target_id)?;
        }
        let final_depth = self
            .routes
            .get(&route_id)
            .map(|r| r.depth)
            .unwrap_or(old_depth);
        self.record_audit(
            ModAuditEventKind::RouteDepthUpdated,
            format!(
                "路由 {} 深度由 {old_depth:.3} 调整为 {final_depth:.3}",
                route_id.0
            ),
        );
        Ok(final_depth)
    }

    pub fn set_route_enabled(
        &mut self,
        route_id: ModRouteId,
        enabled: bool,
    ) -> Result<(), ModMatrixError> {
        let route = self
            .routes
            .get_mut(&route_id)
            .ok_or(ModMatrixError::RouteNotFound(route_id.0))?;
        route.enabled = enabled;
        route.status = if !enabled || route.muted {
            RouteStatus::Muted
        } else if route.solo {
            RouteStatus::Soloed
        } else {
            RouteStatus::Active
        };
        self.record_audit(
            ModAuditEventKind::RouteFlagUpdated,
            format!("路由 {} 启用状态设为 {enabled}", route_id.0),
        );
        Ok(())
    }

    pub fn set_route_muted(
        &mut self,
        route_id: ModRouteId,
        muted: bool,
    ) -> Result<(), ModMatrixError> {
        let route = self
            .routes
            .get_mut(&route_id)
            .ok_or(ModMatrixError::RouteNotFound(route_id.0))?;
        route.muted = muted;
        route.status = if muted || !route.enabled {
            RouteStatus::Muted
        } else if route.solo {
            RouteStatus::Soloed
        } else {
            RouteStatus::Active
        };
        self.record_audit(
            ModAuditEventKind::RouteFlagUpdated,
            format!("路由 {} 静音状态设为 {muted}", route_id.0),
        );
        Ok(())
    }

    pub fn set_route_solo(
        &mut self,
        route_id: ModRouteId,
        solo: bool,
    ) -> Result<(), ModMatrixError> {
        let route = self
            .routes
            .get_mut(&route_id)
            .ok_or(ModMatrixError::RouteNotFound(route_id.0))?;
        route.solo = solo;
        route.status = if solo && route.enabled && !route.muted {
            RouteStatus::Soloed
        } else if !route.enabled || route.muted {
            RouteStatus::Muted
        } else {
            RouteStatus::Active
        };
        self.record_audit(
            ModAuditEventKind::RouteFlagUpdated,
            format!("路由 {} 独奏状态设为 {solo}", route_id.0),
        );
        Ok(())
    }

    pub fn remove_route(&mut self, route_id: ModRouteId) -> Result<ModRouteSpec, ModMatrixError> {
        let removed = self
            .routes
            .remove(&route_id)
            .ok_or(ModMatrixError::RouteNotFound(route_id.0))?;
        self.route_slew_states.remove(&route_id);
        self.record_audit(
            ModAuditEventKind::RouteRemoved,
            format!("移除调制路由 {}", route_id.0),
        );
        Ok(removed)
    }

    pub fn check_depth_budget_for_target(
        &self,
        target_id: ModTargetId,
    ) -> Result<Vec<DepthViolation>, ModMatrixError> {
        let target = self
            .targets
            .get(&target_id)
            .ok_or(ModMatrixError::TargetNotFound(target_id.0))?;
        let mut violations = Vec::new();
        let mut sum = 0.0;
        for route in self.routes.values() {
            if route.target_id != target_id || !route.enabled || route.muted {
                continue;
            }
            if route.depth.abs() > self.policy.max_single_route_depth + 1.0e-9 {
                violations.push(DepthViolation {
                    kind: DepthViolationKind::SingleRouteExceedsLimit,
                    route_id: Some(route.route_id),
                    target_id: Some(target_id),
                    source_id: Some(route.source_id),
                    actual: route.depth.abs(),
                    limit: self.policy.max_single_route_depth,
                    message: format!("路由 {} 单深度超出上限", route.route_id.0),
                });
            }
            sum += route.effective_abs_depth();
        }
        let policy_limit = self.policy.max_per_target_abs_depth_sum;
        if sum > policy_limit + 1.0e-9 {
            violations.push(DepthViolation {
                kind: DepthViolationKind::TargetSumExceedsLimit,
                route_id: None,
                target_id: Some(target_id),
                source_id: None,
                actual: sum,
                limit: policy_limit,
                message: format!("目标 {} 累计深度超出策略上限", target_id.0),
            });
        }
        if let Some(custom_cap) = target.max_cumulative_depth
            && sum > custom_cap + 1.0e-9
        {
            violations.push(DepthViolation {
                kind: DepthViolationKind::TargetCustomDepthExceedsLimit,
                route_id: None,
                target_id: Some(target_id),
                source_id: None,
                actual: sum,
                limit: custom_cap,
                message: format!("目标 {} 累计深度超出目标自定义上限", target_id.0),
            });
        }
        Ok(violations)
    }

    pub fn normalize_target_depths(
        &mut self,
        target_id: ModTargetId,
    ) -> Result<Vec<DepthClampResult>, ModMatrixError> {
        let target = self
            .targets
            .get(&target_id)
            .ok_or(ModMatrixError::TargetNotFound(target_id.0))?;
        let sum_limit = target
            .max_cumulative_depth
            .unwrap_or(self.policy.max_per_target_abs_depth_sum)
            .min(self.policy.max_per_target_abs_depth_sum);
        let active_ids: Vec<ModRouteId> = self
            .routes
            .values()
            .filter(|r| r.target_id == target_id && r.enabled && !r.muted)
            .map(|r| r.route_id)
            .collect();
        let total: f64 = active_ids
            .iter()
            .filter_map(|id| self.routes.get(id))
            .map(|r| r.effective_abs_depth())
            .sum();
        if total <= sum_limit + 1.0e-9 || total <= 1.0e-12 {
            return Ok(Vec::new());
        }
        let scale = sum_limit / total;
        let mut results = Vec::new();
        for id in active_ids {
            if let Some(route) = self.routes.get_mut(&id) {
                let prev = route.depth;
                route.depth = prev * scale;
                route.status = RouteStatus::ClampedByPolicy;
                results.push(DepthClampResult {
                    route_id: id,
                    previous_depth: prev,
                    clamped_depth: route.depth,
                });
            }
        }
        self.record_audit(
            ModAuditEventKind::DepthNormalized,
            format!(
                "目标 {} 执行比例缩放，系数 {scale:.4}，调整 {} 条路由",
                target_id.0,
                results.len()
            ),
        );
        Ok(results)
    }

    pub fn preview_effective_depths(&self, target_id: ModTargetId) -> BTreeMap<ModRouteId, f64> {
        let mut map = BTreeMap::new();
        for route in self.routes.values() {
            if route.target_id == target_id && route.enabled && !route.muted {
                map.insert(route.route_id, route.depth * route.via_scale);
            }
        }
        map
    }

    pub fn validate_topology(&self) -> Result<TopologyReport, ModMatrixError> {
        let mut tracks = BTreeSet::new();
        let mut edges = Vec::new();
        let mut adj: BTreeMap<TrackId, BTreeSet<TrackId>> = BTreeMap::new();
        let mut delayed_edges = 0usize;
        for route in self.routes.values() {
            if !route.enabled {
                continue;
            }
            let Some(source) = self.sources.get(&route.source_id) else {
                continue;
            };
            let Some(target) = self.targets.get(&route.target_id) else {
                continue;
            };
            let src_track = source.signal_origin_track();
            let dst_track = target.track_id;
            tracks.insert(src_track);
            tracks.insert(dst_track);
            if src_track == dst_track {
                continue;
            }
            if route.requires_delay_tap && self.policy.allow_cycle_via_delayed_tap {
                delayed_edges += 1;
                edges.push(CrossTrackEdge {
                    route_id: route.route_id,
                    source_track_id: src_track,
                    target_track_id: dst_track,
                    delayed_tap: true,
                    is_envelope_follower: source.is_envelope_follower(),
                });
                continue;
            }
            adj.entry(src_track).or_default().insert(dst_track);
            adj.entry(dst_track).or_default();
            edges.push(CrossTrackEdge {
                route_id: route.route_id,
                source_track_id: src_track,
                target_track_id: dst_track,
                delayed_tap: false,
                is_envelope_follower: source.is_envelope_follower(),
            });
        }
        let mut indegree: BTreeMap<TrackId, usize> = BTreeMap::new();
        for track in &tracks {
            indegree.insert(*track, 0);
        }
        for neighbors in adj.values() {
            for dst in neighbors {
                *indegree.entry(*dst).or_insert(0) += 1;
            }
        }
        let mut queue: Vec<TrackId> = indegree
            .iter()
            .filter(|(_, deg)| **deg == 0)
            .map(|(t, _)| *t)
            .collect();
        queue.sort();
        let mut order = Vec::new();
        let mut hop_depth: BTreeMap<TrackId, usize> = BTreeMap::new();
        for t in &queue {
            hop_depth.insert(*t, 0);
        }
        let mut cursor = 0usize;
        while cursor < queue.len() {
            let node = queue[cursor];
            cursor += 1;
            order.push(node);
            let cur_hop = hop_depth.get(&node).copied().unwrap_or(0);
            if let Some(neighbors) = adj.get(&node) {
                for next in neighbors {
                    let next_hop = cur_hop + 1;
                    let entry = hop_depth.entry(*next).or_insert(0);
                    if next_hop > *entry {
                        *entry = next_hop;
                    }
                    if let Some(deg) = indegree.get_mut(next) {
                        *deg -= 1;
                        if *deg == 0 {
                            queue.push(*next);
                        }
                    }
                }
            }
        }
        if order.len() < tracks.len() {
            let mut cycle_tracks = Vec::new();
            for (t, deg) in &indegree {
                if *deg > 0 {
                    cycle_tracks.push(t.0);
                }
            }
            cycle_tracks.sort();
            return Err(ModMatrixError::CrossTrackCycleDetected { cycle_tracks });
        }
        let max_hops = hop_depth.values().copied().max().unwrap_or(0);
        if max_hops > self.policy.max_cross_track_hops {
            return Err(ModMatrixError::CrossTrackHopLimitExceeded {
                hops: max_hops,
                max_hops: self.policy.max_cross_track_hops,
            });
        }
        Ok(TopologyReport {
            track_count: tracks.len(),
            active_edge_count: edges.len(),
            delayed_cycle_edge_count: delayed_edges,
            max_cross_track_hops: max_hops,
            topological_order: order,
            detected_cycles: Vec::new(),
        })
    }

    pub fn validate_matrix(&self) -> Result<TopologyReport, ModMatrixError> {
        self.policy.validate()?;
        for source in self.sources.values() {
            source.validate()?;
        }
        for target in self.targets.values() {
            target.validate()?;
        }
        for route in self.routes.values() {
            route.validate()?;
            if !self.sources.contains_key(&route.source_id) {
                return Err(ModMatrixError::SourceNotFound(route.source_id.0));
            }
            if !self.targets.contains_key(&route.target_id) {
                return Err(ModMatrixError::TargetNotFound(route.target_id.0));
            }
        }
        for target_id in self.targets.keys() {
            let violations = self.check_depth_budget_for_target(*target_id)?;
            if let Some(first) = violations.into_iter().next() {
                return Err(ModMatrixError::DepthConstraintViolated {
                    kind: first.kind,
                    detail: first.message,
                });
            }
        }
        self.validate_topology()
    }

    pub fn evaluate_frame(
        &mut self,
        input: &ModEvalFrameInput,
    ) -> Result<ModEvalFrameReport, ModMatrixError> {
        let mut source_outputs = BTreeMap::new();
        for (source_id, source) in &self.sources {
            let raw = if !source.enabled {
                0.0
            } else {
                match &source.kind {
                    ModSourceKind::Lfo(lfo) => lfo.evaluate_at_sample(
                        input.sample_index,
                        self.sample_rate_hz,
                        self.bpm,
                        input.transport_running,
                    )?,
                    ModSourceKind::EnvelopeFollower(env) => {
                        let state = self.env_states.entry(*source_id).or_default();
                        if let Some((left, right)) = input.env_audio_blocks.get(source_id) {
                            env.process_block(state, left, right, self.sample_rate_hz)?
                        } else {
                            state.last_output
                        }
                    }
                }
            };
            source_outputs.insert(*source_id, source.apply_output_trim(raw));
        }

        let any_solo_by_target: BTreeMap<ModTargetId, bool> = {
            let mut map = BTreeMap::new();
            for route in self.routes.values() {
                if route.enabled && !route.muted && route.solo {
                    map.insert(route.target_id, true);
                }
            }
            map
        };

        let mut target_results = BTreeMap::new();
        let mut active_route_count = 0usize;

        for (target_id, target) in &self.targets {
            let base = input
                .target_base_overrides
                .get(target_id)
                .copied()
                .unwrap_or(target.base_value);
            let target_has_solo = any_solo_by_target.get(target_id).copied().unwrap_or(false);
            let span = target.span();
            let base_norm = ((base - target.min_value) / span).clamp(0.0, 1.0);
            let mut accum_additive = 0.0;
            let mut accum_mult = 1.0;
            let mut override_pick: Option<(i16, f64)> = None;
            let mut contributing_routes = Vec::new();

            for route in self.routes.values() {
                if route.target_id != *target_id || !route.enabled || route.muted {
                    continue;
                }
                if target_has_solo && !route.solo {
                    continue;
                }
                let src_val = source_outputs.get(&route.source_id).copied().unwrap_or(0.0);
                let shaped =
                    apply_mod_curve(src_val, route.curve, route.curve_amount, route.deadzone);
                let raw_contrib = (shaped * route.depth * route.via_scale) + route.offset;
                let prev_slew = self
                    .route_slew_states
                    .get(&route.route_id)
                    .copied()
                    .unwrap_or(0.0);
                let smoothed = apply_slew_limit(
                    prev_slew,
                    raw_contrib,
                    route.slew_ms,
                    self.block_frames,
                    self.sample_rate_hz,
                );
                self.route_slew_states.insert(route.route_id, smoothed);
                active_route_count += 1;
                contributing_routes.push(route.route_id);

                match route.combine_mode {
                    ModCombineMode::Additive => {
                        accum_additive += smoothed;
                    }
                    ModCombineMode::Multiplicative => {
                        accum_mult *= (1.0 + smoothed).clamp(0.0, 2.0);
                    }
                    ModCombineMode::BipolarCenter => {
                        accum_additive += smoothed * (1.0 - (base_norm - 0.5).abs() * 0.5);
                    }
                    ModCombineMode::OverridePriority => {
                        let replace = match override_pick {
                            None => true,
                            Some((prio, _)) => route.priority >= prio,
                        };
                        if replace {
                            override_pick = Some((route.priority, smoothed));
                        }
                    }
                    ModCombineMode::SoftClipSum => {
                        accum_additive = (accum_additive + smoothed).tanh();
                    }
                }
            }

            let raw_delta_norm = if let Some((_, pick)) = override_pick {
                pick
            } else {
                ((base_norm * accum_mult) - base_norm) + accum_additive
            };
            let candidate_val = base + raw_delta_norm * span;
            let prev_val = self
                .target_prev_values
                .get(target_id)
                .copied()
                .unwrap_or(base);
            let max_step = target.max_abs_delta_per_block;
            let mut clamped_by_block_delta = false;
            let step_limited = if (candidate_val - prev_val).abs() > max_step {
                clamped_by_block_delta = true;
                let dir = if candidate_val > prev_val { 1.0 } else { -1.0 };
                prev_val + dir * max_step
            } else {
                candidate_val
            };
            let safe_val = target.safe_clamp(step_limited);
            let clamped_by_safe_range = (safe_val - step_limited).abs() > 1.0e-12;
            self.target_prev_values.insert(*target_id, safe_val);

            target_results.insert(
                *target_id,
                ModEvalTargetResult {
                    target_id: *target_id,
                    base_value: base,
                    raw_delta_norm,
                    final_value: safe_val,
                    clamped_by_safe_range,
                    clamped_by_block_delta,
                    contributing_routes,
                },
            );
        }

        Ok(ModEvalFrameReport {
            revision: self.revision,
            sample_index: input.sample_index,
            source_outputs,
            target_results,
            active_route_count,
        })
    }

    pub fn stats(&self) -> MatrixStats {
        let mut lfo_source_count = 0usize;
        let mut env_follower_source_count = 0usize;
        for src in self.sources.values() {
            match src.kind {
                ModSourceKind::Lfo(_) => lfo_source_count += 1,
                ModSourceKind::EnvelopeFollower(_) => env_follower_source_count += 1,
            }
        }
        let mut enabled_route_count = 0usize;
        let mut muted_route_count = 0usize;
        let mut solo_route_count = 0usize;
        let mut cross_track_route_count = 0usize;
        for route in self.routes.values() {
            if route.enabled {
                enabled_route_count += 1;
            }
            if route.muted {
                muted_route_count += 1;
            }
            if route.solo {
                solo_route_count += 1;
            }
            if let (Some(src), Some(tgt)) = (
                self.sources.get(&route.source_id),
                self.targets.get(&route.target_id),
            ) && src.signal_origin_track() != tgt.track_id
            {
                cross_track_route_count += 1;
            }
        }
        MatrixStats {
            source_count: self.sources.len(),
            lfo_source_count,
            env_follower_source_count,
            target_count: self.targets.len(),
            route_count: self.routes.len(),
            enabled_route_count,
            muted_route_count,
            solo_route_count,
            cross_track_route_count,
        }
    }

    pub fn take_snapshot(&self) -> ModMatrixSnapshot {
        ModMatrixSnapshot {
            revision: self.revision,
            sample_rate_hz: self.sample_rate_hz,
            block_frames: self.block_frames,
            bpm: self.bpm,
            policy: self.policy.clone(),
            sources: self.sources.clone(),
            targets: self.targets.clone(),
            routes: self.routes.clone(),
        }
    }

    pub fn restore_snapshot(&mut self, snapshot: &ModMatrixSnapshot) -> Result<(), ModMatrixError> {
        snapshot.policy.validate()?;
        validate_sample_rate(snapshot.sample_rate_hz)?;
        validate_block_frames(snapshot.block_frames)?;
        validate_bpm(snapshot.bpm)?;
        for src in snapshot.sources.values() {
            src.validate()?;
        }
        for tgt in snapshot.targets.values() {
            tgt.validate()?;
        }
        for rt in snapshot.routes.values() {
            rt.validate()?;
            if !snapshot.sources.contains_key(&rt.source_id) {
                return Err(ModMatrixError::SourceNotFound(rt.source_id.0));
            }
            if !snapshot.targets.contains_key(&rt.target_id) {
                return Err(ModMatrixError::TargetNotFound(rt.target_id.0));
            }
        }
        self.sample_rate_hz = snapshot.sample_rate_hz;
        self.block_frames = snapshot.block_frames;
        self.bpm = snapshot.bpm;
        self.policy = snapshot.policy.clone();
        self.sources = snapshot.sources.clone();
        self.targets = snapshot.targets.clone();
        self.routes = snapshot.routes.clone();
        self.env_states.clear();
        for (id, src) in &self.sources {
            if src.is_envelope_follower() {
                self.env_states
                    .insert(*id, EnvelopeFollowerState::default());
            }
        }
        self.route_slew_states.clear();
        for id in self.routes.keys() {
            self.route_slew_states.insert(*id, 0.0);
        }
        self.target_prev_values.clear();
        for (id, tgt) in &self.targets {
            self.target_prev_values.insert(*id, tgt.base_value);
        }
        self.record_audit(
            ModAuditEventKind::SnapshotRestored,
            format!("从版本 {} 恢复调制矩阵快照", snapshot.revision.0),
        );
        Ok(())
    }

    pub fn reset_runtime_states(&mut self) {
        for state in self.env_states.values_mut() {
            state.reset();
        }
        for slew in self.route_slew_states.values_mut() {
            *slew = 0.0;
        }
        for (id, tgt) in &self.targets {
            self.target_prev_values.insert(*id, tgt.base_value);
        }
    }

    pub fn convert_db_to_linear(db: f64) -> Result<f64, ModMatrixError> {
        let val = ensure_finite(db, "分贝值")?;
        Ok(db_to_linear(val))
    }

    pub fn convert_linear_to_db(linear: f64) -> Result<f64, ModMatrixError> {
        let val = ensure_finite(linear, "线性幅度")?;
        Ok(linear_to_db(val.max(0.0)))
    }
}

impl Default for ModMatrixSpec {
    fn default() -> Self {
        Self::default_matrix()
    }
}

#[cfg(test)]
mod tests;
