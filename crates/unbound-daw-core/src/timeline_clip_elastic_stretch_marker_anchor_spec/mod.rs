use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const DEFAULT_MIN_STRETCH_RATIO: f64 = 0.25;
const DEFAULT_MAX_STRETCH_RATIO: f64 = 4.0;
const MIN_DETECTION_THRESHOLD_DB: f64 = -60.0;
const MAX_DETECTION_THRESHOLD_DB: f64 = 0.0;
const MIN_PITCH_SHIFT_SEMITONES: f64 = -24.0;
const MAX_PITCH_SHIFT_SEMITONES: f64 = 24.0;
const MIN_FORMANT_SHIFT_SEMITONES: f64 = -12.0;
const MAX_FORMANT_SHIFT_SEMITONES: f64 = 12.0;
const DEFAULT_MAX_MARKERS: usize = 4096;
const DEFAULT_MAX_TRANSIENTS: usize = 8192;
const DEFAULT_MAX_SNAP_RADIUS_FRAMES: u64 = 48_000;
const DEFAULT_MAX_UNDO_DEPTH: usize = 128;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ElasticTrackId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ElasticClipId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StretchMarkerId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct TransientId(pub u64);

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ElasticAlgorithmKind {
    #[default]
    Polyphonic,
    Rhythmic,
    Monophonic,
    Varispeed,
    XFormOffline,
}

impl ElasticAlgorithmKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Polyphonic => "复音弹性",
            Self::Rhythmic => "节奏鼓组",
            Self::Monophonic => "单音旋律",
            Self::Varispeed => "变速变调",
            Self::XFormOffline => "离线母带",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum StretchMarkerLockMode {
    #[default]
    Unlocked,
    TransientLocked,
    GridPinned,
    Frozen,
}

