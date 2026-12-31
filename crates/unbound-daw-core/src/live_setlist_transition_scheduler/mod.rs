use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

pub const MAX_SETLIST_CUES: usize = 256;
pub const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
pub const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
pub const MIN_BPM: f64 = 20.0;
pub const MAX_BPM: f64 = 320.0;
pub const MAX_PRELOAD_BUDGET_MIB: u32 = 65_536;
pub const MAX_VOICE_BUDGET: u32 = 4_096;
pub const MAX_TAIL_SPILLOVER_MS: u32 = 60_000;
pub const MAX_CROSSFADE_BARS: u32 = 64;
pub const SETLIST_EXTRA_FIELD_KEY: &str = "live_setlist_transition_scheduler_v1";

const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_64_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SetlistSchedulerError {
    EmptySetlistId,
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidBpm {
        bpm_x100: i64,
    },
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidBudget {
        reason: &'static str,
    },
    EmptyCueId,
    EmptyCueTitle {
        cue_id: String,
    },
    DuplicateCueId {
        cue_id: String,
    },
    CueLimitExceeded {
        max_cues: usize,
    },
    CueNotFound {
        cue_id: String,
    },
    EmptySetlist,
    InvalidCueOrder {
        index: usize,
        len: usize,
    },
    InvalidCrossfadeBars {
        bars: u32,
        max_bars: u32,
    },
    InvalidDurationBars {
        cue_id: String,
        bars: u32,
    },
    InvalidPreloadState {
        cue_id: String,
        reason: &'static str,
    },
    PreloadMemoryBudgetExceeded {
        required_mib: u32,
        limit_mib: u32,
    },
    TailSpilloverVoiceBudgetExceeded {
        required_voices: u32,
        limit_voices: u32,
    },
    TailSpilloverDurationExceeded {
        required_ms: u32,
        max_ms: u32,
    },
    SelfTransitionNotAllowed {
        cue_id: String,
    },
    InvalidJumpTarget {
        cue_id: String,
    },
    NoActiveCue,
}

impl fmt::Display for SetlistSchedulerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySetlistId => write!(f, "演出曲单标识不能为空"),
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(
                    f,
                    "采样率 {sample_rate_hz} Hz 超出有效范围（{MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ} Hz）"
                )
            }
            Self::InvalidBpm { bpm_x100 } => {
                let whole = bpm_x100 / 100;
                let frac = (bpm_x100 % 100).abs();
                write!(
                    f,
                    "速度 {whole}.{frac:02} BPM 超出有效范围（{MIN_BPM:.1}..={MAX_BPM:.1} BPM）"
                )
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(
                    f,
                    "拍号 {numerator}/{denominator} 无效，分子须为 1..=32，分母须为 1/2/4/8/16/32"
                )
            }
            Self::InvalidBudget { reason } => write!(f, "资源预算配置无效：{reason}"),
            Self::EmptyCueId => write!(f, "曲目标识不能为空"),
            Self::EmptyCueTitle { cue_id } => write!(f, "曲目 {cue_id} 的标题不能为空"),
            Self::DuplicateCueId { cue_id } => write!(f, "曲目标识 {cue_id} 重复"),
            Self::CueLimitExceeded { max_cues } => {
                write!(f, "演出曲单数量超过上限 {max_cues}")
            }
            Self::CueNotFound { cue_id } => write!(f, "未找到曲目 {cue_id}"),
            Self::EmptySetlist => write!(f, "演出曲单为空"),
            Self::InvalidCueOrder { index, len } => {
                write!(f, "曲目重排位置 {index} 越界，当前曲目总数 {len}")
            }
            Self::InvalidCrossfadeBars { bars, max_bars } => {
                write!(f, "交叉淡化小节数 {bars} 超出上限 {max_bars}")
            }
            Self::InvalidDurationBars { cue_id, bars } => {
                write!(f, "曲目 {cue_id} 的长度小节数 {bars} 必须大于 0")
            }
            Self::InvalidPreloadState { cue_id, reason } => {
                write!(f, "曲目 {cue_id} 预加载状态切换非法：{reason}")
            }
            Self::PreloadMemoryBudgetExceeded {
                required_mib,
                limit_mib,
            } => {
                write!(
                    f,
                    "预加载内存需求 {required_mib} MiB 超出预算上限 {limit_mib} MiB"
                )
            }
            Self::TailSpilloverVoiceBudgetExceeded {
                required_voices,
                limit_voices,
            } => {
                write!(
                    f,
                    "尾音延展峰值复音数 {required_voices} 超出上限 {limit_voices}"
                )
            }
            Self::TailSpilloverDurationExceeded {
                required_ms,
                max_ms,
            } => {
                write!(f, "尾音延展时长 {required_ms} ms 超出上限 {max_ms} ms")
            }
            Self::SelfTransitionNotAllowed { cue_id } => {
                write!(f, "不允许曲目 {cue_id} 触发指向自身的无缝转场")
            }
            Self::InvalidJumpTarget { cue_id } => {
                write!(f, "跳转目标曲目 {cue_id} 不存在于当前曲单中")
            }
            Self::NoActiveCue => write!(f, "当前没有正在演出的活动曲目"),
        }
    }
}

