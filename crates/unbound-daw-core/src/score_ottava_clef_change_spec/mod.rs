use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum OttavaClefChangeError {
    ZeroEntityId,
    DuplicateClefChangeId,
    DuplicateOttavaId,
    InvalidTicksPerMeasure,
    TickOutOfMeasureRange,
    InvalidClefScaleRatio,
    InvalidPaddingValue,
    DuplicateClefChangePosition,
    RedundantClefChange,
    InvalidOttavaRange,
    OverlappingOttavaBracket,
    InvalidGeometryValue,
    EmptyOttavaLabel,
    InvalidSystemWindow,
    OttavaBracketNotFound,
    InvalidMidiPitch,
    WrittenPitchOutOfRange,
    InvalidLedgerThreshold,
    EmptyMeasureWidthTable,
    MeasureWidthMissing,
    NonFiniteValue,
}

impl OttavaClefChangeError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::ZeroEntityId => "实体编号不能为零",
            Self::DuplicateClefChangeId => "谱号切换事件编号重复",
            Self::DuplicateOttavaId => "八度括弧编号重复",
            Self::InvalidTicksPerMeasure => "每小节刻数必须大于零",
            Self::TickOutOfMeasureRange => "小节内刻位置超出当前拍号范围",
            Self::InvalidClefScaleRatio => "谱号缩放比例超出允许范围",
            Self::InvalidPaddingValue => "间距留白数值必须为非负有限值",
            Self::DuplicateClefChangePosition => "同一谱表位置存在重复的谱号切换",
            Self::RedundantClefChange => "非提示性谱号切换与当前谱号相同",
            Self::InvalidOttavaRange => "八度括弧起始位置必须早于结束位置",
            Self::OverlappingOttavaBracket => "同一谱表与声部上存在重叠的八度括弧",
            Self::InvalidGeometryValue => "括弧几何尺寸参数非法",
            Self::EmptyOttavaLabel => "八度括弧文本标记不能为空",
            Self::InvalidSystemWindow => "谱行切分窗口范围或坐标非法",
            Self::OttavaBracketNotFound => "未找到指定编号的八度括弧",
            Self::InvalidMidiPitch => "实音音高编号超出有效范围",
            Self::WrittenPitchOutOfRange => "移位后的记谱音高超出有效范围",
            Self::InvalidLedgerThreshold => "加线推荐阈值必须大于零且不超过八",
            Self::EmptyMeasureWidthTable => "小节宽度映射表不能为空",
            Self::MeasureWidthMissing => "缺少跨行切分所需的小节水平位置",
            Self::NonFiniteValue => "输入浮点数值必须为有限值",
        }
    }
}

impl fmt::Display for OttavaClefChangeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for OttavaClefChangeError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct StaffPosition {
    pub measure_index: u32,
    pub tick_in_measure: u32,
}

impl StaffPosition {
    pub fn new(measure_index: u32, tick_in_measure: u32) -> Self {
        Self {
            measure_index,
            tick_in_measure,
        }
    }

    pub fn validate(&self, ticks_per_measure: u32) -> Result<(), OttavaClefChangeError> {
        if ticks_per_measure == 0 {
            return Err(OttavaClefChangeError::InvalidTicksPerMeasure);
        }
        if self.tick_in_measure >= ticks_per_measure {
            return Err(OttavaClefChangeError::TickOutOfMeasureRange);
        }
        Ok(())
    }

    pub fn to_linear_tick(&self, ticks_per_measure: u32) -> Result<u64, OttavaClefChangeError> {
        self.validate(ticks_per_measure)?;
        let measure = u64::from(self.measure_index);
        let tpm = u64::from(ticks_per_measure);
        let offset = u64::from(self.tick_in_measure);
        Ok(measure.saturating_mul(tpm).saturating_add(offset))
    }

