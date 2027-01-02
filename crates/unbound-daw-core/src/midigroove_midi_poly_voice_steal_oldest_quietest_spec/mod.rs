use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_MAX_VOICES: usize = 1;
const MAX_MAX_VOICES: usize = 256;
const MIN_FADE_FRAMES: u32 = 4;
const MAX_FADE_FRAMES: u32 = 4800;
const MIN_SAMPLE_RATE_HZ: u32 = 8000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MAX_MIDI_NOTE: u8 = 127;
const MAX_MIDI_CHANNEL: u8 = 15;
const MAX_MIDI_VELOCITY: u8 = 127;
const MAX_PERMILLE_WEIGHT: u32 = 2000;
const MAX_AUDIT_ENTRIES: usize = 512;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceStealSpecError {
    InvalidMaxVoices {
        max_voices: usize,
    },
    InvalidMidiChannel {
        channel: u8,
    },
    InvalidMidiNote {
        note: u8,
    },
    InvalidVelocity {
        velocity: u8,
    },
    InvalidFadeFrames {
        frames: u32,
        max_frames: u32,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidEnvelopeLevel {
        reason: &'static str,
    },
    InvalidWeightConfig {
        reason: &'static str,
    },
    VoicePoolEmpty,
    VoiceNotFound {
        voice_id: u64,
    },
    FadeOutOverflow {
        requested: u32,
        capacity: u32,
    },
    InvalidReleaseTransition {
        voice_id: u64,
        state: VoiceLifecycle,
    },
    InvariantViolation {
        detail: String,
    },
}

impl fmt::Display for VoiceStealSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidMaxVoices { max_voices } => write!(
                f,
                "复音上限无效：{}，有效范围为 {}..={}",
                max_voices, MIN_MAX_VOICES, MAX_MAX_VOICES
            ),
            Self::InvalidMidiChannel { channel } => {
                write!(
                    f,
                    "MIDI 通道无效：{}，有效范围为 0..={}",
                    channel, MAX_MIDI_CHANNEL
                )
            }
            Self::InvalidMidiNote { note } => {
                write!(
                    f,
                    "MIDI 音高无效：{}，有效范围为 0..={}",
                    note, MAX_MIDI_NOTE
                )
            }
            Self::InvalidVelocity { velocity } => {
                write!(
                    f,
                    "MIDI 力度无效：{}，触发力度有效范围为 1..={}",
                    velocity, MAX_MIDI_VELOCITY
                )
            }
            Self::InvalidFadeFrames { frames, max_frames } => write!(
                f,
                "释放淡出采样帧数无效：{}，有效范围为 {}..={}",
                frames, MIN_FADE_FRAMES, max_frames
            ),
            Self::InvalidSampleRate { sample_rate_hz } => write!(
                f,
                "采样率无效：{} Hz，有效范围为 {}..={} Hz",
                sample_rate_hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
            ),
            Self::InvalidEnvelopeLevel { reason } => {
                write!(f, "包络电平参数无效：{}", reason)
            }
            Self::InvalidWeightConfig { reason } => {
                write!(f, "抢占权重配置无效：{}", reason)
            }
            Self::VoicePoolEmpty => write!(f, "声部池为空，无法执行抢占选择"),
            Self::VoiceNotFound { voice_id } => {
                write!(f, "未找到指定声部：{}", voice_id)
            }
            Self::FadeOutOverflow {
                requested,
                capacity,
            } => write!(f, "请求淡出采样数 {} 超出可用容量 {}", requested, capacity),
            Self::InvalidReleaseTransition { voice_id, state } => write!(
                f,
                "声部 {} 当前处于 {:?} 状态，无法执行释放转换",
                voice_id, state
            ),
            Self::InvariantViolation { detail } => {
                write!(f, "声部池不变量校验失败：{}", detail)
            }
        }
    }
}

impl Error for VoiceStealSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum VoiceLifecycle {
    Idle,
    Attack,
    Sustain,
    Release,
    StealingFade,
}

