use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MANIFEST_MAGIC: &str = "SCORE_GRACE_NOTE_ACCIACCATURA_SPACING_V1";
const FNV_OFFSET_BASIS: u64 = 14695981039346656037;
const FNV_PRIME: u64 = 1099511628211;
const PERMILLE_BASE: u32 = 1000;
const BPS_BASE: u32 = 10000;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GraceNoteSpecError {
    InvalidConfig(String),
    InvalidNote(String),
    InvalidGroup(String),
    DuplicateId(String),
    MissingRecord(String),
    BorrowOverflow(String),
    CollisionDetected(String),
    SlashGeometryInvalid(String),
    ManifestCorrupted(String),
}

impl fmt::Display for GraceNoteSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig(msg) => write!(f, "倚音排版配置无效：{}", msg),
            Self::InvalidNote(msg) => write!(f, "倚音音符参数无效：{}", msg),
            Self::InvalidGroup(msg) => write!(f, "倚音分组参数无效：{}", msg),
            Self::DuplicateId(msg) => write!(f, "标识符重复：{}", msg),
            Self::MissingRecord(msg) => write!(f, "未找到目标记录：{}", msg),
            Self::BorrowOverflow(msg) => write!(f, "时值借位超出允许范围：{}", msg),
            Self::CollisionDetected(msg) => write!(f, "检测到排版碰撞重叠：{}", msg),
            Self::SlashGeometryInvalid(msg) => write!(f, "符尾斜线几何无效：{}", msg),
            Self::ManifestCorrupted(msg) => write!(f, "清单完整性校验失败：{}", msg),
        }
    }
}

impl Error for GraceNoteSpecError {}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum GraceKind {
    Acciaccatura,
    Appoggiatura,
    Nachschlag,
    GraceChord,
}

