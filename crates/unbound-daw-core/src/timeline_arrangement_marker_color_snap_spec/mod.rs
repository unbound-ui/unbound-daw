use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_PPQ: u64 = 960;
const DEFAULT_MAX_MARKERS: usize = 1024;
const DEFAULT_MAX_NAME_CHARS: usize = 64;
const DEFAULT_MIN_CONTRAST_MILLI: u32 = 3000;
const MAX_BEATS_PER_BAR: u8 = 32;

pub fn default_ppq() -> u64 {
    DEFAULT_PPQ
}

pub fn default_max_markers() -> usize {
    DEFAULT_MAX_MARKERS
}

pub fn default_max_name_chars() -> usize {
    DEFAULT_MAX_NAME_CHARS
}

pub fn default_min_contrast_milli() -> u32 {
    DEFAULT_MIN_CONTRAST_MILLI
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct MarkerColor {
    pub r: u8,
    pub g: u8,
    pub b: u8,
}

impl MarkerColor {
    pub fn new(r: u8, g: u8, b: u8) -> Self {
        Self { r, g, b }
    }

    pub fn from_hex_rgb(raw: &str) -> Result<Self, MarkerSpecError> {
        let trimmed = raw.trim();
        let hex = trimmed.strip_prefix('#').unwrap_or(trimmed);
        if hex.len() != 6 || !hex.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(MarkerSpecError::InvalidHexColor {
                raw: raw.to_string(),
            });
        }
        let r = parse_hex_pair(&hex[0..2], raw)?;
        let g = parse_hex_pair(&hex[2..4], raw)?;
        let b = parse_hex_pair(&hex[4..6], raw)?;
        Ok(Self { r, g, b })
    }

    pub fn to_hex_rgb(self) -> String {
        format!("#{:02X}{:02X}{:02X}", self.r, self.g, self.b)
    }

    pub fn relative_luminance_milli(self) -> u32 {
        let lum = relative_luminance(self);
        (lum * 1000.0).round() as u32
    }

    pub fn contrast_ratio_milli(self, other: Self) -> u32 {
        let l1 = relative_luminance(self);
        let l2 = relative_luminance(other);
        let (hi, lo) = if l1 >= l2 { (l1, l2) } else { (l2, l1) };
        let ratio = (hi + 0.05) / (lo + 0.05);
        (ratio * 1000.0).round() as u32
    }
}

fn parse_hex_pair(pair: &str, raw: &str) -> Result<u8, MarkerSpecError> {
    u8::from_str_radix(pair, 16).map_err(|_| MarkerSpecError::InvalidHexColor {
        raw: raw.to_string(),
    })
}

