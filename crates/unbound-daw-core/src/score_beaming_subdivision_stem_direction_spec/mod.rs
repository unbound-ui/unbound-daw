use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const PPQ: u32 = 960;
const WHOLE_NOTE_TICKS: u64 = (PPQ as u64) * 4;
const MAX_BEAM_LEVEL: u8 = 4;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;
const QUANTIZE_SCALE: f64 = 10_000.0;
const EPSILON: f64 = 1e-6;

pub fn ppq() -> u32 {
    PPQ
}

pub fn max_beam_level() -> u8 {
    MAX_BEAM_LEVEL
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum BeamingSpecError {
    InvalidTimeSignature { detail: String },
    InvalidConfig { detail: String },
    InvalidEvent { event_id: u32, detail: String },
    InvalidSecondaryBreakLevel { event_id: u32, level: u8 },
}

impl fmt::Display for BeamingSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidTimeSignature { detail } => {
                write!(f, "拍号配置非法：{}", detail)
            }
            Self::InvalidConfig { detail } => {
                write!(f, "符杠排版配置非法：{}", detail)
            }
            Self::InvalidEvent { event_id, detail } => {
                write!(f, "乐谱事件 {} 参数非法：{}", event_id, detail)
            }
            Self::InvalidSecondaryBreakLevel { event_id, level } => {
                write!(
                    f,
                    "乐谱事件 {} 的次级符杠断裂层级 {} 超出允许范围（必须为 2 至 4）",
                    event_id, level
                )
            }
        }
    }
}

impl Error for BeamingSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimeSignatureKind {
    Simple,
    Compound,
    Asymmetric,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimeSignatureSpec {
    pub numerator: u16,
    pub denominator: u16,
    pub custom_beat_groups: Vec<u16>,
    pub common_time_half_bar_eighths: bool,
}

impl TimeSignatureSpec {
    pub fn simple(numerator: u16, denominator: u16) -> Self {
        Self {
            numerator,
            denominator,
            custom_beat_groups: Vec::new(),
            common_time_half_bar_eighths: false,
        }
    }