impl GraceKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Acciaccatura => "短倚音",
            Self::Appoggiatura => "长倚音",
            Self::Nachschlag => "后倚音",
            Self::GraceChord => "和弦倚音",
        }
    }

    pub fn requires_slash(self) -> bool {
        matches!(self, Self::Acciaccatura)
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlashStyle {
    None,
    FlagSingle,
    BeamFirstStem,
    BeamFullGroup,
}

impl SlashStyle {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无斜线",
            Self::FlagSingle => "单符尾斜线",
            Self::BeamFirstStem => "连杠首符干斜线",
            Self::BeamFullGroup => "贯穿连杠斜线",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum StemDirection {
    Up,
    Down,
}

impl StemDirection {
    pub fn sign(self) -> i32 {
        match self {
            Self::Up => 1,
            Self::Down => -1,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Up => "符干朝上",
            Self::Down => "符干朝下",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum PlacementSide {
    BeforePrincipal,
    AfterPrincipal,
}

impl PlacementSide {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BeforePrincipal => "主音前",
            Self::AfterPrincipal => "主音后",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BorrowMode {
    BeforeBeat,
    OnBeat,
    FixedSubdivision,
    UnmeteredVisual,
}

impl BorrowMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::BeforeBeat => "拍前借位",
            Self::OnBeat => "拍上借位",
            Self::FixedSubdivision => "固定等分",
            Self::UnmeteredVisual => "纯视觉无借位",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlurCurveSide {
    BelowStem,
    AboveNotehead,
    AutoOppositeStem,
}

impl SlurCurveSide {
    pub fn resolve(self, stem: StemDirection) -> Self {
        match self {
            Self::AutoOppositeStem => match stem {
                StemDirection::Up => Self::BelowStem,
                StemDirection::Down => Self::AboveNotehead,
            },
            other => other,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum ClefContext {
    Treble,
    Bass,
    Alto,
    Tenor,
    Percussion,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum BarlineKind {
    None,
    Single,
    Double,
    RepeatStart,
    RepeatEnd,
    Final,
}

impl BarlineKind {
    pub fn width_msp(self) -> u32 {
        match self {
            Self::None => 0,
            Self::Single => 160,
            Self::Double => 560,
            Self::RepeatStart | Self::RepeatEnd => 820,
            Self::Final => 760,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum AccidentalKind {
    None,
    Natural,
    Sharp,
    Flat,
    DoubleSharp,
    DoubleFlat,
}

impl AccidentalKind {
    pub fn width_msp(self) -> u32 {
        match self {
            Self::None => 0,
            Self::Natural => 680,
            Self::Sharp => 940,
            Self::Flat => 860,
            Self::DoubleSharp => 1040,
            Self::DoubleFlat => 1360,
        }
    }

    pub fn has_glyph(self) -> bool {
        !matches!(self, Self::None)
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::None => "无",
            Self::Natural => "还原号",
            Self::Sharp => "升号",
            Self::Flat => "降号",
            Self::DoubleSharp => "重升号",
            Self::DoubleFlat => "重降号",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub enum SlashPreset {
    StandardGould,
    CompactEnsemble,
    SoloRomantic,
    BaroqueCrisp,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraceEngravingConfig {
    pub scale_permille: u32,
    pub stem_length_msp: u32,
    pub notehead_width_msp: u32,
    pub notehead_height_msp: u32,
    pub flag_width_msp: u32,
    pub slash_thickness_msp: u32,
    pub slash_angle_deg_tenths: i32,
    pub slash_overhang_start_msp: u32,
    pub slash_overhang_end_msp: u32,
    pub slash_stem_ratio_permille: u32,
    pub beam_slash_full_group: bool,
    pub inter_grace_gap_msp: u32,
    pub grace_to_principal_gap_msp: u32,
    pub accidental_clearance_msp: u32,
    pub barline_clearance_msp: u32,
    pub ledger_clearance_msp: u32,
    pub min_principal_remaining_ratio_permille: u32,
    pub max_acciaccatura_borrow_ticks: u64,
    pub max_group_size: usize,
    pub slur_side: SlurCurveSide,
    pub allow_cross_barline_slur: bool,
}

impl GraceEngravingConfig {
    pub fn standard_gould() -> Self {
        Self {
            scale_permille: 650,
            stem_length_msp: 2450,
            notehead_width_msp: 1180,
            notehead_height_msp: 1000,
            flag_width_msp: 1020,
            slash_thickness_msp: 120,
            slash_angle_deg_tenths: 450,
            slash_overhang_start_msp: 380,
            slash_overhang_end_msp: 540,
            slash_stem_ratio_permille: 620,
            beam_slash_full_group: false,
            inter_grace_gap_msp: 460,
            grace_to_principal_gap_msp: 720,
            accidental_clearance_msp: 280,
            barline_clearance_msp: 560,
            ledger_clearance_msp: 220,
            min_principal_remaining_ratio_permille: 250,
            max_acciaccatura_borrow_ticks: 120,
            max_group_size: 16,
            slur_side: SlurCurveSide::AutoOppositeStem,
            allow_cross_barline_slur: true,
        }
    }

    pub fn compact_ensemble() -> Self {
        Self {
            scale_permille: 600,
            stem_length_msp: 2200,
            notehead_width_msp: 1120,
            notehead_height_msp: 960,
            flag_width_msp: 940,
            slash_thickness_msp: 110,
            slash_angle_deg_tenths: 420,
            slash_overhang_start_msp: 320,
            slash_overhang_end_msp: 460,
            slash_stem_ratio_permille: 600,
            beam_slash_full_group: false,
            inter_grace_gap_msp: 360,
            grace_to_principal_gap_msp: 580,
            accidental_clearance_msp: 220,
            barline_clearance_msp: 440,
            ledger_clearance_msp: 180,
            min_principal_remaining_ratio_permille: 300,
            max_acciaccatura_borrow_ticks: 96,
            max_group_size: 12,
            slur_side: SlurCurveSide::AutoOppositeStem,
            allow_cross_barline_slur: true,
        }
    }

    pub fn solo_romantic() -> Self {
        Self {
            scale_permille: 700,
            stem_length_msp: 2650,
            notehead_width_msp: 1220,
            notehead_height_msp: 1020,
            flag_width_msp: 1100,
            slash_thickness_msp: 130,
            slash_angle_deg_tenths: 480,
            slash_overhang_start_msp: 420,
            slash_overhang_end_msp: 600,
            slash_stem_ratio_permille: 640,
            beam_slash_full_group: true,
            inter_grace_gap_msp: 540,
            grace_to_principal_gap_msp: 840,
            accidental_clearance_msp: 320,
            barline_clearance_msp: 640,
            ledger_clearance_msp: 260,
            min_principal_remaining_ratio_permille: 200,
            max_acciaccatura_borrow_ticks: 160,
            max_group_size: 16,
            slur_side: SlurCurveSide::AutoOppositeStem,
            allow_cross_barline_slur: true,
        }
    }

    pub fn baroque_crisp() -> Self {
        Self {
            scale_permille: 640,
            stem_length_msp: 2350,
            notehead_width_msp: 1160,
            notehead_height_msp: 980,
            flag_width_msp: 980,
            slash_thickness_msp: 115,
            slash_angle_deg_tenths: 460,
            slash_overhang_start_msp: 350,
            slash_overhang_end_msp: 500,
            slash_stem_ratio_permille: 610,
            beam_slash_full_group: false,
            inter_grace_gap_msp: 440,
            grace_to_principal_gap_msp: 680,
            accidental_clearance_msp: 260,
            barline_clearance_msp: 520,
            ledger_clearance_msp: 200,
            min_principal_remaining_ratio_permille: 250,
            max_acciaccatura_borrow_ticks: 120,
            max_group_size: 10,
            slur_side: SlurCurveSide::AutoOppositeStem,
            allow_cross_barline_slur: false,
        }
    }

    pub fn from_preset(preset: SlashPreset) -> Self {
        match preset {
            SlashPreset::StandardGould => Self::standard_gould(),
            SlashPreset::CompactEnsemble => Self::compact_ensemble(),
            SlashPreset::SoloRomantic => Self::solo_romantic(),
            SlashPreset::BaroqueCrisp => Self::baroque_crisp(),
        }
    }

    pub fn validate(&self) -> Result<(), GraceNoteSpecError> {
        if !(500..=850).contains(&self.scale_permille) {
            return Err(GraceNoteSpecError::InvalidConfig(format!(
                "倚音缩放比例 {} 超出范围 500..=850",
                self.scale_permille
            )));
        }
        if !(1500..=4000).contains(&self.stem_length_msp) {
            return Err(GraceNoteSpecError::InvalidConfig(format!(
                "符干长度 {} 超出范围 1500..=4000",
                self.stem_length_msp
            )));
        }
        if !(800..=1600).contains(&self.notehead_width_msp) {
            return Err(GraceNoteSpecError::InvalidConfig(format!(
                "符头宽度 {} 超出范围 800..=1600",
                self.notehead_width_msp
            )));
        }
        if !(700..=1400).contains(&self.notehead_height_msp) {
            return Err(GraceNoteSpecError::InvalidConfig(format!(
                "符头高度 {} 超出范围 700..=1400",
                self.notehead_height_msp
            )));
        }
        if !(500..=1800).contains(&self.flag_width_msp) {
            return Err(GraceNoteSpecError::InvalidConfig(format!(
                "符尾宽度 {} 超出范围 500..=1800",
                self.flag_width_msp
            )));
        }
        if !(60..=260).contains(&self.slash_thickness_msp) {
            return Err(GraceNoteSpecError::InvalidConfig(format!(
                "斜线粗细 {} 超出范围 60..=260",
                self.slash_thickness_msp
            )));
        }
        if !(200..=700).contains(&self.slash_angle_deg_tenths) {
            return Err(GraceNoteSpecError::InvalidConfig(format!(
                "斜线倾角 {} 超出范围 200..=700",
                self.slash_angle_deg_tenths
            )));
        }
        if !(150..=900).contains(&self.slash_overhang_start_msp)
            || !(150..=1100).contains(&self.slash_overhang_end_msp)
        {
            return Err(GraceNoteSpecError::InvalidConfig(
                "斜线外延长度超出范围".to_string(),
            ));
        }
        if !(350..=850).contains(&self.slash_stem_ratio_permille) {
            return Err(GraceNoteSpecError::InvalidConfig(format!(
                "斜线锚点比例 {} 超出范围 350..=850",
                self.slash_stem_ratio_permille
            )));
        }
        if self.inter_grace_gap_msp < 150 {
            return Err(GraceNoteSpecError::InvalidConfig(
                "连续倚音间距不得小于 150 毫谱线距".to_string(),
            ));
        }
        if self.grace_to_principal_gap_msp < 250 {
            return Err(GraceNoteSpecError::InvalidConfig(
                "倚音到主音间距不得小于 250 毫谱线距".to_string(),
            ));
        }
        if self.accidental_clearance_msp < 100 || self.barline_clearance_msp < 200 {
            return Err(GraceNoteSpecError::InvalidConfig(
                "变音记号或小节线避让间距过小".to_string(),
            ));
        }
        if !(100..=750).contains(&self.min_principal_remaining_ratio_permille) {
            return Err(GraceNoteSpecError::InvalidConfig(format!(
                "主音最小保留比例 {} 超出范围 100..=750",
                self.min_principal_remaining_ratio_permille
            )));
        }
        if self.max_acciaccatura_borrow_ticks == 0 {
            return Err(GraceNoteSpecError::InvalidConfig(
                "短倚音最大借位 tick 不得为零".to_string(),
            ));
        }
        if self.max_group_size == 0 || self.max_group_size > 32 {
            return Err(GraceNoteSpecError::InvalidConfig(format!(
                "倚音组最大音符数 {} 超出范围 1..=32",
                self.max_group_size
            )));
        }
        Ok(())
    }

    pub fn scaled_msp(&self, raw_msp: u32) -> u32 {
        ((raw_msp as u64 * self.scale_permille as u64 + 500) / PERMILLE_BASE as u64) as u32
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraceNoteInput {
    pub id: String,
    pub midi_pitch: u8,
    pub staff_step: i32,
    pub accidental: AccidentalKind,
    pub flag_count: u8,
    pub stem_direction: StemDirection,
    pub is_chord_member: bool,
    pub chord_rank: u8,
}

impl GraceNoteInput {
    pub fn validate(&self) -> Result<(), GraceNoteSpecError> {
        if self.id.trim().is_empty() {
            return Err(GraceNoteSpecError::InvalidNote(
                "倚音音符标识符不得为空".to_string(),
            ));
        }
        if self.midi_pitch > 127 {
            return Err(GraceNoteSpecError::InvalidNote(format!(
                "MIDI 音高 {} 超出 0..=127 范围",
                self.midi_pitch
            )));
        }
        if !(-20..=28).contains(&self.staff_step) {
            return Err(GraceNoteSpecError::InvalidNote(format!(
                "谱表线间位置 {} 超出 -20..=28 范围",
                self.staff_step
            )));
        }
        if !(1..=4).contains(&self.flag_count) {
            return Err(GraceNoteSpecError::InvalidNote(format!(
                "倚音符尾层数 {} 超出 1..=4 范围",
                self.flag_count
            )));
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PrincipalNoteContext {
    pub id: String,
    pub midi_pitch: u8,
    pub staff_step: i32,
    pub accidental: AccidentalKind,
    pub stem_direction: StemDirection,
    pub duration_ticks: u64,
    pub onset_ticks: u64,
    pub has_dot: bool,
    pub has_barline_before: bool,
    pub barline_kind: BarlineKind,
    pub previous_note_id: Option<String>,
    pub previous_note_onset_ticks: Option<u64>,
    pub previous_note_duration_ticks: Option<u64>,
    pub clef: ClefContext,
}

impl PrincipalNoteContext {
    pub fn validate(&self) -> Result<(), GraceNoteSpecError> {
        if self.id.trim().is_empty() {
            return Err(GraceNoteSpecError::InvalidGroup(
                "主音标识符不得为空".to_string(),
            ));
        }
        if self.midi_pitch > 127 {
            return Err(GraceNoteSpecError::InvalidGroup(format!(
                "主音 MIDI 音高 {} 超出范围",
                self.midi_pitch
            )));
        }
        if !(-20..=28).contains(&self.staff_step) {
            return Err(GraceNoteSpecError::InvalidGroup(format!(
                "主音谱表位置 {} 超出范围",
                self.staff_step
            )));
        }
        if self.duration_ticks == 0 {
            return Err(GraceNoteSpecError::InvalidGroup(
                "主音时值 tick 不得为零".to_string(),
            ));
        }
        if self.has_barline_before && matches!(self.barline_kind, BarlineKind::None) {
            return Err(GraceNoteSpecError::InvalidGroup(
                "启用前置小节线时必须指定有效的小节线类型".to_string(),
            ));
        }
        Ok(())
    }

    pub fn requires_ledger_lines(&self) -> bool {
        self.staff_step < -4 || self.staff_step > 6
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraceGroupInput {
    pub group_id: String,
    pub kind: GraceKind,
    pub placement: PlacementSide,
    pub borrow_mode: BorrowMode,
    pub beam_group: bool,
    pub notes: Vec<GraceNoteInput>,
    pub principal: PrincipalNoteContext,
    pub ppq: u32,
    pub compound_meter: bool,
}

impl GraceGroupInput {
    pub fn validate(&self, cfg: &GraceEngravingConfig) -> Result<(), GraceNoteSpecError> {
        if self.group_id.trim().is_empty() {
            return Err(GraceNoteSpecError::InvalidGroup(
                "倚音分组标识符不得为空".to_string(),
            ));
        }
        if self.notes.is_empty() {
            return Err(GraceNoteSpecError::InvalidGroup(
                "倚音分组至少需要包含一个音符".to_string(),
            ));
        }
        if self.notes.len() > cfg.max_group_size {
            return Err(GraceNoteSpecError::InvalidGroup(format!(
                "倚音组音符数 {} 超过配置上限 {}",
                self.notes.len(),
                cfg.max_group_size
            )));
        }
        if self.ppq == 0 || self.ppq > 15360 {
            return Err(GraceNoteSpecError::InvalidGroup(format!(
                "每四分音符 tick 数 {} 超出范围 1..=15360",
                self.ppq
            )));
        }
        if matches!(self.kind, GraceKind::Nachschlag)
            && matches!(self.placement, PlacementSide::BeforePrincipal)
        {
            return Err(GraceNoteSpecError::InvalidGroup(
                "后倚音必须放置在主音后".to_string(),
            ));
        }
        if matches!(self.kind, GraceKind::Appoggiatura) && self.notes.len() > 2 && self.beam_group {
            return Err(GraceNoteSpecError::InvalidGroup(
                "超过两个音符的连杠组应使用短倚音而非长倚音".to_string(),
            ));
        }
        self.principal.validate()?;
        let mut seen = BTreeSet::new();
        for note in &self.notes {
            note.validate()?;
            if !seen.insert(note.id.as_str()) {
                return Err(GraceNoteSpecError::DuplicateId(format!(
                    "倚音组内重复音符标识符：{}",
                    note.id
                )));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RectMsp {
    pub left: i32,
    pub bottom: i32,
    pub right: i32,
    pub top: i32,
}

impl RectMsp {
    pub fn width(self) -> i32 {
        self.right.saturating_sub(self.left)
    }

    pub fn height(self) -> i32 {
        self.top.saturating_sub(self.bottom)
    }

    pub fn intersects_strict(self, other: Self) -> bool {
        self.left < other.right
            && self.right > other.left
            && self.bottom < other.top
            && self.top > other.bottom
    }

    pub fn horizontal_gap_to(self, right_box: Self) -> i32 {
        right_box.left.saturating_sub(self.right)
    }

    pub fn union(self, other: Self) -> Self {
        Self {
            left: self.left.min(other.left),
            bottom: self.bottom.min(other.bottom),
            right: self.right.max(other.right),
            top: self.top.max(other.top),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SlashSegment {
    pub style: SlashStyle,
    pub start_x_msp: i32,
    pub start_y_msp: i32,
    pub end_x_msp: i32,
    pub end_y_msp: i32,
    pub stem_anchor_x_msp: i32,
    pub stem_anchor_y_msp: i32,
    pub thickness_msp: u32,
    pub angle_deg_tenths: i32,
}

impl SlashSegment {
    pub fn bounds(self) -> RectMsp {
        let half = (self.thickness_msp / 2) as i32;
        RectMsp {
            left: self.start_x_msp.min(self.end_x_msp) - half,
            bottom: self.start_y_msp.min(self.end_y_msp) - half,
            right: self.start_x_msp.max(self.end_x_msp) + half,
            top: self.start_y_msp.max(self.end_y_msp) + half,
        }
    }

    pub fn crosses_stem_x(self, stem_x: i32) -> bool {
        let min_x = self.start_x_msp.min(self.end_x_msp);
        let max_x = self.start_x_msp.max(self.end_x_msp);
        stem_x > min_x && stem_x < max_x
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PlacedGraceNote {
    pub id: String,
    pub notehead_box: RectMsp,
    pub accidental_box: Option<RectMsp>,
    pub stem_x_msp: i32,
    pub stem_y_start_msp: i32,
    pub stem_y_end_msp: i32,
    pub flag_box: Option<RectMsp>,
    pub slash: Option<SlashSegment>,
    pub ledger_line_count: u8,
    pub combined_box: RectMsp,
    pub borrowed_ticks: u64,
    pub onset_ticks: u64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SlurAnchor {
    pub side: SlurCurveSide,
    pub start_x_msp: i32,
    pub start_y_msp: i32,
    pub end_x_msp: i32,
    pub end_y_msp: i32,
    pub control_apex_offset_msp: i32,
    pub crosses_barline: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct BorrowAllocation {
    pub mode: BorrowMode,
    pub host_note_id: String,
    pub original_host_ticks: u64,
    pub total_borrowed_ticks: u64,
    pub remaining_host_ticks: u64,
    pub remainder_ticks: u64,
    pub principal_shifted_onset_ticks: u64,
    pub per_note_ticks: Vec<u64>,
    pub conserved: bool,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraceLayoutPlan {
    pub group_id: String,
    pub kind: GraceKind,
    pub placement: PlacementSide,
    pub slash_style: SlashStyle,
    pub placed_notes: Vec<PlacedGraceNote>,
    pub principal_box: RectMsp,
    pub principal_accidental_box: Option<RectMsp>,
    pub barline_x_msp: Option<i32>,
    pub total_span_msp: u32,
    pub min_inter_gap_msp: Option<u32>,
    pub grace_to_principal_gap_msp: i32,
    pub slur: SlurAnchor,
    pub borrow: BorrowAllocation,
    pub fingerprint: u64,
}

impl GraceLayoutPlan {
    pub fn verify_no_overlaps(&self) -> Result<(), GraceNoteSpecError> {
        for idx in 1..self.placed_notes.len() {
            let prev = &self.placed_notes[idx - 1];
            let curr = &self.placed_notes[idx];
            if prev.notehead_box.intersects_strict(curr.notehead_box) {
                return Err(GraceNoteSpecError::CollisionDetected(format!(
                    "倚音 {} 与 {} 符头发生重叠",
                    prev.id, curr.id
                )));
            }
            if let Some(acc) = curr.accidental_box
                && prev.notehead_box.intersects_strict(acc)
            {
                return Err(GraceNoteSpecError::CollisionDetected(format!(
                    "倚音 {} 的变音记号与前一音符 {} 符头重叠",
                    curr.id, prev.id
                )));
            }
            if prev.combined_box.intersects_strict(curr.combined_box) {
                return Err(GraceNoteSpecError::CollisionDetected(format!(
                    "倚音 {} 与 {} 复合包围盒重叠",
                    prev.id, curr.id
                )));
            }
        }
        let principal_guard = match self.principal_accidental_box {
            Some(acc) => self.principal_box.union(acc),
            None => self.principal_box,
        };
        for note in &self.placed_notes {
            if note.combined_box.intersects_strict(principal_guard) {
                return Err(GraceNoteSpecError::CollisionDetected(format!(
                    "倚音 {} 与主音包围盒重叠",
                    note.id
                )));
            }
        }
        Ok(())
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraceAuditReport {
    pub total_groups: usize,
    pub total_notes: usize,
    pub slashed_groups: usize,
    pub overlap_violations: usize,
    pub slash_violations: usize,
    pub borrow_violations: usize,
    pub max_span_msp: u32,
    pub health_score_bps: u32,
    pub summary_lines: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GraceManifest {
    pub magic: String,
    pub entry_count: usize,
    pub fingerprints: BTreeMap<String, u64>,
    pub checksum: u64,
}

fn fnv1a_update(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

fn sin_cos_permille(angle_deg_tenths: i32) -> (i32, i32) {
    let table: [(i32, i32, i32); 11] = [
        (200, 342, 940),
        (250, 423, 906),
        (300, 500, 866),
        (350, 574, 819),
        (400, 643, 766),
        (450, 707, 707),
        (500, 766, 643),
        (550, 819, 574),
        (600, 866, 500),
        (650, 906, 423),
        (700, 940, 342),
    ];
    let clamped = angle_deg_tenths.clamp(200, 700);
    for idx in 0..(table.len() - 1) {
        let (a0, s0, c0) = table[idx];
        let (a1, s1, c1) = table[idx + 1];
        if clamped >= a0 && clamped <= a1 {
            let span = a1 - a0;
            let offset = clamped - a0;
            let s = s0 + ((s1 - s0) * offset) / span;
            let c = c0 + ((c1 - c0) * offset) / span;
            return (s, c);
        }
    }
    (707, 707)
}

fn ledger_count_for_step(staff_step: i32) -> u8 {
    if staff_step <= -6 {
        (((-4) - staff_step) / 2) as u8
    } else if staff_step >= 6 {
        ((staff_step - 4) / 2) as u8
    } else {
        0
    }
}

pub fn resolve_slash_style(
    kind: GraceKind,
    beam_group: bool,
    note_count: usize,
    cfg: &GraceEngravingConfig,
) -> SlashStyle {
    if !kind.requires_slash() {
        return SlashStyle::None;
    }
    if beam_group && note_count > 1 {
        if cfg.beam_slash_full_group {
            SlashStyle::BeamFullGroup
        } else {
            SlashStyle::BeamFirstStem
        }
    } else {
        SlashStyle::FlagSingle
    }
}

pub fn compute_slash_segment(
    style: SlashStyle,
    stem_x_msp: i32,
    notehead_center_y_msp: i32,
    stem_length_msp: u32,
    stem_direction: StemDirection,
    notehead_box: RectMsp,
    cfg: &GraceEngravingConfig,
) -> Result<Option<SlashSegment>, GraceNoteSpecError> {
    if matches!(style, SlashStyle::None) {
        return Ok(None);
    }
    let sign = stem_direction.sign();
    let ratio_len = ((stem_length_msp as u64 * cfg.slash_stem_ratio_permille as u64 + 500)
        / PERMILLE_BASE as u64) as i32;
    let anchor_y = notehead_center_y_msp + sign * ratio_len;
    let (sin_p, cos_p) = sin_cos_permille(cfg.slash_angle_deg_tenths);
    let overhang_start = cfg.slash_overhang_start_msp as i32;
    let overhang_end = cfg.slash_overhang_end_msp as i32;
    let dx_start = (overhang_start * cos_p + 500) / PERMILLE_BASE as i32;
    let dy_start = (overhang_start * sin_p + 500) / PERMILLE_BASE as i32;
    let dx_end = (overhang_end * cos_p + 500) / PERMILLE_BASE as i32;
    let dy_end = (overhang_end * sin_p + 500) / PERMILLE_BASE as i32;

    let (start_x, start_y, end_x, end_y) = match stem_direction {
        StemDirection::Up => (
            stem_x_msp - dx_start,
            anchor_y - dy_start,
            stem_x_msp + dx_end,
            anchor_y + dy_end,
        ),
        StemDirection::Down => (
            stem_x_msp - dx_start,
            anchor_y + dy_start,
            stem_x_msp + dx_end,
            anchor_y - dy_end,
        ),
    };

    let segment = SlashSegment {
        style,
        start_x_msp: start_x,
        start_y_msp: start_y,
        end_x_msp: end_x,
        end_y_msp: end_y,
        stem_anchor_x_msp: stem_x_msp,
        stem_anchor_y_msp: anchor_y,
        thickness_msp: cfg.slash_thickness_msp,
        angle_deg_tenths: match stem_direction {
            StemDirection::Up => cfg.slash_angle_deg_tenths,
            StemDirection::Down => -cfg.slash_angle_deg_tenths,
        },
    };

    if !segment.crosses_stem_x(stem_x_msp) {
        return Err(GraceNoteSpecError::SlashGeometryInvalid(
            "符尾斜线未能横穿符干中心线".to_string(),
        ));
    }
    if segment.bounds().intersects_strict(notehead_box) {
        return Err(GraceNoteSpecError::SlashGeometryInvalid(
            "符尾斜线侵入符头区域，需增大符干长度或上移锚点比例".to_string(),
        ));
    }
    Ok(Some(segment))
}

pub fn compute_duration_borrow(
    input: &GraceGroupInput,
    cfg: &GraceEngravingConfig,
) -> Result<BorrowAllocation, GraceNoteSpecError> {
    let count = input.notes.len() as u64;
    let p_dur = input.principal.duration_ticks;
    let p_onset = input.principal.onset_ticks;
    let min_remain_ratio = cfg.min_principal_remaining_ratio_permille as u64;

    match input.borrow_mode {
        BorrowMode::UnmeteredVisual => Ok(BorrowAllocation {
            mode: BorrowMode::UnmeteredVisual,
            host_note_id: input.principal.id.clone(),
            original_host_ticks: p_dur,
            total_borrowed_ticks: 0,
            remaining_host_ticks: p_dur,
            remainder_ticks: 0,
            principal_shifted_onset_ticks: p_onset,
            per_note_ticks: vec![0; input.notes.len()],
            conserved: true,
        }),
        BorrowMode::OnBeat => {
            let ratio_permille: u64 = if input.principal.has_dot || input.compound_meter {
                667
            } else {
                500
            };
            let max_allowed = p_dur.saturating_sub((p_dur * min_remain_ratio) / 1000);
            let target_borrow = ((p_dur * ratio_permille) + 500) / 1000;
            let total_borrowed = target_borrow.min(max_allowed);
            if total_borrowed == 0 {
                return Err(GraceNoteSpecError::BorrowOverflow(
                    "主音可用时值不足以执行拍上借位".to_string(),
                ));
            }
            let base = total_borrowed / count;
            let rem = total_borrowed % count;
            let mut per_note = vec![base; input.notes.len()];
            for slot in per_note.iter_mut().take(rem as usize) {
                *slot += 1;
            }
            let remaining = p_dur - total_borrowed;
            let sum_grace: u64 = per_note.iter().sum();
            Ok(BorrowAllocation {
                mode: BorrowMode::OnBeat,
                host_note_id: input.principal.id.clone(),
                original_host_ticks: p_dur,
                total_borrowed_ticks: total_borrowed,
                remaining_host_ticks: remaining,
                remainder_ticks: rem,
                principal_shifted_onset_ticks: p_onset + total_borrowed,
                per_note_ticks: per_note,
                conserved: sum_grace + remaining == p_dur,
            })
        }
        BorrowMode::BeforeBeat => {
            let prev_id = match &input.principal.previous_note_id {
                Some(id) => id.clone(),
                None => "前一音符未提供".to_string(),
            };
            let prev_dur = input
                .principal
                .previous_note_duration_ticks
                .ok_or_else(|| {
                    GraceNoteSpecError::BorrowOverflow(
                        "拍前借位必须提供前一音符时值上下文".to_string(),
                    )
                })?;
            let max_from_prev = prev_dur.saturating_sub((prev_dur * min_remain_ratio) / 1000);
            let scaled_cap = (cfg.max_acciaccatura_borrow_ticks * input.ppq as u64 + 240) / 480;
            let default_slice = ((input.ppq as u64 / 8) * count).max(count);
            let total_borrowed = default_slice.min(scaled_cap).min(max_from_prev);
            if total_borrowed == 0 {
                return Err(GraceNoteSpecError::BorrowOverflow(
                    "前一音符可用时值不足以执行拍前借位".to_string(),
                ));
            }
            let base = total_borrowed / count;
            let rem = total_borrowed % count;
            let mut per_note = vec![base; input.notes.len()];
            for slot in per_note.iter_mut().take(rem as usize) {
                *slot += 1;
            }
            let remaining = prev_dur - total_borrowed;
            let sum_grace: u64 = per_note.iter().sum();
            Ok(BorrowAllocation {
                mode: BorrowMode::BeforeBeat,
                host_note_id: prev_id,
                original_host_ticks: prev_dur,
                total_borrowed_ticks: total_borrowed,
                remaining_host_ticks: remaining,
                remainder_ticks: rem,
                principal_shifted_onset_ticks: p_onset,
                per_note_ticks: per_note,
                conserved: sum_grace + remaining == prev_dur,
            })
        }
        BorrowMode::FixedSubdivision => {
            let max_allowed = p_dur.saturating_sub((p_dur * min_remain_ratio) / 1000);
            let slice = ((input.ppq as u64) / 16).max(1);
            let target = slice * count;
            if target > max_allowed {
                return Err(GraceNoteSpecError::BorrowOverflow(format!(
                    "固定等分借位 {} tick 超过主音可用上限 {} tick",
                    target, max_allowed
                )));
            }
            let remaining = p_dur - target;
            Ok(BorrowAllocation {
                mode: BorrowMode::FixedSubdivision,
                host_note_id: input.principal.id.clone(),
                original_host_ticks: p_dur,
                total_borrowed_ticks: target,
                remaining_host_ticks: remaining,
                remainder_ticks: 0,
                principal_shifted_onset_ticks: p_onset + target,
                per_note_ticks: vec![slice; input.notes.len()],
                conserved: target + remaining == p_dur,
            })
        }
    }
}

pub fn compute_layout_fingerprint(plan: &GraceLayoutPlan) -> u64 {
    let mut h = FNV_OFFSET_BASIS;
    h = fnv1a_update(h, plan.group_id.as_bytes());
    h = fnv1a_update(
        h,
        &[
            plan.kind as u8,
            plan.placement as u8,
            plan.slash_style as u8,
        ],
    );
    h = fnv1a_update(h, &plan.total_span_msp.to_le_bytes());
    h = fnv1a_update(h, &plan.grace_to_principal_gap_msp.to_le_bytes());
    h = fnv1a_update(h, &plan.borrow.total_borrowed_ticks.to_le_bytes());
    h = fnv1a_update(h, &plan.borrow.remaining_host_ticks.to_le_bytes());
    for note in &plan.placed_notes {
        h = fnv1a_update(h, note.id.as_bytes());
        h = fnv1a_update(h, &note.notehead_box.left.to_le_bytes());
        h = fnv1a_update(h, &note.notehead_box.bottom.to_le_bytes());
        h = fnv1a_update(h, &note.borrowed_ticks.to_le_bytes());
        if let Some(slash) = note.slash {
            h = fnv1a_update(h, &slash.start_x_msp.to_le_bytes());
            h = fnv1a_update(h, &slash.end_y_msp.to_le_bytes());
        }
    }
    h
}

pub fn build_grace_layout(
    input: &GraceGroupInput,
    cfg: &GraceEngravingConfig,
) -> Result<GraceLayoutPlan, GraceNoteSpecError> {
    cfg.validate()?;
    input.validate(cfg)?;

    let slash_style = resolve_slash_style(input.kind, input.beam_group, input.notes.len(), cfg);
    let borrow = compute_duration_borrow(input, cfg)?;

    let p_half_w = (cfg.notehead_width_msp / 2) as i32;
    let p_half_h = (cfg.notehead_height_msp / 2) as i32;
    let p_center_y = input.principal.staff_step * 500;
    let principal_box = RectMsp {
        left: -p_half_w,
        bottom: p_center_y - p_half_h,
        right: p_half_w,
        top: p_center_y + p_half_h,
    };

    let principal_accidental_box = if input.principal.accidental.has_glyph() {
        let acc_w = input.principal.accidental.width_msp() as i32;
        let acc_right = principal_box.left - cfg.accidental_clearance_msp as i32;
        Some(RectMsp {
            left: acc_right - acc_w,
            bottom: p_center_y - 1100,
            right: acc_right,
            top: p_center_y + 1100,
        })
    } else {
        None
    };

    let g_head_w = cfg.scaled_msp(cfg.notehead_width_msp) as i32;
    let g_head_h = cfg.scaled_msp(cfg.notehead_height_msp) as i32;
    let g_half_w = g_head_w / 2;
    let g_half_h = g_head_h / 2;
    let g_stem_len = cfg.scaled_msp(cfg.stem_length_msp);
    let g_flag_w = cfg.scaled_msp(cfg.flag_width_msp) as i32;

    let mut placed_notes = Vec::with_capacity(input.notes.len());

    let anchor_edge = match input.placement {
        PlacementSide::BeforePrincipal => {
            let left_guard = match principal_accidental_box {
                Some(acc) => acc.left,
                None => principal_box.left,
            };
            let ledger_extra = if input.principal.requires_ledger_lines() {
                cfg.ledger_clearance_msp as i32
            } else {
                0
            };
            left_guard - ledger_extra - cfg.grace_to_principal_gap_msp as i32
        }
        PlacementSide::AfterPrincipal => {
            let dot_extra = if input.principal.has_dot { 550 } else { 0 };
            principal_box.right + dot_extra + cfg.grace_to_principal_gap_msp as i32
        }
    };

    match input.placement {
        PlacementSide::BeforePrincipal => {
            let mut cursor_right = anchor_edge;
            for (rev_idx, note) in input.notes.iter().enumerate().rev() {
                let apply_slash = match slash_style {
                    SlashStyle::None => false,
                    SlashStyle::FlagSingle => true,
                    SlashStyle::BeamFirstStem => rev_idx == 0,
                    SlashStyle::BeamFullGroup => true,
                };
                let center_y = note.staff_step * 500;
                let right_overhang =
                    if !input.beam_group && matches!(note.stem_direction, StemDirection::Up) {
                        g_flag_w.max(if apply_slash {
                            cfg.slash_overhang_end_msp as i32
                        } else {
                            0
                        })
                    } else if apply_slash {
                        cfg.slash_overhang_end_msp as i32
                    } else {
                        0
                    };
                let left_overhang = if apply_slash {
                    cfg.slash_overhang_start_msp as i32
                } else {
                    0
                };
                let note_right = cursor_right - right_overhang;
                let note_left = note_right - g_head_w;
                let notehead_box = RectMsp {
                    left: note_left,
                    bottom: center_y - g_half_h,
                    right: note_right,
                    top: center_y + g_half_h,
                };

                let stem_x = match note.stem_direction {
                    StemDirection::Up => note_right - 40,
                    StemDirection::Down => note_left + 40,
                };
                let stem_y_end = center_y + note.stem_direction.sign() * g_stem_len as i32;

                let flag_box = if !input.beam_group {
                    Some(RectMsp {
                        left: stem_x,
                        bottom: center_y.min(stem_y_end),
                        right: stem_x + g_flag_w,
                        top: center_y.max(stem_y_end),
                    })
                } else {
                    None
                };

                let slash = if apply_slash {
                    compute_slash_segment(
                        slash_style,
                        stem_x,
                        center_y,
                        g_stem_len,
                        note.stem_direction,
                        notehead_box,
                        cfg,
                    )?
                } else {
                    None
                };

                let accidental_box = if note.accidental.has_glyph() {
                    let acc_w = cfg.scaled_msp(note.accidental.width_msp()) as i32;
                    let acc_h = cfg.scaled_msp(1100) as i32;
                    let acc_right = note_left
                        - left_overhang.min(cfg.accidental_clearance_msp as i32)
                        - cfg.accidental_clearance_msp as i32;
                    Some(RectMsp {
                        left: acc_right - acc_w,
                        bottom: center_y - acc_h,
                        right: acc_right,
                        top: center_y + acc_h,
                    })
                } else {
                    None
                };

                let mut combined = notehead_box;
                if let Some(acc) = accidental_box {
                    combined = combined.union(acc);
                }
                if let Some(fb) = flag_box {
                    combined = combined.union(fb);
                }
                if let Some(sl) = slash {
                    combined = combined.union(sl.bounds());
                }

                let prev_offset: u64 = borrow.per_note_ticks[..rev_idx].iter().sum();
                let note_onset = match input.borrow_mode {
                    BorrowMode::BeforeBeat => input
                        .principal
                        .onset_ticks
                        .saturating_sub(borrow.total_borrowed_ticks)
                        .saturating_add(prev_offset),
                    BorrowMode::OnBeat | BorrowMode::FixedSubdivision => {
                        input.principal.onset_ticks.saturating_add(prev_offset)
                    }
                    BorrowMode::UnmeteredVisual => input.principal.onset_ticks,
                };

                cursor_right = combined.left - cfg.inter_grace_gap_msp as i32;
                placed_notes.push(PlacedGraceNote {
                    id: note.id.clone(),
                    notehead_box,
                    accidental_box,
                    stem_x_msp: stem_x,
                    stem_y_start_msp: center_y,
                    stem_y_end_msp: stem_y_end,
                    flag_box,
                    slash,
                    ledger_line_count: ledger_count_for_step(note.staff_step),
                    combined_box: combined,
                    borrowed_ticks: borrow.per_note_ticks[rev_idx],
                    onset_ticks: note_onset,
                });
            }
            placed_notes.reverse();
        }
        PlacementSide::AfterPrincipal => {
            let mut cursor_left = anchor_edge;
            for (idx, note) in input.notes.iter().enumerate() {
                let apply_slash = match slash_style {
                    SlashStyle::None => false,
                    SlashStyle::FlagSingle => true,
                    SlashStyle::BeamFirstStem => idx == 0,
                    SlashStyle::BeamFullGroup => true,
                };
                let center_y = note.staff_step * 500;
                let accidental_box = if note.accidental.has_glyph() {
                    let acc_w = cfg.scaled_msp(note.accidental.width_msp()) as i32;
                    let acc_h = cfg.scaled_msp(1100) as i32;
                    Some(RectMsp {
                        left: cursor_left,
                        bottom: center_y - acc_h,
                        right: cursor_left + acc_w,
                        top: center_y + acc_h,
                    })
                } else {
                    None
                };
                let head_left = match accidental_box {
                    Some(acc) => acc.right + cfg.accidental_clearance_msp as i32,
                    None => cursor_left,
                } + if apply_slash {
                    cfg.slash_overhang_start_msp as i32
                } else {
                    0
                };
                let notehead_box = RectMsp {
                    left: head_left,
                    bottom: center_y - g_half_h,
                    right: head_left + g_head_w,
                    top: center_y + g_half_h,
                };
                let stem_x = match note.stem_direction {
                    StemDirection::Up => notehead_box.right - 40,
                    StemDirection::Down => notehead_box.left + 40,
                };
                let stem_y_end = center_y + note.stem_direction.sign() * g_stem_len as i32;
                let flag_box = if !input.beam_group {
                    Some(RectMsp {
                        left: stem_x,
                        bottom: center_y.min(stem_y_end),
                        right: stem_x + g_flag_w,
                        top: center_y.max(stem_y_end),
                    })
                } else {
                    None
                };
                let slash = if apply_slash {
                    compute_slash_segment(
                        slash_style,
                        stem_x,
                        center_y,
                        g_stem_len,
                        note.stem_direction,
                        notehead_box,
                        cfg,
                    )?
                } else {
                    None
                };
                let mut combined = notehead_box;
                if let Some(acc) = accidental_box {
                    combined = combined.union(acc);
                }
                if let Some(fb) = flag_box {
                    combined = combined.union(fb);
                }
                if let Some(sl) = slash {
                    combined = combined.union(sl.bounds());
                }
                let prev_offset: u64 = borrow.per_note_ticks[..idx].iter().sum();
                let note_onset = input
                    .principal
                    .onset_ticks
                    .saturating_add(input.principal.duration_ticks)
                    .saturating_sub(borrow.total_borrowed_ticks)
                    .saturating_add(prev_offset);
                cursor_left = combined.right + cfg.inter_grace_gap_msp as i32;
                placed_notes.push(PlacedGraceNote {
                    id: note.id.clone(),
                    notehead_box,
                    accidental_box,
                    stem_x_msp: stem_x,
                    stem_y_start_msp: center_y,
                    stem_y_end_msp: stem_y_end,
                    flag_box,
                    slash,
                    ledger_line_count: ledger_count_for_step(note.staff_step),
                    combined_box: combined,
                    borrowed_ticks: borrow.per_note_ticks[idx],
                    onset_ticks: note_onset,
                });
            }
        }
    }

    let first_left = match placed_notes.first() {
        Some(n) => n.combined_box.left,
        None => 0,
    };
    let last_right = match placed_notes.last() {
        Some(n) => n.combined_box.right,
        None => 0,
    };
    let total_span_msp = last_right.saturating_sub(first_left) as u32;

    let min_inter_gap_msp = if placed_notes.len() >= 2 {
        let mut min_gap = i32::MAX;
        for idx in 1..placed_notes.len() {
            let g = placed_notes[idx - 1]
                .combined_box
                .horizontal_gap_to(placed_notes[idx].combined_box);
            if g < min_gap {
                min_gap = g;
            }
        }
        Some(min_gap.max(0) as u32)
    } else {
        None
    };

    let grace_to_principal_gap_msp = match input.placement {
        PlacementSide::BeforePrincipal => {
            let guard_left = match principal_accidental_box {
                Some(acc) => acc.left,
                None => principal_box.left,
            };
            guard_left.saturating_sub(last_right)
        }
        PlacementSide::AfterPrincipal => first_left.saturating_sub(principal_box.right),
    };

    let barline_x_msp = if input.principal.has_barline_before {
        let bx = first_left - cfg.barline_clearance_msp as i32;
        Some(bx)
    } else {
        None
    };

    let first_note = &placed_notes[0];
    let resolved_side = cfg.slur_side.resolve(input.notes[0].stem_direction);
    let slur_y_sign = match resolved_side {
        SlurCurveSide::BelowStem => -1,
        SlurCurveSide::AboveNotehead | SlurCurveSide::AutoOppositeStem => 1,
    };
    let slur = SlurAnchor {
        side: resolved_side,
        start_x_msp: first_note.notehead_box.left + g_half_w,
        start_y_msp: first_note.stem_y_start_msp + slur_y_sign * (g_half_h + 180),
        end_x_msp: 0,
        end_y_msp: p_center_y + slur_y_sign * (p_half_h + 220),
        control_apex_offset_msp: slur_y_sign * (520 + (placed_notes.len() as i32) * 80),
        crosses_barline: input.principal.has_barline_before && cfg.allow_cross_barline_slur,
    };

    let mut plan = GraceLayoutPlan {
        group_id: input.group_id.clone(),
        kind: input.kind,
        placement: input.placement,
        slash_style,
        placed_notes,
        principal_box,
        principal_accidental_box,
        barline_x_msp,
        total_span_msp,
        min_inter_gap_msp,
        grace_to_principal_gap_msp,
        slur,
        borrow,
        fingerprint: 0,
    };
    plan.verify_no_overlaps()?;
    plan.fingerprint = compute_layout_fingerprint(&plan);
    Ok(plan)
}

pub fn diff_layout_plans(
    base: &GraceLayoutPlan,
    target: &GraceLayoutPlan,
) -> BTreeMap<String, String> {
    let mut diffs = BTreeMap::new();
    if base.kind != target.kind {
        diffs.insert(
            "kind".to_string(),
            format!("{} -> {}", base.kind.label_zh(), target.kind.label_zh()),
        );
    }
    if base.placement != target.placement {
        diffs.insert(
            "placement".to_string(),
            format!(
                "{} -> {}",
                base.placement.label_zh(),
                target.placement.label_zh()
            ),
        );
    }
    if base.slash_style != target.slash_style {
        diffs.insert(
            "slash_style".to_string(),
            format!(
                "{} -> {}",
                base.slash_style.label_zh(),
                target.slash_style.label_zh()
            ),
        );
    }
    if base.total_span_msp != target.total_span_msp {
        diffs.insert(
            "total_span_msp".to_string(),
            format!("{} -> {}", base.total_span_msp, target.total_span_msp),
        );
    }
    if base.grace_to_principal_gap_msp != target.grace_to_principal_gap_msp {
        diffs.insert(
            "grace_to_principal_gap_msp".to_string(),
            format!(
                "{} -> {}",
                base.grace_to_principal_gap_msp, target.grace_to_principal_gap_msp
            ),
        );
    }
    if base.borrow.total_borrowed_ticks != target.borrow.total_borrowed_ticks {
        diffs.insert(
            "total_borrowed_ticks".to_string(),
            format!(
                "{} -> {}",
                base.borrow.total_borrowed_ticks, target.borrow.total_borrowed_ticks
            ),
        );
    }
    if base.placed_notes.len() != target.placed_notes.len() {
        diffs.insert(
            "note_count".to_string(),
            format!(
                "{} -> {}",
                base.placed_notes.len(),
                target.placed_notes.len()
            ),
        );
    }
    diffs
}

#[derive(Clone, Debug, Default)]
pub struct GraceLayoutRegistry {
    plans: BTreeMap<String, GraceLayoutPlan>,
}

impl GraceLayoutRegistry {
    pub fn new() -> Self {
        Self {
            plans: BTreeMap::new(),
        }
    }

    pub fn register(&mut self, plan: GraceLayoutPlan) -> Result<(), GraceNoteSpecError> {
        if self.plans.contains_key(&plan.group_id) {
            return Err(GraceNoteSpecError::DuplicateId(format!(
                "注册表中已存在倚音组：{}",
                plan.group_id
            )));
        }
        self.plans.insert(plan.group_id.clone(), plan);
        Ok(())
    }

    pub fn get(&self, group_id: &str) -> Result<&GraceLayoutPlan, GraceNoteSpecError> {
        self.plans
            .get(group_id)
            .ok_or_else(|| GraceNoteSpecError::MissingRecord(group_id.to_string()))
    }

    pub fn len(&self) -> usize {
        self.plans.len()
    }

    pub fn is_empty(&self) -> bool {
        self.plans.is_empty()
    }

    pub fn remove(&mut self, group_id: &str) -> Result<GraceLayoutPlan, GraceNoteSpecError> {
        self.plans
            .remove(group_id)
            .ok_or_else(|| GraceNoteSpecError::MissingRecord(group_id.to_string()))
    }

    pub fn audit(&self) -> GraceAuditReport {
        let mut total_notes = 0usize;
        let mut slashed_groups = 0usize;
        let mut overlap_violations = 0usize;
        let mut slash_violations = 0usize;
        let mut borrow_violations = 0usize;
        let mut max_span_msp = 0u32;

        for plan in self.plans.values() {
            total_notes += plan.placed_notes.len();
            if !matches!(plan.slash_style, SlashStyle::None) {
                slashed_groups += 1;
            }
            if plan.verify_no_overlaps().is_err() {
                overlap_violations += 1;
            }
            if plan.kind.requires_slash() && matches!(plan.slash_style, SlashStyle::None) {
                slash_violations += 1;
            }
            if !plan.borrow.conserved {
                borrow_violations += 1;
            }
            if plan.total_span_msp > max_span_msp {
                max_span_msp = plan.total_span_msp;
            }
        }

        let total_groups = self.plans.len();
        let total_issues = overlap_violations + slash_violations + borrow_violations;
        let health_score_bps = if total_groups == 0 {
            BPS_BASE
        } else {
            let penalty = (total_issues as u32).saturating_mul(2500);
            BPS_BASE.saturating_sub(penalty)
        };

        let summary_lines = vec![
            format!("倚音分组总数：{}", total_groups),
            format!("倚音音符总数：{}", total_notes),
            format!("含符尾斜线分组数：{}", slashed_groups),
            format!("最大水平跨度：{} 毫谱线距", max_span_msp),
            format!("重叠违例数：{}", overlap_violations),
            format!("斜线规范违例数：{}", slash_violations),
            format!("借位守恒违例数：{}", borrow_violations),
            format!("健康度评分：{} bps", health_score_bps),
        ];

        GraceAuditReport {
            total_groups,
            total_notes,
            slashed_groups,
            overlap_violations,
            slash_violations,
            borrow_violations,
            max_span_msp,
            health_score_bps,
            summary_lines,
        }
    }

    pub fn export_manifest(&self) -> GraceManifest {
        let mut fingerprints = BTreeMap::new();
        let mut h = fnv1a_update(FNV_OFFSET_BASIS, MANIFEST_MAGIC.as_bytes());
        for (id, plan) in &self.plans {
            fingerprints.insert(id.clone(), plan.fingerprint);
            h = fnv1a_update(h, id.as_bytes());
            h = fnv1a_update(h, &plan.fingerprint.to_le_bytes());
        }
        GraceManifest {
            magic: MANIFEST_MAGIC.to_string(),
            entry_count: self.plans.len(),
            fingerprints,
            checksum: h,
        }
    }

    pub fn verify_manifest_integrity(
        &self,
        manifest: &GraceManifest,
    ) -> Result<(), GraceNoteSpecError> {
        if manifest.magic != MANIFEST_MAGIC {
            return Err(GraceNoteSpecError::ManifestCorrupted(
                "清单魔数头不匹配".to_string(),
            ));
        }
        if manifest.entry_count != manifest.fingerprints.len() {
            return Err(GraceNoteSpecError::ManifestCorrupted(
                "清单条目数量与指纹表不一致".to_string(),
            ));
        }
        let mut h = fnv1a_update(FNV_OFFSET_BASIS, manifest.magic.as_bytes());
        for (id, fp) in &manifest.fingerprints {
            h = fnv1a_update(h, id.as_bytes());
            h = fnv1a_update(h, &fp.to_le_bytes());
        }
        if h != manifest.checksum {
            return Err(GraceNoteSpecError::ManifestCorrupted(
                "清单校验和被篡改或已损坏".to_string(),
            ));
        }
        if manifest.fingerprints.len() != self.plans.len() {
            return Err(GraceNoteSpecError::ManifestCorrupted(
                "清单条目数与当前注册表不一致".to_string(),
            ));
        }
        for (id, fp) in &manifest.fingerprints {
            let plan = self.get(id)?;
            if plan.fingerprint != *fp {
                return Err(GraceNoteSpecError::ManifestCorrupted(format!(
                    "倚音组 {} 的指纹与清单不匹配",
                    id
                )));
            }
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests;
