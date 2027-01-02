use std::collections::{BTreeMap, BTreeSet};

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AccentLevel {
    Primary,
    Secondary,
    Weak,
    Mute,
}

impl AccentLevel {
    pub fn code(self) -> &'static str {
        match self {
            Self::Primary => "primary",
            Self::Secondary => "secondary",
            Self::Weak => "weak",
            Self::Mute => "mute",
        }
    }

    pub fn is_audible(self) -> bool {
        !matches!(self, Self::Mute)
    }

    pub fn rank(self) -> u8 {
        match self {
            Self::Primary => 3,
            Self::Secondary => 2,
            Self::Weak => 1,
            Self::Mute => 0,
        }
    }

    pub fn all() -> [Self; 4] {
        [Self::Primary, Self::Secondary, Self::Weak, Self::Mute]
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum TimbreSlot {
    WoodblockHigh,
    WoodblockLow,
    ClickSoft,
    Silent,
}

impl TimbreSlot {
    pub fn code(self) -> &'static str {
        match self {
            Self::WoodblockHigh => "woodblock_high",
            Self::WoodblockLow => "woodblock_low",
            Self::ClickSoft => "click_soft",
            Self::Silent => "silent",
        }
    }

    pub fn is_silent(self) -> bool {
        matches!(self, Self::Silent)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CompoundMeterSpec {
    pub meter_id: String,
    pub numerator: u16,
    pub denominator: u16,
    pub subdivision_factor: u16,
    pub grouping: Vec<u16>,
    pub ticks_per_quarter: u32,
}

impl CompoundMeterSpec {
    pub fn new(
        meter_id: impl Into<String>,
        numerator: u16,
        denominator: u16,
        subdivision_factor: u16,
        grouping: Vec<u16>,
        ticks_per_quarter: u32,
    ) -> Self {
        Self {
            meter_id: meter_id.into(),
            numerator,
            denominator,
            subdivision_factor,
            grouping,
            ticks_per_quarter,
        }
    }

    pub fn group_head_beats(&self) -> BTreeSet<u16> {
        let mut heads = BTreeSet::new();
        let mut cursor: u16 = 0;
        for group_len in &self.grouping {
            heads.insert(cursor);
            cursor = cursor.saturating_add(*group_len);
        }
        heads
    }

    pub fn expected_timing(&self) -> Option<(u64, u64, u64, usize)> {
        if self.numerator == 0
            || self.denominator == 0
            || self.subdivision_factor == 0
            || self.ticks_per_quarter == 0
        {
            return None;
        }
        if !self.denominator.is_power_of_two() || self.denominator > 64 {
            return None;
        }
        let whole_note_ticks = (self.ticks_per_quarter as u64).checked_mul(4)?;
        if whole_note_ticks % (self.denominator as u64) != 0 {
            return None;
        }
        let beat_ticks = whole_note_ticks / (self.denominator as u64);
        if beat_ticks % (self.subdivision_factor as u64) != 0 {
            return None;
        }
        let subdiv_ticks = beat_ticks / (self.subdivision_factor as u64);
        if subdiv_ticks == 0 {
            return None;
        }
        let measure_ticks = beat_ticks.checked_mul(self.numerator as u64)?;
        let total_pulses =
            (self.numerator as usize).checked_mul(self.subdivision_factor as usize)?;
        Some((beat_ticks, subdiv_ticks, measure_ticks, total_pulses))
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccentStep {
    pub pulse_index: usize,
    pub beat_index: u16,
    pub sub_index: u16,
    pub level: AccentLevel,
    pub tick_offset: u64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct AccentSoundMapping {
    pub level: AccentLevel,
    pub timbre: TimbreSlot,
    pub gain_db: f64,
    pub velocity: u8,
}

impl AccentSoundMapping {
    pub fn new(level: AccentLevel, timbre: TimbreSlot, gain_db: f64, velocity: u8) -> Self {
        Self {
            level,
            timbre,
            gain_db,
            velocity,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct MetronomeSubdivPatternSpec {
    pub spec_id: String,
    pub meter: CompoundMeterSpec,
    pub steps: Vec<AccentStep>,
    pub sound_map: BTreeMap<AccentLevel, AccentSoundMapping>,
    pub allow_muted_downbeat: bool,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpecErrorCode {
    InvalidMeter,
    PulseAlignmentMismatch,
    AccentSequenceInvalid,
    TimbreGainInvalid,
    DownbeatMuted,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SpecIssue {
    pub code: SpecErrorCode,
    pub path: String,
    pub message: String,
}

impl SpecIssue {
    fn new(code: SpecErrorCode, path: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code,
            path: path.into(),
            message: message.into(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PatternValidationReport {
    pub spec_id: String,
    pub total_pulses: usize,
    pub measure_ticks: u64,
    pub subdiv_ticks: u64,
    pub audible_pulses: usize,
    pub muted_pulses: usize,
    pub accent_counts: BTreeMap<AccentLevel, usize>,
    pub group_head_indices: BTreeSet<usize>,
    pub issues: Vec<SpecIssue>,
}

impl PatternValidationReport {
    pub fn is_valid(&self) -> bool {
        self.issues.is_empty()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ResolvedPulseEvent {
    pub measure_index: u32,
    pub pulse_index: usize,
    pub absolute_tick: u64,
    pub level: AccentLevel,
    pub timbre: TimbreSlot,
    pub gain_db: f64,
    pub velocity: u8,
    pub audible: bool,
}

pub fn default_sound_map() -> BTreeMap<AccentLevel, AccentSoundMapping> {
    let mut map = BTreeMap::new();
    map.insert(
        AccentLevel::Primary,
        AccentSoundMapping::new(AccentLevel::Primary, TimbreSlot::WoodblockHigh, 0.0, 120),
    );
    map.insert(
        AccentLevel::Secondary,
        AccentSoundMapping::new(AccentLevel::Secondary, TimbreSlot::WoodblockLow, -3.5, 96),
    );
    map.insert(
        AccentLevel::Weak,
        AccentSoundMapping::new(AccentLevel::Weak, TimbreSlot::ClickSoft, -9.0, 68),
    );
    map.insert(
        AccentLevel::Mute,
        AccentSoundMapping::new(AccentLevel::Mute, TimbreSlot::Silent, -96.0, 0),
    );
    map
}

pub fn build_default_pattern_spec(
    spec_id: impl Into<String>,
    meter: CompoundMeterSpec,
) -> Result<MetronomeSubdivPatternSpec, Vec<SpecIssue>> {
    let mut issues = Vec::new();
    validate_meter(&meter, &mut issues);
    let Some((_, subdiv_ticks, _, total_pulses)) = meter.expected_timing() else {
        if issues.is_empty() {
            issues.push(SpecIssue::new(
                SpecErrorCode::InvalidMeter,
                "meter",
                "复合拍号时间基准无法整除细分脉冲",
            ));
        }
        return Err(issues);
    };
    if !issues.is_empty() {
        return Err(issues);
    }

    let group_heads = meter.group_head_beats();
    let mut steps = Vec::with_capacity(total_pulses);
    for pulse_index in 0..total_pulses {
        let beat_index = (pulse_index / (meter.subdivision_factor as usize)) as u16;
        let sub_index = (pulse_index % (meter.subdivision_factor as usize)) as u16;
        let level = if pulse_index == 0 {
            AccentLevel::Primary
        } else if sub_index == 0 && group_heads.contains(&beat_index) {
            AccentLevel::Secondary
        } else {
            AccentLevel::Weak
        };
        let tick_offset = (pulse_index as u64).saturating_mul(subdiv_ticks);
        steps.push(AccentStep {
            pulse_index,
            beat_index,
            sub_index,
            level,
            tick_offset,
        });
    }

    Ok(MetronomeSubdivPatternSpec {
        spec_id: spec_id.into(),
        meter,
        steps,
        sound_map: default_sound_map(),
        allow_muted_downbeat: false,
    })
}

fn validate_meter(meter: &CompoundMeterSpec, issues: &mut Vec<SpecIssue>) {
    if meter.meter_id.trim().is_empty() {
        issues.push(SpecIssue::new(
            SpecErrorCode::InvalidMeter,
            "meter.meter_id",
            "拍号标识不能为空",
        ));
    }
    if meter.numerator == 0 || meter.numerator > 64 {
        issues.push(SpecIssue::new(
            SpecErrorCode::InvalidMeter,
            "meter.numerator",
            "拍号分子必须在 1 到 64 之间",
        ));
    }
    if meter.denominator == 0 || !meter.denominator.is_power_of_two() || meter.denominator > 64 {
        issues.push(SpecIssue::new(
            SpecErrorCode::InvalidMeter,
            "meter.denominator",
            "拍号分母必须为 1 到 64 之间的 2 的幂次",
        ));
    }
    if meter.subdivision_factor == 0 || meter.subdivision_factor > 16 {
        issues.push(SpecIssue::new(
            SpecErrorCode::InvalidMeter,
            "meter.subdivision_factor",
            "细分倍率必须在 1 到 16 之间",
        ));
    }
    if meter.ticks_per_quarter < 24 || meter.ticks_per_quarter > 19200 {
        issues.push(SpecIssue::new(
            SpecErrorCode::InvalidMeter,
            "meter.ticks_per_quarter",
            "每四分音符刻度数必须在 24 到 19200 之间",
        ));
    }
    if meter.grouping.is_empty() {
        issues.push(SpecIssue::new(
            SpecErrorCode::InvalidMeter,
            "meter.grouping",
            "复合拍号分组列表不能为空",
        ));
    } else {
        let mut sum: u32 = 0;
        for (idx, group_len) in meter.grouping.iter().enumerate() {
            if *group_len == 0 {
                issues.push(SpecIssue::new(
                    SpecErrorCode::InvalidMeter,
                    format!("meter.grouping[{idx}]"),
                    "复合拍号分组长度必须大于 0",
                ));
            }
            sum = sum.saturating_add(*group_len as u32);
        }
        if sum != meter.numerator as u32 {
            issues.push(SpecIssue::new(
                SpecErrorCode::InvalidMeter,
                "meter.grouping",
                format!(
                    "复合拍号分组之和为 {sum}，与拍号分子 {} 不一致",
                    meter.numerator
                ),
            ));
        }
    }
    if meter.expected_timing().is_none() {
        issues.push(SpecIssue::new(
            SpecErrorCode::PulseAlignmentMismatch,
            "meter.ticks_per_quarter",
            "当前拍号与细分倍率无法在每四分音符刻度数下精确整除",
        ));
    }
}

fn validate_sound_map(
    sound_map: &BTreeMap<AccentLevel, AccentSoundMapping>,
    issues: &mut Vec<SpecIssue>,
) {
    for level in AccentLevel::all() {
        let Some(entry) = sound_map.get(&level) else {
            issues.push(SpecIssue::new(
                SpecErrorCode::TimbreGainInvalid,
                format!("sound_map.{}", level.code()),
                format!("缺少重音级别 {} 的音色与增益映射", level.code()),
            ));
            continue;
        };
        if entry.level != level {
            issues.push(SpecIssue::new(
                SpecErrorCode::TimbreGainInvalid,
                format!("sound_map.{}.level", level.code()),
                "映射键与条目内部重音级别不一致",
            ));
        }
        if !entry.gain_db.is_finite() {
            issues.push(SpecIssue::new(
                SpecErrorCode::TimbreGainInvalid,
                format!("sound_map.{}.gain_db", level.code()),
                "增益分贝值必须为有限数值",
            ));
            continue;
        }
        if level == AccentLevel::Mute {
            if !entry.timbre.is_silent() {
                issues.push(SpecIssue::new(
                    SpecErrorCode::TimbreGainInvalid,
                    "sound_map.mute.timbre",
                    "静音级别必须映射为静音音色槽位",
                ));
            }
            if entry.velocity != 0 {
                issues.push(SpecIssue::new(
                    SpecErrorCode::TimbreGainInvalid,
                    "sound_map.mute.velocity",
                    "静音级别的力度必须为 0",
                ));
            }
            if entry.gain_db > -60.0 {
                issues.push(SpecIssue::new(
                    SpecErrorCode::TimbreGainInvalid,
                    "sound_map.mute.gain_db",
                    "静音级别的增益必须不高于 -60.0 dB",
                ));
            }
        } else {
            if entry.timbre.is_silent() {
                issues.push(SpecIssue::new(
                    SpecErrorCode::TimbreGainInvalid,
                    format!("sound_map.{}.timbre", level.code()),
                    "可发声重音级别不能映射为静音音色槽位",
                ));
            }
            if entry.velocity == 0 || entry.velocity > 127 {
                issues.push(SpecIssue::new(
                    SpecErrorCode::TimbreGainInvalid,
                    format!("sound_map.{}.velocity", level.code()),
                    "可发声重音级别的力度必须在 1 到 127 之间",
                ));
            }
            if entry.gain_db < -48.0 || entry.gain_db > 6.0 {
                issues.push(SpecIssue::new(
                    SpecErrorCode::TimbreGainInvalid,
                    format!("sound_map.{}.gain_db", level.code()),
                    "可发声重音级别的增益必须在 -48.0 dB 到 +6.0 dB 之间",
                ));
            }
        }
    }

    if let (Some(primary), Some(secondary)) = (
        sound_map.get(&AccentLevel::Primary),
        sound_map.get(&AccentLevel::Secondary),
    ) {
        if primary.gain_db.is_finite()
            && secondary.gain_db.is_finite()
            && primary.gain_db < secondary.gain_db
        {
            issues.push(SpecIssue::new(
                SpecErrorCode::TimbreGainInvalid,
                "sound_map.primary.gain_db",
                "强拍增益不能低于次强拍增益",
            ));
        }
        if primary.velocity < secondary.velocity {
            issues.push(SpecIssue::new(
                SpecErrorCode::TimbreGainInvalid,
                "sound_map.primary.velocity",
                "强拍力度不能低于次强拍力度",
            ));
        }
    }

    if let (Some(secondary), Some(weak)) = (
        sound_map.get(&AccentLevel::Secondary),
        sound_map.get(&AccentLevel::Weak),
    ) {
        if secondary.gain_db.is_finite()
            && weak.gain_db.is_finite()
            && secondary.gain_db < weak.gain_db
        {
            issues.push(SpecIssue::new(
                SpecErrorCode::TimbreGainInvalid,
                "sound_map.secondary.gain_db",
                "次强拍增益不能低于弱拍增益",
            ));
        }
        if secondary.velocity < weak.velocity {
            issues.push(SpecIssue::new(
                SpecErrorCode::TimbreGainInvalid,
                "sound_map.secondary.velocity",
                "次强拍力度不能低于弱拍力度",
            ));
        }
    }
}

pub fn validate_pattern_spec(spec: &MetronomeSubdivPatternSpec) -> PatternValidationReport {
    let mut issues = Vec::new();
    let mut accent_counts = BTreeMap::new();
    let mut group_head_indices = BTreeSet::new();
    for level in AccentLevel::all() {
        accent_counts.insert(level, 0usize);
    }

    if spec.spec_id.trim().is_empty() {
        issues.push(SpecIssue::new(
            SpecErrorCode::AccentSequenceInvalid,
            "spec_id",
            "规范标识不能为空",
        ));
    }

    validate_meter(&spec.meter, &mut issues);
    validate_sound_map(&spec.sound_map, &mut issues);

    let timing = spec.meter.expected_timing();
    let (subdiv_ticks, measure_ticks, expected_pulses) = match timing {
        Some((_, s_ticks, m_ticks, total)) => (s_ticks, m_ticks, total),
        None => (0, 0, 0),
    };

    if expected_pulses > 0 && spec.steps.len() != expected_pulses {
        issues.push(SpecIssue::new(
            SpecErrorCode::AccentSequenceInvalid,
            "steps",
            format!(
                "重音序列长度为 {}，与复合拍号预期脉冲数 {} 不一致",
                spec.steps.len(),
                expected_pulses
            ),
        ));
    }

    let group_heads = spec.meter.group_head_beats();
    let mut audible_pulses: usize = 0;
    let mut muted_pulses: usize = 0;
    let mut primary_count: usize = 0;

    for (idx, step) in spec.steps.iter().enumerate() {
        if step.pulse_index != idx {
            issues.push(SpecIssue::new(
                SpecErrorCode::PulseAlignmentMismatch,
                format!("steps[{idx}].pulse_index"),
                format!("脉冲序号为 {}，预期为 {idx}", step.pulse_index),
            ));
        }

        if spec.meter.subdivision_factor > 0 {
            let expected_beat = (idx / (spec.meter.subdivision_factor as usize)) as u16;
            let expected_sub = (idx % (spec.meter.subdivision_factor as usize)) as u16;
            if step.beat_index != expected_beat || step.sub_index != expected_sub {
                issues.push(SpecIssue::new(
                    SpecErrorCode::PulseAlignmentMismatch,
                    format!("steps[{idx}]"),
                    format!(
                        "拍与细分索引为 ({}, {})，预期为 ({expected_beat}, {expected_sub})",
                        step.beat_index, step.sub_index
                    ),
                ));
            }
            if expected_sub == 0 && group_heads.contains(&expected_beat) {
                group_head_indices.insert(idx);
            }
        }

        if subdiv_ticks > 0 {
            let expected_offset = (idx as u64).saturating_mul(subdiv_ticks);
            if step.tick_offset != expected_offset {
                issues.push(SpecIssue::new(
                    SpecErrorCode::PulseAlignmentMismatch,
                    format!("steps[{idx}].tick_offset"),
                    format!(
                        "脉冲刻度偏移为 {}，预期对齐位置为 {expected_offset}",
                        step.tick_offset
                    ),
                ));
            }
            if step.tick_offset >= measure_ticks {
                issues.push(SpecIssue::new(
                    SpecErrorCode::PulseAlignmentMismatch,
                    format!("steps[{idx}].tick_offset"),
                    "脉冲刻度偏移越过当前小节边界",
                ));
            }
        }

        if idx == 0 && step.level == AccentLevel::Mute && !spec.allow_muted_downbeat {
            issues.push(SpecIssue::new(
                SpecErrorCode::DownbeatMuted,
                "steps[0].level",
                "当前规范不允许小节首拍静音",
            ));
        }

        if step.level == AccentLevel::Primary {
            primary_count = primary_count.saturating_add(1);
        }

        if step.level.is_audible() {
            audible_pulses = audible_pulses.saturating_add(1);
        } else {
            muted_pulses = muted_pulses.saturating_add(1);
        }

        if let Some(count) = accent_counts.get_mut(&step.level) {
            *count = (*count).saturating_add(1);
        }
    }

    if !spec.steps.is_empty() && !spec.allow_muted_downbeat && primary_count == 0 {
        issues.push(SpecIssue::new(
            SpecErrorCode::AccentSequenceInvalid,
            "steps",
            "重音序列至少需要包含一个强拍脉冲",
        ));
    }

    if !spec.steps.is_empty() && audible_pulses == 0 {
        issues.push(SpecIssue::new(
            SpecErrorCode::AccentSequenceInvalid,
            "steps",
            "重音序列不能全部为静音脉冲",
        ));
    }

    PatternValidationReport {
        spec_id: spec.spec_id.clone(),
        total_pulses: spec.steps.len(),
        measure_ticks,
        subdiv_ticks,
        audible_pulses,
        muted_pulses,
        accent_counts,
        group_head_indices,
        issues,
    }
}

pub fn check_pattern_spec(
    spec: &MetronomeSubdivPatternSpec,
) -> Result<PatternValidationReport, Vec<SpecIssue>> {
    let report = validate_pattern_spec(spec);
    if report.is_valid() {
        Ok(report)
    } else {
        Err(report.issues)
    }
}

pub fn resolve_pulse_events(
    spec: &MetronomeSubdivPatternSpec,
    measure_count: u32,
    start_tick: u64,
) -> Result<Vec<ResolvedPulseEvent>, Vec<SpecIssue>> {
    let report = check_pattern_spec(spec)?;
    if measure_count == 0 {
        return Err(vec![SpecIssue::new(
            SpecErrorCode::AccentSequenceInvalid,
            "measure_count",
            "展开小节数必须大于 0",
        )]);
    }

    let capacity = report.total_pulses.checked_mul(measure_count as usize);
    let mut events = Vec::with_capacity(capacity.unwrap_or(0));

    for measure_index in 0..measure_count {
        let Some(measure_offset) = report.measure_ticks.checked_mul(measure_index as u64) else {
            return Err(vec![SpecIssue::new(
                SpecErrorCode::PulseAlignmentMismatch,
                "start_tick",
                "多小节刻度偏移发生溢出",
            )]);
        };
        let Some(measure_start) = start_tick.checked_add(measure_offset) else {
            return Err(vec![SpecIssue::new(
                SpecErrorCode::PulseAlignmentMismatch,
                "start_tick",
                "绝对起始刻度与小节偏移相加发生溢出",
            )]);
        };
        for step in &spec.steps {
            let Some(mapping) = spec.sound_map.get(&step.level) else {
                return Err(vec![SpecIssue::new(
                    SpecErrorCode::TimbreGainInvalid,
                    format!("sound_map.{}", step.level.code()),
                    "缺少对应重音级别的音色与增益映射",
                )]);
            };
            let Some(absolute_tick) = measure_start.checked_add(step.tick_offset) else {
                return Err(vec![SpecIssue::new(
                    SpecErrorCode::PulseAlignmentMismatch,
                    format!("steps[{}].tick_offset", step.pulse_index),
                    "脉冲绝对刻度位置发生溢出",
                )]);
            };
            events.push(ResolvedPulseEvent {
                measure_index,
                pulse_index: step.pulse_index,
                absolute_tick,
                level: step.level,
                timbre: mapping.timbre,
                gain_db: mapping.gain_db,
                velocity: mapping.velocity,
                audible: step.level.is_audible(),
            });
        }
    }

    Ok(events)
}

#[cfg(test)]
mod tests;
