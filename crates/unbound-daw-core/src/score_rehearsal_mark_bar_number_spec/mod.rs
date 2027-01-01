use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

const MAX_MEASURES: usize = 32_768;
const MAX_LABEL_BYTES: usize = 64;
const MAX_REGION_NAME_BYTES: usize = 64;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RehearsalBarNumberError {
    EmptyMeasures,
    MeasureLimitExceeded {
        count: usize,
        limit: usize,
    },
    InvalidPpq {
        ppq: u32,
    },
    InvalidTimeSignature {
        bar_index: usize,
        numerator: u16,
        denominator: u16,
    },
    InvalidPickupDuration {
        bar_index: usize,
        pickup_ticks: u64,
        full_bar_ticks: u64,
    },
    InvalidSplitComplement {
        bar_index: usize,
        first_ticks: u64,
        second_ticks: u64,
        full_bar_ticks: u64,
    },
    UnpairedSplitMeasure {
        bar_index: usize,
    },
    DuplicateSourceMeasureIndex {
        bar_index: usize,
    },
    MeasureOrderNotMonotonic {
        prev_index: usize,
        curr_index: usize,
    },
    ZeroStepBarNumber {
        region_name: String,
    },
    InvalidRegionName {
        name: String,
    },
    InvalidRegionStart {
        region_name: String,
        start_measure_index: usize,
    },
    DuplicateRegionStart {
        start_measure_index: usize,
    },
    InvalidSequenceIndex {
        index: u32,
    },
    InvalidCustomLabel {
        label: String,
    },
    DuplicateRehearsalMarkAtMeasure {
        bar_index: usize,
    },
    DuplicateRehearsalMarkLabel {
        label: String,
    },
    MarkTargetMeasureNotFound {
        bar_index: usize,
    },
    MarkOnPickupDisallowed {
        bar_index: usize,
    },
    NumericOverflow,
}

impl RehearsalBarNumberError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::EmptyMeasures => String::from("小节列表不能为空"),
            Self::MeasureLimitExceeded { count, limit } => {
                format!("小节数量 {count} 超过上限 {limit}")
            }
            Self::InvalidPpq { ppq } => format!("每四分音符脉冲数无效：{ppq}"),
            Self::InvalidTimeSignature {
                bar_index,
                numerator,
                denominator,
            } => format!("第 {bar_index} 小节拍号无效：{numerator}/{denominator}"),
            Self::InvalidPickupDuration {
                bar_index,
                pickup_ticks,
                full_bar_ticks,
            } => format!(
                "第 {bar_index} 小节弱起时值无效：{pickup_ticks} 脉冲（完整小节为 {full_bar_ticks} 脉冲）"
            ),
            Self::InvalidSplitComplement {
                bar_index,
                first_ticks,
                second_ticks,
                full_bar_ticks,
            } => format!(
                "第 {bar_index} 小节拆分补足时值不匹配：{first_ticks} + {second_ticks} != {full_bar_ticks}"
            ),
            Self::UnpairedSplitMeasure { bar_index } => {
                format!("第 {bar_index} 小节存在未配对的拆分小节")
            }
            Self::DuplicateSourceMeasureIndex { bar_index } => {
                format!("物理小节索引重复：{bar_index}")
            }
            Self::MeasureOrderNotMonotonic {
                prev_index,
                curr_index,
            } => format!("物理小节索引未严格递增：{prev_index} -> {curr_index}"),
            Self::ZeroStepBarNumber { region_name } => {
                format!("小节号分段“{region_name}”的显示步长不能为零")
            }
            Self::InvalidRegionName { name } => {
                format!("小节号分段名称无效：“{name}”")
            }
            Self::InvalidRegionStart {
                region_name,
                start_measure_index,
            } => format!("小节号分段“{region_name}”起始小节索引无效：{start_measure_index}"),
            Self::DuplicateRegionStart {
                start_measure_index,
            } => format!("小节号分段起始小节索引重复：{start_measure_index}"),
            Self::InvalidSequenceIndex { index } => format!("排练记号序号无效：{index}"),
            Self::InvalidCustomLabel { label } => {
                format!("排练记号文本无效：“{label}”")
            }
            Self::DuplicateRehearsalMarkAtMeasure { bar_index } => {
                format!("第 {bar_index} 小节存在重复的排练记号")
            }
            Self::DuplicateRehearsalMarkLabel { label } => {
                format!("排练记号标签重复：“{label}”")
            }
            Self::MarkTargetMeasureNotFound { bar_index } => {
                format!("排练记号目标小节不存在：{bar_index}")
            }
            Self::MarkOnPickupDisallowed { bar_index } => {
                format!("当前规则不允许在弱起小节 {bar_index} 放置排练记号")
            }
            Self::NumericOverflow => String::from("编号或脉冲计数发生数值溢出"),
        }
    }
}

