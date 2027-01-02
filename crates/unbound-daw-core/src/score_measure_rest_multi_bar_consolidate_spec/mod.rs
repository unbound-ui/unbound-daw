use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MultiBarRestError {
    EmptyMeasureSequence,
    InvalidMeasureNumber {
        measure_index: usize,
        number: u32,
    },
    NonContiguousMeasureNumber {
        expected: u32,
        actual: u32,
    },
    InvalidMinBars {
        min_bars: u32,
    },
    InvalidMaxBars {
        min_bars: u32,
        max_bars: u32,
    },
    InvalidTimeSignature {
        measure_number: u32,
        numerator: u8,
        denominator: u8,
    },
    InvalidKeySignature {
        measure_number: u32,
        fifths: i8,
    },
    EmptyPartId,
    DuplicatePartId {
        part_id: String,
    },
    UnknownPartId {
        part_id: String,
    },
    PartLocked {
        part_id: String,
    },
    EmptyRehearsalLabel {
        measure_number: u32,
    },
}

impl fmt::Display for MultiBarRestError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyMeasureSequence => write!(f, "小节序列为空，无法执行多小节休止符合并"),
            Self::InvalidMeasureNumber {
                measure_index,
                number,
            } => write!(
                f,
                "第 {measure_index} 个小节的编号 {number} 非法，小节编号必须从 1 开始"
            ),
            Self::NonContiguousMeasureNumber { expected, actual } => write!(
                f,
                "小节编号不连续，预期第 {expected} 小节，实际为第 {actual} 小节"
            ),
            Self::InvalidMinBars { min_bars } => {
                write!(f, "最小合并小节数 {min_bars} 非法，必须至少为 2")
            }
            Self::InvalidMaxBars { min_bars, max_bars } => write!(
                f,
                "最大合并小节数 {max_bars} 非法，不能小于最小合并小节数 {min_bars}"
            ),
            Self::InvalidTimeSignature {
                measure_number,
                numerator,
                denominator,
            } => write!(
                f,
                "第 {measure_number} 小节拍号 {numerator}/{denominator} 非法，分子须为 1 至 32，分母须为 1、2、4、8、16 或 32"
            ),
            Self::InvalidKeySignature {
                measure_number,
                fifths,
            } => write!(
                f,
                "第 {measure_number} 小节调号升降号数量 {fifths} 非法，须在 -7 至 7 之间"
            ),
            Self::EmptyPartId => write!(f, "分谱标识不能为空"),
            Self::DuplicatePartId { part_id } => {
                write!(f, "分谱标识“{part_id}”已存在，禁止重复注册")
            }
            Self::UnknownPartId { part_id } => {
                write!(f, "未找到分谱标识“{part_id}”")
            }
            Self::PartLocked { part_id } => {
                write!(f, "分谱“{part_id}”已锁定，禁止修改或重新合并")
            }
            Self::EmptyRehearsalLabel { measure_number } => {
                write!(f, "第 {measure_number} 小节排练记号标签不能为空")
            }
        }
    }
}

impl std::error::Error for MultiBarRestError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct TimeSignature {
    pub numerator: u8,
    pub denominator: u8,
}

impl TimeSignature {
    pub fn new(numerator: u8, denominator: u8) -> Result<Self, MultiBarRestError> {
        let sig = Self {
            numerator,
            denominator,
        };
        sig.validate(1)?;
        Ok(sig)
    }

