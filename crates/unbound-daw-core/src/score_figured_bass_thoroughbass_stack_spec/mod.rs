use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FiguredBassAccidental {
    Natural,
    Sharp,
    Flat,
    DoubleSharp,
    DoubleFlat,
    SlashRaised,
    PlusRaised,
}

impl FiguredBassAccidental {
    pub fn symbol(self) -> &'static str {
        match self {
            Self::Natural => "♮",
            Self::Sharp => "♯",
            Self::Flat => "♭",
            Self::DoubleSharp => "𝄪",
            Self::DoubleFlat => "𝄫",
            Self::SlashRaised => "/",
            Self::PlusRaised => "+",
        }
    }

    pub fn width_factor(self) -> f64 {
        match self {
            Self::Natural => 0.52,
            Self::Sharp => 0.58,
            Self::Flat => 0.50,
            Self::DoubleSharp => 0.68,
            Self::DoubleFlat => 0.80,
            Self::SlashRaised => 0.34,
            Self::PlusRaised => 0.48,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FiguredBassAlignment {
    BassCenter,
    BassLeft,
    DecimalAligned,
    BaselineAligned,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FiguredBassVerticalAnchor {
    BelowStaff,
    AboveStaff,
    BetweenGrandStaff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FiguredBassStackSortOrder {
    DescendingNumeric,
    AscendingNumeric,
    PreserveInput,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FiguredBassExtenderKind {
    None,
    HorizontalLine,
    DashedLine,
    HoldBracket,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum FiguredBassCollisionKind {
    HorizontalOverlap,
    StaffClearance,
    BassNoteClearance,
    LyricsOverlap,
    RowLimitExceeded,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FiguredBassFigure {
    pub interval: Option<u8>,
    pub accidental: Option<FiguredBassAccidental>,
    pub accidental_before: bool,
    pub parenthesized: bool,
    pub bracketed: bool,
    pub extender_ticks: u32,
    pub extender_kind: FiguredBassExtenderKind,
    pub display_label: String,
}

impl FiguredBassFigure {
    pub fn from_interval(interval: u8) -> Self {
        Self {
            interval: Some(interval),
            accidental: None,
            accidental_before: true,
            parenthesized: false,
            bracketed: false,
            extender_ticks: 0,
            extender_kind: FiguredBassExtenderKind::None,
            display_label: String::new(),
        }
    }

    pub fn standalone_accidental(accidental: FiguredBassAccidental) -> Self {
        Self {
            interval: None,
            accidental: Some(accidental),
            accidental_before: true,
            parenthesized: false,
            bracketed: false,
            extender_ticks: 0,
            extender_kind: FiguredBassExtenderKind::None,
            display_label: String::new(),
        }
    }

    pub fn with_accidental(
        mut self,
        accidental: FiguredBassAccidental,
        accidental_before: bool,
    ) -> Self {
        self.accidental = Some(accidental);
        self.accidental_before = accidental_before;
        self
    }

    pub fn with_extender(mut self, ticks: u32, kind: FiguredBassExtenderKind) -> Self {
        self.extender_ticks = ticks;
        self.extender_kind = kind;
        self
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FiguredBassStackEntry {
    pub id: u64,
    pub measure: u32,
    pub tick: u64,
    pub bass_midi_note: u8,
    pub lowest_y_staff_spaces: f64,
    pub figures: Vec<FiguredBassFigure>,
    pub extender_end_tick: Option<u64>,
    pub tasto_solo: bool,
    pub lyrics_bottom_sp: Option<f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FiguredBassStackConfig {
    pub anchor: FiguredBassVerticalAnchor,
    pub alignment: FiguredBassAlignment,
    pub sort_order: FiguredBassStackSortOrder,
    pub digit_height_sp: f64,
    pub row_gap_sp: f64,
    pub min_staff_clearance_sp: f64,
    pub min_bass_note_clearance_sp: f64,
    pub min_horizontal_gap_sp: f64,
    pub accidental_scale: f64,
    pub accidental_gap_sp: f64,
    pub extender_thickness_sp: f64,
    pub extender_min_length_sp: f64,
    pub max_stack_rows: usize,
    pub align_system_baseline: bool,
    pub ticks_per_staff_space: f64,
    pub staff_bottom_y_sp: f64,
    pub staff_top_y_sp: f64,
    pub lyrics_clearance_sp: f64,
}

impl Default for FiguredBassStackConfig {
    fn default() -> Self {
        Self {
            anchor: FiguredBassVerticalAnchor::BelowStaff,
            alignment: FiguredBassAlignment::BassCenter,
            sort_order: FiguredBassStackSortOrder::DescendingNumeric,
            digit_height_sp: 1.65,
            row_gap_sp: 0.40,
            min_staff_clearance_sp: 1.25,
            min_bass_note_clearance_sp: 1.00,
            min_horizontal_gap_sp: 0.55,
            accidental_scale: 0.78,
            accidental_gap_sp: 0.16,
            extender_thickness_sp: 0.10,
            extender_min_length_sp: 0.80,
            max_stack_rows: 5,
            align_system_baseline: true,
            ticks_per_staff_space: 240.0,
            staff_bottom_y_sp: 4.0,
            staff_top_y_sp: 0.0,
            lyrics_clearance_sp: 0.75,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FiguredBassGlyphMetrics {
    pub row_index: usize,
    pub interval: Option<u8>,
    pub accidental: Option<FiguredBassAccidental>,
    pub text: String,
    pub x_offset_sp: f64,
    pub y_offset_sp: f64,
    pub width_sp: f64,
    pub height_sp: f64,
    pub accidental_width_sp: f64,
    pub extender_length_sp: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FiguredBassStackLayout {
    pub entry_id: u64,
    pub measure: u32,
    pub tick: u64,
    pub x_center_sp: f64,
    pub top_y_sp: f64,
    pub bottom_y_sp: f64,
    pub total_height_sp: f64,
    pub max_width_sp: f64,
    pub rows: Vec<FiguredBassGlyphMetrics>,
    pub tasto_solo: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FiguredBassExtenderSpan {
    pub entry_id: u64,
    pub row_index: usize,
    pub start_tick: u64,
    pub end_tick: u64,
    pub y_sp: f64,
    pub length_sp: f64,
    pub kind: FiguredBassExtenderKind,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FiguredBassCollision {
    pub kind: FiguredBassCollisionKind,
    pub first_entry_id: u64,
    pub second_entry_id: Option<u64>,
    pub overlap_sp: f64,
    pub detail: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct FiguredBassStackReport {
    pub layouts: Vec<FiguredBassStackLayout>,
    pub extenders: Vec<FiguredBassExtenderSpan>,
    pub collisions: Vec<FiguredBassCollision>,
    pub by_measure: BTreeMap<u32, Vec<u64>>,
    pub interval_histogram: BTreeMap<u8, usize>,
    pub accidental_histogram: BTreeMap<FiguredBassAccidental, usize>,
    pub system_top_y_sp: f64,
    pub system_bottom_y_sp: f64,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FiguredBassStackError {
    InvalidConfig {
        message: String,
    },
    EmptyEntries,
    DuplicateEntryId {
        id: u64,
    },
    InvalidInterval {
        entry_id: u64,
        interval: u8,
    },
    InvalidExtenderRange {
        entry_id: u64,
        start_tick: u64,
        end_tick: u64,
    },
    NonMonotonicTick {
        entry_id: u64,
        previous_tick: u64,
        tick: u64,
    },
    NonFiniteMetric {
        field: String,
    },
}

impl fmt::Display for FiguredBassStackError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConfig { message } => write!(f, "数字低音排版配置无效：{}", message),
            Self::EmptyEntries => write!(f, "数字低音条目列表不能为空"),
            Self::DuplicateEntryId { id } => write!(f, "存在重复的数字低音条目编号：{}", id),
            Self::InvalidInterval { entry_id, interval } => {
                write!(
                    f,
                    "条目 {} 的数字音程 {} 超出允许范围 1..=15",
                    entry_id, interval
                )
            }
            Self::InvalidExtenderRange {
                entry_id,
                start_tick,
                end_tick,
            } => write!(
                f,
                "条目 {} 的延留线时值范围无效：起始 {} 大于或等于结束 {}",
                entry_id, start_tick, end_tick
            ),
            Self::NonMonotonicTick {
                entry_id,
                previous_tick,
                tick,
            } => write!(
                f,
                "条目 {} 的时值位置 {} 小于前一条目 {}",
                entry_id, tick, previous_tick
            ),
            Self::NonFiniteMetric { field } => write!(f, "字段 {} 必须为有限数值", field),
        }
    }
}

impl std::error::Error for FiguredBassStackError {}

pub struct FiguredBassStackEngine;

impl FiguredBassStackEngine {
    pub fn validate_config(config: &FiguredBassStackConfig) -> Result<(), FiguredBassStackError> {
        let checks = [
            ("digit_height_sp", config.digit_height_sp),
            ("row_gap_sp", config.row_gap_sp),
            ("min_staff_clearance_sp", config.min_staff_clearance_sp),
            (
                "min_bass_note_clearance_sp",
                config.min_bass_note_clearance_sp,
            ),
            ("min_horizontal_gap_sp", config.min_horizontal_gap_sp),
            ("accidental_scale", config.accidental_scale),
            ("accidental_gap_sp", config.accidental_gap_sp),
            ("extender_thickness_sp", config.extender_thickness_sp),
            ("extender_min_length_sp", config.extender_min_length_sp),
            ("ticks_per_staff_space", config.ticks_per_staff_space),
            ("staff_bottom_y_sp", config.staff_bottom_y_sp),
            ("staff_top_y_sp", config.staff_top_y_sp),
            ("lyrics_clearance_sp", config.lyrics_clearance_sp),
        ];
        for (field, value) in checks {
            if !value.is_finite() {
                return Err(FiguredBassStackError::NonFiniteMetric {
                    field: field.to_owned(),
                });
            }
        }
        if config.digit_height_sp <= 0.0 {
            return Err(FiguredBassStackError::InvalidConfig {
                message: "数字字高必须大于 0".to_owned(),
            });
        }
        if config.row_gap_sp < 0.0 {
            return Err(FiguredBassStackError::InvalidConfig {
                message: "纵向行间距不能为负数".to_owned(),
            });
        }
        if config.min_staff_clearance_sp < 0.0 || config.min_bass_note_clearance_sp < 0.0 {
            return Err(FiguredBassStackError::InvalidConfig {
                message: "五线谱及低音符净距不能为负数".to_owned(),
            });
        }
        if config.min_horizontal_gap_sp < 0.0 {
            return Err(FiguredBassStackError::InvalidConfig {
                message: "横向最小间距不能为负数".to_owned(),
            });
        }
        if config.accidental_scale <= 0.0 || config.accidental_scale > 1.5 {
            return Err(FiguredBassStackError::InvalidConfig {
                message: "变音记号缩放比例必须在 (0, 1.5] 范围内".to_owned(),
            });
        }
        if config.ticks_per_staff_space <= 0.0 {
            return Err(FiguredBassStackError::InvalidConfig {
                message: "每谱间对应时值刻度必须大于 0".to_owned(),
            });
        }
        if config.max_stack_rows == 0 {
            return Err(FiguredBassStackError::InvalidConfig {
                message: "最大纵向堆叠行数必须大于 0".to_owned(),
            });
        }
        if config.staff_bottom_y_sp <= config.staff_top_y_sp {
            return Err(FiguredBassStackError::InvalidConfig {
                message: "五线谱底线坐标必须大于顶线坐标".to_owned(),
            });
        }
        Ok(())
    }

    pub fn sort_figures(
        figures: &[FiguredBassFigure],
        order: FiguredBassStackSortOrder,
    ) -> Vec<FiguredBassFigure> {
        let mut sorted = figures.to_vec();
        match order {
            FiguredBassStackSortOrder::PreserveInput => sorted,
            FiguredBassStackSortOrder::DescendingNumeric => {
                sorted.sort_by(|a, b| {
                    let ka = match a.interval {
                        Some(v) => v,
                        None => 0,
                    };
                    let kb = match b.interval {
                        Some(v) => v,
                        None => 0,
                    };
                    kb.cmp(&ka)
                });
                sorted
            }
            FiguredBassStackSortOrder::AscendingNumeric => {
                sorted.sort_by(|a, b| {
                    let ka = match a.interval {
                        Some(v) => v,
                        None => u8::MAX,
                    };
                    let kb = match b.interval {
                        Some(v) => v,
                        None => u8::MAX,
                    };
                    ka.cmp(&kb)
                });
                sorted
            }
        }
    }

    pub fn format_figure_text(figure: &FiguredBassFigure) -> String {
        if !figure.display_label.is_empty() {
            return figure.display_label.clone();
        }
        let mut core_text = String::new();
        let acc_sym = figure.accidental.map(FiguredBassAccidental::symbol);
        if figure.accidental_before
            && let Some(sym) = acc_sym
        {
            core_text.push_str(sym);
        }
        if let Some(interval) = figure.interval {
            core_text.push_str(&interval.to_string());
        }
        if !figure.accidental_before
            && let Some(sym) = acc_sym
        {
            core_text.push_str(sym);
        }
        if figure.parenthesized {
            format!("({})", core_text)
        } else if figure.bracketed {
            format!("[{}]", core_text)
        } else {
            core_text
        }
    }

    pub fn recommend_baseline_y(
        entries: &[FiguredBassStackEntry],
        config: &FiguredBassStackConfig,
    ) -> f64 {
        match config.anchor {
            FiguredBassVerticalAnchor::AboveStaff => {
                let mut top = config.staff_top_y_sp - config.min_staff_clearance_sp;
                for entry in entries {
                    let candidate = entry.lowest_y_staff_spaces - config.min_bass_note_clearance_sp;
                    if candidate < top {
                        top = candidate;
                    }
                }
                top
            }
            FiguredBassVerticalAnchor::BelowStaff
            | FiguredBassVerticalAnchor::BetweenGrandStaff => {
                let mut bottom = config.staff_bottom_y_sp + config.min_staff_clearance_sp;
                for entry in entries {
                    let candidate = entry.lowest_y_staff_spaces + config.min_bass_note_clearance_sp;
                    if candidate > bottom {
                        bottom = candidate;
                    }
                    if let Some(lyrics_bottom) = entry.lyrics_bottom_sp {
                        let lyrics_floor = lyrics_bottom + config.lyrics_clearance_sp;
                        if lyrics_floor > bottom {
                            bottom = lyrics_floor;
                        }
                    }
                }
                bottom
            }
        }
    }

    pub fn estimate_figure_widths(
        figure: &FiguredBassFigure,
        config: &FiguredBassStackConfig,
    ) -> (f64, f64) {
        if !figure.display_label.is_empty() {
            let char_count = figure.display_label.chars().count() as f64;
            return (char_count * config.digit_height_sp * 0.52, 0.0);
        }
        let digit_width = match figure.interval {
            Some(v) if v >= 10 => config.digit_height_sp * 1.12,
            Some(_) => config.digit_height_sp * 0.62,
            None => 0.0,
        };
        let acc_width = match figure.accidental {
            Some(acc) => config.digit_height_sp * config.accidental_scale * acc.width_factor(),
            None => 0.0,
        };
        let gap = if digit_width > 0.0 && acc_width > 0.0 {
            config.accidental_gap_sp
        } else {
            0.0
        };
        let wrap = if figure.parenthesized || figure.bracketed {
            config.digit_height_sp * 0.42
        } else {
            0.0
        };
        (digit_width + gap + acc_width + wrap, acc_width)
    }

    pub fn is_standard_inversion(figures: &[FiguredBassFigure]) -> Option<&'static str> {
        let mut intervals = BTreeSet::new();
        for fig in figures {
            if let Some(interval) = fig.interval {
                intervals.insert(interval);
            }
        }
        let signature: Vec<u8> = intervals.into_iter().rev().collect();
        match signature.as_slice() {
            [] => Some("原位三和弦"),
            [3] | [5] | [5, 3] => Some("原位三和弦"),
            [6] | [6, 3] => Some("第一转位六和弦"),
            [6, 4] => Some("第二转位四六和弦"),
            [7] | [7, 5, 3] | [7, 3] => Some("原位七和弦"),
            [6, 5] | [6, 5, 3] => Some("第一转位五六和弦"),
            [4, 3] | [6, 4, 3] => Some("第二转位三四和弦"),
            [2] | [4, 2] | [6, 4, 2] => Some("第三转位二和弦"),
            [9, 7] | [9, 7, 5, 3] => Some("原位九七和弦"),
            _ => None,
        }
    }

    pub fn compute_stack_layout(
        entries: &[FiguredBassStackEntry],
        config: &FiguredBassStackConfig,
    ) -> Result<FiguredBassStackReport, FiguredBassStackError> {
        Self::validate_config(config)?;
        if entries.is_empty() {
            return Err(FiguredBassStackError::EmptyEntries);
        }

        let mut seen_ids = BTreeSet::new();
        let mut prev_tick: Option<u64> = None;
        for entry in entries {
            if !entry.lowest_y_staff_spaces.is_finite() {
                return Err(FiguredBassStackError::NonFiniteMetric {
                    field: format!("entry_{}.lowest_y_staff_spaces", entry.id),
                });
            }
            if let Some(lyrics_y) = entry.lyrics_bottom_sp
                && !lyrics_y.is_finite()
            {
                return Err(FiguredBassStackError::NonFiniteMetric {
                    field: format!("entry_{}.lyrics_bottom_sp", entry.id),
                });
            }
            if !seen_ids.insert(entry.id) {
                return Err(FiguredBassStackError::DuplicateEntryId { id: entry.id });
            }
            if let Some(last) = prev_tick
                && entry.tick < last
            {
                return Err(FiguredBassStackError::NonMonotonicTick {
                    entry_id: entry.id,
                    previous_tick: last,
                    tick: entry.tick,
                });
            }
            prev_tick = Some(entry.tick);
            if let Some(end_tick) = entry.extender_end_tick
                && end_tick <= entry.tick
            {
                return Err(FiguredBassStackError::InvalidExtenderRange {
                    entry_id: entry.id,
                    start_tick: entry.tick,
                    end_tick,
                });
            }
            for fig in &entry.figures {
                if let Some(interval) = fig.interval
                    && !(1..=15).contains(&interval)
                {
                    return Err(FiguredBassStackError::InvalidInterval {
                        entry_id: entry.id,
                        interval,
                    });
                }
            }
        }

        let shared_baseline = Self::recommend_baseline_y(entries, config);
        let mut layouts = Vec::with_capacity(entries.len());
        let mut extenders = Vec::new();
        let mut collisions = Vec::new();
        let mut by_measure: BTreeMap<u32, Vec<u64>> = BTreeMap::new();
        let mut interval_histogram: BTreeMap<u8, usize> = BTreeMap::new();
        let mut accidental_histogram: BTreeMap<FiguredBassAccidental, usize> = BTreeMap::new();

        let mut system_top_y_sp = f64::INFINITY;
        let mut system_bottom_y_sp = f64::NEG_INFINITY;

        for entry in entries {
            by_measure.entry(entry.measure).or_default().push(entry.id);

            let top_y_sp = if config.align_system_baseline {
                shared_baseline
            } else {
                Self::recommend_baseline_y(core::slice::from_ref(entry), config)
            };

            let x_center_sp = entry.tick as f64 / config.ticks_per_staff_space;
            let mut rows = Vec::new();
            let mut max_width_sp = 0.0_f64;

            if entry.tasto_solo {
                let label = "t.s.".to_owned();
                let width_sp = label.chars().count() as f64 * config.digit_height_sp * 0.50;
                rows.push(FiguredBassGlyphMetrics {
                    row_index: 0,
                    interval: None,
                    accidental: None,
                    text: label,
                    x_offset_sp: Self::alignment_offset(width_sp, 0.0, config.alignment),
                    y_offset_sp: 0.0,
                    width_sp,
                    height_sp: config.digit_height_sp,
                    accidental_width_sp: 0.0,
                    extender_length_sp: 0.0,
                });
                max_width_sp = width_sp;
            } else {
                let sorted_figures = Self::sort_figures(&entry.figures, config.sort_order);
                if sorted_figures.len() > config.max_stack_rows {
                    collisions.push(FiguredBassCollision {
                        kind: FiguredBassCollisionKind::RowLimitExceeded,
                        first_entry_id: entry.id,
                        second_entry_id: None,
                        overlap_sp: (sorted_figures.len() - config.max_stack_rows) as f64,
                        detail: format!(
                            "条目 {} 纵向行数 {} 超过上限 {}",
                            entry.id,
                            sorted_figures.len(),
                            config.max_stack_rows
                        ),
                    });
                }

                for (idx, fig) in sorted_figures.iter().enumerate() {
                    if let Some(interval) = fig.interval {
                        *interval_histogram.entry(interval).or_insert(0) += 1;
                    }
                    if let Some(acc) = fig.accidental {
                        *accidental_histogram.entry(acc).or_insert(0) += 1;
                    }
                    let (width_sp, accidental_width_sp) = Self::estimate_figure_widths(fig, config);
                    if width_sp > max_width_sp {
                        max_width_sp = width_sp;
                    }
                    let y_offset_sp = idx as f64 * (config.digit_height_sp + config.row_gap_sp);

                    let extender_ticks = if fig.extender_ticks > 0 {
                        Some(fig.extender_ticks as u64)
                    } else {
                        entry.extender_end_tick.map(|end| end - entry.tick)
                    };
                    let extender_length_sp = if let Some(dur_ticks) = extender_ticks
                        && fig.extender_kind != FiguredBassExtenderKind::None
                    {
                        let raw_len = dur_ticks as f64 / config.ticks_per_staff_space;
                        let final_len = raw_len.max(config.extender_min_length_sp);
                        extenders.push(FiguredBassExtenderSpan {
                            entry_id: entry.id,
                            row_index: idx,
                            start_tick: entry.tick,
                            end_tick: entry.tick + dur_ticks,
                            y_sp: top_y_sp + y_offset_sp + config.digit_height_sp * 0.85,
                            length_sp: final_len,
                            kind: fig.extender_kind,
                        });
                        final_len
                    } else {
                        0.0
                    };

                    rows.push(FiguredBassGlyphMetrics {
                        row_index: idx,
                        interval: fig.interval,
                        accidental: fig.accidental,
                        text: Self::format_figure_text(fig),
                        x_offset_sp: Self::alignment_offset(
                            width_sp,
                            accidental_width_sp,
                            config.alignment,
                        ),
                        y_offset_sp,
                        width_sp,
                        height_sp: config.digit_height_sp,
                        accidental_width_sp,
                        extender_length_sp,
                    });
                }
            }

            let total_height_sp = if rows.is_empty() {
                0.0
            } else {
                rows.len() as f64 * config.digit_height_sp
                    + (rows.len() - 1) as f64 * config.row_gap_sp
            };

            let bottom_y_sp = top_y_sp + total_height_sp;
            if top_y_sp < system_top_y_sp {
                system_top_y_sp = top_y_sp;
            }
            if bottom_y_sp > system_bottom_y_sp {
                system_bottom_y_sp = bottom_y_sp;
            }

            if config.anchor == FiguredBassVerticalAnchor::BelowStaff {
                let min_staff_y = config.staff_bottom_y_sp + config.min_staff_clearance_sp;
                if top_y_sp < min_staff_y {
                    collisions.push(FiguredBassCollision {
                        kind: FiguredBassCollisionKind::StaffClearance,
                        first_entry_id: entry.id,
                        second_entry_id: None,
                        overlap_sp: min_staff_y - top_y_sp,
                        detail: format!("条目 {} 与五线谱底线净距不足", entry.id),
                    });
                }
                let min_bass_y = entry.lowest_y_staff_spaces + config.min_bass_note_clearance_sp;
                if top_y_sp < min_bass_y {
                    collisions.push(FiguredBassCollision {
                        kind: FiguredBassCollisionKind::BassNoteClearance,
                        first_entry_id: entry.id,
                        second_entry_id: None,
                        overlap_sp: min_bass_y - top_y_sp,
                        detail: format!("条目 {} 与低音符加线净距不足", entry.id),
                    });
                }
                if let Some(lyrics_bottom) = entry.lyrics_bottom_sp {
                    let min_lyrics_y = lyrics_bottom + config.lyrics_clearance_sp;
                    if top_y_sp < min_lyrics_y {
                        collisions.push(FiguredBassCollision {
                            kind: FiguredBassCollisionKind::LyricsOverlap,
                            first_entry_id: entry.id,
                            second_entry_id: None,
                            overlap_sp: min_lyrics_y - top_y_sp,
                            detail: format!("条目 {} 与歌词底边重叠", entry.id),
                        });
                    }
                }
            }

            layouts.push(FiguredBassStackLayout {
                entry_id: entry.id,
                measure: entry.measure,
                tick: entry.tick,
                x_center_sp,
                top_y_sp,
                bottom_y_sp,
                total_height_sp,
                max_width_sp,
                rows,
                tasto_solo: entry.tasto_solo,
            });
        }

        let horizontal = Self::detect_horizontal_collisions(&layouts, config);
        collisions.extend(horizontal);

        Ok(FiguredBassStackReport {
            layouts,
            extenders,
            collisions,
            by_measure,
            interval_histogram,
            accidental_histogram,
            system_top_y_sp,
            system_bottom_y_sp,
        })
    }

    pub fn detect_horizontal_collisions(
        layouts: &[FiguredBassStackLayout],
        config: &FiguredBassStackConfig,
    ) -> Vec<FiguredBassCollision> {
        let mut collisions = Vec::new();
        for pair in layouts.windows(2) {
            let left = &pair[0];
            let right = &pair[1];
            let left_edge = left.x_center_sp + left.max_width_sp * 0.5;
            let right_edge = right.x_center_sp - right.max_width_sp * 0.5;
            let gap = right_edge - left_edge;
            if gap < config.min_horizontal_gap_sp {
                collisions.push(FiguredBassCollision {
                    kind: FiguredBassCollisionKind::HorizontalOverlap,
                    first_entry_id: left.entry_id,
                    second_entry_id: Some(right.entry_id),
                    overlap_sp: config.min_horizontal_gap_sp - gap,
                    detail: format!(
                        "条目 {} 与条目 {} 横向间距 {:.2} 小于阈值 {:.2}",
                        left.entry_id, right.entry_id, gap, config.min_horizontal_gap_sp
                    ),
                });
            }
        }
        collisions
    }

    pub fn compute_measure_heights(report: &FiguredBassStackReport) -> BTreeMap<u32, f64> {
        let mut heights: BTreeMap<u32, f64> = BTreeMap::new();
        for layout in &report.layouts {
            let current = heights.entry(layout.measure).or_insert(0.0);
            if layout.total_height_sp > *current {
                *current = layout.total_height_sp;
            }
        }
        heights
    }

    fn alignment_offset(
        width_sp: f64,
        accidental_width_sp: f64,
        alignment: FiguredBassAlignment,
    ) -> f64 {
        match alignment {
            FiguredBassAlignment::BassCenter => -width_sp * 0.5,
            FiguredBassAlignment::BassLeft | FiguredBassAlignment::BaselineAligned => 0.0,
            FiguredBassAlignment::DecimalAligned => -((width_sp - accidental_width_sp) * 0.5),
        }
    }
}

#[cfg(test)]
mod tests;