impl VoiceLifecycle {
    pub fn is_active(self) -> bool {
        !matches!(self, Self::Idle)
    }

    pub fn is_releasing(self) -> bool {
        matches!(self, Self::Release | Self::StealingFade)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceStealPolicy {
    Oldest,
    Quietest,
    SamePitchFirst,
    HybridPriority,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SamePitchBehavior {
    RetriggerSteal,
    StackNewVoice,
    PreferReleaseSamePitch,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VoiceFadeCurve {
    Linear,
    EqualPower,
    Exponential,
}

impl VoiceFadeCurve {
    pub fn gain_at(self, frame_index: u32, total_frames: u32) -> f64 {
        if total_frames == 0 {
            return 0.0;
        }
        if frame_index >= total_frames {
            return 0.0;
        }
        if total_frames == 1 {
            return 0.0;
        }
        let progress = f64::from(frame_index) / f64::from(total_frames - 1);
        let clamped = progress.clamp(0.0, 1.0);
        let remaining = 1.0 - clamped;
        match self {
            Self::Linear => remaining,
            Self::EqualPower => {
                let angle = clamped * core::f64::consts::FRAC_PI_2;
                angle.cos().clamp(0.0, 1.0)
            }
            Self::Exponential => {
                if clamped >= 1.0 {
                    0.0
                } else {
                    (remaining * remaining * remaining).clamp(0.0, 1.0)
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StealReason {
    SamePitchRetrigger,
    OldestVoice,
    QuietestVoice,
    ReleaseStageFirst,
    HybridScore,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VoiceStealConfig {
    pub max_voices: usize,
    pub policy: VoiceStealPolicy,
    pub same_pitch_behavior: SamePitchBehavior,
    pub fade_out_frames: u32,
    pub sample_rate_hz: u32,
    pub protect_lowest_note: bool,
    pub protect_highest_note: bool,
    pub protect_sustain_pedal: bool,
    pub age_weight_permille: u32,
    pub quietness_weight_permille: u32,
    pub release_bonus_permille: u32,
    pub same_pitch_bonus_permille: u32,
}

impl VoiceStealConfig {
    pub fn default_balanced() -> Self {
        Self {
            max_voices: 16,
            policy: VoiceStealPolicy::HybridPriority,
            same_pitch_behavior: SamePitchBehavior::RetriggerSteal,
            fade_out_frames: 128,
            sample_rate_hz: 48_000,
            protect_lowest_note: true,
            protect_highest_note: false,
            protect_sustain_pedal: true,
            age_weight_permille: 450,
            quietness_weight_permille: 550,
            release_bonus_permille: 600,
            same_pitch_bonus_permille: 1200,
        }
    }

    pub fn validate(&self) -> Result<(), VoiceStealSpecError> {
        if self.max_voices < MIN_MAX_VOICES || self.max_voices > MAX_MAX_VOICES {
            return Err(VoiceStealSpecError::InvalidMaxVoices {
                max_voices: self.max_voices,
            });
        }
        if self.fade_out_frames < MIN_FADE_FRAMES || self.fade_out_frames > MAX_FADE_FRAMES {
            return Err(VoiceStealSpecError::InvalidFadeFrames {
                frames: self.fade_out_frames,
                max_frames: MAX_FADE_FRAMES,
            });
        }
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(VoiceStealSpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        if self.age_weight_permille > MAX_PERMILLE_WEIGHT
            || self.quietness_weight_permille > MAX_PERMILLE_WEIGHT
            || self.release_bonus_permille > MAX_PERMILLE_WEIGHT
            || self.same_pitch_bonus_permille > MAX_PERMILLE_WEIGHT
        {
            return Err(VoiceStealSpecError::InvalidWeightConfig {
                reason: "权重或加分项超过 2000 千分比上限",
            });
        }
        if matches!(self.policy, VoiceStealPolicy::HybridPriority)
            && self.age_weight_permille == 0
            && self.quietness_weight_permille == 0
        {
            return Err(VoiceStealSpecError::InvalidWeightConfig {
                reason: "混合优先级策略下年龄权重与最弱权重不能同时为 0",
            });
        }
        Ok(())
    }

    pub fn fade_duration_ms(&self) -> f64 {
        (f64::from(self.fade_out_frames) / f64::from(self.sample_rate_hz)) * 1000.0
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ActiveVoice {
    pub voice_id: u64,
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub start_sample: u64,
    pub release_start_sample: Option<u64>,
    pub envelope_level: f64,
    pub lifecycle: VoiceLifecycle,
    pub sustain_held: bool,
    pub steal_count: u32,
    pub fade_curve: VoiceFadeCurve,
    pub fade_frames_total: u32,
    pub fade_frames_elapsed: u32,
}

impl ActiveVoice {
    pub fn is_active(&self) -> bool {
        self.lifecycle.is_active()
    }

    pub fn is_releasing(&self) -> bool {
        self.lifecycle.is_releasing()
    }

    pub fn age_samples(&self, now_sample: u64) -> u64 {
        now_sample.saturating_sub(self.start_sample)
    }

    pub fn current_gain(&self) -> f64 {
        if matches!(self.lifecycle, VoiceLifecycle::StealingFade) {
            let fade_gain = self
                .fade_curve
                .gain_at(self.fade_frames_elapsed, self.fade_frames_total);
            (self.envelope_level * fade_gain).clamp(0.0, 1.0)
        } else {
            self.envelope_level.clamp(0.0, 1.0)
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NoteTriggerRequest {
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub sample_pos: u64,
    pub initial_envelope: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VoiceAllocationOutcome {
    AllocatedFresh {
        voice_id: u64,
        slot_index: usize,
    },
    StolenVoice {
        new_voice_id: u64,
        stolen_voice_id: u64,
        stolen_note: u8,
        stolen_channel: u8,
        reason: StealReason,
        fade_out_frames: u32,
        slot_index: usize,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StealDecisionScore {
    pub voice_id: u64,
    pub slot_index: usize,
    pub tier: u8,
    pub composite_score: i64,
    pub age_samples: u64,
    pub quietness_permille: u32,
    pub same_pitch: bool,
    pub releasing: bool,
    pub protected: bool,
    pub reason: StealReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StealAuditRecord {
    pub sequence: u64,
    pub sample_pos: u64,
    pub incoming_note: u8,
    pub incoming_channel: u8,
    pub stolen_voice_id: u64,
    pub stolen_note: u8,
    pub stolen_channel: u8,
    pub reason: StealReason,
    pub fade_out_frames: u32,
}

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StealStats {
    pub total_allocations: u64,
    pub total_steals: u64,
    pub same_pitch_steals: u64,
    pub oldest_steals: u64,
    pub quietest_steals: u64,
    pub release_steals: u64,
    pub hybrid_steals: u64,
    pub completed_fades: u64,
}

#[derive(Debug, Clone)]
pub struct VoicePool {
    config: VoiceStealConfig,
    fade_curve: VoiceFadeCurve,
    voices: BTreeMap<usize, ActiveVoice>,
    note_index: BTreeMap<(u8, u8), BTreeSet<usize>>,
    sustain_pedals: BTreeSet<u8>,
    next_voice_id: u64,
    next_audit_seq: u64,
    audit_log: Vec<StealAuditRecord>,
    stats: StealStats,
}

impl VoicePool {
    pub fn new(
        config: VoiceStealConfig,
        fade_curve: VoiceFadeCurve,
    ) -> Result<Self, VoiceStealSpecError> {
        config.validate()?;
        Ok(Self {
            config,
            fade_curve,
            voices: BTreeMap::new(),
            note_index: BTreeMap::new(),
            sustain_pedals: BTreeSet::new(),
            next_voice_id: 1,
            next_audit_seq: 1,
            audit_log: Vec::new(),
            stats: StealStats::default(),
        })
    }

    pub fn config(&self) -> &VoiceStealConfig {
        &self.config
    }

    pub fn fade_curve(&self) -> VoiceFadeCurve {
        self.fade_curve
    }

    pub fn active_count(&self) -> usize {
        self.voices.len()
    }

    pub fn stats(&self) -> &StealStats {
        &self.stats
    }

    pub fn audit_log(&self) -> &[StealAuditRecord] {
        &self.audit_log
    }

    pub fn active_voices_by_slot(&self) -> &BTreeMap<usize, ActiveVoice> {
        &self.voices
    }

    pub fn voices_for_note(&self, channel: u8, note: u8) -> Vec<u64> {
        let Some(slots) = self.note_index.get(&(channel, note)) else {
            return Vec::new();
        };
        let mut ids = Vec::with_capacity(slots.len());
        for slot in slots {
            if let Some(voice) = self.voices.get(slot) {
                ids.push(voice.voice_id);
            }
        }
        ids
    }

    pub fn note_on(
        &mut self,
        request: NoteTriggerRequest,
    ) -> Result<VoiceAllocationOutcome, VoiceStealSpecError> {
        validate_channel_note(request.channel, request.note)?;
        if request.velocity == 0 || request.velocity > MAX_MIDI_VELOCITY {
            return Err(VoiceStealSpecError::InvalidVelocity {
                velocity: request.velocity,
            });
        }
        validate_envelope_level(request.initial_envelope)?;

        if matches!(
            self.config.same_pitch_behavior,
            SamePitchBehavior::RetriggerSteal
        ) && let Some(slot_index) = self.find_same_pitch_slot(request.channel, request.note)
        {
            return self.steal_slot(slot_index, request, StealReason::SamePitchRetrigger);
        }

        if let Some(slot_index) = self.find_free_slot() {
            let voice_id = self.allocate_voice_id();
            let voice = ActiveVoice {
                voice_id,
                channel: request.channel,
                note: request.note,
                velocity: request.velocity,
                start_sample: request.sample_pos,
                release_start_sample: None,
                envelope_level: request.initial_envelope,
                lifecycle: VoiceLifecycle::Attack,
                sustain_held: false,
                steal_count: 0,
                fade_curve: self.fade_curve,
                fade_frames_total: self.config.fade_out_frames,
                fade_frames_elapsed: 0,
            };
            self.insert_voice(slot_index, voice);
            self.stats.total_allocations = self.stats.total_allocations.saturating_add(1);
            return Ok(VoiceAllocationOutcome::AllocatedFresh {
                voice_id,
                slot_index,
            });
        }

        let ranked = self.rank_steal_candidates(request.channel, request.note, request.sample_pos);
        let Some(victim) = ranked.first() else {
            return Err(VoiceStealSpecError::VoicePoolEmpty);
        };
        let slot_index = victim.slot_index;
        let reason = victim.reason;
        self.steal_slot(slot_index, request, reason)
    }

    pub fn note_off(
        &mut self,
        channel: u8,
        note: u8,
        sample_pos: u64,
    ) -> Result<Vec<u64>, VoiceStealSpecError> {
        validate_channel_note(channel, note)?;
        let Some(slots) = self.note_index.get(&(channel, note)).cloned() else {
            return Ok(Vec::new());
        };
        let pedal_down = self.sustain_pedals.contains(&channel);
        let mut transitioned = Vec::new();
        for slot in slots {
            if let Some(voice) = self.voices.get_mut(&slot) {
                if pedal_down {
                    voice.sustain_held = true;
                    continue;
                }
                match voice.lifecycle {
                    VoiceLifecycle::Attack | VoiceLifecycle::Sustain => {
                        voice.lifecycle = VoiceLifecycle::Release;
                        voice.release_start_sample = Some(sample_pos);
                        voice.sustain_held = false;
                        transitioned.push(voice.voice_id);
                    }
                    VoiceLifecycle::Release | VoiceLifecycle::StealingFade => {}
                    VoiceLifecycle::Idle => {
                        return Err(VoiceStealSpecError::InvalidReleaseTransition {
                            voice_id: voice.voice_id,
                            state: voice.lifecycle,
                        });
                    }
                }
            }
        }
        Ok(transitioned)
    }

    pub fn set_sustain_pedal(&mut self, channel: u8, down: bool, sample_pos: u64) {
        if channel > MAX_MIDI_CHANNEL {
            return;
        }
        if down {
            self.sustain_pedals.insert(channel);
            return;
        }
        self.sustain_pedals.remove(&channel);
        for voice in self.voices.values_mut() {
            if voice.channel == channel
                && voice.sustain_held
                && matches!(
                    voice.lifecycle,
                    VoiceLifecycle::Attack | VoiceLifecycle::Sustain
                )
            {
                voice.sustain_held = false;
                voice.lifecycle = VoiceLifecycle::Release;
                voice.release_start_sample = Some(sample_pos);
            }
        }
    }

    pub fn update_envelope(
        &mut self,
        voice_id: u64,
        level: f64,
    ) -> Result<(), VoiceStealSpecError> {
        validate_envelope_level(level)?;
        for voice in self.voices.values_mut() {
            if voice.voice_id == voice_id {
                voice.envelope_level = level;
                if matches!(voice.lifecycle, VoiceLifecycle::Attack) && level >= 0.99 {
                    voice.lifecycle = VoiceLifecycle::Sustain;
                }
                return Ok(());
            }
        }
        Err(VoiceStealSpecError::VoiceNotFound { voice_id })
    }

    pub fn begin_steal_fade(
        &mut self,
        voice_id: u64,
        sample_pos: u64,
    ) -> Result<u32, VoiceStealSpecError> {
        for voice in self.voices.values_mut() {
            if voice.voice_id == voice_id {
                voice.lifecycle = VoiceLifecycle::StealingFade;
                voice.release_start_sample = Some(sample_pos);
                voice.fade_curve = self.fade_curve;
                voice.fade_frames_total = self.config.fade_out_frames;
                voice.fade_frames_elapsed = 0;
                return Ok(voice.fade_frames_total);
            }
        }
        Err(VoiceStealSpecError::VoiceNotFound { voice_id })
    }

    pub fn advance_frames(&mut self, frames: u32) -> Vec<u64> {
        let mut completed_slots = Vec::new();
        for (&slot, voice) in &mut self.voices {
            if matches!(voice.lifecycle, VoiceLifecycle::StealingFade) {
                voice.fade_frames_elapsed = voice.fade_frames_elapsed.saturating_add(frames);
                if voice.fade_frames_elapsed >= voice.fade_frames_total {
                    completed_slots.push((slot, voice.voice_id));
                }
            }
        }
        let mut reclaimed = Vec::with_capacity(completed_slots.len());
        for (slot, voice_id) in completed_slots {
            self.remove_voice_at(slot);
            self.stats.completed_fades = self.stats.completed_fades.saturating_add(1);
            reclaimed.push(voice_id);
        }
        reclaimed
    }

    pub fn render_steal_fade_envelope(
        &self,
        voice_id: u64,
        frames: u32,
    ) -> Result<Vec<f64>, VoiceStealSpecError> {
        if frames > MAX_FADE_FRAMES {
            return Err(VoiceStealSpecError::FadeOutOverflow {
                requested: frames,
                capacity: MAX_FADE_FRAMES,
            });
        }
        let Some(voice) = self.voices.values().find(|item| item.voice_id == voice_id) else {
            return Err(VoiceStealSpecError::VoiceNotFound { voice_id });
        };
        let mut output = Vec::with_capacity(frames as usize);
        let base_level = voice.envelope_level.clamp(0.0, 1.0);
        let total = voice.fade_frames_total.max(1);
        for offset in 0..frames {
            let idx = voice.fade_frames_elapsed.saturating_add(offset);
            let curve_gain = voice.fade_curve.gain_at(idx, total);
            output.push((base_level * curve_gain).clamp(0.0, 1.0));
        }
        Ok(output)
    }

    pub fn rank_steal_candidates(
        &self,
        incoming_channel: u8,
        incoming_note: u8,
        sample_pos: u64,
    ) -> Vec<StealDecisionScore> {
        if self.voices.is_empty() {
            return Vec::new();
        }
        let lowest_note = self.voices.values().map(|v| v.note).min();
        let highest_note = self.voices.values().map(|v| v.note).max();
        let max_age = self
            .voices
            .values()
            .map(|v| v.age_samples(sample_pos))
            .max()
            .unwrap_or_else(|| 1)
            .max(1);

        let mut scores = Vec::with_capacity(self.voices.len());
        for (&slot_index, voice) in &self.voices {
            let same_pitch = voice.channel == incoming_channel && voice.note == incoming_note;
            let releasing = voice.is_releasing();
            let protected = (self.config.protect_lowest_note && Some(voice.note) == lowest_note)
                || (self.config.protect_highest_note && Some(voice.note) == highest_note)
                || (self.config.protect_sustain_pedal && voice.sustain_held);
            let age_samples = voice.age_samples(sample_pos);
            let age_permille = ((u128::from(age_samples) * 1000) / u128::from(max_age)) as u32;
            let quietness_permille =
                ((1.0 - voice.current_gain()).clamp(0.0, 1.0) * 1000.0).round() as u32;

            let (tier, composite_score, reason) = self.score_voice(
                same_pitch,
                releasing,
                protected,
                age_permille,
                quietness_permille,
                voice.lifecycle,
            );

            scores.push(StealDecisionScore {
                voice_id: voice.voice_id,
                slot_index,
                tier,
                composite_score,
                age_samples,
                quietness_permille,
                same_pitch,
                releasing,
                protected,
                reason,
            });
        }

        scores.sort_by(|left, right| {
            right
                .tier
                .cmp(&left.tier)
                .then_with(|| right.composite_score.cmp(&left.composite_score))
                .then_with(|| right.age_samples.cmp(&left.age_samples))
                .then_with(|| right.quietness_permille.cmp(&left.quietness_permille))
                .then_with(|| left.voice_id.cmp(&right.voice_id))
        });
        scores
    }

    pub fn verify_invariants(&self) -> Result<(), VoiceStealSpecError> {
        if self.voices.len() > self.config.max_voices {
            return Err(VoiceStealSpecError::InvariantViolation {
                detail: format!(
                    "活跃声部数 {} 超过上限 {}",
                    self.voices.len(),
                    self.config.max_voices
                ),
            });
        }
        let mut seen_ids = BTreeSet::new();
        let mut indexed_count = 0usize;
        for (&slot, voice) in &self.voices {
            if slot >= self.config.max_voices {
                return Err(VoiceStealSpecError::InvariantViolation {
                    detail: format!("槽位索引 {} 超出上限 {}", slot, self.config.max_voices),
                });
            }
            if !seen_ids.insert(voice.voice_id) {
                return Err(VoiceStealSpecError::InvariantViolation {
                    detail: format!("检测到重复声部编号 {}", voice.voice_id),
                });
            }
            let Some(slots) = self.note_index.get(&(voice.channel, voice.note)) else {
                return Err(VoiceStealSpecError::InvariantViolation {
                    detail: format!("音高索引缺失槽位 {}", slot),
                });
            };
            if !slots.contains(&slot) {
                return Err(VoiceStealSpecError::InvariantViolation {
                    detail: format!("音高索引未登记槽位 {}", slot),
                });
            }
        }
        for slots in self.note_index.values() {
            indexed_count = indexed_count.saturating_add(slots.len());
            for slot in slots {
                if !self.voices.contains_key(slot) {
                    return Err(VoiceStealSpecError::InvariantViolation {
                        detail: format!("音高索引包含悬空槽位 {}", slot),
                    });
                }
            }
        }
        if indexed_count != self.voices.len() {
            return Err(VoiceStealSpecError::InvariantViolation {
                detail: format!(
                    "音高索引总数 {} 与活跃声部数 {} 不一致",
                    indexed_count,
                    self.voices.len()
                ),
            });
        }
        Ok(())
    }

    fn score_voice(
        &self,
        same_pitch: bool,
        releasing: bool,
        protected: bool,
        age_permille: u32,
        quietness_permille: u32,
        lifecycle: VoiceLifecycle,
    ) -> (u8, i64, StealReason) {
        let same_pitch_enabled = !matches!(
            self.config.same_pitch_behavior,
            SamePitchBehavior::StackNewVoice
        );
        if same_pitch && same_pitch_enabled {
            let prefer_release = matches!(
                self.config.same_pitch_behavior,
                SamePitchBehavior::PreferReleaseSamePitch
            );
            let tier = if prefer_release && releasing { 5 } else { 4 };
            let score = i64::from(self.config.same_pitch_bonus_permille)
                + if releasing {
                    i64::from(self.config.release_bonus_permille)
                } else {
                    0
                }
                + i64::from(age_permille);
            return (tier, score, StealReason::SamePitchRetrigger);
        }

        let steal_fade_boost = if matches!(lifecycle, VoiceLifecycle::StealingFade) {
            1u8
        } else {
            0u8
        };

        match self.config.policy {
            VoiceStealPolicy::Oldest => {
                let tier = 2 + steal_fade_boost - u8::from(protected);
                let score = i64::from(age_permille);
                (tier, score, StealReason::OldestVoice)
            }
            VoiceStealPolicy::Quietest => {
                let tier = 2 + steal_fade_boost - u8::from(protected);
                let score = i64::from(quietness_permille);
                (tier, score, StealReason::QuietestVoice)
            }
            VoiceStealPolicy::SamePitchFirst => {
                let tier = if releasing {
                    3 + steal_fade_boost
                } else {
                    2 - u8::from(protected)
                };
                let score = i64::from(quietness_permille) + i64::from(age_permille);
                let reason = if releasing {
                    StealReason::ReleaseStageFirst
                } else {
                    StealReason::OldestVoice
                };
                (tier, score, reason)
            }
            VoiceStealPolicy::HybridPriority => {
                let tier = if releasing {
                    3 + steal_fade_boost
                } else {
                    2 - u8::from(protected)
                };
                let weighted_age =
                    i64::from(age_permille) * i64::from(self.config.age_weight_permille) / 1000;
                let weighted_quiet = i64::from(quietness_permille)
                    * i64::from(self.config.quietness_weight_permille)
                    / 1000;
                let release_bonus = if releasing {
                    i64::from(self.config.release_bonus_permille)
                } else {
                    0
                };
                let score = weighted_age + weighted_quiet + release_bonus;
                let reason = if releasing {
                    StealReason::ReleaseStageFirst
                } else {
                    StealReason::HybridScore
                };
                (tier, score, reason)
            }
        }
    }

    fn steal_slot(
        &mut self,
        slot_index: usize,
        request: NoteTriggerRequest,
        reason: StealReason,
    ) -> Result<VoiceAllocationOutcome, VoiceStealSpecError> {
        let Some(old_voice) = self.remove_voice_at(slot_index) else {
            return Err(VoiceStealSpecError::VoicePoolEmpty);
        };
        let new_voice_id = self.allocate_voice_id();
        let fade_out_frames = self.config.fade_out_frames;
        let replacement = ActiveVoice {
            voice_id: new_voice_id,
            channel: request.channel,
            note: request.note,
            velocity: request.velocity,
            start_sample: request.sample_pos,
            release_start_sample: None,
            envelope_level: request.initial_envelope,
            lifecycle: VoiceLifecycle::Attack,
            sustain_held: false,
            steal_count: old_voice.steal_count.saturating_add(1),
            fade_curve: self.fade_curve,
            fade_frames_total: fade_out_frames,
            fade_frames_elapsed: 0,
        };
        self.insert_voice(slot_index, replacement);
        self.stats.total_allocations = self.stats.total_allocations.saturating_add(1);
        self.stats.total_steals = self.stats.total_steals.saturating_add(1);
        match reason {
            StealReason::SamePitchRetrigger => {
                self.stats.same_pitch_steals = self.stats.same_pitch_steals.saturating_add(1);
            }
            StealReason::OldestVoice => {
                self.stats.oldest_steals = self.stats.oldest_steals.saturating_add(1);
            }
            StealReason::QuietestVoice => {
                self.stats.quietest_steals = self.stats.quietest_steals.saturating_add(1);
            }
            StealReason::ReleaseStageFirst => {
                self.stats.release_steals = self.stats.release_steals.saturating_add(1);
            }
            StealReason::HybridScore => {
                self.stats.hybrid_steals = self.stats.hybrid_steals.saturating_add(1);
            }
        }
        let seq = self.next_audit_seq;
        self.next_audit_seq = self.next_audit_seq.saturating_add(1);
        if self.audit_log.len() >= MAX_AUDIT_ENTRIES {
            self.audit_log.remove(0);
        }
        self.audit_log.push(StealAuditRecord {
            sequence: seq,
            sample_pos: request.sample_pos,
            incoming_note: request.note,
            incoming_channel: request.channel,
            stolen_voice_id: old_voice.voice_id,
            stolen_note: old_voice.note,
            stolen_channel: old_voice.channel,
            reason,
            fade_out_frames,
        });

        Ok(VoiceAllocationOutcome::StolenVoice {
            new_voice_id,
            stolen_voice_id: old_voice.voice_id,
            stolen_note: old_voice.note,
            stolen_channel: old_voice.channel,
            reason,
            fade_out_frames,
            slot_index,
        })
    }

    fn find_free_slot(&self) -> Option<usize> {
        (0..self.config.max_voices).find(|slot| !self.voices.contains_key(slot))
    }

    fn find_same_pitch_slot(&self, channel: u8, note: u8) -> Option<usize> {
        let slots = self.note_index.get(&(channel, note))?;
        let mut best: Option<(bool, u64, usize)> = None;
        for &slot in slots {
            if let Some(voice) = self.voices.get(&slot) {
                let candidate = (voice.is_releasing(), voice.voice_id, slot);
                let replace = match best {
                    None => true,
                    Some((best_rel, best_id, _)) => {
                        (candidate.0 && !best_rel)
                            || (candidate.0 == best_rel && candidate.1 < best_id)
                    }
                };
                if replace {
                    best = Some(candidate);
                }
            }
        }
        best.map(|(_, _, slot)| slot)
    }

    fn insert_voice(&mut self, slot_index: usize, voice: ActiveVoice) {
        self.note_index
            .entry((voice.channel, voice.note))
            .or_default()
            .insert(slot_index);
        self.voices.insert(slot_index, voice);
    }

    fn remove_voice_at(&mut self, slot_index: usize) -> Option<ActiveVoice> {
        let removed = self.voices.remove(&slot_index)?;
        let key = (removed.channel, removed.note);
        let remove_entry = if let Some(slots) = self.note_index.get_mut(&key) {
            slots.remove(&slot_index);
            slots.is_empty()
        } else {
            false
        };
        if remove_entry {
            self.note_index.remove(&key);
        }
        Some(removed)
    }

    fn allocate_voice_id(&mut self) -> u64 {
        let id = self.next_voice_id;
        self.next_voice_id = self.next_voice_id.saturating_add(1);
        id
    }
}

fn validate_channel_note(channel: u8, note: u8) -> Result<(), VoiceStealSpecError> {
    if channel > MAX_MIDI_CHANNEL {
        return Err(VoiceStealSpecError::InvalidMidiChannel { channel });
    }
    if note > MAX_MIDI_NOTE {
        return Err(VoiceStealSpecError::InvalidMidiNote { note });
    }
    Ok(())
}

fn validate_envelope_level(level: f64) -> Result<(), VoiceStealSpecError> {
    if !level.is_finite() {
        return Err(VoiceStealSpecError::InvalidEnvelopeLevel {
            reason: "包络电平必须为有限浮点数",
        });
    }
    if !(0.0..=1.0).contains(&level) {
        return Err(VoiceStealSpecError::InvalidEnvelopeLevel {
            reason: "包络电平必须在 0.0..=1.0 范围内",
        });
    }
    Ok(())
}

#[cfg(test)]
mod tests;
