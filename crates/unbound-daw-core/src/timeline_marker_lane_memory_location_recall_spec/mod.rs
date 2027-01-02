use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MIN_SLOT_NUMBER: u16 = 1;
const MAX_SLOT_NUMBER: u16 = 999;
const MIN_BPM_MILLI: u32 = 10_000;
const MAX_BPM_MILLI: u32 = 999_000;
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_PPQ: u32 = 24;
const MAX_PPQ: u32 = 9_600;
const MAX_NAME_LEN: usize = 96;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct MemoryLocationSlot(u16);

impl MemoryLocationSlot {
    pub fn new(number: u16) -> Result<Self, MemoryLocationError> {
        if !(MIN_SLOT_NUMBER..=MAX_SLOT_NUMBER).contains(&number) {
            return Err(MemoryLocationError::InvalidSlotNumber {
                value: number,
                min: MIN_SLOT_NUMBER,
                max: MAX_SLOT_NUMBER,
            });
        }
        Ok(Self(number))
    }

    pub fn number(self) -> u16 {
        self.0
    }

    pub fn min_number() -> u16 {
        MIN_SLOT_NUMBER
    }

    pub fn max_number() -> u16 {
        MAX_SLOT_NUMBER
    }
}

impl fmt::Display for MemoryLocationSlot {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TimebaseAnchor {
    MusicalTicks,
    AbsoluteSamples,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TempoPoint {
    pub start_tick: u64,
    pub bpm_milli: u32,
}

impl TempoPoint {
    pub fn new(start_tick: u64, bpm_milli: u32) -> Result<Self, MemoryLocationError> {
        if !(MIN_BPM_MILLI..=MAX_BPM_MILLI).contains(&bpm_milli) {
            return Err(MemoryLocationError::InvalidTempoBpm {
                bpm_milli,
                min: MIN_BPM_MILLI,
                max: MAX_BPM_MILLI,
            });
        }
        Ok(Self {
            start_tick,
            bpm_milli,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TempoMap {
    sample_rate_hz: u32,
    ppq: u32,
    points: BTreeMap<u64, u32>,
}

impl TempoMap {
    pub fn constant(
        sample_rate_hz: u32,
        ppq: u32,
        bpm_milli: u32,
    ) -> Result<Self, MemoryLocationError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&sample_rate_hz) {
            return Err(MemoryLocationError::InvalidSampleRate {
                sample_rate_hz,
                min: MIN_SAMPLE_RATE_HZ,
                max: MAX_SAMPLE_RATE_HZ,
            });
        }
        if !(MIN_PPQ..=MAX_PPQ).contains(&ppq) {
            return Err(MemoryLocationError::InvalidPpq {
                ppq,
                min: MIN_PPQ,
                max: MAX_PPQ,
            });
        }
        let initial = TempoPoint::new(0, bpm_milli)?;
        let mut points = BTreeMap::new();
        points.insert(initial.start_tick, initial.bpm_milli);
        Ok(Self {
            sample_rate_hz,
            ppq,
            points,
        })
    }

    pub fn sample_rate_hz(&self) -> u32 {
        self.sample_rate_hz
    }

    pub fn ppq(&self) -> u32 {
        self.ppq
    }

    pub fn set_tempo_point(&mut self, point: TempoPoint) {
        self.points.insert(point.start_tick, point.bpm_milli);
    }

    pub fn remove_tempo_point(&mut self, start_tick: u64) -> Result<bool, MemoryLocationError> {
        if start_tick == 0 {
            return Err(MemoryLocationError::CannotRemoveInitialTempo);
        }
        Ok(self.points.remove(&start_tick).is_some())
    }

    pub fn bpm_milli_at_tick(&self, tick: u64) -> u32 {
        match self.points.range(..=tick).next_back() {
            Some((_, bpm)) => *bpm,
            None => 120_000,
        }
    }

    pub fn ticks_to_samples(&self, target_tick: u64) -> u64 {
        let mut total_samples: f64 = 0.0;
        let mut prev_tick: u64 = 0;
        let mut prev_bpm_milli: u32 = self.bpm_milli_at_tick(0);

        for (&seg_tick, &seg_bpm_milli) in &self.points {
            if seg_tick == 0 {
                prev_bpm_milli = seg_bpm_milli;
                continue;
            }
            if seg_tick >= target_tick {
                break;
            }
            let delta_ticks = seg_tick.saturating_sub(prev_tick);
            total_samples +=
                ticks_delta_to_samples(delta_ticks, prev_bpm_milli, self.sample_rate_hz, self.ppq);
            prev_tick = seg_tick;
            prev_bpm_milli = seg_bpm_milli;
        }

        if target_tick > prev_tick {
            let delta_ticks = target_tick.saturating_sub(prev_tick);
            total_samples +=
                ticks_delta_to_samples(delta_ticks, prev_bpm_milli, self.sample_rate_hz, self.ppq);
        }

        round_non_negative(total_samples)
    }

    pub fn samples_to_ticks(&self, target_sample: u64) -> u64 {
        let target_f = target_sample as f64;
        let mut acc_samples: f64 = 0.0;
        let mut prev_tick: u64 = 0;
        let mut prev_bpm_milli: u32 = self.bpm_milli_at_tick(0);

        for (&seg_tick, &seg_bpm_milli) in &self.points {
            if seg_tick == 0 {
                prev_bpm_milli = seg_bpm_milli;
                continue;
            }
            let delta_ticks = seg_tick.saturating_sub(prev_tick);
            let seg_samples =
                ticks_delta_to_samples(delta_ticks, prev_bpm_milli, self.sample_rate_hz, self.ppq);
            if acc_samples + seg_samples >= target_f {
                let rem_samples = (target_f - acc_samples).max(0.0);
                let rem_ticks = samples_delta_to_ticks(
                    rem_samples,
                    prev_bpm_milli,
                    self.sample_rate_hz,
                    self.ppq,
                );
                return prev_tick.saturating_add(round_non_negative(rem_ticks));
            }
            acc_samples += seg_samples;
            prev_tick = seg_tick;
            prev_bpm_milli = seg_bpm_milli;
        }

        let rem_samples = (target_f - acc_samples).max(0.0);
        let rem_ticks =
            samples_delta_to_ticks(rem_samples, prev_bpm_milli, self.sample_rate_hz, self.ppq);
        prev_tick.saturating_add(round_non_negative(rem_ticks))
    }

    pub fn tempo_points(&self) -> Vec<TempoPoint> {
        self.points
            .iter()
            .map(|(&start_tick, &bpm_milli)| TempoPoint {
                start_tick,
                bpm_milli,
            })
            .collect()
    }
}

fn ticks_delta_to_samples(delta_ticks: u64, bpm_milli: u32, sample_rate_hz: u32, ppq: u32) -> f64 {
    let numerator = (delta_ticks as f64) * 60_000.0 * (sample_rate_hz as f64);
    let denominator = (bpm_milli as f64) * (ppq as f64);
    if denominator <= 0.0 {
        return 0.0;
    }
    numerator / denominator
}

fn samples_delta_to_ticks(
    delta_samples: f64,
    bpm_milli: u32,
    sample_rate_hz: u32,
    ppq: u32,
) -> f64 {
    let numerator = delta_samples * (bpm_milli as f64) * (ppq as f64);
    let denominator = 60_000.0 * (sample_rate_hz as f64);
    if denominator <= 0.0 {
        return 0.0;
    }
    numerator / denominator
}

fn round_non_negative(value: f64) -> u64 {
    if !value.is_finite() || value <= 0.0 {
        return 0;
    }
    if value >= u64::MAX as f64 {
        return u64::MAX;
    }
    value.round() as u64
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerForm {
    Point,
    Range {
        length_samples: u64,
        length_ticks: u64,
    },
}

impl MarkerForm {
    pub fn range_from_samples(
        start_samples: u64,
        length_samples: u64,
        tempo_map: &TempoMap,
    ) -> Result<Self, MemoryLocationError> {
        if length_samples == 0 {
            return Err(MemoryLocationError::ZeroLengthRange);
        }
        let start_tick = tempo_map.samples_to_ticks(start_samples);
        let end_samples = start_samples.saturating_add(length_samples);
        let end_tick = tempo_map.samples_to_ticks(end_samples);
        let length_ticks = end_tick.saturating_sub(start_tick).max(1);
        Ok(Self::Range {
            length_samples,
            length_ticks,
        })
    }

    pub fn range_from_ticks(
        start_tick: u64,
        length_ticks: u64,
        tempo_map: &TempoMap,
    ) -> Result<Self, MemoryLocationError> {
        if length_ticks == 0 {
            return Err(MemoryLocationError::ZeroLengthRange);
        }
        let start_samples = tempo_map.ticks_to_samples(start_tick);
        let end_tick = start_tick.saturating_add(length_ticks);
        let end_samples = tempo_map.ticks_to_samples(end_tick);
        let length_samples = end_samples.saturating_sub(start_samples).max(1);
        Ok(Self::Range {
            length_samples,
            length_ticks,
        })
    }

    pub fn is_range(self) -> bool {
        matches!(self, Self::Range { .. })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ViewportZoomState {
    pub scroll_start_samples: u64,
    pub visible_duration_samples: u64,
    pub pixels_per_second_milli: u32,
    pub vertical_scroll_px: u32,
}

impl ViewportZoomState {
    pub fn validate(&self) -> Result<(), MemoryLocationError> {
        if self.visible_duration_samples == 0 {
            return Err(MemoryLocationError::InvalidViewportDuration);
        }
        if self.pixels_per_second_milli == 0 {
            return Err(MemoryLocationError::InvalidZoomScale);
        }
        Ok(())
    }

    pub fn visible_end_samples(&self) -> u64 {
        self.scroll_start_samples
            .saturating_add(self.visible_duration_samples)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrackVisibilityBinding {
    pub visible_track_ids: BTreeSet<u32>,
    pub collapsed_track_ids: BTreeSet<u32>,
    pub lane_height_px: u16,
}

impl TrackVisibilityBinding {
    pub fn validate(&self) -> Result<(), MemoryLocationError> {
        if self.lane_height_px == 0 {
            return Err(MemoryLocationError::InvalidLaneHeight);
        }
        for id in &self.collapsed_track_ids {
            if !self.visible_track_ids.contains(id) {
                return Err(MemoryLocationError::CollapsedTrackNotVisible { track_id: *id });
            }
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecallMask {
    pub recall_position: bool,
    pub recall_range_selection: bool,
    pub recall_zoom: bool,
    pub recall_track_visibility: bool,
}

impl RecallMask {
    pub fn all() -> Self {
        Self {
            recall_position: true,
            recall_range_selection: true,
            recall_zoom: true,
            recall_track_visibility: true,
        }
    }

    pub fn position_only() -> Self {
        Self {
            recall_position: true,
            recall_range_selection: false,
            recall_zoom: false,
            recall_track_visibility: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecallOutcome {
    pub slot: MemoryLocationSlot,
    pub playhead_samples: Option<u64>,
    pub range_selection_samples: Option<(u64, u64)>,
    pub viewport_zoom: Option<ViewportZoomState>,
    pub track_visibility: Option<TrackVisibilityBinding>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemoryLocation {
    pub slot: MemoryLocationSlot,
    pub name: String,
    pub anchor: TimebaseAnchor,
    pub position_samples: u64,
    pub position_ticks: u64,
    pub form: MarkerForm,
    pub viewport_zoom: Option<ViewportZoomState>,
    pub track_visibility: Option<TrackVisibilityBinding>,
}

impl MemoryLocation {
    pub fn new(
        slot: MemoryLocationSlot,
        name: String,
        anchor: TimebaseAnchor,
        position_samples: u64,
        position_ticks: u64,
        form: MarkerForm,
        viewport_zoom: Option<ViewportZoomState>,
        track_visibility: Option<TrackVisibilityBinding>,
    ) -> Result<Self, MemoryLocationError> {
        let trimmed = name.trim();
        if trimmed.is_empty() {
            return Err(MemoryLocationError::EmptyName);
        }
        if trimmed.chars().count() > MAX_NAME_LEN {
            return Err(MemoryLocationError::NameTooLong {
                actual: trimmed.chars().count(),
                max: MAX_NAME_LEN,
            });
        }
        if let MarkerForm::Range {
            length_samples,
            length_ticks,
        } = form
        {
            if length_samples == 0 || length_ticks == 0 {
                return Err(MemoryLocationError::ZeroLengthRange);
            }
        }
        if let Some(ref zoom) = viewport_zoom {
            zoom.validate()?;
        }
        if let Some(ref binding) = track_visibility {
            binding.validate()?;
        }
        Ok(Self {
            slot,
            name: trimmed.to_string(),
            anchor,
            position_samples,
            position_ticks,
            form,
            viewport_zoom,
            track_visibility,
        })
    }

    pub fn end_samples(&self) -> u64 {
        match self.form {
            MarkerForm::Point => self.position_samples,
            MarkerForm::Range { length_samples, .. } => {
                self.position_samples.saturating_add(length_samples)
            }
        }
    }

    pub fn end_ticks(&self) -> u64 {
        match self.form {
            MarkerForm::Point => self.position_ticks,
            MarkerForm::Range { length_ticks, .. } => {
                self.position_ticks.saturating_add(length_ticks)
            }
        }
    }

    pub fn switch_anchor(&mut self, target_anchor: TimebaseAnchor, tempo_map: &TempoMap) {
        if self.anchor == target_anchor {
            return;
        }
        match target_anchor {
            TimebaseAnchor::MusicalTicks => {
                self.position_ticks = tempo_map.samples_to_ticks(self.position_samples);
                if let MarkerForm::Range { length_samples, .. } = self.form {
                    let end_samples = self.position_samples.saturating_add(length_samples);
                    let end_ticks = tempo_map.samples_to_ticks(end_samples);
                    let new_len_ticks = end_ticks.saturating_sub(self.position_ticks).max(1);
                    self.form = MarkerForm::Range {
                        length_samples,
                        length_ticks: new_len_ticks,
                    };
                }
            }
            TimebaseAnchor::AbsoluteSamples => {
                self.position_samples = tempo_map.ticks_to_samples(self.position_ticks);
                if let MarkerForm::Range { length_ticks, .. } = self.form {
                    let end_ticks = self.position_ticks.saturating_add(length_ticks);
                    let end_samples = tempo_map.ticks_to_samples(end_ticks);
                    let new_len_samples = end_samples.saturating_sub(self.position_samples).max(1);
                    self.form = MarkerForm::Range {
                        length_samples: new_len_samples,
                        length_ticks,
                    };
                }
            }
        }
        self.anchor = target_anchor;
    }

    pub fn reconcile_with_tempo(&mut self, tempo_map: &TempoMap) {
        match self.anchor {
            TimebaseAnchor::MusicalTicks => {
                self.position_samples = tempo_map.ticks_to_samples(self.position_ticks);
                if let MarkerForm::Range { length_ticks, .. } = self.form {
                    let end_ticks = self.position_ticks.saturating_add(length_ticks);
                    let end_samples = tempo_map.ticks_to_samples(end_ticks);
                    let new_len_samples = end_samples.saturating_sub(self.position_samples).max(1);
                    self.form = MarkerForm::Range {
                        length_samples: new_len_samples,
                        length_ticks,
                    };
                }
            }
            TimebaseAnchor::AbsoluteSamples => {
                self.position_ticks = tempo_map.samples_to_ticks(self.position_samples);
                if let MarkerForm::Range { length_samples, .. } = self.form {
                    let end_samples = self.position_samples.saturating_add(length_samples);
                    let end_ticks = tempo_map.samples_to_ticks(end_samples);
                    let new_len_ticks = end_ticks.saturating_sub(self.position_ticks).max(1);
                    self.form = MarkerForm::Range {
                        length_samples,
                        length_ticks: new_len_ticks,
                    };
                }
            }
        }
    }

    pub fn build_recall(&self, mask: RecallMask) -> RecallOutcome {
        let playhead_samples = if mask.recall_position {
            Some(self.position_samples)
        } else {
            None
        };
        let range_selection_samples = if mask.recall_range_selection {
            match self.form {
                MarkerForm::Point => None,
                MarkerForm::Range { length_samples, .. } => Some((
                    self.position_samples,
                    self.position_samples.saturating_add(length_samples),
                )),
            }
        } else {
            None
        };
        let viewport_zoom = if mask.recall_zoom {
            self.viewport_zoom.clone()
        } else {
            None
        };
        let track_visibility = if mask.recall_track_visibility {
            self.track_visibility.clone()
        } else {
            None
        };
        RecallOutcome {
            slot: self.slot,
            playhead_samples,
            range_selection_samples,
            viewport_zoom,
            track_visibility,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RenumberConflictPolicy {
    Reject,
    Swap,
    Overwrite,
    ShiftUp,
    AssignNextFree,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RenumberResult {
    pub from_slot: MemoryLocationSlot,
    pub resolved_to_slot: MemoryLocationSlot,
    pub policy: RenumberConflictPolicy,
    pub shifted_slots: Vec<(MemoryLocationSlot, MemoryLocationSlot)>,
    pub swapped_with: Option<MemoryLocationSlot>,
    pub overwritten_slot: Option<MemoryLocationSlot>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MemoryLocationError {
    InvalidSlotNumber {
        value: u16,
        min: u16,
        max: u16,
    },
    SlotAlreadyOccupied {
        slot: u16,
    },
    SlotNotFound {
        slot: u16,
    },
    NoAvailableSlot,
    EmptyName,
    NameTooLong {
        actual: usize,
        max: usize,
    },
    ZeroLengthRange,
    InvalidViewportDuration,
    InvalidZoomScale,
    InvalidLaneHeight,
    CollapsedTrackNotVisible {
        track_id: u32,
    },
    InvalidTempoBpm {
        bpm_milli: u32,
        min: u32,
        max: u32,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
        min: u32,
        max: u32,
    },
    InvalidPpq {
        ppq: u32,
        min: u32,
        max: u32,
    },
    CannotRemoveInitialTempo,
    RenumberConflict {
        from: u16,
        to: u16,
    },
    ShiftOverflow {
        target: u16,
    },
}

impl fmt::Display for MemoryLocationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSlotNumber { value, min, max } => {
                write!(f, "记忆位置编号 {} 超出允许范围 {}–{}", value, min, max)
            }
            Self::SlotAlreadyOccupied { slot } => {
                write!(f, "记忆位置编号 {} 已被占用", slot)
            }
            Self::SlotNotFound { slot } => {
                write!(f, "未找到记忆位置编号 {}", slot)
            }
            Self::NoAvailableSlot => {
                write!(f, "记忆位置编号 1–999 已全部占满，无可用槽位")
            }
            Self::EmptyName => write!(f, "记忆位置名称不能为空"),
            Self::NameTooLong { actual, max } => {
                write!(f, "记忆位置名称长度 {} 超过上限 {}", actual, max)
            }
            Self::ZeroLengthRange => write!(f, "区间标记长度必须大于 0"),
            Self::InvalidViewportDuration => write!(f, "视口可见时长必须大于 0"),
            Self::InvalidZoomScale => write!(f, "视口水平缩放比例必须大于 0"),
            Self::InvalidLaneHeight => write!(f, "轨道高度必须大于 0"),
            Self::CollapsedTrackNotVisible { track_id } => {
                write!(f, "折叠轨道 {} 不在可见轨道集合中", track_id)
            }
            Self::InvalidTempoBpm {
                bpm_milli,
                min,
                max,
            } => {
                write!(
                    f,
                    "速度值 {} milli-BPM 超出允许范围 {}–{}",
                    bpm_milli, min, max
                )
            }
            Self::InvalidSampleRate {
                sample_rate_hz,
                min,
                max,
            } => {
                write!(
                    f,
                    "采样率 {} Hz 超出允许范围 {}–{}",
                    sample_rate_hz, min, max
                )
            }
            Self::InvalidPpq { ppq, min, max } => {
                write!(f, "PPQ 值 {} 超出允许范围 {}–{}", ppq, min, max)
            }
            Self::CannotRemoveInitialTempo => write!(f, "不能删除 0 tick 处的初始速度点"),
            Self::RenumberConflict { from, to } => {
                write!(f, "将编号 {} 重编号为 {} 发生冲突", from, to)
            }
            Self::ShiftOverflow { target } => {
                write!(f, "从编号 {} 开始顺延重编号将超出 999 上限", target)
            }
        }
    }
}

impl std::error::Error for MemoryLocationError {}

#[derive(Debug, Clone, Default)]
pub struct MemoryLocationRegistry {
    locations: BTreeMap<MemoryLocationSlot, MemoryLocation>,
}

impl MemoryLocationRegistry {
    pub fn new() -> Self {
        Self {
            locations: BTreeMap::new(),
        }
    }

    pub fn len(&self) -> usize {
        self.locations.len()
    }

    pub fn is_empty(&self) -> bool {
        self.locations.is_empty()
    }

    pub fn get(&self, slot: MemoryLocationSlot) -> Option<&MemoryLocation> {
        self.locations.get(&slot)
    }

    pub fn next_free_slot(
        &self,
        start_from: u16,
    ) -> Result<MemoryLocationSlot, MemoryLocationError> {
        let begin = start_from.max(MIN_SLOT_NUMBER);
        if begin > MAX_SLOT_NUMBER {
            return Err(MemoryLocationError::NoAvailableSlot);
        }
        for num in begin..=MAX_SLOT_NUMBER {
            let slot = MemoryLocationSlot(num);
            if !self.locations.contains_key(&slot) {
                return Ok(slot);
            }
        }
        for num in MIN_SLOT_NUMBER..begin {
            let slot = MemoryLocationSlot(num);
            if !self.locations.contains_key(&slot) {
                return Ok(slot);
            }
        }
        Err(MemoryLocationError::NoAvailableSlot)
    }

    pub fn insert(&mut self, location: MemoryLocation) -> Result<(), MemoryLocationError> {
        if self.locations.contains_key(&location.slot) {
            return Err(MemoryLocationError::SlotAlreadyOccupied {
                slot: location.slot.number(),
            });
        }
        self.locations.insert(location.slot, location);
        Ok(())
    }

    pub fn remove(
        &mut self,
        slot: MemoryLocationSlot,
    ) -> Result<MemoryLocation, MemoryLocationError> {
        self.locations
            .remove(&slot)
            .ok_or(MemoryLocationError::SlotNotFound {
                slot: slot.number(),
            })
    }

    pub fn recall(
        &self,
        slot: MemoryLocationSlot,
        mask: RecallMask,
    ) -> Result<RecallOutcome, MemoryLocationError> {
        let loc = self
            .locations
            .get(&slot)
            .ok_or(MemoryLocationError::SlotNotFound {
                slot: slot.number(),
            })?;
        Ok(loc.build_recall(mask))
    }

    pub fn switch_anchor(
        &mut self,
        slot: MemoryLocationSlot,
        target_anchor: TimebaseAnchor,
        tempo_map: &TempoMap,
    ) -> Result<(), MemoryLocationError> {
        let loc = self
            .locations
            .get_mut(&slot)
            .ok_or(MemoryLocationError::SlotNotFound {
                slot: slot.number(),
            })?;
        loc.switch_anchor(target_anchor, tempo_map);
        Ok(())
    }

    pub fn reconcile_all_with_tempo(&mut self, tempo_map: &TempoMap) {
        for loc in self.locations.values_mut() {
            loc.reconcile_with_tempo(tempo_map);
        }
    }

    pub fn renumber(
        &mut self,
        from: MemoryLocationSlot,
        to: MemoryLocationSlot,
        policy: RenumberConflictPolicy,
    ) -> Result<RenumberResult, MemoryLocationError> {
        if !self.locations.contains_key(&from) {
            return Err(MemoryLocationError::SlotNotFound {
                slot: from.number(),
            });
        }
        if from == to {
            return Ok(RenumberResult {
                from_slot: from,
                resolved_to_slot: to,
                policy,
                shifted_slots: Vec::new(),
                swapped_with: None,
                overwritten_slot: None,
            });
        }
        if !self.locations.contains_key(&to) {
            if let Some(mut item) = self.locations.remove(&from) {
                item.slot = to;
                self.locations.insert(to, item);
            }
            return Ok(RenumberResult {
                from_slot: from,
                resolved_to_slot: to,
                policy,
                shifted_slots: Vec::new(),
                swapped_with: None,
                overwritten_slot: None,
            });
        }

        match policy {
            RenumberConflictPolicy::Reject => Err(MemoryLocationError::RenumberConflict {
                from: from.number(),
                to: to.number(),
            }),
            RenumberConflictPolicy::Swap => {
                let mut src = match self.locations.remove(&from) {
                    Some(item) => item,
                    None => {
                        return Err(MemoryLocationError::SlotNotFound {
                            slot: from.number(),
                        });
                    }
                };
                let mut dst = match self.locations.remove(&to) {
                    Some(item) => item,
                    None => {
                        return Err(MemoryLocationError::SlotNotFound { slot: to.number() });
                    }
                };
                src.slot = to;
                dst.slot = from;
                self.locations.insert(to, src);
                self.locations.insert(from, dst);
                Ok(RenumberResult {
                    from_slot: from,
                    resolved_to_slot: to,
                    policy,
                    shifted_slots: Vec::new(),
                    swapped_with: Some(to),
                    overwritten_slot: None,
                })
            }
            RenumberConflictPolicy::Overwrite => {
                let mut src = match self.locations.remove(&from) {
                    Some(item) => item,
                    None => {
                        return Err(MemoryLocationError::SlotNotFound {
                            slot: from.number(),
                        });
                    }
                };
                let _ = self.locations.remove(&to);
                src.slot = to;
                self.locations.insert(to, src);
                Ok(RenumberResult {
                    from_slot: from,
                    resolved_to_slot: to,
                    policy,
                    shifted_slots: Vec::new(),
                    swapped_with: None,
                    overwritten_slot: Some(to),
                })
            }
            RenumberConflictPolicy::ShiftUp => {
                let mut chain: Vec<u16> = Vec::new();
                let mut cursor = to.number();
                loop {
                    if cursor > MAX_SLOT_NUMBER {
                        return Err(MemoryLocationError::ShiftOverflow {
                            target: to.number(),
                        });
                    }
                    let slot = MemoryLocationSlot(cursor);
                    if self.locations.contains_key(&slot) && slot != from {
                        chain.push(cursor);
                        cursor += 1;
                    } else {
                        break;
                    }
                }
                let mut src = match self.locations.remove(&from) {
                    Some(item) => item,
                    None => {
                        return Err(MemoryLocationError::SlotNotFound {
                            slot: from.number(),
                        });
                    }
                };
                let mut shifted_slots = Vec::with_capacity(chain.len());
                for old_num in chain.into_iter().rev() {
                    let old_slot = MemoryLocationSlot(old_num);
                    let new_slot = MemoryLocationSlot(old_num + 1);
                    if let Some(mut item) = self.locations.remove(&old_slot) {
                        item.slot = new_slot;
                        self.locations.insert(new_slot, item);
                        shifted_slots.push((old_slot, new_slot));
                    }
                }
                shifted_slots.reverse();
                src.slot = to;
                self.locations.insert(to, src);
                Ok(RenumberResult {
                    from_slot: from,
                    resolved_to_slot: to,
                    policy,
                    shifted_slots,
                    swapped_with: None,
                    overwritten_slot: None,
                })
            }
            RenumberConflictPolicy::AssignNextFree => {
                let next_free = self.next_free_slot(to.number().saturating_add(1))?;
                let mut src = match self.locations.remove(&from) {
                    Some(item) => item,
                    None => {
                        return Err(MemoryLocationError::SlotNotFound {
                            slot: from.number(),
                        });
                    }
                };
                src.slot = next_free;
                self.locations.insert(next_free, src);
                Ok(RenumberResult {
                    from_slot: from,
                    resolved_to_slot: next_free,
                    policy,
                    shifted_slots: Vec::new(),
                    swapped_with: None,
                    overwritten_slot: None,
                })
            }
        }
    }

    pub fn ordered_slots(&self) -> Vec<MemoryLocationSlot> {
        self.locations.keys().copied().collect()
    }
}

#[cfg(test)]
mod tests;
