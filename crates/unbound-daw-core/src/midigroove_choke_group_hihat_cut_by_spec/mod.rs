use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_FADE_MS: f64 = 0.0;
const MAX_FADE_MS: f64 = 200.0;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const DEFAULT_GM_DRUM_CHANNEL: u8 = 9;
const GM_CLOSED_HIHAT_NOTE: u8 = 42;
const GM_PEDAL_HIHAT_NOTE: u8 = 44;
const GM_OPEN_HIHAT_NOTE: u8 = 46;
const DEFAULT_HIHAT_GROUP_ID: u16 = 1;
const DEFAULT_HIHAT_FADE_MS: f64 = 12.0;
const DEFAULT_MIN_STEAL_MS: f64 = 2.0;
const DEFAULT_PPQ: u16 = 480;
const DEFAULT_BPM: f64 = 120.0;
const DEFAULT_MAX_SIMULTANEOUS_CHOKES: usize = 16;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChokeFadeCurve {
    Linear,
    EqualPower,
    Exponential,
    Cosine,
}

impl ChokeFadeCurve {
    pub fn gain_at(self, ratio: f64) -> f64 {
        let clamped = ratio.clamp(0.0, 1.0);
        match self {
            Self::Linear => 1.0 - clamped,
            Self::EqualPower => {
                let angle = clamped * core::f64::consts::FRAC_PI_2;
                angle.cos().max(0.0)
            }
            Self::Exponential => {
                let decay = (-4.605_170_185_988_092_f64 * clamped).exp();
                ((decay - 0.01) / 0.99).clamp(0.0, 1.0)
            }
            Self::Cosine => {
                let angle = clamped * core::f64::consts::PI;
                (0.5 * (1.0 + angle.cos())).clamp(0.0, 1.0)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChokePriority {
    NewestWins,
    ClosedHatWins,
    HighestVelocityWins,
    FixedOrder,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum HiHatRole {
    None,
    Closed,
    Pedal,
    HalfOpen,
    Open,
}

impl HiHatRole {
    pub fn tightness_rank(self) -> u8 {
        match self {
            Self::Closed => 4,
            Self::Pedal => 3,
            Self::HalfOpen => 2,
            Self::Open => 1,
            Self::None => 0,
        }
    }

    pub fn is_hihat(self) -> bool {
        self != Self::None
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ChokeCutReason {
    SameGroupMutex,
    CrossGroupCutBy,
    PedalCloseTruncate,
    SelfRetrigger,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ChokeError {
    InvalidChannel(u8),
    InvalidNote(u8),
    InvalidVelocity(u8),
    InvalidSampleRate(u32),
    InvalidTempo(f64),
    InvalidPpq(u16),
    InvalidFadeWindow {
        fade_ms: f64,
        min_ms: f64,
        max_ms: f64,
    },
    ZeroGroupId,
    MissingRule(u16),
    MissingCutByTarget {
        group_id: u16,
        target_group_id: u16,
    },
    InvalidTickOrder {
        prev_tick: u64,
        next_tick: u64,
    },
    InvalidSampleOrder {
        prev_sample: u64,
        next_sample: u64,
    },
    EmptyRuleSet,
    DuplicateNoteMapping {
        channel: u8,
        note: u8,
    },
    InvalidMaxSimultaneousChokes,
    TooManySimultaneousChokes {
        count: usize,
        limit: usize,
    },
}

impl fmt::Display for ChokeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidChannel(ch) => write!(f, "无效的 MIDI 通道编号：{ch}，合法范围为 0..=15"),
            Self::InvalidNote(note) => {
                write!(f, "无效的 MIDI 音符编号：{note}，合法范围为 0..=127")
            }
            Self::InvalidVelocity(vel) => write!(f, "无效的力度值：{vel}，合法范围为 0..=127"),
            Self::InvalidSampleRate(sr) => {
                write!(
                    f,
                    "无效的采样率：{sr} Hz，合法范围为 {MIN_SAMPLE_RATE_HZ}..={MAX_SAMPLE_RATE_HZ}"
                )
            }
            Self::InvalidTempo(bpm) => write!(f, "无效的速度值：{bpm} BPM，必须为正有限数"),
            Self::InvalidPpq(ppq) => write!(f, "无效的每四分音符分辨率：{ppq}，必须大于 0"),
            Self::InvalidFadeWindow {
                fade_ms,
                min_ms,
                max_ms,
            } => write!(
                f,
                "无效的释放淡出窗口：{fade_ms} ms，合法范围为 {min_ms}..={max_ms} ms"
            ),
            Self::ZeroGroupId => write!(f, "互斥止音组编号不能为 0"),
            Self::MissingRule(gid) => write!(f, "未找到止音组 {gid} 对应的规则定义"),
            Self::MissingCutByTarget {
                group_id,
                target_group_id,
            } => write!(
                f,
                "止音组 {group_id} 引用的截断目标组 {target_group_id} 不存在"
            ),
            Self::InvalidTickOrder {
                prev_tick,
                next_tick,
            } => write!(
                f,
                "事件 Tick 顺序非法：前一事件 {prev_tick} 大于当前事件 {next_tick}"
            ),
            Self::InvalidSampleOrder {
                prev_sample,
                next_sample,
            } => write!(
                f,
                "事件采样位置顺序非法：前一事件 {prev_sample} 大于当前事件 {next_sample}"
            ),
            Self::EmptyRuleSet => write!(f, "互斥止音组规则集合不能为空"),
            Self::DuplicateNoteMapping { channel, note } => {
                write!(f, "重复的音符映射：通道 {channel} 音符 {note}")
            }
            Self::InvalidMaxSimultaneousChokes => write!(f, "最大并发止音上限必须大于 0"),
            Self::TooManySimultaneousChokes { count, limit } => {
                write!(f, "并发止音数量 {count} 超过上限 {limit}")
            }
        }
    }
}

impl std::error::Error for ChokeError {}

#[derive(Debug, Clone, PartialEq)]
pub struct ChokeGroupRule {
    pub group_id: u16,
    pub name: String,
    pub cut_by_groups: BTreeSet<u16>,
    pub fade_out_ms: f64,
    pub min_steal_ms: f64,
    pub fade_curve: ChokeFadeCurve,
    pub priority: ChokePriority,
    pub respect_pedal_choke: bool,
    pub allow_self_retrigger_cut: bool,
}

impl ChokeGroupRule {
    pub fn validate(&self) -> Result<(), ChokeError> {
        if self.group_id == 0 {
            return Err(ChokeError::ZeroGroupId);
        }
        if !self.fade_out_ms.is_finite()
            || self.fade_out_ms < MIN_FADE_MS
            || self.fade_out_ms > MAX_FADE_MS
        {
            return Err(ChokeError::InvalidFadeWindow {
                fade_ms: self.fade_out_ms,
                min_ms: MIN_FADE_MS,
                max_ms: MAX_FADE_MS,
            });
        }
        if !self.min_steal_ms.is_finite()
            || self.min_steal_ms < MIN_FADE_MS
            || self.min_steal_ms > self.fade_out_ms
        {
            return Err(ChokeError::InvalidFadeWindow {
                fade_ms: self.min_steal_ms,
                min_ms: MIN_FADE_MS,
                max_ms: self.fade_out_ms,
            });
        }
        for target in &self.cut_by_groups {
            if *target == 0 {
                return Err(ChokeError::ZeroGroupId);
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumNoteMapping {
    pub channel: u8,
    pub note: u8,
    pub group_id: u16,
    pub role: HiHatRole,
    pub label: String,
}

impl DrumNoteMapping {
    pub fn validate(&self) -> Result<(), ChokeError> {
        if self.channel > 15 {
            return Err(ChokeError::InvalidChannel(self.channel));
        }
        if self.note > 127 {
            return Err(ChokeError::InvalidNote(self.note));
        }
        if self.group_id == 0 {
            return Err(ChokeError::ZeroGroupId);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ChokeSpec {
    pub sample_rate_hz: u32,
    pub ppq: u16,
    pub bpm: f64,
    pub rules: BTreeMap<u16, ChokeGroupRule>,
    pub note_map: BTreeMap<(u8, u8), DrumNoteMapping>,
    pub max_simultaneous_chokes: usize,
}

impl ChokeSpec {
    pub fn new_gm_hihat(sample_rate_hz: u32) -> Result<Self, ChokeError> {
        let mut rules = BTreeMap::new();
        let rule = ChokeGroupRule {
            group_id: DEFAULT_HIHAT_GROUP_ID,
            name: String::from("开闭镲互斥组"),
            cut_by_groups: BTreeSet::new(),
            fade_out_ms: DEFAULT_HIHAT_FADE_MS,
            min_steal_ms: DEFAULT_MIN_STEAL_MS,
            fade_curve: ChokeFadeCurve::EqualPower,
            priority: ChokePriority::ClosedHatWins,
            respect_pedal_choke: true,
            allow_self_retrigger_cut: true,
        };
        rules.insert(rule.group_id, rule);

        let mut note_map = BTreeMap::new();
        for (note, role, label) in [
            (GM_CLOSED_HIHAT_NOTE, HiHatRole::Closed, "闭镲"),
            (GM_PEDAL_HIHAT_NOTE, HiHatRole::Pedal, "脚踏镲"),
            (GM_OPEN_HIHAT_NOTE, HiHatRole::Open, "开镲"),
        ] {
            note_map.insert(
                (DEFAULT_GM_DRUM_CHANNEL, note),
                DrumNoteMapping {
                    channel: DEFAULT_GM_DRUM_CHANNEL,
                    note,
                    group_id: DEFAULT_HIHAT_GROUP_ID,
                    role,
                    label: String::from(label),
                },
            );
        }

        let spec = Self {
            sample_rate_hz,
            ppq: DEFAULT_PPQ,
            bpm: DEFAULT_BPM,
            rules,
            note_map,
            max_simultaneous_chokes: DEFAULT_MAX_SIMULTANEOUS_CHOKES,
        };
        spec.validate()?;
        Ok(spec)
    }

    pub fn add_rule(&mut self, rule: ChokeGroupRule) -> Result<(), ChokeError> {
        rule.validate()?;
        self.rules.insert(rule.group_id, rule);
        Ok(())
    }

    pub fn map_note(&mut self, mapping: DrumNoteMapping) -> Result<(), ChokeError> {
        mapping.validate()?;
        if !self.rules.contains_key(&mapping.group_id) {
            return Err(ChokeError::MissingRule(mapping.group_id));
        }
        let key = (mapping.channel, mapping.note);
        if self.note_map.contains_key(&key) {
            return Err(ChokeError::DuplicateNoteMapping {
                channel: mapping.channel,
                note: mapping.note,
            });
        }
        self.note_map.insert(key, mapping);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), ChokeError> {
        if self.sample_rate_hz < MIN_SAMPLE_RATE_HZ || self.sample_rate_hz > MAX_SAMPLE_RATE_HZ {
            return Err(ChokeError::InvalidSampleRate(self.sample_rate_hz));
        }
        if self.ppq == 0 {
            return Err(ChokeError::InvalidPpq(self.ppq));
        }
        if !self.bpm.is_finite() || self.bpm <= 0.0 {
            return Err(ChokeError::InvalidTempo(self.bpm));
        }
        if self.max_simultaneous_chokes == 0 {
            return Err(ChokeError::InvalidMaxSimultaneousChokes);
        }
        if self.rules.is_empty() {
            return Err(ChokeError::EmptyRuleSet);
        }
        for (gid, rule) in &self.rules {
            if *gid == 0 || *gid != rule.group_id {
                return Err(ChokeError::ZeroGroupId);
            }
            rule.validate()?;
            for target in &rule.cut_by_groups {
                if !self.rules.contains_key(target) {
                    return Err(ChokeError::MissingCutByTarget {
                        group_id: *gid,
                        target_group_id: *target,
                    });
                }
            }
        }
        for ((ch, note), mapping) in &self.note_map {
            mapping.validate()?;
            if *ch != mapping.channel || *note != mapping.note {
                return Err(ChokeError::InvalidNote(mapping.note));
            }
            if !self.rules.contains_key(&mapping.group_id) {
                return Err(ChokeError::MissingRule(mapping.group_id));
            }
        }
        Ok(())
    }

    pub fn fade_samples(&self, fade_ms: f64) -> Result<u64, ChokeError> {
        if !fade_ms.is_finite() || fade_ms < MIN_FADE_MS || fade_ms > MAX_FADE_MS {
            return Err(ChokeError::InvalidFadeWindow {
                fade_ms,
                min_ms: MIN_FADE_MS,
                max_ms: MAX_FADE_MS,
            });
        }
        let samples = (fade_ms * f64::from(self.sample_rate_hz) / 1000.0).round();
        Ok(samples.max(0.0) as u64)
    }

    pub fn ms_to_ticks(&self, ms: f64) -> Result<f64, ChokeError> {
        if !ms.is_finite() || ms < 0.0 {
            return Err(ChokeError::InvalidFadeWindow {
                fade_ms: ms,
                min_ms: 0.0,
                max_ms: MAX_FADE_MS,
            });
        }
        if !self.bpm.is_finite() || self.bpm <= 0.0 {
            return Err(ChokeError::InvalidTempo(self.bpm));
        }
        let ticks_per_ms = f64::from(self.ppq) * self.bpm / 60_000.0;
        Ok(ms * ticks_per_ms)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DrumNoteEvent {
    pub event_id: u64,
    pub tick: u64,
    pub sample_pos: u64,
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub duration_samples: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ActiveVoice {
    pub voice_id: u64,
    pub group_id: u16,
    pub role: HiHatRole,
    pub channel: u8,
    pub note: u8,
    pub velocity: u8,
    pub start_sample: u64,
    pub end_sample: u64,
    pub choked_at_sample: Option<u64>,
    pub fade_out_samples: u64,
    pub fade_curve: ChokeFadeCurve,
    pub choked_by_voice_id: Option<u64>,
}

impl ActiveVoice {
    pub fn effective_end_sample(&self) -> u64 {
        match self.choked_at_sample {
            Some(cut) => cut
                .saturating_add(self.fade_out_samples)
                .min(self.end_sample),
            None => self.end_sample,
        }
    }

    pub fn is_sounding_at(&self, sample_pos: u64) -> bool {
        sample_pos >= self.start_sample && sample_pos < self.effective_end_sample()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChokeCutDecision {
    pub victim_voice_id: u64,
    pub cutter_voice_id: u64,
    pub victim_note: u8,
    pub cutter_note: u8,
    pub group_id: u16,
    pub cut_at_sample: u64,
    pub fade_start_sample: u64,
    pub fade_end_sample: u64,
    pub fade_out_samples: u64,
    pub fade_curve: ChokeFadeCurve,
    pub reason: ChokeCutReason,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ChokeResolutionReport {
    pub resolved_voices: Vec<ActiveVoice>,
    pub decisions: Vec<ChokeCutDecision>,
    pub choked_count: usize,
    pub peak_fade_overlap: usize,
    pub total_truncated_samples: u64,
}

fn determine_cut_reason(
    victim: &ActiveVoice,
    victim_rule: &ChokeGroupRule,
    cutter_group_id: u16,
    cutter_role: HiHatRole,
    cutter_channel: u8,
    cutter_note: u8,
) -> Option<ChokeCutReason> {
    if victim.channel == cutter_channel && victim.note == cutter_note {
        if victim_rule.allow_self_retrigger_cut {
            return Some(ChokeCutReason::SelfRetrigger);
        }
        return None;
    }
    if victim.group_id == cutter_group_id {
        if victim_rule.respect_pedal_choke
            && cutter_role == HiHatRole::Pedal
            && victim.role == HiHatRole::Open
        {
            return Some(ChokeCutReason::PedalCloseTruncate);
        }
        return Some(ChokeCutReason::SameGroupMutex);
    }
    if victim_rule.cut_by_groups.contains(&cutter_group_id) {
        return Some(ChokeCutReason::CrossGroupCutBy);
    }
    None
}

fn cutter_wins_priority(
    priority: ChokePriority,
    victim: &ActiveVoice,
    cutter_role: HiHatRole,
    cutter_velocity: u8,
) -> bool {
    match priority {
        ChokePriority::NewestWins => true,
        ChokePriority::FixedOrder => cutter_role.tightness_rank() >= victim.role.tightness_rank(),
        ChokePriority::ClosedHatWins => {
            if victim.role.is_hihat() && cutter_role.is_hihat() {
                cutter_role.tightness_rank() >= victim.role.tightness_rank()
            } else {
                true
            }
        }
        ChokePriority::HighestVelocityWins => cutter_velocity >= victim.velocity,
    }
}

pub fn resolve_choke_sequence(
    spec: &ChokeSpec,
    events: &[DrumNoteEvent],
) -> Result<ChokeResolutionReport, ChokeError> {
    spec.validate()?;

    let mut prev_tick: Option<u64> = None;
    let mut prev_sample: Option<u64> = None;
    for ev in events {
        if ev.channel > 15 {
            return Err(ChokeError::InvalidChannel(ev.channel));
        }
        if ev.note > 127 {
            return Err(ChokeError::InvalidNote(ev.note));
        }
        if ev.velocity > 127 {
            return Err(ChokeError::InvalidVelocity(ev.velocity));
        }
        if let Some(pt) = prev_tick
            && ev.tick < pt
        {
            return Err(ChokeError::InvalidTickOrder {
                prev_tick: pt,
                next_tick: ev.tick,
            });
        }
        if let Some(ps) = prev_sample
            && ev.sample_pos < ps
        {
            return Err(ChokeError::InvalidSampleOrder {
                prev_sample: ps,
                next_sample: ev.sample_pos,
            });
        }
        prev_tick = Some(ev.tick);
        prev_sample = Some(ev.sample_pos);
    }

    let mut voices: Vec<ActiveVoice> = Vec::new();
    let mut decisions: Vec<ChokeCutDecision> = Vec::new();

    for ev in events {
        if ev.velocity == 0 {
            continue;
        }
        let mapping = match spec.note_map.get(&(ev.channel, ev.note)) {
            Some(m) => m,
            None => continue,
        };
        let cutter_rule = match spec.rules.get(&mapping.group_id) {
            Some(r) => r,
            None => return Err(ChokeError::MissingRule(mapping.group_id)),
        };

        let mut chokes_this_event: usize = 0;

        for victim in &mut voices {
            if !victim.is_sounding_at(ev.sample_pos) {
                continue;
            }
            if victim.choked_at_sample.is_some() {
                continue;
            }
            let victim_rule = match spec.rules.get(&victim.group_id) {
                Some(r) => r,
                None => return Err(ChokeError::MissingRule(victim.group_id)),
            };
            let Some(reason) = determine_cut_reason(
                victim,
                victim_rule,
                mapping.group_id,
                mapping.role,
                ev.channel,
                ev.note,
            ) else {
                continue;
            };
            if !cutter_wins_priority(victim_rule.priority, victim, mapping.role, ev.velocity) {
                continue;
            }

            chokes_this_event += 1;
            if chokes_this_event > spec.max_simultaneous_chokes {
                return Err(ChokeError::TooManySimultaneousChokes {
                    count: chokes_this_event,
                    limit: spec.max_simultaneous_chokes,
                });
            }

            let raw_fade_samples = spec.fade_samples(victim_rule.fade_out_ms)?;
            let remaining = victim.end_sample.saturating_sub(ev.sample_pos);
            let effective_fade = raw_fade_samples.min(remaining);

            victim.choked_at_sample = Some(ev.sample_pos);
            victim.fade_out_samples = effective_fade;
            victim.fade_curve = victim_rule.fade_curve;
            victim.choked_by_voice_id = Some(ev.event_id);

            decisions.push(ChokeCutDecision {
                victim_voice_id: victim.voice_id,
                cutter_voice_id: ev.event_id,
                victim_note: victim.note,
                cutter_note: ev.note,
                group_id: victim.group_id,
                cut_at_sample: ev.sample_pos,
                fade_start_sample: ev.sample_pos,
                fade_end_sample: ev.sample_pos.saturating_add(effective_fade),
                fade_out_samples: effective_fade,
                fade_curve: victim_rule.fade_curve,
                reason,
            });
        }

        let end_sample = ev.sample_pos.saturating_add(ev.duration_samples);
        voices.push(ActiveVoice {
            voice_id: ev.event_id,
            group_id: mapping.group_id,
            role: mapping.role,
            channel: ev.channel,
            note: ev.note,
            velocity: ev.velocity,
            start_sample: ev.sample_pos,
            end_sample,
            choked_at_sample: None,
            fade_out_samples: spec.fade_samples(cutter_rule.fade_out_ms)?,
            fade_curve: cutter_rule.fade_curve,
            choked_by_voice_id: None,
        });
    }

    let mut fade_deltas: BTreeMap<u64, i64> = BTreeMap::new();
    let mut total_truncated_samples: u64 = 0;

    for v in &voices {
        if let Some(cut) = v.choked_at_sample {
            let eff_end = cut.saturating_add(v.fade_out_samples).min(v.end_sample);
            total_truncated_samples =
                total_truncated_samples.saturating_add(v.end_sample.saturating_sub(eff_end));
            if eff_end > cut {
                *fade_deltas.entry(cut).or_insert(0) += 1;
                *fade_deltas.entry(eff_end).or_insert(0) -= 1;
            }
        }
    }

    let mut current_overlap: i64 = 0;
    let mut peak_fade_overlap: usize = 0;
    for delta in fade_deltas.values() {
        current_overlap += *delta;
        if current_overlap > 0 {
            let as_usize = current_overlap as usize;
            if as_usize > peak_fade_overlap {
                peak_fade_overlap = as_usize;
            }
        }
    }

    let choked_count = decisions.len();
    Ok(ChokeResolutionReport {
        resolved_voices: voices,
        decisions,
        choked_count,
        peak_fade_overlap,
        total_truncated_samples,
    })
}

pub fn sample_fade_envelope(voice: &ActiveVoice, sample_pos: u64) -> f64 {
    if sample_pos < voice.start_sample || sample_pos >= voice.end_sample {
        return 0.0;
    }
    match voice.choked_at_sample {
        None => 1.0,
        Some(cut) => {
            if sample_pos < cut {
                return 1.0;
            }
            if voice.fade_out_samples == 0 {
                return 0.0;
            }
            let elapsed = sample_pos.saturating_sub(cut);
            if elapsed >= voice.fade_out_samples {
                return 0.0;
            }
            let ratio = elapsed as f64 / voice.fade_out_samples as f64;
            voice.fade_curve.gain_at(ratio)
        }
    }
}

pub fn audit_no_hard_cut_clicks(report: &ChokeResolutionReport, min_fade_samples: u64) -> Vec<u64> {
    report
        .decisions
        .iter()
        .filter(|d| d.fade_out_samples < min_fade_samples)
        .map(|d| d.victim_voice_id)
        .collect()
}

#[cfg(test)]
mod tests;