    pub fn from_linear_tick(
        linear_tick: u64,
        ticks_per_measure: u32,
    ) -> Result<Self, OttavaClefChangeError> {
        if ticks_per_measure == 0 {
            return Err(OttavaClefChangeError::InvalidTicksPerMeasure);
        }
        let tpm = u64::from(ticks_per_measure);
        let measure = linear_tick / tpm;
        let offset = linear_tick % tpm;
        let measure_index =
            u32::try_from(measure).map_err(|_| OttavaClefChangeError::TickOutOfMeasureRange)?;
        let tick_in_measure =
            u32::try_from(offset).map_err(|_| OttavaClefChangeError::TickOutOfMeasureRange)?;
        Ok(Self {
            measure_index,
            tick_in_measure,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClefSymbol {
    Treble,
    Bass,
    Alto,
    Tenor,
    Soprano,
    MezzoSoprano,
    BaritoneF,
    Treble8vb,
    Treble8va,
    Bass8vb,
    Bass8va,
    Percussion,
}

impl ClefSymbol {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Treble => "高音谱号",
            Self::Bass => "低音谱号",
            Self::Alto => "中音谱号",
            Self::Tenor => "次中音谱号",
            Self::Soprano => "女高音谱号",
            Self::MezzoSoprano => "女中音谱号",
            Self::BaritoneF => "男中音低音谱号",
            Self::Treble8vb => "低八度高音谱号",
            Self::Treble8va => "高八度高音谱号",
            Self::Bass8vb => "低八度低音谱号",
            Self::Bass8va => "高八度低音谱号",
            Self::Percussion => "打击乐谱号",
        }
    }

    pub fn bottom_line_diatonic_step(&self) -> i32 {
        match self {
            Self::Treble => 30,
            Self::Bass => 18,
            Self::Alto => 24,
            Self::Tenor => 22,
            Self::Soprano => 28,
            Self::MezzoSoprano => 26,
            Self::BaritoneF => 20,
            Self::Treble8vb => 23,
            Self::Treble8va => 37,
            Self::Bass8vb => 11,
            Self::Bass8va => 25,
            Self::Percussion => 30,
        }
    }

    pub fn octave_transposition_semitones(&self) -> i8 {
        match self {
            Self::Treble8vb | Self::Bass8vb => -12,
            Self::Treble8va | Self::Bass8va => 12,
            _ => 0,
        }
    }

    pub fn default_width_sp(&self) -> f64 {
        match self {
            Self::Treble | Self::Treble8vb | Self::Treble8va => 3.2,
            Self::Bass | Self::Bass8vb | Self::Bass8va | Self::BaritoneF => 2.9,
            Self::Alto | Self::Tenor | Self::Soprano | Self::MezzoSoprano => 3.0,
            Self::Percussion => 2.0,
        }
    }

    pub fn code_id(&self) -> u8 {
        match self {
            Self::Treble => 1,
            Self::Bass => 2,
            Self::Alto => 3,
            Self::Tenor => 4,
            Self::Soprano => 5,
            Self::MezzoSoprano => 6,
            Self::BaritoneF => 7,
            Self::Treble8vb => 8,
            Self::Treble8va => 9,
            Self::Bass8vb => 10,
            Self::Bass8va => 11,
            Self::Percussion => 12,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum ClefChangeKind {
    Initial,
    MeasureBoundary,
    MidMeasure,
    Courtesy,
    CautionaryEndOfSystem,
}

impl ClefChangeKind {
    pub fn default_scale_ratio(&self) -> f64 {
        match self {
            Self::Initial => 1.0,
            Self::MeasureBoundary => 0.80,
            Self::MidMeasure => 0.72,
            Self::Courtesy => 0.75,
            Self::CautionaryEndOfSystem => 0.70,
        }
    }

    pub fn allows_same_clef(&self) -> bool {
        matches!(self, Self::Courtesy | Self::CautionaryEndOfSystem)
    }

    pub fn code_id(&self) -> u8 {
        match self {
            Self::Initial => 1,
            Self::MeasureBoundary => 2,
            Self::MidMeasure => 3,
            Self::Courtesy => 4,
            Self::CautionaryEndOfSystem => 5,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ClefChangeEntry {
    pub id: u64,
    pub staff_index: u8,
    pub position: StaffPosition,
    pub clef: ClefSymbol,
    pub kind: ClefChangeKind,
    pub scale_ratio: f64,
    pub pre_padding_sp: f64,
    pub post_padding_sp: f64,
}

impl ClefChangeEntry {
    pub fn new(
        id: u64,
        staff_index: u8,
        position: StaffPosition,
        clef: ClefSymbol,
        kind: ClefChangeKind,
    ) -> Self {
        Self {
            id,
            staff_index,
            position,
            clef,
            kind,
            scale_ratio: kind.default_scale_ratio(),
            pre_padding_sp: 0.75,
            post_padding_sp: 0.65,
        }
    }

    pub fn validate(&self, ticks_per_measure: u32) -> Result<(), OttavaClefChangeError> {
        if self.id == 0 {
            return Err(OttavaClefChangeError::ZeroEntityId);
        }
        self.position.validate(ticks_per_measure)?;
        if !self.scale_ratio.is_finite()
            || !self.pre_padding_sp.is_finite()
            || !self.post_padding_sp.is_finite()
        {
            return Err(OttavaClefChangeError::NonFiniteValue);
        }
        let (min_scale, max_scale) = match self.kind {
            ClefChangeKind::Initial => (0.95, 1.05),
            ClefChangeKind::MeasureBoundary => (0.65, 1.00),
            ClefChangeKind::MidMeasure => (0.55, 0.90),
            ClefChangeKind::Courtesy => (0.60, 0.95),
            ClefChangeKind::CautionaryEndOfSystem => (0.55, 0.90),
        };
        if self.scale_ratio < min_scale || self.scale_ratio > max_scale {
            return Err(OttavaClefChangeError::InvalidClefScaleRatio);
        }
        if self.pre_padding_sp < 0.0 || self.post_padding_sp < 0.0 {
            return Err(OttavaClefChangeError::InvalidPaddingValue);
        }
        Ok(())
    }

    pub fn reserved_width_sp(&self) -> f64 {
        self.pre_padding_sp + self.clef.default_width_sp() * self.scale_ratio + self.post_padding_sp
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OttavaBracketKind {
    OttavaAlta,
    OttavaBassa,
    QuindicesimaAlta,
    QuindicesimaBassa,
    Loco,
}

impl OttavaBracketKind {
    pub fn display_semitone_shift(&self) -> i8 {
        match self {
            Self::OttavaAlta => -12,
            Self::OttavaBassa => 12,
            Self::QuindicesimaAlta => -24,
            Self::QuindicesimaBassa => 24,
            Self::Loco => 0,
        }
    }

    pub fn sounding_semitone_offset(&self) -> i8 {
        match self {
            Self::OttavaAlta => 12,
            Self::OttavaBassa => -12,
            Self::QuindicesimaAlta => 24,
            Self::QuindicesimaBassa => -24,
            Self::Loco => 0,
        }
    }

    pub fn diatonic_step_shift(&self) -> i32 {
        match self {
            Self::OttavaAlta => -7,
            Self::OttavaBassa => 7,
            Self::QuindicesimaAlta => -14,
            Self::QuindicesimaBassa => 14,
            Self::Loco => 0,
        }
    }

    pub fn default_label(&self) -> &'static str {
        match self {
            Self::OttavaAlta => "8va",
            Self::OttavaBassa => "8vb",
            Self::QuindicesimaAlta => "15ma",
            Self::QuindicesimaBassa => "15mb",
            Self::Loco => "loco",
        }
    }

    pub fn default_placement(&self) -> OttavaPlacement {
        match self {
            Self::OttavaAlta | Self::QuindicesimaAlta | Self::Loco => OttavaPlacement::Above,
            Self::OttavaBassa | Self::QuindicesimaBassa => OttavaPlacement::Below,
        }
    }

    pub fn code_id(&self) -> u8 {
        match self {
            Self::OttavaAlta => 1,
            Self::OttavaBassa => 2,
            Self::QuindicesimaAlta => 3,
            Self::QuindicesimaBassa => 4,
            Self::Loco => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OttavaPlacement {
    Above,
    Below,
}

impl OttavaPlacement {
    pub fn code_id(&self) -> u8 {
        match self {
            Self::Above => 1,
            Self::Below => 2,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OttavaBracketStyle {
    DashedHookEnd,
    DashedOpenEnd,
    SolidHookEnd,
    TextOnly,
}

impl OttavaBracketStyle {
    pub fn draws_end_hook(&self) -> bool {
        matches!(self, Self::DashedHookEnd | Self::SolidHookEnd)
    }

    pub fn code_id(&self) -> u8 {
        match self {
            Self::DashedHookEnd => 1,
            Self::DashedOpenEnd => 2,
            Self::SolidHookEnd => 3,
            Self::TextOnly => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OttavaBracket {
    pub id: u64,
    pub staff_index: u8,
    pub voice_index: u8,
    pub kind: OttavaBracketKind,
    pub placement: OttavaPlacement,
    pub style: OttavaBracketStyle,
    pub start: StaffPosition,
    pub end: StaffPosition,
    pub vertical_clearance_sp: f64,
    pub dash_length_sp: f64,
    pub dash_gap_sp: f64,
    pub hook_height_sp: f64,
    pub text_label: String,
}

impl OttavaBracket {
    pub fn new(
        id: u64,
        staff_index: u8,
        voice_index: u8,
        kind: OttavaBracketKind,
        start: StaffPosition,
        end: StaffPosition,
    ) -> Self {
        Self {
            id,
            staff_index,
            voice_index,
            kind,
            placement: kind.default_placement(),
            style: OttavaBracketStyle::DashedHookEnd,
            start,
            end,
            vertical_clearance_sp: 1.5,
            dash_length_sp: 0.75,
            dash_gap_sp: 0.55,
            hook_height_sp: 1.0,
            text_label: kind.default_label().to_string(),
        }
    }

    pub fn validate(&self, ticks_per_measure: u32) -> Result<(), OttavaClefChangeError> {
        if self.id == 0 {
            return Err(OttavaClefChangeError::ZeroEntityId);
        }
        self.start.validate(ticks_per_measure)?;
        self.end.validate(ticks_per_measure)?;
        if self.start >= self.end {
            return Err(OttavaClefChangeError::InvalidOttavaRange);
        }
        if self.text_label.trim().is_empty() {
            return Err(OttavaClefChangeError::EmptyOttavaLabel);
        }
        if !self.vertical_clearance_sp.is_finite()
            || !self.dash_length_sp.is_finite()
            || !self.dash_gap_sp.is_finite()
            || !self.hook_height_sp.is_finite()
        {
            return Err(OttavaClefChangeError::NonFiniteValue);
        }
        if self.vertical_clearance_sp < 0.25
            || self.dash_length_sp <= 0.0
            || self.dash_gap_sp < 0.0
            || self.hook_height_sp < 0.0
        {
            return Err(OttavaClefChangeError::InvalidGeometryValue);
        }
        Ok(())
    }

    pub fn contains_position(&self, position: StaffPosition) -> bool {
        position >= self.start && position < self.end
    }

    pub fn overlaps(&self, other: &Self) -> bool {
        self.staff_index == other.staff_index
            && self.voice_index == other.voice_index
            && self.start < other.end
            && other.start < self.end
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SystemBreakWindow {
    pub system_index: u32,
    pub start_measure: u32,
    pub end_measure: u32,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub overhang_sp: f64,
}

impl SystemBreakWindow {
    pub fn validate(&self) -> Result<(), OttavaClefChangeError> {
        if self.start_measure > self.end_measure {
            return Err(OttavaClefChangeError::InvalidSystemWindow);
        }
        if !self.start_x_sp.is_finite()
            || !self.end_x_sp.is_finite()
            || !self.overhang_sp.is_finite()
        {
            return Err(OttavaClefChangeError::NonFiniteValue);
        }
        if self.end_x_sp <= self.start_x_sp || self.overhang_sp < 0.0 {
            return Err(OttavaClefChangeError::InvalidSystemWindow);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct OttavaSegment {
    pub bracket_id: u64,
    pub system_index: u32,
    pub start_measure: u32,
    pub end_measure: u32,
    pub x_start_sp: f64,
    pub x_end_sp: f64,
    pub y_offset_sp: f64,
    pub text_label: String,
    pub is_continuation: bool,
    pub has_end_hook: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ResolvedPitchDisplay {
    pub sounding_midi: u8,
    pub written_midi: u8,
    pub diatonic_step: i32,
    pub active_clef: ClefSymbol,
    pub active_ottava: Option<OttavaBracketKind>,
    pub staff_step_offset: i32,
    pub ledger_lines: u8,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MidMeasureClefSpacing {
    pub clef_change_id: u64,
    pub staff_index: u8,
    pub position: StaffPosition,
    pub glyph_width_sp: f64,
    pub pre_padding_sp: f64,
    pub post_padding_sp: f64,
    pub total_reserve_sp: f64,
    pub requires_cautionary_at_prev_system: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OttavaRecommendation {
    pub recommended_kind: Option<OttavaBracketKind>,
    pub original_max_ledger_lines: u8,
    pub adjusted_max_ledger_lines: u8,
    pub reason_zh: &'static str,
}

pub fn midi_to_diatonic_step(midi: i16) -> Result<i32, OttavaClefChangeError> {
    if !(0..=127).contains(&midi) {
        return Err(OttavaClefChangeError::InvalidMidiPitch);
    }
    let octave = i32::from(midi) / 12;
    let pitch_class = i32::from(midi) % 12;
    let step_in_octave = match pitch_class {
        0 | 1 => 0,
        2 | 3 => 1,
        4 => 2,
        5 | 6 => 3,
        7 | 8 => 4,
        9 | 10 => 5,
        _ => 6,
    };
    Ok(octave * 7 + step_in_octave)
}

pub fn ledger_lines_for_staff_step(staff_step_offset: i32) -> u8 {
    if staff_step_offset < -1 {
        ((-staff_step_offset) / 2) as u8
    } else if staff_step_offset > 9 {
        ((staff_step_offset - 8) / 2) as u8
    } else {
        0
    }
}

pub fn resolve_pitch_on_clef(
    sounding_midi: u8,
    clef: ClefSymbol,
    ottava: Option<OttavaBracketKind>,
) -> Result<ResolvedPitchDisplay, OttavaClefChangeError> {
    if sounding_midi > 127 {
        return Err(OttavaClefChangeError::InvalidMidiPitch);
    }
    let ottava_shift = ottava
        .map(|kind| i16::from(kind.display_semitone_shift()))
        .unwrap_or(0);
    let written_raw = i16::from(sounding_midi) + ottava_shift;
    if !(0..=127).contains(&written_raw) {
        return Err(OttavaClefChangeError::WrittenPitchOutOfRange);
    }
    let written_midi = written_raw as u8;
    let diatonic_step = midi_to_diatonic_step(written_raw)?;
    let staff_step_offset = diatonic_step - clef.bottom_line_diatonic_step();
    let ledger_lines = ledger_lines_for_staff_step(staff_step_offset);
    Ok(ResolvedPitchDisplay {
        sounding_midi,
        written_midi,
        diatonic_step,
        active_clef: clef,
        active_ottava: ottava,
        staff_step_offset,
        ledger_lines,
    })
}

pub fn recommend_ottava_for_notes(
    sounding_midis: &[u8],
    clef: ClefSymbol,
    max_ledger_threshold: u8,
) -> Result<OttavaRecommendation, OttavaClefChangeError> {
    if max_ledger_threshold == 0 || max_ledger_threshold > 8 {
        return Err(OttavaClefChangeError::InvalidLedgerThreshold);
    }
    if sounding_midis.is_empty() {
        return Ok(OttavaRecommendation {
            recommended_kind: None,
            original_max_ledger_lines: 0,
            adjusted_max_ledger_lines: 0,
            reason_zh: "当前片段无音符，无需八度括弧",
        });
    }

    let mut original_max = 0u8;
    let mut max_step = i32::MIN;
    let mut min_step = i32::MAX;
    for &midi in sounding_midis {
        let resolved = resolve_pitch_on_clef(midi, clef, None)?;
        if resolved.ledger_lines > original_max {
            original_max = resolved.ledger_lines;
        }
        if resolved.staff_step_offset > max_step {
            max_step = resolved.staff_step_offset;
        }
        if resolved.staff_step_offset < min_step {
            min_step = resolved.staff_step_offset;
        }
    }

    if original_max <= max_ledger_threshold {
        return Ok(OttavaRecommendation {
            recommended_kind: None,
            original_max_ledger_lines: original_max,
            adjusted_max_ledger_lines: original_max,
            reason_zh: "加线数量未超阈值，维持原记谱",
        });
    }

    let candidates = if max_step - 8 >= -min_step {
        [
            OttavaBracketKind::OttavaAlta,
            OttavaBracketKind::QuindicesimaAlta,
        ]
    } else {
        [
            OttavaBracketKind::OttavaBassa,
            OttavaBracketKind::QuindicesimaBassa,
        ]
    };

    let mut best_kind: Option<OttavaBracketKind> = None;
    let mut best_max = original_max;
    for candidate in candidates {
        let mut candidate_max = 0u8;
        let mut valid = true;
        for &midi in sounding_midis {
            match resolve_pitch_on_clef(midi, clef, Some(candidate)) {
                Ok(resolved) => {
                    if resolved.ledger_lines > candidate_max {
                        candidate_max = resolved.ledger_lines;
                    }
                }
                Err(_) => {
                    valid = false;
                    break;
                }
            }
        }
        if valid && candidate_max < best_max {
            best_max = candidate_max;
            best_kind = Some(candidate);
            if candidate_max <= max_ledger_threshold {
                break;
            }
        }
    }

    let reason_zh = match best_kind {
        Some(OttavaBracketKind::OttavaAlta) => "高音区加线过多，建议使用高八度括弧",
        Some(OttavaBracketKind::QuindicesimaAlta) => "极高音区加线过多，建议使用高十五度括弧",
        Some(OttavaBracketKind::OttavaBassa) => "低音区加线过多，建议使用低八度括弧",
        Some(OttavaBracketKind::QuindicesimaBassa) => "极低音区加线过多，建议使用低十五度括弧",
        _ => "移位后无法进一步减少加线，维持原记谱",
    };

    Ok(OttavaRecommendation {
        recommended_kind: best_kind,
        original_max_ledger_lines: original_max,
        adjusted_max_ledger_lines: best_max,
        reason_zh,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreOttavaClefEngine {
    ticks_per_measure: u32,
    default_clef: ClefSymbol,
    clef_changes: BTreeMap<(u8, StaffPosition), ClefChangeEntry>,
    clef_ids: BTreeSet<u64>,
    ottava_brackets: BTreeMap<u64, OttavaBracket>,
}

impl ScoreOttavaClefEngine {
    pub fn new(
        ticks_per_measure: u32,
        default_clef: ClefSymbol,
    ) -> Result<Self, OttavaClefChangeError> {
        if ticks_per_measure == 0 {
            return Err(OttavaClefChangeError::InvalidTicksPerMeasure);
        }
        Ok(Self {
            ticks_per_measure,
            default_clef,
            clef_changes: BTreeMap::new(),
            clef_ids: BTreeSet::new(),
            ottava_brackets: BTreeMap::new(),
        })
    }

    pub fn ticks_per_measure(&self) -> u32 {
        self.ticks_per_measure
    }

    pub fn default_clef(&self) -> ClefSymbol {
        self.default_clef
    }

    pub fn clef_change_count(&self) -> usize {
        self.clef_changes.len()
    }

    pub fn ottava_count(&self) -> usize {
        self.ottava_brackets.len()
    }

    pub fn add_clef_change(&mut self, entry: ClefChangeEntry) -> Result<(), OttavaClefChangeError> {
        entry.validate(self.ticks_per_measure)?;
        if self.clef_ids.contains(&entry.id) {
            return Err(OttavaClefChangeError::DuplicateClefChangeId);
        }
        let key = (entry.staff_index, entry.position);
        if self.clef_changes.contains_key(&key) {
            return Err(OttavaClefChangeError::DuplicateClefChangePosition);
        }
        if !entry.kind.allows_same_clef() && entry.kind != ClefChangeKind::Initial {
            let current = self.active_clef_at(entry.staff_index, entry.position);
            if current == entry.clef {
                return Err(OttavaClefChangeError::RedundantClefChange);
            }
        }
        self.clef_ids.insert(entry.id);
        self.clef_changes.insert(key, entry);
        Ok(())
    }

    pub fn add_ottava_bracket(
        &mut self,
        bracket: OttavaBracket,
    ) -> Result<(), OttavaClefChangeError> {
        bracket.validate(self.ticks_per_measure)?;
        if self.ottava_brackets.contains_key(&bracket.id) {
            return Err(OttavaClefChangeError::DuplicateOttavaId);
        }
        for existing in self.ottava_brackets.values() {
            if bracket.kind != OttavaBracketKind::Loco
                && existing.kind != OttavaBracketKind::Loco
                && existing.overlaps(&bracket)
            {
                return Err(OttavaClefChangeError::OverlappingOttavaBracket);
            }
        }
        self.ottava_brackets.insert(bracket.id, bracket);
        Ok(())
    }

    pub fn active_clef_at(&self, staff_index: u8, position: StaffPosition) -> ClefSymbol {
        let mut active = self.default_clef;
        for ((entry_staff, entry_pos), entry) in &self.clef_changes {
            if *entry_staff != staff_index {
                continue;
            }
            if *entry_pos > position {
                break;
            }
            if !entry.kind.allows_same_clef() || entry.clef != active {
                active = entry.clef;
            }
        }
        active
    }

    pub fn active_ottava_at(
        &self,
        staff_index: u8,
        voice_index: u8,
        position: StaffPosition,
    ) -> Option<OttavaBracketKind> {
        let mut active: Option<(StaffPosition, OttavaBracketKind)> = None;
        for bracket in self.ottava_brackets.values() {
            if bracket.staff_index != staff_index || bracket.voice_index != voice_index {
                continue;
            }
            if !bracket.contains_position(position) {
                continue;
            }
            match active {
                None => active = Some((bracket.start, bracket.kind)),
                Some((prev_start, _)) if bracket.start >= prev_start => {
                    active = Some((bracket.start, bracket.kind));
                }
                _ => {}
            }
        }
        match active {
            Some((_, OttavaBracketKind::Loco)) => None,
            Some((_, kind)) => Some(kind),
            None => None,
        }
    }

    pub fn resolve_note(
        &self,
        staff_index: u8,
        voice_index: u8,
        position: StaffPosition,
        sounding_midi: u8,
    ) -> Result<ResolvedPitchDisplay, OttavaClefChangeError> {
        position.validate(self.ticks_per_measure)?;
        let clef = self.active_clef_at(staff_index, position);
        let ottava = self.active_ottava_at(staff_index, voice_index, position);
        resolve_pitch_on_clef(sounding_midi, clef, ottava)
    }

    pub fn plan_mid_measure_clef_spacings(
        &self,
        system_start_measures: &BTreeSet<u32>,
    ) -> Vec<MidMeasureClefSpacing> {
        let mut result = Vec::new();
        for entry in self.clef_changes.values() {
            if entry.kind == ClefChangeKind::Initial {
                continue;
            }
            let glyph_width_sp = entry.clef.default_width_sp() * entry.scale_ratio;
            let requires_cautionary_at_prev_system = entry.position.tick_in_measure == 0
                && system_start_measures.contains(&entry.position.measure_index);
            result.push(MidMeasureClefSpacing {
                clef_change_id: entry.id,
                staff_index: entry.staff_index,
                position: entry.position,
                glyph_width_sp,
                pre_padding_sp: entry.pre_padding_sp,
                post_padding_sp: entry.post_padding_sp,
                total_reserve_sp: entry.reserved_width_sp(),
                requires_cautionary_at_prev_system,
            });
        }
        result
    }

    pub fn split_ottava_across_systems(
        &self,
        bracket_id: u64,
        systems: &[SystemBreakWindow],
        measure_x_sp: &BTreeMap<u32, (f64, f64)>,
    ) -> Result<Vec<OttavaSegment>, OttavaClefChangeError> {
        let bracket = self
            .ottava_brackets
            .get(&bracket_id)
            .ok_or(OttavaClefChangeError::OttavaBracketNotFound)?;
        if measure_x_sp.is_empty() {
            return Err(OttavaClefChangeError::EmptyMeasureWidthTable);
        }
        for system in systems {
            system.validate()?;
        }

        let end_measure_inclusive = if bracket.end.tick_in_measure == 0
            && bracket.end.measure_index > bracket.start.measure_index
        {
            bracket.end.measure_index - 1
        } else {
            bracket.end.measure_index
        };

        let y_offset_sp = match bracket.placement {
            OttavaPlacement::Above => bracket.vertical_clearance_sp,
            OttavaPlacement::Below => -bracket.vertical_clearance_sp,
        };

        let mut segments = Vec::new();
        let mut emitted = 0usize;
        for system in systems {
            if system.end_measure < bracket.start.measure_index
                || system.start_measure > end_measure_inclusive
            {
                continue;
            }
            let seg_start_measure = system.start_measure.max(bracket.start.measure_index);
            let seg_end_measure = system.end_measure.min(end_measure_inclusive);
            let is_first = seg_start_measure == bracket.start.measure_index;
            let is_last = seg_end_measure == end_measure_inclusive;

            let x_start_sp = if is_first {
                let (m_start, m_end) = measure_x_sp
                    .get(&seg_start_measure)
                    .copied()
                    .ok_or(OttavaClefChangeError::MeasureWidthMissing)?;
                let frac =
                    f64::from(bracket.start.tick_in_measure) / f64::from(self.ticks_per_measure);
                m_start + (m_end - m_start) * frac
            } else {
                system.start_x_sp
            };

            let x_end_sp = if is_last {
                let (m_start, m_end) = measure_x_sp
                    .get(&seg_end_measure)
                    .copied()
                    .ok_or(OttavaClefChangeError::MeasureWidthMissing)?;
                let end_frac = if bracket.end.tick_in_measure == 0
                    && bracket.end.measure_index > seg_end_measure
                {
                    1.0
                } else {
                    f64::from(bracket.end.tick_in_measure) / f64::from(self.ticks_per_measure)
                };
                m_start + (m_end - m_start) * end_frac
            } else {
                system.end_x_sp + system.overhang_sp
            };

            let text_label = if emitted == 0 {
                bracket.text_label.clone()
            } else {
                format!("({})", bracket.text_label)
            };

            segments.push(OttavaSegment {
                bracket_id: bracket.id,
                system_index: system.system_index,
                start_measure: seg_start_measure,
                end_measure: seg_end_measure,
                x_start_sp,
                x_end_sp,
                y_offset_sp,
                text_label,
                is_continuation: emitted > 0,
                has_end_hook: is_last && bracket.style.draws_end_hook(),
            });
            emitted += 1;
        }
        Ok(segments)
    }

    pub fn digest_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = fnv_update_u32(hash, self.ticks_per_measure);
        hash = fnv_update_u8(hash, self.default_clef.code_id());
        for entry in self.clef_changes.values() {
            hash = fnv_update_u64(hash, entry.id);
            hash = fnv_update_u8(hash, entry.staff_index);
            hash = fnv_update_u32(hash, entry.position.measure_index);
            hash = fnv_update_u32(hash, entry.position.tick_in_measure);
            hash = fnv_update_u8(hash, entry.clef.code_id());
            hash = fnv_update_u8(hash, entry.kind.code_id());
            hash = fnv_update_u64(hash, entry.scale_ratio.to_bits());
            hash = fnv_update_u64(hash, entry.pre_padding_sp.to_bits());
            hash = fnv_update_u64(hash, entry.post_padding_sp.to_bits());
        }
        for bracket in self.ottava_brackets.values() {
            hash = fnv_update_u64(hash, bracket.id);
            hash = fnv_update_u8(hash, bracket.staff_index);
            hash = fnv_update_u8(hash, bracket.voice_index);
            hash = fnv_update_u8(hash, bracket.kind.code_id());
            hash = fnv_update_u8(hash, bracket.placement.code_id());
            hash = fnv_update_u8(hash, bracket.style.code_id());
            hash = fnv_update_u32(hash, bracket.start.measure_index);
            hash = fnv_update_u32(hash, bracket.start.tick_in_measure);
            hash = fnv_update_u32(hash, bracket.end.measure_index);
            hash = fnv_update_u32(hash, bracket.end.tick_in_measure);
            hash = fnv_update_u64(hash, bracket.vertical_clearance_sp.to_bits());
            hash = fnv_update_bytes(hash, bracket.text_label.as_bytes());
        }
        hash
    }
}

fn fnv_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &byte in bytes {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn fnv_update_u8(hash: u64, value: u8) -> u64 {
    fnv_update_bytes(hash, &[value])
}

fn fnv_update_u32(hash: u64, value: u32) -> u64 {
    fnv_update_bytes(hash, &value.to_le_bytes())
}

fn fnv_update_u64(hash: u64, value: u64) -> u64 {
    fnv_update_bytes(hash, &value.to_le_bytes())
}
