use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum GraceNoteSpecError {
    EmptyCluster,
    ClusterTooLarge {
        count: usize,
        max: usize,
    },
    DuplicateGraceId {
        grace_id: u64,
    },
    InvalidHostDuration {
        ticks: u64,
    },
    InvalidTempoBpm {
        bpm: f64,
    },
    InvalidPpq {
        ppq: u32,
    },
    InvalidStealRatio {
        ratio: f64,
    },
    InvalidAcciaccaturaMs {
        ms: f64,
    },
    InvalidStaffScale {
        staff_space_mm: f64,
    },
    InvalidNoteheadScale {
        scale: f64,
    },
    InvalidSlashThickness {
        thickness: f64,
    },
    InsufficientStealBudget {
        needed_ticks: u64,
        available_ticks: u64,
    },
    PreviousNoteRequired,
    UnknownGraceId {
        grace_id: u64,
    },
    InvalidBarTicks {
        ticks: u64,
    },
    InvalidBeatAnchor {
        anchor_tick: u64,
        bar_ticks: u64,
    },
    InvalidSlashAngle {
        angle_deg: f64,
    },
}

impl fmt::Display for GraceNoteSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyCluster => write!(f, "倚音簇至少需要包含一个倚音音符"),
            Self::ClusterTooLarge { count, max } => {
                write!(f, "倚音簇音符数量 {} 超出上限 {}", count, max)
            }
            Self::DuplicateGraceId { grace_id } => {
                write!(f, "存在重复的倚音标识：{}", grace_id)
            }
            Self::InvalidHostDuration { ticks } => {
                write!(f, "主音时值无效：{}（必须大于 0）", ticks)
            }
            Self::InvalidTempoBpm { bpm } => {
                write!(f, "速度值无效：{}（必须为 10.0 至 400.0 的有限值）", bpm)
            }
            Self::InvalidPpq { ppq } => {
                write!(f, "每拍刻度数无效：{}（必须大于 0）", ppq)
            }
            Self::InvalidStealRatio { ratio } => {
                write!(
                    f,
                    "借用时值比例无效：{}（必须位于 0.05 至 0.85 之间）",
                    ratio
                )
            }
            Self::InvalidAcciaccaturaMs { ms } => {
                write!(
                    f,
                    "短倚音演奏时长无效：{} 毫秒（必须为 5.0 至 250.0 的有限值）",
                    ms
                )
            }
            Self::InvalidStaffScale { staff_space_mm } => {
                write!(
                    f,
                    "谱线间距无效：{} 毫米（必须为 0.8 至 3.5 的有限值）",
                    staff_space_mm
                )
            }
            Self::InvalidNoteheadScale { scale } => {
                write!(
                    f,
                    "倚音符头缩放比无效：{}（必须为 0.45 至 0.85 的有限值）",
                    scale
                )
            }
            Self::InvalidSlashThickness { thickness } => {
                write!(
                    f,
                    "斜线线宽无效：{}（必须为 0.05 至 0.35 谱线距）",
                    thickness
                )
            }
            Self::InsufficientStealBudget {
                needed_ticks,
                available_ticks,
            } => {
                write!(
                    f,
                    "可借用时值不足：需要 {} 刻度，可用 {} 刻度",
                    needed_ticks, available_ticks
                )
            }
            Self::PreviousNoteRequired => {
                write!(f, "前置借用模式要求提供有效的上一音符时值")
            }
            Self::UnknownGraceId { grace_id } => {
                write!(f, "未找到指定倚音标识：{}", grace_id)
            }
            Self::InvalidBarTicks { ticks } => {
                write!(f, "小节总刻度数无效：{}（必须大于 0）", ticks)
            }
            Self::InvalidBeatAnchor {
                anchor_tick,
                bar_ticks,
            } => {
                write!(
                    f,
                    "锚点位置 {} 超出小节范围 [0, {})",
                    anchor_tick, bar_ticks
                )
            }
            Self::InvalidSlashAngle { angle_deg } => {
                write!(f, "斜线倾角无效：{}（必须位于 15.0 至 75.0 度）", angle_deg)
            }
        }
    }
}

