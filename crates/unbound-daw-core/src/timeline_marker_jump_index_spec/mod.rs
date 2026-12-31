use std::collections::BTreeMap;
use std::error::Error;
use std::fmt::{Display, Formatter, Result as FmtResult};
use std::ops::Bound;

#[cfg(test)]
mod tests;

pub const TIMELINE_MARKER_JUMP_INDEX_SCHEMA_V1: &str = "timeline_marker_jump_index_v1";
pub const MAX_MARKERS_PER_INDEX: usize = 8192;
pub const MAX_MARKER_NAME_CHARS: usize = 128;
pub const DEFAULT_PPQ: u64 = 960;
pub const FNV1A_64_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
pub const FNV1A_64_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MarkerPlaylistVersionId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct MarkerTrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum TimelineMarkerKind {
    Section,
    RehearsalMark,
    LoopAnchor,
}

impl TimelineMarkerKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Section => "段落",
            Self::RehearsalMark => "排练记号",
            Self::LoopAnchor => "循环锚点",
        }
    }

    pub fn code(self) -> u8 {
        match self {
            Self::Section => 1,
            Self::RehearsalMark => 2,
            Self::LoopAnchor => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarQuantizeMode {
    Floor,
    Ceil,
    Nearest,
}

impl BarQuantizeMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Floor => "向下对齐小节",
            Self::Ceil => "向上对齐小节",
            Self::Nearest => "就近对齐小节",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MarkerIssueKind {
    NameConflict,
    OutOfBounds,
    InvalidLoopSpan,
}

impl MarkerIssueKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::NameConflict => "命名冲突",
            Self::OutOfBounds => "位置越界",
            Self::InvalidLoopSpan => "循环区间无效",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MarkerIndexError {
    EmptyName,
    NameTooLong {
        max_chars: usize,
        actual_chars: usize,
    },
    DuplicateMarkerId(MarkerId),
    DuplicateMarkerName {
        normalized_name: String,
        existing_id: MarkerId,
    },
    PositionOutOfBounds {
        tick: u64,
        timeline_end_tick: u64,
    },
    InvalidTimelineLength,
    InvalidTimeGrid,
    InvalidTickRange {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidRangeLength,
    IndexCapacityExceeded {
        max_markers: usize,
    },
    MarkerNotFound(MarkerId),
    TickOverflow,
}

impl Display for MarkerIndexError {
    fn fmt(&self, f: &mut Formatter<'_>) -> FmtResult {
        match self {
            Self::EmptyName => write!(f, "标记名称不能为空"),
            Self::NameTooLong {
                max_chars,
                actual_chars,
            } => write!(
                f,
                "标记名称长度超出上限：允许 {max_chars} 个字符，实际 {actual_chars} 个字符"
            ),
            Self::DuplicateMarkerId(id) => write!(f, "标记编号重复：{}", id.0),
            Self::DuplicateMarkerName {
                normalized_name,
                existing_id,
            } => write!(
                f,
                "标记名称冲突：“{normalized_name}”已被标记编号 {} 占用",
                existing_id.0
            ),
            Self::PositionOutOfBounds {
                tick,
                timeline_end_tick,
            } => write!(
                f,
                "标记位置越界：{tick} 超出时间线总长度 {timeline_end_tick}"
            ),
            Self::InvalidTimelineLength => write!(f, "时间线总长度必须大于零"),
            Self::InvalidTimeGrid => write!(f, "每拍脉冲数与每小节拍数必须大于零"),
            Self::InvalidTickRange {
                start_tick,
                end_tick,
            } => write!(f, "查询时间区间无效：起始 {start_tick} 大于结束 {end_tick}"),
            Self::InvalidRangeLength => write!(f, "循环锚点结束位置必须大于起始位置"),
            Self::IndexCapacityExceeded { max_markers } => {
                write!(f, "标记数量超出索引上限：{max_markers}")
            }
            Self::MarkerNotFound(id) => write!(f, "未找到指定标记编号：{}", id.0),
            Self::TickOverflow => write!(f, "时间位置发生正向溢出"),
        }
    }
}

impl Error for MarkerIndexError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeGridSpec {
    pub ppq: u64,
    pub beats_per_bar: u32,
}

impl TimeGridSpec {
    pub fn new(ppq: u64, beats_per_bar: u32) -> Result<Self, MarkerIndexError> {
        if ppq == 0 || beats_per_bar == 0 {
            return Err(MarkerIndexError::InvalidTimeGrid);
        }
        Ok(Self { ppq, beats_per_bar })
    }

    pub fn ticks_per_bar(self) -> Result<u64, MarkerIndexError> {
        if self.ppq == 0 || self.beats_per_bar == 0 {
            return Err(MarkerIndexError::InvalidTimeGrid);
        }
        self.ppq
            .checked_mul(u64::from(self.beats_per_bar))
            .ok_or(MarkerIndexError::TickOverflow)
    }

    pub fn bar_index_zero_based(self, tick: u64) -> Result<u64, MarkerIndexError> {
        let bar_ticks = self.ticks_per_bar()?;
        Ok(tick / bar_ticks)
    }

    pub fn quantize_tick(self, tick: u64, mode: BarQuantizeMode) -> Result<u64, MarkerIndexError> {
        let bar_ticks = self.ticks_per_bar()?;
        let remainder = tick % bar_ticks;
        if remainder == 0 {
            return Ok(tick);
        }
        let floor_tick = tick - remainder;
        match mode {
            BarQuantizeMode::Floor => Ok(floor_tick),
            BarQuantizeMode::Ceil => floor_tick
                .checked_add(bar_ticks)
                .ok_or(MarkerIndexError::TickOverflow),
            BarQuantizeMode::Nearest => {
                let half = bar_ticks / 2;
                let distance_up = bar_ticks - remainder;
                if remainder > half || (remainder == half && bar_ticks % 2 == 0) {
                    floor_tick
                        .checked_add(bar_ticks)
                        .ok_or(MarkerIndexError::TickOverflow)
                } else if distance_up < remainder {
                    floor_tick
                        .checked_add(bar_ticks)
                        .ok_or(MarkerIndexError::TickOverflow)
                } else {
                    Ok(floor_tick)
                }
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineMarkerRecord {
    pub id: MarkerId,
    pub kind: TimelineMarkerKind,
    pub name: String,
    pub position_tick: u64,
    pub end_tick: Option<u64>,
    pub version_id: Option<MarkerPlaylistVersionId>,
    pub track_id: Option<MarkerTrackId>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerValidationIssue {
    pub marker_id: MarkerId,
    pub kind: MarkerIssueKind,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MarkerIndexReport {
    pub issue_count: usize,
    pub issues: Vec<MarkerValidationIssue>,
    pub digest_u64: u64,
    pub digest_hex: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineMarkerJumpIndex {
    timeline_end_tick: u64,
    grid: TimeGridSpec,
    markers_by_id: BTreeMap<MarkerId, TimelineMarkerRecord>,
    positions: BTreeMap<(u64, MarkerId), ()>,
    by_kind: BTreeMap<u8, BTreeMap<(u64, MarkerId), ()>>,
    normalized_names: BTreeMap<String, MarkerId>,
}

impl TimelineMarkerJumpIndex {
    pub fn new(timeline_end_tick: u64, grid: TimeGridSpec) -> Result<Self, MarkerIndexError> {
        if timeline_end_tick == 0 {
            return Err(MarkerIndexError::InvalidTimelineLength);
        }
        let _ = grid.ticks_per_bar()?;
        Ok(Self {
            timeline_end_tick,
            grid,
            markers_by_id: BTreeMap::new(),
            positions: BTreeMap::new(),
            by_kind: BTreeMap::new(),
            normalized_names: BTreeMap::new(),
        })
    }

    pub fn timeline_end_tick(&self) -> u64 {
        self.timeline_end_tick
    }

    pub fn grid(&self) -> TimeGridSpec {
        self.grid
    }

    pub fn len(&self) -> usize {
        self.markers_by_id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.markers_by_id.is_empty()
    }

    pub fn insert(&mut self, record: TimelineMarkerRecord) -> Result<(), MarkerIndexError> {
        if self.markers_by_id.len() >= MAX_MARKERS_PER_INDEX {
            return Err(MarkerIndexError::IndexCapacityExceeded {
                max_markers: MAX_MARKERS_PER_INDEX,
            });
        }
        if self.markers_by_id.contains_key(&record.id) {
            return Err(MarkerIndexError::DuplicateMarkerId(record.id));
        }
        let normalized_name = validate_and_normalize_name(&record.name)?;
        if let Some(&existing_id) = self.normalized_names.get(&normalized_name) {
            return Err(MarkerIndexError::DuplicateMarkerName {
                normalized_name,
                existing_id,
            });
        }
        if record.position_tick > self.timeline_end_tick {
            return Err(MarkerIndexError::PositionOutOfBounds {
                tick: record.position_tick,
                timeline_end_tick: self.timeline_end_tick,
            });
        }
        if let Some(end_tick) = record.end_tick {
            if end_tick <= record.position_tick {
                return Err(MarkerIndexError::InvalidRangeLength);
            }
            if end_tick > self.timeline_end_tick {
                return Err(MarkerIndexError::PositionOutOfBounds {
                    tick: end_tick,
                    timeline_end_tick: self.timeline_end_tick,
                });
            }
        }
        let pos_key = (record.position_tick, record.id);
        self.positions.insert(pos_key, ());
        self.by_kind
            .entry(record.kind.code())
            .or_default()
            .insert(pos_key, ());
        self.normalized_names.insert(normalized_name, record.id);
        self.markers_by_id.insert(record.id, record);
        Ok(())
    }

    pub fn remove(&mut self, id: MarkerId) -> Result<TimelineMarkerRecord, MarkerIndexError> {
        let removed = self
            .markers_by_id
            .remove(&id)
            .ok_or(MarkerIndexError::MarkerNotFound(id))?;
        let pos_key = (removed.position_tick, removed.id);
        self.positions.remove(&pos_key);
        if let Some(kind_map) = self.by_kind.get_mut(&removed.kind.code()) {
            kind_map.remove(&pos_key);
        }
        let normalized_name = normalize_marker_name(&removed.name);
        self.normalized_names.remove(&normalized_name);
        Ok(removed)
    }

    pub fn get(&self, id: MarkerId) -> Option<&TimelineMarkerRecord> {
        self.markers_by_id.get(&id)
    }

    pub fn get_by_name(&self, name: &str) -> Option<&TimelineMarkerRecord> {
        let normalized = normalize_marker_name(name);
        let id = self.normalized_names.get(&normalized)?;
        self.markers_by_id.get(id)
    }

    pub fn jump_next(&self, from_tick: u64) -> Option<&TimelineMarkerRecord> {
        let key = (from_tick, MarkerId(u64::MAX));
        let ((_, id), _) = self
            .positions
            .range((Bound::Excluded(key), Bound::Unbounded))
            .next()?;
        self.markers_by_id.get(id)
    }

    pub fn jump_prev(&self, from_tick: u64) -> Option<&TimelineMarkerRecord> {
        let key = (from_tick, MarkerId(0));
        let ((_, id), _) = self
            .positions
            .range((Bound::Unbounded, Bound::Excluded(key)))
            .next_back()?;
        self.markers_by_id.get(id)
    }

    pub fn jump_next_by_kind(
        &self,
        from_tick: u64,
        kind: TimelineMarkerKind,
    ) -> Option<&TimelineMarkerRecord> {
        let kind_map = self.by_kind.get(&kind.code())?;
        let key = (from_tick, MarkerId(u64::MAX));
        let ((_, id), _) = kind_map
            .range((Bound::Excluded(key), Bound::Unbounded))
            .next()?;
        self.markers_by_id.get(id)
    }

    pub fn jump_prev_by_kind(
        &self,
        from_tick: u64,
        kind: TimelineMarkerKind,
    ) -> Option<&TimelineMarkerRecord> {
        let kind_map = self.by_kind.get(&kind.code())?;
        let key = (from_tick, MarkerId(0));
        let ((_, id), _) = kind_map
            .range((Bound::Unbounded, Bound::Excluded(key)))
            .next_back()?;
        self.markers_by_id.get(id)
    }

    pub fn jump_nearest(&self, target_tick: u64) -> Option<&TimelineMarkerRecord> {
        let exact_or_next = self
            .positions
            .range((
                Bound::Included((target_tick, MarkerId(0))),
                Bound::Unbounded,
            ))
            .next()
            .map(|((pos, id), _)| (*pos, *id));
        let prev = self
            .positions
            .range((
                Bound::Unbounded,
                Bound::Excluded((target_tick, MarkerId(0))),
            ))
            .next_back()
            .map(|((pos, id), _)| (*pos, *id));

        let chosen_id = match (prev, exact_or_next) {
            (None, None) => return None,
            (Some((_, id)), None) => id,
            (None, Some((_, id))) => id,
            (Some((prev_pos, prev_id)), Some((next_pos, next_id))) => {
                let dist_prev = target_tick.saturating_sub(prev_pos);
                let dist_next = next_pos.saturating_sub(target_tick);
                if dist_prev <= dist_next {
                    prev_id
                } else {
                    next_id
                }
            }
        };
        self.markers_by_id.get(&chosen_id)
    }

    pub fn quantize_position(
        &self,
        tick: u64,
        mode: BarQuantizeMode,
    ) -> Result<u64, MarkerIndexError> {
        let quantized = self.grid.quantize_tick(tick, mode)?;
        if quantized > self.timeline_end_tick {
            return Err(MarkerIndexError::PositionOutOfBounds {
                tick: quantized,
                timeline_end_tick: self.timeline_end_tick,
            });
        }
        Ok(quantized)
    }

    pub fn quantize_marker_to_bar(
        &mut self,
        id: MarkerId,
        mode: BarQuantizeMode,
    ) -> Result<u64, MarkerIndexError> {
        let current = self
            .markers_by_id
            .get(&id)
            .ok_or(MarkerIndexError::MarkerNotFound(id))?;
        let new_tick = self.quantize_position(current.position_tick, mode)?;
        if let Some(end_tick) = current.end_tick
            && end_tick <= new_tick
        {
            return Err(MarkerIndexError::InvalidRangeLength);
        }
        let old_tick = current.position_tick;
        if old_tick == new_tick {
            return Ok(new_tick);
        }
        let kind_code = current.kind.code();
        let old_key = (old_tick, id);
        let new_key = (new_tick, id);
        self.positions.remove(&old_key);
        self.positions.insert(new_key, ());
        if let Some(kind_map) = self.by_kind.get_mut(&kind_code) {
            kind_map.remove(&old_key);
            kind_map.insert(new_key, ());
        }
        if let Some(record) = self.markers_by_id.get_mut(&id) {
            record.position_tick = new_tick;
        }
        Ok(new_tick)
    }

    pub fn range_query(
        &self,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<Vec<&TimelineMarkerRecord>, MarkerIndexError> {
        if start_tick > end_tick {
            return Err(MarkerIndexError::InvalidTickRange {
                start_tick,
                end_tick,
            });
        }
        let lower = Bound::Included((start_tick, MarkerId(0)));
        let upper = Bound::Included((end_tick, MarkerId(u64::MAX)));
        let mut results = Vec::new();
        for ((_, id), _) in self.positions.range((lower, upper)) {
            if let Some(record) = self.markers_by_id.get(id) {
                results.push(record);
            }
        }
        Ok(results)
    }

    pub fn ordered_markers(&self) -> Vec<&TimelineMarkerRecord> {
        let mut results = Vec::with_capacity(self.markers_by_id.len());
        for ((_, id), _) in &self.positions {
            if let Some(record) = self.markers_by_id.get(id) {
                results.push(record);
            }
        }
        results
    }

    pub fn digest_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_64_OFFSET_BASIS;
        fnv1a_update(&mut hash, TIMELINE_MARKER_JUMP_INDEX_SCHEMA_V1.as_bytes());
        fnv1a_update(&mut hash, &self.timeline_end_tick.to_le_bytes());
        fnv1a_update(&mut hash, &self.grid.ppq.to_le_bytes());
        fnv1a_update(&mut hash, &self.grid.beats_per_bar.to_le_bytes());
        fnv1a_update(&mut hash, &(self.markers_by_id.len() as u64).to_le_bytes());
        for ((_, id), _) in &self.positions {
            if let Some(record) = self.markers_by_id.get(id) {
                hash_marker_record(&mut hash, record);
            }
        }
        hash
    }

    pub fn digest_hex(&self) -> String {
        format!("{:016x}", self.digest_fnv1a64())
    }

    pub fn audit_records(
        timeline_end_tick: u64,
        records: &[TimelineMarkerRecord],
    ) -> MarkerIndexReport {
        let mut issues = Vec::new();
        let mut seen_names: BTreeMap<String, MarkerId> = BTreeMap::new();
        let mut sorted: Vec<&TimelineMarkerRecord> = records.iter().collect();
        sorted.sort_by_key(|r| (r.position_tick, r.id));

        for record in &sorted {
            let normalized = normalize_marker_name(&record.name);
            if normalized.is_empty() {
                issues.push(MarkerValidationIssue {
                    marker_id: record.id,
                    kind: MarkerIssueKind::NameConflict,
                    message_zh: format!("标记编号 {} 名称为空", record.id.0),
                });
            } else if let Some(&existing_id) = seen_names.get(&normalized) {
                issues.push(MarkerValidationIssue {
                    marker_id: record.id,
                    kind: MarkerIssueKind::NameConflict,
                    message_zh: format!(
                        "标记编号 {} 名称“{}”与标记编号 {} 冲突",
                        record.id.0, normalized, existing_id.0
                    ),
                });
            } else {
                seen_names.insert(normalized, record.id);
            }

            if record.position_tick > timeline_end_tick {
                issues.push(MarkerValidationIssue {
                    marker_id: record.id,
                    kind: MarkerIssueKind::OutOfBounds,
                    message_zh: format!(
                        "标记编号 {} 位置 {} 超出时间线总长度 {}",
                        record.id.0, record.position_tick, timeline_end_tick
                    ),
                });
            }

            if let Some(end_tick) = record.end_tick {
                if end_tick <= record.position_tick {
                    issues.push(MarkerValidationIssue {
                        marker_id: record.id,
                        kind: MarkerIssueKind::InvalidLoopSpan,
                        message_zh: format!(
                            "标记编号 {} 结束位置 {} 不大于起始位置 {}",
                            record.id.0, end_tick, record.position_tick
                        ),
                    });
                } else if end_tick > timeline_end_tick {
                    issues.push(MarkerValidationIssue {
                        marker_id: record.id,
                        kind: MarkerIssueKind::OutOfBounds,
                        message_zh: format!(
                            "标记编号 {} 结束位置 {} 超出时间线总长度 {}",
                            record.id.0, end_tick, timeline_end_tick
                        ),
                    });
                }
            }
        }

        let mut hash = FNV1A_64_OFFSET_BASIS;
        fnv1a_update(&mut hash, TIMELINE_MARKER_JUMP_INDEX_SCHEMA_V1.as_bytes());
        fnv1a_update(&mut hash, &timeline_end_tick.to_le_bytes());
        fnv1a_update(&mut hash, &(sorted.len() as u64).to_le_bytes());
        for record in &sorted {
            hash_marker_record(&mut hash, record);
        }

        MarkerIndexReport {
            issue_count: issues.len(),
            issues,
            digest_u64: hash,
            digest_hex: format!("{hash:016x}"),
        }
    }
}

pub fn normalize_marker_name(name: &str) -> String {
    let mut normalized = String::new();
    let mut last_was_space = false;
    for ch in name.trim().chars() {
        if ch.is_whitespace() {
            if !last_was_space {
                normalized.push(' ');
                last_was_space = true;
            }
        } else {
            normalized.push(ch.to_ascii_lowercase());
            last_was_space = false;
        }
    }
    normalized
}

fn validate_and_normalize_name(name: &str) -> Result<String, MarkerIndexError> {
    let normalized = normalize_marker_name(name);
    if normalized.is_empty() {
        return Err(MarkerIndexError::EmptyName);
    }
    let char_count = normalized.chars().count();
    if char_count > MAX_MARKER_NAME_CHARS {
        return Err(MarkerIndexError::NameTooLong {
            max_chars: MAX_MARKER_NAME_CHARS,
            actual_chars: char_count,
        });
    }
    Ok(normalized)
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *hash ^= u64::from(byte);
        *hash = hash.wrapping_mul(FNV1A_64_PRIME);
    }
}

fn hash_marker_record(hash: &mut u64, record: &TimelineMarkerRecord) {
    fnv1a_update(hash, &record.id.0.to_le_bytes());
    fnv1a_update(hash, &[record.kind.code()]);
    let normalized = normalize_marker_name(&record.name);
    fnv1a_update(hash, &(normalized.len() as u64).to_le_bytes());
    fnv1a_update(hash, normalized.as_bytes());
    fnv1a_update(hash, &record.position_tick.to_le_bytes());
    match record.end_tick {
        Some(end_tick) => {
            fnv1a_update(hash, &[1]);
            fnv1a_update(hash, &end_tick.to_le_bytes());
        }
        None => fnv1a_update(hash, &[0]),
    }
    match record.version_id {
        Some(version_id) => {
            fnv1a_update(hash, &[1]);
            fnv1a_update(hash, &version_id.0.to_le_bytes());
        }
        None => fnv1a_update(hash, &[0]),
    }
    match record.track_id {
        Some(track_id) => {
            fnv1a_update(hash, &[1]);
            fnv1a_update(hash, &track_id.0.to_le_bytes());
        }
        None => fnv1a_update(hash, &[0]),
    }
}