    pub fn common_time_half_bar() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
            custom_beat_groups: Vec::new(),
            common_time_half_bar_eighths: true,
        }
    }

    pub fn compound(numerator: u16, denominator: u16) -> Self {
        Self {
            numerator,
            denominator,
            custom_beat_groups: Vec::new(),
            common_time_half_bar_eighths: false,
        }
    }

    pub fn asymmetric(numerator: u16, denominator: u16, groups: Vec<u16>) -> Self {
        Self {
            numerator,
            denominator,
            custom_beat_groups: groups,
            common_time_half_bar_eighths: false,
        }
    }

    pub fn kind(&self) -> TimeSignatureKind {
        if !self.custom_beat_groups.is_empty() {
            let is_uniform_three = self.custom_beat_groups.iter().all(|&g| g == 3);
            let is_uniform_one = self.custom_beat_groups.iter().all(|&g| g == 1);
            if is_uniform_three && self.custom_beat_groups.len() >= 2 {
                return TimeSignatureKind::Compound;
            }
            if is_uniform_one {
                return TimeSignatureKind::Simple;
            }
            return TimeSignatureKind::Asymmetric;
        }
        if (self.denominator == 8 || self.denominator == 16)
            && self.numerator >= 6
            && self.numerator % 3 == 0
        {
            TimeSignatureKind::Compound
        } else if self.numerator == 2
            || self.numerator == 3
            || self.numerator == 4
            || self.numerator == 1
        {
            TimeSignatureKind::Simple
        } else {
            TimeSignatureKind::Asymmetric
        }
    }

    pub fn ticks_per_unit(&self) -> Result<u64, BeamingSpecError> {
        if self.denominator == 0 || !self.denominator.is_power_of_two() || self.denominator > 32 {
            return Err(BeamingSpecError::InvalidTimeSignature {
                detail: format!(
                    "拍号分母 {} 无效，必须为 1、2、4、8、16 或 32",
                    self.denominator
                ),
            });
        }
        if self.numerator == 0 {
            return Err(BeamingSpecError::InvalidTimeSignature {
                detail: "拍号分子必须大于 0".to_string(),
            });
        }
        Ok(WHOLE_NOTE_TICKS / (self.denominator as u64))
    }

    pub fn measure_ticks(&self) -> Result<u64, BeamingSpecError> {
        let unit = self.ticks_per_unit()?;
        Ok(unit.saturating_mul(self.numerator as u64))
    }

    pub fn resolve_group_units(&self) -> Result<Vec<u16>, BeamingSpecError> {
        let _ = self.ticks_per_unit()?;
        if !self.custom_beat_groups.is_empty() {
            if self.custom_beat_groups.contains(&0) {
                return Err(BeamingSpecError::InvalidTimeSignature {
                    detail: "自定义拍分组中不得包含 0".to_string(),
                });
            }
            let sum: u32 = self.custom_beat_groups.iter().map(|&v| v as u32).sum();
            if sum != self.numerator as u32 {
                return Err(BeamingSpecError::InvalidTimeSignature {
                    detail: format!(
                        "自定义拍分组总和 {} 与拍号分子 {} 不一致",
                        sum, self.numerator
                    ),
                });
            }
            return Ok(self.custom_beat_groups.clone());
        }

        if (self.denominator == 8 || self.denominator == 16)
            && self.numerator >= 6
            && self.numerator % 3 == 0
        {
            let count = (self.numerator / 3) as usize;
            return Ok(vec![3; count]);
        }

        if self.numerator == 4 && self.denominator == 4 && self.common_time_half_bar_eighths {
            return Ok(vec![2, 2]);
        }

        if self.numerator <= 4 {
            return Ok(vec![1; self.numerator as usize]);
        }

        Err(BeamingSpecError::InvalidTimeSignature {
            detail: format!(
                "非对称拍号 {}/{} 必须显式提供自定义拍分组（例如 5/8 传入 [2, 3] 或 [3, 2]）",
                self.numerator, self.denominator
            ),
        })
    }

    pub fn beat_group_windows(&self) -> Result<Vec<BeatGroupWindow>, BeamingSpecError> {
        let unit_ticks = self.ticks_per_unit()?;
        let units = self.resolve_group_units()?;
        let mut cursor = 0u64;
        let mut windows = Vec::with_capacity(units.len());
        for (idx, count) in units.into_iter().enumerate() {
            let span = unit_ticks.saturating_mul(count as u64);
            let sub_beat_ticks = if count > 1 && self.denominator == 4 {
                unit_ticks
            } else if count >= 3 && self.denominator == 8 {
                unit_ticks
            } else {
                (span / 2).max(60)
            };
            windows.push(BeatGroupWindow {
                group_index: idx as u16,
                start_tick: cursor,
                end_tick: cursor + span,
                unit_count: count,
                sub_beat_ticks,
            });
            cursor += span;
        }
        Ok(windows)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BeatGroupWindow {
    pub group_index: u16,
    pub start_tick: u64,
    pub end_tick: u64,
    pub unit_count: u16,
    pub sub_beat_ticks: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RestBeamingPolicy {
    Break,
    Continue,
    Stemlet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum CrossBeatPolicy {
    StrictBeatBoundary,
    AllowExplicitBridge,
    AllowSyncopatedCrossBeat,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BeamingNoteValue {
    QuarterOrLonger,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
}

impl BeamingNoteValue {
    pub fn beam_level(self) -> u8 {
        match self {
            Self::QuarterOrLonger => 0,
            Self::Eighth => 1,
            Self::Sixteenth => 2,
            Self::ThirtySecond => 3,
            Self::SixtyFourth => 4,
        }
    }

    pub fn base_ticks(self) -> u64 {
        match self {
            Self::QuarterOrLonger => PPQ as u64,
            Self::Eighth => (PPQ / 2) as u64,
            Self::Sixteenth => (PPQ / 4) as u64,
            Self::ThirtySecond => (PPQ / 8) as u64,
            Self::SixtyFourth => (PPQ / 16) as u64,
        }
    }

    pub fn is_beamable(self) -> bool {
        self.beam_level() > 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum VoiceRole {
    Single,
    VoiceOne,
    VoiceTwo,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StemDirection {
    Up,
    Down,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum StemArbitrationReason {
    ForcedOverride,
    VoiceOneDefaultUp,
    VoiceTwoDefaultDown,
    CrossStaffKnee,
    FurthestNoteDominance,
    MeanDistanceDominance,
    TieBreakDefaultDown,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BeamletDirection {
    Left,
    Right,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamingConfig {
    pub rest_policy: RestBeamingPolicy,
    pub cross_beat_policy: CrossBeatPolicy,
    pub allow_cross_staff_knees: bool,
    pub subdivide_secondary_beams: bool,
    pub max_beam_slope: f64,
    pub wedge_collision_guard_spaces: f64,
    pub beam_thickness_spaces: f64,
    pub beam_gap_spaces: f64,
    pub min_stem_length_spaces: f64,
    pub beamlet_length_spaces: f64,
    pub stemlet_length_spaces: f64,
    pub cross_staff_distance_spaces: f64,
}

impl Default for BeamingConfig {
    fn default() -> Self {
        Self {
            rest_policy: RestBeamingPolicy::Break,
            cross_beat_policy: CrossBeatPolicy::StrictBeatBoundary,
            allow_cross_staff_knees: true,
            subdivide_secondary_beams: true,
            max_beam_slope: 0.25,
            wedge_collision_guard_spaces: 0.25,
            beam_thickness_spaces: 0.5,
            beam_gap_spaces: 0.25,
            min_stem_length_spaces: 3.5,
            beamlet_length_spaces: 1.1,
            stemlet_length_spaces: 1.25,
            cross_staff_distance_spaces: 10.0,
        }
    }
}

impl BeamingConfig {
    pub fn validate(&self) -> Result<(), BeamingSpecError> {
        if !self.max_beam_slope.is_finite()
            || self.max_beam_slope <= 0.0
            || self.max_beam_slope > 0.5
        {
            return Err(BeamingSpecError::InvalidConfig {
                detail: "最大符杠斜率必须为有限数值且位于 (0.0, 0.5] 区间内".to_string(),
            });
        }
        if !self.wedge_collision_guard_spaces.is_finite() || self.wedge_collision_guard_spaces < 0.0
        {
            return Err(BeamingSpecError::InvalidConfig {
                detail: "楔形碰撞防呆容差必须为非负有限数值".to_string(),
            });
        }
        if !self.beam_thickness_spaces.is_finite() || self.beam_thickness_spaces <= 0.0 {
            return Err(BeamingSpecError::InvalidConfig {
                detail: "符杠厚度必须为正有限数值".to_string(),
            });
        }
        if !self.beam_gap_spaces.is_finite() || self.beam_gap_spaces <= 0.0 {
            return Err(BeamingSpecError::InvalidConfig {
                detail: "符杠层间距必须为正有限数值".to_string(),
            });
        }
        if !self.min_stem_length_spaces.is_finite() || self.min_stem_length_spaces < 2.0 {
            return Err(BeamingSpecError::InvalidConfig {
                detail: "最小符干长度必须为有限数值且不小于 2.0 谱间".to_string(),
            });
        }
        if !self.beamlet_length_spaces.is_finite() || self.beamlet_length_spaces <= 0.0 {
            return Err(BeamingSpecError::InvalidConfig {
                detail: "次级短杠长度必须为正有限数值".to_string(),
            });
        }
        if !self.stemlet_length_spaces.is_finite() || self.stemlet_length_spaces <= 0.0 {
            return Err(BeamingSpecError::InvalidConfig {
                detail: "休止符短符干长度必须为正有限数值".to_string(),
            });
        }
        if !self.cross_staff_distance_spaces.is_finite() || self.cross_staff_distance_spaces < 6.0 {
            return Err(BeamingSpecError::InvalidConfig {
                detail: "跨谱表间距必须为有限数值且不小于 6.0 谱间".to_string(),
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ScoreEventInput {
    pub event_id: u32,
    pub voice: VoiceRole,
    pub staff_index: u8,
    pub onset_tick: u64,
    pub duration_ticks: u64,
    pub note_value: BeamingNoteValue,
    pub is_rest: bool,
    pub staff_positions: Vec<i8>,
    pub x_spaces: f64,
    pub forced_stem: Option<StemDirection>,
    pub beam_break_before: bool,
    pub explicit_beam_bridge_next: bool,
    pub secondary_break_level: Option<u8>,
}

impl ScoreEventInput {
    pub fn note(
        event_id: u32,
        onset_tick: u64,
        note_value: BeamingNoteValue,
        staff_position: i8,
        x_spaces: f64,
    ) -> Self {
        Self {
            event_id,
            voice: VoiceRole::Single,
            staff_index: 0,
            onset_tick,
            duration_ticks: note_value.base_ticks(),
            note_value,
            is_rest: false,
            staff_positions: vec![staff_position],
            x_spaces,
            forced_stem: None,
            beam_break_before: false,
            explicit_beam_bridge_next: false,
            secondary_break_level: None,
        }
    }

    pub fn rest(
        event_id: u32,
        onset_tick: u64,
        note_value: BeamingNoteValue,
        x_spaces: f64,
    ) -> Self {
        Self {
            event_id,
            voice: VoiceRole::Single,
            staff_index: 0,
            onset_tick,
            duration_ticks: note_value.base_ticks(),
            note_value,
            is_rest: true,
            staff_positions: Vec::new(),
            x_spaces,
            forced_stem: None,
            beam_break_before: false,
            explicit_beam_bridge_next: false,
            secondary_break_level: None,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StemGeometry {
    pub event_id: u32,
    pub staff_index: u8,
    pub is_stemlet: bool,
    pub direction: StemDirection,
    pub x_spaces: f64,
    pub start_y_spaces: f64,
    pub end_y_spaces: f64,
    pub length_spaces: f64,
    pub ledger_extension_applied: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamSegment {
    pub level: u8,
    pub start_event_id: u32,
    pub end_event_id: u32,
    pub start_x_spaces: f64,
    pub end_x_spaces: f64,
    pub start_y_spaces: f64,
    pub end_y_spaces: f64,
    pub thickness_spaces: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamletHook {
    pub level: u8,
    pub event_id: u32,
    pub direction: BeamletDirection,
    pub start_x_spaces: f64,
    pub end_x_spaces: f64,
    pub start_y_spaces: f64,
    pub end_y_spaces: f64,
    pub length_spaces: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamGroupLayout {
    pub group_id: u32,
    pub voice: VoiceRole,
    pub event_ids: Vec<u32>,
    pub beat_group_indices: Vec<u16>,
    pub crosses_beat_boundary: bool,
    pub is_cross_staff_knee: bool,
    pub primary_stem_direction: StemDirection,
    pub arbitration_reason: StemArbitrationReason,
    pub raw_slope: f64,
    pub final_slope: f64,
    pub slope_clamped: bool,
    pub wedge_guard_applied: bool,
    pub max_level: u8,
    pub stems: Vec<StemGeometry>,
    pub segments: Vec<BeamSegment>,
    pub beamlets: Vec<BeamletHook>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BeamingLayoutReport {
    pub time_signature: TimeSignatureSpec,
    pub measure_ticks: u64,
    pub beat_groups: Vec<BeatGroupWindow>,
    pub groups: Vec<BeamGroupLayout>,
    pub unbeamed_event_ids: Vec<u32>,
    pub voice_group_counts: BTreeMap<VoiceRole, usize>,
    pub level_segment_counts: BTreeMap<u8, usize>,
    pub beamlet_direction_counts: BTreeMap<BeamletDirection, usize>,
    pub cross_staff_group_ids: BTreeSet<u32>,
    pub cross_beat_group_ids: BTreeSet<u32>,
    pub layout_digest_fnv1a64: u64,
}

pub fn compute_beaming_layout(
    time_signature: &TimeSignatureSpec,
    events: &[ScoreEventInput],
    config: &BeamingConfig,
) -> Result<BeamingLayoutReport, BeamingSpecError> {
    config.validate()?;
    let measure_ticks = time_signature.measure_ticks()?;
    let beat_groups = time_signature.beat_group_windows()?;
    validate_events(events, measure_ticks)?;

    let mut by_voice: BTreeMap<VoiceRole, Vec<&ScoreEventInput>> = BTreeMap::new();
    for ev in events {
        by_voice.entry(ev.voice).or_default().push(ev);
    }

    let mut groups: Vec<BeamGroupLayout> = Vec::new();
    let mut unbeamed_event_ids: Vec<u32> = Vec::new();
    let mut next_group_id = 1u32;

    for (voice, mut voice_events) in by_voice {
        voice_events.sort_by_key(|e| (e.onset_tick, e.event_id));
        validate_voice_monotonicity(&voice_events)?;

        let runs = partition_voice_into_beam_runs(&voice_events, &beat_groups, config);
        for run in runs {
            let trimmed = trim_outer_rests(&run);
            let note_count = trimmed.iter().filter(|e| !e.is_rest).count();
            if note_count < 2 {
                for ev in run {
                    unbeamed_event_ids.push(ev.event_id);
                }
                continue;
            }
            let leading_rests: Vec<u32> = run
                .iter()
                .take_while(|e| e.is_rest)
                .map(|e| e.event_id)
                .collect();
            let trailing_rests: Vec<u32> = run
                .iter()
                .rev()
                .take_while(|e| e.is_rest)
                .map(|e| e.event_id)
                .collect();
            for rid in leading_rests {
                unbeamed_event_ids.push(rid);
            }
            for rid in trailing_rests.into_iter().rev() {
                unbeamed_event_ids.push(rid);
            }

            let group_layout =
                build_beam_group_layout(next_group_id, voice, &trimmed, &beat_groups, config);
            next_group_id += 1;
            groups.push(group_layout);
        }
    }

    unbeamed_event_ids.sort_unstable();

    let mut voice_group_counts: BTreeMap<VoiceRole, usize> = BTreeMap::new();
    let mut level_segment_counts: BTreeMap<u8, usize> = BTreeMap::new();
    let mut beamlet_direction_counts: BTreeMap<BeamletDirection, usize> = BTreeMap::new();
    let mut cross_staff_group_ids: BTreeSet<u32> = BTreeSet::new();
    let mut cross_beat_group_ids: BTreeSet<u32> = BTreeSet::new();

    for group in &groups {
        *voice_group_counts.entry(group.voice).or_insert(0) += 1;
        for seg in &group.segments {
            *level_segment_counts.entry(seg.level).or_insert(0) += 1;
        }
        for hook in &group.beamlets {
            *beamlet_direction_counts.entry(hook.direction).or_insert(0) += 1;
        }
        if group.is_cross_staff_knee {
            cross_staff_group_ids.insert(group.group_id);
        }
        if group.crosses_beat_boundary {
            cross_beat_group_ids.insert(group.group_id);
        }
    }

    let layout_digest_fnv1a64 =
        compute_layout_digest(time_signature, measure_ticks, &groups, &unbeamed_event_ids);

    Ok(BeamingLayoutReport {
        time_signature: time_signature.clone(),
        measure_ticks,
        beat_groups,
        groups,
        unbeamed_event_ids,
        voice_group_counts,
        level_segment_counts,
        beamlet_direction_counts,
        cross_staff_group_ids,
        cross_beat_group_ids,
        layout_digest_fnv1a64,
    })
}

fn validate_events(events: &[ScoreEventInput], measure_ticks: u64) -> Result<(), BeamingSpecError> {
    let mut seen_ids: BTreeSet<u32> = BTreeSet::new();
    for ev in events {
        if !seen_ids.insert(ev.event_id) {
            return Err(BeamingSpecError::InvalidEvent {
                event_id: ev.event_id,
                detail: "存在重复的事件编号".to_string(),
            });
        }
        if ev.duration_ticks == 0 {
            return Err(BeamingSpecError::InvalidEvent {
                event_id: ev.event_id,
                detail: "事件时长必须大于 0".to_string(),
            });
        }
        if ev.onset_tick.saturating_add(ev.duration_ticks) > measure_ticks {
            return Err(BeamingSpecError::InvalidEvent {
                event_id: ev.event_id,
                detail: format!(
                    "事件时间范围 [{}..{}] 超出小节总时长 {}",
                    ev.onset_tick,
                    ev.onset_tick.saturating_add(ev.duration_ticks),
                    measure_ticks
                ),
            });
        }
        if !ev.x_spaces.is_finite() {
            return Err(BeamingSpecError::InvalidEvent {
                event_id: ev.event_id,
                detail: "水平排版坐标必须为有限数值".to_string(),
            });
        }
        if ev.is_rest && !ev.staff_positions.is_empty() {
            return Err(BeamingSpecError::InvalidEvent {
                event_id: ev.event_id,
                detail: "休止符不得携带五线谱音高位置".to_string(),
            });
        }
        if !ev.is_rest && ev.staff_positions.is_empty() {
            return Err(BeamingSpecError::InvalidEvent {
                event_id: ev.event_id,
                detail: "音符事件至少需要包含一个五线谱音高位置".to_string(),
            });
        }
        if ev.staff_index > 1 {
            return Err(BeamingSpecError::InvalidEvent {
                event_id: ev.event_id,
                detail: format!(
                    "谱表索引 {} 超出支持范围（仅支持 0 上谱表或 1 下谱表）",
                    ev.staff_index
                ),
            });
        }
        if let Some(level) = ev.secondary_break_level {
            if !(2..=MAX_BEAM_LEVEL).contains(&level) {
                return Err(BeamingSpecError::InvalidSecondaryBreakLevel {
                    event_id: ev.event_id,
                    level,
                });
            }
        }
    }
    Ok(())
}

fn validate_voice_monotonicity(voice_events: &[&ScoreEventInput]) -> Result<(), BeamingSpecError> {
    for pair in voice_events.windows(2) {
        let prev = pair[0];
        let curr = pair[1];
        if curr.onset_tick < prev.onset_tick.saturating_add(prev.duration_ticks) {
            return Err(BeamingSpecError::InvalidEvent {
                event_id: curr.event_id,
                detail: format!(
                    "同声部事件起始位置 {} 与前一事件 {} 发生时值重叠",
                    curr.onset_tick, prev.event_id
                ),
            });
        }
        if curr.x_spaces <= prev.x_spaces {
            return Err(BeamingSpecError::InvalidEvent {
                event_id: curr.event_id,
                detail: format!(
                    "同声部水平坐标必须严格递增（当前 {} 不大于前一项 {}）",
                    curr.x_spaces, prev.x_spaces
                ),
            });
        }
    }
    Ok(())
}

fn locate_beat_group_index(onset_tick: u64, beat_groups: &[BeatGroupWindow]) -> u16 {
    for win in beat_groups {
        if onset_tick >= win.start_tick && onset_tick < win.end_tick {
            return win.group_index;
        }
    }
    beat_groups.last().map(|w| w.group_index).unwrap_or(0)
}

fn partition_voice_into_beam_runs<'a>(
    voice_events: &[&'a ScoreEventInput],
    beat_groups: &[BeatGroupWindow],
    config: &BeamingConfig,
) -> Vec<Vec<&'a ScoreEventInput>> {
    let mut runs: Vec<Vec<&'a ScoreEventInput>> = Vec::new();
    let mut current: Vec<&'a ScoreEventInput> = Vec::new();

    for &ev in voice_events {
        if !ev.note_value.is_beamable() {
            if !current.is_empty() {
                runs.push(std::mem::take(&mut current));
            }
            runs.push(vec![ev]);
            continue;
        }

        if ev.is_rest && config.rest_policy == RestBeamingPolicy::Break {
            if !current.is_empty() {
                runs.push(std::mem::take(&mut current));
            }
            runs.push(vec![ev]);
            continue;
        }

        let should_split = if let Some(&prev) = current.last() {
            if ev.beam_break_before {
                true
            } else {
                let prev_bg = locate_beat_group_index(prev.onset_tick, beat_groups);
                let curr_bg = locate_beat_group_index(ev.onset_tick, beat_groups);
                if prev_bg != curr_bg {
                    match config.cross_beat_policy {
                        CrossBeatPolicy::StrictBeatBoundary => true,
                        CrossBeatPolicy::AllowExplicitBridge => !prev.explicit_beam_bridge_next,
                        CrossBeatPolicy::AllowSyncopatedCrossBeat => {
                            let contiguous = prev.onset_tick + prev.duration_ticks == ev.onset_tick;
                            let prev_end_in_curr = prev.onset_tick + prev.duration_ticks
                                > beat_groups
                                    .get(prev_bg as usize)
                                    .map(|w| w.end_tick)
                                    .unwrap_or(u64::MAX);
                            !(prev.explicit_beam_bridge_next || (contiguous && prev_end_in_curr))
                        }
                    }
                } else {
                    false
                }
            }
        } else {
            false
        };

        if should_split && !current.is_empty() {
            runs.push(std::mem::take(&mut current));
        }
        current.push(ev);
    }

    if !current.is_empty() {
        runs.push(current);
    }
    runs
}

fn trim_outer_rests<'a>(run: &[&'a ScoreEventInput]) -> Vec<&'a ScoreEventInput> {
    let first_note = run.iter().position(|e| !e.is_rest);
    let last_note = run.iter().rposition(|e| !e.is_rest);
    match (first_note, last_note) {
        (Some(start), Some(end)) if start <= end => run[start..=end].to_vec(),
        _ => Vec::new(),
    }
}

fn staff_pos_to_global_y(staff_index: u8, staff_pos: i8, config: &BeamingConfig) -> f64 {
    let local_y = (staff_pos as f64) * 0.5;
    if staff_index == 0 {
        local_y
    } else {
        local_y - config.cross_staff_distance_spaces
    }
}

fn arbitrate_stem_direction(
    voice: VoiceRole,
    events: &[&ScoreEventInput],
    config: &BeamingConfig,
) -> (StemDirection, StemArbitrationReason, bool) {
    let staff_set: BTreeSet<u8> = events
        .iter()
        .filter(|e| !e.is_rest)
        .map(|e| e.staff_index)
        .collect();
    let has_cross_staff = staff_set.len() > 1;

    let forced_dirs: BTreeSet<StemDirection> = events
        .iter()
        .filter(|e| !e.is_rest)
        .filter_map(|e| e.forced_stem)
        .collect();
    if forced_dirs.len() == 1 {
        if let Some(&dir) = forced_dirs.iter().next() {
            return (dir, StemArbitrationReason::ForcedOverride, false);
        }
    }

    if has_cross_staff && config.allow_cross_staff_knees {
        return (
            StemDirection::Down,
            StemArbitrationReason::CrossStaffKnee,
            true,
        );
    }

    match voice {
        VoiceRole::VoiceOne => {
            return (
                StemDirection::Up,
                StemArbitrationReason::VoiceOneDefaultUp,
                false,
            );
        }
        VoiceRole::VoiceTwo => {
            return (
                StemDirection::Down,
                StemArbitrationReason::VoiceTwoDefaultDown,
                false,
            );
        }
        VoiceRole::Single => {}
    }

    let mut max_pos = i8::MIN;
    let mut min_pos = i8::MAX;
    let mut sum_pos: i64 = 0;

    for ev in events.iter().filter(|e| !e.is_rest) {
        for &pos in &ev.staff_positions {
            if pos > max_pos {
                max_pos = pos;
            }
            if pos < min_pos {
                min_pos = pos;
            }
            sum_pos += pos as i64;
        }
    }

    let max_above = (max_pos as i32).max(0);
    let max_below = (-(min_pos as i32)).max(0);

    if max_above > max_below {
        (
            StemDirection::Down,
            StemArbitrationReason::FurthestNoteDominance,
            false,
        )
    } else if max_below > max_above {
        (
            StemDirection::Up,
            StemArbitrationReason::FurthestNoteDominance,
            false,
        )
    } else if sum_pos > 0 {
        (
            StemDirection::Down,
            StemArbitrationReason::MeanDistanceDominance,
            false,
        )
    } else if sum_pos < 0 {
        (
            StemDirection::Up,
            StemArbitrationReason::MeanDistanceDominance,
            false,
        )
    } else {
        (
            StemDirection::Down,
            StemArbitrationReason::TieBreakDefaultDown,
            false,
        )
    }
}

fn note_anchor_y(
    ev: &ScoreEventInput,
    direction: StemDirection,
    config: &BeamingConfig,
) -> (f64, f64) {
    let mut top = f64::NEG_INFINITY;
    let mut bottom = f64::INFINITY;
    for &pos in &ev.staff_positions {
        let y = staff_pos_to_global_y(ev.staff_index, pos, config);
        if y > top {
            top = y;
        }
        if y < bottom {
            bottom = y;
        }
    }
    match direction {
        StemDirection::Up => (bottom, top),
        StemDirection::Down => (top, bottom),
    }
}

fn is_arch_or_valley(ys: &[f64]) -> bool {
    if ys.len() < 3 {
        return false;
    }
    let first = ys[0];
    let last = ys[ys.len() - 1];
    let max_end = first.max(last);
    let min_end = first.min(last);
    let has_strict_peak = ys[1..ys.len() - 1].iter().any(|&y| y > max_end + EPSILON);
    let has_strict_valley = ys[1..ys.len() - 1].iter().any(|&y| y < min_end - EPSILON);
    has_strict_peak || has_strict_valley
}

fn build_beam_group_layout(
    group_id: u32,
    voice: VoiceRole,
    events: &[&ScoreEventInput],
    beat_groups: &[BeatGroupWindow],
    config: &BeamingConfig,
) -> BeamGroupLayout {
    let (primary_dir, reason, is_cross_staff_knee) =
        arbitrate_stem_direction(voice, events, config);

    let mut beat_idx_set: BTreeSet<u16> = BTreeSet::new();
    for ev in events {
        beat_idx_set.insert(locate_beat_group_index(ev.onset_tick, beat_groups));
    }
    let beat_group_indices: Vec<u16> = beat_idx_set.into_iter().collect();
    let crosses_beat_boundary = beat_group_indices.len() > 1;

    let max_level = events
        .iter()
        .filter(|e| !e.is_rest)
        .map(|e| e.note_value.beam_level())
        .max()
        .unwrap_or(1);

    let notes: Vec<&ScoreEventInput> = events.iter().copied().filter(|e| !e.is_rest).collect();
    let first_note = notes[0];
    let last_note = notes[notes.len() - 1];
    let dx = (last_note.x_spaces - first_note.x_spaces).max(EPSILON);

    let (raw_slope, final_slope, slope_clamped, wedge_guard_applied, beam_intercept_y) =
        if is_cross_staff_knee {
            let y_mid = -config.cross_staff_distance_spaces * 0.5;
            let raw = 0.0;
            (raw, 0.0, false, false, y_mid)
        } else {
            let contour_ys: Vec<f64> = notes
                .iter()
                .map(|ev| {
                    let (_, outer) = note_anchor_y(ev, primary_dir, config);
                    outer
                })
                .collect();
            let raw = (contour_ys[contour_ys.len() - 1] - contour_ys[0]) / dx;
            let mut slope = if is_arch_or_valley(&contour_ys) {
                0.0
            } else {
                raw
            };
            let mut clamped = false;
            if slope > config.max_beam_slope {
                slope = config.max_beam_slope;
                clamped = true;
            } else if slope < -config.max_beam_slope {
                slope = -config.max_beam_slope;
                clamped = true;
            }

            let mut wedge_applied = false;
            let rise = (slope * dx).abs();
            if rise > EPSILON && rise < config.wedge_collision_guard_spaces {
                slope = 0.0;
                wedge_applied = true;
            }

            let extra_levels = max_level.saturating_sub(2) as f64;
            let required_stem_len = config.min_stem_length_spaces
                + extra_levels * (config.beam_thickness_spaces + config.beam_gap_spaces);

            let mut intercept = match primary_dir {
                StemDirection::Up => f64::NEG_INFINITY,
                StemDirection::Down => f64::INFINITY,
            };

            for ev in &notes {
                let (_, outer_y) = note_anchor_y(ev, primary_dir, config);
                let staff_center_y = staff_pos_to_global_y(ev.staff_index, 0, config);
                let target_y = match primary_dir {
                    StemDirection::Up => {
                        let base = outer_y + required_stem_len;
                        if outer_y < staff_center_y - 2.0 {
                            base.max(staff_center_y)
                        } else {
                            base
                        }
                    }
                    StemDirection::Down => {
                        let base = outer_y - required_stem_len;
                        if outer_y > staff_center_y + 2.0 {
                            base.min(staff_center_y)
                        } else {
                            base
                        }
                    }
                };
                let candidate_intercept = target_y - slope * ev.x_spaces;
                match primary_dir {
                    StemDirection::Up => {
                        if candidate_intercept > intercept {
                            intercept = candidate_intercept;
                        }
                    }
                    StemDirection::Down => {
                        if candidate_intercept < intercept {
                            intercept = candidate_intercept;
                        }
                    }
                }
            }

            (raw, slope, clamped, wedge_applied, intercept)
        };

    let beam_y_at = |x: f64| -> f64 { beam_intercept_y + final_slope * x };

    let mut stems: Vec<StemGeometry> = Vec::with_capacity(events.len());
    for &ev in events {
        let by = beam_y_at(ev.x_spaces);
        if ev.is_rest {
            if config.rest_policy == RestBeamingPolicy::Stemlet {
                let dir = if is_cross_staff_knee {
                    if ev.staff_index == 0 {
                        StemDirection::Down
                    } else {
                        StemDirection::Up
                    }
                } else {
                    primary_dir
                };
                let start_y = match dir {
                    StemDirection::Up => by - config.stemlet_length_spaces,
                    StemDirection::Down => by + config.stemlet_length_spaces,
                };
                stems.push(StemGeometry {
                    event_id: ev.event_id,
                    staff_index: ev.staff_index,
                    is_stemlet: true,
                    direction: dir,
                    x_spaces: ev.x_spaces,
                    start_y_spaces: start_y,
                    end_y_spaces: by,
                    length_spaces: (by - start_y).abs(),
                    ledger_extension_applied: false,
                });
            }
            continue;
        }

        let dir = if is_cross_staff_knee {
            if ev.staff_index == 0 {
                StemDirection::Down
            } else {
                StemDirection::Up
            }
        } else {
            primary_dir
        };

        let (start_y, outer_y) = note_anchor_y(ev, dir, config);
        let staff_center_y = staff_pos_to_global_y(ev.staff_index, 0, config);
        let ledger_extension_applied = match dir {
            StemDirection::Up => outer_y < staff_center_y - 2.0 && by >= staff_center_y - EPSILON,
            StemDirection::Down => outer_y > staff_center_y + 2.0 && by <= staff_center_y + EPSILON,
        };

        stems.push(StemGeometry {
            event_id: ev.event_id,
            staff_index: ev.staff_index,
            is_stemlet: false,
            direction: dir,
            x_spaces: ev.x_spaces,
            start_y_spaces: start_y,
            end_y_spaces: by,
            length_spaces: (by - start_y).abs(),
            ledger_extension_applied,
        });
    }

    let (segments, beamlets) = build_beam_segments_and_hooks(
        events,
        beat_groups,
        config,
        primary_dir,
        is_cross_staff_knee,
        max_level,
        final_slope,
        beam_intercept_y,
    );

    BeamGroupLayout {
        group_id,
        voice,
        event_ids: events.iter().map(|e| e.event_id).collect(),
        beat_group_indices,
        crosses_beat_boundary,
        is_cross_staff_knee,
        primary_stem_direction: primary_dir,
        arbitration_reason: reason,
        raw_slope,
        final_slope,
        slope_clamped,
        wedge_guard_applied,
        max_level,
        stems,
        segments,
        beamlets,
    }
}

fn level_y_offset(
    level: u8,
    primary_dir: StemDirection,
    is_cross_staff_knee: bool,
    config: &BeamingConfig,
) -> f64 {
    let step =
        (level.saturating_sub(1) as f64) * (config.beam_thickness_spaces + config.beam_gap_spaces);
    if is_cross_staff_knee {
        return -step;
    }
    match primary_dir {
        StemDirection::Up => -step,
        StemDirection::Down => step,
    }
}

fn sub_beat_bucket(onset_tick: u64, beat_groups: &[BeatGroupWindow]) -> (u16, u64) {
    let bg_idx = locate_beat_group_index(onset_tick, beat_groups);
    if let Some(win) = beat_groups.get(bg_idx as usize) {
        let rel = onset_tick.saturating_sub(win.start_tick);
        let sub = if win.sub_beat_ticks > 0 {
            rel / win.sub_beat_ticks
        } else {
            0
        };
        (bg_idx, sub)
    } else {
        (bg_idx, 0)
    }
}

fn should_break_secondary_between(
    prev: &ScoreEventInput,
    curr: &ScoreEventInput,
    level: u8,
    beat_groups: &[BeatGroupWindow],
    config: &BeamingConfig,
) -> bool {
    if let Some(break_lvl) = curr.secondary_break_level {
        if level >= break_lvl {
            return true;
        }
    }
    if config.subdivide_secondary_beams && level >= 2 {
        let prev_bucket = sub_beat_bucket(prev.onset_tick, beat_groups);
        let curr_bucket = sub_beat_bucket(curr.onset_tick, beat_groups);
        if prev_bucket != curr_bucket {
            return true;
        }
    }
    false
}

fn decide_beamlet_direction(
    idx: usize,
    events: &[&ScoreEventInput],
    beat_groups: &[BeatGroupWindow],
) -> BeamletDirection {
    if idx == 0 {
        return BeamletDirection::Right;
    }
    if idx + 1 == events.len() {
        return BeamletDirection::Left;
    }

    let curr = events[idx];
    let prev = events[idx - 1];
    let next = events[idx + 1];

    if prev.is_rest && !next.is_rest {
        return BeamletDirection::Right;
    }
    if next.is_rest && !prev.is_rest {
        return BeamletDirection::Left;
    }

    let curr_bucket = sub_beat_bucket(curr.onset_tick, beat_groups);
    let prev_bucket = sub_beat_bucket(prev.onset_tick, beat_groups);
    let next_bucket = sub_beat_bucket(next.onset_tick, beat_groups);

    if prev_bucket == curr_bucket && next_bucket != curr_bucket {
        return BeamletDirection::Left;
    }
    if next_bucket == curr_bucket && prev_bucket != curr_bucket {
        return BeamletDirection::Right;
    }

    if prev.duration_ticks > curr.duration_ticks && next.duration_ticks <= curr.duration_ticks {
        return BeamletDirection::Left;
    }
    if next.duration_ticks > curr.duration_ticks && prev.duration_ticks <= curr.duration_ticks {
        return BeamletDirection::Right;
    }

    let prev_is_dotted = prev.duration_ticks > prev.note_value.base_ticks();
    let next_is_dotted = next.duration_ticks > next.note_value.base_ticks();
    if prev_is_dotted && !next_is_dotted {
        return BeamletDirection::Left;
    }
    if next_is_dotted && !prev_is_dotted {
        return BeamletDirection::Right;
    }

    BeamletDirection::Right
}

#[allow(clippy::too_many_arguments)]
fn build_beam_segments_and_hooks(
    events: &[&ScoreEventInput],
    beat_groups: &[BeatGroupWindow],
    config: &BeamingConfig,
    primary_dir: StemDirection,
    is_cross_staff_knee: bool,
    max_level: u8,
    slope: f64,
    intercept_y: f64,
) -> (Vec<BeamSegment>, Vec<BeamletHook>) {
    let mut segments: Vec<BeamSegment> = Vec::new();
    let mut beamlets: Vec<BeamletHook> = Vec::new();

    if let (Some(first), Some(last)) = (
        events.iter().find(|e| !e.is_rest),
        events.iter().rev().find(|e| !e.is_rest),
    ) {
        let start_y = intercept_y + slope * first.x_spaces;
        let end_y = intercept_y + slope * last.x_spaces;
        segments.push(BeamSegment {
            level: 1,
            start_event_id: first.event_id,
            end_event_id: last.event_id,
            start_x_spaces: first.x_spaces,
            end_x_spaces: last.x_spaces,
            start_y_spaces: start_y,
            end_y_spaces: end_y,
            thickness_spaces: config.beam_thickness_spaces,
        });
    }

    for level in 2..=max_level {
        let offset = level_y_offset(level, primary_dir, is_cross_staff_knee, config);
        let mut run_indices: Vec<usize> = Vec::new();

        let flush_run = |indices: &mut Vec<usize>,
                         segs: &mut Vec<BeamSegment>,
                         hooks: &mut Vec<BeamletHook>| {
            if indices.is_empty() {
                return;
            }
            if indices.len() >= 2 {
                let first = events[indices[0]];
                let last = events[indices[indices.len() - 1]];
                segs.push(BeamSegment {
                    level,
                    start_event_id: first.event_id,
                    end_event_id: last.event_id,
                    start_x_spaces: first.x_spaces,
                    end_x_spaces: last.x_spaces,
                    start_y_spaces: intercept_y + slope * first.x_spaces + offset,
                    end_y_spaces: intercept_y + slope * last.x_spaces + offset,
                    thickness_spaces: config.beam_thickness_spaces,
                });
            } else {
                let idx = indices[0];
                let ev = events[idx];
                let dir = decide_beamlet_direction(idx, events, beat_groups);
                let start_x = ev.x_spaces;
                let end_x = match dir {
                    BeamletDirection::Right => start_x + config.beamlet_length_spaces,
                    BeamletDirection::Left => start_x - config.beamlet_length_spaces,
                };
                hooks.push(BeamletHook {
                    level,
                    event_id: ev.event_id,
                    direction: dir,
                    start_x_spaces: start_x,
                    end_x_spaces: end_x,
                    start_y_spaces: intercept_y + slope * start_x + offset,
                    end_y_spaces: intercept_y + slope * end_x + offset,
                    length_spaces: config.beamlet_length_spaces,
                });
            }
            indices.clear();
        };

        for (idx, &ev) in events.iter().enumerate() {
            if ev.is_rest || ev.note_value.beam_level() < level {
                flush_run(&mut run_indices, &mut segments, &mut beamlets);
                continue;
            }
            if let Some(&prev_idx) = run_indices.last() {
                let prev = events[prev_idx];
                if should_break_secondary_between(prev, ev, level, beat_groups, config) {
                    flush_run(&mut run_indices, &mut segments, &mut beamlets);
                }
            }
            run_indices.push(idx);
        }
        flush_run(&mut run_indices, &mut segments, &mut beamlets);
    }

    (segments, beamlets)
}

fn fnv1a_update_bytes(mut hash: u64, bytes: &[u8]) -> u64 {
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn fnv1a_update_u64(hash: u64, value: u64) -> u64 {
    fnv1a_update_bytes(hash, &value.to_le_bytes())
}

fn fnv1a_update_f64(hash: u64, value: f64) -> u64 {
    let quantized = (value * QUANTIZE_SCALE).round() as i64;
    fnv1a_update_bytes(hash, &quantized.to_le_bytes())
}

fn compute_layout_digest(
    time_signature: &TimeSignatureSpec,
    measure_ticks: u64,
    groups: &[BeamGroupLayout],
    unbeamed_event_ids: &[u32],
) -> u64 {
    let mut h = FNV1A_OFFSET_BASIS;
    h = fnv1a_update_u64(h, time_signature.numerator as u64);
    h = fnv1a_update_u64(h, time_signature.denominator as u64);
    h = fnv1a_update_u64(h, measure_ticks);
    for &g in &time_signature.custom_beat_groups {
        h = fnv1a_update_u64(h, g as u64);
    }
    for group in groups {
        h = fnv1a_update_u64(h, group.group_id as u64);
        h = fnv1a_update_u64(h, group.voice as u64);
        h = fnv1a_update_u64(h, group.primary_stem_direction as u64);
        h = fnv1a_update_u64(h, group.arbitration_reason as u64);
        h = fnv1a_update_u64(h, u64::from(group.crosses_beat_boundary));
        h = fnv1a_update_u64(h, u64::from(group.is_cross_staff_knee));
        h = fnv1a_update_f64(h, group.final_slope);
        for &eid in &group.event_ids {
            h = fnv1a_update_u64(h, eid as u64);
        }
        for stem in &group.stems {
            h = fnv1a_update_u64(h, stem.event_id as u64);
            h = fnv1a_update_u64(h, stem.direction as u64);
            h = fnv1a_update_u64(h, u64::from(stem.is_stemlet));
            h = fnv1a_update_f64(h, stem.start_y_spaces);
            h = fnv1a_update_f64(h, stem.end_y_spaces);
        }
        for seg in &group.segments {
            h = fnv1a_update_u64(h, seg.level as u64);
            h = fnv1a_update_u64(h, seg.start_event_id as u64);
            h = fnv1a_update_u64(h, seg.end_event_id as u64);
            h = fnv1a_update_f64(h, seg.start_y_spaces);
            h = fnv1a_update_f64(h, seg.end_y_spaces);
        }
        for hook in &group.beamlets {
            h = fnv1a_update_u64(h, hook.level as u64);
            h = fnv1a_update_u64(h, hook.event_id as u64);
            h = fnv1a_update_u64(h, hook.direction as u64);
            h = fnv1a_update_f64(h, hook.end_x_spaces);
            h = fnv1a_update_f64(h, hook.end_y_spaces);
        }
    }
    for &uid in unbeamed_event_ids {
        h = fnv1a_update_u64(h, uid as u64);
    }
    h
}

#[cfg(test)]
mod tests;