impl Error for GraceNoteSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GraceNoteKind {
    Acciaccatura,
    Appoggiatura,
    MultipleGrace,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum StealTimeSource {
    CurrentHost,
    PreviousNote,
    SplitBalanced,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GraceAccidental {
    None,
    Natural,
    Sharp,
    Flat,
    DoubleSharp,
    DoubleFlat,
}

impl GraceAccidental {
    pub fn width_sp(self, notehead_scale: f64) -> f64 {
        let base = match self {
            Self::None => 0.0,
            Self::Natural => 0.68,
            Self::Sharp => 0.92,
            Self::Flat => 0.80,
            Self::DoubleSharp => 0.96,
            Self::DoubleFlat => 1.38,
        };
        base * notehead_scale
    }

    pub fn has_symbol(self) -> bool {
        !matches!(self, Self::None)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GraceStemDirection {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GraceSlashStyle {
    None,
    SingleStemSlash,
    BeamedFirstStemSlash,
    FullBeamSlash,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GraceSlurPlacement {
    Below,
    Above,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GraceWrittenValue {
    Eighth,
    Sixteenth,
    ThirtySecond,
}

impl GraceWrittenValue {
    pub fn beam_count(self) -> u8 {
        match self {
            Self::Eighth => 1,
            Self::Sixteenth => 2,
            Self::ThirtySecond => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GraceNoteInput {
    pub grace_id: u64,
    pub pitch_midi: u8,
    pub staff_step: i16,
    pub accidental: GraceAccidental,
    pub written_value: GraceWrittenValue,
    pub velocity: u8,
    pub tie_to_host: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GraceHostContext {
    pub host_note_id: u64,
    pub bar_index: u32,
    pub anchor_tick: u64,
    pub bar_ticks: u64,
    pub host_duration_ticks: u64,
    pub host_pitch_midi: u8,
    pub host_staff_step: i16,
    pub host_has_accidental: bool,
    pub host_accidental_width_sp: f64,
    pub host_stem_up: bool,
    pub previous_note_id: Option<u64>,
    pub previous_duration_ticks: Option<u64>,
    pub previous_right_edge_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GraceNotePolicy {
    pub ppq: u32,
    pub tempo_bpm: f64,
    pub staff_space_mm: f64,
    pub acciaccatura_ms_per_note: f64,
    pub appoggiatura_ratio: f64,
    pub appoggiatura_dotted_ratio: f64,
    pub max_steal_ratio: f64,
    pub notehead_scale: f64,
    pub stem_length_sp: f64,
    pub beam_thickness_sp: f64,
    pub beam_gap_sp: f64,
    pub slash_thickness_sp: f64,
    pub slash_angle_deg: f64,
    pub slash_overhang_sp: f64,
    pub min_grace_gap_sp: f64,
    pub min_host_gap_sp: f64,
    pub accidental_clearance_sp: f64,
    pub previous_clearance_sp: f64,
    pub max_cluster_size: usize,
    pub host_is_dotted: bool,
}

impl Default for GraceNotePolicy {
    fn default() -> Self {
        Self {
            ppq: 960,
            tempo_bpm: 120.0,
            staff_space_mm: 1.75,
            acciaccatura_ms_per_note: 45.0,
            appoggiatura_ratio: 0.5,
            appoggiatura_dotted_ratio: 2.0 / 3.0,
            max_steal_ratio: 0.75,
            notehead_scale: 0.65,
            stem_length_sp: 2.5,
            beam_thickness_sp: 0.34,
            beam_gap_sp: 0.42,
            slash_thickness_sp: 0.14,
            slash_angle_deg: 35.0,
            slash_overhang_sp: 0.45,
            min_grace_gap_sp: 0.55,
            min_host_gap_sp: 0.75,
            accidental_clearance_sp: 0.35,
            previous_clearance_sp: 0.50,
            max_cluster_size: 8,
            host_is_dotted: false,
        }
    }
}

impl GraceNotePolicy {
    pub fn validate(&self) -> Result<(), GraceNoteSpecError> {
        if self.ppq == 0 {
            return Err(GraceNoteSpecError::InvalidPpq { ppq: self.ppq });
        }
        if !self.tempo_bpm.is_finite() || !(10.0..=400.0).contains(&self.tempo_bpm) {
            return Err(GraceNoteSpecError::InvalidTempoBpm {
                bpm: self.tempo_bpm,
            });
        }
        if !self.acciaccatura_ms_per_note.is_finite()
            || !(5.0..=250.0).contains(&self.acciaccatura_ms_per_note)
        {
            return Err(GraceNoteSpecError::InvalidAcciaccaturaMs {
                ms: self.acciaccatura_ms_per_note,
            });
        }
        if !self.appoggiatura_ratio.is_finite() || !(0.05..=0.85).contains(&self.appoggiatura_ratio)
        {
            return Err(GraceNoteSpecError::InvalidStealRatio {
                ratio: self.appoggiatura_ratio,
            });
        }
        if !self.appoggiatura_dotted_ratio.is_finite()
            || !(0.05..=0.85).contains(&self.appoggiatura_dotted_ratio)
        {
            return Err(GraceNoteSpecError::InvalidStealRatio {
                ratio: self.appoggiatura_dotted_ratio,
            });
        }
        if !self.max_steal_ratio.is_finite() || !(0.05..=0.85).contains(&self.max_steal_ratio) {
            return Err(GraceNoteSpecError::InvalidStealRatio {
                ratio: self.max_steal_ratio,
            });
        }
        if !self.staff_space_mm.is_finite() || !(0.8..=3.5).contains(&self.staff_space_mm) {
            return Err(GraceNoteSpecError::InvalidStaffScale {
                staff_space_mm: self.staff_space_mm,
            });
        }
        if !self.notehead_scale.is_finite() || !(0.45..=0.85).contains(&self.notehead_scale) {
            return Err(GraceNoteSpecError::InvalidNoteheadScale {
                scale: self.notehead_scale,
            });
        }
        if !self.slash_thickness_sp.is_finite() || !(0.05..=0.35).contains(&self.slash_thickness_sp)
        {
            return Err(GraceNoteSpecError::InvalidSlashThickness {
                thickness: self.slash_thickness_sp,
            });
        }
        if !self.slash_angle_deg.is_finite() || !(15.0..=75.0).contains(&self.slash_angle_deg) {
            return Err(GraceNoteSpecError::InvalidSlashAngle {
                angle_deg: self.slash_angle_deg,
            });
        }
        Ok(())
    }

    pub fn ticks_per_ms(&self) -> f64 {
        (f64::from(self.ppq) * self.tempo_bpm) / 60_000.0
    }

    pub fn ms_per_tick(&self) -> f64 {
        60_000.0 / (f64::from(self.ppq) * self.tempo_bpm)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScheduledGraceSlice {
    pub grace_id: u64,
    pub pitch_midi: u8,
    pub velocity: u8,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub duration_ms: f64,
    pub stolen_from_previous: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraceStealPlan {
    pub kind: GraceNoteKind,
    pub source: StealTimeSource,
    pub host_note_id: u64,
    pub previous_note_id: Option<u64>,
    pub total_stolen_ticks: u64,
    pub stolen_from_previous_ticks: u64,
    pub stolen_from_host_ticks: u64,
    pub adjusted_previous_duration_ticks: Option<u64>,
    pub adjusted_host_start_tick: u64,
    pub adjusted_host_duration_ticks: u64,
    pub slices: Vec<ScheduledGraceSlice>,
    pub conserved_ticks: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GraceSlashGeometry {
    pub style: GraceSlashStyle,
    pub x0_sp: f64,
    pub y0_sp: f64,
    pub x1_sp: f64,
    pub y1_sp: f64,
    pub thickness_sp: f64,
    pub angle_deg: f64,
    pub crosses_stem: bool,
    pub crosses_flag_or_beam: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GraceBeamGeometry {
    pub beam_count: u8,
    pub start_x_sp: f64,
    pub start_y_sp: f64,
    pub end_x_sp: f64,
    pub end_y_sp: f64,
    pub slope: f64,
    pub thickness_sp: f64,
    pub gap_sp: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GraceGlyphBox {
    pub grace_id: u64,
    pub x_min_sp: f64,
    pub x_max_sp: f64,
    pub y_min_sp: f64,
    pub y_max_sp: f64,
    pub accidental_box: Option<(f64, f64, f64, f64)>,
}

impl GraceGlyphBox {
    pub fn combined_left_sp(&self) -> f64 {
        match self.accidental_box {
            Some((left, _, _, _)) => left.min(self.x_min_sp),
            None => self.x_min_sp,
        }
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        let head_hit = self.x_min_sp < other.x_max_sp
            && self.x_max_sp > other.x_min_sp
            && self.y_min_sp < other.y_max_sp
            && self.y_max_sp > other.y_min_sp;
        if head_hit {
            return true;
        }
        if let Some((ax0, ax1, ay0, ay1)) = self.accidental_box {
            if ax0 < other.x_max_sp
                && ax1 > other.x_min_sp
                && ay0 < other.y_max_sp
                && ay1 > other.y_min_sp
            {
                return true;
            }
            if let Some((bx0, bx1, by0, by1)) = other.accidental_box
                && ax0 < bx1
                && ax1 > bx0
                && ay0 < by1
                && ay1 > by0
            {
                return true;
            }
        }
        if let Some((bx0, bx1, by0, by1)) = other.accidental_box
            && self.x_min_sp < bx1
            && self.x_max_sp > bx0
            && self.y_min_sp < by1
            && self.y_max_sp > by0
        {
            return true;
        }
        false
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GraceSlurArc {
    pub placement: GraceSlurPlacement,
    pub start_x_sp: f64,
    pub start_y_sp: f64,
    pub ctrl1_x_sp: f64,
    pub ctrl1_y_sp: f64,
    pub ctrl2_x_sp: f64,
    pub ctrl2_y_sp: f64,
    pub end_x_sp: f64,
    pub end_y_sp: f64,
    pub height_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraceEngravingLayout {
    pub kind: GraceNoteKind,
    pub host_note_id: u64,
    pub stem_direction: GraceStemDirection,
    pub glyphs: Vec<GraceGlyphBox>,
    pub beam: Option<GraceBeamGeometry>,
    pub slash: Option<GraceSlashGeometry>,
    pub slur: GraceSlurArc,
    pub total_left_extension_sp: f64,
    pub host_x_sp: f64,
    pub previous_collision_resolved: bool,
    pub accidental_collision_resolved: bool,
    pub has_overlap: bool,
    pub recommended_column_shift_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraceCollisionReport {
    pub pair_count: usize,
    pub overlapping_pairs: BTreeSet<(u64, u64)>,
    pub min_clearance_sp: f64,
    pub is_collision_free: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraceResolvedEntry {
    pub bar_index: u32,
    pub plan: GraceStealPlan,
    pub layout: GraceEngravingLayout,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct GraceNoteSpecRegistry {
    entries: BTreeMap<u64, GraceResolvedEntry>,
    bars: BTreeMap<u32, BTreeSet<u64>>,
}

fn validate_inputs(
    cluster: &[GraceNoteInput],
    host: &GraceHostContext,
    policy: &GraceNotePolicy,
) -> Result<(), GraceNoteSpecError> {
    policy.validate()?;
    if cluster.is_empty() {
        return Err(GraceNoteSpecError::EmptyCluster);
    }
    if cluster.len() > policy.max_cluster_size {
        return Err(GraceNoteSpecError::ClusterTooLarge {
            count: cluster.len(),
            max: policy.max_cluster_size,
        });
    }
    let mut seen = BTreeSet::new();
    for note in cluster {
        if !seen.insert(note.grace_id) {
            return Err(GraceNoteSpecError::DuplicateGraceId {
                grace_id: note.grace_id,
            });
        }
    }
    if host.bar_ticks == 0 {
        return Err(GraceNoteSpecError::InvalidBarTicks {
            ticks: host.bar_ticks,
        });
    }
    if host.anchor_tick >= host.bar_ticks {
        return Err(GraceNoteSpecError::InvalidBeatAnchor {
            anchor_tick: host.anchor_tick,
            bar_ticks: host.bar_ticks,
        });
    }
    if host.host_duration_ticks == 0 {
        return Err(GraceNoteSpecError::InvalidHostDuration {
            ticks: host.host_duration_ticks,
        });
    }
    Ok(())
}

fn clamp_f64(value: f64, min_val: f64, max_val: f64) -> f64 {
    if value < min_val {
        min_val
    } else if value > max_val {
        max_val
    } else {
        value
    }
}

fn desired_steal_ticks(
    kind: GraceNoteKind,
    cluster_len: usize,
    host: &GraceHostContext,
    policy: &GraceNotePolicy,
) -> u64 {
    match kind {
        GraceNoteKind::Acciaccatura | GraceNoteKind::MultipleGrace => {
            let ms_total = policy.acciaccatura_ms_per_note * (cluster_len as f64);
            let raw = (ms_total * policy.ticks_per_ms()).round();
            if raw < (cluster_len as f64) {
                cluster_len as u64
            } else {
                raw as u64
            }
        }
        GraceNoteKind::Appoggiatura => {
            let ratio = if policy.host_is_dotted {
                policy.appoggiatura_dotted_ratio
            } else {
                policy.appoggiatura_ratio
            };
            let raw = (host.host_duration_ticks as f64 * ratio).round();
            if raw < (cluster_len as f64) {
                cluster_len as u64
            } else {
                raw as u64
            }
        }
    }
}

pub fn plan_grace_steal_time(
    kind: GraceNoteKind,
    source: StealTimeSource,
    cluster: &[GraceNoteInput],
    host: &GraceHostContext,
    policy: &GraceNotePolicy,
) -> Result<GraceStealPlan, GraceNoteSpecError> {
    validate_inputs(cluster, host, policy)?;
    let count = cluster.len() as u64;
    let desired = desired_steal_ticks(kind, cluster.len(), host, policy);

    let (steal_prev, steal_host) = match source {
        StealTimeSource::CurrentHost => {
            let max_host_budget =
                ((host.host_duration_ticks as f64) * policy.max_steal_ratio).floor() as u64;
            let usable = max_host_budget.min(host.host_duration_ticks.saturating_sub(1));
            if usable < count {
                return Err(GraceNoteSpecError::InsufficientStealBudget {
                    needed_ticks: count,
                    available_ticks: usable,
                });
            }
            (0, desired.min(usable).max(count))
        }
        StealTimeSource::PreviousNote => {
            let prev_dur = host
                .previous_duration_ticks
                .ok_or(GraceNoteSpecError::PreviousNoteRequired)?;
            let max_prev_budget = ((prev_dur as f64) * policy.max_steal_ratio).floor() as u64;
            let usable = max_prev_budget
                .min(prev_dur.saturating_sub(1))
                .min(host.anchor_tick);
            if usable < count {
                return Err(GraceNoteSpecError::InsufficientStealBudget {
                    needed_ticks: count,
                    available_ticks: usable,
                });
            }
            (desired.min(usable).max(count), 0)
        }
        StealTimeSource::SplitBalanced => {
            let max_host_budget =
                ((host.host_duration_ticks as f64) * policy.max_steal_ratio).floor() as u64;
            let usable_host = max_host_budget.min(host.host_duration_ticks.saturating_sub(1));
            let usable_prev = match host.previous_duration_ticks {
                Some(prev_dur) => {
                    let cap = ((prev_dur as f64) * policy.max_steal_ratio).floor() as u64;
                    cap.min(prev_dur.saturating_sub(1)).min(host.anchor_tick)
                }
                None => 0,
            };
            let total_available = usable_host.saturating_add(usable_prev);
            if total_available < count {
                return Err(GraceNoteSpecError::InsufficientStealBudget {
                    needed_ticks: count,
                    available_ticks: total_available,
                });
            }
            let total_target = desired.min(total_available).max(count);
            let half = total_target / 2;
            let mut from_prev = half.min(usable_prev);
            let mut from_host = (total_target.saturating_sub(from_prev)).min(usable_host);
            let remaining = total_target.saturating_sub(from_prev.saturating_add(from_host));
            if remaining > 0 {
                let extra_prev = remaining.min(usable_prev.saturating_sub(from_prev));
                from_prev = from_prev.saturating_add(extra_prev);
                let still_left = remaining.saturating_sub(extra_prev);
                from_host =
                    from_host.saturating_add(still_left.min(usable_host.saturating_sub(from_host)));
            }
            (from_prev, from_host)
        }
    };

    let total_stolen = steal_prev.saturating_add(steal_host);
    let base_slice = total_stolen / count;
    let remainder = total_stolen % count;
    let ms_per_tick = policy.ms_per_tick();
    let mut cursor = host.anchor_tick.saturating_sub(steal_prev);
    let mut slices = Vec::with_capacity(cluster.len());
    for (idx, note) in cluster.iter().enumerate() {
        let extra = if (idx as u64) < remainder { 1 } else { 0 };
        let dur = base_slice.saturating_add(extra);
        let stolen_from_previous = cursor < host.anchor_tick;
        slices.push(ScheduledGraceSlice {
            grace_id: note.grace_id,
            pitch_midi: note.pitch_midi,
            velocity: note.velocity,
            start_tick: cursor,
            duration_ticks: dur,
            duration_ms: (dur as f64) * ms_per_tick,
            stolen_from_previous,
        });
        cursor = cursor.saturating_add(dur);
    }

    let adjusted_prev = host
        .previous_duration_ticks
        .map(|prev| prev.saturating_sub(steal_prev));
    let adjusted_host_start = host.anchor_tick.saturating_add(steal_host);
    let adjusted_host_dur = host.host_duration_ticks.saturating_sub(steal_host);

    let orig_sum = host
        .host_duration_ticks
        .saturating_add(host.previous_duration_ticks.unwrap_or(0));
    let grace_sum: u64 = slices.iter().map(|s| s.duration_ticks).sum();
    let new_sum = grace_sum
        .saturating_add(adjusted_host_dur)
        .saturating_add(adjusted_prev.unwrap_or(0));

    Ok(GraceStealPlan {
        kind,
        source,
        host_note_id: host.host_note_id,
        previous_note_id: host.previous_note_id,
        total_stolen_ticks: total_stolen,
        stolen_from_previous_ticks: steal_prev,
        stolen_from_host_ticks: steal_host,
        adjusted_previous_duration_ticks: adjusted_prev,
        adjusted_host_start_tick: adjusted_host_start,
        adjusted_host_duration_ticks: adjusted_host_dur,
        slices,
        conserved_ticks: orig_sum == new_sum && cursor == adjusted_host_start,
    })
}

fn compute_beam_geometry(
    cluster: &[GraceNoteInput],
    centers_x: &[f64],
    head_ys: &[f64],
    head_width: f64,
    stem_dir: GraceStemDirection,
    policy: &GraceNotePolicy,
) -> Option<GraceBeamGeometry> {
    if cluster.len() < 2 {
        return None;
    }
    let count = cluster.len();
    let max_beams = cluster
        .iter()
        .map(|n| n.written_value.beam_count())
        .max()
        .unwrap_or(1);
    let stem_offset = match stem_dir {
        GraceStemDirection::Up => head_width * 0.5,
        GraceStemDirection::Down => -head_width * 0.5,
    };
    let start_x = centers_x[0] + stem_offset;
    let end_x = centers_x[count - 1] + stem_offset;
    let dx = (end_x - start_x).max(0.01);

    let first_y = head_ys[0];
    let last_y = head_ys[count - 1];
    let raw_slope = (last_y - first_y) / dx;
    let slope = clamp_f64(raw_slope, -0.25, 0.25);

    let dir_sign = match stem_dir {
        GraceStemDirection::Up => 1.0,
        GraceStemDirection::Down => -1.0,
    };
    let mid_idx = count / 2;
    let anchor_y = first_y + dir_sign * policy.stem_length_sp;
    let mid_expected = anchor_y + slope * ((centers_x[mid_idx] + stem_offset) - start_x);
    let min_clearance = policy.stem_length_sp * 0.72;
    let needed_shift = match stem_dir {
        GraceStemDirection::Up => (head_ys[mid_idx] + min_clearance - mid_expected).max(0.0),
        GraceStemDirection::Down => (mid_expected - (head_ys[mid_idx] - min_clearance)).max(0.0),
    };
    let start_y = anchor_y + dir_sign * needed_shift;
    let end_y = start_y + slope * dx;

    Some(GraceBeamGeometry {
        beam_count: max_beams,
        start_x_sp: start_x,
        start_y_sp: start_y,
        end_x_sp: end_x,
        end_y_sp: end_y,
        slope,
        thickness_sp: policy.beam_thickness_sp,
        gap_sp: policy.beam_gap_sp,
    })
}

fn compute_slash_geometry(
    kind: GraceNoteKind,
    beam: Option<GraceBeamGeometry>,
    first_center_x: f64,
    first_head_y: f64,
    head_width: f64,
    stem_dir: GraceStemDirection,
    policy: &GraceNotePolicy,
    prefer_full_beam_slash: bool,
) -> Option<GraceSlashGeometry> {
    let style = match kind {
        GraceNoteKind::Appoggiatura => return None,
        GraceNoteKind::Acciaccatura => match beam {
            None => GraceSlashStyle::SingleStemSlash,
            Some(_) if prefer_full_beam_slash => GraceSlashStyle::FullBeamSlash,
            Some(_) => GraceSlashStyle::BeamedFirstStemSlash,
        },
        GraceNoteKind::MultipleGrace => return None,
    };
    let angle_rad = policy.slash_angle_deg.to_radians();
    let cos_a = angle_rad.cos();
    let sin_a = angle_rad.sin();
    let dir_sign = match stem_dir {
        GraceStemDirection::Up => 1.0,
        GraceStemDirection::Down => -1.0,
    };
    let stem_x = first_center_x
        + match stem_dir {
            GraceStemDirection::Up => head_width * 0.5,
            GraceStemDirection::Down => -head_width * 0.5,
        };
    let mid_y = match beam {
        Some(b) => first_head_y + (b.start_y_sp - first_head_y) * 0.68,
        None => first_head_y + dir_sign * policy.stem_length_sp * 0.65,
    };
    let half_len = policy.slash_overhang_sp
        + match style {
            GraceSlashStyle::FullBeamSlash => 0.45,
            GraceSlashStyle::BeamedFirstStemSlash => 0.25,
            GraceSlashStyle::SingleStemSlash => 0.15,
            GraceSlashStyle::None => 0.0,
        };
    Some(GraceSlashGeometry {
        style,
        x0_sp: stem_x - half_len * cos_a,
        y0_sp: mid_y - half_len * sin_a,
        x1_sp: stem_x + half_len * cos_a,
        y1_sp: mid_y + half_len * sin_a,
        thickness_sp: policy.slash_thickness_sp,
        angle_deg: policy.slash_angle_deg,
        crosses_stem: true,
        crosses_flag_or_beam: matches!(
            style,
            GraceSlashStyle::SingleStemSlash
                | GraceSlashStyle::BeamedFirstStemSlash
                | GraceSlashStyle::FullBeamSlash
        ),
    })
}

pub fn layout_grace_cluster(
    kind: GraceNoteKind,
    cluster: &[GraceNoteInput],
    host: &GraceHostContext,
    policy: &GraceNotePolicy,
    prefer_full_beam_slash: bool,
) -> Result<GraceEngravingLayout, GraceNoteSpecError> {
    validate_inputs(cluster, host, policy)?;
    let head_width = 1.18 * policy.notehead_scale;
    let head_height = 0.96 * policy.notehead_scale;
    let stem_direction = GraceStemDirection::Up;
    let host_x = 0.0;
    let host_left_edge = host_x
        - head_width * 0.5 / policy.notehead_scale
        - if host.host_has_accidental {
            host.host_accidental_width_sp + policy.accidental_clearance_sp
        } else {
            0.0
        };

    let mut glyphs = Vec::with_capacity(cluster.len());
    let mut centers_x = vec![0.0; cluster.len()];
    let mut head_ys = vec![0.0; cluster.len()];
    let mut cursor_right = host_left_edge - policy.min_host_gap_sp;
    let mut accidental_collision_resolved = false;

    for idx in (0..cluster.len()).rev() {
        let note = &cluster[idx];
        let center_x = cursor_right - head_width * 0.5;
        let center_y = f64::from(note.staff_step) * 0.5;
        let x_min = center_x - head_width * 0.5;
        let x_max = center_x + head_width * 0.5;
        let y_min = center_y - head_height * 0.5;
        let y_max = center_y + head_height * 0.5;

        let accidental_box = if note.accidental.has_symbol() {
            accidental_collision_resolved = true;
            let aw = note.accidental.width_sp(policy.notehead_scale);
            let ax_max = x_min - policy.accidental_clearance_sp;
            let ax_min = ax_max - aw;
            Some((
                ax_min,
                ax_max,
                center_y - 0.9 * policy.notehead_scale,
                center_y + 0.9 * policy.notehead_scale,
            ))
        } else {
            None
        };

        let glyph = GraceGlyphBox {
            grace_id: note.grace_id,
            x_min_sp: x_min,
            x_max_sp: x_max,
            y_min_sp: y_min,
            y_max_sp: y_max,
            accidental_box,
        };
        cursor_right = glyph.combined_left_sp() - policy.min_grace_gap_sp;
        centers_x[idx] = center_x;
        head_ys[idx] = center_y;
        glyphs.push(glyph);
    }
    glyphs.reverse();

    let raw_left_edge = glyphs
        .iter()
        .map(GraceGlyphBox::combined_left_sp)
        .fold(0.0_f64, f64::min);
    let min_allowed_left = host.previous_right_edge_sp + policy.previous_clearance_sp;
    let previous_shift = (min_allowed_left - raw_left_edge).max(0.0);
    let previous_collision_resolved = previous_shift > 0.0;
    let adjusted_host_x = host_x + previous_shift;

    if previous_shift > 0.0 {
        for glyph in &mut glyphs {
            glyph.x_min_sp += previous_shift;
            glyph.x_max_sp += previous_shift;
            if let Some((ax0, ax1, ay0, ay1)) = glyph.accidental_box {
                glyph.accidental_box = Some((ax0 + previous_shift, ax1 + previous_shift, ay0, ay1));
            }
        }
        for cx in &mut centers_x {
            *cx += previous_shift;
        }
    }

    let beam = compute_beam_geometry(
        cluster,
        &centers_x,
        &head_ys,
        head_width,
        stem_direction,
        policy,
    );
    let slash = compute_slash_geometry(
        kind,
        beam,
        centers_x[0],
        head_ys[0],
        head_width,
        stem_direction,
        policy,
        prefer_full_beam_slash,
    );

    let host_y = f64::from(host.host_staff_step) * 0.5;
    let placement = GraceSlurPlacement::Below;
    let slur_start_x = centers_x[0];
    let slur_start_y = head_ys[0] - head_height * 0.7;
    let slur_end_x = adjusted_host_x - 0.35;
    let slur_end_y = host_y - 0.55;
    let span = (slur_end_x - slur_start_x).abs();
    let height_sp = clamp_f64(0.45 + 0.08 * span, 0.55, 1.45);
    let slur = GraceSlurArc {
        placement,
        start_x_sp: slur_start_x,
        start_y_sp: slur_start_y,
        ctrl1_x_sp: slur_start_x + span * 0.32,
        ctrl1_y_sp: slur_start_y.min(slur_end_y) - height_sp,
        ctrl2_x_sp: slur_start_x + span * 0.68,
        ctrl2_y_sp: slur_start_y.min(slur_end_y) - height_sp,
        end_x_sp: slur_end_x,
        end_y_sp: slur_end_y,
        height_sp,
    };

    let mut has_overlap = false;
    for i in 0..glyphs.len() {
        for j in (i + 1)..glyphs.len() {
            if glyphs[i].overlaps(&glyphs[j]) {
                has_overlap = true;
            }
        }
    }

    let final_left = glyphs
        .iter()
        .map(GraceGlyphBox::combined_left_sp)
        .fold(adjusted_host_x, f64::min);
    let total_left_extension_sp = (adjusted_host_x - final_left).max(0.0);

    Ok(GraceEngravingLayout {
        kind,
        host_note_id: host.host_note_id,
        stem_direction,
        glyphs,
        beam,
        slash,
        slur,
        total_left_extension_sp,
        host_x_sp: adjusted_host_x,
        previous_collision_resolved,
        accidental_collision_resolved,
        has_overlap,
        recommended_column_shift_sp: previous_shift,
    })
}

pub fn check_glyph_collisions(glyphs: &[GraceGlyphBox]) -> GraceCollisionReport {
    let mut overlapping_pairs = BTreeSet::new();
    let mut min_clearance_sp = f64::INFINITY;
    let mut pair_count = 0usize;

    for i in 0..glyphs.len() {
        for j in (i + 1)..glyphs.len() {
            pair_count += 1;
            let a = &glyphs[i];
            let b = &glyphs[j];
            if a.overlaps(b) {
                let lo = a.grace_id.min(b.grace_id);
                let hi = a.grace_id.max(b.grace_id);
                overlapping_pairs.insert((lo, hi));
                min_clearance_sp = min_clearance_sp.min(0.0);
            } else {
                let dx_ab = b.combined_left_sp() - a.x_max_sp;
                let dx_ba = a.combined_left_sp() - b.x_max_sp;
                let clearance = dx_ab.max(dx_ba).max(0.0);
                min_clearance_sp = min_clearance_sp.min(clearance);
            }
        }
    }

    if pair_count == 0 {
        min_clearance_sp = 0.0;
    }

    GraceCollisionReport {
        pair_count,
        is_collision_free: overlapping_pairs.is_empty(),
        overlapping_pairs,
        min_clearance_sp,
    }
}

impl GraceNoteSpecRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(
        &mut self,
        kind: GraceNoteKind,
        source: StealTimeSource,
        cluster: &[GraceNoteInput],
        host: &GraceHostContext,
        policy: &GraceNotePolicy,
        prefer_full_beam_slash: bool,
    ) -> Result<&GraceResolvedEntry, GraceNoteSpecError> {
        let plan = plan_grace_steal_time(kind, source, cluster, host, policy)?;
        let layout = layout_grace_cluster(kind, cluster, host, policy, prefer_full_beam_slash)?;
        let bar_index = host.bar_index;
        let host_note_id = host.host_note_id;

        if let Some(old) = self.entries.remove(&host_note_id)
            && let Some(set) = self.bars.get_mut(&old.bar_index)
        {
            set.remove(&host_note_id);
        }

        self.bars.entry(bar_index).or_default().insert(host_note_id);
        self.entries.insert(
            host_note_id,
            GraceResolvedEntry {
                bar_index,
                plan,
                layout,
            },
        );
        self.entries
            .get(&host_note_id)
            .ok_or(GraceNoteSpecError::UnknownGraceId {
                grace_id: host_note_id,
            })
    }

    pub fn get(&self, host_note_id: u64) -> Option<&GraceResolvedEntry> {
        self.entries.get(&host_note_id)
    }

    pub fn remove(&mut self, host_note_id: u64) -> Option<GraceResolvedEntry> {
        let removed = self.entries.remove(&host_note_id)?;
        if let Some(set) = self.bars.get_mut(&removed.bar_index) {
            set.remove(&host_note_id);
            if set.is_empty() {
                self.bars.remove(&removed.bar_index);
            }
        }
        Some(removed)
    }

    pub fn bar_host_ids(&self, bar_index: u32) -> Vec<u64> {
        self.bars
            .get(&bar_index)
            .map(|set| set.iter().copied().collect())
            .unwrap_or_default()
    }

    pub fn len(&self) -> usize {
        self.entries.len()
    }

    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    pub fn total_stolen_ticks(&self) -> u64 {
        self.entries
            .values()
            .map(|e| e.plan.total_stolen_ticks)
            .sum()
    }

    pub fn max_left_extension_sp(&self) -> f64 {
        self.entries
            .values()
            .map(|e| e.layout.total_left_extension_sp)
            .fold(0.0_f64, f64::max)
    }

    pub fn detect_global_collisions(&self) -> GraceCollisionReport {
        let mut all_glyphs = Vec::new();
        for entry in self.entries.values() {
            all_glyphs.extend(entry.layout.glyphs.iter().copied());
        }
        check_glyph_collisions(&all_glyphs)
    }

    pub fn audit_fingerprint_fnv1a64(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let prime: u64 = 0x0100_0000_01b3;
        for (host_id, entry) in &self.entries {
            for b in host_id.to_le_bytes() {
                hash ^= u64::from(b);
                hash = hash.wrapping_mul(prime);
            }
            for b in entry.bar_index.to_le_bytes() {
                hash ^= u64::from(b);
                hash = hash.wrapping_mul(prime);
            }
            for b in entry.plan.total_stolen_ticks.to_le_bytes() {
                hash ^= u64::from(b);
                hash = hash.wrapping_mul(prime);
            }
            for b in entry.plan.adjusted_host_duration_ticks.to_le_bytes() {
                hash ^= u64::from(b);
                hash = hash.wrapping_mul(prime);
            }
            for b in entry.layout.total_left_extension_sp.to_bits().to_le_bytes() {
                hash ^= u64::from(b);
                hash = hash.wrapping_mul(prime);
            }
        }
        hash
    }

    pub fn summarize_zh(&self) -> String {
        format!(
            "已登记倚音簇 {} 组，累计借用 {} 刻度，最大左延 {:.2} 谱线距",
            self.entries.len(),
            self.total_stolen_ticks(),
            self.max_left_extension_sp()
        )
    }
}

#[cfg(test)]
mod tests;
