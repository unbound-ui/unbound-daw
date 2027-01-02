use core::f64::consts::PI;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const DEFAULT_STAFF_SPACE_MM: f64 = 1.75;
const DEFAULT_ACCIACCATURA_SCALE_BPS: u16 = 6500;
const DEFAULT_APPOGGIATURA_SCALE_BPS: u16 = 7200;
const MIN_ACCIACCATURA_SCALE_BPS: u16 = 5000;
const MAX_ACCIACCATURA_SCALE_BPS: u16 = 7800;
const MIN_APPOGGIATURA_SCALE_BPS: u16 = 5500;
const MAX_APPOGGIATURA_SCALE_BPS: u16 = 8500;
const DEFAULT_SINGLE_SLASH_ANGLE_MDEG: i32 = 38_000;
const MIN_SLASH_ANGLE_MDEG: i32 = 20_000;
const MAX_SLASH_ANGLE_MDEG: i32 = 65_000;
const DEFAULT_SLASH_THICKNESS_SP: f64 = 0.11;
const DEFAULT_SLASH_LENGTH_FACTOR: f64 = 1.85;
const DEFAULT_BEAM_THICKNESS_SP: f64 = 0.32;
const DEFAULT_BEAM_GAP_SP: f64 = 0.18;
const DEFAULT_MAX_BEAM_SLOPE: f64 = 0.25;
const DEFAULT_MIN_GRACE_GAP_SP: f64 = 0.62;
const DEFAULT_PRINCIPAL_GAP_SP: f64 = 0.75;
const DEFAULT_COMPRESSION_FLOOR_BPS: u16 = 5800;
const MIN_COMPRESSION_FLOOR_BPS: u16 = 3500;
const MAX_BPS: u16 = 10_000;
const DEFAULT_COMPRESSION_STEP_BPS: u16 = 650;
const DEFAULT_BARLINE_CLEARANCE_SP: f64 = 0.85;
const DEFAULT_ACCIACCATURA_TICK_PER_NOTE: u32 = 30;
const DEFAULT_ACCIACCATURA_MAX_BORROW_BPS: u16 = 2500;
const DEFAULT_APPOGGIATURA_STANDARD_BORROW_BPS: u16 = 5000;
const DEFAULT_APPOGGIATURA_DOTTED_BORROW_BPS: u16 = 6667;
const DEFAULT_MIN_EFFECTIVE_NOTE_TICKS: u32 = 15;
const BASE_NOTEHEAD_WIDTH_SP: f64 = 1.18;
const BASE_NOTEHEAD_HEIGHT_SP: f64 = 1.00;
const BASE_STEM_LENGTH_SP: f64 = 2.65;
const BASE_STEM_THICKNESS_SP: f64 = 0.12;
const ACCIDENTAL_NOTEHEAD_GAP_SP: f64 = 0.22;
const ACCIACCATURA_VELOCITY_SCALE_BPS: u16 = 8200;
const APPOGGIATURA_VELOCITY_SCALE_BPS: u16 = 9600;
const MAX_MIDI_PITCH: u8 = 127;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GraceNoteKind {
    Acciaccatura,
    Appoggiatura,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GraceTimingMode {
    PreBeat,
    OnBeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GraceStemDirection {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BarlineKind {
    Single,
    Double,
    RepeatStart,
    RepeatEnd,
    Final,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BarlinePlacementPolicy {
    BeforeBarline,
    AfterBarline,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum GraceAlignmentAnchor {
    RightAlignedToPrincipal,
    LeftAlignedToEarliestVoice,
    ProportionalCompressed,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GraceNoteSpecError {
    EmptyGraceGroup {
        group_id: String,
    },
    InvalidStaffSpace {
        value_text: String,
    },
    InvalidScaleRatio {
        kind_label: &'static str,
        ratio_bps: u16,
    },
    InvalidSlashAngle {
        angle_mdeg: i32,
    },
    InvalidPrincipalDuration {
        principal_ticks: u32,
    },
    InvalidNoteSubdivision {
        note_index: usize,
        subdivision: u8,
    },
    InvalidMidiPitch {
        note_index: usize,
        midi_pitch: u8,
    },
    InvalidAccidentalWidth {
        note_index: usize,
        value_text: String,
    },
    InvalidPrincipalAccidentalWidth {
        value_text: String,
    },
    InsufficientBorrowBudget {
        required_ticks: u32,
        available_ticks: u32,
    },
    DuplicateVoiceId {
        voice_id: u8,
    },
    EmptyVoiceAlignment,
    InvalidBarlineClearance {
        value_text: String,
    },
    InvalidBarlineCoordinate {
        value_text: String,
    },
    InvalidCompressionFloor {
        ratio_bps: u16,
    },
    InvalidBeamGeometryParam {
        param_label: &'static str,
        value_text: String,
    },
}

impl fmt::Display for GraceNoteSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyGraceGroup { group_id } => {
                write!(f, "倚音组「{group_id}」至少需要包含一个倚音音符")
            }
            Self::InvalidStaffSpace { value_text } => {
                write!(f, "五线谱谱线间距必须为有限正数，当前值：{value_text}")
            }
            Self::InvalidScaleRatio {
                kind_label,
                ratio_bps,
            } => {
                write!(
                    f,
                    "{kind_label}字号缩放比例超出允许范围（万分比 {ratio_bps}）"
                )
            }
            Self::InvalidSlashAngle { angle_mdeg } => {
                write!(f, "倚音斜线角度超出允许范围（毫度 {angle_mdeg}）")
            }
            Self::InvalidPrincipalDuration { principal_ticks } => {
                write!(f, "主音演奏时长必须大于零，当前刻度：{principal_ticks}")
            }
            Self::InvalidNoteSubdivision {
                note_index,
                subdivision,
            } => {
                write!(
                    f,
                    "第 {note_index} 个倚音时值分母无效：{subdivision}（仅支持 8、16、32、64）"
                )
            }
            Self::InvalidMidiPitch {
                note_index,
                midi_pitch,
            } => {
                write!(
                    f,
                    "第 {note_index} 个倚音音高超出标准范围（0 至 127）：{midi_pitch}"
                )
            }
            Self::InvalidAccidentalWidth {
                note_index,
                value_text,
            } => {
                write!(
                    f,
                    "第 {note_index} 个倚音变音记号宽度必须为非负有限数，当前值：{value_text}"
                )
            }
            Self::InvalidPrincipalAccidentalWidth { value_text } => {
                write!(f, "主音变音记号宽度必须为非负有限数，当前值：{value_text}")
            }
            Self::InsufficientBorrowBudget {
                required_ticks,
                available_ticks,
            } => {
                write!(
                    f,
                    "可借用演奏时长不足：至少需要 {required_ticks} 刻度，实际可用 {available_ticks} 刻度"
                )
            }
            Self::DuplicateVoiceId { voice_id } => {
                write!(f, "多声部倚音对齐中存在重复声部编号：{voice_id}")
            }
            Self::EmptyVoiceAlignment => {
                write!(f, "多声部倚音对齐输入列表不能为空")
            }
            Self::InvalidBarlineClearance { value_text } => {
                write!(
                    f,
                    "小节线安全避让间距必须为非负有限数，当前值：{value_text}"
                )
            }
            Self::InvalidBarlineCoordinate { value_text } => {
                write!(
                    f,
                    "小节线或主音水平坐标必须为有限数且小节线位置合法，当前值：{value_text}"
                )
            }
            Self::InvalidCompressionFloor { ratio_bps } => {
                write!(
                    f,
                    "多音群水平压缩下限必须在 3500 至 10000 万分比之间，当前值：{ratio_bps}"
                )
            }
            Self::InvalidBeamGeometryParam {
                param_label,
                value_text,
            } => {
                write!(
                    f,
                    "符梁或斜线几何参数「{param_label}」必须为有限正数，当前值：{value_text}"
                )
            }
        }
    }
}

impl Error for GraceNoteSpecError {}

#[derive(Debug, Clone, PartialEq)]
pub struct GraceNoteSpacingConfig {
    pub staff_space_mm: f64,
    pub acciaccatura_scale_bps: u16,
    pub appoggiatura_scale_bps: u16,
    pub single_flag_slash_angle_mdeg: i32,
    pub slash_stroke_thickness_sp: f64,
    pub slash_length_factor: f64,
    pub multi_note_beam_thickness_sp: f64,
    pub multi_note_beam_gap_sp: f64,
    pub max_beam_slope: f64,
    pub min_grace_note_gap_sp: f64,
    pub principal_gap_sp: f64,
    pub group_compression_floor_bps: u16,
    pub group_compression_step_bps: u16,
    pub barline_clearance_sp: f64,
    pub acciaccatura_default_tick_per_note: u32,
    pub acciaccatura_max_borrow_ratio_bps: u16,
    pub appoggiatura_standard_borrow_bps: u16,
    pub appoggiatura_dotted_borrow_bps: u16,
    pub min_effective_note_ticks: u32,
}

impl Default for GraceNoteSpacingConfig {
    fn default() -> Self {
        Self {
            staff_space_mm: DEFAULT_STAFF_SPACE_MM,
            acciaccatura_scale_bps: DEFAULT_ACCIACCATURA_SCALE_BPS,
            appoggiatura_scale_bps: DEFAULT_APPOGGIATURA_SCALE_BPS,
            single_flag_slash_angle_mdeg: DEFAULT_SINGLE_SLASH_ANGLE_MDEG,
            slash_stroke_thickness_sp: DEFAULT_SLASH_THICKNESS_SP,
            slash_length_factor: DEFAULT_SLASH_LENGTH_FACTOR,
            multi_note_beam_thickness_sp: DEFAULT_BEAM_THICKNESS_SP,
            multi_note_beam_gap_sp: DEFAULT_BEAM_GAP_SP,
            max_beam_slope: DEFAULT_MAX_BEAM_SLOPE,
            min_grace_note_gap_sp: DEFAULT_MIN_GRACE_GAP_SP,
            principal_gap_sp: DEFAULT_PRINCIPAL_GAP_SP,
            group_compression_floor_bps: DEFAULT_COMPRESSION_FLOOR_BPS,
            group_compression_step_bps: DEFAULT_COMPRESSION_STEP_BPS,
            barline_clearance_sp: DEFAULT_BARLINE_CLEARANCE_SP,
            acciaccatura_default_tick_per_note: DEFAULT_ACCIACCATURA_TICK_PER_NOTE,
            acciaccatura_max_borrow_ratio_bps: DEFAULT_ACCIACCATURA_MAX_BORROW_BPS,
            appoggiatura_standard_borrow_bps: DEFAULT_APPOGGIATURA_STANDARD_BORROW_BPS,
            appoggiatura_dotted_borrow_bps: DEFAULT_APPOGGIATURA_DOTTED_BORROW_BPS,
            min_effective_note_ticks: DEFAULT_MIN_EFFECTIVE_NOTE_TICKS,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraceNoteEntry {
    pub midi_pitch: u8,
    pub staff_step: i8,
    pub subdivision: u8,
    pub accidental_width_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BarlineContext {
    pub barline_kind: BarlineKind,
    pub barline_x_sp: f64,
    pub principal_x_sp: f64,
    pub policy: BarlinePlacementPolicy,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraceGroupInput {
    pub group_id: String,
    pub voice_id: u8,
    pub kind: GraceNoteKind,
    pub timing_mode: GraceTimingMode,
    pub stem_direction: GraceStemDirection,
    pub notes: Vec<GraceNoteEntry>,
    pub principal_onset_tick: u64,
    pub principal_duration_ticks: u32,
    pub principal_is_dotted: bool,
    pub previous_note_duration_ticks: Option<u32>,
    pub principal_accidental_width_sp: f64,
    pub adjacent_barline: Option<BarlineContext>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraceScaleProfile {
    pub kind: GraceNoteKind,
    pub scale_ratio: f64,
    pub notehead_width_sp: f64,
    pub notehead_height_sp: f64,
    pub stem_length_sp: f64,
    pub stem_thickness_sp: f64,
    pub font_size_mm: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AcciaccaturaSlashGeometry {
    pub angle_deg: f64,
    pub start_x_sp: f64,
    pub start_y_sp: f64,
    pub end_x_sp: f64,
    pub end_y_sp: f64,
    pub stroke_thickness_sp: f64,
    pub crosses_flag: bool,
    pub crosses_beam: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SecondaryBeamSegment {
    pub level: u8,
    pub start_note_index: usize,
    pub end_note_index: usize,
    pub is_partial_hook: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraceBeamGeometry {
    pub beam_count: u8,
    pub start_x_sp: f64,
    pub start_y_sp: f64,
    pub end_x_sp: f64,
    pub end_y_sp: f64,
    pub slope: f64,
    pub beam_thickness_sp: f64,
    pub beam_gap_sp: f64,
    pub secondary_beam_segments: Vec<SecondaryBeamSegment>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraceBeamAndSlashLayout {
    pub is_beamed: bool,
    pub has_slash: bool,
    pub slash_geometry: Option<AcciaccaturaSlashGeometry>,
    pub beam_geometry: Option<GraceBeamGeometry>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraceNotePlacement {
    pub note_index: usize,
    pub x_center_sp: f64,
    pub y_center_sp: f64,
    pub stem_x_sp: f64,
    pub stem_tip_y_sp: f64,
    pub accidental_x_sp: Option<f64>,
    pub effective_advance_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraceHorizontalLayout {
    pub compression_ratio: f64,
    pub note_positions: Vec<GraceNotePlacement>,
    pub total_width_sp: f64,
    pub group_left_x_sp: f64,
    pub group_right_x_sp: f64,
    pub principal_clearance_sp: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraceMidiEvent {
    pub note_index: usize,
    pub midi_pitch: u8,
    pub onset_tick: u64,
    pub duration_ticks: u32,
    pub velocity_scale_bps: u16,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GraceMidiTimingPlan {
    pub timing_mode: GraceTimingMode,
    pub borrowed_total_ticks: u32,
    pub borrowed_from_previous_ticks: u32,
    pub borrowed_from_principal_ticks: u32,
    pub adjusted_previous_duration_ticks: Option<u32>,
    pub adjusted_principal_onset_tick: u64,
    pub adjusted_principal_duration_ticks: u32,
    pub grace_events: Vec<GraceMidiEvent>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BarlineAvoidanceReport {
    pub barline_kind: BarlineKind,
    pub barline_half_width_sp: f64,
    pub effective_policy: BarlinePlacementPolicy,
    pub group_shifted_left_sp: f64,
    pub principal_shift_right_sp: f64,
    pub actual_barline_gap_sp: f64,
    pub collision_resolved: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GraceGroupSpecResult {
    pub group_id: String,
    pub voice_id: u8,
    pub scale_profile: GraceScaleProfile,
    pub horizontal: GraceHorizontalLayout,
    pub beam_and_slash: GraceBeamAndSlashLayout,
    pub midi_timing: GraceMidiTimingPlan,
    pub barline_avoidance: Option<BarlineAvoidanceReport>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AlignedVoiceGraceGroup {
    pub voice_id: u8,
    pub group_id: String,
    pub horizontal_offset_sp: f64,
    pub aligned_left_x_sp: f64,
    pub aligned_right_x_sp: f64,
    pub note_x_positions_sp: Vec<f64>,
    pub column_slots: Vec<usize>,
    pub spec: GraceGroupSpecResult,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MultiVoiceGraceAlignmentPlan {
    pub anchor: GraceAlignmentAnchor,
    pub shared_anchor_x_sp: f64,
    pub enclosing_left_x_sp: f64,
    pub enclosing_width_sp: f64,
    pub max_grace_count: usize,
    pub voice_layouts: BTreeMap<u8, AlignedVoiceGraceGroup>,
    pub vertical_collision_pairs: BTreeSet<(u8, u8)>,
    pub recommended_voice_stem_directions: BTreeMap<u8, GraceStemDirection>,
}

fn saturating_usize_to_u32(value: usize) -> u32 {
    match u32::try_from(value) {
        Ok(v) => v,
        Err(_) => u32::MAX,
    }
}

fn saturating_u64_to_u32(value: u64) -> u32 {
    match u32::try_from(value) {
        Ok(v) => v,
        Err(_) => u32::MAX,
    }
}

pub fn validate_config(config: &GraceNoteSpacingConfig) -> Result<(), GraceNoteSpecError> {
    if !config.staff_space_mm.is_finite() || config.staff_space_mm <= 0.0 {
        return Err(GraceNoteSpecError::InvalidStaffSpace {
            value_text: format!("{}", config.staff_space_mm),
        });
    }
    if !(MIN_ACCIACCATURA_SCALE_BPS..=MAX_ACCIACCATURA_SCALE_BPS)
        .contains(&config.acciaccatura_scale_bps)
    {
        return Err(GraceNoteSpecError::InvalidScaleRatio {
            kind_label: "短倚音",
            ratio_bps: config.acciaccatura_scale_bps,
        });
    }
    if !(MIN_APPOGGIATURA_SCALE_BPS..=MAX_APPOGGIATURA_SCALE_BPS)
        .contains(&config.appoggiatura_scale_bps)
    {
        return Err(GraceNoteSpecError::InvalidScaleRatio {
            kind_label: "长倚音",
            ratio_bps: config.appoggiatura_scale_bps,
        });
    }
    if !(MIN_SLASH_ANGLE_MDEG..=MAX_SLASH_ANGLE_MDEG).contains(&config.single_flag_slash_angle_mdeg)
    {
        return Err(GraceNoteSpecError::InvalidSlashAngle {
            angle_mdeg: config.single_flag_slash_angle_mdeg,
        });
    }
    if !(MIN_COMPRESSION_FLOOR_BPS..=MAX_BPS).contains(&config.group_compression_floor_bps) {
        return Err(GraceNoteSpecError::InvalidCompressionFloor {
            ratio_bps: config.group_compression_floor_bps,
        });
    }
    if !config.barline_clearance_sp.is_finite() || config.barline_clearance_sp < 0.0 {
        return Err(GraceNoteSpecError::InvalidBarlineClearance {
            value_text: format!("{}", config.barline_clearance_sp),
        });
    }
    validate_positive_param("斜线线宽", config.slash_stroke_thickness_sp)?;
    validate_positive_param("斜线长度倍率", config.slash_length_factor)?;
    validate_positive_param("符梁厚度", config.multi_note_beam_thickness_sp)?;
    validate_positive_param("符梁间距", config.multi_note_beam_gap_sp)?;
    validate_positive_param("最大符梁斜率", config.max_beam_slope)?;
    validate_positive_param("倚音最小间距", config.min_grace_note_gap_sp)?;
    validate_positive_param("主音前间距", config.principal_gap_sp)?;
    Ok(())
}

fn validate_positive_param(
    param_label: &'static str,
    value: f64,
) -> Result<(), GraceNoteSpecError> {
    if !value.is_finite() || value <= 0.0 {
        return Err(GraceNoteSpecError::InvalidBeamGeometryParam {
            param_label,
            value_text: format!("{value}"),
        });
    }
    Ok(())
}

fn validate_group_input(input: &GraceGroupInput) -> Result<(), GraceNoteSpecError> {
    if input.notes.is_empty() {
        return Err(GraceNoteSpecError::EmptyGraceGroup {
            group_id: input.group_id.clone(),
        });
    }
    if input.principal_duration_ticks == 0 {
        return Err(GraceNoteSpecError::InvalidPrincipalDuration {
            principal_ticks: input.principal_duration_ticks,
        });
    }
    if !input.principal_accidental_width_sp.is_finite() || input.principal_accidental_width_sp < 0.0
    {
        return Err(GraceNoteSpecError::InvalidPrincipalAccidentalWidth {
            value_text: format!("{}", input.principal_accidental_width_sp),
        });
    }
    for (idx, note) in input.notes.iter().enumerate() {
        if note.midi_pitch > MAX_MIDI_PITCH {
            return Err(GraceNoteSpecError::InvalidMidiPitch {
                note_index: idx,
                midi_pitch: note.midi_pitch,
            });
        }
        if !matches!(note.subdivision, 8 | 16 | 32 | 64) {
            return Err(GraceNoteSpecError::InvalidNoteSubdivision {
                note_index: idx,
                subdivision: note.subdivision,
            });
        }
        if !note.accidental_width_sp.is_finite() || note.accidental_width_sp < 0.0 {
            return Err(GraceNoteSpecError::InvalidAccidentalWidth {
                note_index: idx,
                value_text: format!("{}", note.accidental_width_sp),
            });
        }
    }
    Ok(())
}

pub fn compute_scale_profile(
    kind: GraceNoteKind,
    config: &GraceNoteSpacingConfig,
) -> Result<GraceScaleProfile, GraceNoteSpecError> {
    validate_config(config)?;
    let ratio_bps = match kind {
        GraceNoteKind::Acciaccatura => config.acciaccatura_scale_bps,
        GraceNoteKind::Appoggiatura => config.appoggiatura_scale_bps,
    };
    let scale_ratio = f64::from(ratio_bps) / f64::from(MAX_BPS);
    Ok(GraceScaleProfile {
        kind,
        scale_ratio,
        notehead_width_sp: BASE_NOTEHEAD_WIDTH_SP * scale_ratio,
        notehead_height_sp: BASE_NOTEHEAD_HEIGHT_SP * scale_ratio,
        stem_length_sp: BASE_STEM_LENGTH_SP * scale_ratio,
        stem_thickness_sp: BASE_STEM_THICKNESS_SP * scale_ratio,
        font_size_mm: config.staff_space_mm * 4.0 * scale_ratio,
    })
}

pub fn compute_group_compression_ratio(
    note_count: usize,
    config: &GraceNoteSpacingConfig,
) -> Result<f64, GraceNoteSpecError> {
    validate_config(config)?;
    if note_count <= 2 {
        return Ok(1.0);
    }
    let extra_notes = note_count.saturating_sub(2);
    let extra_u32 = saturating_usize_to_u32(extra_notes);
    let reduction = extra_u32.saturating_mul(u32::from(config.group_compression_step_bps));
    let raw_bps = u32::from(MAX_BPS).saturating_sub(reduction);
    let clamped_bps = raw_bps.max(u32::from(config.group_compression_floor_bps));
    Ok(f64::from(clamped_bps) / f64::from(MAX_BPS))
}

fn beam_level_for_subdivision(subdivision: u8) -> u8 {
    match subdivision {
        8 => 1,
        16 => 2,
        32 => 3,
        64 => 4,
        _ => 1,
    }
}

fn subdivision_weight(subdivision: u8) -> u32 {
    match subdivision {
        8 => 8,
        16 => 4,
        32 => 2,
        64 => 1,
        _ => 1,
    }
}

fn barline_half_width_sp(kind: BarlineKind) -> f64 {
    match kind {
        BarlineKind::Single => 0.08,
        BarlineKind::Double => 0.28,
        BarlineKind::Final => 0.42,
        BarlineKind::RepeatStart | BarlineKind::RepeatEnd => 0.55,
    }
}

fn build_horizontal_and_beam_layout(
    input: &GraceGroupInput,
    profile: &GraceScaleProfile,
    config: &GraceNoteSpacingConfig,
) -> Result<(GraceHorizontalLayout, GraceBeamAndSlashLayout), GraceNoteSpecError> {
    let note_count = input.notes.len();
    let compression_ratio = compute_group_compression_ratio(note_count, config)?;
    let inter_note_gap = config.min_grace_note_gap_sp * compression_ratio;
    let half_head = profile.notehead_width_sp * 0.5;
    let accidental_gap = ACCIDENTAL_NOTEHEAD_GAP_SP * profile.scale_ratio;

    let mut local_centers = Vec::with_capacity(note_count);
    let mut accidental_offsets = Vec::with_capacity(note_count);
    let mut advances = Vec::with_capacity(note_count);

    let mut cursor_x = 0.0_f64;
    for (idx, note) in input.notes.iter().enumerate() {
        let acc_x = if note.accidental_width_sp > 0.0 {
            let scaled_acc = note.accidental_width_sp * profile.scale_ratio;
            let pos = cursor_x + scaled_acc * 0.5;
            cursor_x += scaled_acc + accidental_gap;
            Some(pos)
        } else {
            None
        };
        let center_x = cursor_x + half_head;
        local_centers.push(center_x);
        accidental_offsets.push(acc_x);
        let step_advance = if idx + 1 < note_count {
            profile.notehead_width_sp + inter_note_gap
        } else {
            profile.notehead_width_sp
        };
        advances.push(step_advance);
        cursor_x += step_advance;
    }

    let total_width_sp = cursor_x;
    let principal_clearance_sp = if input.principal_accidental_width_sp > 0.0 {
        config.principal_gap_sp + input.principal_accidental_width_sp + ACCIDENTAL_NOTEHEAD_GAP_SP
    } else {
        config.principal_gap_sp
    };

    let group_right_x_sp = -principal_clearance_sp;
    let group_left_x_sp = group_right_x_sp - total_width_sp;

    let stem_sign = match input.stem_direction {
        GraceStemDirection::Up => 1.0_f64,
        GraceStemDirection::Down => -1.0_f64,
    };

    let is_beamed = note_count >= 2;
    let max_beam_count = input
        .notes
        .iter()
        .map(|n| beam_level_for_subdivision(n.subdivision))
        .max()
        .map_or(1, |v| v);

    let extra_beam_height = if is_beamed && max_beam_count > 1 {
        f64::from(max_beam_count - 1)
            * (config.multi_note_beam_thickness_sp + config.multi_note_beam_gap_sp)
    } else {
        0.0
    };
    let effective_stem_len = profile.stem_length_sp + extra_beam_height;

    let mut placements = Vec::with_capacity(note_count);
    for (idx, note) in input.notes.iter().enumerate() {
        let x_center_sp = group_left_x_sp + local_centers[idx];
        let y_center_sp = f64::from(note.staff_step) * 0.5;
        let stem_x_sp = match input.stem_direction {
            GraceStemDirection::Up => x_center_sp + half_head - profile.stem_thickness_sp * 0.5,
            GraceStemDirection::Down => x_center_sp - half_head + profile.stem_thickness_sp * 0.5,
        };
        let stem_tip_y_sp = y_center_sp + stem_sign * effective_stem_len;
        let accidental_x_sp = accidental_offsets[idx].map(|offset| group_left_x_sp + offset);
        placements.push(GraceNotePlacement {
            note_index: idx,
            x_center_sp,
            y_center_sp,
            stem_x_sp,
            stem_tip_y_sp,
            accidental_x_sp,
            effective_advance_sp: advances[idx],
        });
    }

    let beam_geometry = if is_beamed {
        let first_stem_x = placements[0].stem_x_sp;
        let last_stem_x = placements[note_count - 1].stem_x_sp;
        let first_y = placements[0].y_center_sp;
        let last_y = placements[note_count - 1].y_center_sp;
        let dx = (last_stem_x - first_stem_x).max(0.001);
        let raw_slope = (last_y - first_y) / dx;
        let slope = raw_slope.clamp(-config.max_beam_slope, config.max_beam_slope);

        let mut anchor_intercept = match input.stem_direction {
            GraceStemDirection::Up => f64::NEG_INFINITY,
            GraceStemDirection::Down => f64::INFINITY,
        };
        for placement in &placements {
            let required_y = placement.y_center_sp + stem_sign * effective_stem_len;
            let implied_intercept = required_y - slope * (placement.stem_x_sp - first_stem_x);
            match input.stem_direction {
                GraceStemDirection::Up => {
                    if implied_intercept > anchor_intercept {
                        anchor_intercept = implied_intercept;
                    }
                }
                GraceStemDirection::Down => {
                    if implied_intercept < anchor_intercept {
                        anchor_intercept = implied_intercept;
                    }
                }
            }
        }

        let start_y_sp = anchor_intercept;
        let end_y_sp = anchor_intercept + slope * (last_stem_x - first_stem_x);

        for placement in &mut placements {
            placement.stem_tip_y_sp =
                anchor_intercept + slope * (placement.stem_x_sp - first_stem_x);
        }

        let secondary_beam_segments = build_secondary_beam_segments(&input.notes, max_beam_count);

        Some(GraceBeamGeometry {
            beam_count: max_beam_count,
            start_x_sp: first_stem_x,
            start_y_sp,
            end_x_sp: last_stem_x,
            end_y_sp,
            slope,
            beam_thickness_sp: config.multi_note_beam_thickness_sp,
            beam_gap_sp: config.multi_note_beam_gap_sp,
            secondary_beam_segments,
        })
    } else {
        None
    };

    let has_slash = matches!(input.kind, GraceNoteKind::Acciaccatura);
    let slash_geometry = if has_slash {
        let base_angle_deg = f64::from(config.single_flag_slash_angle_mdeg) / 1000.0;
        let slash_len = profile.notehead_width_sp * config.slash_length_factor;
        if let Some(beam) = &beam_geometry {
            let beam_angle_deg = beam.slope.atan() * (180.0 / PI);
            let raw_angle = match input.stem_direction {
                GraceStemDirection::Up => (beam_angle_deg + 32.0).clamp(24.0, 62.0),
                GraceStemDirection::Down => (beam_angle_deg - 32.0).clamp(-62.0, -24.0),
            };
            let angle_rad = raw_angle * (PI / 180.0);
            let anchor_x = placements[0].stem_x_sp + profile.notehead_width_sp * 0.25;
            let anchor_y = placements[0].stem_tip_y_sp - stem_sign * (0.45 * profile.scale_ratio);
            let half_dx = (slash_len * 0.5) * angle_rad.cos();
            let half_dy = (slash_len * 0.5) * angle_rad.sin();
            Some(AcciaccaturaSlashGeometry {
                angle_deg: raw_angle,
                start_x_sp: anchor_x - half_dx,
                start_y_sp: anchor_y - half_dy,
                end_x_sp: anchor_x + half_dx,
                end_y_sp: anchor_y + half_dy,
                stroke_thickness_sp: config.slash_stroke_thickness_sp,
                crosses_flag: false,
                crosses_beam: true,
            })
        } else {
            let signed_angle_deg = match input.stem_direction {
                GraceStemDirection::Up => base_angle_deg,
                GraceStemDirection::Down => -base_angle_deg,
            };
            let angle_rad = signed_angle_deg * (PI / 180.0);
            let anchor_x = placements[0].stem_x_sp + profile.notehead_width_sp * 0.15;
            let anchor_y = placements[0].stem_tip_y_sp - stem_sign * (0.65 * profile.scale_ratio);
            let half_dx = (slash_len * 0.5) * angle_rad.cos();
            let half_dy = (slash_len * 0.5) * angle_rad.sin();
            Some(AcciaccaturaSlashGeometry {
                angle_deg: signed_angle_deg,
                start_x_sp: anchor_x - half_dx,
                start_y_sp: anchor_y - half_dy,
                end_x_sp: anchor_x + half_dx,
                end_y_sp: anchor_y + half_dy,
                stroke_thickness_sp: config.slash_stroke_thickness_sp,
                crosses_flag: true,
                crosses_beam: false,
            })
        }
    } else {
        None
    };

    let horizontal = GraceHorizontalLayout {
        compression_ratio,
        note_positions: placements,
        total_width_sp,
        group_left_x_sp,
        group_right_x_sp,
        principal_clearance_sp,
    };

    let beam_and_slash = GraceBeamAndSlashLayout {
        is_beamed,
        has_slash,
        slash_geometry,
        beam_geometry,
    };

    Ok((horizontal, beam_and_slash))
}

fn build_secondary_beam_segments(
    notes: &[GraceNoteEntry],
    max_beam_count: u8,
) -> Vec<SecondaryBeamSegment> {
    let mut segments = Vec::new();
    for level in 2..=max_beam_count {
        let mut run_start: Option<usize> = None;
        for (idx, note) in notes.iter().enumerate() {
            let note_level = beam_level_for_subdivision(note.subdivision);
            if note_level >= level {
                if run_start.is_none() {
                    run_start = Some(idx);
                }
            } else if let Some(start) = run_start.take() {
                let end = idx - 1;
                segments.push(SecondaryBeamSegment {
                    level,
                    start_note_index: start,
                    end_note_index: end,
                    is_partial_hook: start == end,
                });
            }
        }
        if let Some(start) = run_start {
            let end = notes.len() - 1;
            segments.push(SecondaryBeamSegment {
                level,
                start_note_index: start,
                end_note_index: end,
                is_partial_hook: start == end,
            });
        }
    }
    segments
}

pub fn allocate_grace_midi_timing(
    input: &GraceGroupInput,
    config: &GraceNoteSpacingConfig,
) -> Result<GraceMidiTimingPlan, GraceNoteSpecError> {
    validate_config(config)?;
    validate_group_input(input)?;

    let count_u32 = saturating_usize_to_u32(input.notes.len());
    let velocity_scale_bps = match input.kind {
        GraceNoteKind::Acciaccatura => ACCIACCATURA_VELOCITY_SCALE_BPS,
        GraceNoteKind::Appoggiatura => APPOGGIATURA_VELOCITY_SCALE_BPS,
    };

    match input.timing_mode {
        GraceTimingMode::PreBeat => {
            let lookback_cap = saturating_u64_to_u32(input.principal_onset_tick);
            let (available_budget, prev_duration_opt) =
                if let Some(prev_ticks) = input.previous_note_duration_ticks {
                    let ratio_cap = ((u64::from(prev_ticks)
                        * u64::from(config.acciaccatura_max_borrow_ratio_bps))
                        / u64::from(MAX_BPS)) as u32;
                    let safe_prev_cap = prev_ticks.saturating_sub(config.min_effective_note_ticks);
                    let budget = ratio_cap.min(safe_prev_cap).min(lookback_cap);
                    (budget, Some(prev_ticks))
                } else {
                    (lookback_cap, None)
                };

            if available_budget < count_u32 {
                return Err(GraceNoteSpecError::InsufficientBorrowBudget {
                    required_ticks: count_u32,
                    available_ticks: available_budget,
                });
            }

            let target_borrow = match input.kind {
                GraceNoteKind::Acciaccatura => config
                    .acciaccatura_default_tick_per_note
                    .saturating_mul(count_u32),
                GraceNoteKind::Appoggiatura => {
                    let ratio = if input.principal_is_dotted {
                        config.appoggiatura_dotted_borrow_bps
                    } else {
                        config.appoggiatura_standard_borrow_bps
                    };
                    ((u64::from(input.principal_duration_ticks) * u64::from(ratio))
                        / u64::from(MAX_BPS)) as u32
                }
            };
            let borrowed = target_borrow.clamp(count_u32, available_budget);
            let start_tick = input.principal_onset_tick - u64::from(borrowed);
            let grace_events =
                distribute_grace_ticks(&input.notes, start_tick, borrowed, velocity_scale_bps);

            Ok(GraceMidiTimingPlan {
                timing_mode: GraceTimingMode::PreBeat,
                borrowed_total_ticks: borrowed,
                borrowed_from_previous_ticks: borrowed,
                borrowed_from_principal_ticks: 0,
                adjusted_previous_duration_ticks: prev_duration_opt
                    .map(|prev| prev.saturating_sub(borrowed)),
                adjusted_principal_onset_tick: input.principal_onset_tick,
                adjusted_principal_duration_ticks: input.principal_duration_ticks,
                grace_events,
            })
        }
        GraceTimingMode::OnBeat => {
            let available_budget = input
                .principal_duration_ticks
                .saturating_sub(config.min_effective_note_ticks);
            if available_budget < count_u32 {
                return Err(GraceNoteSpecError::InsufficientBorrowBudget {
                    required_ticks: count_u32,
                    available_ticks: available_budget,
                });
            }

            let target_borrow = match input.kind {
                GraceNoteKind::Appoggiatura => {
                    let ratio = if input.principal_is_dotted {
                        config.appoggiatura_dotted_borrow_bps
                    } else {
                        config.appoggiatura_standard_borrow_bps
                    };
                    ((u64::from(input.principal_duration_ticks) * u64::from(ratio))
                        / u64::from(MAX_BPS)) as u32
                }
                GraceNoteKind::Acciaccatura => {
                    let ratio_cap = ((u64::from(input.principal_duration_ticks)
                        * u64::from(config.acciaccatura_max_borrow_ratio_bps))
                        / u64::from(MAX_BPS)) as u32;
                    config
                        .acciaccatura_default_tick_per_note
                        .saturating_mul(count_u32)
                        .min(ratio_cap.max(count_u32))
                }
            };

            let borrowed = target_borrow.clamp(count_u32, available_budget);
            let grace_events = distribute_grace_ticks(
                &input.notes,
                input.principal_onset_tick,
                borrowed,
                velocity_scale_bps,
            );

            Ok(GraceMidiTimingPlan {
                timing_mode: GraceTimingMode::OnBeat,
                borrowed_total_ticks: borrowed,
                borrowed_from_previous_ticks: 0,
                borrowed_from_principal_ticks: borrowed,
                adjusted_previous_duration_ticks: input.previous_note_duration_ticks,
                adjusted_principal_onset_tick: input.principal_onset_tick + u64::from(borrowed),
                adjusted_principal_duration_ticks: input.principal_duration_ticks - borrowed,
                grace_events,
            })
        }
    }
}

fn distribute_grace_ticks(
    notes: &[GraceNoteEntry],
    start_tick: u64,
    total_ticks: u32,
    velocity_scale_bps: u16,
) -> Vec<GraceMidiEvent> {
    let count = notes.len();
    let weights: Vec<u32> = notes
        .iter()
        .map(|n| subdivision_weight(n.subdivision))
        .collect();
    let weight_sum: u32 = weights.iter().copied().sum::<u32>().max(1);

    let count_u32 = saturating_usize_to_u32(count).max(1);
    let distributable = total_ticks.saturating_sub(count_u32);

    let mut durations = vec![1_u32; count];
    let mut assigned = count_u32;

    for (idx, weight) in weights.iter().enumerate() {
        let share =
            ((u64::from(distributable) * u64::from(*weight)) / u64::from(weight_sum)) as u32;
        durations[idx] += share;
        assigned += share;
    }

    let mut remainder = total_ticks.saturating_sub(assigned);
    let mut cursor = count;
    while remainder > 0 {
        cursor = if cursor == 0 { count - 1 } else { cursor - 1 };
        durations[cursor] += 1;
        remainder -= 1;
    }

    let mut events = Vec::with_capacity(count);
    let mut tick_cursor = start_tick;
    for (idx, note) in notes.iter().enumerate() {
        let dur = durations[idx];
        events.push(GraceMidiEvent {
            note_index: idx,
            midi_pitch: note.midi_pitch,
            onset_tick: tick_cursor,
            duration_ticks: dur,
            velocity_scale_bps,
        });
        tick_cursor += u64::from(dur);
    }
    events
}

pub fn resolve_barline_avoidance(
    group_width_sp: f64,
    principal_clearance_sp: f64,
    barline: &BarlineContext,
    config: &GraceNoteSpacingConfig,
) -> Result<BarlineAvoidanceReport, GraceNoteSpecError> {
    validate_config(config)?;
    if !barline.barline_x_sp.is_finite()
        || !barline.principal_x_sp.is_finite()
        || barline.principal_x_sp <= barline.barline_x_sp
    {
        return Err(GraceNoteSpecError::InvalidBarlineCoordinate {
            value_text: format!(
                "小节线={}，主音={}",
                barline.barline_x_sp, barline.principal_x_sp
            ),
        });
    }

    let half_w = barline_half_width_sp(barline.barline_kind);
    let barline_left = barline.barline_x_sp - half_w;
    let barline_right = barline.barline_x_sp + half_w;

    match barline.policy {
        BarlinePlacementPolicy::AfterBarline => {
            let required_left = barline_right + config.barline_clearance_sp;
            let natural_left = barline.principal_x_sp - principal_clearance_sp - group_width_sp;
            if natural_left < required_left {
                let shift_right = required_left - natural_left;
                Ok(BarlineAvoidanceReport {
                    barline_kind: barline.barline_kind,
                    barline_half_width_sp: half_w,
                    effective_policy: BarlinePlacementPolicy::AfterBarline,
                    group_shifted_left_sp: 0.0,
                    principal_shift_right_sp: shift_right,
                    actual_barline_gap_sp: config.barline_clearance_sp,
                    collision_resolved: true,
                })
            } else {
                Ok(BarlineAvoidanceReport {
                    barline_kind: barline.barline_kind,
                    barline_half_width_sp: half_w,
                    effective_policy: BarlinePlacementPolicy::AfterBarline,
                    group_shifted_left_sp: 0.0,
                    principal_shift_right_sp: 0.0,
                    actual_barline_gap_sp: natural_left - barline_right,
                    collision_resolved: false,
                })
            }
        }
        BarlinePlacementPolicy::BeforeBarline => {
            let natural_right = barline.principal_x_sp - principal_clearance_sp;
            let target_right = barline_left - config.barline_clearance_sp;
            if natural_right > target_right {
                let shift_left = natural_right - target_right;
                Ok(BarlineAvoidanceReport {
                    barline_kind: barline.barline_kind,
                    barline_half_width_sp: half_w,
                    effective_policy: BarlinePlacementPolicy::BeforeBarline,
                    group_shifted_left_sp: shift_left,
                    principal_shift_right_sp: 0.0,
                    actual_barline_gap_sp: config.barline_clearance_sp,
                    collision_resolved: true,
                })
            } else {
                Ok(BarlineAvoidanceReport {
                    barline_kind: barline.barline_kind,
                    barline_half_width_sp: half_w,
                    effective_policy: BarlinePlacementPolicy::BeforeBarline,
                    group_shifted_left_sp: 0.0,
                    principal_shift_right_sp: 0.0,
                    actual_barline_gap_sp: barline_left - natural_right,
                    collision_resolved: false,
                })
            }
        }
    }
}

pub fn evaluate_grace_group_spec(
    input: &GraceGroupInput,
    config: &GraceNoteSpacingConfig,
) -> Result<GraceGroupSpecResult, GraceNoteSpecError> {
    validate_config(config)?;
    validate_group_input(input)?;

    let scale_profile = compute_scale_profile(input.kind, config)?;
    let (horizontal, beam_and_slash) =
        build_horizontal_and_beam_layout(input, &scale_profile, config)?;
    let midi_timing = allocate_grace_midi_timing(input, config)?;

    let barline_avoidance = if let Some(barline) = &input.adjacent_barline {
        Some(resolve_barline_avoidance(
            horizontal.total_width_sp,
            horizontal.principal_clearance_sp,
            barline,
            config,
        )?)
    } else {
        None
    };

    Ok(GraceGroupSpecResult {
        group_id: input.group_id.clone(),
        voice_id: input.voice_id,
        scale_profile,
        horizontal,
        beam_and_slash,
        midi_timing,
        barline_avoidance,
    })
}

pub fn align_multi_voice_grace_groups(
    groups: &[GraceGroupInput],
    anchor: GraceAlignmentAnchor,
    config: &GraceNoteSpacingConfig,
) -> Result<MultiVoiceGraceAlignmentPlan, GraceNoteSpecError> {
    validate_config(config)?;
    if groups.is_empty() {
        return Err(GraceNoteSpecError::EmptyVoiceAlignment);
    }

    let mut seen_voices = BTreeSet::new();
    let mut evaluated = BTreeMap::new();
    let mut input_map = BTreeMap::new();

    for group in groups {
        if !seen_voices.insert(group.voice_id) {
            return Err(GraceNoteSpecError::DuplicateVoiceId {
                voice_id: group.voice_id,
            });
        }
        let spec = evaluate_grace_group_spec(group, config)?;
        evaluated.insert(group.voice_id, spec);
        input_map.insert(group.voice_id, group);
    }

    let max_grace_count = evaluated
        .values()
        .map(|s| s.horizontal.note_positions.len())
        .max()
        .map_or(1, |v| v);

    let shared_clearance_sp = evaluated
        .values()
        .map(|s| s.horizontal.principal_clearance_sp)
        .fold(0.0_f64, f64::max);

    let max_width_sp = evaluated
        .values()
        .map(|s| s.horizontal.total_width_sp)
        .fold(0.0_f64, f64::max);

    let shared_anchor_x_sp = 0.0_f64;
    let enclosing_right_x_sp = -shared_clearance_sp;
    let enclosing_left_x_sp = enclosing_right_x_sp - max_width_sp;

    let mut voice_layouts = BTreeMap::new();
    for (voice_id, spec) in evaluated {
        let len = spec.horizontal.note_positions.len();
        let (offset_sp, column_slots) = match anchor {
            GraceAlignmentAnchor::RightAlignedToPrincipal => {
                let target_right = enclosing_right_x_sp;
                let offset = target_right - spec.horizontal.group_right_x_sp;
                let start_slot = max_grace_count.saturating_sub(len);
                let slots = (start_slot..max_grace_count).collect();
                (offset, slots)
            }
            GraceAlignmentAnchor::LeftAlignedToEarliestVoice => {
                let offset = enclosing_left_x_sp - spec.horizontal.group_left_x_sp;
                let slots = (0..len).collect();
                (offset, slots)
            }
            GraceAlignmentAnchor::ProportionalCompressed => {
                let spare = (max_width_sp - spec.horizontal.total_width_sp).max(0.0);
                let target_left = enclosing_left_x_sp + spare * 0.5;
                let offset = target_left - spec.horizontal.group_left_x_sp;
                let mut slots = Vec::with_capacity(len);
                for idx in 0..len {
                    let slot = if len <= 1 {
                        max_grace_count.saturating_sub(1)
                    } else {
                        (idx * max_grace_count.saturating_sub(1)) / (len - 1)
                    };
                    slots.push(slot);
                }
                (offset, slots)
            }
        };

        let aligned_left_x_sp = spec.horizontal.group_left_x_sp + offset_sp;
        let aligned_right_x_sp = spec.horizontal.group_right_x_sp + offset_sp;
        let note_x_positions_sp: Vec<f64> = spec
            .horizontal
            .note_positions
            .iter()
            .map(|p| p.x_center_sp + offset_sp)
            .collect();

        let group_id = spec.group_id.clone();
        voice_layouts.insert(
            voice_id,
            AlignedVoiceGraceGroup {
                voice_id,
                group_id,
                horizontal_offset_sp: offset_sp,
                aligned_left_x_sp,
                aligned_right_x_sp,
                note_x_positions_sp,
                column_slots,
                spec,
            },
        );
    }

    let voice_ids: Vec<u8> = voice_layouts.keys().copied().collect();
    let mut vertical_collision_pairs = BTreeSet::new();
    for i in 0..voice_ids.len() {
        for j in (i + 1)..voice_ids.len() {
            let v1 = voice_ids[i];
            let v2 = voice_ids[j];
            if let (Some(layout1), Some(layout2), Some(in1), Some(in2)) = (
                voice_layouts.get(&v1),
                voice_layouts.get(&v2),
                input_map.get(&v1),
                input_map.get(&v2),
            ) {
                let threshold_x = layout1
                    .spec
                    .scale_profile
                    .notehead_width_sp
                    .max(layout2.spec.scale_profile.notehead_width_sp)
                    * 1.15;
                let mut collided = false;
                for (idx1, &x1) in layout1.note_x_positions_sp.iter().enumerate() {
                    let step1 = in1.notes[idx1].staff_step;
                    for (idx2, &x2) in layout2.note_x_positions_sp.iter().enumerate() {
                        let step2 = in2.notes[idx2].staff_step;
                        let step_diff = i16::from(step1) - i16::from(step2);
                        if (x1 - x2).abs() < threshold_x && step_diff.abs() <= 2 {
                            collided = true;
                            break;
                        }
                    }
                    if collided {
                        break;
                    }
                }
                if collided {
                    vertical_collision_pairs.insert((v1, v2));
                }
            }
        }
    }

    let mut recommended_voice_stem_directions = BTreeMap::new();
    if voice_ids.len() == 1 {
        let only_voice = voice_ids[0];
        if let Some(in_group) = input_map.get(&only_voice) {
            recommended_voice_stem_directions.insert(only_voice, in_group.stem_direction);
        }
    } else {
        for (order_idx, &voice_id) in voice_ids.iter().enumerate() {
            let direction = if order_idx == 0 {
                GraceStemDirection::Up
            } else {
                GraceStemDirection::Down
            };
            recommended_voice_stem_directions.insert(voice_id, direction);
        }
    }

    Ok(MultiVoiceGraceAlignmentPlan {
        anchor,
        shared_anchor_x_sp,
        enclosing_left_x_sp,
        enclosing_width_sp: max_width_sp,
        max_grace_count,
        voice_layouts,
        vertical_collision_pairs,
        recommended_voice_stem_directions,
    })
}

#[cfg(test)]
mod tests;
