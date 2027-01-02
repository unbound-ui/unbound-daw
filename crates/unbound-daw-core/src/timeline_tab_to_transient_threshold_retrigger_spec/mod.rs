use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_SENSITIVITY: f64 = 0.65;
const DEFAULT_THRESHOLD_FLOOR_DB: f64 = -48.0;
const MIN_THRESHOLD_FLOOR_DB: f64 = -120.0;
const DEFAULT_RETRIGGER_MS: f64 = 25.0;
const MIN_RETRIGGER_MS: f64 = 1.0;
const MAX_RETRIGGER_MS: f64 = 2000.0;
const DEFAULT_HYSTERESIS_RATIO: f64 = 0.6;
const MIN_SAMPLE_RATE_HZ: u32 = 8000;
const MAX_SAMPLE_RATE_HZ: u32 = 384000;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48000;
const MAX_CANDIDATES_PER_BUILD: usize = 65536;
const DEFAULT_HISTORY_DEPTH: usize = 128;
const MS_PER_SECOND: f64 = 1000.0;
const DB_TO_LINEAR_SCALE: f64 = 20.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TrackKey(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClipKey(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TransientMarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TransientDirection {
    #[default]
    Forward,
    Backward,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BoundaryWrapPolicy {
    #[default]
    Clamp,
    Wrap,
    Stop,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RetriggerArbitration {
    KeepFirst,
    #[default]
    KeepStrongest,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientThresholdSpec {
    pub sensitivity: f64,
    pub threshold_floor_db: f64,
    pub min_retrigger_ms: f64,
    pub hysteresis_ratio: f64,
    pub sample_rate_hz: u32,
    pub arbitration: RetriggerArbitration,
    pub wrap_policy: BoundaryWrapPolicy,
}

impl Default for TransientThresholdSpec {
    fn default() -> Self {
        Self {
            sensitivity: DEFAULT_SENSITIVITY,
            threshold_floor_db: DEFAULT_THRESHOLD_FLOOR_DB,
            min_retrigger_ms: DEFAULT_RETRIGGER_MS,
            hysteresis_ratio: DEFAULT_HYSTERESIS_RATIO,
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            arbitration: RetriggerArbitration::KeepStrongest,
            wrap_policy: BoundaryWrapPolicy::Clamp,
        }
    }
}

impl TransientThresholdSpec {
    pub fn validate(&self) -> Result<(), TransientNavError> {
        if !(MIN_SAMPLE_RATE_HZ..=MAX_SAMPLE_RATE_HZ).contains(&self.sample_rate_hz) {
            return Err(TransientNavError::InvalidSampleRate(self.sample_rate_hz));
        }
        if !self.sensitivity.is_finite() || !(0.0..=1.0).contains(&self.sensitivity) {
            return Err(TransientNavError::InvalidSensitivity);
        }
        if !self.threshold_floor_db.is_finite()
            || !(MIN_THRESHOLD_FLOOR_DB..=0.0).contains(&self.threshold_floor_db)
        {
            return Err(TransientNavError::InvalidThresholdDb);
        }
        if !self.min_retrigger_ms.is_finite()
            || !(MIN_RETRIGGER_MS..=MAX_RETRIGGER_MS).contains(&self.min_retrigger_ms)
        {
            return Err(TransientNavError::InvalidRetriggerInterval);
        }
        if !self.hysteresis_ratio.is_finite() || !(0.0..=1.0).contains(&self.hysteresis_ratio) {
            return Err(TransientNavError::InvalidHysteresisRatio);
        }
        Ok(())
    }

    pub fn effective_threshold(&self) -> f64 {
        let floor_linear = 10.0_f64.powf(self.threshold_floor_db / DB_TO_LINEAR_SCALE);
        let sensitivity_threshold = 1.0 - self.sensitivity;
        if sensitivity_threshold > floor_linear {
            sensitivity_threshold
        } else {
            floor_linear
        }
    }

    pub fn release_threshold(&self) -> f64 {
        self.effective_threshold() * self.hysteresis_ratio
    }

    pub fn min_retrigger_frames(&self) -> u64 {
        let frames = (self.min_retrigger_ms * f64::from(self.sample_rate_hz)) / MS_PER_SECOND;
        let rounded = frames.round();
        if rounded <= 1.0 { 1 } else { rounded as u64 }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientCandidate {
    pub marker_id: TransientMarkerId,
    pub clip_key: ClipKey,
    pub frame: u64,
    pub strength: f64,
    pub peak_db: f64,
    pub trough_level_before: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IndexedTransient {
    pub index: usize,
    pub marker_id: TransientMarkerId,
    pub clip_key: ClipKey,
    pub frame: u64,
    pub strength: f64,
    pub peak_db: f64,
    pub suppressed_count: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FilterAuditStats {
    pub input_count: usize,
    pub accepted_count: usize,
    pub rejected_floor_db_count: usize,
    pub rejected_threshold_count: usize,
    pub rejected_hysteresis_count: usize,
    pub rejected_retrigger_count: usize,
    pub replaced_by_stronger_count: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TransientNavError {
    InvalidSampleRate(u32),
    InvalidSensitivity,
    InvalidThresholdDb,
    InvalidRetriggerInterval,
    InvalidHysteresisRatio,
    InvalidStrengthValue,
    InvalidPeakDbValue,
    InvalidTroughLevel,
    CandidateLimitExceeded { count: usize, limit: usize },
    TrackNotIndexed(u64),
    EmptyNavigationIndex,
    HistoryStackEmpty,
    InvalidHistoryDepth,
}

impl fmt::Display for TransientNavError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate(rate) => {
                write!(
                    f,
                    "采样率 {rate} Hz 超出有效范围（{MIN_SAMPLE_RATE_HZ} 至 {MAX_SAMPLE_RATE_HZ} Hz）"
                )
            }
            Self::InvalidSensitivity => {
                write!(f, "瞬态灵敏度必须为 0.0 到 1.0 之间的有限数值")
            }
            Self::InvalidThresholdDb => {
                write!(
                    f,
                    "触发底噪阈值分贝值必须为 {MIN_THRESHOLD_FLOOR_DB} 至 0.0 dBFS 之间的有限数值"
                )
            }
            Self::InvalidRetriggerInterval => {
                write!(
                    f,
                    "最小重触发间隔必须为 {MIN_RETRIGGER_MS} 至 {MAX_RETRIGGER_MS} 毫秒之间的有限数值"
                )
            }
            Self::InvalidHysteresisRatio => {
                write!(f, "迟滞回落比例必须为 0.0 到 1.0 之间的有限数值")
            }
            Self::InvalidStrengthValue => {
                write!(f, "候选瞬态强度必须为 0.0 到 1.0 之间的有限数值")
            }
            Self::InvalidPeakDbValue => {
                write!(f, "候选瞬态峰值分贝值必须为不大于 0.0 dBFS 的有限数值")
            }
            Self::InvalidTroughLevel => {
                write!(f, "候选瞬态前导谷值电平必须为 0.0 到 1.0 之间的有限数值")
            }
            Self::CandidateLimitExceeded { count, limit } => {
                write!(f, "候选瞬态数量 {count} 超出单次索引上限 {limit}")
            }
            Self::TrackNotIndexed(id) => {
                write!(f, "轨道编号 {id} 尚未建立瞬态跳转索引")
            }
            Self::EmptyNavigationIndex => {
                write!(f, "当前轨道不存在符合灵敏度与最小间隔条件的瞬态点")
            }
            Self::HistoryStackEmpty => {
                write!(f, "反向回跳历史栈为空，无法执行回跳操作")
            }
            Self::InvalidHistoryDepth => {
                write!(f, "反向回跳历史栈深度上限必须大于零")
            }
        }
    }
}

impl std::error::Error for TransientNavError {}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientNavIndex {
    track_key: TrackKey,
    spec: TransientThresholdSpec,
    markers: Vec<IndexedTransient>,
    frame_to_idx: BTreeMap<u64, usize>,
    clip_marker_indices: BTreeMap<ClipKey, BTreeSet<usize>>,
    audit: FilterAuditStats,
}

impl TransientNavIndex {
    pub fn build(
        track_key: TrackKey,
        spec: TransientThresholdSpec,
        mut candidates: Vec<TransientCandidate>,
    ) -> Result<Self, TransientNavError> {
        spec.validate()?;
        if candidates.len() > MAX_CANDIDATES_PER_BUILD {
            return Err(TransientNavError::CandidateLimitExceeded {
                count: candidates.len(),
                limit: MAX_CANDIDATES_PER_BUILD,
            });
        }
        for candidate in &candidates {
            if !candidate.strength.is_finite() || !(0.0..=1.0).contains(&candidate.strength) {
                return Err(TransientNavError::InvalidStrengthValue);
            }
            if !candidate.peak_db.is_finite() || candidate.peak_db > 0.0 {
                return Err(TransientNavError::InvalidPeakDbValue);
            }
            if !candidate.trough_level_before.is_finite()
                || !(0.0..=1.0).contains(&candidate.trough_level_before)
            {
                return Err(TransientNavError::InvalidTroughLevel);
            }
        }

        candidates.sort_by(|a, b| a.frame.cmp(&b.frame).then(a.marker_id.cmp(&b.marker_id)));

        let threshold = spec.effective_threshold();
        let release_threshold = spec.release_threshold();
        let min_gap_frames = spec.min_retrigger_frames();

        let mut audit = FilterAuditStats {
            input_count: candidates.len(),
            ..FilterAuditStats::default()
        };

        let mut accepted: Vec<IndexedTransient> = Vec::new();
        for candidate in candidates {
            if candidate.peak_db < spec.threshold_floor_db {
                audit.rejected_floor_db_count += 1;
                continue;
            }
            if candidate.strength < threshold {
                audit.rejected_threshold_count += 1;
                continue;
            }
            if !accepted.is_empty() && candidate.trough_level_before > release_threshold {
                audit.rejected_hysteresis_count += 1;
                if let Some(last) = accepted.last_mut() {
                    last.suppressed_count += 1;
                }
                continue;
            }
            if let Some(last) = accepted.last_mut() {
                let delta = candidate.frame.saturating_sub(last.frame);
                if delta < min_gap_frames {
                    match spec.arbitration {
                        RetriggerArbitration::KeepFirst => {
                            audit.rejected_retrigger_count += 1;
                            last.suppressed_count += 1;
                        }
                        RetriggerArbitration::KeepStrongest => {
                            if candidate.strength > last.strength {
                                last.marker_id = candidate.marker_id;
                                last.clip_key = candidate.clip_key;
                                last.frame = candidate.frame;
                                last.strength = candidate.strength;
                                last.peak_db = candidate.peak_db;
                                last.suppressed_count += 1;
                                audit.replaced_by_stronger_count += 1;
                            } else {
                                audit.rejected_retrigger_count += 1;
                                last.suppressed_count += 1;
                            }
                        }
                    }
                    continue;
                }
            }
            accepted.push(IndexedTransient {
                index: accepted.len(),
                marker_id: candidate.marker_id,
                clip_key: candidate.clip_key,
                frame: candidate.frame,
                strength: candidate.strength,
                peak_db: candidate.peak_db,
                suppressed_count: 0,
            });
        }

        let mut frame_to_idx = BTreeMap::new();
        let mut clip_marker_indices: BTreeMap<ClipKey, BTreeSet<usize>> = BTreeMap::new();
        for (idx, marker) in accepted.iter_mut().enumerate() {
            marker.index = idx;
            frame_to_idx.insert(marker.frame, idx);
            clip_marker_indices
                .entry(marker.clip_key)
                .or_default()
                .insert(idx);
        }
        audit.accepted_count = accepted.len();

        Ok(Self {
            track_key,
            spec,
            markers: accepted,
            frame_to_idx,
            clip_marker_indices,
            audit,
        })
    }

    pub fn track_key(&self) -> TrackKey {
        self.track_key
    }

    pub fn spec(&self) -> &TransientThresholdSpec {
        &self.spec
    }

    pub fn audit(&self) -> FilterAuditStats {
        self.audit
    }

    pub fn markers(&self) -> &[IndexedTransient] {
        &self.markers
    }

    pub fn is_empty(&self) -> bool {
        self.markers.is_empty()
    }

    pub fn len(&self) -> usize {
        self.markers.len()
    }

    pub fn marker_at_frame(&self, frame: u64) -> Option<&IndexedTransient> {
        let idx = self.frame_to_idx.get(&frame)?;
        self.markers.get(*idx)
    }

    pub fn next_after(&self, cursor_frame: u64) -> Option<&IndexedTransient> {
        let (_, &idx) = self
            .frame_to_idx
            .range((cursor_frame.saturating_add(1))..)
            .next()?;
        if cursor_frame == u64::MAX {
            return None;
        }
        self.markers.get(idx)
    }

    pub fn prev_before(&self, cursor_frame: u64) -> Option<&IndexedTransient> {
        let (_, &idx) = self.frame_to_idx.range(..cursor_frame).next_back()?;
        self.markers.get(idx)
    }

    pub fn nearest_to(&self, cursor_frame: u64) -> Option<&IndexedTransient> {
        if self.markers.is_empty() {
            return None;
        }
        let prev = self
            .frame_to_idx
            .range(..=cursor_frame)
            .next_back()
            .map(|(_, &i)| i);
        let next = self
            .frame_to_idx
            .range(cursor_frame..)
            .next()
            .map(|(_, &i)| i);
        match (prev, next) {
            (Some(pi), Some(ni)) => {
                let p_marker = self.markers.get(pi)?;
                let n_marker = self.markers.get(ni)?;
                let p_dist = cursor_frame.saturating_sub(p_marker.frame);
                let n_dist = n_marker.frame.saturating_sub(cursor_frame);
                if p_dist <= n_dist {
                    Some(p_marker)
                } else {
                    Some(n_marker)
                }
            }
            (Some(pi), None) => self.markers.get(pi),
            (None, Some(ni)) => self.markers.get(ni),
            (None, None) => None,
        }
    }

    pub fn step(
        &self,
        cursor_frame: u64,
        direction: TransientDirection,
    ) -> Option<&IndexedTransient> {
        if self.markers.is_empty() {
            return None;
        }
        match direction {
            TransientDirection::Forward => {
                if let Some(next) = self.next_after(cursor_frame) {
                    return Some(next);
                }
                match self.spec.wrap_policy {
                    BoundaryWrapPolicy::Clamp => self.markers.last(),
                    BoundaryWrapPolicy::Wrap => self.markers.first(),
                    BoundaryWrapPolicy::Stop => None,
                }
            }
            TransientDirection::Backward => {
                if let Some(prev) = self.prev_before(cursor_frame) {
                    return Some(prev);
                }
                match self.spec.wrap_policy {
                    BoundaryWrapPolicy::Clamp => self.markers.first(),
                    BoundaryWrapPolicy::Wrap => self.markers.last(),
                    BoundaryWrapPolicy::Stop => None,
                }
            }
        }
    }

    pub fn markers_for_clip(&self, clip_key: ClipKey) -> Vec<&IndexedTransient> {
        match self.clip_marker_indices.get(&clip_key) {
            Some(indices) => indices
                .iter()
                .filter_map(|&idx| self.markers.get(idx))
                .collect(),
            None => Vec::new(),
        }
    }

    pub fn markers_in_range(&self, start_frame: u64, end_frame: u64) -> Vec<&IndexedTransient> {
        if start_frame > end_frame {
            return Vec::new();
        }
        self.frame_to_idx
            .range(start_frame..=end_frame)
            .filter_map(|(_, &idx)| self.markers.get(idx))
            .collect()
    }

    pub fn reverse_index_from(
        &self,
        anchor_frame: u64,
        max_steps: usize,
    ) -> Vec<&IndexedTransient> {
        if max_steps == 0 || self.markers.is_empty() {
            return Vec::new();
        }
        self.frame_to_idx
            .range(..anchor_frame)
            .rev()
            .take(max_steps)
            .filter_map(|(_, &idx)| self.markers.get(idx))
            .collect()
    }

    pub fn digest(&self) -> TrackNavDigest {
        let first_frame = self.markers.first().map(|m| m.frame);
        let last_frame = self.markers.last().map(|m| m.frame);
        let mut min_spacing_frames: Option<u64> = None;
        let mut max_spacing_frames: Option<u64> = None;
        for pair in self.markers.windows(2) {
            let delta = pair[1].frame.saturating_sub(pair[0].frame);
            min_spacing_frames = Some(match min_spacing_frames {
                Some(current) => current.min(delta),
                None => delta,
            });
            max_spacing_frames = Some(match max_spacing_frames {
                Some(current) => current.max(delta),
                None => delta,
            });
        }
        TrackNavDigest {
            track_key: self.track_key,
            accepted_count: self.markers.len(),
            first_frame,
            last_frame,
            min_spacing_frames,
            max_spacing_frames,
            audit: self.audit,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReverseJumpEntry {
    pub track_key: TrackKey,
    pub from_frame: u64,
    pub to_frame: u64,
    pub marker_id: TransientMarkerId,
    pub direction: TransientDirection,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TrackNavDigest {
    pub track_key: TrackKey,
    pub accepted_count: usize,
    pub first_frame: Option<u64>,
    pub last_frame: Option<u64>,
    pub min_spacing_frames: Option<u64>,
    pub max_spacing_frames: Option<u64>,
    pub audit: FilterAuditStats,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientNavSession {
    indices: BTreeMap<TrackKey, TransientNavIndex>,
    cursor_frame: u64,
    history: Vec<ReverseJumpEntry>,
    max_history_depth: usize,
}

impl Default for TransientNavSession {
    fn default() -> Self {
        Self {
            indices: BTreeMap::new(),
            cursor_frame: 0,
            history: Vec::new(),
            max_history_depth: DEFAULT_HISTORY_DEPTH,
        }
    }
}

impl TransientNavSession {
    pub fn with_history_depth(max_history_depth: usize) -> Result<Self, TransientNavError> {
        if max_history_depth == 0 {
            return Err(TransientNavError::InvalidHistoryDepth);
        }
        Ok(Self {
            indices: BTreeMap::new(),
            cursor_frame: 0,
            history: Vec::new(),
            max_history_depth,
        })
    }

    pub fn register_track(&mut self, index: TransientNavIndex) {
        self.indices.insert(index.track_key(), index);
    }

    pub fn remove_track(&mut self, track_key: TrackKey) -> Option<TransientNavIndex> {
        self.indices.remove(&track_key)
    }

    pub fn track_index(&self, track_key: TrackKey) -> Option<&TransientNavIndex> {
        self.indices.get(&track_key)
    }

    pub fn cursor_frame(&self) -> u64 {
        self.cursor_frame
    }

    pub fn set_cursor(&mut self, frame: u64) {
        self.cursor_frame = frame;
    }

    pub fn history(&self) -> &[ReverseJumpEntry] {
        &self.history
    }

    pub fn clear_history(&mut self) {
        self.history.clear();
    }

    pub fn tab_jump(
        &mut self,
        track_key: TrackKey,
        direction: TransientDirection,
    ) -> Result<u64, TransientNavError> {
        let index = self
            .indices
            .get(&track_key)
            .ok_or(TransientNavError::TrackNotIndexed(track_key.0))?;
        if index.is_empty() {
            return Err(TransientNavError::EmptyNavigationIndex);
        }
        let target = match index.step(self.cursor_frame, direction) {
            Some(marker) => marker,
            None => return Ok(self.cursor_frame),
        };
        let entry = ReverseJumpEntry {
            track_key,
            from_frame: self.cursor_frame,
            to_frame: target.frame,
            marker_id: target.marker_id,
            direction,
        };
        self.cursor_frame = target.frame;
        if entry.from_frame != entry.to_frame {
            if self.history.len() >= self.max_history_depth {
                self.history.remove(0);
            }
            self.history.push(entry);
        }
        Ok(self.cursor_frame)
    }

    pub fn jump_back(&mut self) -> Result<ReverseJumpEntry, TransientNavError> {
        let entry = self
            .history
            .pop()
            .ok_or(TransientNavError::HistoryStackEmpty)?;
        self.cursor_frame = entry.from_frame;
        Ok(entry)
    }

    pub fn rebuild_track_with_spec(
        &mut self,
        track_key: TrackKey,
        spec: TransientThresholdSpec,
        candidates: Vec<TransientCandidate>,
    ) -> Result<FilterAuditStats, TransientNavError> {
        let index = TransientNavIndex::build(track_key, spec, candidates)?;
        let audit = index.audit();
        self.indices.insert(track_key, index);
        Ok(audit)
    }

    pub fn snapshot_digest(
        &self,
        track_key: TrackKey,
    ) -> Result<TrackNavDigest, TransientNavError> {
        let index = self
            .indices
            .get(&track_key)
            .ok_or(TransientNavError::TrackNotIndexed(track_key.0))?;
        Ok(index.digest())
    }
}

#[cfg(test)]
mod tests;
