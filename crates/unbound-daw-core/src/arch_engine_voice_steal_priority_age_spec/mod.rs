use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;
use std::fmt;

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct VoiceId(pub u64);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct ChannelId(pub u8);

impl ChannelId {
    pub fn new(value: u8) -> Result<Self, VoiceStealError> {
        if value >= 16 {
            return Err(VoiceStealError::InvalidChannel(value));
        }
        Ok(Self(value))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct NoteNumber(pub u8);

impl NoteNumber {
    pub fn new(value: u8) -> Result<Self, VoiceStealError> {
        if value > 127 {
            return Err(VoiceStealError::InvalidNote(value));
        }
        Ok(Self(value))
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub struct VoiceGroupId(pub u32);

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum VoiceStage {
    Idle,
    Attack,
    Decay,
    Sustain,
    Release,
    StealingFadeOut,
}

impl VoiceStage {
    pub fn code(self) -> u8 {
        match self {
            Self::Idle => 0,
            Self::Attack => 1,
            Self::Decay => 2,
            Self::Sustain => 3,
            Self::Release => 4,
            Self::StealingFadeOut => 5,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Idle => "空闲",
            Self::Attack => "起音",
            Self::Decay => "衰减",
            Self::Sustain => "延音",
            Self::Release => "释音",
            Self::StealingFadeOut => "抢占淡出",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum VoiceRole {
    Bass,
    Lead,
    Vocal,
    Pad,
    Chord,
    Percussion,
    Effect,
    SubLayer,
}

impl VoiceRole {
    pub fn code(self) -> u8 {
        match self {
            Self::Bass => 0,
            Self::Lead => 1,
            Self::Vocal => 2,
            Self::Pad => 3,
            Self::Chord => 4,
            Self::Percussion => 5,
            Self::Effect => 6,
            Self::SubLayer => 7,
        }
    }

    pub fn default_priority(self) -> i32 {
        match self {
            Self::Vocal => 950,
            Self::Lead => 860,
            Self::Bass => 820,
            Self::Percussion => 700,
            Self::Chord => 580,
            Self::Pad => 460,
            Self::Effect => 320,
            Self::SubLayer => 240,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bass => "低音",
            Self::Lead => "主奏",
            Self::Vocal => "人声",
            Self::Pad => "铺底",
            Self::Chord => "和弦",
            Self::Percussion => "打击",
            Self::Effect => "音效",
            Self::SubLayer => "副层",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum StealStrategy {
    OldestFirst,
    LowestEnergyFirst,
    ReleaseThenOldest,
    LowestPriorityWeighted,
    SameNoteRetriggerFirst,
    FurthestFromCenter,
}

impl StealStrategy {
    pub fn code(self) -> u8 {
        match self {
            Self::OldestFirst => 0,
            Self::LowestEnergyFirst => 1,
            Self::ReleaseThenOldest => 2,
            Self::LowestPriorityWeighted => 3,
            Self::SameNoteRetriggerFirst => 4,
            Self::FurthestFromCenter => 5,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::OldestFirst => "最老声部优先",
            Self::LowestEnergyFirst => "最低能量优先",
            Self::ReleaseThenOldest => "释音优先再按寿命",
            Self::LowestPriorityWeighted => "最低综合优先级加权",
            Self::SameNoteRetriggerFirst => "同音重触发优先",
            Self::FurthestFromCenter => "最偏离声像中心优先",
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum StealFadeCurve {
    Linear,
    EqualPower,
    Exponential,
    RaisedCosine,
}

impl StealFadeCurve {
    pub fn code(self) -> u8 {
        match self {
            Self::Linear => 0,
            Self::EqualPower => 1,
            Self::Exponential => 2,
            Self::RaisedCosine => 3,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum ProtectionMode {
    None,
    SoftPenalty,
    HardLock,
}

impl ProtectionMode {
    pub fn code(self) -> u8 {
        match self {
            Self::None => 0,
            Self::SoftPenalty => 1,
            Self::HardLock => 2,
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum AgeClockUnit {
    SampleFrames,
    Microseconds,
}

#[derive(Clone, PartialEq, Debug)]
pub enum VoiceStealError {
    InvalidChannel(u8),
    InvalidNote(u8),
    InvalidVelocity(u8),
    InvalidSampleRate(u32),
    InvalidMaxPolyphony(usize),
    InvalidReservedSlots {
        reserved: usize,
        max_polyphony: usize,
    },
    InvalidFadeFrames(u64),
    InvalidRetriggerLimit(usize),
    InvalidMaxAgeFrames(u64),
    InvalidEnergyDb(String),
    InvalidPan(f64),
    InvalidFadeProgress(f64),
    VoiceNotFound(VoiceId),
    VoiceAlreadyIdle(VoiceId),
    NoStealableVoiceAvailable {
        active_count: usize,
        max_polyphony: usize,
    },
    ReservedSlotBlocked {
        active_count: usize,
        reserved_threshold: usize,
    },
    FrameOverflow,
    WeightOutOfRange {
        field_zh: String,
        value: i64,
    },
}

impl VoiceStealError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::InvalidChannel(ch) => format!("无效的 MIDI 通道编号：{ch}（有效范围为 0..=15）"),
            Self::InvalidNote(note) => format!("无效的 MIDI 音符号：{note}（有效范围为 0..=127）"),
            Self::InvalidVelocity(vel) => format!("无效的力度值：{vel}（有效范围为 1..=127）"),
            Self::InvalidSampleRate(sr) => {
                format!("无效的采样率：{sr} Hz（必须在 8000..=384000 之间）")
            }
            Self::InvalidMaxPolyphony(n) => {
                format!("无效的最大复音数：{n}（必须在 1..=1024 之间）")
            }
            Self::InvalidReservedSlots {
                reserved,
                max_polyphony,
            } => {
                format!("高优先级预留槽位数 {reserved} 必须小于最大复音数 {max_polyphony}")
            }
            Self::InvalidFadeFrames(f) => format!("无效的抢占淡出帧数：{f}（必须大于 0）"),
            Self::InvalidRetriggerLimit(n) => {
                format!("无效的同音重触发上限：{n}（必须在 1..=64 之间）")
            }
            Self::InvalidMaxAgeFrames(a) => format!("无效的声部最大寿命帧数：{a}（必须大于 0）"),
            Self::InvalidEnergyDb(val) => format!("无效的声部能量电平（dB）：{val}"),
            Self::InvalidPan(pan) => format!("无效的声像绝对值：{pan}（有效范围为 0.0..=1.0）"),
            Self::InvalidFadeProgress(p) => format!("无效的淡出进度：{p}（有效范围为 0.0..=1.0）"),
            Self::VoiceNotFound(id) => format!("未找到指定的声部编号：{}", id.0),
            Self::VoiceAlreadyIdle(id) => format!("声部 {} 当前已处于空闲状态", id.0),
            Self::NoStealableVoiceAvailable {
                active_count,
                max_polyphony,
            } => {
                format!("复音已满（{active_count}/{max_polyphony}），且没有符合抢占条件的声部")
            }
            Self::ReservedSlotBlocked {
                active_count,
                reserved_threshold,
            } => {
                format!(
                    "低优先级请求被预留槽位拦截（活跃 {active_count}，阈值 {reserved_threshold}）"
                )
            }
            Self::FrameOverflow => "采样帧时钟发生整数溢出".to_string(),
            Self::WeightOutOfRange { field_zh, value } => {
                format!("权重参数“{field_zh}”超出允许范围：{value}")
            }
        }
    }
}

impl fmt::Display for VoiceStealError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message_zh())
    }
}

impl std::error::Error for VoiceStealError {}

#[derive(Clone, PartialEq, Debug)]
pub struct VoiceStealPolicy {
    pub max_polyphony: usize,
    pub reserved_high_priority_slots: usize,
    pub steal_strategy: StealStrategy,
    pub fade_curve: StealFadeCurve,
    pub steal_fade_frames: u64,
    pub min_attack_protect_frames: u64,
    pub min_hold_frames: u64,
    pub same_note_retrigger_limit: usize,
    pub release_stage_bonus: i64,
    pub sustain_pedal_bonus: i64,
    pub energy_weight_per_db: i64,
    pub age_weight_per_10ms: i64,
    pub role_weight_scale: i64,
    pub max_voice_age_frames: u64,
    pub sample_rate_hz: u32,
    pub hard_protect_roles: BTreeSet<VoiceRole>,
    pub energy_floor_db: f64,
    pub high_priority_threshold: i32,
}

impl VoiceStealPolicy {
    pub fn validate(&self) -> Result<(), VoiceStealError> {
        if self.sample_rate_hz < 8000 || self.sample_rate_hz > 384_000 {
            return Err(VoiceStealError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.max_polyphony == 0 || self.max_polyphony > 1024 {
            return Err(VoiceStealError::InvalidMaxPolyphony(self.max_polyphony));
        }
        if self.reserved_high_priority_slots >= self.max_polyphony {
            return Err(VoiceStealError::InvalidReservedSlots {
                reserved: self.reserved_high_priority_slots,
                max_polyphony: self.max_polyphony,
            });
        }
        if self.steal_fade_frames == 0 {
            return Err(VoiceStealError::InvalidFadeFrames(self.steal_fade_frames));
        }
        if self.same_note_retrigger_limit == 0 || self.same_note_retrigger_limit > 64 {
            return Err(VoiceStealError::InvalidRetriggerLimit(
                self.same_note_retrigger_limit,
            ));
        }
        if self.max_voice_age_frames == 0 {
            return Err(VoiceStealError::InvalidMaxAgeFrames(
                self.max_voice_age_frames,
            ));
        }
        if !self.energy_floor_db.is_finite()
            || self.energy_floor_db > 0.0
            || self.energy_floor_db < -180.0
        {
            return Err(VoiceStealError::InvalidEnergyDb(format!(
                "{}",
                self.energy_floor_db
            )));
        }
        if self.release_stage_bonus < 0 || self.release_stage_bonus > 10_000 {
            return Err(VoiceStealError::WeightOutOfRange {
                field_zh: "释音阶段奖励".to_string(),
                value: self.release_stage_bonus,
            });
        }
        if self.sustain_pedal_bonus < 0 || self.sustain_pedal_bonus > 10_000 {
            return Err(VoiceStealError::WeightOutOfRange {
                field_zh: "延音踏板保护".to_string(),
                value: self.sustain_pedal_bonus,
            });
        }
        if self.energy_weight_per_db < 0 || self.energy_weight_per_db > 500 {
            return Err(VoiceStealError::WeightOutOfRange {
                field_zh: "能量分贝权重".to_string(),
                value: self.energy_weight_per_db,
            });
        }
        if self.age_weight_per_10ms < 0 || self.age_weight_per_10ms > 500 {
            return Err(VoiceStealError::WeightOutOfRange {
                field_zh: "声部寿命权重".to_string(),
                value: self.age_weight_per_10ms,
            });
        }
        if self.role_weight_scale <= 0 || self.role_weight_scale > 100 {
            return Err(VoiceStealError::WeightOutOfRange {
                field_zh: "角色优先级缩放".to_string(),
                value: self.role_weight_scale,
            });
        }
        Ok(())
    }

    pub fn frames_to_micros(&self, frames: u64) -> u64 {
        let sr = u128::from(self.sample_rate_hz.max(1));
        let num = u128::from(frames).saturating_mul(1_000_000);
        let us = num / sr;
        if us > u128::from(u64::MAX) {
            u64::MAX
        } else {
            us as u64
        }
    }

    pub fn frames_for_ms(&self, ms: u64) -> u64 {
        let sr = u128::from(self.sample_rate_hz.max(1));
        let frames = (sr.saturating_mul(u128::from(ms))) / 1000;
        let clamped = if frames == 0 { 1 } else { frames };
        if clamped > u128::from(u64::MAX) {
            u64::MAX
        } else {
            clamped as u64
        }
    }

    pub fn reserved_threshold(&self) -> usize {
        self.max_polyphony
            .saturating_sub(self.reserved_high_priority_slots)
    }
}

pub fn studio_balanced_policy(sample_rate_hz: u32) -> Result<VoiceStealPolicy, VoiceStealError> {
    let mut hard_protect = BTreeSet::new();
    hard_protect.insert(VoiceRole::Vocal);
    let policy = VoiceStealPolicy {
        max_polyphony: 64,
        reserved_high_priority_slots: 6,
        steal_strategy: StealStrategy::LowestPriorityWeighted,
        fade_curve: StealFadeCurve::EqualPower,
        steal_fade_frames: (u64::from(sample_rate_hz) * 5) / 1000,
        min_attack_protect_frames: (u64::from(sample_rate_hz) * 15) / 1000,
        min_hold_frames: (u64::from(sample_rate_hz) * 20) / 1000,
        same_note_retrigger_limit: 2,
        release_stage_bonus: 420,
        sustain_pedal_bonus: 260,
        energy_weight_per_db: 12,
        age_weight_per_10ms: 3,
        role_weight_scale: 1,
        max_voice_age_frames: u64::from(sample_rate_hz) * 30,
        sample_rate_hz,
        hard_protect_roles: hard_protect,
        energy_floor_db: -96.0,
        high_priority_threshold: 750,
    };
    policy.validate()?;
    Ok(policy)
}

pub fn live_low_latency_policy(sample_rate_hz: u32) -> Result<VoiceStealPolicy, VoiceStealError> {
    let mut hard_protect = BTreeSet::new();
    hard_protect.insert(VoiceRole::Vocal);
    hard_protect.insert(VoiceRole::Lead);
    let policy = VoiceStealPolicy {
        max_polyphony: 32,
        reserved_high_priority_slots: 4,
        steal_strategy: StealStrategy::ReleaseThenOldest,
        fade_curve: StealFadeCurve::Linear,
        steal_fade_frames: (u64::from(sample_rate_hz) * 3) / 1000,
        min_attack_protect_frames: (u64::from(sample_rate_hz) * 8) / 1000,
        min_hold_frames: (u64::from(sample_rate_hz) * 10) / 1000,
        same_note_retrigger_limit: 1,
        release_stage_bonus: 600,
        sustain_pedal_bonus: 180,
        energy_weight_per_db: 16,
        age_weight_per_10ms: 5,
        role_weight_scale: 1,
        max_voice_age_frames: u64::from(sample_rate_hz) * 16,
        sample_rate_hz,
        hard_protect_roles: hard_protect,
        energy_floor_db: -84.0,
        high_priority_threshold: 700,
    };
    policy.validate()?;
    Ok(policy)
}

pub fn ambient_pad_policy(sample_rate_hz: u32) -> Result<VoiceStealPolicy, VoiceStealError> {
    let policy = VoiceStealPolicy {
        max_polyphony: 96,
        reserved_high_priority_slots: 8,
        steal_strategy: StealStrategy::LowestEnergyFirst,
        fade_curve: StealFadeCurve::RaisedCosine,
        steal_fade_frames: (u64::from(sample_rate_hz) * 12) / 1000,
        min_attack_protect_frames: (u64::from(sample_rate_hz) * 30) / 1000,
        min_hold_frames: (u64::from(sample_rate_hz) * 40) / 1000,
        same_note_retrigger_limit: 4,
        release_stage_bonus: 350,
        sustain_pedal_bonus: 400,
        energy_weight_per_db: 22,
        age_weight_per_10ms: 1,
        role_weight_scale: 1,
        max_voice_age_frames: u64::from(sample_rate_hz) * 120,
        sample_rate_hz,
        hard_protect_roles: BTreeSet::new(),
        energy_floor_db: -108.0,
        high_priority_threshold: 800,
    };
    policy.validate()?;
    Ok(policy)
}

pub fn percussion_tight_policy(sample_rate_hz: u32) -> Result<VoiceStealPolicy, VoiceStealError> {
    let policy = VoiceStealPolicy {
        max_polyphony: 24,
        reserved_high_priority_slots: 2,
        steal_strategy: StealStrategy::SameNoteRetriggerFirst,
        fade_curve: StealFadeCurve::Exponential,
        steal_fade_frames: (u64::from(sample_rate_hz) * 2) / 1000,
        min_attack_protect_frames: (u64::from(sample_rate_hz) * 5) / 1000,
        min_hold_frames: (u64::from(sample_rate_hz) * 5) / 1000,
        same_note_retrigger_limit: 1,
        release_stage_bonus: 500,
        sustain_pedal_bonus: 100,
        energy_weight_per_db: 14,
        age_weight_per_10ms: 8,
        role_weight_scale: 1,
        max_voice_age_frames: u64::from(sample_rate_hz) * 8,
        sample_rate_hz,
        hard_protect_roles: BTreeSet::new(),
        energy_floor_db: -72.0,
        high_priority_threshold: 680,
    };
    policy.validate()?;
    Ok(policy)
}

#[derive(Clone, PartialEq, Debug)]
pub struct VoiceRequest {
    pub channel: ChannelId,
    pub note: NoteNumber,
    pub velocity: u8,
    pub role: VoiceRole,
    pub group: VoiceGroupId,
    pub priority_bias: i32,
    pub sustain_pedal: bool,
    pub pan_abs: f64,
    pub protection: ProtectionMode,
}

impl VoiceRequest {
    pub fn validate(&self) -> Result<(), VoiceStealError> {
        if self.velocity == 0 || self.velocity > 127 {
            return Err(VoiceStealError::InvalidVelocity(self.velocity));
        }
        if !self.pan_abs.is_finite() || self.pan_abs < 0.0 || self.pan_abs > 1.0 {
            return Err(VoiceStealError::InvalidPan(self.pan_abs));
        }
        Ok(())
    }

    pub fn effective_priority(&self) -> i32 {
        let vel_bonus = i32::from(self.velocity);
        self.role
            .default_priority()
            .saturating_add(vel_bonus)
            .saturating_add(self.priority_bias)
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct VoiceState {
    pub id: VoiceId,
    pub epoch: u64,
    pub channel: ChannelId,
    pub note: NoteNumber,
    pub velocity: u8,
    pub role: VoiceRole,
    pub group: VoiceGroupId,
    pub stage: VoiceStage,
    pub started_frame: u64,
    pub stage_entered_frame: u64,
    pub last_triggered_frame: u64,
    pub peak_energy_db: f64,
    pub current_energy_db: f64,
    pub base_priority: i32,
    pub protection: ProtectionMode,
    pub sustain_held: bool,
    pub pan_abs: f64,
    pub steal_count: u32,
    pub fade_remaining_frames: u64,
    pub fade_total_frames: u64,
    pub stolen_by: Option<VoiceId>,
}

impl VoiceState {
    pub fn age_frames(&self, now_frame: u64) -> u64 {
        now_frame.saturating_sub(self.started_frame)
    }

    pub fn stage_age_frames(&self, now_frame: u64) -> u64 {
        now_frame.saturating_sub(self.stage_entered_frame)
    }

    pub fn is_active(&self) -> bool {
        self.stage != VoiceStage::Idle
    }
}

#[derive(Clone, PartialEq, Debug)]
pub struct VoiceAgeSnapshot {
    pub voice_id: VoiceId,
    pub stage: VoiceStage,
    pub role: VoiceRole,
    pub age_frames: u64,
    pub age_micros: u64,
    pub stage_age_frames: u64,
    pub lifetime_ratio: f64,
    pub expired: bool,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StealScoreBreakdown {
    pub voice_id: VoiceId,
    pub eligible: bool,
    pub disqualify_reason_zh: Option<String>,
    pub role_score: i64,
    pub stage_score: i64,
    pub energy_score: i64,
    pub age_score: i64,
    pub protection_penalty: i64,
    pub same_note_bonus: i64,
    pub pedal_penalty: i64,
    pub pan_score: i64,
    pub total_steal_score: i64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct StealAuditEvent {
    pub frame: u64,
    pub victim_id: VoiceId,
    pub attacker_id: VoiceId,
    pub victim_stage: VoiceStage,
    pub victim_role: VoiceRole,
    pub attacker_role: VoiceRole,
    pub strategy: StealStrategy,
    pub victim_score: i64,
    pub victim_age_frames: u64,
    pub fade_frames: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AgeReclaimEvent {
    pub frame: u64,
    pub voice_id: VoiceId,
    pub role: VoiceRole,
    pub stage: VoiceStage,
    pub age_frames: u64,
    pub max_age_frames: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct AllocationOutcome {
    pub assigned_voice_id: VoiceId,
    pub stolen_voice_id: Option<VoiceId>,
    pub retriggered_same_note: bool,
    pub used_reserved_slot: bool,
    pub fade_frames: u64,
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct IntegrityReport {
    pub active_voices: usize,
    pub max_polyphony: usize,
    pub stealing_fade_voices: usize,
    pub hard_locked_voices: usize,
    pub duplicate_active_ids: usize,
    pub invalid_energy_voices: usize,
    pub out_of_range_fade_voices: usize,
    pub fingerprint: u64,
    pub issues_zh: Vec<String>,
}

impl IntegrityReport {
    pub fn is_clean(&self) -> bool {
        self.issues_zh.is_empty()
    }
}

pub fn compute_fade_gain(curve: StealFadeCurve, progress: f64) -> Result<f64, VoiceStealError> {
    if !progress.is_finite() || progress < 0.0 || progress > 1.0 {
        return Err(VoiceStealError::InvalidFadeProgress(progress));
    }
    let gain = match curve {
        StealFadeCurve::Linear => 1.0 - progress,
        StealFadeCurve::EqualPower => (progress * (PI * 0.5)).cos(),
        StealFadeCurve::Exponential => (1.0 - progress).powf(2.5),
        StealFadeCurve::RaisedCosine => 0.5 * (1.0 + (progress * PI).cos()),
    };
    Ok(gain.clamp(0.0, 1.0))
}

pub fn score_voice_for_steal(
    policy: &VoiceStealPolicy,
    voice: &VoiceState,
    req: &VoiceRequest,
    now_frame: u64,
) -> Result<StealScoreBreakdown, VoiceStealError> {
    let mut breakdown = StealScoreBreakdown {
        voice_id: voice.id,
        eligible: false,
        disqualify_reason_zh: None,
        role_score: 0,
        stage_score: 0,
        energy_score: 0,
        age_score: 0,
        protection_penalty: 0,
        same_note_bonus: 0,
        pedal_penalty: 0,
        pan_score: 0,
        total_steal_score: i64::MIN / 4,
    };

    if !voice.is_active() {
        breakdown.disqualify_reason_zh = Some("声部已空闲".to_string());
        return Ok(breakdown);
    }
    if voice.stage == VoiceStage::StealingFadeOut {
        breakdown.disqualify_reason_zh = Some("声部正在执行抢占淡出".to_string());
        return Ok(breakdown);
    }
    if voice.protection == ProtectionMode::HardLock {
        breakdown.disqualify_reason_zh = Some("声部处于硬锁定保护状态".to_string());
        return Ok(breakdown);
    }
    let req_prio = req.effective_priority();
    if policy.hard_protect_roles.contains(&voice.role) && req_prio <= voice.base_priority {
        breakdown.disqualify_reason_zh = Some("受保护角色禁止被同级或低级请求抢占".to_string());
        return Ok(breakdown);
    }

    let age = voice.age_frames(now_frame);
    let stage_age = voice.stage_age_frames(now_frame);
    if voice.stage == VoiceStage::Attack && stage_age < policy.min_attack_protect_frames {
        breakdown.disqualify_reason_zh = Some("声部处于起音保护窗口内".to_string());
        return Ok(breakdown);
    }
    if age < policy.min_hold_frames && !(voice.channel == req.channel && voice.note == req.note) {
        breakdown.disqualify_reason_zh = Some("声部未达到最小保持时间".to_string());
        return Ok(breakdown);
    }

    let is_same_note = voice.channel == req.channel && voice.note == req.note;
    let role_score = -i64::from(voice.base_priority).saturating_mul(policy.role_weight_scale);
    let stage_score = match voice.stage {
        VoiceStage::Release => policy.release_stage_bonus,
        VoiceStage::Decay => 120,
        VoiceStage::Sustain => 0,
        VoiceStage::Attack => -320,
        VoiceStage::Idle | VoiceStage::StealingFadeOut => -1000,
    };
    let clamped_db = voice.current_energy_db.clamp(policy.energy_floor_db, 0.0);
    let silence_db = (-clamped_db).round() as i64;
    let energy_score = silence_db.saturating_mul(policy.energy_weight_per_db);

    let age_us = policy.frames_to_micros(age);
    let age_10ms_ticks = (age_us / 10_000) as i64;
    let age_score = age_10ms_ticks.saturating_mul(policy.age_weight_per_10ms);

    let protection_penalty = match voice.protection {
        ProtectionMode::None => 0,
        ProtectionMode::SoftPenalty => -450,
        ProtectionMode::HardLock => -100_000,
    };
    let same_note_bonus = if is_same_note { 900 } else { 0 };
    let pedal_penalty = if voice.sustain_held && voice.stage == VoiceStage::Release {
        -policy.sustain_pedal_bonus
    } else if voice.sustain_held {
        -(policy.sustain_pedal_bonus / 2)
    } else {
        0
    };
    let pan_score = (voice.pan_abs.clamp(0.0, 1.0) * 180.0).round() as i64;

    let total = match policy.steal_strategy {
        StealStrategy::OldestFirst => {
            age_score.saturating_mul(100) + stage_score / 4 + protection_penalty
        }
        StealStrategy::LowestEnergyFirst => {
            energy_score.saturating_mul(100) + age_score + protection_penalty
        }
        StealStrategy::ReleaseThenOldest => {
            let release_tier = if voice.stage == VoiceStage::Release {
                100_000
            } else {
                0
            };
            release_tier + age_score.saturating_mul(10) + protection_penalty
        }
        StealStrategy::LowestPriorityWeighted => role_score
            .saturating_add(stage_score)
            .saturating_add(energy_score)
            .saturating_add(age_score)
            .saturating_add(protection_penalty)
            .saturating_add(same_note_bonus)
            .saturating_add(pedal_penalty)
            .saturating_add(pan_score),
        StealStrategy::SameNoteRetriggerFirst => {
            let same_tier = if is_same_note { 200_000 } else { 0 };
            same_tier + role_score + age_score + energy_score + protection_penalty
        }
        StealStrategy::FurthestFromCenter => {
            pan_score.saturating_mul(100) + age_score + stage_score + protection_penalty
        }
    };

    breakdown.eligible = true;
    breakdown.role_score = role_score;
    breakdown.stage_score = stage_score;
    breakdown.energy_score = energy_score;
    breakdown.age_score = age_score;
    breakdown.protection_penalty = protection_penalty;
    breakdown.same_note_bonus = same_note_bonus;
    breakdown.pedal_penalty = pedal_penalty;
    breakdown.pan_score = pan_score;
    breakdown.total_steal_score = total;
    Ok(breakdown)
}

#[derive(Clone, Debug)]
pub struct VoiceAllocator {
    policy: VoiceStealPolicy,
    current_frame: u64,
    next_voice_id: u64,
    next_epoch: u64,
    voices: BTreeMap<VoiceId, VoiceState>,
    steal_history: Vec<StealAuditEvent>,
    age_reclaim_history: Vec<AgeReclaimEvent>,
}

impl VoiceAllocator {
    pub fn new(policy: VoiceStealPolicy) -> Result<Self, VoiceStealError> {
        policy.validate()?;
        Ok(Self {
            policy,
            current_frame: 0,
            next_voice_id: 1,
            next_epoch: 1,
            voices: BTreeMap::new(),
            steal_history: Vec::new(),
            age_reclaim_history: Vec::new(),
        })
    }

    pub fn policy(&self) -> &VoiceStealPolicy {
        &self.policy
    }

    pub fn current_frame(&self) -> u64 {
        self.current_frame
    }

    pub fn active_voice_count(&self) -> usize {
        self.voices.values().filter(|v| v.is_active()).count()
    }

    pub fn voice(&self, id: VoiceId) -> Option<&VoiceState> {
        self.voices.get(&id)
    }

    pub fn steal_history(&self) -> &[StealAuditEvent] {
        &self.steal_history
    }

    pub fn age_reclaim_history(&self) -> &[AgeReclaimEvent] {
        &self.age_reclaim_history
    }

    pub fn update_policy(&mut self, policy: VoiceStealPolicy) -> Result<(), VoiceStealError> {
        policy.validate()?;
        self.policy = policy;
        Ok(())
    }

    pub fn advance_frames(&mut self, delta_frames: u64) -> Result<Vec<VoiceId>, VoiceStealError> {
        self.current_frame = self
            .current_frame
            .checked_add(delta_frames)
            .ok_or(VoiceStealError::FrameOverflow)?;

        let mut reclaimed = Vec::new();
        let ids: Vec<VoiceId> = self.voices.keys().copied().collect();
        for id in ids {
            if let Some(voice) = self.voices.get_mut(&id) {
                if voice.stage == VoiceStage::StealingFadeOut {
                    if delta_frames >= voice.fade_remaining_frames {
                        voice.fade_remaining_frames = 0;
                        voice.stage = VoiceStage::Idle;
                        voice.stage_entered_frame = self.current_frame;
                        reclaimed.push(id);
                    } else {
                        voice.fade_remaining_frames -= delta_frames;
                    }
                }
            }
        }
        let expired = self.reclaim_expired_voices();
        for ev in expired {
            if !reclaimed.contains(&ev.voice_id) {
                reclaimed.push(ev.voice_id);
            }
        }
        Ok(reclaimed)
    }

    pub fn reclaim_expired_voices(&mut self) -> Vec<AgeReclaimEvent> {
        let now = self.current_frame;
        let max_age = self.policy.max_voice_age_frames;
        let mut events = Vec::new();
        let ids: Vec<VoiceId> = self.voices.keys().copied().collect();
        for id in ids {
            if let Some(voice) = self.voices.get_mut(&id) {
                if voice.is_active() && voice.protection != ProtectionMode::HardLock {
                    let age = voice.age_frames(now);
                    if age >= max_age {
                        let ev = AgeReclaimEvent {
                            frame: now,
                            voice_id: id,
                            role: voice.role,
                            stage: voice.stage,
                            age_frames: age,
                            max_age_frames: max_age,
                        };
                        voice.stage = VoiceStage::Idle;
                        voice.stage_entered_frame = now;
                        voice.fade_remaining_frames = 0;
                        events.push(ev.clone());
                        self.age_reclaim_history.push(ev);
                    }
                }
            }
        }
        events
    }

    pub fn rank_steal_candidates(
        &self,
        req: &VoiceRequest,
    ) -> Result<Vec<StealScoreBreakdown>, VoiceStealError> {
        req.validate()?;
        let mut results = Vec::new();
        for voice in self.voices.values() {
            let breakdown = score_voice_for_steal(&self.policy, voice, req, self.current_frame)?;
            results.push(breakdown);
        }
        results.sort_by(|a, b| {
            b.eligible
                .cmp(&a.eligible)
                .then_with(|| b.total_steal_score.cmp(&a.total_steal_score))
                .then_with(|| a.voice_id.cmp(&b.voice_id))
        });
        Ok(results)
    }

    pub fn allocate_voice(
        &mut self,
        req: VoiceRequest,
    ) -> Result<AllocationOutcome, VoiceStealError> {
        req.validate()?;
        let active_count = self.active_voice_count();
        let req_prio = req.effective_priority();
        let reserved_threshold = self.policy.reserved_threshold();
        let used_reserved_slot = active_count >= reserved_threshold;

        if used_reserved_slot && req_prio < self.policy.high_priority_threshold {
            return Err(VoiceStealError::ReservedSlotBlocked {
                active_count,
                reserved_threshold,
            });
        }

        let same_note_ids: Vec<(u64, VoiceId)> = self
            .voices
            .values()
            .filter(|v| {
                v.is_active()
                    && v.stage != VoiceStage::StealingFadeOut
                    && v.channel == req.channel
                    && v.note == req.note
            })
            .map(|v| (v.started_frame, v.id))
            .collect();

        let mut stolen_voice_id: Option<VoiceId> = None;
        let mut retriggered_same_note = false;
        let mut chosen_score = 0_i64;
        let mut victim_stage = VoiceStage::Idle;
        let mut victim_role = VoiceRole::SubLayer;
        let mut victim_age = 0_u64;

        if same_note_ids.len() >= self.policy.same_note_retrigger_limit {
            let mut sorted = same_note_ids;
            sorted.sort();
            if let Some((_, vid)) = sorted.first().copied() {
                if let Some(victim) = self.voices.get(&vid) {
                    let sc = score_voice_for_steal(&self.policy, victim, &req, self.current_frame)?;
                    if sc.eligible {
                        stolen_voice_id = Some(vid);
                        retriggered_same_note = true;
                        chosen_score = sc.total_steal_score;
                        victim_stage = victim.stage;
                        victim_role = victim.role;
                        victim_age = victim.age_frames(self.current_frame);
                    }
                }
            }
        }

        if stolen_voice_id.is_none() && active_count >= self.policy.max_polyphony {
            let ranked = self.rank_steal_candidates(&req)?;
            if let Some(best) = ranked.into_iter().find(|r| r.eligible) {
                if let Some(victim) = self.voices.get(&best.voice_id) {
                    stolen_voice_id = Some(best.voice_id);
                    chosen_score = best.total_steal_score;
                    victim_stage = victim.stage;
                    victim_role = victim.role;
                    victim_age = victim.age_frames(self.current_frame);
                }
            } else {
                return Err(VoiceStealError::NoStealableVoiceAvailable {
                    active_count,
                    max_polyphony: self.policy.max_polyphony,
                });
            }
        }

        let new_id = VoiceId(self.next_voice_id);
        self.next_voice_id = self.next_voice_id.saturating_add(1);
        let new_epoch = self.next_epoch;
        self.next_epoch = self.next_epoch.saturating_add(1);

        let initial_db = ((f64::from(req.velocity) / 127.0).max(0.001).log10() * 20.0)
            .clamp(self.policy.energy_floor_db, 0.0);

        let mut fade_frames = 0_u64;
        if let Some(vid) = stolen_voice_id {
            fade_frames = self.policy.steal_fade_frames;
            if let Some(victim) = self.voices.get_mut(&vid) {
                victim.stage = VoiceStage::StealingFadeOut;
                victim.stage_entered_frame = self.current_frame;
                victim.fade_remaining_frames = fade_frames;
                victim.fade_total_frames = fade_frames;
                victim.steal_count = victim.steal_count.saturating_add(1);
                victim.stolen_by = Some(new_id);
            }
            self.steal_history.push(StealAuditEvent {
                frame: self.current_frame,
                victim_id: vid,
                attacker_id: new_id,
                victim_stage,
                victim_role,
                attacker_role: req.role,
                strategy: self.policy.steal_strategy,
                victim_score: chosen_score,
                victim_age_frames: victim_age,
                fade_frames,
            });
        }

        let new_voice = VoiceState {
            id: new_id,
            epoch: new_epoch,
            channel: req.channel,
            note: req.note,
            velocity: req.velocity,
            role: req.role,
            group: req.group,
            stage: VoiceStage::Attack,
            started_frame: self.current_frame,
            stage_entered_frame: self.current_frame,
            last_triggered_frame: self.current_frame,
            peak_energy_db: initial_db,
            current_energy_db: initial_db,
            base_priority: req_prio,
            protection: req.protection,
            sustain_held: req.sustain_pedal,
            pan_abs: req.pan_abs,
            steal_count: 0,
            fade_remaining_frames: 0,
            fade_total_frames: 0,
            stolen_by: None,
        };
        self.voices.insert(new_id, new_voice);

        Ok(AllocationOutcome {
            assigned_voice_id: new_id,
            stolen_voice_id,
            retriggered_same_note,
            used_reserved_slot,
            fade_frames,
        })
    }

    pub fn transition_stage(
        &mut self,
        voice_id: VoiceId,
        stage: VoiceStage,
    ) -> Result<(), VoiceStealError> {
        let voice = self
            .voices
            .get_mut(&voice_id)
            .ok_or(VoiceStealError::VoiceNotFound(voice_id))?;
        if voice.stage == VoiceStage::Idle && stage != VoiceStage::Idle {
            return Err(VoiceStealError::VoiceAlreadyIdle(voice_id));
        }
        voice.stage = stage;
        voice.stage_entered_frame = self.current_frame;
        if stage == VoiceStage::Idle {
            voice.fade_remaining_frames = 0;
        }
        Ok(())
    }

    pub fn trigger_release(&mut self, voice_id: VoiceId) -> Result<(), VoiceStealError> {
        self.transition_stage(voice_id, VoiceStage::Release)
    }

    pub fn update_energy(
        &mut self,
        voice_id: VoiceId,
        current_energy_db: f64,
    ) -> Result<(), VoiceStealError> {
        if !current_energy_db.is_finite() || current_energy_db > 12.0 || current_energy_db < -180.0
        {
            return Err(VoiceStealError::InvalidEnergyDb(format!(
                "{current_energy_db}"
            )));
        }
        let voice = self
            .voices
            .get_mut(&voice_id)
            .ok_or(VoiceStealError::VoiceNotFound(voice_id))?;
        if !voice.is_active() {
            return Err(VoiceStealError::VoiceAlreadyIdle(voice_id));
        }
        voice.current_energy_db = current_energy_db.clamp(self.policy.energy_floor_db, 12.0);
        if voice.current_energy_db > voice.peak_energy_db {
            voice.peak_energy_db = voice.current_energy_db;
        }
        Ok(())
    }

    pub fn set_protection(
        &mut self,
        voice_id: VoiceId,
        mode: ProtectionMode,
    ) -> Result<(), VoiceStealError> {
        let voice = self
            .voices
            .get_mut(&voice_id)
            .ok_or(VoiceStealError::VoiceNotFound(voice_id))?;
        voice.protection = mode;
        Ok(())
    }

    pub fn set_sustain_pedal(
        &mut self,
        channel: ChannelId,
        down: bool,
    ) -> Result<usize, VoiceStealError> {
        let mut updated = 0_usize;
        for voice in self.voices.values_mut() {
            if voice.is_active() && voice.channel == channel {
                voice.sustain_held = down;
                updated += 1;
            }
        }
        Ok(updated)
    }

    pub fn snapshot_ages(&self) -> Vec<VoiceAgeSnapshot> {
        let now = self.current_frame;
        let max_age = self.policy.max_voice_age_frames.max(1);
        let mut out = Vec::new();
        for voice in self.voices.values() {
            if voice.is_active() {
                let age = voice.age_frames(now);
                let ratio = (age as f64 / max_age as f64).clamp(0.0, 10.0);
                out.push(VoiceAgeSnapshot {
                    voice_id: voice.id,
                    stage: voice.stage,
                    role: voice.role,
                    age_frames: age,
                    age_micros: self.policy.frames_to_micros(age),
                    stage_age_frames: voice.stage_age_frames(now),
                    lifetime_ratio: ratio,
                    expired: age >= max_age,
                });
            }
        }
        out
    }

    pub fn audit_integrity(&self) -> IntegrityReport {
        let mut active_voices = 0_usize;
        let mut stealing_fade_voices = 0_usize;
        let mut hard_locked_voices = 0_usize;
        let mut invalid_energy_voices = 0_usize;
        let mut out_of_range_fade_voices = 0_usize;
        let mut seen_ids = BTreeSet::new();
        let mut duplicate_active_ids = 0_usize;
        let mut issues_zh = Vec::new();

        for voice in self.voices.values() {
            if !voice.is_active() {
                continue;
            }
            active_voices += 1;
            if !seen_ids.insert(voice.id) {
                duplicate_active_ids += 1;
            }
            if voice.stage == VoiceStage::StealingFadeOut {
                stealing_fade_voices += 1;
            }
            if voice.protection == ProtectionMode::HardLock {
                hard_locked_voices += 1;
            }
            if !voice.current_energy_db.is_finite() || voice.current_energy_db > 12.0 {
                invalid_energy_voices += 1;
            }
            if voice.fade_remaining_frames > voice.fade_total_frames {
                out_of_range_fade_voices += 1;
            }
        }

        if invalid_energy_voices > 0 {
            issues_zh.push(format!(
                "检测到 {invalid_energy_voices} 个声部存在异常能量值"
            ));
        }
        if out_of_range_fade_voices > 0 {
            issues_zh.push(format!(
                "检测到 {out_of_range_fade_voices} 个声部淡出剩余帧超过总淡出帧"
            ));
        }
        if active_voices > self.policy.max_polyphony + stealing_fade_voices {
            issues_zh.push(format!(
                "活跃声部数量 {active_voices} 超出最大复音上限 {} 与淡出缓冲 {} 之和",
                self.policy.max_polyphony, stealing_fade_voices
            ));
        }

        IntegrityReport {
            active_voices,
            max_polyphony: self.policy.max_polyphony,
            stealing_fade_voices,
            hard_locked_voices,
            duplicate_active_ids,
            invalid_energy_voices,
            out_of_range_fade_voices,
            fingerprint: self.compute_fingerprint(),
            issues_zh,
        }
    }

    pub fn compute_fingerprint(&self) -> u64 {
        let mut h = 0xcbf2_9ce4_8422_2325_u64;
        fn mix_u64(hash: &mut u64, val: u64) {
            for b in val.to_le_bytes() {
                *hash ^= u64::from(b);
                *hash = hash.wrapping_mul(0x0000_0100_0000_01b3_u64);
            }
        }
        mix_u64(&mut h, self.current_frame);
        mix_u64(&mut h, self.policy.max_polyphony as u64);
        mix_u64(&mut h, self.policy.reserved_high_priority_slots as u64);
        mix_u64(&mut h, u64::from(self.policy.steal_strategy.code()));
        mix_u64(&mut h, u64::from(self.policy.fade_curve.code()));
        mix_u64(&mut h, self.policy.steal_fade_frames);
        mix_u64(&mut h, self.policy.max_voice_age_frames);
        mix_u64(&mut h, u64::from(self.policy.sample_rate_hz));
        for voice in self.voices.values() {
            if !voice.is_active() {
                continue;
            }
            mix_u64(&mut h, voice.id.0);
            mix_u64(&mut h, voice.epoch);
            mix_u64(&mut h, u64::from(voice.channel.0));
            mix_u64(&mut h, u64::from(voice.note.0));
            mix_u64(&mut h, u64::from(voice.role.code()));
            mix_u64(&mut h, u64::from(voice.stage.code()));
            mix_u64(&mut h, u64::from(voice.protection.code()));
            mix_u64(&mut h, voice.started_frame);
            mix_u64(&mut h, voice.fade_remaining_frames);
            mix_u64(&mut h, voice.current_energy_db.to_bits());
        }
        h
    }
}

#[cfg(test)]
mod tests;
