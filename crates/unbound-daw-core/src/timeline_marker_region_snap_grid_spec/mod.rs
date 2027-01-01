use std::collections::BTreeSet;
use std::fmt;

const MAX_NAME_CHARS: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum MarkerKind {
    Cue,
    LoopBoundary,
    Section,
    TempoChange,
    Punch,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineMarker {
    pub id: u64,
    pub name: String,
    pub position_sample: i64,
    pub color_argb: u32,
    pub locked: bool,
    pub kind: MarkerKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineRegion {
    pub id: u64,
    pub name: String,
    pub start_sample: i64,
    pub end_sample: i64,
    pub color_argb: u32,
    pub locked: bool,
    pub muted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SnapTargetKind {
    Sample,
    Frame,
    Bar,
    Beat,
    SubBeat,
    Marker,
}

impl SnapTargetKind {
    pub fn default_priority() -> [SnapTargetKind; 6] {
        [
            SnapTargetKind::Marker,
            SnapTargetKind::Bar,
            SnapTargetKind::Beat,
            SnapTargetKind::SubBeat,
            SnapTargetKind::Frame,
            SnapTargetKind::Sample,
        ]
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SnapTolerance {
    AbsoluteSamples(i64),
    RelativeMilliseconds(f64),
    RelativePixels {
        pixels: f64,
        samples_per_pixel: f64,
    },
    HybridMin {
        absolute_samples: i64,
        relative_pixels: f64,
        samples_per_pixel: f64,
    },
    HybridMax {
        absolute_samples: i64,
        relative_pixels: f64,
        samples_per_pixel: f64,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct SnapGridConfig {
    pub sample_rate: u32,
    pub bpm: f64,
    pub beats_per_bar: u8,
    pub beat_unit: u8,
    pub sub_beat_divisions: u16,
    pub frame_rate_fps: f64,
    pub enabled_targets: Vec<SnapTargetKind>,
    pub priority_order: Vec<SnapTargetKind>,
    pub tolerance: SnapTolerance,
    pub ignore_marker_id: Option<u64>,
    pub magnetic_enabled: bool,
}

impl SnapGridConfig {
    pub fn new(sample_rate: u32, bpm: f64) -> Self {
        let defaults = SnapTargetKind::default_priority().to_vec();
        Self {
            sample_rate,
            bpm,
            beats_per_bar: 4,
            beat_unit: 4,
            sub_beat_divisions: 4,
            frame_rate_fps: 30.0,
            enabled_targets: defaults.clone(),
            priority_order: defaults,
            tolerance: SnapTolerance::AbsoluteSamples(256),
            ignore_marker_id: None,
            magnetic_enabled: true,
        }
    }

    pub fn validate(&self) -> Result<(), TimelineSpecError> {
        if self.sample_rate == 0 {
            return Err(TimelineSpecError::InvalidSampleRate(self.sample_rate));
        }
        if !self.bpm.is_finite() || self.bpm <= 0.0 || self.bpm > 1000.0 {
            return Err(TimelineSpecError::InvalidTempo(self.bpm));
        }
        let valid_denominator = matches!(self.beat_unit, 1 | 2 | 4 | 8 | 16 | 32);
        if self.beats_per_bar == 0 || !valid_denominator {
            return Err(TimelineSpecError::InvalidTimeSignature {
                numerator: self.beats_per_bar,
                denominator: self.beat_unit,
            });
        }
        if self.sub_beat_divisions == 0 {
            return Err(TimelineSpecError::InvalidSubBeatDivisions(
                self.sub_beat_divisions,
            ));
        }
        if !self.frame_rate_fps.is_finite() || self.frame_rate_fps <= 0.0 {
            return Err(TimelineSpecError::InvalidFrameRate(self.frame_rate_fps));
        }
        self.tolerance.resolve_samples(self.sample_rate)?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapCandidate {
    pub target: SnapTargetKind,
    pub position_sample: i64,
    pub distance_samples: i64,
    pub source_marker_id: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SnapResult {
    pub original_sample: i64,
    pub snapped_sample: i64,
    pub applied_target: Option<SnapTargetKind>,
    pub distance_samples: i64,
    pub tolerance_samples: i64,
    pub source_marker_id: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapPolicy {
    Reject,
    PushRight,
    TrimPrevious,
}

#[derive(Debug, Clone, PartialEq)]
pub enum TimelineSpecError {
    EmptyName {
        kind: &'static str,
        id: u64,
    },
    NameTooLong {
        kind: &'static str,
        id: u64,
        len: usize,
        max: usize,
    },
    DuplicateId {
        kind: &'static str,
        id: u64,
    },
    NegativePosition {
        kind: &'static str,
        id: u64,
        position: i64,
    },
    InvalidRegionRange {
        id: u64,
        start: i64,
        end: i64,
    },
    InvalidSampleRate(u32),
    InvalidTempo(f64),
    InvalidTimeSignature {
        numerator: u8,
        denominator: u8,
    },
    InvalidFrameRate(f64),
    InvalidSubBeatDivisions(u16),
    InvalidTolerance(f64),
    LockedItemModification {
        kind: &'static str,
        id: u64,
    },
    ShiftOverflow {
        kind: &'static str,
        id: u64,
        position: i64,
        delta: i64,
    },
    RegionOverlap {
        first_id: u64,
        second_id: u64,
        overlap_samples: i64,
    },
    RegionTrimmedEmpty {
        id: u64,
    },
    ItemNotFound {
        kind: &'static str,
        id: u64,
    },
}

impl fmt::Display for TimelineSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            TimelineSpecError::EmptyName { kind, id } => {
                write!(f, "{kind} 编号 {id} 的名称不能为空")
            }
            TimelineSpecError::NameTooLong { kind, id, len, max } => {
                write!(f, "{kind} 编号 {id} 的名称长度为 {len}，超出最大限制 {max}")
            }
            TimelineSpecError::DuplicateId { kind, id } => {
                write!(f, "存在重复的 {kind} 编号 {id}")
            }
            TimelineSpecError::NegativePosition { kind, id, position } => {
                write!(f, "{kind} 编号 {id} 的采样位置 {position} 不能为负数")
            }
            TimelineSpecError::InvalidRegionRange { id, start, end } => {
                write!(
                    f,
                    "区间编号 {id} 的起止范围无效：起点 {start} 必须小于终点 {end}"
                )
            }
            TimelineSpecError::InvalidSampleRate(rate) => {
                write!(f, "采样率 {rate} 无效，必须大于 0")
            }
            TimelineSpecError::InvalidTempo(bpm) => {
                write!(
                    f,
                    "速度 {bpm} BPM 无效，必须为有限数值且介于 0 与 1000 之间"
                )
            }
            TimelineSpecError::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "拍号 {numerator}/{denominator} 无效")
            }
            TimelineSpecError::InvalidFrameRate(fps) => {
                write!(f, "帧率 {fps} 无效，必须为有限正数")
            }
            TimelineSpecError::InvalidSubBeatDivisions(div) => {
                write!(f, "子拍细分值 {div} 无效，必须大于 0")
            }
            TimelineSpecError::InvalidTolerance(val) => {
                write!(f, "吸附容差参数 {val} 无效，必须为有限非负数")
            }
            TimelineSpecError::LockedItemModification { kind, id } => {
                write!(f, "{kind} 编号 {id} 已锁定，禁止修改")
            }
            TimelineSpecError::ShiftOverflow {
                kind,
                id,
                position,
                delta,
            } => {
                write!(
                    f,
                    "{kind} 编号 {id} 在位置 {position} 平移 {delta} 时发生整数溢出"
                )
            }
            TimelineSpecError::RegionOverlap {
                first_id,
                second_id,
                overlap_samples,
            } => {
                write!(
                    f,
                    "区间编号 {first_id} 与 {second_id} 存在重叠，重叠采样数为 {overlap_samples}"
                )
            }
            TimelineSpecError::RegionTrimmedEmpty { id } => {
                write!(f, "区间编号 {id} 在防重叠裁剪后长度为 0")
            }
            TimelineSpecError::ItemNotFound { kind, id } => {
                write!(f, "未找到 {kind} 编号 {id}")
            }
        }
    }
}

impl std::error::Error for TimelineSpecError {}

impl SnapTolerance {
    pub fn resolve_samples(&self, sample_rate: u32) -> Result<i64, TimelineSpecError> {
        if sample_rate == 0 {
            return Err(TimelineSpecError::InvalidSampleRate(sample_rate));
        }
        match *self {
            SnapTolerance::AbsoluteSamples(samples) => {
                if samples < 0 {
                    return Err(TimelineSpecError::InvalidTolerance(samples as f64));
                }
                Ok(samples)
            }
            SnapTolerance::RelativeMilliseconds(ms) => {
                if !ms.is_finite() || ms < 0.0 {
                    return Err(TimelineSpecError::InvalidTolerance(ms));
                }
                let raw = (ms * f64::from(sample_rate)) / 1000.0;
                Ok(clamp_non_negative_f64_to_i64(raw))
            }
            SnapTolerance::RelativePixels {
                pixels,
                samples_per_pixel,
            } => {
                let raw = pixel_tolerance_f64(pixels, samples_per_pixel)?;
                Ok(clamp_non_negative_f64_to_i64(raw))
            }
            SnapTolerance::HybridMin {
                absolute_samples,
                relative_pixels,
                samples_per_pixel,
            } => {
                if absolute_samples < 0 {
                    return Err(TimelineSpecError::InvalidTolerance(absolute_samples as f64));
                }
                let rel = clamp_non_negative_f64_to_i64(pixel_tolerance_f64(
                    relative_pixels,
                    samples_per_pixel,
                )?);
                Ok(absolute_samples.min(rel))
            }
            SnapTolerance::HybridMax {
                absolute_samples,
                relative_pixels,
                samples_per_pixel,
            } => {
                if absolute_samples < 0 {
                    return Err(TimelineSpecError::InvalidTolerance(absolute_samples as f64));
                }
                let rel = clamp_non_negative_f64_to_i64(pixel_tolerance_f64(
                    relative_pixels,
                    samples_per_pixel,
                )?);
                Ok(absolute_samples.max(rel))
            }
        }
    }
}

fn pixel_tolerance_f64(pixels: f64, samples_per_pixel: f64) -> Result<f64, TimelineSpecError> {
    if !pixels.is_finite() || pixels < 0.0 {
        return Err(TimelineSpecError::InvalidTolerance(pixels));
    }
    if !samples_per_pixel.is_finite() || samples_per_pixel < 0.0 {
        return Err(TimelineSpecError::InvalidTolerance(samples_per_pixel));
    }
    Ok(pixels * samples_per_pixel)
}

fn clamp_non_negative_f64_to_i64(value: f64) -> i64 {
    let rounded = value.round();
    if rounded <= 0.0 {
        0
    } else if rounded >= i64::MAX as f64 {
        i64::MAX
    } else {
        rounded as i64
    }
}

fn validate_name(kind: &'static str, id: u64, name: &str) -> Result<(), TimelineSpecError> {
    let trimmed = name.trim();
    if trimmed.is_empty() {
        return Err(TimelineSpecError::EmptyName { kind, id });
    }
    let len = trimmed.chars().count();
    if len > MAX_NAME_CHARS {
        return Err(TimelineSpecError::NameTooLong {
            kind,
            id,
            len,
            max: MAX_NAME_CHARS,
        });
    }
    Ok(())
}

pub fn validate_marker(marker: &TimelineMarker) -> Result<(), TimelineSpecError> {
    validate_name("标记", marker.id, &marker.name)?;
    if marker.position_sample < 0 {
        return Err(TimelineSpecError::NegativePosition {
            kind: "标记",
            id: marker.id,
            position: marker.position_sample,
        });
    }
    Ok(())
}

pub fn validate_region(region: &TimelineRegion) -> Result<(), TimelineSpecError> {
    validate_name("区间", region.id, &region.name)?;
    if region.start_sample < 0 {
        return Err(TimelineSpecError::NegativePosition {
            kind: "区间",
            id: region.id,
            position: region.start_sample,
        });
    }
    if region.end_sample < 0 {
        return Err(TimelineSpecError::NegativePosition {
            kind: "区间",
            id: region.id,
            position: region.end_sample,
        });
    }
    if region.start_sample >= region.end_sample {
        return Err(TimelineSpecError::InvalidRegionRange {
            id: region.id,
            start: region.start_sample,
            end: region.end_sample,
        });
    }
    Ok(())
}

pub fn validate_timeline_items(
    markers: &[TimelineMarker],
    regions: &[TimelineRegion],
) -> Result<(), TimelineSpecError> {
    let mut marker_ids = BTreeSet::new();
    for marker in markers {
        validate_marker(marker)?;
        if !marker_ids.insert(marker.id) {
            return Err(TimelineSpecError::DuplicateId {
                kind: "标记",
                id: marker.id,
            });
        }
    }
    let mut region_ids = BTreeSet::new();
    for region in regions {
        validate_region(region)?;
        if !region_ids.insert(region.id) {
            return Err(TimelineSpecError::DuplicateId {
                kind: "区间",
                id: region.id,
            });
        }
    }
    Ok(())
}

fn nearest_grid_position(position_sample: i64, step_samples: f64) -> Option<i64> {
    if !step_samples.is_finite() || step_samples <= 0.0 || position_sample < 0 {
        return None;
    }
    let idx = (position_sample as f64 / step_samples).round();
    let snapped = (idx * step_samples).round();
    if snapped < 0.0 || snapped >= i64::MAX as f64 {
        None
    } else {
        Some(snapped as i64)
    }
}

fn priority_rank(target: SnapTargetKind, order: &[SnapTargetKind]) -> usize {
    order
        .iter()
        .position(|item| *item == target)
        .unwrap_or(order.len())
}

fn collect_candidates(
    position_sample: i64,
    config: &SnapGridConfig,
    markers: &[TimelineMarker],
) -> Vec<SnapCandidate> {
    let mut candidates = Vec::new();
    let sample_rate_f64 = f64::from(config.sample_rate);
    let samples_per_beat =
        sample_rate_f64 * (60.0 / config.bpm) * (4.0 / f64::from(config.beat_unit));
    let samples_per_bar = samples_per_beat * f64::from(config.beats_per_bar);
    let samples_per_sub_beat = samples_per_beat / f64::from(config.sub_beat_divisions);
    let samples_per_frame = sample_rate_f64 / config.frame_rate_fps;

    let mut seen_targets = BTreeSet::new();
    for &target in &config.enabled_targets {
        if !seen_targets.insert(target) {
            continue;
        }
        match target {
            SnapTargetKind::Sample => {
                candidates.push(SnapCandidate {
                    target,
                    position_sample,
                    distance_samples: 0,
                    source_marker_id: None,
                });
            }
            SnapTargetKind::Frame => {
                if let Some(pos) = nearest_grid_position(position_sample, samples_per_frame) {
                    candidates.push(SnapCandidate {
                        target,
                        position_sample: pos,
                        distance_samples: pos.abs_diff(position_sample) as i64,
                        source_marker_id: None,
                    });
                }
            }
            SnapTargetKind::Bar => {
                if let Some(pos) = nearest_grid_position(position_sample, samples_per_bar) {
                    candidates.push(SnapCandidate {
                        target,
                        position_sample: pos,
                        distance_samples: pos.abs_diff(position_sample) as i64,
                        source_marker_id: None,
                    });
                }
            }
            SnapTargetKind::Beat => {
                if let Some(pos) = nearest_grid_position(position_sample, samples_per_beat) {
                    candidates.push(SnapCandidate {
                        target,
                        position_sample: pos,
                        distance_samples: pos.abs_diff(position_sample) as i64,
                        source_marker_id: None,
                    });
                }
            }
            SnapTargetKind::SubBeat => {
                if let Some(pos) = nearest_grid_position(position_sample, samples_per_sub_beat) {
                    candidates.push(SnapCandidate {
                        target,
                        position_sample: pos,
                        distance_samples: pos.abs_diff(position_sample) as i64,
                        source_marker_id: None,
                    });
                }
            }
            SnapTargetKind::Marker => {
                for marker in markers {
                    if config.ignore_marker_id == Some(marker.id) || marker.position_sample < 0 {
                        continue;
                    }
                    candidates.push(SnapCandidate {
                        target,
                        position_sample: marker.position_sample,
                        distance_samples: marker.position_sample.abs_diff(position_sample) as i64,
                        source_marker_id: Some(marker.id),
                    });
                }
            }
        }
    }

    candidates
}

pub fn snap_position(
    position_sample: i64,
    config: &SnapGridConfig,
    markers: &[TimelineMarker],
) -> Result<SnapResult, TimelineSpecError> {
    if position_sample < 0 {
        return Err(TimelineSpecError::NegativePosition {
            kind: "采样点",
            id: 0,
            position: position_sample,
        });
    }
    config.validate()?;
    let tolerance_samples = config.tolerance.resolve_samples(config.sample_rate)?;
    if !config.magnetic_enabled {
        return Ok(SnapResult {
            original_sample: position_sample,
            snapped_sample: position_sample,
            applied_target: None,
            distance_samples: 0,
            tolerance_samples,
            source_marker_id: None,
        });
    }

    let order = if config.priority_order.is_empty() {
        SnapTargetKind::default_priority().to_vec()
    } else {
        config.priority_order.clone()
    };

    let candidates = collect_candidates(position_sample, config, markers);
    let mut best: Option<SnapCandidate> = None;

    for candidate in candidates {
        if candidate.distance_samples > tolerance_samples {
            continue;
        }
        let replace = match best {
            None => true,
            Some(current) => {
                let cand_rank = priority_rank(candidate.target, &order);
                let curr_rank = priority_rank(current.target, &order);
                (
                    cand_rank,
                    candidate.distance_samples,
                    candidate.position_sample,
                    candidate.source_marker_id.unwrap_or(u64::MAX),
                ) < (
                    curr_rank,
                    current.distance_samples,
                    current.position_sample,
                    current.source_marker_id.unwrap_or(u64::MAX),
                )
            }
        };
        if replace {
            best = Some(candidate);
        }
    }

    match best {
        Some(chosen) => Ok(SnapResult {
            original_sample: position_sample,
            snapped_sample: chosen.position_sample,
            applied_target: Some(chosen.target),
            distance_samples: chosen.distance_samples,
            tolerance_samples,
            source_marker_id: chosen.source_marker_id,
        }),
        None => Ok(SnapResult {
            original_sample: position_sample,
            snapped_sample: position_sample,
            applied_target: None,
            distance_samples: 0,
            tolerance_samples,
            source_marker_id: None,
        }),
    }
}

pub fn snap_region_bounds(
    region: &TimelineRegion,
    config: &SnapGridConfig,
    markers: &[TimelineMarker],
) -> Result<TimelineRegion, TimelineSpecError> {
    validate_region(region)?;
    let snapped_start = snap_position(region.start_sample, config, markers)?.snapped_sample;
    let snapped_end = snap_position(region.end_sample, config, markers)?.snapped_sample;
    if snapped_start >= snapped_end {
        return Err(TimelineSpecError::InvalidRegionRange {
            id: region.id,
            start: snapped_start,
            end: snapped_end,
        });
    }
    let mut updated = region.clone();
    updated.start_sample = snapped_start;
    updated.end_sample = snapped_end;
    Ok(updated)
}

pub fn normalize_and_sort_regions(regions: &mut [TimelineRegion]) {
    for region in regions.iter_mut() {
        if region.start_sample > region.end_sample {
            std::mem::swap(&mut region.start_sample, &mut region.end_sample);
        }
    }
    regions.sort_by_key(|r| (r.start_sample, r.end_sample, r.id));
}

pub fn resolve_region_overlaps(
    regions: &[TimelineRegion],
    policy: OverlapPolicy,
) -> Result<Vec<TimelineRegion>, TimelineSpecError> {
    let mut sorted = regions.to_vec();
    normalize_and_sort_regions(&mut sorted);
    for region in &sorted {
        validate_region(region)?;
    }

    let mut seen_ids = BTreeSet::new();
    for region in &sorted {
        if !seen_ids.insert(region.id) {
            return Err(TimelineSpecError::DuplicateId {
                kind: "区间",
                id: region.id,
            });
        }
    }

    if sorted.len() <= 1 {
        return Ok(sorted);
    }

    match policy {
        OverlapPolicy::Reject => {
            for pair in sorted.windows(2) {
                if pair[0].end_sample > pair[1].start_sample {
                    return Err(TimelineSpecError::RegionOverlap {
                        first_id: pair[0].id,
                        second_id: pair[1].id,
                        overlap_samples: pair[0].end_sample - pair[1].start_sample,
                    });
                }
            }
            Ok(sorted)
        }
        OverlapPolicy::PushRight => {
            for idx in 1..sorted.len() {
                let prev_end = sorted[idx - 1].end_sample;
                if sorted[idx].start_sample < prev_end {
                    let duration = sorted[idx].end_sample - sorted[idx].start_sample;
                    let new_end =
                        prev_end
                            .checked_add(duration)
                            .ok_or(TimelineSpecError::ShiftOverflow {
                                kind: "区间",
                                id: sorted[idx].id,
                                position: prev_end,
                                delta: duration,
                            })?;
                    sorted[idx].start_sample = prev_end;
                    sorted[idx].end_sample = new_end;
                }
            }
            Ok(sorted)
        }
        OverlapPolicy::TrimPrevious => {
            for idx in 1..sorted.len() {
                let curr_start = sorted[idx].start_sample;
                if sorted[idx - 1].end_sample > curr_start {
                    if curr_start <= sorted[idx - 1].start_sample {
                        return Err(TimelineSpecError::RegionTrimmedEmpty {
                            id: sorted[idx - 1].id,
                        });
                    }
                    sorted[idx - 1].end_sample = curr_start;
                }
            }
            Ok(sorted)
        }
    }
}

pub fn batch_shift_markers(
    markers: &mut [TimelineMarker],
    ids: &[u64],
    delta_samples: i64,
    allow_locked: bool,
) -> Result<usize, TimelineSpecError> {
    let target_ids: BTreeSet<u64> = ids.iter().copied().collect();
    let mut planned = Vec::with_capacity(target_ids.len());

    for &id in &target_ids {
        let Some((idx, marker)) = markers.iter().enumerate().find(|(_, m)| m.id == id) else {
            return Err(TimelineSpecError::ItemNotFound { kind: "标记", id });
        };
        if marker.locked && !allow_locked {
            return Err(TimelineSpecError::LockedItemModification { kind: "标记", id });
        }
        let next_pos = marker.position_sample.checked_add(delta_samples).ok_or(
            TimelineSpecError::ShiftOverflow {
                kind: "标记",
                id,
                position: marker.position_sample,
                delta: delta_samples,
            },
        )?;
        if next_pos < 0 {
            return Err(TimelineSpecError::NegativePosition {
                kind: "标记",
                id,
                position: next_pos,
            });
        }
        planned.push((idx, next_pos));
    }

    let count = planned.len();
    for (idx, next_pos) in planned {
        markers[idx].position_sample = next_pos;
    }
    Ok(count)
}

pub fn batch_shift_regions(
    regions: &mut [TimelineRegion],
    ids: &[u64],
    delta_samples: i64,
    allow_locked: bool,
    overlap_policy: OverlapPolicy,
) -> Result<Vec<TimelineRegion>, TimelineSpecError> {
    let target_ids: BTreeSet<u64> = ids.iter().copied().collect();
    let mut staged = regions.to_vec();

    for &id in &target_ids {
        let Some(region) = staged.iter_mut().find(|r| r.id == id) else {
            return Err(TimelineSpecError::ItemNotFound { kind: "区间", id });
        };
        if region.locked && !allow_locked {
            return Err(TimelineSpecError::LockedItemModification { kind: "区间", id });
        }
        let next_start = region.start_sample.checked_add(delta_samples).ok_or(
            TimelineSpecError::ShiftOverflow {
                kind: "区间",
                id,
                position: region.start_sample,
                delta: delta_samples,
            },
        )?;
        let next_end = region.end_sample.checked_add(delta_samples).ok_or(
            TimelineSpecError::ShiftOverflow {
                kind: "区间",
                id,
                position: region.end_sample,
                delta: delta_samples,
            },
        )?;
        if next_start < 0 {
            return Err(TimelineSpecError::NegativePosition {
                kind: "区间",
                id,
                position: next_start,
            });
        }
        region.start_sample = next_start;
        region.end_sample = next_end;
    }

    let resolved = resolve_region_overlaps(&staged, overlap_policy)?;
    regions.clone_from_slice(&resolved);
    Ok(resolved)
}

#[cfg(test)]
mod tests;