impl fmt::Display for RehearsalBarNumberError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl Error for RehearsalBarNumberError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct BarTimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl BarTimeSignature {
    pub fn new(numerator: u16, denominator: u16) -> Result<Self, RehearsalBarNumberError> {
        let sig = Self {
            numerator,
            denominator,
        };
        sig.validate(0)?;
        Ok(sig)
    }

    pub fn validate(&self, bar_index: usize) -> Result<(), RehearsalBarNumberError> {
        let valid_den = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32 | 64);
        if self.numerator == 0 || self.numerator > 64 || !valid_den {
            return Err(RehearsalBarNumberError::InvalidTimeSignature {
                bar_index,
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn ticks_per_bar(
        &self,
        ppq: u32,
        bar_index: usize,
    ) -> Result<u64, RehearsalBarNumberError> {
        if ppq == 0 {
            return Err(RehearsalBarNumberError::InvalidPpq { ppq });
        }
        self.validate(bar_index)?;
        let whole_note = u64::from(ppq)
            .checked_mul(4)
            .ok_or(RehearsalBarNumberError::NumericOverflow)?;
        let numerator_ticks = whole_note
            .checked_mul(u64::from(self.numerator))
            .ok_or(RehearsalBarNumberError::NumericOverflow)?;
        let den = u64::from(self.denominator);
        if numerator_ticks % den != 0 {
            return Err(RehearsalBarNumberError::InvalidTimeSignature {
                bar_index,
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(numerator_ticks / den)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MeasureKind {
    Normal,
    Pickup { actual_ticks: u64 },
    SplitPartA { actual_ticks: u64 },
    SplitPartB { actual_ticks: u64 },
    Hidden,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PhysicalMeasureSpec {
    pub index: usize,
    pub time_sig: BarTimeSignature,
    pub kind: MeasureKind,
    pub is_multi_rest: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BarNumberVisibility {
    EveryBar,
    SystemStartOnly,
    EveryN(u32),
    Hidden,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarNumberRegion {
    pub name: String,
    pub start_measure_index: usize,
    pub first_number: u32,
    pub show_on_pickup: bool,
    pub include_pickup_in_count: bool,
    pub subordinate_suffix_mode: bool,
    pub visibility: BarNumberVisibility,
    pub prefix: String,
    pub suffix: String,
    pub restart_on_split_pair: bool,
}

impl BarNumberRegion {
    pub fn default_region(start_measure_index: usize) -> Self {
        Self {
            name: String::from("主乐章"),
            start_measure_index,
            first_number: 1,
            show_on_pickup: false,
            include_pickup_in_count: false,
            subordinate_suffix_mode: true,
            visibility: BarNumberVisibility::EveryBar,
            prefix: String::new(),
            suffix: String::new(),
            restart_on_split_pair: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedBarNumber {
    pub measure_index: usize,
    pub logical_number: u32,
    pub sub_label: Option<char>,
    pub display_text: String,
    pub is_visible: bool,
    pub is_pickup: bool,
    pub is_split_pair: bool,
    pub actual_ticks: u64,
    pub full_bar_ticks: u64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BarNumberPlan {
    pub entries: Vec<ResolvedBarNumber>,
    pub by_measure: BTreeMap<usize, usize>,
    pub pickup_count: usize,
    pub split_pair_count: usize,
    pub total_logical_bars: u32,
    pub digest_fnv1a64: u64,
}

impl BarNumberPlan {
    pub fn get(&self, measure_index: usize) -> Option<&ResolvedBarNumber> {
        self.by_measure
            .get(&measure_index)
            .and_then(|pos| self.entries.get(*pos))
    }

    pub fn find_by_display(&self, display_text: &str) -> Vec<&ResolvedBarNumber> {
        self.entries
            .iter()
            .filter(|entry| entry.display_text == display_text)
            .collect()
    }

    pub fn visible_entries(&self) -> Vec<&ResolvedBarNumber> {
        self.entries
            .iter()
            .filter(|entry| entry.is_visible)
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RehearsalMarkStyle {
    Letters,
    LettersSkipIO,
    Numbers,
    BarNumbers,
    Custom,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RehearsalMarkLetterMode {
    Spreadsheet,
    Doubled,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RehearsalMarkEnclosure {
    Boxed,
    Circled,
    Bracketed,
    Plain,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RehearsalMarkInput {
    pub measure_index: usize,
    pub override_label: Option<String>,
    pub enclosure: RehearsalMarkEnclosure,
    pub prefix: String,
    pub suffix: String,
    pub note_text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RehearsalMarkConfig {
    pub style: RehearsalMarkStyle,
    pub letter_mode: RehearsalMarkLetterMode,
    pub start_sequence: u32,
    pub default_prefix: String,
    pub default_suffix: String,
    pub enforce_unique_labels: bool,
    pub allow_mark_on_pickup: bool,
}

impl Default for RehearsalMarkConfig {
    fn default() -> Self {
        Self {
            style: RehearsalMarkStyle::Letters,
            letter_mode: RehearsalMarkLetterMode::Spreadsheet,
            start_sequence: 1,
            default_prefix: String::new(),
            default_suffix: String::new(),
            enforce_unique_labels: true,
            allow_mark_on_pickup: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedRehearsalMark {
    pub sequence_index: u32,
    pub measure_index: usize,
    pub bar_display_text: String,
    pub label: String,
    pub enclosure: RehearsalMarkEnclosure,
    pub prefix: String,
    pub suffix: String,
    pub full_text: String,
    pub note_text: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RehearsalMarkPlan {
    pub marks: Vec<ResolvedRehearsalMark>,
    pub by_measure: BTreeMap<usize, usize>,
    pub by_label: BTreeMap<String, usize>,
    pub digest_fnv1a64: u64,
}

impl RehearsalMarkPlan {
    pub fn find_at_measure(&self, measure_index: usize) -> Option<&ResolvedRehearsalMark> {
        self.by_measure
            .get(&measure_index)
            .and_then(|pos| self.marks.get(*pos))
    }

    pub fn find_by_label(&self, label: &str) -> Option<&ResolvedRehearsalMark> {
        self.by_label
            .get(label)
            .and_then(|pos| self.marks.get(*pos))
    }

    pub fn previous_before(&self, measure_index: usize) -> Option<&ResolvedRehearsalMark> {
        self.marks
            .iter()
            .rev()
            .find(|mark| mark.measure_index < measure_index)
    }

    pub fn next_after(&self, measure_index: usize) -> Option<&ResolvedRehearsalMark> {
        self.marks
            .iter()
            .find(|mark| mark.measure_index > measure_index)
    }

    pub fn renumber_with_style(
        &self,
        bar_plan: &BarNumberPlan,
        new_config: &RehearsalMarkConfig,
    ) -> Result<Self, RehearsalBarNumberError> {
        let inputs: Vec<RehearsalMarkInput> = self
            .marks
            .iter()
            .map(|mark| RehearsalMarkInput {
                measure_index: mark.measure_index,
                override_label: if matches!(new_config.style, RehearsalMarkStyle::Custom) {
                    Some(mark.label.clone())
                } else {
                    None
                },
                enclosure: mark.enclosure,
                prefix: mark.prefix.clone(),
                suffix: mark.suffix.clone(),
                note_text: mark.note_text.clone(),
            })
            .collect();
        resolve_rehearsal_marks(bar_plan, new_config, &inputs)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreRehearsalAndBarPlan {
    pub bar_plan: BarNumberPlan,
    pub mark_plan: RehearsalMarkPlan,
    pub complement_pairs: Vec<(usize, usize)>,
    pub combined_digest_fnv1a64: u64,
}

fn hash_bytes(hash: &mut u64, bytes: &[u8]) {
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(FNV1A_PRIME);
    }
}

fn hash_u64(hash: &mut u64, value: u64) {
    hash_bytes(hash, &value.to_le_bytes());
}

fn hash_u32(hash: &mut u64, value: u32) {
    hash_bytes(hash, &value.to_le_bytes());
}

fn validate_label_text(label: &str) -> Result<(), RehearsalBarNumberError> {
    if label.trim().is_empty() || label.len() > MAX_LABEL_BYTES {
        return Err(RehearsalBarNumberError::InvalidCustomLabel {
            label: label.to_string(),
        });
    }
    if label.chars().any(|ch| ch.is_control()) {
        return Err(RehearsalBarNumberError::InvalidCustomLabel {
            label: label.to_string(),
        });
    }
    Ok(())
}

fn validate_region(
    region: &BarNumberRegion,
    valid_indices: &BTreeSet<usize>,
) -> Result<(), RehearsalBarNumberError> {
    if region.name.trim().is_empty()
        || region.name.len() > MAX_REGION_NAME_BYTES
        || region.name.chars().any(|ch| ch.is_control())
    {
        return Err(RehearsalBarNumberError::InvalidRegionName {
            name: region.name.clone(),
        });
    }
    if !valid_indices.contains(&region.start_measure_index) {
        return Err(RehearsalBarNumberError::InvalidRegionStart {
            region_name: region.name.clone(),
            start_measure_index: region.start_measure_index,
        });
    }
    if matches!(region.visibility, BarNumberVisibility::EveryN(0)) {
        return Err(RehearsalBarNumberError::ZeroStepBarNumber {
            region_name: region.name.clone(),
        });
    }
    Ok(())
}

fn validate_measures(
    ppq: u32,
    measures: &[PhysicalMeasureSpec],
) -> Result<(Vec<u64>, BTreeSet<usize>), RehearsalBarNumberError> {
    if measures.is_empty() {
        return Err(RehearsalBarNumberError::EmptyMeasures);
    }
    if measures.len() > MAX_MEASURES {
        return Err(RehearsalBarNumberError::MeasureLimitExceeded {
            count: measures.len(),
            limit: MAX_MEASURES,
        });
    }
    if ppq == 0 {
        return Err(RehearsalBarNumberError::InvalidPpq { ppq });
    }
    let mut full_ticks = Vec::with_capacity(measures.len());
    let mut seen = BTreeSet::new();
    let mut prev_index: Option<usize> = None;
    for measure in measures {
        if !seen.insert(measure.index) {
            return Err(RehearsalBarNumberError::DuplicateSourceMeasureIndex {
                bar_index: measure.index,
            });
        }
        if let Some(prev) = prev_index
            && measure.index <= prev
        {
            return Err(RehearsalBarNumberError::MeasureOrderNotMonotonic {
                prev_index: prev,
                curr_index: measure.index,
            });
        }
        prev_index = Some(measure.index);
        let full = measure.time_sig.ticks_per_bar(ppq, measure.index)?;
        match measure.kind {
            MeasureKind::Pickup { actual_ticks } => {
                if actual_ticks == 0 || actual_ticks >= full {
                    return Err(RehearsalBarNumberError::InvalidPickupDuration {
                        bar_index: measure.index,
                        pickup_ticks: actual_ticks,
                        full_bar_ticks: full,
                    });
                }
            }
            MeasureKind::SplitPartA { actual_ticks } | MeasureKind::SplitPartB { actual_ticks } => {
                if actual_ticks == 0 || actual_ticks >= full {
                    return Err(RehearsalBarNumberError::InvalidPickupDuration {
                        bar_index: measure.index,
                        pickup_ticks: actual_ticks,
                        full_bar_ticks: full,
                    });
                }
            }
            MeasureKind::Normal | MeasureKind::Hidden => {}
        }
        full_ticks.push(full);
    }
    Ok((full_ticks, seen))
}

pub fn detect_pickup_complement_pairs(
    ppq: u32,
    measures: &[PhysicalMeasureSpec],
) -> Result<Vec<(usize, usize)>, RehearsalBarNumberError> {
    let (full_ticks, _) = validate_measures(ppq, measures)?;
    let mut pairs = Vec::new();
    let mut pos = 0;
    while pos < measures.len() {
        match measures[pos].kind {
            MeasureKind::SplitPartA { actual_ticks: a } => {
                if pos + 1 >= measures.len() {
                    return Err(RehearsalBarNumberError::UnpairedSplitMeasure {
                        bar_index: measures[pos].index,
                    });
                }
                match measures[pos + 1].kind {
                    MeasureKind::SplitPartB { actual_ticks: b } => {
                        let sum = a
                            .checked_add(b)
                            .ok_or(RehearsalBarNumberError::NumericOverflow)?;
                        let expected = full_ticks[pos];
                        if sum != expected {
                            return Err(RehearsalBarNumberError::InvalidSplitComplement {
                                bar_index: measures[pos].index,
                                first_ticks: a,
                                second_ticks: b,
                                full_bar_ticks: expected,
                            });
                        }
                        pairs.push((measures[pos].index, measures[pos + 1].index));
                        pos += 2;
                    }
                    _ => {
                        return Err(RehearsalBarNumberError::UnpairedSplitMeasure {
                            bar_index: measures[pos].index,
                        });
                    }
                }
            }
            MeasureKind::SplitPartB { .. } => {
                return Err(RehearsalBarNumberError::UnpairedSplitMeasure {
                    bar_index: measures[pos].index,
                });
            }
            _ => {
                pos += 1;
            }
        }
    }
    Ok(pairs)
}

fn should_show_bar(
    visibility: BarNumberVisibility,
    logical_number: u32,
    is_pickup: bool,
    show_on_pickup: bool,
    is_system_start: bool,
    is_hidden_measure: bool,
) -> bool {
    if is_hidden_measure {
        return false;
    }
    if is_pickup {
        return show_on_pickup;
    }
    match visibility {
        BarNumberVisibility::EveryBar => true,
        BarNumberVisibility::SystemStartOnly => is_system_start,
        BarNumberVisibility::EveryN(step) => step > 0 && logical_number % step == 0,
        BarNumberVisibility::Hidden => false,
    }
}

pub fn resolve_bar_numbers(
    ppq: u32,
    measures: &[PhysicalMeasureSpec],
    regions: &[BarNumberRegion],
    system_starts: &BTreeSet<usize>,
) -> Result<BarNumberPlan, RehearsalBarNumberError> {
    let (full_ticks, valid_indices) = validate_measures(ppq, measures)?;
    let complement_pairs = detect_pickup_complement_pairs(ppq, measures)?;
    let split_a_set: BTreeSet<usize> = complement_pairs.iter().map(|(a, _)| *a).collect();
    let split_b_set: BTreeSet<usize> = complement_pairs.iter().map(|(_, b)| *b).collect();

    let mut region_map: BTreeMap<usize, BarNumberRegion> = BTreeMap::new();
    if regions.is_empty() {
        let default_region = BarNumberRegion::default_region(measures[0].index);
        region_map.insert(default_region.start_measure_index, default_region);
    } else {
        for region in regions {
            validate_region(region, &valid_indices)?;
            if region_map.contains_key(&region.start_measure_index) {
                return Err(RehearsalBarNumberError::DuplicateRegionStart {
                    start_measure_index: region.start_measure_index,
                });
            }
            region_map.insert(region.start_measure_index, region.clone());
        }
    }

    let mut active_region = region_map
        .get(&measures[0].index)
        .cloned()
        .unwrap_or_else(|| BarNumberRegion::default_region(measures[0].index));
    let mut current_logical = active_region.first_number;
    let mut has_emitted_first_in_region = false;
    let mut last_split_a_number: Option<u32> = None;

    let mut entries = Vec::with_capacity(measures.len());
    let mut by_measure = BTreeMap::new();
    let mut pickup_count = 0usize;
    let mut total_logical_bars = 0u32;
    let mut digest = FNV1A_OFFSET_BASIS;

    for (pos, measure) in measures.iter().enumerate() {
        if let Some(next_region) = region_map.get(&measure.index) {
            active_region = next_region.clone();
            current_logical = active_region.first_number;
            has_emitted_first_in_region = false;
            last_split_a_number = None;
        }
        let full = full_ticks[pos];
        let (actual_ticks, is_pickup, is_split_a, is_split_b, is_hidden) = match measure.kind {
            MeasureKind::Normal => (full, false, false, false, false),
            MeasureKind::Pickup { actual_ticks } => (actual_ticks, true, false, false, false),
            MeasureKind::SplitPartA { actual_ticks } => (
                actual_ticks,
                false,
                split_a_set.contains(&measure.index),
                false,
                false,
            ),
            MeasureKind::SplitPartB { actual_ticks } => (
                actual_ticks,
                false,
                false,
                split_b_set.contains(&measure.index),
                false,
            ),
            MeasureKind::Hidden => (full, false, false, false, true),
        };

        let mut sub_label = None;
        let logical_number = if is_hidden {
            current_logical
        } else if is_pickup {
            pickup_count += 1;
            if active_region.include_pickup_in_count {
                let assigned = current_logical;
                current_logical = current_logical
                    .checked_add(1)
                    .ok_or(RehearsalBarNumberError::NumericOverflow)?;
                total_logical_bars = total_logical_bars
                    .checked_add(1)
                    .ok_or(RehearsalBarNumberError::NumericOverflow)?;
                has_emitted_first_in_region = true;
                assigned
            } else {
                0
            }
        } else if is_split_a {
            let assigned = current_logical;
            if active_region.restart_on_split_pair {
                if active_region.subordinate_suffix_mode {
                    sub_label = Some('a');
                }
                last_split_a_number = Some(assigned);
            } else {
                current_logical = current_logical
                    .checked_add(1)
                    .ok_or(RehearsalBarNumberError::NumericOverflow)?;
            }
            total_logical_bars = total_logical_bars
                .checked_add(1)
                .ok_or(RehearsalBarNumberError::NumericOverflow)?;
            has_emitted_first_in_region = true;
            assigned
        } else if is_split_b {
            if active_region.restart_on_split_pair {
                let assigned = last_split_a_number.unwrap_or(current_logical);
                last_split_a_number = None;
                if active_region.subordinate_suffix_mode {
                    sub_label = Some('b');
                }
                current_logical = assigned
                    .checked_add(1)
                    .ok_or(RehearsalBarNumberError::NumericOverflow)?;
                assigned
            } else {
                let assigned = current_logical;
                current_logical = current_logical
                    .checked_add(1)
                    .ok_or(RehearsalBarNumberError::NumericOverflow)?;
                total_logical_bars = total_logical_bars
                    .checked_add(1)
                    .ok_or(RehearsalBarNumberError::NumericOverflow)?;
                has_emitted_first_in_region = true;
                assigned
            }
        } else {
            let assigned = if !has_emitted_first_in_region {
                has_emitted_first_in_region = true;
                current_logical
            } else {
                current_logical
            };
            current_logical = current_logical
                .checked_add(1)
                .ok_or(RehearsalBarNumberError::NumericOverflow)?;
            total_logical_bars = total_logical_bars
                .checked_add(1)
                .ok_or(RehearsalBarNumberError::NumericOverflow)?;
            assigned
        };

        let mut display_text = String::new();
        if !is_hidden {
            display_text.push_str(&active_region.prefix);
            display_text.push_str(&logical_number.to_string());
            if let Some(ch) = sub_label {
                display_text.push(ch);
            }
            display_text.push_str(&active_region.suffix);
        }

        let is_system_start = system_starts.contains(&measure.index);
        let is_visible = should_show_bar(
            active_region.visibility,
            logical_number,
            is_pickup,
            active_region.show_on_pickup,
            is_system_start,
            is_hidden,
        );

        hash_u64(&mut digest, measure.index as u64);
        hash_u32(&mut digest, logical_number);
        hash_u64(&mut digest, u64::from(is_visible));
        hash_u64(&mut digest, u64::from(is_pickup));
        hash_bytes(&mut digest, display_text.as_bytes());
        hash_u64(&mut digest, actual_ticks);

        by_measure.insert(measure.index, entries.len());
        entries.push(ResolvedBarNumber {
            measure_index: measure.index,
            logical_number,
            sub_label,
            display_text,
            is_visible,
            is_pickup,
            is_split_pair: is_split_a || is_split_b,
            actual_ticks,
            full_bar_ticks: full,
        });
    }

    Ok(BarNumberPlan {
        entries,
        by_measure,
        pickup_count,
        split_pair_count: complement_pairs.len(),
        total_logical_bars,
        digest_fnv1a64: digest,
    })
}

fn letter_alphabet(skip_io: bool) -> &'static [u8] {
    if skip_io {
        b"ABCDEFGHJKLMNPQRSTUVWXYZ"
    } else {
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZ"
    }
}

pub fn format_rehearsal_sequence_label(
    seq_one_based: u32,
    style: RehearsalMarkStyle,
    letter_mode: RehearsalMarkLetterMode,
    bar_display: &str,
) -> Result<String, RehearsalBarNumberError> {
    if seq_one_based == 0 {
        return Err(RehearsalBarNumberError::InvalidSequenceIndex {
            index: seq_one_based,
        });
    }
    match style {
        RehearsalMarkStyle::Numbers => Ok(seq_one_based.to_string()),
        RehearsalMarkStyle::BarNumbers => {
            validate_label_text(bar_display)?;
            Ok(bar_display.to_string())
        }
        RehearsalMarkStyle::Custom => {
            validate_label_text(bar_display)?;
            Ok(bar_display.to_string())
        }
        RehearsalMarkStyle::Letters | RehearsalMarkStyle::LettersSkipIO => {
            let skip_io = matches!(style, RehearsalMarkStyle::LettersSkipIO);
            let alphabet = letter_alphabet(skip_io);
            let base = alphabet.len() as u32;
            match letter_mode {
                RehearsalMarkLetterMode::Doubled => {
                    let zero_based = seq_one_based - 1;
                    let repeat = (zero_based / base)
                        .checked_add(1)
                        .ok_or(RehearsalBarNumberError::NumericOverflow)?;
                    if repeat as usize > MAX_LABEL_BYTES {
                        return Err(RehearsalBarNumberError::InvalidSequenceIndex {
                            index: seq_one_based,
                        });
                    }
                    let ch = alphabet[(zero_based % base) as usize] as char;
                    let mut out = String::with_capacity(repeat as usize);
                    for _ in 0..repeat {
                        out.push(ch);
                    }
                    Ok(out)
                }
                RehearsalMarkLetterMode::Spreadsheet => {
                    let mut n = seq_one_based;
                    let mut buf = Vec::new();
                    while n > 0 {
                        let rem = ((n - 1) % base) as usize;
                        buf.push(alphabet[rem] as char);
                        n = (n - 1) / base;
                    }
                    buf.reverse();
                    let out: String = buf.into_iter().collect();
                    Ok(out)
                }
            }
        }
    }
}

pub fn resolve_rehearsal_marks(
    bar_plan: &BarNumberPlan,
    config: &RehearsalMarkConfig,
    inputs: &[RehearsalMarkInput],
) -> Result<RehearsalMarkPlan, RehearsalBarNumberError> {
    if config.start_sequence == 0 {
        return Err(RehearsalBarNumberError::InvalidSequenceIndex {
            index: config.start_sequence,
        });
    }
    let mut sorted: Vec<&RehearsalMarkInput> = inputs.iter().collect();
    sorted.sort_by_key(|item| item.measure_index);

    let mut seen_measures = BTreeSet::new();
    let mut by_measure = BTreeMap::new();
    let mut by_label = BTreeMap::new();
    let mut marks = Vec::with_capacity(sorted.len());
    let mut seq = config.start_sequence;
    let mut digest = FNV1A_OFFSET_BASIS;

    for input in sorted {
        let bar_entry = bar_plan.get(input.measure_index).ok_or(
            RehearsalBarNumberError::MarkTargetMeasureNotFound {
                bar_index: input.measure_index,
            },
        )?;
        if !seen_measures.insert(input.measure_index) {
            return Err(RehearsalBarNumberError::DuplicateRehearsalMarkAtMeasure {
                bar_index: input.measure_index,
            });
        }
        if bar_entry.is_pickup && !config.allow_mark_on_pickup {
            return Err(RehearsalBarNumberError::MarkOnPickupDisallowed {
                bar_index: input.measure_index,
            });
        }

        let label = match &input.override_label {
            Some(custom) => {
                validate_label_text(custom)?;
                custom.clone()
            }
            None => format_rehearsal_sequence_label(
                seq,
                config.style,
                config.letter_mode,
                &bar_entry.display_text,
            )?,
        };

        if config.enforce_unique_labels && by_label.contains_key(&label) {
            return Err(RehearsalBarNumberError::DuplicateRehearsalMarkLabel { label });
        }

        let prefix = if input.prefix.is_empty() {
            config.default_prefix.clone()
        } else {
            input.prefix.clone()
        };
        let suffix = if input.suffix.is_empty() {
            config.default_suffix.clone()
        } else {
            input.suffix.clone()
        };
        let mut full_text = String::with_capacity(prefix.len() + label.len() + suffix.len());
        full_text.push_str(&prefix);
        full_text.push_str(&label);
        full_text.push_str(&suffix);

        let pos = marks.len();
        by_measure.insert(input.measure_index, pos);
        by_label.insert(label.clone(), pos);

        hash_u32(&mut digest, seq);
        hash_u64(&mut digest, input.measure_index as u64);
        hash_bytes(&mut digest, label.as_bytes());
        hash_bytes(&mut digest, full_text.as_bytes());

        marks.push(ResolvedRehearsalMark {
            sequence_index: seq,
            measure_index: input.measure_index,
            bar_display_text: bar_entry.display_text.clone(),
            label,
            enclosure: input.enclosure,
            prefix,
            suffix,
            full_text,
            note_text: input.note_text.clone(),
        });

        seq = seq
            .checked_add(1)
            .ok_or(RehearsalBarNumberError::NumericOverflow)?;
    }

    Ok(RehearsalMarkPlan {
        marks,
        by_measure,
        by_label,
        digest_fnv1a64: digest,
    })
}

pub fn build_score_rehearsal_and_bar_plan(
    ppq: u32,
    measures: &[PhysicalMeasureSpec],
    regions: &[BarNumberRegion],
    system_starts: &BTreeSet<usize>,
    mark_config: &RehearsalMarkConfig,
    mark_inputs: &[RehearsalMarkInput],
) -> Result<ScoreRehearsalAndBarPlan, RehearsalBarNumberError> {
    let complement_pairs = detect_pickup_complement_pairs(ppq, measures)?;
    let bar_plan = resolve_bar_numbers(ppq, measures, regions, system_starts)?;
    let mark_plan = resolve_rehearsal_marks(&bar_plan, mark_config, mark_inputs)?;
    let mut combined = FNV1A_OFFSET_BASIS;
    hash_u64(&mut combined, bar_plan.digest_fnv1a64);
    hash_u64(&mut combined, mark_plan.digest_fnv1a64);
    hash_u64(&mut combined, complement_pairs.len() as u64);
    Ok(ScoreRehearsalAndBarPlan {
        bar_plan,
        mark_plan,
        complement_pairs,
        combined_digest_fnv1a64: combined,
    })
}

#[cfg(test)]
mod tests;