fn srgb_to_linear(channel: u8) -> f64 {
    let c = f64::from(channel) / 255.0;
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn relative_luminance(color: MarkerColor) -> f64 {
    let r = srgb_to_linear(color.r);
    let g = srgb_to_linear(color.g);
    let b = srgb_to_linear(color.b);
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum MarkerPalettePreset {
    Intro,
    Verse,
    Chorus,
    Bridge,
    Drop,
    Breakdown,
    Outro,
    Cue,
    Custom,
}

impl fmt::Display for MarkerPalettePreset {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let label = match self {
            Self::Intro => "前奏",
            Self::Verse => "主歌",
            Self::Chorus => "副歌",
            Self::Bridge => "桥段",
            Self::Drop => "爆发段",
            Self::Breakdown => "分解段",
            Self::Outro => "尾奏",
            Self::Cue => "提示点",
            Self::Custom => "自定义",
        };
        f.write_str(label)
    }
}

pub fn preset_color(preset: MarkerPalettePreset) -> Option<MarkerColor> {
    match preset {
        MarkerPalettePreset::Intro => Some(MarkerColor::new(0x4C, 0xAF, 0x50)),
        MarkerPalettePreset::Verse => Some(MarkerColor::new(0x42, 0xA5, 0xF5)),
        MarkerPalettePreset::Chorus => Some(MarkerColor::new(0xFF, 0x70, 0x43)),
        MarkerPalettePreset::Bridge => Some(MarkerColor::new(0xAB, 0x47, 0xBC)),
        MarkerPalettePreset::Drop => Some(MarkerColor::new(0xEF, 0x53, 0x50)),
        MarkerPalettePreset::Breakdown => Some(MarkerColor::new(0x26, 0xC6, 0xDA)),
        MarkerPalettePreset::Outro => Some(MarkerColor::new(0xFF, 0xCA, 0x28)),
        MarkerPalettePreset::Cue => Some(MarkerColor::new(0xEC, 0x40, 0x7A)),
        MarkerPalettePreset::Custom => None,
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MarkerKind {
    Point,
    Region { end_tick: u64 },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ArrangementMarker {
    pub id: u64,
    pub name: String,
    pub start_tick: u64,
    pub kind: MarkerKind,
    pub color: MarkerColor,
    pub preset: MarkerPalettePreset,
    pub locked: bool,
    pub lane_index: u8,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SnapGridUnit {
    Bar,
    Beat,
    HalfBeat,
    QuarterBeat,
    EighthBeat,
    SixteenthBeat,
    TickStep(u64),
}

impl SnapGridUnit {
    pub fn grid_ticks(
        self,
        ppq: u64,
        beats_per_bar: u8,
        beat_unit: u8,
    ) -> Result<u64, MarkerSpecError> {
        if ppq == 0 || beats_per_bar == 0 || !is_valid_beat_unit(beat_unit) {
            return Err(MarkerSpecError::InvalidPolicy(
                "时间基准或拍号参数非法".to_string(),
            ));
        }
        let beat_ticks = ppq
            .checked_mul(4)
            .ok_or(MarkerSpecError::SnapGridOverflow)?
            / u64::from(beat_unit);
        if beat_ticks == 0 {
            return Err(MarkerSpecError::InvalidPolicy(
                "单拍 tick 分辨率为零".to_string(),
            ));
        }
        let ticks = match self {
            Self::Bar => beat_ticks
                .checked_mul(u64::from(beats_per_bar))
                .ok_or(MarkerSpecError::SnapGridOverflow)?,
            Self::Beat => beat_ticks,
            Self::HalfBeat => beat_ticks / 2,
            Self::QuarterBeat => beat_ticks / 4,
            Self::EighthBeat => beat_ticks / 8,
            Self::SixteenthBeat => beat_ticks / 16,
            Self::TickStep(step) => step,
        };
        if ticks == 0 {
            return Err(MarkerSpecError::InvalidPolicy(
                "磁吸网格步长不能为零".to_string(),
            ));
        }
        Ok(ticks)
    }
}

fn is_valid_beat_unit(unit: u8) -> bool {
    matches!(unit, 1 | 2 | 4 | 8 | 16 | 32)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapPolicy {
    pub grid: SnapGridUnit,
    pub tolerance_ticks: u64,
    pub ppq: u64,
    pub beats_per_bar: u8,
    pub beat_unit: u8,
    pub min_region_ticks: u64,
    pub allow_overlap_same_lane: bool,
    pub max_markers: usize,
    pub max_name_chars: usize,
    pub min_contrast_milli: u32,
    pub background_color: MarkerColor,
    pub case_insensitive_names: bool,
    pub require_palette_contrast: bool,
}

impl Default for SnapPolicy {
    fn default() -> Self {
        Self {
            grid: SnapGridUnit::Beat,
            tolerance_ticks: 0,
            ppq: DEFAULT_PPQ,
            beats_per_bar: 4,
            beat_unit: 4,
            min_region_ticks: DEFAULT_PPQ,
            allow_overlap_same_lane: false,
            max_markers: DEFAULT_MAX_MARKERS,
            max_name_chars: DEFAULT_MAX_NAME_CHARS,
            min_contrast_milli: DEFAULT_MIN_CONTRAST_MILLI,
            background_color: MarkerColor::new(0x1E, 0x1E, 0x24),
            case_insensitive_names: true,
            require_palette_contrast: true,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapAlignmentResult {
    pub original_tick: u64,
    pub snapped_tick: u64,
    pub delta_ticks: i64,
    pub within_tolerance: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct MarkerRegionAlignment {
    pub marker_id: u64,
    pub start: SnapAlignmentResult,
    pub end: Option<SnapAlignmentResult>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MarkerValidationSummary {
    pub total_markers: usize,
    pub point_count: usize,
    pub region_count: usize,
    pub locked_count: usize,
    pub snapped_count: usize,
    pub lane_counts: BTreeMap<u8, usize>,
    pub preset_counts: BTreeMap<String, usize>,
    pub normalized_names: BTreeSet<String>,
    pub alignments: Vec<MarkerRegionAlignment>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum MarkerSpecError {
    InvalidPolicy(String),
    TooManyMarkers {
        count: usize,
        max: usize,
    },
    DuplicateMarkerId {
        id: u64,
    },
    EmptyMarkerName {
        id: u64,
    },
    MarkerNameTooLong {
        id: u64,
        len: usize,
        max: usize,
    },
    InvalidMarkerNameChar {
        id: u64,
        ch: char,
    },
    DuplicateMarkerName {
        first_id: u64,
        duplicate_id: u64,
        name: String,
    },
    InvalidHexColor {
        raw: String,
    },
    InsufficientColorContrast {
        id: u64,
        ratio_milli: u32,
        min_milli: u32,
    },
    InvalidRegionRange {
        id: u64,
        start_tick: u64,
        end_tick: u64,
    },
    RegionTooShort {
        id: u64,
        duration_ticks: u64,
        min_ticks: u64,
    },
    RegionOverlapSameLane {
        lane_index: u8,
        first_id: u64,
        second_id: u64,
    },
    SnapGridOverflow,
    TickOutOfSnapTolerance {
        id: u64,
        tick: u64,
        nearest_grid: u64,
        delta_abs: u64,
        tolerance: u64,
    },
}

impl fmt::Display for MarkerSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(msg) => write!(f, "校验策略无效：{msg}"),
            Self::TooManyMarkers { count, max } => {
                write!(f, "标记数量 {count} 超过上限 {max}")
            }
            Self::DuplicateMarkerId { id } => write!(f, "存在重复标记编号：{id}"),
            Self::EmptyMarkerName { id } => write!(f, "标记 {id} 的名称为空"),
            Self::MarkerNameTooLong { id, len, max } => {
                write!(f, "标记 {id} 名称长度 {len} 超过上限 {max}")
            }
            Self::InvalidMarkerNameChar { id, ch } => {
                write!(f, "标记 {id} 名称包含非法控制字符：{:?}", ch)
            }
            Self::DuplicateMarkerName {
                first_id,
                duplicate_id,
                name,
            } => write!(f, "标记 {duplicate_id} 与标记 {first_id} 名称冲突：{name}"),
            Self::InvalidHexColor { raw } => {
                write!(f, "非法十六进制颜色编码：{raw}")
            }
            Self::InsufficientColorContrast {
                id,
                ratio_milli,
                min_milli,
            } => write!(
                f,
                "标记 {id} 颜色对比度 {ratio_milli} ‰ 低于最小阈值 {min_milli} ‰"
            ),
            Self::InvalidRegionRange {
                id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "区域标记 {id} 的时间区间非法：起始 {start_tick} 必须小于结束 {end_tick}"
            ),
            Self::RegionTooShort {
                id,
                duration_ticks,
                min_ticks,
            } => write!(
                f,
                "区域标记 {id} 持续时长 {duration_ticks} tick 低于最小值 {min_ticks} tick"
            ),
            Self::RegionOverlapSameLane {
                lane_index,
                first_id,
                second_id,
            } => write!(
                f,
                "轨道 {lane_index} 上的区域标记 {first_id} 与 {second_id} 发生非法重叠"
            ),
            Self::SnapGridOverflow => f.write_str("磁吸网格 tick 计算发生整数溢出"),
            Self::TickOutOfSnapTolerance {
                id,
                tick,
                nearest_grid,
                delta_abs,
                tolerance,
            } => write!(
                f,
                "标记 {id} 的位置 {tick} 偏离最近网格点 {nearest_grid} 共 {delta_abs} tick，超出容差 {tolerance} tick"
            ),
        }
    }
}

impl std::error::Error for MarkerSpecError {}

pub fn normalize_marker_name(raw: &str, case_insensitive: bool) -> String {
    let trimmed = raw.trim();
    if case_insensitive {
        trimmed.to_lowercase()
    } else {
        trimmed.to_string()
    }
}

pub fn validate_policy(policy: &SnapPolicy) -> Result<u64, MarkerSpecError> {
    if policy.beats_per_bar == 0 || policy.beats_per_bar > MAX_BEATS_PER_BAR {
        return Err(MarkerSpecError::InvalidPolicy(
            "每小节拍数必须在 1 到 32 之间".to_string(),
        ));
    }
    if policy.max_markers == 0 {
        return Err(MarkerSpecError::InvalidPolicy(
            "最大标记数量必须大于零".to_string(),
        ));
    }
    if policy.max_name_chars == 0 {
        return Err(MarkerSpecError::InvalidPolicy(
            "最大名称长度必须大于零".to_string(),
        ));
    }
    if policy.require_palette_contrast
        && (policy.min_contrast_milli < 1000 || policy.min_contrast_milli > 21000)
    {
        return Err(MarkerSpecError::InvalidPolicy(
            "最小对比度阈值必须在 1000 到 21000 之间".to_string(),
        ));
    }
    policy
        .grid
        .grid_ticks(policy.ppq, policy.beats_per_bar, policy.beat_unit)
}

pub fn compute_snap_alignment(
    tick: u64,
    grid_ticks: u64,
    tolerance_ticks: u64,
) -> Result<SnapAlignmentResult, MarkerSpecError> {
    if grid_ticks == 0 {
        return Err(MarkerSpecError::InvalidPolicy(
            "磁吸网格步长不能为零".to_string(),
        ));
    }
    let rem = tick % grid_ticks;
    let down = tick - rem;
    let half = grid_ticks / 2;
    let snapped_tick = if rem > half || (grid_ticks.is_multiple_of(2) && rem == half) {
        down.checked_add(grid_ticks)
            .ok_or(MarkerSpecError::SnapGridOverflow)?
    } else {
        down
    };
    let delta_abs = tick.abs_diff(snapped_tick);
    let delta_i64 = i64::try_from(delta_abs).map_err(|_| MarkerSpecError::SnapGridOverflow)?;
    let delta_ticks = if snapped_tick >= tick {
        delta_i64
    } else {
        delta_i64
            .checked_neg()
            .ok_or(MarkerSpecError::SnapGridOverflow)?
    };
    Ok(SnapAlignmentResult {
        original_tick: tick,
        snapped_tick,
        delta_ticks,
        within_tolerance: delta_abs <= tolerance_ticks,
    })
}

pub fn snap_marker_to_grid(
    marker: &ArrangementMarker,
    policy: &SnapPolicy,
) -> Result<ArrangementMarker, MarkerSpecError> {
    let grid_ticks = validate_policy(policy)?;
    let start_align =
        compute_snap_alignment(marker.start_tick, grid_ticks, policy.tolerance_ticks)?;
    let mut updated = marker.clone();
    updated.start_tick = start_align.snapped_tick;
    if let MarkerKind::Region { end_tick } = marker.kind {
        let end_align = compute_snap_alignment(end_tick, grid_ticks, policy.tolerance_ticks)?;
        if updated.start_tick >= end_align.snapped_tick {
            return Err(MarkerSpecError::InvalidRegionRange {
                id: marker.id,
                start_tick: updated.start_tick,
                end_tick: end_align.snapped_tick,
            });
        }
        updated.kind = MarkerKind::Region {
            end_tick: end_align.snapped_tick,
        };
    }
    Ok(updated)
}

fn validate_marker_name(
    marker: &ArrangementMarker,
    policy: &SnapPolicy,
) -> Result<String, MarkerSpecError> {
    let trimmed = marker.name.trim();
    if trimmed.is_empty() {
        return Err(MarkerSpecError::EmptyMarkerName { id: marker.id });
    }
    let char_count = trimmed.chars().count();
    if char_count > policy.max_name_chars {
        return Err(MarkerSpecError::MarkerNameTooLong {
            id: marker.id,
            len: char_count,
            max: policy.max_name_chars,
        });
    }
    for ch in trimmed.chars() {
        if ch.is_control() {
            return Err(MarkerSpecError::InvalidMarkerNameChar { id: marker.id, ch });
        }
    }
    Ok(normalize_marker_name(
        trimmed,
        policy.case_insensitive_names,
    ))
}

pub fn validate_arrangement_markers(
    markers: &[ArrangementMarker],
    policy: &SnapPolicy,
) -> Result<MarkerValidationSummary, MarkerSpecError> {
    let grid_ticks = validate_policy(policy)?;
    if markers.len() > policy.max_markers {
        return Err(MarkerSpecError::TooManyMarkers {
            count: markers.len(),
            max: policy.max_markers,
        });
    }

    let mut seen_ids = BTreeSet::new();
    let mut seen_names: BTreeMap<String, u64> = BTreeMap::new();
    let mut lane_regions: BTreeMap<u8, Vec<(u64, u64, u64)>> = BTreeMap::new();
    let mut lane_counts: BTreeMap<u8, usize> = BTreeMap::new();
    let mut preset_counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut alignments = Vec::with_capacity(markers.len());
    let mut point_count = 0usize;
    let mut region_count = 0usize;
    let mut locked_count = 0usize;
    let mut snapped_count = 0usize;

    for marker in markers {
        if !seen_ids.insert(marker.id) {
            return Err(MarkerSpecError::DuplicateMarkerId { id: marker.id });
        }

        let norm_name = validate_marker_name(marker, policy)?;
        if let Some(&first_id) = seen_names.get(&norm_name) {
            return Err(MarkerSpecError::DuplicateMarkerName {
                first_id,
                duplicate_id: marker.id,
                name: marker.name.trim().to_string(),
            });
        }
        seen_names.insert(norm_name, marker.id);

        if policy.require_palette_contrast {
            let ratio = marker.color.contrast_ratio_milli(policy.background_color);
            if ratio < policy.min_contrast_milli {
                return Err(MarkerSpecError::InsufficientColorContrast {
                    id: marker.id,
                    ratio_milli: ratio,
                    min_milli: policy.min_contrast_milli,
                });
            }
        }

        let start_align =
            compute_snap_alignment(marker.start_tick, grid_ticks, policy.tolerance_ticks)?;
        if !start_align.within_tolerance {
            return Err(MarkerSpecError::TickOutOfSnapTolerance {
                id: marker.id,
                tick: marker.start_tick,
                nearest_grid: start_align.snapped_tick,
                delta_abs: marker.start_tick.abs_diff(start_align.snapped_tick),
                tolerance: policy.tolerance_ticks,
            });
        }

        let end_align = match marker.kind {
            MarkerKind::Point => {
                point_count += 1;
                None
            }
            MarkerKind::Region { end_tick } => {
                if marker.start_tick >= end_tick {
                    return Err(MarkerSpecError::InvalidRegionRange {
                        id: marker.id,
                        start_tick: marker.start_tick,
                        end_tick,
                    });
                }
                let duration_ticks = end_tick - marker.start_tick;
                if duration_ticks < policy.min_region_ticks {
                    return Err(MarkerSpecError::RegionTooShort {
                        id: marker.id,
                        duration_ticks,
                        min_ticks: policy.min_region_ticks,
                    });
                }
                let align = compute_snap_alignment(end_tick, grid_ticks, policy.tolerance_ticks)?;
                if !align.within_tolerance {
                    return Err(MarkerSpecError::TickOutOfSnapTolerance {
                        id: marker.id,
                        tick: end_tick,
                        nearest_grid: align.snapped_tick,
                        delta_abs: end_tick.abs_diff(align.snapped_tick),
                        tolerance: policy.tolerance_ticks,
                    });
                }
                region_count += 1;
                lane_regions.entry(marker.lane_index).or_default().push((
                    marker.start_tick,
                    end_tick,
                    marker.id,
                ));
                Some(align)
            }
        };

        if marker.locked {
            locked_count += 1;
        }
        if start_align.delta_ticks == 0 && end_align.is_none_or(|e| e.delta_ticks == 0) {
            snapped_count += 1;
        }
        *lane_counts.entry(marker.lane_index).or_insert(0) += 1;
        *preset_counts.entry(marker.preset.to_string()).or_insert(0) += 1;
        alignments.push(MarkerRegionAlignment {
            marker_id: marker.id,
            start: start_align,
            end: end_align,
        });
    }

    if !policy.allow_overlap_same_lane {
        for (lane_index, mut regions) in lane_regions {
            regions.sort_unstable_by_key(|&(start, end, id)| (start, end, id));
            for window in regions.windows(2) {
                let first = window[0];
                let second = window[1];
                if second.0 < first.1 {
                    return Err(MarkerSpecError::RegionOverlapSameLane {
                        lane_index,
                        first_id: first.2,
                        second_id: second.2,
                    });
                }
            }
        }
    }

    let normalized_names = seen_names.into_keys().collect();
    Ok(MarkerValidationSummary {
        total_markers: markers.len(),
        point_count,
        region_count,
        locked_count,
        snapped_count,
        lane_counts,
        preset_counts,
        normalized_names,
        alignments,
    })
}

#[cfg(test)]
mod tests;
