use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MIN_BPM: f64 = 20.0;
const MAX_BPM: f64 = 400.0;
const MAX_CONFIDENCE_PERMILLE: u16 = 1000;
const MAX_TIME_SIGNATURE_DENOM: u16 = 64;
const SECONDS_PER_MINUTE: f64 = 60.0;
const BISECTION_STEPS: usize = 64;
const EPSILON: f64 = 1e-12;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AnchorInterpolationMode {
    Step,
    Linear,
    SmoothStep,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl TimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, BeatGridAnchorError> {
        if numerator == 0
            || denominator == 0
            || denominator > MAX_TIME_SIGNATURE_DENOM
            || !denominator.is_power_of_two()
        {
            return Err(BeatGridAnchorError::InvalidTimeSignature {
                numerator,
                denominator,
            });
        }
        Ok(Self {
            numerator,
            denominator,
        })
    }

    pub fn beats_per_measure(self) -> f64 {
        f64::from(self.numerator) * (4.0 / f64::from(self.denominator))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BeatGridAnchor {
    pub anchor_id: u64,
    pub sample_pos: u64,
    pub beat_pos: f64,
    pub local_bpm: f64,
    pub locked: bool,
    pub confidence_permille: u16,
}

impl BeatGridAnchor {
    pub fn new(
        anchor_id: u64,
        sample_pos: u64,
        beat_pos: f64,
        local_bpm: f64,
        locked: bool,
        confidence_permille: u16,
    ) -> Result<Self, BeatGridAnchorError> {
        if anchor_id == 0 {
            return Err(BeatGridAnchorError::InvalidAnchorId { anchor_id });
        }
        if !beat_pos.is_finite() || beat_pos < 0.0 {
            return Err(BeatGridAnchorError::InvalidBeatPosition { beat_pos });
        }
        if !local_bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&local_bpm) {
            return Err(BeatGridAnchorError::InvalidBpm { bpm: local_bpm });
        }
        if confidence_permille > MAX_CONFIDENCE_PERMILLE {
            return Err(BeatGridAnchorError::InvalidConfidence {
                confidence_permille,
            });
        }
        Ok(Self {
            anchor_id,
            sample_pos,
            beat_pos,
            local_bpm,
            locked,
            confidence_permille,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnchorSegment {
    pub start_anchor_id: u64,
    pub end_anchor_id: u64,
    pub start_sample: u64,
    pub end_sample: u64,
    pub start_beat: f64,
    pub end_beat: f64,
    pub start_bpm: f64,
    pub end_bpm: f64,
    pub average_bpm: f64,
    pub interpolation_mode: AnchorInterpolationMode,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BarBeatPosition {
    pub measure: u64,
    pub beat: u32,
    pub sub_beat_tick: u32,
    pub absolute_beat: f64,
    pub local_bpm: f64,
    pub time_signature: TimeSignature,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MeasureSpan {
    pub measure_index: u64,
    pub start_sample: u64,
    pub end_sample: u64,
    pub start_beat: f64,
    pub end_beat: f64,
    pub time_signature: TimeSignature,
    pub average_bpm: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AnchorPlanSummary {
    pub anchor_count: usize,
    pub locked_count: usize,
    pub segment_count: usize,
    pub time_signature_change_count: usize,
    pub total_samples: u64,
    pub total_beats: f64,
    pub min_bpm: f64,
    pub max_bpm: f64,
    pub average_bpm: f64,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub enum BeatGridAnchorError {
    InvalidSampleRate { sample_rate_hz: u32 },
    InvalidPpq { ppq: u32 },
    InvalidTimeSignature { numerator: u16, denominator: u16 },
    InvalidBpm { bpm: f64 },
    InvalidBeatPosition { beat_pos: f64 },
    InvalidConfidence { confidence_permille: u16 },
    InvalidAnchorId { anchor_id: u64 },
    DuplicateAnchorId { anchor_id: u64 },
    DuplicateSamplePosition { sample_pos: u64 },
    AnchorNotFound { anchor_id: u64 },
    AnchorLocked { anchor_id: u64 },
    NonMonotonicBeatOrder { sample_pos: u64, beat_pos: f64 },
    InvalidMeasureIndex { measure_index: u64 },
    InvalidWindow { start_sample: u64, end_sample: u64 },
    InvalidSubdivision { subdivision: u32 },
    NumericalOverflow,
}

impl fmt::Display for BeatGridAnchorError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率无效：{sample_rate_hz} Hz")
            }
            Self::InvalidPpq { ppq } => {
                write!(f, "每四分音符脉冲数无效：{ppq}")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "拍号无效：{numerator}/{denominator}")
            }
            Self::InvalidBpm { bpm } => {
                write!(f, "局部速度超出允许范围：{bpm:.2} BPM")
            }
            Self::InvalidBeatPosition { beat_pos } => {
                write!(f, "节拍位置无效：{beat_pos}")
            }
            Self::InvalidConfidence {
                confidence_permille,
            } => {
                write!(f, "锚点置信度超出千分比范围：{confidence_permille}")
            }
            Self::InvalidAnchorId { anchor_id } => {
                write!(f, "锚点标识无效：{anchor_id}")
            }
            Self::DuplicateAnchorId { anchor_id } => {
                write!(f, "锚点标识重复：{anchor_id}")
            }
            Self::DuplicateSamplePosition { sample_pos } => {
                write!(f, "采样位置已存在锚点：{sample_pos}")
            }
            Self::AnchorNotFound { anchor_id } => {
                write!(f, "未找到指定锚点：{anchor_id}")
            }
            Self::AnchorLocked { anchor_id } => {
                write!(f, "锚点处于锁定状态，禁止修改或删除：{anchor_id}")
            }
            Self::NonMonotonicBeatOrder {
                sample_pos,
                beat_pos,
            } => {
                write!(
                    f,
                    "锚点节拍顺序非严格递增：采样位置 {sample_pos}，节拍 {beat_pos}"
                )
            }
            Self::InvalidMeasureIndex { measure_index } => {
                write!(f, "小节序号无效：{measure_index}")
            }
            Self::InvalidWindow {
                start_sample,
                end_sample,
            } => {
                write!(f, "重算区间无效：起始 {start_sample}，结束 {end_sample}")
            }
            Self::InvalidSubdivision { subdivision } => {
                write!(f, "网格细分值无效：{subdivision}")
            }
            Self::NumericalOverflow => {
                write!(f, "时间线换算发生数值溢出")
            }
        }
    }
}

impl Error for BeatGridAnchorError {}

#[derive(Debug, Clone)]
pub struct BeatGridAnchorPlan {
    sample_rate_hz: u32,
    ppq: u32,
    default_bpm: f64,
    default_time_signature: TimeSignature,
    interpolation_mode: AnchorInterpolationMode,
    anchors_by_sample: BTreeMap<u64, BeatGridAnchor>,
    sample_by_id: BTreeMap<u64, u64>,
    signature_changes: BTreeMap<u64, TimeSignature>,
    revision: u64,
}

impl BeatGridAnchorPlan {
    pub fn new(
        sample_rate_hz: u32,
        ppq: u32,
        default_bpm: f64,
        default_time_signature: TimeSignature,
        interpolation_mode: AnchorInterpolationMode,
    ) -> Result<Self, BeatGridAnchorError> {
        if sample_rate_hz == 0 {
            return Err(BeatGridAnchorError::InvalidSampleRate { sample_rate_hz });
        }
        if ppq == 0 {
            return Err(BeatGridAnchorError::InvalidPpq { ppq });
        }
        if !default_bpm.is_finite() || !(MIN_BPM..=MAX_BPM).contains(&default_bpm) {
            return Err(BeatGridAnchorError::InvalidBpm { bpm: default_bpm });
        }
        TimeSignature::new(
            default_time_signature.numerator,
            default_time_signature.denominator,
        )?;
        Ok(Self {
            sample_rate_hz,
            ppq,
            default_bpm,
            default_time_signature,
            interpolation_mode,
            anchors_by_sample: BTreeMap::new(),
            sample_by_id: BTreeMap::new(),
            signature_changes: BTreeMap::new(),
            revision: 0,
        })
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn ppq(&self) -> u32 {
        self.ppq
    }

    pub fn default_bpm(&self) -> f64 {
        self.default_bpm
    }

    pub fn default_time_signature(&self) -> TimeSignature {
        self.default_time_signature
    }

    pub fn interpolation_mode(&self) -> AnchorInterpolationMode {
        self.interpolation_mode
    }

    pub fn revision(&self) -> u64 {
        self.revision
    }

    pub fn set_interpolation_mode(&mut self, mode: AnchorInterpolationMode) {
        if self.interpolation_mode != mode {
            self.interpolation_mode = mode;
            self.bump_revision();
        }
    }

    pub fn anchor_by_id(&self, anchor_id: u64) -> Option<&BeatGridAnchor> {
        let sample_pos = self.sample_by_id.get(&anchor_id)?;
        self.anchors_by_sample.get(sample_pos)
    }

    pub fn anchors(&self) -> Vec<BeatGridAnchor> {
        self.anchors_by_sample.values().copied().collect()
    }

    pub fn add_anchor(&mut self, anchor: BeatGridAnchor) -> Result<(), BeatGridAnchorError> {
        let validated = BeatGridAnchor::new(
            anchor.anchor_id,
            anchor.sample_pos,
            anchor.beat_pos,
            anchor.local_bpm,
            anchor.locked,
            anchor.confidence_permille,
        )?;
        if self.sample_by_id.contains_key(&validated.anchor_id) {
            return Err(BeatGridAnchorError::DuplicateAnchorId {
                anchor_id: validated.anchor_id,
            });
        }
        if self.anchors_by_sample.contains_key(&validated.sample_pos) {
            return Err(BeatGridAnchorError::DuplicateSamplePosition {
                sample_pos: validated.sample_pos,
            });
        }
        self.validate_neighbor_order(validated.sample_pos, validated.beat_pos, None)?;
        self.sample_by_id
            .insert(validated.anchor_id, validated.sample_pos);
        self.anchors_by_sample
            .insert(validated.sample_pos, validated);
        self.bump_revision();
        Ok(())
    }

    pub fn remove_anchor(&mut self, anchor_id: u64) -> Result<BeatGridAnchor, BeatGridAnchorError> {
        let sample_pos = self
            .sample_by_id
            .get(&anchor_id)
            .copied()
            .ok_or(BeatGridAnchorError::AnchorNotFound { anchor_id })?;
        let existing = self
            .anchors_by_sample
            .get(&sample_pos)
            .copied()
            .ok_or(BeatGridAnchorError::AnchorNotFound { anchor_id })?;
        if existing.locked {
            return Err(BeatGridAnchorError::AnchorLocked { anchor_id });
        }
        self.sample_by_id.remove(&anchor_id);
        self.anchors_by_sample.remove(&sample_pos);
        self.bump_revision();
        Ok(existing)
    }

    pub fn set_anchor_locked(
        &mut self,
        anchor_id: u64,
        locked: bool,
    ) -> Result<(), BeatGridAnchorError> {
        let sample_pos = self
            .sample_by_id
            .get(&anchor_id)
            .copied()
            .ok_or(BeatGridAnchorError::AnchorNotFound { anchor_id })?;
        let anchor = self
            .anchors_by_sample
            .get_mut(&sample_pos)
            .ok_or(BeatGridAnchorError::AnchorNotFound { anchor_id })?;
        if anchor.locked != locked {
            anchor.locked = locked;
            self.bump_revision();
        }
        Ok(())
    }

    pub fn move_anchor(
        &mut self,
        anchor_id: u64,
        new_sample_pos: u64,
        new_beat_pos: f64,
        new_local_bpm: f64,
    ) -> Result<(), BeatGridAnchorError> {
        let old_sample_pos = self
            .sample_by_id
            .get(&anchor_id)
            .copied()
            .ok_or(BeatGridAnchorError::AnchorNotFound { anchor_id })?;
        let existing = self
            .anchors_by_sample
            .get(&old_sample_pos)
            .copied()
            .ok_or(BeatGridAnchorError::AnchorNotFound { anchor_id })?;
        if existing.locked {
            return Err(BeatGridAnchorError::AnchorLocked { anchor_id });
        }
        let updated = BeatGridAnchor::new(
            anchor_id,
            new_sample_pos,
            new_beat_pos,
            new_local_bpm,
            existing.locked,
            existing.confidence_permille,
        )?;
        if new_sample_pos != old_sample_pos && self.anchors_by_sample.contains_key(&new_sample_pos)
        {
            return Err(BeatGridAnchorError::DuplicateSamplePosition {
                sample_pos: new_sample_pos,
            });
        }
        self.validate_neighbor_order(new_sample_pos, new_beat_pos, Some(old_sample_pos))?;
        self.anchors_by_sample.remove(&old_sample_pos);
        self.anchors_by_sample.insert(new_sample_pos, updated);
        self.sample_by_id.insert(anchor_id, new_sample_pos);
        self.bump_revision();
        Ok(())
    }

    pub fn set_time_signature_at_measure(
        &mut self,
        measure_index: u64,
        sig: TimeSignature,
    ) -> Result<(), BeatGridAnchorError> {
        if measure_index == 0 {
            return Err(BeatGridAnchorError::InvalidMeasureIndex { measure_index });
        }
        let validated = TimeSignature::new(sig.numerator, sig.denominator)?;
        self.signature_changes.insert(measure_index, validated);
        self.bump_revision();
        Ok(())
    }

    pub fn remove_time_signature_change(
        &mut self,
        measure_index: u64,
    ) -> Result<Option<TimeSignature>, BeatGridAnchorError> {
        if measure_index == 0 {
            return Err(BeatGridAnchorError::InvalidMeasureIndex { measure_index });
        }
        let removed = self.signature_changes.remove(&measure_index);
        if removed.is_some() {
            self.bump_revision();
        }
        Ok(removed)
    }

    pub fn time_signature_at_measure(&self, measure_index: u64) -> TimeSignature {
        if measure_index == 0 {
            return self.default_time_signature;
        }
        self.signature_changes
            .range(..=measure_index)
            .next_back()
            .map(|(_, sig)| *sig)
            .unwrap_or(self.default_time_signature)
    }

    pub fn segments(&self) -> Result<Vec<AnchorSegment>, BeatGridAnchorError> {
        let mut iter = self.anchors_by_sample.values();
        let mut prev = match iter.next() {
            Some(first) => *first,
            None => return Ok(Vec::new()),
        };
        let mut result = Vec::new();
        for next in iter {
            let delta_samples = next.sample_pos.saturating_sub(prev.sample_pos);
            let delta_beats = next.beat_pos - prev.beat_pos;
            let average_bpm = self.bpm_from_span(delta_samples, delta_beats)?;
            result.push(AnchorSegment {
                start_anchor_id: prev.anchor_id,
                end_anchor_id: next.anchor_id,
                start_sample: prev.sample_pos,
                end_sample: next.sample_pos,
                start_beat: prev.beat_pos,
                end_beat: next.beat_pos,
                start_bpm: prev.local_bpm,
                end_bpm: next.local_bpm,
                average_bpm,
                interpolation_mode: self.interpolation_mode,
            });
            prev = *next;
        }
        Ok(result)
    }

    pub fn interpolate_bpm_at_sample(&self, sample_pos: u64) -> Result<f64, BeatGridAnchorError> {
        if self.anchors_by_sample.is_empty() {
            return Ok(self.default_bpm);
        }
        if let Some(exact) = self.anchors_by_sample.get(&sample_pos) {
            return Ok(exact.local_bpm);
        }
        let prev = self
            .anchors_by_sample
            .range(..sample_pos)
            .next_back()
            .map(|(_, a)| *a);
        let next = self
            .anchors_by_sample
            .range(sample_pos..)
            .next()
            .map(|(_, a)| *a);
        match (prev, next) {
            (None, Some(first)) => Ok(first.local_bpm),
            (Some(last), None) => Ok(last.local_bpm),
            (Some(start), Some(end)) => {
                let span = (end.sample_pos - start.sample_pos) as f64;
                let t = ((sample_pos - start.sample_pos) as f64 / span).clamp(0.0, 1.0);
                let bpm =
                    interpolate_rate(start.local_bpm, end.local_bpm, t, self.interpolation_mode);
                if !bpm.is_finite() {
                    return Err(BeatGridAnchorError::NumericalOverflow);
                }
                Ok(bpm)
            }
            (None, None) => Ok(self.default_bpm),
        }
    }

    pub fn sample_to_beat(&self, sample_pos: u64) -> Result<f64, BeatGridAnchorError> {
        if self.anchors_by_sample.is_empty() {
            let beats = self.samples_to_beats_at_bpm(sample_pos as f64, self.default_bpm);
            return check_finite(beats);
        }
        if let Some(exact) = self.anchors_by_sample.get(&sample_pos) {
            return Ok(exact.beat_pos);
        }
        let prev = self
            .anchors_by_sample
            .range(..sample_pos)
            .next_back()
            .map(|(_, a)| *a);
        let next = self
            .anchors_by_sample
            .range(sample_pos..)
            .next()
            .map(|(_, a)| *a);
        match (prev, next) {
            (None, Some(first)) => {
                let delta_samples = (first.sample_pos - sample_pos) as f64;
                let delta_beats = self.samples_to_beats_at_bpm(delta_samples, first.local_bpm);
                check_finite(first.beat_pos - delta_beats)
            }
            (Some(last), None) => {
                let delta_samples = (sample_pos - last.sample_pos) as f64;
                let delta_beats = self.samples_to_beats_at_bpm(delta_samples, last.local_bpm);
                check_finite(last.beat_pos + delta_beats)
            }
            (Some(start), Some(end)) => {
                let span = (end.sample_pos - start.sample_pos) as f64;
                let t = ((sample_pos - start.sample_pos) as f64 / span).clamp(0.0, 1.0);
                let progress =
                    normalized_progress(start.local_bpm, end.local_bpm, t, self.interpolation_mode);
                check_finite(start.beat_pos + (end.beat_pos - start.beat_pos) * progress)
            }
            (None, None) => Ok(0.0),
        }
    }

    pub fn beat_to_sample(&self, beat_pos: f64) -> Result<u64, BeatGridAnchorError> {
        if !beat_pos.is_finite() || beat_pos < 0.0 {
            return Err(BeatGridAnchorError::InvalidBeatPosition { beat_pos });
        }
        if self.anchors_by_sample.is_empty() {
            return self.beats_to_samples_at_bpm(beat_pos, self.default_bpm);
        }
        let ordered: Vec<BeatGridAnchor> = self.anchors_by_sample.values().copied().collect();
        let first = ordered[0];
        if beat_pos <= first.beat_pos {
            let delta_beats = first.beat_pos - beat_pos;
            let delta_samples = self.beats_to_samples_at_bpm(delta_beats, first.local_bpm)?;
            return Ok(first.sample_pos.saturating_sub(delta_samples));
        }
        let last = ordered[ordered.len() - 1];
        if beat_pos >= last.beat_pos {
            let delta_beats = beat_pos - last.beat_pos;
            let delta_samples = self.beats_to_samples_at_bpm(delta_beats, last.local_bpm)?;
            return last
                .sample_pos
                .checked_add(delta_samples)
                .ok_or(BeatGridAnchorError::NumericalOverflow);
        }
        for pair in ordered.windows(2) {
            let start = pair[0];
            let end = pair[1];
            if beat_pos >= start.beat_pos && beat_pos <= end.beat_pos {
                let target_u =
                    ((beat_pos - start.beat_pos) / (end.beat_pos - start.beat_pos)).clamp(0.0, 1.0);
                let t = invert_normalized_progress(
                    start.local_bpm,
                    end.local_bpm,
                    target_u,
                    self.interpolation_mode,
                );
                let span = (end.sample_pos - start.sample_pos) as f64;
                let offset = (span * t).round();
                if !offset.is_finite() || offset < 0.0 || offset > u64::MAX as f64 {
                    return Err(BeatGridAnchorError::NumericalOverflow);
                }
                return start
                    .sample_pos
                    .checked_add(offset as u64)
                    .ok_or(BeatGridAnchorError::NumericalOverflow);
            }
        }
        Err(BeatGridAnchorError::NumericalOverflow)
    }

    pub fn sample_to_bar_beat(
        &self,
        sample_pos: u64,
    ) -> Result<BarBeatPosition, BeatGridAnchorError> {
        let raw_beat = self.sample_to_beat(sample_pos)?;
        let absolute_beat = if raw_beat < 0.0 { 0.0 } else { raw_beat };
        let local_bpm = self.interpolate_bpm_at_sample(sample_pos)?;
        let (measure, measure_start_beat, sig) = self.locate_measure_for_beat(absolute_beat);
        let beat_in_measure = (absolute_beat - measure_start_beat).max(0.0);
        let beat_floor = beat_in_measure.floor();
        let frac = (beat_in_measure - beat_floor).clamp(0.0, 1.0);
        let mut beat = beat_floor as u32 + 1;
        let mut sub_beat_tick = (frac * f64::from(self.ppq)).round() as u32;
        if sub_beat_tick >= self.ppq {
            sub_beat_tick = 0;
            beat += 1;
        }
        Ok(BarBeatPosition {
            measure,
            beat,
            sub_beat_tick,
            absolute_beat,
            local_bpm,
            time_signature: sig,
        })
    }

    pub fn recalculate_measures(
        &self,
        start_sample: u64,
        end_sample: u64,
    ) -> Result<Vec<MeasureSpan>, BeatGridAnchorError> {
        if end_sample <= start_sample {
            return Err(BeatGridAnchorError::InvalidWindow {
                start_sample,
                end_sample,
            });
        }
        let start_beat_raw = self.sample_to_beat(start_sample)?;
        let start_beat_clamped = start_beat_raw.max(0.0);
        let end_beat = self.sample_to_beat(end_sample)?;
        if end_beat <= start_beat_clamped {
            return Ok(Vec::new());
        }
        let (mut measure_index, mut measure_start_beat, mut sig) =
            self.locate_measure_for_beat(start_beat_clamped);
        let mut spans = Vec::new();
        while measure_start_beat < end_beat - EPSILON {
            let measure_len_beats = sig.beats_per_measure();
            let measure_end_beat = measure_start_beat + measure_len_beats;
            let span_start_sample = self.beat_to_sample(measure_start_beat)?;
            let span_end_sample = self.beat_to_sample(measure_end_beat)?;
            let delta_samples = span_end_sample.saturating_sub(span_start_sample);
            let average_bpm = if delta_samples > 0 {
                self.bpm_from_span(delta_samples, measure_len_beats)?
            } else {
                self.interpolate_bpm_at_sample(span_start_sample)?
            };
            spans.push(MeasureSpan {
                measure_index,
                start_sample: span_start_sample,
                end_sample: span_end_sample,
                start_beat: measure_start_beat,
                end_beat: measure_end_beat,
                time_signature: sig,
                average_bpm,
            });
            measure_index = measure_index
                .checked_add(1)
                .ok_or(BeatGridAnchorError::NumericalOverflow)?;
            measure_start_beat = measure_end_beat;
            sig = self.time_signature_at_measure(measure_index);
        }
        Ok(spans)
    }

    pub fn snap_sample_to_grid(
        &self,
        sample_pos: u64,
        subdivision: u32,
    ) -> Result<u64, BeatGridAnchorError> {
        if subdivision == 0 {
            return Err(BeatGridAnchorError::InvalidSubdivision { subdivision });
        }
        let beat = self.sample_to_beat(sample_pos)?.max(0.0);
        let factor = f64::from(subdivision);
        let snapped_beat = ((beat * factor).round() / factor).max(0.0);
        self.beat_to_sample(snapped_beat)
    }

    pub fn prune_unlocked_low_confidence(
        &mut self,
        min_confidence_permille: u16,
    ) -> Result<BTreeSet<u64>, BeatGridAnchorError> {
        if min_confidence_permille > MAX_CONFIDENCE_PERMILLE {
            return Err(BeatGridAnchorError::InvalidConfidence {
                confidence_permille: min_confidence_permille,
            });
        }
        let mut removed = BTreeSet::new();
        let to_remove: Vec<(u64, u64)> = self
            .anchors_by_sample
            .values()
            .filter(|a| !a.locked && a.confidence_permille < min_confidence_permille)
            .map(|a| (a.sample_pos, a.anchor_id))
            .collect();
        for (sample_pos, anchor_id) in to_remove {
            self.anchors_by_sample.remove(&sample_pos);
            self.sample_by_id.remove(&anchor_id);
            removed.insert(anchor_id);
        }
        if !removed.is_empty() {
            self.bump_revision();
        }
        Ok(removed)
    }

    pub fn summary(&self) -> Result<AnchorPlanSummary, BeatGridAnchorError> {
        let anchor_count = self.anchors_by_sample.len();
        let locked_count = self.anchors_by_sample.values().filter(|a| a.locked).count();
        let time_signature_change_count = self.signature_changes.len();
        if anchor_count == 0 {
            return Ok(AnchorPlanSummary {
                anchor_count: 0,
                locked_count: 0,
                segment_count: 0,
                time_signature_change_count,
                total_samples: 0,
                total_beats: 0.0,
                min_bpm: self.default_bpm,
                max_bpm: self.default_bpm,
                average_bpm: self.default_bpm,
                revision: self.revision,
            });
        }
        let mut min_bpm = MAX_BPM;
        let mut max_bpm = MIN_BPM;
        for anchor in self.anchors_by_sample.values() {
            if anchor.local_bpm < min_bpm {
                min_bpm = anchor.local_bpm;
            }
            if anchor.local_bpm > max_bpm {
                max_bpm = anchor.local_bpm;
            }
        }
        let first = self
            .anchors_by_sample
            .values()
            .next()
            .copied()
            .ok_or(BeatGridAnchorError::NumericalOverflow)?;
        let last = self
            .anchors_by_sample
            .values()
            .next_back()
            .copied()
            .ok_or(BeatGridAnchorError::NumericalOverflow)?;
        let total_samples = last.sample_pos.saturating_sub(first.sample_pos);
        let total_beats = last.beat_pos - first.beat_pos;
        let average_bpm = if anchor_count >= 2 && total_samples > 0 {
            self.bpm_from_span(total_samples, total_beats)?
        } else {
            first.local_bpm
        };
        Ok(AnchorPlanSummary {
            anchor_count,
            locked_count,
            segment_count: anchor_count.saturating_sub(1),
            time_signature_change_count,
            total_samples,
            total_beats,
            min_bpm,
            max_bpm,
            average_bpm,
            revision: self.revision,
        })
    }

    fn locate_measure_for_beat(&self, beat: f64) -> (u64, f64, TimeSignature) {
        let mut measure_index: u64 = 1;
        let mut cursor_beat: f64 = 0.0;
        loop {
            let sig = self.time_signature_at_measure(measure_index);
            let len = sig.beats_per_measure();
            if cursor_beat + len > beat + EPSILON {
                return (measure_index, cursor_beat, sig);
            }
            cursor_beat += len;
            measure_index = measure_index.saturating_add(1);
        }
    }

    fn validate_neighbor_order(
        &self,
        sample_pos: u64,
        beat_pos: f64,
        exclude_sample: Option<u64>,
    ) -> Result<(), BeatGridAnchorError> {
        if let Some((_, prev)) = self
            .anchors_by_sample
            .range(..sample_pos)
            .rev()
            .find(|(s, _)| Some(**s) != exclude_sample)
            && prev.beat_pos >= beat_pos
        {
            return Err(BeatGridAnchorError::NonMonotonicBeatOrder {
                sample_pos,
                beat_pos,
            });
        }
        if let Some((_, next)) = self
            .anchors_by_sample
            .range(sample_pos..)
            .find(|(s, _)| Some(**s) != exclude_sample && **s != sample_pos)
            && beat_pos >= next.beat_pos
        {
            return Err(BeatGridAnchorError::NonMonotonicBeatOrder {
                sample_pos,
                beat_pos,
            });
        }
        Ok(())
    }

    fn samples_to_beats_at_bpm(&self, delta_samples: f64, bpm: f64) -> f64 {
        let seconds = delta_samples / f64::from(self.sample_rate_hz);
        seconds * (bpm / SECONDS_PER_MINUTE)
    }

    fn beats_to_samples_at_bpm(
        &self,
        delta_beats: f64,
        bpm: f64,
    ) -> Result<u64, BeatGridAnchorError> {
        let seconds = delta_beats * (SECONDS_PER_MINUTE / bpm);
        let samples = (seconds * f64::from(self.sample_rate_hz)).round();
        if !samples.is_finite() || samples < 0.0 || samples > u64::MAX as f64 {
            return Err(BeatGridAnchorError::NumericalOverflow);
        }
        Ok(samples as u64)
    }

    fn bpm_from_span(
        &self,
        delta_samples: u64,
        delta_beats: f64,
    ) -> Result<f64, BeatGridAnchorError> {
        if delta_samples == 0 || !delta_beats.is_finite() || delta_beats <= 0.0 {
            return Err(BeatGridAnchorError::NumericalOverflow);
        }
        let seconds = delta_samples as f64 / f64::from(self.sample_rate_hz);
        let bpm = (delta_beats / seconds) * SECONDS_PER_MINUTE;
        check_finite(bpm)
    }

    fn bump_revision(&mut self) {
        self.revision = self.revision.saturating_add(1);
    }
}

fn check_finite(value: f64) -> Result<f64, BeatGridAnchorError> {
    if value.is_finite() {
        Ok(value)
    } else {
        Err(BeatGridAnchorError::NumericalOverflow)
    }
}

fn interpolate_rate(start_bpm: f64, end_bpm: f64, t: f64, mode: AnchorInterpolationMode) -> f64 {
    match mode {
        AnchorInterpolationMode::Step => start_bpm,
        AnchorInterpolationMode::Linear => start_bpm + (end_bpm - start_bpm) * t,
        AnchorInterpolationMode::SmoothStep => {
            let s = t * t * (3.0 - 2.0 * t);
            start_bpm + (end_bpm - start_bpm) * s
        }
    }
}

fn normalized_progress(start_bpm: f64, end_bpm: f64, t: f64, mode: AnchorInterpolationMode) -> f64 {
    match mode {
        AnchorInterpolationMode::Step => t,
        AnchorInterpolationMode::Linear => {
            let denom = 0.5 * (start_bpm + end_bpm);
            if denom <= 0.0 {
                return t;
            }
            let num = start_bpm * t + 0.5 * (end_bpm - start_bpm) * t * t;
            (num / denom).clamp(0.0, 1.0)
        }
        AnchorInterpolationMode::SmoothStep => {
            let denom = 0.5 * (start_bpm + end_bpm);
            if denom <= 0.0 {
                return t;
            }
            let t2 = t * t;
            let num = start_bpm * t + (end_bpm - start_bpm) * (t2 * t - 0.5 * t2 * t2);
            (num / denom).clamp(0.0, 1.0)
        }
    }
}

fn invert_normalized_progress(
    start_bpm: f64,
    end_bpm: f64,
    target_u: f64,
    mode: AnchorInterpolationMode,
) -> f64 {
    if target_u <= 0.0 {
        return 0.0;
    }
    if target_u >= 1.0 {
        return 1.0;
    }
    if mode == AnchorInterpolationMode::Step {
        return target_u;
    }
    let mut low = 0.0;
    let mut high = 1.0;
    for _ in 0..BISECTION_STEPS {
        let mid = 0.5 * (low + high);
        if normalized_progress(start_bpm, end_bpm, mid, mode) < target_u {
            low = mid;
        } else {
            high = mid;
        }
    }
    0.5 * (low + high)
}

#[cfg(test)]
mod tests;
