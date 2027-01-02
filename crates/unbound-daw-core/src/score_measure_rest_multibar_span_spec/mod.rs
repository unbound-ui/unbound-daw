use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BarBreakKind {
    RehearsalMark,
    KeySignatureChange,
    TimeSignatureChange,
    TempoChange,
    DoubleBarline,
    RepeatStart,
    RepeatEnd,
    SectionBreak,
    CodaOrSegno,
    VoltaEnding,
    ExplicitSystemBreak,
}

impl BarBreakKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::RehearsalMark => "排练号",
            Self::KeySignatureChange => "调号变更",
            Self::TimeSignatureChange => "拍号变更",
            Self::TempoChange => "速度变更",
            Self::DoubleBarline => "双小节线",
            Self::RepeatStart => "反复开始",
            Self::RepeatEnd => "反复结束",
            Self::SectionBreak => "段落分隔",
            Self::CodaOrSegno => "跳转记号",
            Self::VoltaEnding => "反复房屋",
            Self::ExplicitSystemBreak => "强制换行",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MeasureRestEntry {
    pub measure: u32,
    pub is_full_measure_rest: bool,
    pub has_pickup_or_anacrusis: bool,
    pub has_fermata: bool,
    pub has_cue_notes: bool,
    pub breaks_before: BTreeSet<BarBreakKind>,
    pub breaks_after: BTreeSet<BarBreakKind>,
    pub rehearsal_label: Option<String>,
}

impl MeasureRestEntry {
    pub fn full_rest(measure: u32) -> Self {
        Self {
            measure,
            is_full_measure_rest: true,
            has_pickup_or_anacrusis: false,
            has_fermata: false,
            has_cue_notes: false,
            breaks_before: BTreeSet::new(),
            breaks_after: BTreeSet::new(),
            rehearsal_label: None,
        }
    }

    pub fn active_measure(measure: u32) -> Self {
        Self {
            measure,
            is_full_measure_rest: false,
            has_pickup_or_anacrusis: false,
            has_fermata: false,
            has_cue_notes: false,
            breaks_before: BTreeSet::new(),
            breaks_after: BTreeSet::new(),
            rehearsal_label: None,
        }
    }

    pub fn with_rehearsal(mut self, label: impl Into<String>) -> Self {
        self.breaks_before.insert(BarBreakKind::RehearsalMark);
        self.rehearsal_label = Some(label.into());
        self
    }

    pub fn with_break_before(mut self, kind: BarBreakKind) -> Self {
        self.breaks_before.insert(kind);
        self
    }

    pub fn with_break_after(mut self, kind: BarBreakKind) -> Self {
        self.breaks_after.insert(kind);
        self
    }

    pub fn with_fermata(mut self) -> Self {
        self.has_fermata = true;
        self
    }

    pub fn with_cue_notes(mut self) -> Self {
        self.has_cue_notes = true;
        self
    }