impl StretchMarkerLockMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Unlocked => "未锁定",
            Self::TransientLocked => "瞬态锁定",
            Self::GridPinned => "网格锚定",
            Self::Frozen => "完全冻结",
        }
    }

    pub fn is_immutable(self) -> bool {
        matches!(
            self,
            Self::TransientLocked | Self::GridPinned | Self::Frozen
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum AnchorSnapMode {
    Off,
    TransientOnly,
    GridOnly,
    #[default]
    TransientThenGrid,
}

impl AnchorSnapMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭吸附",
            Self::TransientOnly => "仅吸附瞬态",
            Self::GridOnly => "仅吸附网格",
            Self::TransientThenGrid => "优先瞬态再吸附网格",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TransientDetectionSensitivity {
    pub threshold_db: f64,
    pub min_gap_frames: u64,
    pub high_pass_hz: f64,
}

impl Default for TransientDetectionSensitivity {
    fn default() -> Self {
        Self {
            threshold_db: -18.0,
            min_gap_frames: 1024,
            high_pass_hz: 120.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TransientCandidate {
    pub id: TransientId,
    pub source_frame: u64,
    pub strength: f64,
    pub confidence: f64,
    pub is_locked: bool,
    pub linked_marker_id: Option<StretchMarkerId>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StretchMarker {
    pub id: StretchMarkerId,
    pub source_frame: u64,
    pub timeline_tick: u64,
    pub lock_mode: StretchMarkerLockMode,
    pub is_boundary: bool,
    pub linked_transient_id: Option<TransientId>,
    pub formant_preserve: bool,
    pub slope_factor: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StretchSegment {
    pub start_marker_id: StretchMarkerId,
    pub end_marker_id: StretchMarkerId,
    pub source_start_frame: u64,
    pub source_end_frame: u64,
    pub timeline_start_tick: u64,
    pub timeline_end_tick: u64,
    pub stretch_ratio: f64,
    pub preserve_transient_head: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ElasticClipConfig {
    pub algorithm: ElasticAlgorithmKind,
    pub sample_rate_hz: u32,
    pub ppq: u32,
    pub bpm: f64,
    pub min_ratio: f64,
    pub max_ratio: f64,
    pub pitch_shift_semitones: f64,
    pub formant_shift_semitones: f64,
    pub preserve_transient_attack_ms: f64,
    pub snap_mode: AnchorSnapMode,
    pub snap_radius_frames: u64,
    pub max_markers: usize,
    pub max_transients: usize,
}

impl Default for ElasticClipConfig {
    fn default() -> Self {
        Self {
            algorithm: ElasticAlgorithmKind::Polyphonic,
            sample_rate_hz: 48_000,
            ppq: 960,
            bpm: 120.0,
            min_ratio: DEFAULT_MIN_STRETCH_RATIO,
            max_ratio: DEFAULT_MAX_STRETCH_RATIO,
            pitch_shift_semitones: 0.0,
            formant_shift_semitones: 0.0,
            preserve_transient_attack_ms: 8.0,
            snap_mode: AnchorSnapMode::TransientThenGrid,
            snap_radius_frames: 2_048,
            max_markers: DEFAULT_MAX_MARKERS,
            max_transients: DEFAULT_MAX_TRANSIENTS,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ElasticClipAnchorMap {
    pub clip_id: ElasticClipId,
    pub track_id: ElasticTrackId,
    pub source_frames: u64,
    pub timeline_origin_tick: u64,
    pub config: ElasticClipConfig,
    pub markers: BTreeMap<StretchMarkerId, StretchMarker>,
    pub transients: BTreeMap<TransientId, TransientCandidate>,
    pub revision: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AddMarkerRequest {
    pub clip_id: ElasticClipId,
    pub expected_revision: u64,
    pub marker_id: StretchMarkerId,
    pub source_frame: u64,
    pub timeline_tick: u64,
    pub grid_ticks: Option<u64>,
    pub lock_mode: StretchMarkerLockMode,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ElasticUndoEntry {
    pub label_zh: String,
    pub before: ElasticClipAnchorMap,
    pub after: ElasticClipAnchorMap,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ElasticStretchSummary {
    pub clip_id: ElasticClipId,
    pub marker_count: usize,
    pub locked_marker_count: usize,
    pub transient_count: usize,
    pub locked_transient_count: usize,
    pub segment_count: usize,
    pub min_segment_ratio: f64,
    pub max_segment_ratio: f64,
    pub average_ratio: f64,
    pub total_timeline_ticks: u64,
    pub revision: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ElasticAnchorSpecRegistry {
    clips: BTreeMap<ElasticClipId, ElasticClipAnchorMap>,
    undo_stack: Vec<ElasticUndoEntry>,
    redo_stack: Vec<ElasticUndoEntry>,
    max_undo_depth: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ElasticStretchError {
    ClipNotFound {
        clip_id: u64,
    },
    DuplicateClip {
        clip_id: u64,
    },
    MarkerNotFound {
        marker_id: u64,
    },
    DuplicateMarker {
        marker_id: u64,
    },
    TransientNotFound {
        transient_id: u64,
    },
    DuplicateTransient {
        transient_id: u64,
    },
    InvalidSampleRate {
        sample_rate_hz: u32,
    },
    InvalidPpq {
        ppq: u32,
    },
    InvalidBpm {
        bpm: f64,
    },
    InvalidClipBounds {
        source_frames: u64,
    },
    InvalidMarkerRange {
        frame: u64,
        limit: u64,
    },
    NonFiniteParameter {
        field: &'static str,
    },
    OutOfRangeRatio {
        ratio: f64,
        min_ratio: f64,
        max_ratio: f64,
    },
    InvalidRatioBounds {
        min_ratio: f64,
        max_ratio: f64,
    },
    MarkerLocked {
        marker_id: u64,
    },
    BoundaryAnchorProtected {
        marker_id: u64,
    },
    MonotonicOrderViolated {
        marker_id: u64,
    },
    DuplicateSourcePosition {
        source_frame: u64,
    },
    MarkerLimitExceeded {
        max_markers: usize,
    },
    TransientLimitExceeded {
        max_transients: usize,
    },
    InvalidDetectionThreshold {
        threshold_db: f64,
    },
    InvalidSensitivityRange,
    InvalidGridSpacing {
        grid_ticks: u64,
    },
    InvalidQuantizeStrength {
        strength: f64,
    },
    EmptyStretchMap,
    ArithmeticOverflow,
    RevisionConflict {
        expected: u64,
        actual: u64,
    },
    NothingToUndo,
    NothingToRedo,
    FormantShiftOutOfRange {
        semitones: f64,
    },
    PitchShiftOutOfRange {
        semitones: f64,
    },
    SnapRadiusExceeded {
        radius_frames: u64,
    },
    TransientAlreadyLocked {
        transient_id: u64,
    },
    InvalidWindowBounds {
        start_frame: u64,
        end_frame: u64,
    },
    InvalidLinkConsistency {
        marker_id: u64,
        transient_id: u64,
    },
}

impl fmt::Display for ElasticStretchError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::ClipNotFound { clip_id } => write!(f, "找不到指定的音频片段编号：{clip_id}"),
            Self::DuplicateClip { clip_id } => write!(f, "音频片段编号重复：{clip_id}"),
            Self::MarkerNotFound { marker_id } => {
                write!(f, "找不到指定的弹性拉伸锚点编号：{marker_id}")
            }
            Self::DuplicateMarker { marker_id } => {
                write!(f, "弹性拉伸锚点编号重复：{marker_id}")
            }
            Self::TransientNotFound { transient_id } => {
                write!(f, "找不到指定的瞬态标记编号：{transient_id}")
            }
            Self::DuplicateTransient { transient_id } => {
                write!(f, "瞬态标记编号重复：{transient_id}")
            }
            Self::InvalidSampleRate { sample_rate_hz } => {
                write!(f, "采样率必须大于零：{sample_rate_hz}")
            }
            Self::InvalidPpq { ppq } => write!(f, "每四分音符分辨率必须大于零：{ppq}"),
            Self::InvalidBpm { bpm } => write!(f, "曲速必须大于零且为有限数值：{bpm:.2}"),
            Self::InvalidClipBounds { source_frames } => {
                write!(f, "音频片段有效采样帧数必须大于零：{source_frames}")
            }
            Self::InvalidMarkerRange { frame, limit } => {
                write!(f, "锚点帧位置 {frame} 超出有效上限 {limit}")
            }
            Self::NonFiniteParameter { field } => write!(f, "参数包含非有限数值：{field}"),
            Self::OutOfRangeRatio {
                ratio,
                min_ratio,
                max_ratio,
            } => write!(
                f,
                "局部拉伸倍率 {ratio:.4} 超出允许范围 [{min_ratio:.4}, {max_ratio:.4}]"
            ),
            Self::InvalidRatioBounds {
                min_ratio,
                max_ratio,
            } => write!(
                f,
                "拉伸倍率上下限无效：最小值 {min_ratio:.4}，最大值 {max_ratio:.4}"
            ),
            Self::MarkerLocked { marker_id } => {
                write!(f, "拉伸锚点 {marker_id} 已锁定或冻结，无法移动或删除")
            }
            Self::BoundaryAnchorProtected { marker_id } => {
                write!(f, "片段边界锚点 {marker_id} 受保护，无法删除")
            }
            Self::MonotonicOrderViolated { marker_id } => {
                write!(f, "拉伸锚点 {marker_id} 破坏单调递增顺序")
            }
            Self::DuplicateSourcePosition { source_frame } => {
                write!(f, "源帧位置 {source_frame} 已存在拉伸锚点")
            }
            Self::MarkerLimitExceeded { max_markers } => {
                write!(f, "拉伸锚点数量超出上限：{max_markers}")
            }
            Self::TransientLimitExceeded { max_transients } => {
                write!(f, "瞬态标记数量超出上限：{max_transients}")
            }
            Self::InvalidDetectionThreshold { threshold_db } => write!(
                f,
                "瞬态检测阈值 {threshold_db:.2} 分贝超出范围 [-60.0, 0.0]"
            ),
            Self::InvalidSensitivityRange => write!(f, "瞬态最小间隔或高通滤波频率无效"),
            Self::InvalidGridSpacing { grid_ticks } => {
                write!(f, "节拍网格步长必须大于零：{grid_ticks}")
            }
            Self::InvalidQuantizeStrength { strength } => {
                write!(f, "量化强度 {strength:.3} 超出范围 [0.0, 1.0]")
            }
            Self::EmptyStretchMap => write!(f, "弹性拉伸映射表不能为空"),
            Self::ArithmeticOverflow => write!(f, "时间轴或帧位置计算发生溢出"),
            Self::RevisionConflict { expected, actual } => {
                write!(f, "弹性编辑修订号冲突：期望 {expected}，实际 {actual}")
            }
            Self::NothingToUndo => write!(f, "撤销栈为空，没有可撤销的弹性锚点操作"),
            Self::NothingToRedo => write!(f, "重做栈为空，没有可重做的弹性锚点操作"),
            Self::FormantShiftOutOfRange { semitones } => {
                write!(
                    f,
                    "共振峰偏移 {semitones:.2} 半音超出允许范围 [-12.0, 12.0]"
                )
            }
            Self::PitchShiftOutOfRange { semitones } => {
                write!(f, "音高偏移 {semitones:.2} 半音超出允许范围 [-24.0, 24.0]")
            }
            Self::SnapRadiusExceeded { radius_frames } => {
                write!(f, "瞬态吸附半径 {radius_frames} 帧超出允许范围")
            }
            Self::TransientAlreadyLocked { transient_id } => {
                write!(f, "瞬态标记 {transient_id} 已被锁定到其他锚点")
            }
            Self::InvalidWindowBounds {
                start_frame,
                end_frame,
            } => write!(f, "区间起止帧无效：起始 {start_frame}，结束 {end_frame}"),
            Self::InvalidLinkConsistency {
                marker_id,
                transient_id,
            } => write!(
                f,
                "锚点 {marker_id} 与瞬态标记 {transient_id} 的双向关联不一致"
            ),
        }
    }
}

impl std::error::Error for ElasticStretchError {}

pub fn validate_sensitivity(
    sensitivity: &TransientDetectionSensitivity,
) -> Result<(), ElasticStretchError> {
    if !sensitivity.threshold_db.is_finite() {
        return Err(ElasticStretchError::NonFiniteParameter {
            field: "threshold_db",
        });
    }
    if !(MIN_DETECTION_THRESHOLD_DB..=MAX_DETECTION_THRESHOLD_DB)
        .contains(&sensitivity.threshold_db)
    {
        return Err(ElasticStretchError::InvalidDetectionThreshold {
            threshold_db: sensitivity.threshold_db,
        });
    }
    if !sensitivity.high_pass_hz.is_finite()
        || sensitivity.high_pass_hz < 0.0
        || sensitivity.min_gap_frames == 0
    {
        return Err(ElasticStretchError::InvalidSensitivityRange);
    }
    Ok(())
}

pub fn validate_config(config: &ElasticClipConfig) -> Result<(), ElasticStretchError> {
    if config.sample_rate_hz == 0 {
        return Err(ElasticStretchError::InvalidSampleRate {
            sample_rate_hz: config.sample_rate_hz,
        });
    }
    if config.ppq == 0 {
        return Err(ElasticStretchError::InvalidPpq { ppq: config.ppq });
    }
    if !config.bpm.is_finite() || config.bpm <= 0.0 {
        return Err(ElasticStretchError::InvalidBpm { bpm: config.bpm });
    }
    if !config.min_ratio.is_finite() {
        return Err(ElasticStretchError::NonFiniteParameter { field: "min_ratio" });
    }
    if !config.max_ratio.is_finite() {
        return Err(ElasticStretchError::NonFiniteParameter { field: "max_ratio" });
    }
    if config.min_ratio <= 0.0 || config.max_ratio <= 0.0 || config.min_ratio >= config.max_ratio {
        return Err(ElasticStretchError::InvalidRatioBounds {
            min_ratio: config.min_ratio,
            max_ratio: config.max_ratio,
        });
    }
    if !config.pitch_shift_semitones.is_finite() {
        return Err(ElasticStretchError::NonFiniteParameter {
            field: "pitch_shift_semitones",
        });
    }
    if !(MIN_PITCH_SHIFT_SEMITONES..=MAX_PITCH_SHIFT_SEMITONES)
        .contains(&config.pitch_shift_semitones)
    {
        return Err(ElasticStretchError::PitchShiftOutOfRange {
            semitones: config.pitch_shift_semitones,
        });
    }
    if !config.formant_shift_semitones.is_finite() {
        return Err(ElasticStretchError::NonFiniteParameter {
            field: "formant_shift_semitones",
        });
    }
    if !(MIN_FORMANT_SHIFT_SEMITONES..=MAX_FORMANT_SHIFT_SEMITONES)
        .contains(&config.formant_shift_semitones)
    {
        return Err(ElasticStretchError::FormantShiftOutOfRange {
            semitones: config.formant_shift_semitones,
        });
    }
    if !config.preserve_transient_attack_ms.is_finite() || config.preserve_transient_attack_ms < 0.0
    {
        return Err(ElasticStretchError::NonFiniteParameter {
            field: "preserve_transient_attack_ms",
        });
    }
    if config.snap_radius_frames > DEFAULT_MAX_SNAP_RADIUS_FRAMES {
        return Err(ElasticStretchError::SnapRadiusExceeded {
            radius_frames: config.snap_radius_frames,
        });
    }
    if config.max_markers < 2 {
        return Err(ElasticStretchError::MarkerLimitExceeded {
            max_markers: config.max_markers,
        });
    }
    if config.max_transients == 0 {
        return Err(ElasticStretchError::TransientLimitExceeded {
            max_transients: config.max_transients,
        });
    }
    Ok(())
}

pub fn ticks_per_frame(config: &ElasticClipConfig) -> Result<f64, ElasticStretchError> {
    validate_config(config)?;
    let ticks_per_sec = (config.bpm / 60.0) * f64::from(config.ppq);
    let ratio = ticks_per_sec / f64::from(config.sample_rate_hz);
    if !ratio.is_finite() || ratio <= 0.0 {
        return Err(ElasticStretchError::ArithmeticOverflow);
    }
    Ok(ratio)
}

pub fn frames_to_ticks(
    frames: u64,
    config: &ElasticClipConfig,
) -> Result<u64, ElasticStretchError> {
    let factor = ticks_per_frame(config)?;
    let raw = (frames as f64) * factor;
    if !raw.is_finite() || raw < 0.0 || raw > (u64::MAX as f64) {
        return Err(ElasticStretchError::ArithmeticOverflow);
    }
    Ok(raw.round() as u64)
}

pub fn ticks_to_frames(ticks: u64, config: &ElasticClipConfig) -> Result<u64, ElasticStretchError> {
    let factor = ticks_per_frame(config)?;
    let raw = (ticks as f64) / factor;
    if !raw.is_finite() || raw < 0.0 || raw > (u64::MAX as f64) {
        return Err(ElasticStretchError::ArithmeticOverflow);
    }
    Ok(raw.round() as u64)
}

fn sorted_markers(map: &ElasticClipAnchorMap) -> Vec<&StretchMarker> {
    let mut list: Vec<&StretchMarker> = map.markers.values().collect();
    list.sort_by_key(|m| (m.source_frame, m.id));
    list
}

fn compute_pair_ratio(
    source_delta: u64,
    tick_delta: u64,
    unity_ticks_per_frame: f64,
) -> Result<f64, ElasticStretchError> {
    if source_delta == 0 || tick_delta == 0 || unity_ticks_per_frame <= 0.0 {
        return Err(ElasticStretchError::ArithmeticOverflow);
    }
    let expected_ticks = (source_delta as f64) * unity_ticks_per_frame;
    if !expected_ticks.is_finite() || expected_ticks <= 0.0 {
        return Err(ElasticStretchError::ArithmeticOverflow);
    }
    let ratio = (tick_delta as f64) / expected_ticks;
    if !ratio.is_finite() || ratio <= 0.0 {
        return Err(ElasticStretchError::ArithmeticOverflow);
    }
    Ok(ratio)
}

fn snap_tick_to_grid(tick: u64, grid_ticks: u64) -> Result<u64, ElasticStretchError> {
    if grid_ticks == 0 {
        return Err(ElasticStretchError::InvalidGridSpacing { grid_ticks });
    }
    let rem = tick % grid_ticks;
    let half = grid_ticks / 2;
    if rem < half {
        Ok(tick - rem)
    } else {
        tick.checked_add(grid_ticks - rem)
            .ok_or(ElasticStretchError::ArithmeticOverflow)
    }
}

pub fn validate_anchor_map(map: &ElasticClipAnchorMap) -> Result<(), ElasticStretchError> {
    validate_config(&map.config)?;
    if map.source_frames == 0 {
        return Err(ElasticStretchError::InvalidClipBounds {
            source_frames: map.source_frames,
        });
    }
    if map.markers.is_empty() {
        return Err(ElasticStretchError::EmptyStretchMap);
    }
    if map.markers.len() > map.config.max_markers {
        return Err(ElasticStretchError::MarkerLimitExceeded {
            max_markers: map.config.max_markers,
        });
    }
    if map.transients.len() > map.config.max_transients {
        return Err(ElasticStretchError::TransientLimitExceeded {
            max_transients: map.config.max_transients,
        });
    }

    let unity = ticks_per_frame(&map.config)?;
    let mut seen_sources = BTreeSet::new();
    for marker in map.markers.values() {
        if marker.source_frame > map.source_frames {
            return Err(ElasticStretchError::InvalidMarkerRange {
                frame: marker.source_frame,
                limit: map.source_frames,
            });
        }
        if !marker.slope_factor.is_finite() || marker.slope_factor <= 0.0 {
            return Err(ElasticStretchError::NonFiniteParameter {
                field: "slope_factor",
            });
        }
        if !seen_sources.insert(marker.source_frame) {
            return Err(ElasticStretchError::DuplicateSourcePosition {
                source_frame: marker.source_frame,
            });
        }
        if let Some(tid) = marker.linked_transient_id {
            let transient =
                map.transients
                    .get(&tid)
                    .ok_or(ElasticStretchError::TransientNotFound {
                        transient_id: tid.0,
                    })?;
            if !transient.is_locked || transient.linked_marker_id != Some(marker.id) {
                return Err(ElasticStretchError::InvalidLinkConsistency {
                    marker_id: marker.id.0,
                    transient_id: tid.0,
                });
            }
        }
    }

    for transient in map.transients.values() {
        if transient.source_frame > map.source_frames {
            return Err(ElasticStretchError::InvalidMarkerRange {
                frame: transient.source_frame,
                limit: map.source_frames,
            });
        }
        if !transient.strength.is_finite() || !(0.0..=1.0).contains(&transient.strength) {
            return Err(ElasticStretchError::NonFiniteParameter { field: "strength" });
        }
        if !transient.confidence.is_finite() || !(0.0..=1.0).contains(&transient.confidence) {
            return Err(ElasticStretchError::NonFiniteParameter {
                field: "confidence",
            });
        }
        if let Some(mid) = transient.linked_marker_id {
            let marker = map
                .markers
                .get(&mid)
                .ok_or(ElasticStretchError::MarkerNotFound { marker_id: mid.0 })?;
            if marker.linked_transient_id != Some(transient.id) || !transient.is_locked {
                return Err(ElasticStretchError::InvalidLinkConsistency {
                    marker_id: mid.0,
                    transient_id: transient.id.0,
                });
            }
        }
    }

    let ordered = sorted_markers(map);
    for pair in ordered.windows(2) {
        let left = pair[0];
        let right = pair[1];
        if right.source_frame <= left.source_frame || right.timeline_tick <= left.timeline_tick {
            return Err(ElasticStretchError::MonotonicOrderViolated {
                marker_id: right.id.0,
            });
        }
        let ratio = compute_pair_ratio(
            right.source_frame - left.source_frame,
            right.timeline_tick - left.timeline_tick,
            unity,
        )?;
        if ratio < map.config.min_ratio || ratio > map.config.max_ratio {
            return Err(ElasticStretchError::OutOfRangeRatio {
                ratio,
                min_ratio: map.config.min_ratio,
                max_ratio: map.config.max_ratio,
            });
        }
    }

    Ok(())
}

impl ElasticClipAnchorMap {
    pub fn new_with_boundaries(
        clip_id: ElasticClipId,
        track_id: ElasticTrackId,
        source_frames: u64,
        timeline_origin_tick: u64,
        start_marker_id: StretchMarkerId,
        end_marker_id: StretchMarkerId,
        config: ElasticClipConfig,
    ) -> Result<Self, ElasticStretchError> {
        if start_marker_id == end_marker_id {
            return Err(ElasticStretchError::DuplicateMarker {
                marker_id: start_marker_id.0,
            });
        }
        if source_frames == 0 {
            return Err(ElasticStretchError::InvalidClipBounds { source_frames });
        }
        let duration_ticks = frames_to_ticks(source_frames, &config)?;
        let end_tick = timeline_origin_tick
            .checked_add(duration_ticks)
            .ok_or(ElasticStretchError::ArithmeticOverflow)?;
        if end_tick <= timeline_origin_tick {
            return Err(ElasticStretchError::ArithmeticOverflow);
        }

        let mut markers = BTreeMap::new();
        markers.insert(
            start_marker_id,
            StretchMarker {
                id: start_marker_id,
                source_frame: 0,
                timeline_tick: timeline_origin_tick,
                lock_mode: StretchMarkerLockMode::Unlocked,
                is_boundary: true,
                linked_transient_id: None,
                formant_preserve: true,
                slope_factor: 1.0,
            },
        );
        markers.insert(
            end_marker_id,
            StretchMarker {
                id: end_marker_id,
                source_frame: source_frames,
                timeline_tick: end_tick,
                lock_mode: StretchMarkerLockMode::Unlocked,
                is_boundary: true,
                linked_transient_id: None,
                formant_preserve: true,
                slope_factor: 1.0,
            },
        );

        let map = Self {
            clip_id,
            track_id,
            source_frames,
            timeline_origin_tick,
            config,
            markers,
            transients: BTreeMap::new(),
            revision: 0,
        };
        validate_anchor_map(&map)?;
        Ok(map)
    }

    pub fn compute_segments(&self) -> Result<Vec<StretchSegment>, ElasticStretchError> {
        validate_anchor_map(self)?;
        let unity = ticks_per_frame(&self.config)?;
        let ordered = sorted_markers(self);
        let mut segments = Vec::with_capacity(ordered.len().saturating_sub(1));
        for pair in ordered.windows(2) {
            let left = pair[0];
            let right = pair[1];
            let ratio = compute_pair_ratio(
                right.source_frame - left.source_frame,
                right.timeline_tick - left.timeline_tick,
                unity,
            )?;
            segments.push(StretchSegment {
                start_marker_id: left.id,
                end_marker_id: right.id,
                source_start_frame: left.source_frame,
                source_end_frame: right.source_frame,
                timeline_start_tick: left.timeline_tick,
                timeline_end_tick: right.timeline_tick,
                stretch_ratio: ratio,
                preserve_transient_head: left.lock_mode == StretchMarkerLockMode::TransientLocked,
            });
        }
        Ok(segments)
    }

    pub fn nearest_transient_within(
        &self,
        source_frame: u64,
        radius_frames: u64,
    ) -> Option<TransientId> {
        let mut best: Option<(u64, TransientId)> = None;
        for t in self.transients.values() {
            let dist = t.source_frame.abs_diff(source_frame);
            if dist <= radius_frames {
                match best {
                    None => best = Some((dist, t.id)),
                    Some((best_dist, best_id)) => {
                        if dist < best_dist || (dist == best_dist && t.id < best_id) {
                            best = Some((dist, t.id));
                        }
                    }
                }
            }
        }
        best.map(|(_, id)| id)
    }

    pub fn map_source_frame_to_timeline_tick(
        &self,
        source_frame: u64,
    ) -> Result<u64, ElasticStretchError> {
        if source_frame > self.source_frames {
            return Err(ElasticStretchError::InvalidMarkerRange {
                frame: source_frame,
                limit: self.source_frames,
            });
        }
        let ordered = sorted_markers(self);
        if ordered.is_empty() {
            return Err(ElasticStretchError::EmptyStretchMap);
        }
        for m in &ordered {
            if m.source_frame == source_frame {
                return Ok(m.timeline_tick);
            }
        }
        for pair in ordered.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if source_frame > left.source_frame && source_frame < right.source_frame {
                let s_span = (right.source_frame - left.source_frame) as f64;
                let t_span = (right.timeline_tick - left.timeline_tick) as f64;
                let progress = ((source_frame - left.source_frame) as f64) / s_span;
                let shaped = progress.powf(left.slope_factor);
                let interpolated = (left.timeline_tick as f64) + t_span * shaped;
                if !interpolated.is_finite() || interpolated < 0.0 {
                    return Err(ElasticStretchError::ArithmeticOverflow);
                }
                return Ok(interpolated.round() as u64);
            }
        }
        Err(ElasticStretchError::InvalidMarkerRange {
            frame: source_frame,
            limit: self.source_frames,
        })
    }

    pub fn map_timeline_tick_to_source_frame(
        &self,
        timeline_tick: u64,
    ) -> Result<u64, ElasticStretchError> {
        let ordered = sorted_markers(self);
        if ordered.is_empty() {
            return Err(ElasticStretchError::EmptyStretchMap);
        }
        for m in &ordered {
            if m.timeline_tick == timeline_tick {
                return Ok(m.source_frame);
            }
        }
        for pair in ordered.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if timeline_tick > left.timeline_tick && timeline_tick < right.timeline_tick {
                let s_span = (right.source_frame - left.source_frame) as f64;
                let t_span = (right.timeline_tick - left.timeline_tick) as f64;
                let progress = ((timeline_tick - left.timeline_tick) as f64) / t_span;
                let inv_slope = 1.0 / left.slope_factor;
                let shaped = progress.powf(inv_slope);
                let interpolated = (left.source_frame as f64) + s_span * shaped;
                if !interpolated.is_finite() || interpolated < 0.0 {
                    return Err(ElasticStretchError::ArithmeticOverflow);
                }
                return Ok(interpolated.round() as u64);
            }
        }
        Err(ElasticStretchError::InvalidMarkerRange {
            frame: timeline_tick,
            limit: ordered.last().map_or(0, |m| m.timeline_tick),
        })
    }

    pub fn detect_overstretched_segments(
        &self,
        soft_min_ratio: f64,
        soft_max_ratio: f64,
    ) -> Result<Vec<StretchSegment>, ElasticStretchError> {
        if !soft_min_ratio.is_finite()
            || !soft_max_ratio.is_finite()
            || soft_min_ratio <= 0.0
            || soft_min_ratio >= soft_max_ratio
        {
            return Err(ElasticStretchError::InvalidRatioBounds {
                min_ratio: soft_min_ratio,
                max_ratio: soft_max_ratio,
            });
        }
        let segments = self.compute_segments()?;
        Ok(segments
            .into_iter()
            .filter(|s| s.stretch_ratio < soft_min_ratio || s.stretch_ratio > soft_max_ratio)
            .collect())
    }

    pub fn audit_summary(&self) -> Result<ElasticStretchSummary, ElasticStretchError> {
        let segments = self.compute_segments()?;
        let locked_marker_count = self
            .markers
            .values()
            .filter(|m| m.lock_mode.is_immutable())
            .count();
        let locked_transient_count = self.transients.values().filter(|t| t.is_locked).count();
        let mut min_ratio = f64::INFINITY;
        let mut max_ratio = 0.0_f64;
        let mut total_ratio = 0.0_f64;
        let mut total_ticks = 0_u64;
        for seg in &segments {
            if seg.stretch_ratio < min_ratio {
                min_ratio = seg.stretch_ratio;
            }
            if seg.stretch_ratio > max_ratio {
                max_ratio = seg.stretch_ratio;
            }
            total_ratio += seg.stretch_ratio;
            total_ticks = total_ticks
                .checked_add(seg.timeline_end_tick - seg.timeline_start_tick)
                .ok_or(ElasticStretchError::ArithmeticOverflow)?;
        }
        let avg_ratio = if segments.is_empty() {
            1.0
        } else {
            total_ratio / (segments.len() as f64)
        };
        if !min_ratio.is_finite() {
            min_ratio = 1.0;
        }
        Ok(ElasticStretchSummary {
            clip_id: self.clip_id,
            marker_count: self.markers.len(),
            locked_marker_count,
            transient_count: self.transients.len(),
            locked_transient_count,
            segment_count: segments.len(),
            min_segment_ratio: min_ratio,
            max_segment_ratio: max_ratio,
            average_ratio: avg_ratio,
            total_timeline_ticks: total_ticks,
            revision: self.revision,
        })
    }

    pub fn markers_in_source_window(
        &self,
        start_frame: u64,
        end_frame: u64,
    ) -> Result<Vec<StretchMarkerId>, ElasticStretchError> {
        if start_frame > end_frame || end_frame > self.source_frames {
            return Err(ElasticStretchError::InvalidWindowBounds {
                start_frame,
                end_frame,
            });
        }
        let mut ids: Vec<StretchMarkerId> = self
            .markers
            .values()
            .filter(|m| m.source_frame >= start_frame && m.source_frame <= end_frame)
            .map(|m| m.id)
            .collect();
        ids.sort();
        Ok(ids)
    }
}

impl Default for ElasticAnchorSpecRegistry {
    fn default() -> Self {
        Self::new(DEFAULT_MAX_UNDO_DEPTH)
    }
}

impl ElasticAnchorSpecRegistry {
    pub fn new(max_undo_depth: usize) -> Self {
        Self {
            clips: BTreeMap::new(),
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_undo_depth: max_undo_depth.max(1),
        }
    }

    pub fn insert_clip(&mut self, map: ElasticClipAnchorMap) -> Result<(), ElasticStretchError> {
        validate_anchor_map(&map)?;
        if self.clips.contains_key(&map.clip_id) {
            return Err(ElasticStretchError::DuplicateClip {
                clip_id: map.clip_id.0,
            });
        }
        self.clips.insert(map.clip_id, map);
        Ok(())
    }

    pub fn get_clip(
        &self,
        clip_id: ElasticClipId,
    ) -> Result<&ElasticClipAnchorMap, ElasticStretchError> {
        self.clips
            .get(&clip_id)
            .ok_or(ElasticStretchError::ClipNotFound { clip_id: clip_id.0 })
    }

    pub fn clip_count(&self) -> usize {
        self.clips.len()
    }

    pub fn undo_len(&self) -> usize {
        self.undo_stack.len()
    }

    pub fn redo_len(&self) -> usize {
        self.redo_stack.len()
    }

    fn commit_clip_change(
        &mut self,
        label_zh: &str,
        before: ElasticClipAnchorMap,
        mut after: ElasticClipAnchorMap,
    ) -> Result<u64, ElasticStretchError> {
        validate_anchor_map(&after)?;
        after.revision = before
            .revision
            .checked_add(1)
            .ok_or(ElasticStretchError::ArithmeticOverflow)?;
        let next_rev = after.revision;
        let clip_id = after.clip_id;
        self.clips.insert(clip_id, after.clone());
        self.undo_stack.push(ElasticUndoEntry {
            label_zh: label_zh.to_string(),
            before,
            after,
        });
        if self.undo_stack.len() > self.max_undo_depth {
            let overflow = self.undo_stack.len() - self.max_undo_depth;
            self.undo_stack.drain(0..overflow);
        }
        self.redo_stack.clear();
        Ok(next_rev)
    }

    pub fn register_transient(
        &mut self,
        clip_id: ElasticClipId,
        transient: TransientCandidate,
    ) -> Result<u64, ElasticStretchError> {
        let before = self.get_clip(clip_id)?.clone();
        let mut after = before.clone();
        if after.transients.contains_key(&transient.id) {
            return Err(ElasticStretchError::DuplicateTransient {
                transient_id: transient.id.0,
            });
        }
        if after.transients.len() >= after.config.max_transients {
            return Err(ElasticStretchError::TransientLimitExceeded {
                max_transients: after.config.max_transients,
            });
        }
        after.transients.insert(transient.id, transient);
        self.commit_clip_change("注册瞬态标记", before, after)
    }

    pub fn add_marker(&mut self, request: AddMarkerRequest) -> Result<u64, ElasticStretchError> {
        let AddMarkerRequest {
            clip_id,
            expected_revision,
            marker_id,
            source_frame: raw_source_frame,
            timeline_tick: raw_timeline_tick,
            grid_ticks,
            lock_mode,
        } = request;
        let before = self.get_clip(clip_id)?.clone();
        if before.revision != expected_revision {
            return Err(ElasticStretchError::RevisionConflict {
                expected: expected_revision,
                actual: before.revision,
            });
        }
        if before.markers.contains_key(&marker_id) {
            return Err(ElasticStretchError::DuplicateMarker {
                marker_id: marker_id.0,
            });
        }
        if before.markers.len() >= before.config.max_markers {
            return Err(ElasticStretchError::MarkerLimitExceeded {
                max_markers: before.config.max_markers,
            });
        }

        let mut source_frame = raw_source_frame;
        let mut timeline_tick = raw_timeline_tick;
        let mut linked_transient = None;
        let mut after = before.clone();

        match after.config.snap_mode {
            AnchorSnapMode::Off => {}
            AnchorSnapMode::TransientOnly => {
                if let Some(tid) = after
                    .nearest_transient_within(raw_source_frame, after.config.snap_radius_frames)
                    && let Some(t) = after.transients.get_mut(&tid)
                    && !t.is_locked
                {
                    source_frame = t.source_frame;
                    t.is_locked = true;
                    t.linked_marker_id = Some(marker_id);
                    linked_transient = Some(tid);
                }
            }
            AnchorSnapMode::GridOnly => {
                if let Some(g) = grid_ticks {
                    timeline_tick = snap_tick_to_grid(raw_timeline_tick, g)?;
                }
            }
            AnchorSnapMode::TransientThenGrid => {
                if let Some(tid) = after
                    .nearest_transient_within(raw_source_frame, after.config.snap_radius_frames)
                    && let Some(t) = after.transients.get_mut(&tid)
                    && !t.is_locked
                {
                    source_frame = t.source_frame;
                    t.is_locked = true;
                    t.linked_marker_id = Some(marker_id);
                    linked_transient = Some(tid);
                } else if let Some(g) = grid_ticks {
                    timeline_tick = snap_tick_to_grid(raw_timeline_tick, g)?;
                }
            }
        }

        let effective_lock = if linked_transient.is_some() {
            StretchMarkerLockMode::TransientLocked
        } else {
            lock_mode
        };

        after.markers.insert(
            marker_id,
            StretchMarker {
                id: marker_id,
                source_frame,
                timeline_tick,
                lock_mode: effective_lock,
                is_boundary: false,
                linked_transient_id: linked_transient,
                formant_preserve: true,
                slope_factor: 1.0,
            },
        );
        self.commit_clip_change("新增弹性拉伸锚点", before, after)
    }

    pub fn move_marker(
        &mut self,
        clip_id: ElasticClipId,
        expected_revision: u64,
        marker_id: StretchMarkerId,
        new_timeline_tick: u64,
        grid_ticks: Option<u64>,
    ) -> Result<u64, ElasticStretchError> {
        let before = self.get_clip(clip_id)?.clone();
        if before.revision != expected_revision {
            return Err(ElasticStretchError::RevisionConflict {
                expected: expected_revision,
                actual: before.revision,
            });
        }
        let mut after = before.clone();
        let target_tick = if let Some(g) = grid_ticks {
            snap_tick_to_grid(new_timeline_tick, g)?
        } else {
            new_timeline_tick
        };
        let marker =
            after
                .markers
                .get_mut(&marker_id)
                .ok_or(ElasticStretchError::MarkerNotFound {
                    marker_id: marker_id.0,
                })?;
        if marker.lock_mode.is_immutable() {
            return Err(ElasticStretchError::MarkerLocked {
                marker_id: marker_id.0,
            });
        }
        marker.timeline_tick = target_tick;
        self.commit_clip_change("移动弹性拉伸锚点", before, after)
    }

    pub fn set_marker_lock_mode(
        &mut self,
        clip_id: ElasticClipId,
        marker_id: StretchMarkerId,
        lock_mode: StretchMarkerLockMode,
    ) -> Result<u64, ElasticStretchError> {
        let before = self.get_clip(clip_id)?.clone();
        let mut after = before.clone();
        let marker =
            after
                .markers
                .get_mut(&marker_id)
                .ok_or(ElasticStretchError::MarkerNotFound {
                    marker_id: marker_id.0,
                })?;
        marker.lock_mode = lock_mode;
        self.commit_clip_change("更新锚点锁定状态", before, after)
    }

    pub fn lock_transient_to_marker(
        &mut self,
        clip_id: ElasticClipId,
        marker_id: StretchMarkerId,
        transient_id: TransientId,
    ) -> Result<u64, ElasticStretchError> {
        let before = self.get_clip(clip_id)?.clone();
        let mut after = before.clone();
        let transient_frame = {
            let transient = after.transients.get(&transient_id).ok_or(
                ElasticStretchError::TransientNotFound {
                    transient_id: transient_id.0,
                },
            )?;
            if transient.is_locked && transient.linked_marker_id != Some(marker_id) {
                return Err(ElasticStretchError::TransientAlreadyLocked {
                    transient_id: transient_id.0,
                });
            }
            transient.source_frame
        };
        let prev_tid = {
            let marker =
                after
                    .markers
                    .get(&marker_id)
                    .ok_or(ElasticStretchError::MarkerNotFound {
                        marker_id: marker_id.0,
                    })?;
            if marker.is_boundary && marker.source_frame != transient_frame {
                return Err(ElasticStretchError::BoundaryAnchorProtected {
                    marker_id: marker_id.0,
                });
            }
            marker.linked_transient_id
        };
        if let Some(old_tid) = prev_tid
            && old_tid != transient_id
            && let Some(old_t) = after.transients.get_mut(&old_tid)
        {
            old_t.is_locked = false;
            old_t.linked_marker_id = None;
        }
        if let Some(t) = after.transients.get_mut(&transient_id) {
            t.is_locked = true;
            t.linked_marker_id = Some(marker_id);
        }
        if let Some(m) = after.markers.get_mut(&marker_id) {
            m.source_frame = transient_frame;
            m.linked_transient_id = Some(transient_id);
            m.lock_mode = StretchMarkerLockMode::TransientLocked;
        }
        self.commit_clip_change("锁定瞬态到弹性锚点", before, after)
    }

    pub fn unlock_transient(
        &mut self,
        clip_id: ElasticClipId,
        marker_id: StretchMarkerId,
    ) -> Result<u64, ElasticStretchError> {
        let before = self.get_clip(clip_id)?.clone();
        let mut after = before.clone();
        let tid =
            {
                let marker = after.markers.get_mut(&marker_id).ok_or(
                    ElasticStretchError::MarkerNotFound {
                        marker_id: marker_id.0,
                    },
                )?;
                let old = marker.linked_transient_id.take();
                if marker.lock_mode == StretchMarkerLockMode::TransientLocked {
                    marker.lock_mode = StretchMarkerLockMode::Unlocked;
                }
                old
            };
        if let Some(t_id) = tid
            && let Some(t) = after.transients.get_mut(&t_id)
        {
            t.is_locked = false;
            t.linked_marker_id = None;
        }
        self.commit_clip_change("解除瞬态锚点锁定", before, after)
    }

    pub fn remove_marker(
        &mut self,
        clip_id: ElasticClipId,
        marker_id: StretchMarkerId,
    ) -> Result<u64, ElasticStretchError> {
        let before = self.get_clip(clip_id)?.clone();
        let mut after = before.clone();
        let removed = after
            .markers
            .get(&marker_id)
            .ok_or(ElasticStretchError::MarkerNotFound {
                marker_id: marker_id.0,
            })?
            .clone();
        if removed.is_boundary {
            return Err(ElasticStretchError::BoundaryAnchorProtected {
                marker_id: marker_id.0,
            });
        }
        if removed.lock_mode.is_immutable() {
            return Err(ElasticStretchError::MarkerLocked {
                marker_id: marker_id.0,
            });
        }
        after.markers.remove(&marker_id);
        if let Some(tid) = removed.linked_transient_id
            && let Some(t) = after.transients.get_mut(&tid)
        {
            t.is_locked = false;
            t.linked_marker_id = None;
        }
        self.commit_clip_change("删除弹性拉伸锚点", before, after)
    }

    pub fn quantize_markers_to_grid(
        &mut self,
        clip_id: ElasticClipId,
        grid_ticks: u64,
        strength: f64,
    ) -> Result<usize, ElasticStretchError> {
        if grid_ticks == 0 {
            return Err(ElasticStretchError::InvalidGridSpacing { grid_ticks });
        }
        if !strength.is_finite() || !(0.0..=1.0).contains(&strength) {
            return Err(ElasticStretchError::InvalidQuantizeStrength { strength });
        }
        let before = self.get_clip(clip_id)?.clone();
        let mut after = before.clone();
        let mut adjusted = 0_usize;
        for marker in after.markers.values_mut() {
            if marker.is_boundary || marker.lock_mode.is_immutable() {
                continue;
            }
            let target = snap_tick_to_grid(marker.timeline_tick, grid_ticks)?;
            let delta = (target as f64) - (marker.timeline_tick as f64);
            let next_tick = ((marker.timeline_tick as f64) + delta * strength).round() as u64;
            if next_tick != marker.timeline_tick {
                marker.timeline_tick = next_tick;
                adjusted += 1;
            }
        }
        if adjusted > 0 {
            self.commit_clip_change("量化弹性锚点到网格", before, after)?;
        }
        Ok(adjusted)
    }

    pub fn reset_clip_to_unity(
        &mut self,
        clip_id: ElasticClipId,
    ) -> Result<u64, ElasticStretchError> {
        let before = self.get_clip(clip_id)?.clone();
        let mut after = before.clone();
        let origin = after.timeline_origin_tick;
        let cfg = after.config.clone();
        for marker in after.markers.values_mut() {
            if marker.lock_mode.is_immutable() {
                continue;
            }
            let unity_offset = frames_to_ticks(marker.source_frame, &cfg)?;
            marker.timeline_tick = origin
                .checked_add(unity_offset)
                .ok_or(ElasticStretchError::ArithmeticOverflow)?;
        }
        self.commit_clip_change("重置片段拉伸为原始倍率", before, after)
    }

    pub fn undo(&mut self) -> Result<String, ElasticStretchError> {
        let entry = self
            .undo_stack
            .pop()
            .ok_or(ElasticStretchError::NothingToUndo)?;
        self.clips
            .insert(entry.before.clip_id, entry.before.clone());
        let label = entry.label_zh.clone();
        self.redo_stack.push(entry);
        Ok(label)
    }

    pub fn redo(&mut self) -> Result<String, ElasticStretchError> {
        let entry = self
            .redo_stack
            .pop()
            .ok_or(ElasticStretchError::NothingToRedo)?;
        self.clips.insert(entry.after.clip_id, entry.after.clone());
        let label = entry.label_zh.clone();
        self.undo_stack.push(entry);
        Ok(label)
    }
}

#[cfg(test)]
mod tests;
