use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum OttavaKind {
    OttavaAlta,
    OttavaBassa,
    QuindicesimaAlta,
    QuindicesimaBassa,
}

impl OttavaKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::OttavaAlta => "8va",
            Self::OttavaBassa => "8vb",
            Self::QuindicesimaAlta => "15ma",
            Self::QuindicesimaBassa => "15mb",
        }
    }

    pub fn parenthesized_label(self) -> &'static str {
        match self {
            Self::OttavaAlta => "(8va)",
            Self::OttavaBassa => "(8vb)",
            Self::QuindicesimaAlta => "(15ma)",
            Self::QuindicesimaBassa => "(15mb)",
        }
    }

    pub fn semitone_shift(self) -> i8 {
        match self {
            Self::OttavaAlta => 12,
            Self::OttavaBassa => -12,
            Self::QuindicesimaAlta => 24,
            Self::QuindicesimaBassa => -24,
        }
    }

    pub fn diatonic_step_shift(self) -> i32 {
        match self {
            Self::OttavaAlta => 7,
            Self::OttavaBassa => -7,
            Self::QuindicesimaAlta => 14,
            Self::QuindicesimaBassa => -14,
        }
    }

    pub fn octave_shift(self) -> i8 {
        match self {
            Self::OttavaAlta => 1,
            Self::OttavaBassa => -1,
            Self::QuindicesimaAlta => 2,
            Self::QuindicesimaBassa => -2,
        }
    }

    pub fn default_placement(self) -> PlacementSide {
        match self {
            Self::OttavaAlta | Self::QuindicesimaAlta => PlacementSide::Above,
            Self::OttavaBassa | Self::QuindicesimaBassa => PlacementSide::Below,
        }
    }

    pub fn hook_direction(self) -> HookDirection {
        match self.default_placement() {
            PlacementSide::Above => HookDirection::Down,
            PlacementSide::Below => HookDirection::Up,
        }
    }

    pub fn sounding_to_written_midi(self, sounding_midi: u8) -> Result<u8, OttavaSpecError> {
        if sounding_midi > 127 {
            return Err(OttavaSpecError::MidiOutOfRange {
                value: i32::from(sounding_midi),
                context: "实音 MIDI 音高超出 0..=127 范围",
            });
        }
        let target = i32::from(sounding_midi) - i32::from(self.semitone_shift());
        if !(0..=127).contains(&target) {
            return Err(OttavaSpecError::MidiOutOfRange {
                value: target,
                context: "八度记谱移位后 MIDI 音高超出 0..=127 范围",
            });
        }
        Ok(target as u8)
    }

    pub fn written_to_sounding_midi(self, written_midi: u8) -> Result<u8, OttavaSpecError> {
        if written_midi > 127 {
            return Err(OttavaSpecError::MidiOutOfRange {
                value: i32::from(written_midi),
                context: "记谱 MIDI 音高超出 0..=127 范围",
            });
        }
        let target = i32::from(written_midi) + i32::from(self.semitone_shift());
        if !(0..=127).contains(&target) {
            return Err(OttavaSpecError::MidiOutOfRange {
                value: target,
                context: "八度还原实音后 MIDI 音高超出 0..=127 范围",
            });
        }
        Ok(target as u8)
    }

    pub fn sounding_to_written_diatonic(self, sounding_step: i32) -> i32 {
        sounding_step - self.diatonic_step_shift()
    }

    pub fn written_to_sounding_diatonic(self, written_step: i32) -> i32 {
        written_step + self.diatonic_step_shift()
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PlacementSide {
    Above,
    Below,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HookDirection {
    Down,
    Up,
    None,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LineStyle {
    Dashed,
    Solid,
    Dotted,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LocoPolicy {
    Never,
    OnExplicitCancel,
    AlwaysAfterEnd,
    OnlyWhenCrossesMeasure,
}

#[derive(Clone, Debug, PartialEq)]
pub enum OttavaSpecError {
    EmptySpannerId,
    DuplicateSpannerId {
        spanner_id: String,
    },
    InvalidMeasureRange {
        start_measure: u32,
        end_measure: u32,
    },
    InvalidTickRange {
        start_tick: u64,
        end_tick: u64,
    },
    InvalidHorizontalRange {
        start_x_sp: f64,
        end_x_sp: f64,
    },
    MidiOutOfRange {
        value: i32,
        context: &'static str,
    },
    EmptySystems,
    InvalidSystemRange {
        system_index: u32,
        reason: &'static str,
    },
    SystemsNotOrdered {
        previous_system: u32,
        current_system: u32,
    },
    NonFiniteMetric {
        field: &'static str,
    },
    InvalidMetricRange {
        field: &'static str,
        value: f64,
    },
    OverlappingSpanner {
        staff_id: u32,
        placement: PlacementSide,
        first_id: String,
        second_id: String,
    },
    SpannerOutsideSystems {
        spanner_id: String,
    },
    CollisionBudgetExceeded {
        spanner_id: String,
        system_index: u32,
        required_shift_sp: f64,
        max_shift_sp: f64,
    },
    InvalidNoteObstacle {
        note_id: String,
        reason: &'static str,
    },
}

impl fmt::Display for OttavaSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptySpannerId => write!(f, "八度记号标识符不能为空"),
            Self::DuplicateSpannerId { spanner_id } => {
                write!(f, "存在重复的八度记号标识符：{spanner_id}")
            }
            Self::InvalidMeasureRange {
                start_measure,
                end_measure,
            } => write!(
                f,
                "小节范围无效：起始小节 {start_measure} 大于结束小节 {end_measure}"
            ),
            Self::InvalidTickRange {
                start_tick,
                end_tick,
            } => write!(
                f,
                "Tick 范围无效：起始 {start_tick} 必须小于结束 {end_tick}"
            ),
            Self::InvalidHorizontalRange {
                start_x_sp,
                end_x_sp,
            } => write!(
                f,
                "水平坐标范围无效：起始 {start_x_sp} 必须小于结束 {end_x_sp}"
            ),
            Self::MidiOutOfRange { value, context } => {
                write!(f, "{context}（当前值：{value}）")
            }
            Self::EmptySystems => write!(f, "谱行布局列表不能为空"),
            Self::InvalidSystemRange {
                system_index,
                reason,
            } => write!(f, "谱行 {system_index} 布局无效：{reason}"),
            Self::SystemsNotOrdered {
                previous_system,
                current_system,
            } => write!(
                f,
                "谱行布局未按时间递增排列：谱行 {previous_system} 与谱行 {current_system}"
            ),
            Self::NonFiniteMetric { field } => {
                write!(f, "排版参数 {field} 必须为有限数值")
            }
            Self::InvalidMetricRange { field, value } => {
                write!(f, "排版参数 {field} 取值无效：{value}")
            }
            Self::OverlappingSpanner {
                staff_id,
                placement,
                first_id,
                second_id,
            } => {
                let side = match placement {
                    PlacementSide::Above => "上方",
                    PlacementSide::Below => "下方",
                };
                write!(
                    f,
                    "谱表 {staff_id} {side}存在时间重叠的八度记号：{first_id} 与 {second_id}"
                )
            }
            Self::SpannerOutsideSystems { spanner_id } => {
                write!(f, "八度记号 {spanner_id} 未落在任何有效谱行范围内")
            }
            Self::CollisionBudgetExceeded {
                spanner_id,
                system_index,
                required_shift_sp,
                max_shift_sp,
            } => write!(
                f,
                "八度记号 {spanner_id} 在谱行 {system_index} 避让位移 {required_shift_sp:.2} 超出上限 {max_shift_sp:.2}"
            ),
            Self::InvalidNoteObstacle { note_id, reason } => {
                write!(f, "音符碰撞体 {note_id} 数据无效：{reason}")
            }
        }
    }
}

impl Error for OttavaSpecError {}

fn check_finite(field: &'static str, value: f64) -> Result<(), OttavaSpecError> {
    if !value.is_finite() {
        return Err(OttavaSpecError::NonFiniteMetric { field });
    }
    Ok(())
}

fn check_positive(field: &'static str, value: f64) -> Result<(), OttavaSpecError> {
    check_finite(field, value)?;
    if value <= 0.0 {
        return Err(OttavaSpecError::InvalidMetricRange { field, value });
    }
    Ok(())
}

fn check_non_negative(field: &'static str, value: f64) -> Result<(), OttavaSpecError> {
    check_finite(field, value)?;
    if value < 0.0 {
        return Err(OttavaSpecError::InvalidMetricRange { field, value });
    }
    Ok(())
}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpannerLineSpec {
    pub style: LineStyle,
    pub dash_length_sp: f64,
    pub gap_length_sp: f64,
    pub stroke_width_sp: f64,
    pub hook_length_sp: f64,
}

impl SpannerLineSpec {
    pub fn standard_dashed() -> Self {
        Self {
            style: LineStyle::Dashed,
            dash_length_sp: 0.75,
            gap_length_sp: 0.5,
            stroke_width_sp: 0.14,
            hook_length_sp: 0.9,
        }
    }

    pub fn validate(&self) -> Result<(), OttavaSpecError> {
        check_positive("dash_length_sp", self.dash_length_sp)?;
        check_non_negative("gap_length_sp", self.gap_length_sp)?;
        check_positive("stroke_width_sp", self.stroke_width_sp)?;
        check_positive("hook_length_sp", self.hook_length_sp)?;
        Ok(())
    }
}

impl Default for SpannerLineSpec {
    fn default() -> Self {
        Self::standard_dashed()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct StaffGeometry {
    pub staff_id: u32,
    pub top_line_y_sp: f64,
    pub bottom_line_y_sp: f64,
    pub line_spacing_sp: f64,
    pub min_clearance_sp: f64,
    pub min_ledger_gap_sp: f64,
    pub default_above_y_sp: f64,
    pub default_below_y_sp: f64,
    pub stacked_gap_sp: f64,
    pub max_shift_sp: f64,
}

impl StaffGeometry {
    pub fn standard_five_line(staff_id: u32) -> Self {
        Self {
            staff_id,
            top_line_y_sp: 0.0,
            bottom_line_y_sp: 4.0,
            line_spacing_sp: 1.0,
            min_clearance_sp: 0.65,
            min_ledger_gap_sp: 0.55,
            default_above_y_sp: -1.5,
            default_below_y_sp: 5.5,
            stacked_gap_sp: 1.35,
            max_shift_sp: 8.0,
        }
    }

    pub fn validate(&self) -> Result<(), OttavaSpecError> {
        check_finite("top_line_y_sp", self.top_line_y_sp)?;
        check_finite("bottom_line_y_sp", self.bottom_line_y_sp)?;
        if self.bottom_line_y_sp <= self.top_line_y_sp {
            return Err(OttavaSpecError::InvalidMetricRange {
                field: "bottom_line_y_sp",
                value: self.bottom_line_y_sp,
            });
        }
        check_positive("line_spacing_sp", self.line_spacing_sp)?;
        check_non_negative("min_clearance_sp", self.min_clearance_sp)?;
        check_non_negative("min_ledger_gap_sp", self.min_ledger_gap_sp)?;
        check_finite("default_above_y_sp", self.default_above_y_sp)?;
        check_finite("default_below_y_sp", self.default_below_y_sp)?;
        if self.default_above_y_sp >= self.top_line_y_sp {
            return Err(OttavaSpecError::InvalidMetricRange {
                field: "default_above_y_sp",
                value: self.default_above_y_sp,
            });
        }
        if self.default_below_y_sp <= self.bottom_line_y_sp {
            return Err(OttavaSpecError::InvalidMetricRange {
                field: "default_below_y_sp",
                value: self.default_below_y_sp,
            });
        }
        check_positive("stacked_gap_sp", self.stacked_gap_sp)?;
        check_positive("max_shift_sp", self.max_shift_sp)?;
        Ok(())
    }

    pub fn default_baseline_for(&self, placement: PlacementSide) -> f64 {
        match placement {
            PlacementSide::Above => self.default_above_y_sp,
            PlacementSide::Below => self.default_below_y_sp,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SystemLayout {
    pub system_index: u32,
    pub start_measure: u32,
    pub end_measure: u32,
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub staff: StaffGeometry,
}

impl SystemLayout {
    pub fn validate(&self) -> Result<(), OttavaSpecError> {
        if self.start_measure > self.end_measure {
            return Err(OttavaSpecError::InvalidSystemRange {
                system_index: self.system_index,
                reason: "起始小节大于结束小节",
            });
        }
        if self.start_tick >= self.end_tick {
            return Err(OttavaSpecError::InvalidSystemRange {
                system_index: self.system_index,
                reason: "起始 tick 必须小于结束 tick",
            });
        }
        check_finite("start_x_sp", self.start_x_sp)?;
        check_finite("end_x_sp", self.end_x_sp)?;
        if self.start_x_sp >= self.end_x_sp {
            return Err(OttavaSpecError::InvalidSystemRange {
                system_index: self.system_index,
                reason: "起始水平坐标必须小于结束水平坐标",
            });
        }
        self.staff.validate()
    }

    pub fn tick_to_x(&self, tick: u64) -> f64 {
        let clamped = tick.clamp(self.start_tick, self.end_tick);
        let span_ticks = (self.end_tick - self.start_tick) as f64;
        let ratio = (clamped - self.start_tick) as f64 / span_ticks;
        normalize_zero(self.start_x_sp + ratio * (self.end_x_sp - self.start_x_sp))
    }

    pub fn estimate_measure(&self, tick: u64) -> u32 {
        let clamped = tick.clamp(self.start_tick, self.end_tick.saturating_sub(1));
        let measure_count = u64::from(self.end_measure - self.start_measure + 1);
        let span_ticks = self.end_tick - self.start_tick;
        let offset = clamped - self.start_tick;
        let idx = (u128::from(offset) * u128::from(measure_count)) / u128::from(span_ticks);
        let bounded = (idx as u32).min(self.end_measure - self.start_measure);
        self.start_measure + bounded
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct NoteObstacle {
    pub note_id: String,
    pub staff_id: u32,
    pub system_index: u32,
    pub measure_index: u32,
    pub tick: u64,
    pub x_sp: f64,
    pub head_top_y_sp: f64,
    pub head_bottom_y_sp: f64,
    pub has_stem: bool,
    pub stem_top_y_sp: f64,
    pub stem_bottom_y_sp: f64,
    pub ledger_count_above: u32,
    pub ledger_count_below: u32,
    pub ledger_top_y_sp: f64,
    pub ledger_bottom_y_sp: f64,
    pub accidental_top_y_sp: Option<f64>,
    pub accidental_bottom_y_sp: Option<f64>,
}

impl NoteObstacle {
    pub fn from_staff_step(
        note_id: impl Into<String>,
        staff: &StaffGeometry,
        system_index: u32,
        measure_index: u32,
        tick: u64,
        x_sp: f64,
        steps_below_top_line: i32,
        stem_up: bool,
        stem_length_sp: f64,
    ) -> Result<Self, OttavaSpecError> {
        let id = note_id.into();
        if id.is_empty() {
            return Err(OttavaSpecError::InvalidNoteObstacle {
                note_id: id,
                reason: "音符标识符不能为空",
            });
        }
        check_finite("x_sp", x_sp)?;
        check_non_negative("stem_length_sp", stem_length_sp)?;
        let half_space = staff.line_spacing_sp * 0.5;
        let center_y = staff.top_line_y_sp + f64::from(steps_below_top_line) * half_space;
        let head_top = center_y - half_space;
        let head_bottom = center_y + half_space;
        let (stem_top, stem_bottom) = if stem_up {
            (center_y - stem_length_sp, center_y)
        } else {
            (center_y, center_y + stem_length_sp)
        };
        let ledger_count_above = if steps_below_top_line <= -2 {
            ((-steps_below_top_line) / 2) as u32
        } else {
            0
        };
        let ledger_count_below = if steps_below_top_line >= 10 {
            ((steps_below_top_line - 8) / 2) as u32
        } else {
            0
        };
        let ledger_top = if ledger_count_above > 0 {
            staff.top_line_y_sp - f64::from(ledger_count_above) * staff.line_spacing_sp
        } else {
            staff.top_line_y_sp
        };
        let ledger_bottom = if ledger_count_below > 0 {
            staff.bottom_line_y_sp + f64::from(ledger_count_below) * staff.line_spacing_sp
        } else {
            staff.bottom_line_y_sp
        };
        Ok(Self {
            note_id: id,
            staff_id: staff.staff_id,
            system_index,
            measure_index,
            tick,
            x_sp,
            head_top_y_sp: normalize_zero(head_top),
            head_bottom_y_sp: normalize_zero(head_bottom),
            has_stem: stem_length_sp > 0.0,
            stem_top_y_sp: normalize_zero(stem_top),
            stem_bottom_y_sp: normalize_zero(stem_bottom),
            ledger_count_above,
            ledger_count_below,
            ledger_top_y_sp: normalize_zero(ledger_top),
            ledger_bottom_y_sp: normalize_zero(ledger_bottom),
            accidental_top_y_sp: None,
            accidental_bottom_y_sp: None,
        })
    }

    pub fn validate(&self) -> Result<(), OttavaSpecError> {
        if self.note_id.is_empty() {
            return Err(OttavaSpecError::InvalidNoteObstacle {
                note_id: self.note_id.clone(),
                reason: "音符标识符不能为空",
            });
        }
        check_finite("x_sp", self.x_sp)?;
        check_finite("head_top_y_sp", self.head_top_y_sp)?;
        check_finite("head_bottom_y_sp", self.head_bottom_y_sp)?;
        if self.head_bottom_y_sp < self.head_top_y_sp {
            return Err(OttavaSpecError::InvalidNoteObstacle {
                note_id: self.note_id.clone(),
                reason: "符头下边界小于上边界",
            });
        }
        check_finite("stem_top_y_sp", self.stem_top_y_sp)?;
        check_finite("stem_bottom_y_sp", self.stem_bottom_y_sp)?;
        check_finite("ledger_top_y_sp", self.ledger_top_y_sp)?;
        check_finite("ledger_bottom_y_sp", self.ledger_bottom_y_sp)?;
        if let Some(top) = self.accidental_top_y_sp {
            check_finite("accidental_top_y_sp", top)?;
        }
        if let Some(bottom) = self.accidental_bottom_y_sp {
            check_finite("accidental_bottom_y_sp", bottom)?;
        }
        Ok(())
    }

    pub fn upper_extent_y_sp(&self, ledger_gap_sp: f64) -> (f64, bool, bool) {
        let mut best_y = self.head_top_y_sp;
        let mut hit_stem = false;
        let mut hit_ledger = false;
        if self.has_stem && self.stem_top_y_sp < best_y {
            best_y = self.stem_top_y_sp;
            hit_stem = true;
        }
        if self.ledger_count_above > 0 {
            let ledger_bound = self.ledger_top_y_sp - ledger_gap_sp;
            if ledger_bound < best_y {
                best_y = ledger_bound;
                hit_ledger = true;
            }
        }
        if let Some(acc_top) = self.accidental_top_y_sp {
            if acc_top < best_y {
                best_y = acc_top;
            }
        }
        (normalize_zero(best_y), hit_ledger, hit_stem)
    }

    pub fn lower_extent_y_sp(&self, ledger_gap_sp: f64) -> (f64, bool, bool) {
        let mut best_y = self.head_bottom_y_sp;
        let mut hit_stem = false;
        let mut hit_ledger = false;
        if self.has_stem && self.stem_bottom_y_sp > best_y {
            best_y = self.stem_bottom_y_sp;
            hit_stem = true;
        }
        if self.ledger_count_below > 0 {
            let ledger_bound = self.ledger_bottom_y_sp + ledger_gap_sp;
            if ledger_bound > best_y {
                best_y = ledger_bound;
                hit_ledger = true;
            }
        }
        if let Some(acc_bottom) = self.accidental_bottom_y_sp {
            if acc_bottom > best_y {
                best_y = acc_bottom;
            }
        }
        (normalize_zero(best_y), hit_ledger, hit_stem)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct OttavaSpanner {
    pub id: String,
    pub staff_id: u32,
    pub kind: OttavaKind,
    pub start_measure: u32,
    pub end_measure: u32,
    pub start_tick: u64,
    pub end_tick: u64,
    pub line_spec: SpannerLineSpec,
    pub loco_policy: LocoPolicy,
    pub explicit_loco_cancel: bool,
    pub show_bracket_at_end: bool,
    pub allow_continuation_parens: bool,
}

impl OttavaSpanner {
    pub fn new(
        id: impl Into<String>,
        staff_id: u32,
        kind: OttavaKind,
        start_measure: u32,
        end_measure: u32,
        start_tick: u64,
        end_tick: u64,
    ) -> Result<Self, OttavaSpecError> {
        let spanner = Self {
            id: id.into(),
            staff_id,
            kind,
            start_measure,
            end_measure,
            start_tick,
            end_tick,
            line_spec: SpannerLineSpec::standard_dashed(),
            loco_policy: LocoPolicy::OnExplicitCancel,
            explicit_loco_cancel: false,
            show_bracket_at_end: true,
            allow_continuation_parens: true,
        };
        spanner.validate()?;
        Ok(spanner)
    }

    pub fn validate(&self) -> Result<(), OttavaSpecError> {
        if self.id.is_empty() {
            return Err(OttavaSpecError::EmptySpannerId);
        }
        if self.start_measure > self.end_measure {
            return Err(OttavaSpecError::InvalidMeasureRange {
                start_measure: self.start_measure,
                end_measure: self.end_measure,
            });
        }
        if self.start_tick >= self.end_tick {
            return Err(OttavaSpecError::InvalidTickRange {
                start_tick: self.start_tick,
                end_tick: self.end_tick,
            });
        }
        self.line_spec.validate()
    }

    pub fn crosses_measure(&self) -> bool {
        self.end_measure > self.start_measure
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct LocoAnnotation {
    pub spanner_id: String,
    pub staff_id: u32,
    pub system_index: u32,
    pub measure_index: u32,
    pub tick: u64,
    pub x_sp: f64,
    pub y_sp: f64,
    pub placement: PlacementSide,
    pub text: &'static str,
    pub parenthesized: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SystemBreakSegment {
    pub spanner_id: String,
    pub staff_id: u32,
    pub system_index: u32,
    pub segment_index: usize,
    pub total_segments: usize,
    pub kind: OttavaKind,
    pub placement: PlacementSide,
    pub label_text: &'static str,
    pub is_continuation: bool,
    pub continues_to_next_system: bool,
    pub start_measure: u32,
    pub end_measure: u32,
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_x_sp: f64,
    pub end_x_sp: f64,
    pub baseline_y_sp: f64,
    pub hook_direction: HookDirection,
    pub hook_length_sp: f64,
    pub line_style: LineStyle,
    pub dash_length_sp: f64,
    pub gap_length_sp: f64,
    pub stroke_width_sp: f64,
    pub avoids_ledger: bool,
    pub avoids_stem: bool,
    pub collision_shift_sp: f64,
    pub colliding_note_ids: BTreeSet<String>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SpannerPlan {
    pub spanner_id: String,
    pub staff_id: u32,
    pub kind: OttavaKind,
    pub placement: PlacementSide,
    pub crosses_measure: bool,
    pub crosses_system: bool,
    pub segments: Vec<SystemBreakSegment>,
    pub loco_annotation: Option<LocoAnnotation>,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BatchSpannerPlan {
    pub plans: BTreeMap<String, SpannerPlan>,
    pub by_system: BTreeMap<u32, Vec<SystemBreakSegment>>,
    pub loco_annotations: BTreeMap<String, LocoAnnotation>,
    pub total_segments: usize,
    pub total_collision_adjusted: usize,
}

fn validate_systems(systems: &[SystemLayout]) -> Result<(), OttavaSpecError> {
    if systems.is_empty() {
        return Err(OttavaSpecError::EmptySystems);
    }
    let mut prev: Option<&SystemLayout> = None;
    for system in systems {
        system.validate()?;
        if let Some(p) = prev {
            if system.start_tick < p.end_tick || system.system_index <= p.system_index {
                return Err(OttavaSpecError::SystemsNotOrdered {
                    previous_system: p.system_index,
                    current_system: system.system_index,
                });
            }
        }
        prev = Some(system);
    }
    Ok(())
}

pub fn split_spanner_across_systems(
    spanner: &OttavaSpanner,
    systems: &[SystemLayout],
) -> Result<Vec<SystemBreakSegment>, OttavaSpecError> {
    spanner.validate()?;
    validate_systems(systems)?;
    let mut raw_slices: Vec<(&SystemLayout, u64, u64)> = Vec::new();
    for system in systems {
        if system.staff.staff_id != spanner.staff_id {
            continue;
        }
        let overlap_start = spanner.start_tick.max(system.start_tick);
        let overlap_end = spanner.end_tick.min(system.end_tick);
        if overlap_start < overlap_end {
            raw_slices.push((system, overlap_start, overlap_end));
        }
    }
    if raw_slices.is_empty() {
        return Err(OttavaSpecError::SpannerOutsideSystems {
            spanner_id: spanner.id.clone(),
        });
    }
    let total = raw_slices.len();
    let placement = spanner.kind.default_placement();
    let mut segments = Vec::with_capacity(total);
    for (idx, (system, seg_start_tick, seg_end_tick)) in raw_slices.into_iter().enumerate() {
        let is_continuation = idx > 0;
        let continues_to_next_system = idx + 1 < total;
        let label_text = if is_continuation && spanner.allow_continuation_parens {
            spanner.kind.parenthesized_label()
        } else {
            spanner.kind.label()
        };
        let hook_direction = if continues_to_next_system || !spanner.show_bracket_at_end {
            HookDirection::None
        } else {
            spanner.kind.hook_direction()
        };
        let hook_length_sp = if hook_direction == HookDirection::None {
            0.0
        } else {
            spanner.line_spec.hook_length_sp
        };
        let start_x_sp = system.tick_to_x(seg_start_tick);
        let end_x_sp = system.tick_to_x(seg_end_tick);
        if start_x_sp >= end_x_sp {
            return Err(OttavaSpecError::InvalidHorizontalRange {
                start_x_sp,
                end_x_sp,
            });
        }
        let start_measure = if idx == 0 {
            spanner.start_measure
        } else {
            system.estimate_measure(seg_start_tick)
        };
        let end_measure = if idx + 1 == total {
            spanner.end_measure
        } else {
            system.estimate_measure(seg_end_tick.saturating_sub(1))
        };
        segments.push(SystemBreakSegment {
            spanner_id: spanner.id.clone(),
            staff_id: spanner.staff_id,
            system_index: system.system_index,
            segment_index: idx,
            total_segments: total,
            kind: spanner.kind,
            placement,
            label_text,
            is_continuation,
            continues_to_next_system,
            start_measure,
            end_measure,
            start_tick: seg_start_tick,
            end_tick: seg_end_tick,
            start_x_sp,
            end_x_sp,
            baseline_y_sp: system.staff.default_baseline_for(placement),
            hook_direction,
            hook_length_sp,
            line_style: spanner.line_spec.style,
            dash_length_sp: spanner.line_spec.dash_length_sp,
            gap_length_sp: spanner.line_spec.gap_length_sp,
            stroke_width_sp: spanner.line_spec.stroke_width_sp,
            avoids_ledger: false,
            avoids_stem: false,
            collision_shift_sp: 0.0,
            colliding_note_ids: BTreeSet::new(),
        });
    }
    Ok(segments)
}

pub fn resolve_segment_collisions(
    segment: &mut SystemBreakSegment,
    obstacles: &[NoteObstacle],
    staff: &StaffGeometry,
) -> Result<(), OttavaSpecError> {
    staff.validate()?;
    let default_y = staff.default_baseline_for(segment.placement);
    let mut target_y = default_y;
    let mut avoided_ledger = false;
    let mut avoided_stem = false;
    let mut colliding = BTreeSet::new();
    for obs in obstacles {
        obs.validate()?;
        if obs.staff_id != segment.staff_id || obs.system_index != segment.system_index {
            continue;
        }
        let in_tick_range = obs.tick >= segment.start_tick && obs.tick < segment.end_tick;
        let in_x_range = obs.x_sp >= segment.start_x_sp && obs.x_sp <= segment.end_x_sp;
        if !in_tick_range && !in_x_range {
            continue;
        }
        match segment.placement {
            PlacementSide::Above => {
                let (upper, hit_ledger, hit_stem) = obs.upper_extent_y_sp(staff.min_ledger_gap_sp);
                let required = upper - staff.min_clearance_sp;
                if required < target_y {
                    target_y = required;
                    colliding.insert(obs.note_id.clone());
                    avoided_ledger |= hit_ledger;
                    avoided_stem |= hit_stem;
                }
            }
            PlacementSide::Below => {
                let (lower, hit_ledger, hit_stem) = obs.lower_extent_y_sp(staff.min_ledger_gap_sp);
                let required = lower + staff.min_clearance_sp;
                if required > target_y {
                    target_y = required;
                    colliding.insert(obs.note_id.clone());
                    avoided_ledger |= hit_ledger;
                    avoided_stem |= hit_stem;
                }
            }
        }
    }
    let shift = match segment.placement {
        PlacementSide::Above => (default_y - target_y).max(0.0),
        PlacementSide::Below => (target_y - default_y).max(0.0),
    };
    if shift > staff.max_shift_sp {
        return Err(OttavaSpecError::CollisionBudgetExceeded {
            spanner_id: segment.spanner_id.clone(),
            system_index: segment.system_index,
            required_shift_sp: shift,
            max_shift_sp: staff.max_shift_sp,
        });
    }
    segment.baseline_y_sp = normalize_zero(target_y);
    segment.collision_shift_sp = normalize_zero(shift);
    segment.avoids_ledger = avoided_ledger;
    segment.avoids_stem = avoided_stem;
    segment.colliding_note_ids = colliding;
    Ok(())
}

pub fn should_emit_loco(spanner: &OttavaSpanner) -> bool {
    match spanner.loco_policy {
        LocoPolicy::Never => false,
        LocoPolicy::OnExplicitCancel => spanner.explicit_loco_cancel,
        LocoPolicy::AlwaysAfterEnd => true,
        LocoPolicy::OnlyWhenCrossesMeasure => spanner.crosses_measure(),
    }
}

pub fn build_loco_annotation(
    spanner: &OttavaSpanner,
    last_segment: &SystemBreakSegment,
) -> Option<LocoAnnotation> {
    if !should_emit_loco(spanner) {
        return None;
    }
    let parenthesized = spanner.allow_continuation_parens && last_segment.is_continuation;
    Some(LocoAnnotation {
        spanner_id: spanner.id.clone(),
        staff_id: spanner.staff_id,
        system_index: last_segment.system_index,
        measure_index: last_segment.end_measure,
        tick: spanner.end_tick,
        x_sp: last_segment.end_x_sp,
        y_sp: last_segment.baseline_y_sp,
        placement: last_segment.placement,
        text: "loco",
        parenthesized,
    })
}

pub fn resolve_stacked_segments_on_system(
    segments: &mut [SystemBreakSegment],
    stacked_gap_sp: f64,
) {
    let count = segments.len();
    for i in 0..count {
        for j in (i + 1)..count {
            if segments[i].staff_id != segments[j].staff_id
                || segments[i].placement != segments[j].placement
            {
                continue;
            }
            let horiz_overlap = segments[i].start_x_sp < segments[j].end_x_sp
                && segments[j].start_x_sp < segments[i].end_x_sp;
            if !horiz_overlap {
                continue;
            }
            let gap = (segments[i].baseline_y_sp - segments[j].baseline_y_sp).abs();
            if gap < stacked_gap_sp {
                let adjusted = match segments[i].placement {
                    PlacementSide::Above => segments[i].baseline_y_sp - stacked_gap_sp,
                    PlacementSide::Below => segments[i].baseline_y_sp + stacked_gap_sp,
                };
                segments[j].baseline_y_sp = normalize_zero(adjusted);
                segments[j].collision_shift_sp += stacked_gap_sp - gap;
            }
        }
    }
}

fn check_no_same_side_overlap(spanners: &[OttavaSpanner]) -> Result<(), OttavaSpecError> {
    let mut seen_ids = BTreeSet::new();
    let mut grouped: BTreeMap<(u32, PlacementSide), Vec<&OttavaSpanner>> = BTreeMap::new();
    for spanner in spanners {
        spanner.validate()?;
        if !seen_ids.insert(spanner.id.as_str()) {
            return Err(OttavaSpecError::DuplicateSpannerId {
                spanner_id: spanner.id.clone(),
            });
        }
        grouped
            .entry((spanner.staff_id, spanner.kind.default_placement()))
            .or_default()
            .push(spanner);
    }
    for ((staff_id, placement), mut list) in grouped {
        list.sort_by_key(|s| (s.start_tick, s.end_tick, s.id.as_str()));
        for pair in list.windows(2) {
            let first = pair[0];
            let second = pair[1];
            if first.end_tick > second.start_tick {
                return Err(OttavaSpecError::OverlappingSpanner {
                    staff_id,
                    placement,
                    first_id: first.id.clone(),
                    second_id: second.id.clone(),
                });
            }
        }
    }
    Ok(())
}

pub fn plan_ottava_spanner(
    spanner: &OttavaSpanner,
    systems: &[SystemLayout],
    obstacles: &[NoteObstacle],
) -> Result<SpannerPlan, OttavaSpecError> {
    let mut segments = split_spanner_across_systems(spanner, systems)?;
    let system_map: BTreeMap<u32, &SystemLayout> =
        systems.iter().map(|s| (s.system_index, s)).collect();
    for segment in &mut segments {
        if let Some(sys) = system_map.get(&segment.system_index) {
            resolve_segment_collisions(segment, obstacles, &sys.staff)?;
        }
    }
    let loco_annotation = segments
        .last()
        .and_then(|last| build_loco_annotation(spanner, last));
    let crosses_system = segments.len() > 1;
    Ok(SpannerPlan {
        spanner_id: spanner.id.clone(),
        staff_id: spanner.staff_id,
        kind: spanner.kind,
        placement: spanner.kind.default_placement(),
        crosses_measure: spanner.crosses_measure(),
        crosses_system,
        segments,
        loco_annotation,
    })
}

pub fn plan_ottava_spanners(
    spanners: &[OttavaSpanner],
    systems: &[SystemLayout],
    obstacles: &[NoteObstacle],
) -> Result<BatchSpannerPlan, OttavaSpecError> {
    validate_systems(systems)?;
    check_no_same_side_overlap(spanners)?;
    let mut plans = BTreeMap::new();
    let mut by_system: BTreeMap<u32, Vec<SystemBreakSegment>> = BTreeMap::new();
    let mut loco_annotations = BTreeMap::new();
    let mut total_segments = 0usize;
    let mut total_collision_adjusted = 0usize;
    let system_map: BTreeMap<u32, &SystemLayout> =
        systems.iter().map(|s| (s.system_index, s)).collect();

    for spanner in spanners {
        let plan = plan_ottava_spanner(spanner, systems, obstacles)?;
        for seg in &plan.segments {
            by_system
                .entry(seg.system_index)
                .or_default()
                .push(seg.clone());
            total_segments += 1;
            if seg.collision_shift_sp > 0.0 {
                total_collision_adjusted += 1;
            }
        }
        if let Some(loco) = &plan.loco_annotation {
            loco_annotations.insert(spanner.id.clone(), loco.clone());
        }
        plans.insert(spanner.id.clone(), plan);
    }

    for (sys_idx, segs) in &mut by_system {
        if let Some(sys) = system_map.get(sys_idx) {
            resolve_stacked_segments_on_system(segs, sys.staff.stacked_gap_sp);
        }
    }

    Ok(BatchSpannerPlan {
        plans,
        by_system,
        loco_annotations,
        total_segments,
        total_collision_adjusted,
    })
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    let prime: u64 = 0x0000_0100_0000_01b3;
    for byte in bytes {
        *hash ^= u64::from(*byte);
        *hash = hash.wrapping_mul(prime);
    }
}

pub fn deterministic_plan_fingerprint(batch: &BatchSpannerPlan) -> String {
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    fnv1a_update(&mut hash, &batch.total_segments.to_le_bytes());
    fnv1a_update(&mut hash, &batch.total_collision_adjusted.to_le_bytes());
    for (id, plan) in &batch.plans {
        fnv1a_update(&mut hash, id.as_bytes());
        fnv1a_update(&mut hash, plan.kind.label().as_bytes());
        fnv1a_update(&mut hash, &[u8::from(plan.crosses_measure)]);
        fnv1a_update(&mut hash, &[u8::from(plan.crosses_system)]);
        for seg in &plan.segments {
            fnv1a_update(&mut hash, &seg.system_index.to_le_bytes());
            fnv1a_update(&mut hash, seg.label_text.as_bytes());
            fnv1a_update(&mut hash, &seg.start_tick.to_le_bytes());
            fnv1a_update(&mut hash, &seg.end_tick.to_le_bytes());
            fnv1a_update(&mut hash, &seg.baseline_y_sp.to_bits().to_le_bytes());
            fnv1a_update(&mut hash, &[seg.hook_direction as u8]);
            fnv1a_update(&mut hash, &[u8::from(seg.avoids_ledger)]);
            fnv1a_update(&mut hash, &[u8::from(seg.avoids_stem)]);
        }
        if let Some(loco) = &plan.loco_annotation {
            fnv1a_update(&mut hash, loco.text.as_bytes());
            fnv1a_update(&mut hash, &loco.tick.to_le_bytes());
            fnv1a_update(&mut hash, &[u8::from(loco.parenthesized)]);
        }
    }
    format!("ottava-v1:{hash:016x}")
}

#[cfg(test)]
mod tests;