    pub fn validate(self, measure_number: u32) -> Result<(), MultiBarRestError> {
        let valid_denom = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if self.numerator == 0 || self.numerator > 32 || !valid_denom {
            return Err(MultiBarRestError::InvalidTimeSignature {
                measure_number,
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum KeyMode {
    Major,
    Minor,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct KeySignature {
    pub fifths: i8,
    pub mode: KeyMode,
}

impl KeySignature {
    pub fn new(fifths: i8, mode: KeyMode) -> Result<Self, MultiBarRestError> {
        let sig = Self { fifths, mode };
        sig.validate(1)?;
        Ok(sig)
    }

    pub fn validate(self, measure_number: u32) -> Result<(), MultiBarRestError> {
        if !(-7..=7).contains(&self.fifths) {
            return Err(MultiBarRestError::InvalidKeySignature {
                measure_number,
                fifths: self.fifths,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BarlineKind {
    Regular,
    Double,
    Final,
    RepeatStart,
    RepeatEnd,
    RepeatBoth,
    Dashed,
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct RehearsalMark {
    pub label: String,
    pub break_rest: bool,
}

impl RehearsalMark {
    pub fn new(label: &str, break_rest: bool) -> Self {
        Self {
            label: label.to_string(),
            break_rest,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct TempoChange {
    pub bpm_milli: u32,
    pub label: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct EndingBracket {
    pub ending_number: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NavigationMark {
    Segno,
    Coda,
    DaCapo,
    DalSegno,
    Fine,
    ToCoda,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RestBreakReason {
    HasMusicContent,
    RehearsalMark,
    TimeSignatureChange,
    KeySignatureChange,
    TempoChange,
    RepeatBarline,
    DoubleBarline,
    EndingBracket,
    NavigationMark,
    Fermata,
    ExplicitNoConsolidate,
    MaxBarsLimit,
    PartEnd,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasureAttributes {
    pub measure_number: u32,
    pub is_empty_rest: bool,
    pub has_fermata: bool,
    pub force_no_consolidate: bool,
    pub time_signature: Option<TimeSignature>,
    pub key_signature: Option<KeySignature>,
    pub rehearsal_mark: Option<RehearsalMark>,
    pub tempo_change: Option<TempoChange>,
    pub barline_start: BarlineKind,
    pub barline_end: BarlineKind,
    pub ending: Option<EndingBracket>,
    pub navigation: Option<NavigationMark>,
}

impl MeasureAttributes {
    pub fn empty_rest(measure_number: u32) -> Self {
        Self {
            measure_number,
            is_empty_rest: true,
            has_fermata: false,
            force_no_consolidate: false,
            time_signature: None,
            key_signature: None,
            rehearsal_mark: None,
            tempo_change: None,
            barline_start: BarlineKind::Regular,
            barline_end: BarlineKind::Regular,
            ending: None,
            navigation: None,
        }
    }

    pub fn music_bar(measure_number: u32) -> Self {
        let mut m = Self::empty_rest(measure_number);
        m.is_empty_rest = false;
        m
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MultiBarRestStyle {
    SingleBarRest,
    HBar,
    OldChurch,
    NumberedBar,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsolidationPolicy {
    pub min_bars: u32,
    pub max_bars: Option<u32>,
    pub break_on_rehearsal_mark: bool,
    pub break_on_time_signature: bool,
    pub break_on_key_signature: bool,
    pub break_on_tempo_change: bool,
    pub break_on_double_barline: bool,
    pub break_on_repeat_barline: bool,
    pub break_on_ending: bool,
    pub break_on_navigation: bool,
    pub break_on_fermata: bool,
    pub require_contiguous_numbers: bool,
    pub style_for_short_rest: MultiBarRestStyle,
    pub style_for_long_rest: MultiBarRestStyle,
    pub long_rest_threshold: u32,
}

impl Default for ConsolidationPolicy {
    fn default() -> Self {
        Self {
            min_bars: 2,
            max_bars: None,
            break_on_rehearsal_mark: true,
            break_on_time_signature: true,
            break_on_key_signature: true,
            break_on_tempo_change: true,
            break_on_double_barline: true,
            break_on_repeat_barline: true,
            break_on_ending: true,
            break_on_navigation: true,
            break_on_fermata: true,
            require_contiguous_numbers: true,
            style_for_short_rest: MultiBarRestStyle::OldChurch,
            style_for_long_rest: MultiBarRestStyle::HBar,
            long_rest_threshold: 4,
        }
    }
}

impl ConsolidationPolicy {
    pub fn validate(&self) -> Result<(), MultiBarRestError> {
        if self.min_bars < 2 {
            return Err(MultiBarRestError::InvalidMinBars {
                min_bars: self.min_bars,
            });
        }
        if let Some(max_bars) = self.max_bars
            && max_bars < self.min_bars
        {
            return Err(MultiBarRestError::InvalidMaxBars {
                min_bars: self.min_bars,
                max_bars,
            });
        }
        Ok(())
    }

    pub fn style_for_count(&self, bar_count: u32) -> MultiBarRestStyle {
        if bar_count <= 1 {
            MultiBarRestStyle::SingleBarRest
        } else if bar_count >= self.long_rest_threshold {
            self.style_for_long_rest
        } else {
            self.style_for_short_rest
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConsolidatedItem {
    MusicBar {
        measure_number: u32,
    },
    SingleRest {
        measure_number: u32,
        break_reasons: BTreeSet<RestBreakReason>,
    },
    MultiBarRest {
        start_measure: u32,
        end_measure: u32,
        bar_count: u32,
        style: MultiBarRestStyle,
        active_time_signature: Option<TimeSignature>,
        active_key_signature: Option<KeySignature>,
        break_reasons_before: BTreeSet<RestBreakReason>,
        break_reasons_after: BTreeSet<RestBreakReason>,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConsolidationReport {
    pub part_id: String,
    pub total_measures: u32,
    pub total_rest_measures: u32,
    pub items: Vec<ConsolidatedItem>,
    pub multi_bar_rest_count: u32,
    pub saved_bar_slots: u32,
    pub break_reason_counts: BTreeMap<RestBreakReason, u32>,
    pub fingerprint_fnv1a64: u64,
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(1_099_511_628_211);
    }
}

fn compute_report_fingerprint(
    part_id: &str,
    items: &[ConsolidatedItem],
    total_measures: u32,
) -> u64 {
    let mut hash: u64 = 14_695_981_039_346_656_037;
    fnv1a_update(&mut hash, part_id.as_bytes());
    fnv1a_update(&mut hash, &total_measures.to_le_bytes());
    for item in items {
        match item {
            ConsolidatedItem::MusicBar { measure_number } => {
                fnv1a_update(&mut hash, &[1]);
                fnv1a_update(&mut hash, &measure_number.to_le_bytes());
            }
            ConsolidatedItem::SingleRest { measure_number, .. } => {
                fnv1a_update(&mut hash, &[2]);
                fnv1a_update(&mut hash, &measure_number.to_le_bytes());
            }
            ConsolidatedItem::MultiBarRest {
                start_measure,
                end_measure,
                bar_count,
                ..
            } => {
                fnv1a_update(&mut hash, &[3]);
                fnv1a_update(&mut hash, &start_measure.to_le_bytes());
                fnv1a_update(&mut hash, &end_measure.to_le_bytes());
                fnv1a_update(&mut hash, &bar_count.to_le_bytes());
            }
        }
    }
    hash
}

fn is_repeat_barline(kind: BarlineKind) -> bool {
    matches!(
        kind,
        BarlineKind::RepeatStart | BarlineKind::RepeatEnd | BarlineKind::RepeatBoth
    )
}

fn is_double_barline(kind: BarlineKind) -> bool {
    matches!(kind, BarlineKind::Double | BarlineKind::Final)
}

fn collect_start_breaks(
    measure: &MeasureAttributes,
    policy: &ConsolidationPolicy,
    active_time: Option<TimeSignature>,
    active_key: Option<KeySignature>,
) -> BTreeSet<RestBreakReason> {
    let mut reasons = BTreeSet::new();
    if policy.break_on_rehearsal_mark
        && let Some(ref mark) = measure.rehearsal_mark
        && mark.break_rest
    {
        reasons.insert(RestBreakReason::RehearsalMark);
    }
    if policy.break_on_time_signature
        && let Some(ts) = measure.time_signature
        && active_time.is_some()
        && active_time != Some(ts)
    {
        reasons.insert(RestBreakReason::TimeSignatureChange);
    }
    if policy.break_on_key_signature
        && let Some(ks) = measure.key_signature
        && active_key.is_some()
        && active_key != Some(ks)
    {
        reasons.insert(RestBreakReason::KeySignatureChange);
    }
    if policy.break_on_tempo_change && measure.tempo_change.is_some() {
        reasons.insert(RestBreakReason::TempoChange);
    }
    if policy.break_on_repeat_barline && is_repeat_barline(measure.barline_start) {
        reasons.insert(RestBreakReason::RepeatBarline);
    }
    if policy.break_on_double_barline && is_double_barline(measure.barline_start) {
        reasons.insert(RestBreakReason::DoubleBarline);
    }
    if policy.break_on_ending && measure.ending.is_some() {
        reasons.insert(RestBreakReason::EndingBracket);
    }
    if policy.break_on_navigation
        && matches!(
            measure.navigation,
            Some(NavigationMark::Segno | NavigationMark::Coda)
        )
    {
        reasons.insert(RestBreakReason::NavigationMark);
    }
    reasons
}

fn collect_end_breaks(
    measure: &MeasureAttributes,
    policy: &ConsolidationPolicy,
) -> BTreeSet<RestBreakReason> {
    let mut reasons = BTreeSet::new();
    if policy.break_on_repeat_barline && is_repeat_barline(measure.barline_end) {
        reasons.insert(RestBreakReason::RepeatBarline);
    }
    if policy.break_on_double_barline && is_double_barline(measure.barline_end) {
        reasons.insert(RestBreakReason::DoubleBarline);
    }
    if policy.break_on_navigation
        && matches!(
            measure.navigation,
            Some(
                NavigationMark::DaCapo
                    | NavigationMark::DalSegno
                    | NavigationMark::Fine
                    | NavigationMark::ToCoda
            )
        )
    {
        reasons.insert(RestBreakReason::NavigationMark);
    }
    reasons
}

fn record_reasons(
    counts: &mut BTreeMap<RestBreakReason, u32>,
    reasons: &BTreeSet<RestBreakReason>,
) {
    for &reason in reasons {
        let entry = counts.entry(reason).or_insert(0);
        *entry = entry.saturating_add(1);
    }
}

fn flush_rest_run(
    run_numbers: &mut Vec<u32>,
    run_before_breaks: &mut BTreeSet<RestBreakReason>,
    run_after_breaks: &BTreeSet<RestBreakReason>,
    active_time: Option<TimeSignature>,
    active_key: Option<KeySignature>,
    policy: &ConsolidationPolicy,
    items: &mut Vec<ConsolidatedItem>,
    multi_bar_rest_count: &mut u32,
    saved_bar_slots: &mut u32,
    break_reason_counts: &mut BTreeMap<RestBreakReason, u32>,
) {
    if run_numbers.is_empty() {
        return;
    }
    record_reasons(break_reason_counts, run_after_breaks);
    let count = run_numbers.len() as u32;
    if count >= policy.min_bars {
        let start_measure = run_numbers[0];
        let end_measure = run_numbers[run_numbers.len() - 1];
        let style = policy.style_for_count(count);
        items.push(ConsolidatedItem::MultiBarRest {
            start_measure,
            end_measure,
            bar_count: count,
            style,
            active_time_signature: active_time,
            active_key_signature: active_key,
            break_reasons_before: core::mem::take(run_before_breaks),
            break_reasons_after: run_after_breaks.clone(),
        });
        *multi_bar_rest_count = multi_bar_rest_count.saturating_add(1);
        *saved_bar_slots = saved_bar_slots.saturating_add(count.saturating_sub(1));
    } else {
        for (idx, &measure_number) in run_numbers.iter().enumerate() {
            let mut reasons = BTreeSet::new();
            if idx == 0 {
                reasons.extend(run_before_breaks.iter().copied());
            }
            if idx + 1 == run_numbers.len() {
                reasons.extend(run_after_breaks.iter().copied());
            }
            items.push(ConsolidatedItem::SingleRest {
                measure_number,
                break_reasons: reasons,
            });
        }
        run_before_breaks.clear();
    }
    run_numbers.clear();
}

pub fn validate_measures(
    measures: &[MeasureAttributes],
    policy: &ConsolidationPolicy,
) -> Result<(), MultiBarRestError> {
    policy.validate()?;
    if measures.is_empty() {
        return Err(MultiBarRestError::EmptyMeasureSequence);
    }
    let mut prev_number: Option<u32> = None;
    for (idx, measure) in measures.iter().enumerate() {
        if measure.measure_number == 0 {
            return Err(MultiBarRestError::InvalidMeasureNumber {
                measure_index: idx,
                number: measure.measure_number,
            });
        }
        if policy.require_contiguous_numbers
            && let Some(prev) = prev_number
        {
            let expected = prev.saturating_add(1);
            if measure.measure_number != expected {
                return Err(MultiBarRestError::NonContiguousMeasureNumber {
                    expected,
                    actual: measure.measure_number,
                });
            }
        }
        prev_number = Some(measure.measure_number);
        if let Some(ts) = measure.time_signature {
            ts.validate(measure.measure_number)?;
        }
        if let Some(ks) = measure.key_signature {
            ks.validate(measure.measure_number)?;
        }
        if let Some(ref mark) = measure.rehearsal_mark
            && mark.label.trim().is_empty()
        {
            return Err(MultiBarRestError::EmptyRehearsalLabel {
                measure_number: measure.measure_number,
            });
        }
    }
    Ok(())
}

pub fn consolidate_part_rests(
    part_id: &str,
    measures: &[MeasureAttributes],
    policy: &ConsolidationPolicy,
) -> Result<ConsolidationReport, MultiBarRestError> {
    if part_id.trim().is_empty() {
        return Err(MultiBarRestError::EmptyPartId);
    }
    validate_measures(measures, policy)?;

    let mut items = Vec::new();
    let mut break_reason_counts = BTreeMap::new();
    let mut multi_bar_rest_count: u32 = 0;
    let mut saved_bar_slots: u32 = 0;
    let mut total_rest_measures: u32 = 0;

    let mut active_time: Option<TimeSignature> = None;
    let mut active_key: Option<KeySignature> = None;

    let mut run_numbers: Vec<u32> = Vec::new();
    let mut run_before_breaks: BTreeSet<RestBreakReason> = BTreeSet::new();
    let mut run_time: Option<TimeSignature> = None;
    let mut run_key: Option<KeySignature> = None;
    let mut pending_before_breaks: BTreeSet<RestBreakReason> = BTreeSet::new();

    for measure in measures {
        let start_breaks = collect_start_breaks(measure, policy, active_time, active_key);
        if !start_breaks.is_empty() && !run_numbers.is_empty() {
            flush_rest_run(
                &mut run_numbers,
                &mut run_before_breaks,
                &start_breaks,
                run_time,
                run_key,
                policy,
                &mut items,
                &mut multi_bar_rest_count,
                &mut saved_bar_slots,
                &mut break_reason_counts,
            );
            pending_before_breaks.extend(start_breaks.iter().copied());
        } else if !start_breaks.is_empty() {
            record_reasons(&mut break_reason_counts, &start_breaks);
            pending_before_breaks.extend(start_breaks.iter().copied());
        }

        if let Some(ts) = measure.time_signature {
            active_time = Some(ts);
        }
        if let Some(ks) = measure.key_signature {
            active_key = Some(ks);
        }

        let end_breaks = collect_end_breaks(measure, policy);

        if !measure.is_empty_rest {
            if !run_numbers.is_empty() {
                let mut reason = BTreeSet::new();
                reason.insert(RestBreakReason::HasMusicContent);
                flush_rest_run(
                    &mut run_numbers,
                    &mut run_before_breaks,
                    &reason,
                    run_time,
                    run_key,
                    policy,
                    &mut items,
                    &mut multi_bar_rest_count,
                    &mut saved_bar_slots,
                    &mut break_reason_counts,
                );
            }
            items.push(ConsolidatedItem::MusicBar {
                measure_number: measure.measure_number,
            });
            pending_before_breaks.clear();
            pending_before_breaks.insert(RestBreakReason::HasMusicContent);
            pending_before_breaks.extend(end_breaks.iter().copied());
            continue;
        }

        total_rest_measures = total_rest_measures.saturating_add(1);

        let isolated_fermata = policy.break_on_fermata && measure.has_fermata;
        let isolated_explicit = measure.force_no_consolidate;
        if isolated_fermata || isolated_explicit {
            let mut single_reasons = BTreeSet::new();
            if isolated_fermata {
                single_reasons.insert(RestBreakReason::Fermata);
            }
            if isolated_explicit {
                single_reasons.insert(RestBreakReason::ExplicitNoConsolidate);
            }
            if !run_numbers.is_empty() {
                flush_rest_run(
                    &mut run_numbers,
                    &mut run_before_breaks,
                    &single_reasons,
                    run_time,
                    run_key,
                    policy,
                    &mut items,
                    &mut multi_bar_rest_count,
                    &mut saved_bar_slots,
                    &mut break_reason_counts,
                );
            } else {
                record_reasons(&mut break_reason_counts, &single_reasons);
            }
            let mut combined = core::mem::take(&mut pending_before_breaks);
            combined.extend(single_reasons.iter().copied());
            combined.extend(end_breaks.iter().copied());
            items.push(ConsolidatedItem::SingleRest {
                measure_number: measure.measure_number,
                break_reasons: combined,
            });
            pending_before_breaks.extend(single_reasons);
            pending_before_breaks.extend(end_breaks);
            continue;
        }

        if run_numbers.is_empty() {
            run_before_breaks = core::mem::take(&mut pending_before_breaks);
            run_time = active_time;
            run_key = active_key;
        }

        run_numbers.push(measure.measure_number);

        let hit_max = policy
            .max_bars
            .is_some_and(|cap| (run_numbers.len() as u32) >= cap);

        if !end_breaks.is_empty() {
            flush_rest_run(
                &mut run_numbers,
                &mut run_before_breaks,
                &end_breaks,
                run_time,
                run_key,
                policy,
                &mut items,
                &mut multi_bar_rest_count,
                &mut saved_bar_slots,
                &mut break_reason_counts,
            );
            pending_before_breaks.extend(end_breaks);
        } else if hit_max {
            let mut cap_reason = BTreeSet::new();
            cap_reason.insert(RestBreakReason::MaxBarsLimit);
            flush_rest_run(
                &mut run_numbers,
                &mut run_before_breaks,
                &cap_reason,
                run_time,
                run_key,
                policy,
                &mut items,
                &mut multi_bar_rest_count,
                &mut saved_bar_slots,
                &mut break_reason_counts,
            );
            pending_before_breaks.extend(cap_reason);
        }
    }

    if !run_numbers.is_empty() {
        let mut end_reason = BTreeSet::new();
        end_reason.insert(RestBreakReason::PartEnd);
        flush_rest_run(
            &mut run_numbers,
            &mut run_before_breaks,
            &end_reason,
            run_time,
            run_key,
            policy,
            &mut items,
            &mut multi_bar_rest_count,
            &mut saved_bar_slots,
            &mut break_reason_counts,
        );
    }

    let total_measures = measures.len() as u32;
    let fingerprint_fnv1a64 = compute_report_fingerprint(part_id, &items, total_measures);

    Ok(ConsolidationReport {
        part_id: part_id.to_string(),
        total_measures,
        total_rest_measures,
        items,
        multi_bar_rest_count,
        saved_bar_slots,
        break_reason_counts,
        fingerprint_fnv1a64,
    })
}

#[derive(Debug, Clone, Default)]
pub struct MultiBarRestRegistry {
    parts: BTreeMap<String, Vec<MeasureAttributes>>,
    reports: BTreeMap<String, ConsolidationReport>,
    locked_parts: BTreeSet<String>,
}

impl MultiBarRestRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register_part(
        &mut self,
        part_id: &str,
        measures: Vec<MeasureAttributes>,
        policy: &ConsolidationPolicy,
    ) -> Result<ConsolidationReport, MultiBarRestError> {
        if part_id.trim().is_empty() {
            return Err(MultiBarRestError::EmptyPartId);
        }
        if self.parts.contains_key(part_id) {
            return Err(MultiBarRestError::DuplicatePartId {
                part_id: part_id.to_string(),
            });
        }
        let report = consolidate_part_rests(part_id, &measures, policy)?;
        self.parts.insert(part_id.to_string(), measures);
        self.reports.insert(part_id.to_string(), report.clone());
        Ok(report)
    }

    pub fn update_part(
        &mut self,
        part_id: &str,
        measures: Vec<MeasureAttributes>,
        policy: &ConsolidationPolicy,
    ) -> Result<ConsolidationReport, MultiBarRestError> {
        if !self.parts.contains_key(part_id) {
            return Err(MultiBarRestError::UnknownPartId {
                part_id: part_id.to_string(),
            });
        }
        if self.locked_parts.contains(part_id) {
            return Err(MultiBarRestError::PartLocked {
                part_id: part_id.to_string(),
            });
        }
        let report = consolidate_part_rests(part_id, &measures, policy)?;
        self.parts.insert(part_id.to_string(), measures);
        self.reports.insert(part_id.to_string(), report.clone());
        Ok(report)
    }

    pub fn lock_part(&mut self, part_id: &str) -> Result<(), MultiBarRestError> {
        if !self.parts.contains_key(part_id) {
            return Err(MultiBarRestError::UnknownPartId {
                part_id: part_id.to_string(),
            });
        }
        self.locked_parts.insert(part_id.to_string());
        Ok(())
    }

    pub fn unlock_part(&mut self, part_id: &str) -> Result<(), MultiBarRestError> {
        if !self.parts.contains_key(part_id) {
            return Err(MultiBarRestError::UnknownPartId {
                part_id: part_id.to_string(),
            });
        }
        self.locked_parts.remove(part_id);
        Ok(())
    }

    pub fn get_report(&self, part_id: &str) -> Option<&ConsolidationReport> {
        self.reports.get(part_id)
    }

    pub fn reconsolidate_all(
        &mut self,
        policy: &ConsolidationPolicy,
    ) -> Result<u32, MultiBarRestError> {
        policy.validate()?;
        let mut updated: u32 = 0;
        let ids: Vec<String> = self.parts.keys().cloned().collect();
        for id in ids {
            if self.locked_parts.contains(&id) {
                continue;
            }
            if let Some(measures) = self.parts.get(&id) {
                let report = consolidate_part_rests(&id, measures, policy)?;
                self.reports.insert(id, report);
                updated = updated.saturating_add(1);
            }
        }
        Ok(updated)
    }

    pub fn total_saved_bar_slots(&self) -> u32 {
        self.reports
            .values()
            .fold(0u32, |acc, r| acc.saturating_add(r.saved_bar_slots))
    }

    pub fn is_locked(&self, part_id: &str) -> bool {
        self.locked_parts.contains(part_id)
    }

    pub fn part_count(&self) -> usize {
        self.parts.len()
    }
}

#[cfg(test)]
mod tests;