    pub fn with_anacrusis(mut self) -> Self {
        self.has_pickup_or_anacrusis = true;
        self
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiBarRestPolicy {
    pub min_merge_bars: u32,
    pub max_merge_bars: u32,
    pub split_on_rehearsal_mark: bool,
    pub split_on_key_change: bool,
    pub split_on_time_change: bool,
    pub split_on_tempo_change: bool,
    pub split_on_double_barline: bool,
    pub split_on_repeat_boundary: bool,
    pub split_on_section_break: bool,
    pub split_on_navigation_mark: bool,
    pub split_on_volta_ending: bool,
    pub split_on_system_break: bool,
    pub allow_fermata_in_span: bool,
    pub allow_cue_notes_in_span: bool,
    pub allow_anacrusis_in_span: bool,
    pub require_contiguous_measures: bool,
    pub split_even_multiples_only: Option<u32>,
}

impl Default for MultiBarRestPolicy {
    fn default() -> Self {
        Self {
            min_merge_bars: 2,
            max_merge_bars: 16,
            split_on_rehearsal_mark: true,
            split_on_key_change: true,
            split_on_time_change: true,
            split_on_tempo_change: true,
            split_on_double_barline: true,
            split_on_repeat_boundary: true,
            split_on_section_break: true,
            split_on_navigation_mark: true,
            split_on_volta_ending: true,
            split_on_system_break: true,
            allow_fermata_in_span: false,
            allow_cue_notes_in_span: false,
            allow_anacrusis_in_span: false,
            require_contiguous_measures: true,
            split_even_multiples_only: None,
        }
    }
}

impl MultiBarRestPolicy {
    pub fn should_split(&self, kind: BarBreakKind) -> bool {
        match kind {
            BarBreakKind::RehearsalMark => self.split_on_rehearsal_mark,
            BarBreakKind::KeySignatureChange => self.split_on_key_change,
            BarBreakKind::TimeSignatureChange => self.split_on_time_change,
            BarBreakKind::TempoChange => self.split_on_tempo_change,
            BarBreakKind::DoubleBarline => self.split_on_double_barline,
            BarBreakKind::RepeatStart | BarBreakKind::RepeatEnd => self.split_on_repeat_boundary,
            BarBreakKind::SectionBreak => self.split_on_section_break,
            BarBreakKind::CodaOrSegno => self.split_on_navigation_mark,
            BarBreakKind::VoltaEnding => self.split_on_volta_ending,
            BarBreakKind::ExplicitSystemBreak => self.split_on_system_break,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiBarRestSpan {
    pub start_measure: u32,
    pub end_measure: u32,
    pub bar_count: u32,
    pub leading_rehearsal_label: Option<String>,
    pub split_reason_before: Option<BarBreakKind>,
    pub split_reason_after: Option<BarBreakKind>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SingleRestMeasure {
    pub measure: u32,
    pub rehearsal_label: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MultiBarRestPlan {
    pub spans: Vec<MultiBarRestSpan>,
    pub single_rests: Vec<SingleRestMeasure>,
    pub split_points: BTreeMap<u32, BTreeSet<BarBreakKind>>,
    pub total_merged_bars: u32,
    pub total_unmerged_rest_bars: u32,
    pub saved_bar_slots: u32,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SpanSpecError {
    InvalidPolicy(String),
    EmptyMeasureSequence,
    ZeroMeasureNumber,
    DuplicateMeasure {
        measure: u32,
    },
    NonMonotonicMeasureOrder {
        previous: u32,
        current: u32,
    },
    EmptyRehearsalLabel {
        measure: u32,
    },
    SpanRangeInvalid {
        start: u32,
        end: u32,
    },
    SpanOverlaps {
        left_end: u32,
        right_start: u32,
    },
    SpanCountMismatch {
        start: u32,
        end: u32,
        declared: u32,
    },
    SpanExceedsMaximum {
        start: u32,
        end: u32,
        count: u32,
        max_bars: u32,
    },
    SpanBelowMinimum {
        start: u32,
        end: u32,
        count: u32,
        min_bars: u32,
    },
    SpanCrossesSplitBoundary {
        start: u32,
        end: u32,
        measure: u32,
        kind: BarBreakKind,
    },
    SpanContainsNonRestMeasure {
        start: u32,
        end: u32,
        measure: u32,
    },
    SpanContainsDisallowedFeature {
        start: u32,
        end: u32,
        measure: u32,
        reason: String,
    },
    SpanHasGap {
        start: u32,
        end: u32,
        expected: u32,
        actual: u32,
    },
    SpanMissingMeasure {
        measure: u32,
    },
    PlanTotalMismatch {
        field: &'static str,
        declared: u32,
        actual: u32,
    },
}

impl fmt::Display for SpanSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPolicy(msg) => write!(f, "多小节休止符策略无效：{msg}"),
            Self::EmptyMeasureSequence => write!(f, "小节序列不能为空"),
            Self::ZeroMeasureNumber => write!(f, "小节号必须从 1 开始，不能为 0"),
            Self::DuplicateMeasure { measure } => write!(f, "发现重复小节号：{measure}"),
            Self::NonMonotonicMeasureOrder { previous, current } => {
                write!(f, "小节号必须严格递增：前项 {previous}，当前项 {current}")
            }
            Self::EmptyRehearsalLabel { measure } => {
                write!(f, "第 {measure} 小节的排练号标签不能为空字符串")
            }
            Self::SpanRangeInvalid { start, end } => {
                write!(f, "多小节休止符范围无效：{start}..={end}")
            }
            Self::SpanOverlaps {
                left_end,
                right_start,
            } => write!(
                f,
                "多小节休止符跨度重叠：前段止于 {left_end}，后段始于 {right_start}"
            ),
            Self::SpanCountMismatch {
                start,
                end,
                declared,
            } => write!(
                f,
                "多小节休止符小节数不一致：{start}..={end} 声明为 {declared} 小节"
            ),
            Self::SpanExceedsMaximum {
                start,
                end,
                count,
                max_bars,
            } => write!(
                f,
                "多小节休止符跨度超限：{start}..={end} 共 {count} 小节，超过上限 {max_bars}"
            ),
            Self::SpanBelowMinimum {
                start,
                end,
                count,
                min_bars,
            } => write!(
                f,
                "多小节休止符跨度不足：{start}..={end} 共 {count} 小节，低于下限 {min_bars}"
            ),
            Self::SpanCrossesSplitBoundary {
                start,
                end,
                measure,
                kind,
            } => write!(
                f,
                "多小节休止符 {start}..={end} 在第 {measure} 小节错误跨越切分边界：{}",
                kind.label_zh()
            ),
            Self::SpanContainsNonRestMeasure {
                start,
                end,
                measure,
            } => write!(
                f,
                "多小节休止符 {start}..={end} 包含非全小节休止小节：{measure}"
            ),
            Self::SpanContainsDisallowedFeature {
                start,
                end,
                measure,
                reason,
            } => write!(
                f,
                "多小节休止符 {start}..={end} 在第 {measure} 小节包含不允许合并的元素：{reason}"
            ),
            Self::SpanHasGap {
                start,
                end,
                expected,
                actual,
            } => write!(
                f,
                "多小节休止符 {start}..={end} 存在缺口：期望小节 {expected}，实际小节 {actual}"
            ),
            Self::SpanMissingMeasure { measure } => {
                write!(f, "小节序列中找不到指定小节：{measure}")
            }
            Self::PlanTotalMismatch {
                field,
                declared,
                actual,
            } => write!(
                f,
                "合并计划汇总字段 {field} 不一致：声明 {declared}，实际 {actual}"
            ),
        }
    }
}

impl std::error::Error for SpanSpecError {}

pub struct MultiBarRestSpec;

impl MultiBarRestSpec {
    pub fn validate_policy(policy: &MultiBarRestPolicy) -> Result<(), SpanSpecError> {
        if policy.min_merge_bars < 2 {
            return Err(SpanSpecError::InvalidPolicy(
                "最小合并小节数不能小于 2".to_string(),
            ));
        }
        if policy.max_merge_bars < policy.min_merge_bars {
            return Err(SpanSpecError::InvalidPolicy(
                "最大合并小节数不能小于最小合并小节数".to_string(),
            ));
        }
        if let Some(step) = policy.split_even_multiples_only
            && (step < 2 || step > policy.max_merge_bars)
        {
            return Err(SpanSpecError::InvalidPolicy(
                "对齐切分步长必须介于 2 与最大合并小节数之间".to_string(),
            ));
        }
        Ok(())
    }

    pub fn validate_measures(measures: &[MeasureRestEntry]) -> Result<(), SpanSpecError> {
        if measures.is_empty() {
            return Err(SpanSpecError::EmptyMeasureSequence);
        }
        let mut seen = BTreeSet::new();
        let mut prev: Option<u32> = None;
        for entry in measures {
            if entry.measure == 0 {
                return Err(SpanSpecError::ZeroMeasureNumber);
            }
            if !seen.insert(entry.measure) {
                return Err(SpanSpecError::DuplicateMeasure {
                    measure: entry.measure,
                });
            }
            if let Some(previous) = prev
                && entry.measure <= previous
            {
                return Err(SpanSpecError::NonMonotonicMeasureOrder {
                    previous,
                    current: entry.measure,
                });
            }
            if let Some(label) = &entry.rehearsal_label
                && label.trim().is_empty()
            {
                return Err(SpanSpecError::EmptyRehearsalLabel {
                    measure: entry.measure,
                });
            }
            prev = Some(entry.measure);
        }
        Ok(())
    }

    pub fn bar_count_of(start: u32, end: u32) -> Result<u32, SpanSpecError> {
        if start == 0 || end == 0 || end < start {
            return Err(SpanSpecError::SpanRangeInvalid { start, end });
        }
        end.checked_sub(start)
            .and_then(|diff| diff.checked_add(1))
            .ok_or(SpanSpecError::SpanRangeInvalid { start, end })
    }

    pub fn rehearsal_split_measures(
        measures: &[MeasureRestEntry],
        policy: &MultiBarRestPolicy,
    ) -> BTreeSet<u32> {
        let mut out = BTreeSet::new();
        if !policy.split_on_rehearsal_mark {
            return out;
        }
        for entry in measures {
            if entry.rehearsal_label.is_some()
                || entry.breaks_before.contains(&BarBreakKind::RehearsalMark)
                || entry.breaks_after.contains(&BarBreakKind::RehearsalMark)
            {
                out.insert(entry.measure);
            }
        }
        out
    }

    pub fn build_plan(
        measures: &[MeasureRestEntry],
        policy: &MultiBarRestPolicy,
    ) -> Result<MultiBarRestPlan, SpanSpecError> {
        Self::validate_policy(policy)?;
        Self::validate_measures(measures)?;

        let mut spans = Vec::new();
        let mut single_rests = Vec::new();
        let mut split_points: BTreeMap<u32, BTreeSet<BarBreakKind>> = BTreeMap::new();
        let mut run: Vec<&MeasureRestEntry> = Vec::new();

        for entry in measures {
            let entry_splits_before = Self::active_breaks_before(entry, policy);
            if !entry_splits_before.is_empty() {
                split_points
                    .entry(entry.measure)
                    .or_default()
                    .extend(entry_splits_before.iter().copied());
                Self::flush_run(&mut run, policy, &mut spans, &mut single_rests);
            }

            if !Self::is_mergeable_entry(entry, policy) {
                Self::flush_run(&mut run, policy, &mut spans, &mut single_rests);
                if entry.is_full_measure_rest {
                    single_rests.push(SingleRestMeasure {
                        measure: entry.measure,
                        rehearsal_label: entry.rehearsal_label.clone(),
                    });
                }
                let entry_splits_after = Self::active_breaks_after(entry, policy);
                if !entry_splits_after.is_empty() {
                    split_points
                        .entry(entry.measure)
                        .or_default()
                        .extend(entry_splits_after.iter().copied());
                }
                continue;
            }

            if policy.require_contiguous_measures
                && let Some(last) = run.last()
                && entry.measure != last.measure.saturating_add(1)
            {
                Self::flush_run(&mut run, policy, &mut spans, &mut single_rests);
            }

            run.push(entry);

            let entry_splits_after = Self::active_breaks_after(entry, policy);
            if !entry_splits_after.is_empty() {
                split_points
                    .entry(entry.measure)
                    .or_default()
                    .extend(entry_splits_after.iter().copied());
                Self::flush_run(&mut run, policy, &mut spans, &mut single_rests);
            }
        }

        Self::flush_run(&mut run, policy, &mut spans, &mut single_rests);

        let total_merged_bars = spans
            .iter()
            .fold(0u32, |acc, span| acc.saturating_add(span.bar_count));
        let total_unmerged_rest_bars = u32::try_from(single_rests.len()).unwrap_or(u32::MAX);
        let saved_bar_slots = Self::compute_saved_slots(&spans);

        Ok(MultiBarRestPlan {
            spans,
            single_rests,
            split_points,
            total_merged_bars,
            total_unmerged_rest_bars,
            saved_bar_slots,
        })
    }

    pub fn validate_span(
        span: &MultiBarRestSpan,
        measures: &[MeasureRestEntry],
        policy: &MultiBarRestPolicy,
    ) -> Result<(), SpanSpecError> {
        Self::validate_policy(policy)?;
        Self::validate_measures(measures)?;

        let count = Self::bar_count_of(span.start_measure, span.end_measure)?;
        if span.bar_count != count {
            return Err(SpanSpecError::SpanCountMismatch {
                start: span.start_measure,
                end: span.end_measure,
                declared: span.bar_count,
            });
        }
        if count < policy.min_merge_bars {
            return Err(SpanSpecError::SpanBelowMinimum {
                start: span.start_measure,
                end: span.end_measure,
                count,
                min_bars: policy.min_merge_bars,
            });
        }
        if count > policy.max_merge_bars {
            return Err(SpanSpecError::SpanExceedsMaximum {
                start: span.start_measure,
                end: span.end_measure,
                count,
                max_bars: policy.max_merge_bars,
            });
        }

        let by_measure: BTreeMap<u32, &MeasureRestEntry> = measures
            .iter()
            .map(|entry| (entry.measure, entry))
            .collect();

        let mut expected = span.start_measure;
        for m in span.start_measure..=span.end_measure {
            let entry = by_measure
                .get(&m)
                .copied()
                .ok_or(SpanSpecError::SpanMissingMeasure { measure: m })?;
            if policy.require_contiguous_measures && entry.measure != expected {
                return Err(SpanSpecError::SpanHasGap {
                    start: span.start_measure,
                    end: span.end_measure,
                    expected,
                    actual: entry.measure,
                });
            }
            if !entry.is_full_measure_rest {
                return Err(SpanSpecError::SpanContainsNonRestMeasure {
                    start: span.start_measure,
                    end: span.end_measure,
                    measure: entry.measure,
                });
            }
            if let Some(reason) = Self::disallowed_feature_reason(entry, policy) {
                return Err(SpanSpecError::SpanContainsDisallowedFeature {
                    start: span.start_measure,
                    end: span.end_measure,
                    measure: entry.measure,
                    reason,
                });
            }
            if m > span.start_measure
                && let Some(kind) = Self::active_breaks_before(entry, policy).into_iter().next()
            {
                return Err(SpanSpecError::SpanCrossesSplitBoundary {
                    start: span.start_measure,
                    end: span.end_measure,
                    measure: entry.measure,
                    kind,
                });
            }
            if m < span.end_measure
                && let Some(kind) = Self::active_breaks_after(entry, policy).into_iter().next()
            {
                return Err(SpanSpecError::SpanCrossesSplitBoundary {
                    start: span.start_measure,
                    end: span.end_measure,
                    measure: entry.measure,
                    kind,
                });
            }
            expected = expected.saturating_add(1);
        }

        Ok(())
    }

    pub fn validate_plan(
        plan: &MultiBarRestPlan,
        measures: &[MeasureRestEntry],
        policy: &MultiBarRestPolicy,
    ) -> Result<(), SpanSpecError> {
        Self::validate_policy(policy)?;
        Self::validate_measures(measures)?;

        let mut prev_end: Option<u32> = None;
        let mut merged_sum = 0u32;
        for span in &plan.spans {
            if let Some(left_end) = prev_end
                && span.start_measure <= left_end
            {
                return Err(SpanSpecError::SpanOverlaps {
                    left_end,
                    right_start: span.start_measure,
                });
            }
            Self::validate_span(span, measures, policy)?;
            merged_sum = merged_sum.saturating_add(span.bar_count);
            prev_end = Some(span.end_measure);
        }

        if plan.total_merged_bars != merged_sum {
            return Err(SpanSpecError::PlanTotalMismatch {
                field: "total_merged_bars",
                declared: plan.total_merged_bars,
                actual: merged_sum,
            });
        }
        let actual_unmerged = u32::try_from(plan.single_rests.len()).unwrap_or(u32::MAX);
        if plan.total_unmerged_rest_bars != actual_unmerged {
            return Err(SpanSpecError::PlanTotalMismatch {
                field: "total_unmerged_rest_bars",
                declared: plan.total_unmerged_rest_bars,
                actual: actual_unmerged,
            });
        }
        let actual_saved = Self::compute_saved_slots(&plan.spans);
        if plan.saved_bar_slots != actual_saved {
            return Err(SpanSpecError::PlanTotalMismatch {
                field: "saved_bar_slots",
                declared: plan.saved_bar_slots,
                actual: actual_saved,
            });
        }

        Ok(())
    }

    pub fn compute_saved_slots(spans: &[MultiBarRestSpan]) -> u32 {
        spans.iter().fold(0u32, |acc, span| {
            acc.saturating_add(span.bar_count.saturating_sub(1))
        })
    }

    pub fn format_span_label(span: &MultiBarRestSpan) -> String {
        match &span.leading_rehearsal_label {
            Some(label) => format!("[{label}] {} 小节休止", span.bar_count),
            None => format!("{} 小节休止", span.bar_count),
        }
    }

    fn is_mergeable_entry(entry: &MeasureRestEntry, policy: &MultiBarRestPolicy) -> bool {
        entry.is_full_measure_rest && Self::disallowed_feature_reason(entry, policy).is_none()
    }

    fn disallowed_feature_reason(
        entry: &MeasureRestEntry,
        policy: &MultiBarRestPolicy,
    ) -> Option<String> {
        if entry.has_pickup_or_anacrusis && !policy.allow_anacrusis_in_span {
            return Some("弱起小节".to_string());
        }
        if entry.has_fermata && !policy.allow_fermata_in_span {
            return Some("延长记号".to_string());
        }
        if entry.has_cue_notes && !policy.allow_cue_notes_in_span {
            return Some("提示音符".to_string());
        }
        None
    }

    fn active_breaks_before(
        entry: &MeasureRestEntry,
        policy: &MultiBarRestPolicy,
    ) -> BTreeSet<BarBreakKind> {
        let mut active: BTreeSet<BarBreakKind> = entry
            .breaks_before
            .iter()
            .copied()
            .filter(|kind| policy.should_split(*kind))
            .collect();
        if entry.rehearsal_label.is_some() && policy.split_on_rehearsal_mark {
            active.insert(BarBreakKind::RehearsalMark);
        }
        active
    }

    fn active_breaks_after(
        entry: &MeasureRestEntry,
        policy: &MultiBarRestPolicy,
    ) -> BTreeSet<BarBreakKind> {
        entry
            .breaks_after
            .iter()
            .copied()
            .filter(|kind| policy.should_split(*kind))
            .collect()
    }

    fn flush_run(
        run: &mut Vec<&MeasureRestEntry>,
        policy: &MultiBarRestPolicy,
        spans: &mut Vec<MultiBarRestSpan>,
        single_rests: &mut Vec<SingleRestMeasure>,
    ) {
        if run.is_empty() {
            return;
        }
        let chunk_limit = match policy.split_even_multiples_only {
            Some(step) => step.min(policy.max_merge_bars),
            None => policy.max_merge_bars,
        };
        let mut offset = 0usize;
        while offset < run.len() {
            let remaining = run.len() - offset;
            let take = usize::try_from(chunk_limit)
                .unwrap_or(remaining)
                .min(remaining);
            let slice = &run[offset..offset + take];
            let slice_len = u32::try_from(slice.len()).unwrap_or(0);
            if slice_len >= policy.min_merge_bars {
                let first = slice[0];
                let last = slice[slice.len() - 1];
                let split_before = Self::active_breaks_before(first, policy).into_iter().next();
                let split_after = Self::active_breaks_after(last, policy).into_iter().next();
                spans.push(MultiBarRestSpan {
                    start_measure: first.measure,
                    end_measure: last.measure,
                    bar_count: slice_len,
                    leading_rehearsal_label: first.rehearsal_label.clone(),
                    split_reason_before: split_before,
                    split_reason_after: split_after,
                });
            } else {
                for entry in slice {
                    single_rests.push(SingleRestMeasure {
                        measure: entry.measure,
                        rehearsal_label: entry.rehearsal_label.clone(),
                    });
                }
            }
            offset += take;
        }
        run.clear();
    }
}

#[cfg(test)]
mod tests;
