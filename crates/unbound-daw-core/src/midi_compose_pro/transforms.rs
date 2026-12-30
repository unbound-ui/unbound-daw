use std::collections::BTreeSet;

use serde::{Deserialize, Serialize};

use crate::groove_pool::GrooveTemplate;
use crate::id::NoteId;
use crate::model::{MidiClip, MidiNote, MidiPitch, MidiVelocity};
use crate::timebase::{Tick, TickDuration};

pub const MAX_HUMANIZE_TIMING_JITTER_TICKS: u16 = 60;
pub const MAX_HUMANIZE_VELOCITY_JITTER: u8 = 40;
pub const MAX_HUMANIZE_DURATION_JITTER_PCT: u8 = 30;
pub const MAX_GROOVE_QUANTIZE_PCT: u8 = 100;
pub const MIN_STRUM_STEP_TICKS: u64 = 1;
pub const MAX_STRUM_STEP_TICKS: u64 = 240;
pub const DEFAULT_STRUM_STEP_TICKS: u64 = 28;
pub const DEFAULT_CHORD_WINDOW_TICKS: u64 = 24;
pub const MIN_VELOCITY_SLOPE_PCT: i8 = -80;
pub const MAX_VELOCITY_SLOPE_PCT: i8 = 80;
pub const MIDI_VELOCITY_MIN: u8 = 1;
pub const MIDI_VELOCITY_MAX: u8 = 127;

#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct NoteTransformPlan {
    pub updated_notes: Vec<MidiNote>,
    pub removed_note_ids: Vec<NoteId>,
}