impl Error for SetlistSchedulerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, SetlistSchedulerError> {
        let valid_denom = matches!(denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if numerator == 0 || numerator > 32 || !valid_denom {
            return Err(SetlistSchedulerError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn samples_per_beat(
        self,
        sample_rate_hz: u32,
        bpm: f64,
    ) -> Result<u64, SetlistSchedulerError> {
        validate_sample_rate(sample_rate_hz)?;
        validate_bpm(bpm)?;
        let quarter_note_samples = (sample_rate_hz as f64) * 60.0 / bpm;
        let beat_scale = 4.0 / (self.denominator as f64);
        let raw = (quarter_note_samples * beat_scale).round();
        if raw < 1.0 || !raw.is_finite() {
            return Err(SetlistSchedulerError::InvalidBpm {
                bpm_x100: (bpm * 100.0).round() as i64,
            });
        }
        Ok(raw as u64)
    }

    pub fn samples_per_bar(
        self,
        sample_rate_hz: u32,
        bpm: f64,
    ) -> Result<u64, SetlistSchedulerError> {
        let beat_samples = self.samples_per_beat(sample_rate_hz, bpm)?;
        Ok(beat_samples.saturating_mul(self.numerator as u64))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum QuantizeGrid {
    Immediate,
    Beat,
    Bar1,
    Bar2,
    Bar4,
    Bar8,
}

impl QuantizeGrid {
    pub fn code(self) -> u8 {
        match self {
            Self::Immediate => 0,
            Self::Beat => 1,
            Self::Bar1 => 2,
            Self::Bar2 => 3,
            Self::Bar4 => 4,
            Self::Bar8 => 5,
        }
    }

    pub fn boundary_samples(
        self,
        sample_rate_hz: u32,
        bpm: f64,
        time_sig: TimeSignature,
    ) -> Result<u64, SetlistSchedulerError> {
        match self {
            Self::Immediate => Ok(0),
            Self::Beat => time_sig.samples_per_beat(sample_rate_hz, bpm),
            Self::Bar1 => time_sig.samples_per_bar(sample_rate_hz, bpm),
            Self::Bar2 => Ok(time_sig
                .samples_per_bar(sample_rate_hz, bpm)?
                .saturating_mul(2)),
            Self::Bar4 => Ok(time_sig
                .samples_per_bar(sample_rate_hz, bpm)?
                .saturating_mul(4)),
            Self::Bar8 => Ok(time_sig
                .samples_per_bar(sample_rate_hz, bpm)?
                .saturating_mul(8)),
        }
    }

    pub fn next_launch_sample(
        self,
        now_sample: u64,
        grid_origin_sample: u64,
        sample_rate_hz: u32,
        bpm: f64,
        time_sig: TimeSignature,
    ) -> Result<u64, SetlistSchedulerError> {
        let step = self.boundary_samples(sample_rate_hz, bpm, time_sig)?;
        if step == 0 {
            return Ok(now_sample);
        }
        if now_sample <= grid_origin_sample {
            return Ok(grid_origin_sample);
        }
        let elapsed = now_sample.saturating_sub(grid_origin_sample);
        let remainder = elapsed % step;
        if remainder == 0 {
            Ok(now_sample)
        } else {
            Ok(now_sample.saturating_add(step.saturating_sub(remainder)))
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum CrossfadeCurve {
    Linear,
    EqualPower,
    SCurve,
    Cut,
}

impl CrossfadeCurve {
    pub fn code(self) -> u8 {
        match self {
            Self::Linear => 0,
            Self::EqualPower => 1,
            Self::SCurve => 2,
            Self::Cut => 3,
        }
    }

    pub fn gain_pair(self, progress: f64) -> (f64, f64) {
        let t = if progress.is_finite() {
            progress.clamp(0.0, 1.0)
        } else {
            0.0
        };
        match self {
            Self::Linear => (1.0 - t, t),
            Self::EqualPower => {
                let angle = t * std::f64::consts::FRAC_PI_2;
                (angle.cos(), angle.sin())
            }
            Self::SCurve => {
                let smooth = t * t * (3.0 - 2.0 * t);
                (1.0 - smooth, smooth)
            }
            Self::Cut => {
                if t < 1.0 {
                    (1.0, 0.0)
                } else {
                    (0.0, 1.0)
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PreloadState {
    Cold,
    Warming,
    Ready,
    Active,
    Draining,
    Evicted,
}

impl PreloadState {
    pub fn code(self) -> u8 {
        match self {
            Self::Cold => 0,
            Self::Warming => 1,
            Self::Ready => 2,
            Self::Active => 3,
            Self::Draining => 4,
            Self::Evicted => 5,
        }
    }

    pub fn occupies_memory(self) -> bool {
        matches!(
            self,
            Self::Warming | Self::Ready | Self::Active | Self::Draining
        )
    }

    pub fn can_transition_to(self, target: Self) -> bool {
        if self == target {
            return true;
        }
        matches!(
            (self, target),
            (Self::Cold, Self::Warming | Self::Evicted)
                | (Self::Warming, Self::Ready | Self::Cold | Self::Evicted)
                | (Self::Ready, Self::Active | Self::Cold | Self::Evicted)
                | (Self::Active, Self::Draining | Self::Cold)
                | (Self::Draining, Self::Cold | Self::Ready | Self::Evicted)
                | (Self::Evicted, Self::Cold | Self::Warming)
        )
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FollowMode {
    Stop,
    AdvanceSequential,
    LoopCue,
    JumpTo { target_cue_id: String },
}

#[derive(Debug, Clone, PartialEq)]
pub struct SetlistCue {
    pub cue_id: String,
    pub title: String,
    pub bpm: f64,
    pub time_signature: TimeSignature,
    pub duration_bars: u32,
    pub preload_memory_mib: u32,
    pub active_voices: u32,
    pub tail_spillover_ms: u32,
    pub tail_voices: u32,
    pub follow_mode: FollowMode,
    pub default_quantize: QuantizeGrid,
    pub default_crossfade_bars: u32,
    pub default_curve: CrossfadeCurve,
    pub tags: BTreeSet<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResourceBudget {
    pub max_preload_memory_mib: u32,
    pub max_total_voices: u32,
    pub max_tail_spillover_ms: u32,
    pub preload_lookahead_cues: usize,
    pub allow_tempo_ramp: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TransitionRequest {
    pub source_cue_id: Option<String>,
    pub target_cue_id: String,
    pub trigger_sample: u64,
    pub grid_origin_sample: u64,
    pub quantize_override: Option<QuantizeGrid>,
    pub crossfade_bars_override: Option<u32>,
    pub curve_override: Option<CrossfadeCurve>,
    pub is_jump: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransitionPlan {
    pub source_cue_id: Option<String>,
    pub target_cue_id: String,
    pub trigger_sample: u64,
    pub launch_sample: u64,
    pub wait_samples: u64,
    pub quantize_grid: QuantizeGrid,
    pub crossfade_start_sample: u64,
    pub crossfade_end_sample: u64,
    pub crossfade_samples: u64,
    pub crossfade_curve: CrossfadeCurve,
    pub tail_spillover_end_sample: u64,
    pub tail_spillover_ms: u32,
    pub source_bpm: f64,
    pub target_bpm: f64,
    pub tempo_ratio: f64,
    pub peak_memory_mib: u32,
    pub peak_voices: u32,
    pub is_jump: bool,
    pub preload_window: Vec<String>,
    pub audit_digest: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreloadAllocation {
    pub cue_id: String,
    pub state: PreloadState,
    pub reserved_memory_mib: u32,
    pub is_lookahead: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditSnapshot {
    pub setlist_id: String,
    pub active_cue_id: Option<String>,
    pub ordered_cue_ids: Vec<String>,
    pub total_preloaded_mib: u32,
    pub total_active_voices: u32,
    pub transition_count: usize,
    pub digest: u64,
    pub digest_hex: String,
}

#[derive(Debug, Clone)]
pub struct LiveSetlistTransitionScheduler {
    setlist_id: String,
    sample_rate_hz: u32,
    budget: ResourceBudget,
    cues: BTreeMap<String, SetlistCue>,
    order: Vec<String>,
    preload_states: BTreeMap<String, PreloadState>,
    active_cue_id: Option<String>,
    history: Vec<TransitionPlan>,
}

struct Fnv1a64(u64);

impl Fnv1a64 {
    fn new() -> Self {
        Self(FNV1A_64_OFFSET_BASIS)
    }

    fn write_bytes(&mut self, bytes: &[u8]) {
        for &byte in bytes {
            self.0 ^= u64::from(byte);
            self.0 = self.0.wrapping_mul(FNV1A_64_PRIME);
        }
    }

    fn write_u8(&mut self, value: u8) {
        self.write_bytes(&[value]);
    }

    fn write_u32(&mut self, value: u32) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_u64(&mut self, value: u64) {
        self.write_bytes(&value.to_le_bytes());
    }

    fn write_bool(&mut self, value: bool) {
        self.write_u8(u8::from(value));
    }

    fn write_f64(&mut self, value: f64) {
        let normalized = if value == 0.0 { 0.0 } else { value };
        self.write_u64(normalized.to_bits());
    }

    fn write_str(&mut self, value: &str) {
        self.write_u64(value.len() as u64);
        self.write_bytes(value.as_bytes());
    }

    fn write_opt_str(&mut self, value: Option<&str>) {
        match value {
            Some(text) => {
                self.write_u8(1);
                self.write_str(text);
            }
            None => self.write_u8(0),
        }
    }

    fn finish(self) -> u64 {
        self.0
    }
}

fn validate_sample_rate(sample_rate_hz: u32) -> Result<(), SetlistSchedulerError> {
    if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
        return Err(SetlistSchedulerError::InvalidSampleRate { sample_rate_hz });
    }
    Ok(())
}

fn validate_bpm(bpm: f64) -> Result<(), SetlistSchedulerError> {
    if !bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&bpm) {
        let scaled = if bpm.is_finite() {
            (bpm * 100.0).round() as i64
        } else {
            -1
        };
        return Err(SetlistSchedulerError::InvalidBpm { bpm_x100: scaled });
    }
    Ok(())
}

fn validate_budget(budget: ResourceBudget) -> Result<(), SetlistSchedulerError> {
    if budget.max_preload_memory_mib == 0 || budget.max_preload_memory_mib > MAX_PRELOAD_BUDGET_MIB
    {
        return Err(SetlistSchedulerError::InvalidBudget {
            reason: "预加载内存预算须在 1..=65536 MiB 之间",
        });
    }
    if budget.max_total_voices == 0 || budget.max_total_voices > MAX_VOICE_BUDGET {
        return Err(SetlistSchedulerError::InvalidBudget {
            reason: "复音数预算须在 1..=4096 之间",
        });
    }
    if budget.max_tail_spillover_ms > MAX_TAIL_SPILLOVER_MS {
        return Err(SetlistSchedulerError::InvalidBudget {
            reason: "尾音延展时长上限不得超过 60000 ms",
        });
    }
    if budget.preload_lookahead_cues > MAX_SETLIST_CUES {
        return Err(SetlistSchedulerError::InvalidBudget {
            reason: "预加载前瞻曲目数不得超过曲单上限",
        });
    }
    Ok(())
}

fn validate_cue(cue: &SetlistCue, budget: ResourceBudget) -> Result<(), SetlistSchedulerError> {
    if cue.cue_id.trim().is_empty() {
        return Err(SetlistSchedulerError::EmptyCueId);
    }
    if cue.title.trim().is_empty() {
        return Err(SetlistSchedulerError::EmptyCueTitle {
            cue_id: cue.cue_id.clone(),
        });
    }
    validate_bpm(cue.bpm)?;
    TimeSignature::new(cue.time_signature.numerator, cue.time_signature.denominator)?;
    if cue.duration_bars == 0 {
        return Err(SetlistSchedulerError::InvalidDurationBars {
            cue_id: cue.cue_id.clone(),
            bars: cue.duration_bars,
        });
    }
    if cue.default_crossfade_bars > MAX_CROSSFADE_BARS {
        return Err(SetlistSchedulerError::InvalidCrossfadeBars {
            bars: cue.default_crossfade_bars,
            max_bars: MAX_CROSSFADE_BARS,
        });
    }
    if cue.preload_memory_mib > budget.max_preload_memory_mib {
        return Err(SetlistSchedulerError::PreloadMemoryBudgetExceeded {
            required_mib: cue.preload_memory_mib,
            limit_mib: budget.max_preload_memory_mib,
        });
    }
    if cue.tail_spillover_ms > budget.max_tail_spillover_ms {
        return Err(SetlistSchedulerError::TailSpilloverDurationExceeded {
            required_ms: cue.tail_spillover_ms,
            max_ms: budget.max_tail_spillover_ms,
        });
    }
    let cue_voices = cue.active_voices.saturating_add(cue.tail_voices);
    if cue_voices > budget.max_total_voices {
        return Err(SetlistSchedulerError::TailSpilloverVoiceBudgetExceeded {
            required_voices: cue_voices,
            limit_voices: budget.max_total_voices,
        });
    }
    if let FollowMode::JumpTo { target_cue_id } = &cue.follow_mode
        && target_cue_id.trim().is_empty()
    {
        return Err(SetlistSchedulerError::InvalidJumpTarget {
            cue_id: target_cue_id.clone(),
        });
    }
    Ok(())
}

impl LiveSetlistTransitionScheduler {
    pub fn new(
        setlist_id: impl Into<String>,
        sample_rate_hz: u32,
        budget: ResourceBudget,
    ) -> Result<Self, SetlistSchedulerError> {
        let id = setlist_id.into();
        if id.trim().is_empty() {
            return Err(SetlistSchedulerError::EmptySetlistId);
        }
        validate_sample_rate(sample_rate_hz)?;
        validate_budget(budget)?;
        Ok(Self {
            setlist_id: id,
            sample_rate_hz,
            budget,
            cues: BTreeMap::new(),
            order: Vec::new(),
            preload_states: BTreeMap::new(),
            active_cue_id: None,
            history: Vec::new(),
        })
    }

    pub fn setlist_id(&self) -> &str {
        &self.setlist_id
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn budget(&self) -> ResourceBudget {
        self.budget
    }

    pub fn ordered_cues(&self) -> &[String] {
        &self.order
    }

    pub fn cue(&self, cue_id: &str) -> Option<&SetlistCue> {
        self.cues.get(cue_id)
    }

    pub fn active_cue_id(&self) -> Option<&str> {
        self.active_cue_id.as_deref()
    }

    pub fn preload_state(&self, cue_id: &str) -> Option<PreloadState> {
        self.preload_states.get(cue_id).copied()
    }

    pub fn transition_history(&self) -> &[TransitionPlan] {
        &self.history
    }

    pub fn add_cue(&mut self, cue: SetlistCue) -> Result<(), SetlistSchedulerError> {
        if self.order.len() >= MAX_SETLIST_CUES {
            return Err(SetlistSchedulerError::CueLimitExceeded {
                max_cues: MAX_SETLIST_CUES,
            });
        }
        if self.cues.contains_key(&cue.cue_id) {
            return Err(SetlistSchedulerError::DuplicateCueId { cue_id: cue.cue_id });
        }
        validate_cue(&cue, self.budget)?;
        let cue_id = cue.cue_id.clone();
        self.cues.insert(cue_id.clone(), cue);
        self.preload_states
            .insert(cue_id.clone(), PreloadState::Cold);
        self.order.push(cue_id);
        Ok(())
    }

    pub fn remove_cue(&mut self, cue_id: &str) -> Result<SetlistCue, SetlistSchedulerError> {
        let Some(pos) = self.order.iter().position(|id| id == cue_id) else {
            return Err(SetlistSchedulerError::CueNotFound {
                cue_id: cue_id.to_owned(),
            });
        };
        let Some(removed) = self.cues.remove(cue_id) else {
            return Err(SetlistSchedulerError::CueNotFound {
                cue_id: cue_id.to_owned(),
            });
        };
        self.order.remove(pos);
        self.preload_states.remove(cue_id);
        if self.active_cue_id.as_deref() == Some(cue_id) {
            self.active_cue_id = None;
        }
        Ok(removed)
    }

    pub fn reorder_cue(
        &mut self,
        cue_id: &str,
        new_index: usize,
    ) -> Result<(), SetlistSchedulerError> {
        let len = self.order.len();
        if new_index >= len {
            return Err(SetlistSchedulerError::InvalidCueOrder {
                index: new_index,
                len,
            });
        }
        let Some(current_index) = self.order.iter().position(|id| id == cue_id) else {
            return Err(SetlistSchedulerError::CueNotFound {
                cue_id: cue_id.to_owned(),
            });
        };
        if current_index != new_index {
            let item = self.order.remove(current_index);
            self.order.insert(new_index, item);
        }
        Ok(())
    }

    pub fn move_cue_relative(
        &mut self,
        cue_id: &str,
        delta: isize,
    ) -> Result<(), SetlistSchedulerError> {
        let Some(current_index) = self.order.iter().position(|id| id == cue_id) else {
            return Err(SetlistSchedulerError::CueNotFound {
                cue_id: cue_id.to_owned(),
            });
        };
        let len = self.order.len();
        let target_i = (current_index as isize).saturating_add(delta);
        if target_i < 0 || target_i >= len as isize {
            let index = if target_i < 0 { 0 } else { len };
            return Err(SetlistSchedulerError::InvalidCueOrder { index, len });
        }
        self.reorder_cue(cue_id, target_i as usize)
    }

    pub fn set_preload_state(
        &mut self,
        cue_id: &str,
        next_state: PreloadState,
    ) -> Result<(), SetlistSchedulerError> {
        let Some(current_state) = self.preload_states.get(cue_id).copied() else {
            return Err(SetlistSchedulerError::CueNotFound {
                cue_id: cue_id.to_owned(),
            });
        };
        if !current_state.can_transition_to(next_state) {
            return Err(SetlistSchedulerError::InvalidPreloadState {
                cue_id: cue_id.to_owned(),
                reason: "不允许当前状态直接跳转至目标状态",
            });
        }
        self.preload_states.insert(cue_id.to_owned(), next_state);
        Ok(())
    }

    pub fn plan_preload_window(
        &self,
        anchor_cue_id: &str,
    ) -> Result<Vec<PreloadAllocation>, SetlistSchedulerError> {
        let Some(anchor_idx) = self.order.iter().position(|id| id == anchor_cue_id) else {
            return Err(SetlistSchedulerError::CueNotFound {
                cue_id: anchor_cue_id.to_owned(),
            });
        };
        let mut allocations = Vec::new();
        let mut used_mib = 0_u32;
        let max_count = self.budget.preload_lookahead_cues.saturating_add(1);
        for (offset, cue_id) in self
            .order
            .iter()
            .skip(anchor_idx)
            .take(max_count)
            .enumerate()
        {
            let Some(cue) = self.cues.get(cue_id) else {
                return Err(SetlistSchedulerError::CueNotFound {
                    cue_id: cue_id.clone(),
                });
            };
            let next_used = used_mib.saturating_add(cue.preload_memory_mib);
            if next_used > self.budget.max_preload_memory_mib {
                if offset == 0 {
                    return Err(SetlistSchedulerError::PreloadMemoryBudgetExceeded {
                        required_mib: next_used,
                        limit_mib: self.budget.max_preload_memory_mib,
                    });
                }
                break;
            }
            used_mib = next_used;
            let state = if offset == 0 {
                if self.active_cue_id.as_deref() == Some(cue_id.as_str()) {
                    PreloadState::Active
                } else {
                    PreloadState::Ready
                }
            } else {
                PreloadState::Ready
            };
            allocations.push(PreloadAllocation {
                cue_id: cue_id.clone(),
                state,
                reserved_memory_mib: cue.preload_memory_mib,
                is_lookahead: offset > 0,
            });
        }
        Ok(allocations)
    }

    pub fn apply_preload_window(
        &mut self,
        anchor_cue_id: &str,
    ) -> Result<Vec<PreloadAllocation>, SetlistSchedulerError> {
        let allocations = self.plan_preload_window(anchor_cue_id)?;
        let keep_set: BTreeSet<String> = allocations.iter().map(|a| a.cue_id.clone()).collect();
        for cue_id in &self.order {
            if keep_set.contains(cue_id) {
                if let Some(alloc) = allocations.iter().find(|a| &a.cue_id == cue_id) {
                    self.preload_states.insert(cue_id.clone(), alloc.state);
                }
            } else if self.preload_states.get(cue_id).copied() != Some(PreloadState::Draining) {
                self.preload_states
                    .insert(cue_id.clone(), PreloadState::Cold);
            }
        }
        Ok(allocations)
    }

    pub fn resolve_next_cue_id(
        &self,
        from_cue_id: &str,
    ) -> Result<Option<String>, SetlistSchedulerError> {
        let Some(pos) = self.order.iter().position(|id| id == from_cue_id) else {
            return Err(SetlistSchedulerError::CueNotFound {
                cue_id: from_cue_id.to_owned(),
            });
        };
        let Some(cue) = self.cues.get(from_cue_id) else {
            return Err(SetlistSchedulerError::CueNotFound {
                cue_id: from_cue_id.to_owned(),
            });
        };
        match &cue.follow_mode {
            FollowMode::Stop => Ok(None),
            FollowMode::LoopCue => Ok(Some(cue.cue_id.clone())),
            FollowMode::AdvanceSequential => Ok(self.order.get(pos.saturating_add(1)).cloned()),
            FollowMode::JumpTo { target_cue_id } => {
                if !self.cues.contains_key(target_cue_id) {
                    return Err(SetlistSchedulerError::InvalidJumpTarget {
                        cue_id: target_cue_id.clone(),
                    });
                }
                Ok(Some(target_cue_id.clone()))
            }
        }
    }

    pub fn validate_setlist(&self) -> Result<(), SetlistSchedulerError> {
        if self.order.is_empty() {
            return Err(SetlistSchedulerError::EmptySetlist);
        }
        let mut seen = BTreeSet::new();
        for cue_id in &self.order {
            if !seen.insert(cue_id.as_str()) {
                return Err(SetlistSchedulerError::DuplicateCueId {
                    cue_id: cue_id.clone(),
                });
            }
            let Some(cue) = self.cues.get(cue_id) else {
                return Err(SetlistSchedulerError::CueNotFound {
                    cue_id: cue_id.clone(),
                });
            };
            validate_cue(cue, self.budget)?;
            if let FollowMode::JumpTo { target_cue_id } = &cue.follow_mode
                && !self.cues.contains_key(target_cue_id)
            {
                return Err(SetlistSchedulerError::InvalidJumpTarget {
                    cue_id: target_cue_id.clone(),
                });
            }
        }
        Ok(())
    }

    pub fn plan_transition(
        &self,
        req: &TransitionRequest,
    ) -> Result<TransitionPlan, SetlistSchedulerError> {
        if self.order.is_empty() {
            return Err(SetlistSchedulerError::EmptySetlist);
        }
        let Some(target) = self.cues.get(&req.target_cue_id) else {
            return Err(SetlistSchedulerError::CueNotFound {
                cue_id: req.target_cue_id.clone(),
            });
        };
        let source = match &req.source_cue_id {
            Some(src_id) => {
                if src_id == &req.target_cue_id {
                    return Err(SetlistSchedulerError::SelfTransitionNotAllowed {
                        cue_id: src_id.clone(),
                    });
                }
                let Some(src) = self.cues.get(src_id) else {
                    return Err(SetlistSchedulerError::CueNotFound {
                        cue_id: src_id.clone(),
                    });
                };
                Some(src)
            }
            None => None,
        };

        let quantize_grid = req.quantize_override.unwrap_or(target.default_quantize);
        let crossfade_bars = req
            .crossfade_bars_override
            .unwrap_or(target.default_crossfade_bars);
        if crossfade_bars > MAX_CROSSFADE_BARS {
            return Err(SetlistSchedulerError::InvalidCrossfadeBars {
                bars: crossfade_bars,
                max_bars: MAX_CROSSFADE_BARS,
            });
        }
        let crossfade_curve = req.curve_override.unwrap_or(target.default_curve);

        let ref_bpm = source.map_or(target.bpm, |s| s.bpm);
        let ref_sig = source.map_or(target.time_signature, |s| s.time_signature);
        let launch_sample = quantize_grid.next_launch_sample(
            req.trigger_sample,
            req.grid_origin_sample,
            self.sample_rate_hz,
            ref_bpm,
            ref_sig,
        )?;
        let wait_samples = launch_sample.saturating_sub(req.trigger_sample);

        let crossfade_samples =
            if crossfade_bars == 0 || matches!(crossfade_curve, CrossfadeCurve::Cut) {
                0
            } else {
                let bar_samples = target
                    .time_signature
                    .samples_per_bar(self.sample_rate_hz, target.bpm)?;
                bar_samples.saturating_mul(u64::from(crossfade_bars))
            };
        let crossfade_start_sample = launch_sample;
        let crossfade_end_sample = launch_sample.saturating_add(crossfade_samples);

        let tail_spillover_ms = source.map_or(0, |s| s.tail_spillover_ms);
        if tail_spillover_ms > self.budget.max_tail_spillover_ms {
            return Err(SetlistSchedulerError::TailSpilloverDurationExceeded {
                required_ms: tail_spillover_ms,
                max_ms: self.budget.max_tail_spillover_ms,
            });
        }
        let tail_spillover_samples =
            ((u64::from(tail_spillover_ms)).saturating_mul(u64::from(self.sample_rate_hz))) / 1_000;
        let tail_spillover_end_sample = crossfade_end_sample.saturating_add(tail_spillover_samples);

        let source_voices = source.map_or(0, |s| s.active_voices.saturating_add(s.tail_voices));
        let target_voices = target.active_voices;
        let peak_voices = source_voices.saturating_add(target_voices);
        if peak_voices > self.budget.max_total_voices {
            return Err(SetlistSchedulerError::TailSpilloverVoiceBudgetExceeded {
                required_voices: peak_voices,
                limit_voices: self.budget.max_total_voices,
            });
        }

        let preload_allocs = self.plan_preload_window(&target.cue_id)?;
        let mut peak_memory_mib = preload_allocs.iter().fold(0_u32, |acc, item| {
            acc.saturating_add(item.reserved_memory_mib)
        });
        if let Some(src) = source {
            let src_in_window = preload_allocs.iter().any(|item| item.cue_id == src.cue_id);
            if !src_in_window {
                peak_memory_mib = peak_memory_mib.saturating_add(src.preload_memory_mib);
            }
        }
        if peak_memory_mib > self.budget.max_preload_memory_mib {
            return Err(SetlistSchedulerError::PreloadMemoryBudgetExceeded {
                required_mib: peak_memory_mib,
                limit_mib: self.budget.max_preload_memory_mib,
            });
        }

        let tempo_ratio = target.bpm / ref_bpm;
        let preload_window: Vec<String> = preload_allocs.into_iter().map(|a| a.cue_id).collect();
        let audit_digest = compute_transition_digest(
            &self.setlist_id,
            self.sample_rate_hz,
            req.source_cue_id.as_deref(),
            &target.cue_id,
            req.trigger_sample,
            launch_sample,
            quantize_grid,
            crossfade_samples,
            crossfade_curve,
            tail_spillover_ms,
            ref_bpm,
            target.bpm,
            peak_memory_mib,
            peak_voices,
            req.is_jump,
            &preload_window,
        );

        Ok(TransitionPlan {
            source_cue_id: req.source_cue_id.clone(),
            target_cue_id: target.cue_id.clone(),
            trigger_sample: req.trigger_sample,
            launch_sample,
            wait_samples,
            quantize_grid,
            crossfade_start_sample,
            crossfade_end_sample,
            crossfade_samples,
            crossfade_curve,
            tail_spillover_end_sample,
            tail_spillover_ms,
            source_bpm: ref_bpm,
            target_bpm: target.bpm,
            tempo_ratio,
            peak_memory_mib,
            peak_voices,
            is_jump: req.is_jump,
            preload_window,
            audit_digest,
        })
    }

    pub fn commit_transition(
        &mut self,
        req: &TransitionRequest,
    ) -> Result<TransitionPlan, SetlistSchedulerError> {
        let plan = self.plan_transition(req)?;
        if let Some(src_id) = &plan.source_cue_id {
            self.preload_states
                .insert(src_id.clone(), PreloadState::Draining);
        }
        let _ = self.apply_preload_window(&plan.target_cue_id)?;
        self.preload_states
            .insert(plan.target_cue_id.clone(), PreloadState::Active);
        self.active_cue_id = Some(plan.target_cue_id.clone());
        self.history.push(plan.clone());
        Ok(plan)
    }

    pub fn plan_advance_next(
        &self,
        trigger_sample: u64,
        grid_origin_sample: u64,
    ) -> Result<Option<TransitionPlan>, SetlistSchedulerError> {
        let Some(active_id) = &self.active_cue_id else {
            return Err(SetlistSchedulerError::NoActiveCue);
        };
        let Some(next_id) = self.resolve_next_cue_id(active_id)? else {
            return Ok(None);
        };
        if &next_id == active_id {
            return Ok(None);
        }
        let req = TransitionRequest {
            source_cue_id: Some(active_id.clone()),
            target_cue_id: next_id,
            trigger_sample,
            grid_origin_sample,
            quantize_override: None,
            crossfade_bars_override: None,
            curve_override: None,
            is_jump: false,
        };
        self.plan_transition(&req).map(Some)
    }

    pub fn plan_jump(
        &self,
        target_cue_id: &str,
        trigger_sample: u64,
        grid_origin_sample: u64,
        quantize_override: Option<QuantizeGrid>,
        crossfade_bars_override: Option<u32>,
        curve_override: Option<CrossfadeCurve>,
    ) -> Result<TransitionPlan, SetlistSchedulerError> {
        if !self.cues.contains_key(target_cue_id) {
            return Err(SetlistSchedulerError::InvalidJumpTarget {
                cue_id: target_cue_id.to_owned(),
            });
        }
        let req = TransitionRequest {
            source_cue_id: self.active_cue_id.clone(),
            target_cue_id: target_cue_id.to_owned(),
            trigger_sample,
            grid_origin_sample,
            quantize_override,
            crossfade_bars_override,
            curve_override,
            is_jump: true,
        };
        self.plan_transition(&req)
    }

    pub fn total_preloaded_memory_mib(&self) -> u32 {
        let mut total = 0_u32;
        for (cue_id, state) in &self.preload_states {
            if state.occupies_memory()
                && let Some(cue) = self.cues.get(cue_id)
            {
                total = total.saturating_add(cue.preload_memory_mib);
            }
        }
        total
    }

    pub fn total_active_voices(&self) -> u32 {
        let mut total = 0_u32;
        for (cue_id, state) in &self.preload_states {
            if let Some(cue) = self.cues.get(cue_id) {
                match state {
                    PreloadState::Active => {
                        total = total.saturating_add(cue.active_voices);
                    }
                    PreloadState::Draining => {
                        total = total.saturating_add(cue.tail_voices);
                    }
                    PreloadState::Cold
                    | PreloadState::Warming
                    | PreloadState::Ready
                    | PreloadState::Evicted => {}
                }
            }
        }
        total
    }

    pub fn compute_digest(&self) -> u64 {
        let mut hasher = Fnv1a64::new();
        hasher.write_str(SETLIST_EXTRA_FIELD_KEY);
        hasher.write_str(&self.setlist_id);
        hasher.write_u32(self.sample_rate_hz);
        hasher.write_u32(self.budget.max_preload_memory_mib);
        hasher.write_u32(self.budget.max_total_voices);
        hasher.write_u32(self.budget.max_tail_spillover_ms);
        hasher.write_u64(self.budget.preload_lookahead_cues as u64);
        hasher.write_bool(self.budget.allow_tempo_ramp);
        hasher.write_opt_str(self.active_cue_id.as_deref());
        hasher.write_u64(self.order.len() as u64);
        for cue_id in &self.order {
            hasher.write_str(cue_id);
            if let Some(cue) = self.cues.get(cue_id) {
                hasher.write_str(&cue.title);
                hasher.write_f64(cue.bpm);
                hasher.write_u8(cue.time_signature.numerator);
                hasher.write_u8(cue.time_signature.denominator);
                hasher.write_u32(cue.duration_bars);
                hasher.write_u32(cue.preload_memory_mib);
                hasher.write_u32(cue.active_voices);
                hasher.write_u32(cue.tail_spillover_ms);
                hasher.write_u32(cue.tail_voices);
                hasher.write_u8(cue.default_quantize.code());
                hasher.write_u32(cue.default_crossfade_bars);
                hasher.write_u8(cue.default_curve.code());
                match &cue.follow_mode {
                    FollowMode::Stop => hasher.write_u8(0),
                    FollowMode::AdvanceSequential => hasher.write_u8(1),
                    FollowMode::LoopCue => hasher.write_u8(2),
                    FollowMode::JumpTo { target_cue_id } => {
                        hasher.write_u8(3);
                        hasher.write_str(target_cue_id);
                    }
                }
                hasher.write_u64(cue.tags.len() as u64);
                for tag in &cue.tags {
                    hasher.write_str(tag);
                }
            }
            let state = self
                .preload_states
                .get(cue_id)
                .copied()
                .unwrap_or(PreloadState::Cold);
            hasher.write_u8(state.code());
        }
        hasher.write_u64(self.history.len() as u64);
        for item in &self.history {
            hasher.write_u64(item.audit_digest);
        }
        hasher.finish()
    }

    pub fn audit_snapshot(&self) -> AuditSnapshot {
        let digest = self.compute_digest();
        AuditSnapshot {
            setlist_id: self.setlist_id.clone(),
            active_cue_id: self.active_cue_id.clone(),
            ordered_cue_ids: self.order.clone(),
            total_preloaded_mib: self.total_preloaded_memory_mib(),
            total_active_voices: self.total_active_voices(),
            transition_count: self.history.len(),
            digest,
            digest_hex: format!("{digest:016x}"),
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_transition_digest(
    setlist_id: &str,
    sample_rate_hz: u32,
    source_cue_id: Option<&str>,
    target_cue_id: &str,
    trigger_sample: u64,
    launch_sample: u64,
    quantize_grid: QuantizeGrid,
    crossfade_samples: u64,
    crossfade_curve: CrossfadeCurve,
    tail_spillover_ms: u32,
    source_bpm: f64,
    target_bpm: f64,
    peak_memory_mib: u32,
    peak_voices: u32,
    is_jump: bool,
    preload_window: &[String],
) -> u64 {
    let mut hasher = Fnv1a64::new();
    hasher.write_str(SETLIST_EXTRA_FIELD_KEY);
    hasher.write_str(setlist_id);
    hasher.write_u32(sample_rate_hz);
    hasher.write_opt_str(source_cue_id);
    hasher.write_str(target_cue_id);
    hasher.write_u64(trigger_sample);
    hasher.write_u64(launch_sample);
    hasher.write_u8(quantize_grid.code());
    hasher.write_u64(crossfade_samples);
    hasher.write_u8(crossfade_curve.code());
    hasher.write_u32(tail_spillover_ms);
    hasher.write_f64(source_bpm);
    hasher.write_f64(target_bpm);
    hasher.write_u32(peak_memory_mib);
    hasher.write_u32(peak_voices);
    hasher.write_bool(is_jump);
    hasher.write_u64(preload_window.len() as u64);
    for cue_id in preload_window {
        hasher.write_str(cue_id);
    }
    hasher.finish()
}
