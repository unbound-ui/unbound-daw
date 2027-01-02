use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SectionKind {
    Intro,
    Verse,
    PreChorus,
    Chorus,
    Bridge,
    Breakdown,
    Outro,
    Custom,
}

impl SectionKind {
    pub fn display_name_zh(self) -> &'static str {
        match self {
            Self::Intro => "前奏",
            Self::Verse => "主歌",
            Self::PreChorus => "预副歌",
            Self::Chorus => "副歌",
            Self::Bridge => "桥段",
            Self::Breakdown => "间奏拆解",
            Self::Outro => "尾奏",
            Self::Custom => "自定义段落",
        }
    }

    pub fn default_color_hex(self) -> &'static str {
        match self {
            Self::Intro => "#4E79A7",
            Self::Verse => "#59A14F",
            Self::PreChorus => "#EDC948",
            Self::Chorus => "#E15759",
            Self::Bridge => "#B07AA1",
            Self::Breakdown => "#76B7B2",
            Self::Outro => "#9C755F",
            Self::Custom => "#BAB0AC",
        }
    }

    pub fn is_core_structure(self) -> bool {
        matches!(
            self,
            Self::Intro | Self::Verse | Self::Chorus | Self::Bridge
        )
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionColorTag {
    pub r: u8,
    pub g: u8,
    pub b: u8,
    pub label: String,
}

impl SectionColorTag {
    pub fn from_hex(hex: &str, label: impl Into<String>) -> Result<Self, SectionSpecError> {
        let trimmed = hex.trim();
        let digits =
            trimmed
                .strip_prefix('#')
                .ok_or_else(|| SectionSpecError::InvalidColorHex {
                    value: trimmed.to_string(),
                })?;
        if digits.len() != 6 || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(SectionSpecError::InvalidColorHex {
                value: trimmed.to_string(),
            });
        }
        let r = u8::from_str_radix(&digits[0..2], 16).map_err(|_| {
            SectionSpecError::InvalidColorHex {
                value: trimmed.to_string(),
            }
        })?;
        let g = u8::from_str_radix(&digits[2..4], 16).map_err(|_| {
            SectionSpecError::InvalidColorHex {
                value: trimmed.to_string(),
            }
        })?;
        let b = u8::from_str_radix(&digits[4..6], 16).map_err(|_| {
            SectionSpecError::InvalidColorHex {
                value: trimmed.to_string(),
            }
        })?;
        let label_str = label.into();
        if label_str.trim().is_empty() {
            return Err(SectionSpecError::EmptyColorLabel {
                id: trimmed.to_string(),
            });
        }
        Ok(Self {
            r,
            g,
            b,
            label: label_str.trim().to_string(),
        })
    }

    pub fn for_kind(kind: SectionKind) -> Result<Self, SectionSpecError> {
        Self::from_hex(kind.default_color_hex(), kind.display_name_zh())
    }

    pub fn to_hex(&self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn rgb_manhattan_distance(&self, other: &Self) -> u32 {
        let dr = self.r.abs_diff(other.r) as u32;
        let dg = self.g.abs_diff(other.g) as u32;
        let db = self.b.abs_diff(other.b) as u32;
        dr + dg + db
    }

    pub fn is_visually_distinct(&self, other: &Self, min_delta: u32) -> bool {
        self.rgb_manhattan_distance(other) >= min_delta
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SectionMarker {
    pub id: String,
    pub name: String,
    pub kind: SectionKind,
    pub start_tick: u64,
    pub end_tick: u64,
    pub color: SectionColorTag,
    pub repeat_group: Option<String>,
    pub locked: bool,
}

impl SectionMarker {
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        kind: SectionKind,
        start_tick: u64,
        end_tick: u64,
        color: SectionColorTag,
    ) -> Result<Self, SectionSpecError> {
        let id = id.into();
        if id.trim().is_empty() {
            return Err(SectionSpecError::EmptySectionId);
        }
        let name = name.into();
        if name.trim().is_empty() {
            return Err(SectionSpecError::EmptySectionName { id });
        }
        if start_tick >= end_tick {
            return Err(SectionSpecError::InvalidTimeRange {
                id,
                start_tick,
                end_tick,
            });
        }
        if color.label.trim().is_empty() {
            return Err(SectionSpecError::EmptyColorLabel { id });
        }
        Ok(Self {
            id,
            name,
            kind,
            start_tick,
            end_tick,
            color,
            repeat_group: None,
            locked: false,
        })
    }

    pub fn duration_ticks(&self) -> u64 {
        self.end_tick.saturating_sub(self.start_tick)
    }

    pub fn contains_tick(&self, tick: u64) -> bool {
        tick >= self.start_tick && tick < self.end_tick
    }

    pub fn overlap_ticks_with(&self, other: &Self) -> u64 {
        let left = self.start_tick.max(other.start_tick);
        let right = self.end_tick.min(other.end_tick);
        right.saturating_sub(left)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SectionSpecError {
    EmptySectionId,
    DuplicateSectionId {
        id: String,
    },
    EmptySectionName {
        id: String,
    },
    InvalidTimeRange {
        id: String,
        start_tick: u64,
        end_tick: u64,
    },
    InvalidColorHex {
        value: String,
    },
    EmptyColorLabel {
        id: String,
    },
    SectionOverlap {
        prev_id: String,
        next_id: String,
        overlap_ticks: u64,
    },
    CoverageGap {
        start_tick: u64,
        end_tick: u64,
    },
    TimelineStartUncovered {
        first_start_tick: u64,
    },
    TimelineEndUncovered {
        last_end_tick: u64,
        expected_end_tick: u64,
    },
    SectionNotFound {
        id: String,
    },
    InvalidReorderPermutation,
    LockedSectionMutation {
        id: String,
    },
    DuplicateTargetId {
        id: String,
    },
    DuplicateColorConflict {
        kind_name: String,
        color_hex: String,
        other_kind_name: String,
    },
    EmptyArrangement,
    InvalidCopyCount,
}

impl fmt::Display for SectionSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySectionId => write!(f, "段落标记标识不能为空"),
            Self::DuplicateSectionId { id } => write!(f, "存在重复的段落标记标识：{}", id),
            Self::EmptySectionName { id } => write!(f, "段落标记名称不能为空：{}", id),
            Self::InvalidTimeRange {
                id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "段落标记时间区间非法：{}（起点 {} 必须小于终点 {}）",
                id, start_tick, end_tick
            ),
            Self::InvalidColorHex { value } => {
                write!(f, "颜色标签十六进制格式非法：{}", value)
            }
            Self::EmptyColorLabel { id } => write!(f, "颜色标签说明不能为空：{}", id),
            Self::SectionOverlap {
                prev_id,
                next_id,
                overlap_ticks,
            } => write!(
                f,
                "段落标记存在重叠：{} 与 {} 重叠 {} tick",
                prev_id, next_id, overlap_ticks
            ),
            Self::CoverageGap {
                start_tick,
                end_tick,
            } => write!(
                f,
                "段落标记连续覆盖存在空隙：{} 到 {} tick 未覆盖",
                start_tick, end_tick
            ),
            Self::TimelineStartUncovered { first_start_tick } => {
                write!(
                    f,
                    "时间轴起点未覆盖：首个段落始于 {} tick",
                    first_start_tick
                )
            }
            Self::TimelineEndUncovered {
                last_end_tick,
                expected_end_tick,
            } => write!(
                f,
                "时间轴终点未覆盖：最后段落止于 {} tick，预期 {} tick",
                last_end_tick, expected_end_tick
            ),
            Self::SectionNotFound { id } => write!(f, "未找到指定段落标记：{}", id),
            Self::InvalidReorderPermutation => {
                write!(f, "段落重排序列必须是当前全部段落标识的完整排列")
            }
            Self::LockedSectionMutation { id } => {
                write!(f, "段落标记已锁定，禁止重排或偏移：{}", id)
            }
            Self::DuplicateTargetId { id } => write!(f, "复制目标标识已存在：{}", id),
            Self::DuplicateColorConflict {
                kind_name,
                color_hex,
                other_kind_name,
            } => write!(
                f,
                "颜色标签冲突：段落类型「{}」与「{}」共用了 {}",
                kind_name, other_kind_name, color_hex
            ),
            Self::EmptyArrangement => write!(f, "编曲结构段落列表为空，无法满足连续覆盖"),
            Self::InvalidCopyCount => write!(f, "段落复制次数必须大于等于 1"),
        }
    }
}

impl Error for SectionSpecError {}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CoverageReport {
    pub total_duration_ticks: u64,
    pub covered_ticks: u64,
    pub gaps: Vec<(u64, u64)>,
    pub overlaps: Vec<(String, String, u64)>,
    pub is_fully_continuous: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArrangementSectionPlan {
    pub timeline_end_tick: u64,
    pub markers: Vec<SectionMarker>,
}

impl ArrangementSectionPlan {
    pub fn new(timeline_end_tick: u64) -> Self {
        Self {
            timeline_end_tick,
            markers: Vec::new(),
        }
    }

    pub fn add_marker(&mut self, marker: SectionMarker) -> Result<(), SectionSpecError> {
        if marker.id.trim().is_empty() {
            return Err(SectionSpecError::EmptySectionId);
        }
        if marker.name.trim().is_empty() {
            return Err(SectionSpecError::EmptySectionName {
                id: marker.id.clone(),
            });
        }
        if marker.start_tick >= marker.end_tick {
            return Err(SectionSpecError::InvalidTimeRange {
                id: marker.id.clone(),
                start_tick: marker.start_tick,
                end_tick: marker.end_tick,
            });
        }
        if self.markers.iter().any(|existing| existing.id == marker.id) {
            return Err(SectionSpecError::DuplicateSectionId { id: marker.id });
        }
        self.markers.push(marker);
        self.markers
            .sort_by_key(|item| (item.start_tick, item.end_tick));
        Ok(())
    }

    pub fn count_by_kind(&self) -> BTreeMap<SectionKind, usize> {
        let mut counts = BTreeMap::new();
        for marker in &self.markers {
            *counts.entry(marker.kind).or_insert(0) += 1;
        }
        counts
    }

    pub fn unique_colors(&self) -> BTreeSet<String> {
        self.markers
            .iter()
            .map(|marker| marker.color.to_hex())
            .collect()
    }

    pub fn validate_continuous_coverage(&self) -> Result<CoverageReport, Vec<SectionSpecError>> {
        let mut errors = Vec::new();
        let mut gaps = Vec::new();
        let mut overlaps = Vec::new();

        if self.markers.is_empty() {
            errors.push(SectionSpecError::EmptyArrangement);
            return Err(errors);
        }

        let mut sorted = self.markers.clone();
        sorted.sort_by_key(|item| (item.start_tick, item.end_tick));

        let mut seen_ids = BTreeSet::new();
        for marker in &sorted {
            if marker.id.trim().is_empty() {
                errors.push(SectionSpecError::EmptySectionId);
            } else if !seen_ids.insert(marker.id.clone()) {
                errors.push(SectionSpecError::DuplicateSectionId {
                    id: marker.id.clone(),
                });
            }
            if marker.name.trim().is_empty() {
                errors.push(SectionSpecError::EmptySectionName {
                    id: marker.id.clone(),
                });
            }
            if marker.start_tick >= marker.end_tick {
                errors.push(SectionSpecError::InvalidTimeRange {
                    id: marker.id.clone(),
                    start_tick: marker.start_tick,
                    end_tick: marker.end_tick,
                });
            }
        }

        if let Some(first) = sorted.first()
            && first.start_tick > 0
        {
            gaps.push((0, first.start_tick));
            errors.push(SectionSpecError::TimelineStartUncovered {
                first_start_tick: first.start_tick,
            });
        }

        let mut covered_ticks: u64 = 0;
        let mut cursor_end: u64 = 0;
        let mut prev_id = String::new();

        for (index, marker) in sorted.iter().enumerate() {
            if index == 0 {
                cursor_end = marker.end_tick;
                prev_id = marker.id.clone();
                covered_ticks = covered_ticks.saturating_add(marker.duration_ticks());
                continue;
            }
            if marker.start_tick > cursor_end {
                gaps.push((cursor_end, marker.start_tick));
                errors.push(SectionSpecError::CoverageGap {
                    start_tick: cursor_end,
                    end_tick: marker.start_tick,
                });
                covered_ticks = covered_ticks.saturating_add(marker.duration_ticks());
                cursor_end = marker.end_tick;
                prev_id = marker.id.clone();
            } else if marker.start_tick < cursor_end {
                let overlap_ticks = cursor_end.saturating_sub(marker.start_tick);
                overlaps.push((prev_id.clone(), marker.id.clone(), overlap_ticks));
                errors.push(SectionSpecError::SectionOverlap {
                    prev_id: prev_id.clone(),
                    next_id: marker.id.clone(),
                    overlap_ticks,
                });
                if marker.end_tick > cursor_end {
                    covered_ticks =
                        covered_ticks.saturating_add(marker.end_tick.saturating_sub(cursor_end));
                    cursor_end = marker.end_tick;
                    prev_id = marker.id.clone();
                }
            } else {
                covered_ticks = covered_ticks.saturating_add(marker.duration_ticks());
                cursor_end = marker.end_tick;
                prev_id = marker.id.clone();
            }
        }

        if cursor_end < self.timeline_end_tick {
            gaps.push((cursor_end, self.timeline_end_tick));
            errors.push(SectionSpecError::TimelineEndUncovered {
                last_end_tick: cursor_end,
                expected_end_tick: self.timeline_end_tick,
            });
        }

        if errors.is_empty() {
            Ok(CoverageReport {
                total_duration_ticks: self.timeline_end_tick,
                covered_ticks,
                gaps,
                overlaps,
                is_fully_continuous: true,
            })
        } else {
            Err(errors)
        }
    }

    pub fn validate_color_tags(&self) -> Result<(), Vec<SectionSpecError>> {
        let mut errors = Vec::new();
        let mut color_owner: BTreeMap<String, SectionKind> = BTreeMap::new();

        for marker in &self.markers {
            if marker.color.label.trim().is_empty() {
                errors.push(SectionSpecError::EmptyColorLabel {
                    id: marker.id.clone(),
                });
                continue;
            }
            let hex = marker.color.to_hex();
            if let Some(existing_kind) = color_owner.get(&hex) {
                if *existing_kind != marker.kind {
                    errors.push(SectionSpecError::DuplicateColorConflict {
                        kind_name: marker.kind.display_name_zh().to_string(),
                        color_hex: hex,
                        other_kind_name: existing_kind.display_name_zh().to_string(),
                    });
                }
            } else {
                color_owner.insert(hex, marker.kind);
            }
        }

        if errors.is_empty() {
            Ok(())
        } else {
            Err(errors)
        }
    }

    pub fn validate_all(&self) -> Result<CoverageReport, Vec<SectionSpecError>> {
        let mut all_errors = Vec::new();
        let coverage = match self.validate_continuous_coverage() {
            Ok(report) => Some(report),
            Err(mut errs) => {
                all_errors.append(&mut errs);
                None
            }
        };
        if let Err(mut color_errs) = self.validate_color_tags() {
            all_errors.append(&mut color_errs);
        }
        if all_errors.is_empty()
            && let Some(report) = coverage
        {
            Ok(report)
        } else {
            Err(all_errors)
        }
    }

    pub fn duplicate_section(
        &mut self,
        source_id: &str,
        base_new_id: &str,
        base_new_name: &str,
        copies: usize,
        shift_following: bool,
    ) -> Result<Vec<String>, SectionSpecError> {
        if copies == 0 {
            return Err(SectionSpecError::InvalidCopyCount);
        }
        if base_new_id.trim().is_empty() {
            return Err(SectionSpecError::EmptySectionId);
        }
        let source_index = self
            .markers
            .iter()
            .position(|item| item.id == source_id)
            .ok_or_else(|| SectionSpecError::SectionNotFound {
                id: source_id.to_string(),
            })?;

        let source = self.markers[source_index].clone();
        let unit_duration = source.duration_ticks();
        let total_insert_ticks = unit_duration.saturating_mul(copies as u64);

        if shift_following {
            for marker in self.markers.iter().skip(source_index + 1) {
                if marker.locked {
                    return Err(SectionSpecError::LockedSectionMutation {
                        id: marker.id.clone(),
                    });
                }
            }
        }

        let existing_ids: BTreeSet<String> =
            self.markers.iter().map(|item| item.id.clone()).collect();
        let mut created_ids = Vec::with_capacity(copies);
        let mut pending_batch_ids = BTreeSet::new();
        let mut new_markers = Vec::with_capacity(copies);

        for copy_idx in 0..copies {
            let candidate_id = if copies == 1 {
                base_new_id.to_string()
            } else {
                format!("{}-{}", base_new_id, copy_idx + 1)
            };
            if existing_ids.contains(&candidate_id)
                || !pending_batch_ids.insert(candidate_id.clone())
            {
                return Err(SectionSpecError::DuplicateTargetId { id: candidate_id });
            }
            let candidate_name = if copies == 1 {
                base_new_name.to_string()
            } else {
                format!("{} {}", base_new_name, copy_idx + 1)
            };
            let start_tick = source
                .end_tick
                .saturating_add(unit_duration.saturating_mul(copy_idx as u64));
            let end_tick = start_tick.saturating_add(unit_duration);
            let mut cloned = SectionMarker::new(
                &candidate_id,
                candidate_name,
                source.kind,
                start_tick,
                end_tick,
                source.color.clone(),
            )?;
            cloned.repeat_group = Some(
                source
                    .repeat_group
                    .clone()
                    .unwrap_or_else(|| source.id.clone()),
            );
            cloned.locked = false;
            created_ids.push(candidate_id);
            new_markers.push(cloned);
        }

        if shift_following {
            for marker in self.markers.iter_mut().skip(source_index + 1) {
                marker.start_tick = marker.start_tick.saturating_add(total_insert_ticks);
                marker.end_tick = marker.end_tick.saturating_add(total_insert_ticks);
            }
            self.timeline_end_tick = self.timeline_end_tick.saturating_add(total_insert_ticks);
        } else {
            let last_end = new_markers
                .last()
                .map(|item| item.end_tick)
                .unwrap_or(self.timeline_end_tick);
            if last_end > self.timeline_end_tick {
                self.timeline_end_tick = last_end;
            }
        }

        let insert_pos = source_index + 1;
        for (offset, marker) in new_markers.into_iter().enumerate() {
            self.markers.insert(insert_pos + offset, marker);
        }
        Ok(created_ids)
    }

    pub fn reorder_sections(&mut self, ordered_ids: &[&str]) -> Result<(), SectionSpecError> {
        if ordered_ids.len() != self.markers.len() {
            return Err(SectionSpecError::InvalidReorderPermutation);
        }
        let mut index_by_id = BTreeMap::new();
        for (idx, marker) in self.markers.iter().enumerate() {
            index_by_id.insert(marker.id.as_str(), idx);
        }

        let mut seen = BTreeSet::new();
        let mut new_order = Vec::with_capacity(ordered_ids.len());
        for (target_idx, target_id) in ordered_ids.iter().enumerate() {
            if !seen.insert(*target_id) {
                return Err(SectionSpecError::InvalidReorderPermutation);
            }
            let Some(&orig_idx) = index_by_id.get(*target_id) else {
                return Err(SectionSpecError::SectionNotFound {
                    id: (*target_id).to_string(),
                });
            };
            if self.markers[orig_idx].locked && orig_idx != target_idx {
                return Err(SectionSpecError::LockedSectionMutation {
                    id: self.markers[orig_idx].id.clone(),
                });
            }
            new_order.push(self.markers[orig_idx].clone());
        }

        let mut cursor: u64 = 0;
        for marker in &mut new_order {
            let dur = marker.duration_ticks();
            marker.start_tick = cursor;
            marker.end_tick = cursor.saturating_add(dur);
            cursor = marker.end_tick;
        }
        self.markers = new_order;
        self.timeline_end_tick = cursor;
        Ok(())
    }
}

#[cfg(test)]
mod tests;