impl NoteTransformPlan {
    pub fn is_empty(&self) -> bool {
        self.updated_notes.is_empty() && self.removed_note_ids.is_empty()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct HumanizeConfig {
    pub seed: u64,
    pub timing_jitter_ticks: u16,
    pub velocity_jitter: u8,
    pub duration_jitter_pct: u8,
    pub groove_quantize_pct: u8,
}

impl Default for HumanizeConfig {
    fn default() -> Self {
        Self {
            seed: 42,
            timing_jitter_ticks: 14,
            velocity_jitter: 10,
            duration_jitter_pct: 8,
            groove_quantize_pct: 0,
        }
    }
}

impl HumanizeConfig {
    pub const fn clamped(self) -> Self {
        Self {
            seed: self.seed,
            timing_jitter_ticks: if self.timing_jitter_ticks > MAX_HUMANIZE_TIMING_JITTER_TICKS {
                MAX_HUMANIZE_TIMING_JITTER_TICKS
            } else {
                self.timing_jitter_ticks
            },
            velocity_jitter: if self.velocity_jitter > MAX_HUMANIZE_VELOCITY_JITTER {
                MAX_HUMANIZE_VELOCITY_JITTER
            } else {
                self.velocity_jitter
            },
            duration_jitter_pct: if self.duration_jitter_pct > MAX_HUMANIZE_DURATION_JITTER_PCT {
                MAX_HUMANIZE_DURATION_JITTER_PCT
            } else {
                self.duration_jitter_pct
            },
            groove_quantize_pct: if self.groove_quantize_pct > MAX_GROOVE_QUANTIZE_PCT {
                MAX_GROOVE_QUANTIZE_PCT
            } else {
                self.groove_quantize_pct
            },
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrumDirection {
    #[default]
    Up,
    Down,
    Alternate,
    CenterOut,
}

impl StrumDirection {
    pub const ALL: [Self; 4] = [Self::Up, Self::Down, Self::Alternate, Self::CenterOut];

    pub const fn next(self) -> Self {
        match self {
            Self::Up => Self::Down,
            Self::Down => Self::Alternate,
            Self::Alternate => Self::CenterOut,
            Self::CenterOut => Self::Up,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StrumCurve {
    #[default]
    Linear,
    Accelerate,
    Decelerate,
}

impl StrumCurve {
    pub const ALL: [Self; 3] = [Self::Linear, Self::Accelerate, Self::Decelerate];

    pub const fn next(self) -> Self {
        match self {
            Self::Linear => Self::Accelerate,
            Self::Accelerate => Self::Decelerate,
            Self::Decelerate => Self::Linear,
        }
    }

    pub fn evaluate_ratio(self, index: usize, count: usize) -> f64 {
        if count <= 1 {
            return 0.0;
        }
        let t = (index as f64) / ((count - 1) as f64);
        match self {
            Self::Linear => t,
            Self::Accelerate => t * t,
            Self::Decelerate => 1.0 - (1.0 - t) * (1.0 - t),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct StrumConfig {
    pub direction: StrumDirection,
    pub curve: StrumCurve,
    pub step_ticks: u64,
    pub chord_window_ticks: u64,
    pub velocity_slope_pct: i8,
    pub preserve_note_end: bool,
}

impl Default for StrumConfig {
    fn default() -> Self {
        Self {
            direction: StrumDirection::Up,
            curve: StrumCurve::Linear,
            step_ticks: DEFAULT_STRUM_STEP_TICKS,
            chord_window_ticks: DEFAULT_CHORD_WINDOW_TICKS,
            velocity_slope_pct: -12,
            preserve_note_end: true,
        }
    }
}

impl StrumConfig {
    pub const fn clamped(self) -> Self {
        let step_ticks = if self.step_ticks < MIN_STRUM_STEP_TICKS {
            MIN_STRUM_STEP_TICKS
        } else if self.step_ticks > MAX_STRUM_STEP_TICKS {
            MAX_STRUM_STEP_TICKS
        } else {
            self.step_ticks
        };
        let velocity_slope_pct = if self.velocity_slope_pct < MIN_VELOCITY_SLOPE_PCT {
            MIN_VELOCITY_SLOPE_PCT
        } else if self.velocity_slope_pct > MAX_VELOCITY_SLOPE_PCT {
            MAX_VELOCITY_SLOPE_PCT
        } else {
            self.velocity_slope_pct
        };
        Self {
            direction: self.direction,
            curve: self.curve,
            step_ticks,
            chord_window_ticks: self.chord_window_ticks,
            velocity_slope_pct,
            preserve_note_end: self.preserve_note_end,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct LegatoConfig {
    pub gap_ticks: u64,
    pub trim_overlaps: bool,
    pub extend_last_to_clip_end: bool,
}

impl Default for LegatoConfig {
    fn default() -> Self {
        Self {
            gap_ticks: 0,
            trim_overlaps: true,
            extend_last_to_clip_end: false,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct CleanupConfig {
    pub remove_same_pitch_overlaps: bool,
    pub deduplicate_window_ticks: u64,
    pub min_duration_ticks: u64,
}

impl Default for CleanupConfig {
    fn default() -> Self {
        Self {
            remove_same_pitch_overlaps: true,
            deduplicate_window_ticks: 12,
            min_duration_ticks: 10,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TimeScaleMode {
    Double,
    Halve,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ChordInversionDirection {
    Up,
    Down,
}

fn splitmix64(mut x: u64) -> u64 {
    x = x.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = x;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn deterministic_signed_unit(seed: u64, note_id: u64, channel: u64) -> f64 {
    let mixed = splitmix64(
        seed.wrapping_mul(0xD6E8_FEB8_6659_FD93)
            ^ note_id.wrapping_mul(0xA5A3_564E_27F8_862D)
            ^ channel.wrapping_mul(0x9E37_79B9_7F4A_7C15),
    );
    let unit = ((mixed >> 11) as f64) / ((1u64 << 53) as f64);
    unit * 2.0 - 1.0
}

fn collect_target_notes<'a>(
    clip: &'a MidiClip,
    selected_notes: &BTreeSet<NoteId>,
) -> Vec<&'a MidiNote> {
    let apply_all = selected_notes.is_empty();
    let mut notes: Vec<&MidiNote> = clip
        .notes
        .values()
        .filter(|note| apply_all || selected_notes.contains(&note.id))
        .collect();
    notes.sort_by_key(|note| (note.start_offset.get(), note.pitch.get(), note.id.get()));
    notes
}

fn clamp_note_within_clip(
    start: i64,
    duration: i64,
    clip_duration: u64,
    fallback_dur: TickDuration,
) -> (Tick, TickDuration) {
    let max_start = clip_duration.saturating_sub(1);
    let clamped_start = start.max(0).min(max_start as i64) as u64;
    let remaining = clip_duration.saturating_sub(clamped_start).max(1);
    let clamped_dur = duration.max(1).min(remaining as i64) as u64;
    (
        Tick::new(clamped_start),
        TickDuration::new(clamped_dur).unwrap_or(fallback_dur),
    )
}

fn clamp_velocity(raw: i64, fallback: MidiVelocity) -> MidiVelocity {
    let v = raw.clamp(i64::from(MIDI_VELOCITY_MIN), i64::from(MIDI_VELOCITY_MAX)) as u8;
    MidiVelocity::new(v).unwrap_or(fallback)
}

pub fn plan_humanize(
    clip: &MidiClip,
    selected_notes: &BTreeSet<NoteId>,
    config: HumanizeConfig,
    groove: Option<&GrooveTemplate>,
) -> NoteTransformPlan {
    let cfg = config.clamped();
    let clip_len = clip.duration.get();
    if clip_len == 0 {
        return NoteTransformPlan::default();
    }
    let targets = collect_target_notes(clip, selected_notes);
    let mut updated_notes = Vec::new();
    let groove_weight = f64::from(cfg.groove_quantize_pct) / 100.0;

    for note in targets {
        let orig_start = note.start_offset.get() as i64;
        let orig_dur = note.duration.get() as i64;
        let orig_vel = i64::from(note.velocity.get());

        let mut start_delta = 0i64;
        let mut vel_scale = 1.0_f64;
        let mut dur_scale = 1.0_f64;

        if let Some(template) = groove
            && groove_weight > 0.0
            && !template.points.is_empty()
        {
            let step_ticks = template.grid.step_ticks().max(1);
            let step_index = (note.start_offset.get() / step_ticks) as usize;
            if let Some(point) = template.point_at_step(step_index) {
                start_delta += (point.timing_offset_ticks as f64 * groove_weight).round() as i64;
                vel_scale = 1.0 + (point.velocity_scale - 1.0) * groove_weight;
                dur_scale = 1.0 + (point.duration_scale - 1.0) * groove_weight;
            }
        }

        let nid = note.id.get();
        if cfg.timing_jitter_ticks > 0 {
            let r = deterministic_signed_unit(cfg.seed, nid, 1);
            start_delta += (r * f64::from(cfg.timing_jitter_ticks)).round() as i64;
        }
        let vel_jitter = if cfg.velocity_jitter > 0 {
            let r = deterministic_signed_unit(cfg.seed, nid, 2);
            (r * f64::from(cfg.velocity_jitter)).round() as i64
        } else {
            0
        };
        let dur_jitter_scale = if cfg.duration_jitter_pct > 0 {
            let r = deterministic_signed_unit(cfg.seed, nid, 3);
            1.0 + r * (f64::from(cfg.duration_jitter_pct) / 100.0)
        } else {
            1.0
        };

        let target_start = orig_start + start_delta;
        let target_dur = ((orig_dur as f64) * dur_scale * dur_jitter_scale).round() as i64;
        let (clamped_start, clamped_dur) =
            clamp_note_within_clip(target_start, target_dur, clip_len, note.duration);
        let target_vel = clamp_velocity(
            ((orig_vel as f64) * vel_scale).round() as i64 + vel_jitter,
            note.velocity,
        );

        if clamped_start != note.start_offset
            || clamped_dur != note.duration
            || target_vel != note.velocity
        {
            let mut next_note = note.clone();
            next_note.start_offset = clamped_start;
            next_note.duration = clamped_dur;
            next_note.velocity = target_vel;
            updated_notes.push(next_note);
        }
    }

    NoteTransformPlan {
        updated_notes,
        removed_note_ids: Vec::new(),
    }
}

pub fn plan_strum(
    clip: &MidiClip,
    selected_notes: &BTreeSet<NoteId>,
    config: StrumConfig,
) -> NoteTransformPlan {
    let cfg = config.clamped();
    let clip_len = clip.duration.get();
    if clip_len == 0 {
        return NoteTransformPlan::default();
    }
    let targets = collect_target_notes(clip, selected_notes);
    if targets.len() < 2 {
        return NoteTransformPlan::default();
    }

    let mut groups: Vec<Vec<&MidiNote>> = Vec::new();
    for note in targets {
        if let Some(last_group) = groups.last_mut() {
            let anchor = last_group[0].start_offset.get();
            if note.start_offset.get().saturating_sub(anchor) <= cfg.chord_window_ticks {
                last_group.push(note);
                continue;
            }
        }
        groups.push(vec![note]);
    }

    let mut updated_notes = Vec::new();
    for (group_idx, mut group) in groups.into_iter().enumerate() {
        if group.len() < 2 {
            continue;
        }
        match cfg.direction {
            StrumDirection::Up => {
                group.sort_by_key(|n| (n.pitch.get(), n.id.get()));
            }
            StrumDirection::Down => {
                group.sort_by_key(|n| (std::cmp::Reverse(n.pitch.get()), n.id.get()));
            }
            StrumDirection::Alternate => {
                if group_idx % 2 == 0 {
                    group.sort_by_key(|n| (n.pitch.get(), n.id.get()));
                } else {
                    group.sort_by_key(|n| (std::cmp::Reverse(n.pitch.get()), n.id.get()));
                }
            }
            StrumDirection::CenterOut => {
                let sum: u32 = group.iter().map(|n| u32::from(n.pitch.get())).sum();
                let mid = (sum as f64) / (group.len() as f64);
                group.sort_by(|a, b| {
                    let da = (f64::from(a.pitch.get()) - mid).abs();
                    let db = (f64::from(b.pitch.get()) - mid).abs();
                    da.total_cmp(&db)
                        .then_with(|| a.pitch.get().cmp(&b.pitch.get()))
                        .then_with(|| a.id.get().cmp(&b.id.get()))
                });
            }
        }

        let count = group.len();
        let total_span = cfg.step_ticks.saturating_mul((count - 1) as u64);
        let anchor_start = group
            .iter()
            .map(|n| n.start_offset.get())
            .min()
            .unwrap_or(0);

        for (idx, note) in group.into_iter().enumerate() {
            let ratio = cfg.curve.evaluate_ratio(idx, count);
            let delay = (ratio * (total_span as f64)).round() as u64;
            let desired_start = anchor_start.saturating_add(delay);
            let orig_end = note.start_offset.get().saturating_add(note.duration.get());
            let desired_dur = if cfg.preserve_note_end && orig_end > desired_start {
                orig_end.saturating_sub(desired_start)
            } else {
                note.duration.get()
            };

            let (clamped_start, clamped_dur) = clamp_note_within_clip(
                desired_start as i64,
                desired_dur as i64,
                clip_len,
                note.duration,
            );

            let slope_factor = 1.0 + (f64::from(cfg.velocity_slope_pct) / 100.0) * ratio;
            let target_vel = clamp_velocity(
                (f64::from(note.velocity.get()) * slope_factor).round() as i64,
                note.velocity,
            );

            if clamped_start != note.start_offset
                || clamped_dur != note.duration
                || target_vel != note.velocity
            {
                let mut next_note = note.clone();
                next_note.start_offset = clamped_start;
                next_note.duration = clamped_dur;
                next_note.velocity = target_vel;
                updated_notes.push(next_note);
            }
        }
    }

    NoteTransformPlan {
        updated_notes,
        removed_note_ids: Vec::new(),
    }
}

pub fn plan_legato(
    clip: &MidiClip,
    selected_notes: &BTreeSet<NoteId>,
    config: LegatoConfig,
) -> NoteTransformPlan {
    let clip_len = clip.duration.get();
    if clip_len == 0 {
        return NoteTransformPlan::default();
    }
    let targets = collect_target_notes(clip, selected_notes);
    if targets.is_empty() {
        return NoteTransformPlan::default();
    }

    let mut distinct_starts: Vec<u64> = targets.iter().map(|n| n.start_offset.get()).collect();
    distinct_starts.dedup();

    let mut updated_notes = Vec::new();
    for note in targets {
        let start = note.start_offset.get();
        let next_start = distinct_starts.iter().copied().find(|&t| t > start);
        let desired_end = match next_start {
            Some(ns) => ns
                .saturating_sub(config.gap_ticks)
                .max(start.saturating_add(1)),
            None if config.extend_last_to_clip_end => clip_len,
            None => start.saturating_add(note.duration.get()),
        };

        let orig_end = start.saturating_add(note.duration.get());
        let final_end = if !config.trim_overlaps && orig_end > desired_end {
            orig_end
        } else {
            desired_end
        };

        let desired_dur = final_end.saturating_sub(start).max(1);
        let (clamped_start, clamped_dur) =
            clamp_note_within_clip(start as i64, desired_dur as i64, clip_len, note.duration);

        if clamped_start != note.start_offset || clamped_dur != note.duration {
            let mut next_note = note.clone();
            next_note.start_offset = clamped_start;
            next_note.duration = clamped_dur;
            updated_notes.push(next_note);
        }
    }

    NoteTransformPlan {
        updated_notes,
        removed_note_ids: Vec::new(),
    }
}

pub fn plan_cleanup(
    clip: &MidiClip,
    selected_notes: &BTreeSet<NoteId>,
    config: CleanupConfig,
) -> NoteTransformPlan {
    let targets = collect_target_notes(clip, selected_notes);
    if targets.is_empty() {
        return NoteTransformPlan::default();
    }

    let mut by_pitch: std::collections::BTreeMap<u8, Vec<MidiNote>> =
        std::collections::BTreeMap::new();
    let mut removed_ids = BTreeSet::new();

    for note in targets {
        if config.min_duration_ticks > 0 && note.duration.get() < config.min_duration_ticks {
            removed_ids.insert(note.id);
            continue;
        }
        by_pitch
            .entry(note.pitch.get())
            .or_default()
            .push(note.clone());
    }

    let mut updated_notes = Vec::new();
    for mut lane in by_pitch.into_values() {
        lane.sort_by_key(|n| {
            (
                n.start_offset.get(),
                std::cmp::Reverse(n.velocity.get()),
                n.id.get(),
            )
        });

        let mut kept: Vec<MidiNote> = Vec::with_capacity(lane.len());
        for note in lane {
            if let Some(prev) = kept.last()
                && note
                    .start_offset
                    .get()
                    .saturating_sub(prev.start_offset.get())
                    <= config.deduplicate_window_ticks
            {
                removed_ids.insert(note.id);
                continue;
            }
            kept.push(note);
        }

        if config.remove_same_pitch_overlaps && kept.len() >= 2 {
            for idx in 0..(kept.len() - 1) {
                let next_start = kept[idx + 1].start_offset.get();
                let cur_start = kept[idx].start_offset.get();
                let cur_end = cur_start.saturating_add(kept[idx].duration.get());
                if cur_end > next_start {
                    let trimmed_dur = next_start.saturating_sub(cur_start);
                    if trimmed_dur == 0 {
                        removed_ids.insert(kept[idx].id);
                    } else if let Ok(dur) = TickDuration::new(trimmed_dur) {
                        kept[idx].duration = dur;
                    }
                }
            }
        }

        for note in kept {
            if removed_ids.contains(&note.id) {
                continue;
            }
            if let Some(original) = clip.notes.get(&note.id)
                && *original != note
            {
                updated_notes.push(note);
            }
        }
    }

    NoteTransformPlan {
        updated_notes,
        removed_note_ids: removed_ids.into_iter().collect(),
    }
}

pub fn plan_time_scale(
    clip: &MidiClip,
    selected_notes: &BTreeSet<NoteId>,
    mode: TimeScaleMode,
) -> NoteTransformPlan {
    let clip_len = clip.duration.get();
    if clip_len == 0 {
        return NoteTransformPlan::default();
    }
    let targets = collect_target_notes(clip, selected_notes);
    if targets.is_empty() {
        return NoteTransformPlan::default();
    }
    let anchor = targets
        .iter()
        .map(|n| n.start_offset.get())
        .min()
        .unwrap_or(0);

    let mut updated_notes = Vec::new();
    for note in targets {
        let rel = note.start_offset.get().saturating_sub(anchor);
        let (new_rel, new_dur) = match mode {
            TimeScaleMode::Double => (rel.saturating_mul(2), note.duration.get().saturating_mul(2)),
            TimeScaleMode::Halve => (rel / 2, (note.duration.get() / 2).max(1)),
        };
        let desired_start = anchor.saturating_add(new_rel);
        let (clamped_start, clamped_dur) = clamp_note_within_clip(
            desired_start as i64,
            new_dur as i64,
            clip_len,
            note.duration,
        );
        if clamped_start != note.start_offset || clamped_dur != note.duration {
            let mut next_note = note.clone();
            next_note.start_offset = clamped_start;
            next_note.duration = clamped_dur;
            updated_notes.push(next_note);
        }
    }

    NoteTransformPlan {
        updated_notes,
        removed_note_ids: Vec::new(),
    }
}

pub fn plan_reverse_horizontal(
    clip: &MidiClip,
    selected_notes: &BTreeSet<NoteId>,
) -> NoteTransformPlan {
    let clip_len = clip.duration.get();
    if clip_len == 0 {
        return NoteTransformPlan::default();
    }
    let targets = collect_target_notes(clip, selected_notes);
    if targets.len() < 2 {
        return NoteTransformPlan::default();
    }
    let min_start = targets
        .iter()
        .map(|n| n.start_offset.get())
        .min()
        .unwrap_or(0);
    let max_end = targets
        .iter()
        .map(|n| n.start_offset.get().saturating_add(n.duration.get()))
        .max()
        .unwrap_or(min_start);

    let mut updated_notes = Vec::new();
    for note in targets {
        let end = note.start_offset.get().saturating_add(note.duration.get());
        let mirrored_start = min_start.saturating_add(max_end.saturating_sub(end));
        let (clamped_start, clamped_dur) = clamp_note_within_clip(
            mirrored_start as i64,
            note.duration.get() as i64,
            clip_len,
            note.duration,
        );
        if clamped_start != note.start_offset || clamped_dur != note.duration {
            let mut next_note = note.clone();
            next_note.start_offset = clamped_start;
            next_note.duration = clamped_dur;
            updated_notes.push(next_note);
        }
    }

    NoteTransformPlan {
        updated_notes,
        removed_note_ids: Vec::new(),
    }
}

pub fn plan_chord_inversion(
    clip: &MidiClip,
    selected_notes: &BTreeSet<NoteId>,
    direction: ChordInversionDirection,
) -> NoteTransformPlan {
    let targets = collect_target_notes(clip, selected_notes);
    if targets.len() < 2 {
        return NoteTransformPlan::default();
    }

    let chosen = match direction {
        ChordInversionDirection::Up => targets.iter().min_by_key(|n| (n.pitch.get(), n.id.get())),
        ChordInversionDirection::Down => targets
            .iter()
            .max_by_key(|n| (n.pitch.get(), std::cmp::Reverse(n.id.get()))),
    };
    let Some(target) = chosen else {
        return NoteTransformPlan::default();
    };

    let shifted = match direction {
        ChordInversionDirection::Up => target.pitch.get().checked_add(12).filter(|&p| p <= 127),
        ChordInversionDirection::Down => target.pitch.get().checked_sub(12),
    };
    let Some(new_pitch_val) = shifted else {
        return NoteTransformPlan::default();
    };
    let Ok(new_pitch) = MidiPitch::new(new_pitch_val) else {
        return NoteTransformPlan::default();
    };

    let mut next_note = (*target).clone();
    next_note.pitch = new_pitch;
    NoteTransformPlan {
        updated_notes: vec![next_note],
        removed_note_ids: Vec::new(),
    }
}
