use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GridDivisionFamily {
    Straight,
    Triplet,
    Dotted,
}

impl GridDivisionFamily {
    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Straight => "直拍细分",
            Self::Triplet => "三连音细分",
            Self::Dotted => "附点细分",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum GridDivision {
    Bar4,
    Bar2,
    Bar1,
    Half,
    Quarter,
    Eighth,
    Sixteenth,
    ThirtySecond,
    SixtyFourth,
    HalfTriplet,
    QuarterTriplet,
    EighthTriplet,
    SixteenthTriplet,
    ThirtySecondTriplet,
    HalfDotted,
    QuarterDotted,
    EighthDotted,
    SixteenthDotted,
}

impl GridDivision {
    pub fn family(&self) -> GridDivisionFamily {
        match self {
            Self::Bar4
            | Self::Bar2
            | Self::Bar1
            | Self::Half
            | Self::Quarter
            | Self::Eighth
            | Self::Sixteenth
            | Self::ThirtySecond
            | Self::SixtyFourth => GridDivisionFamily::Straight,
            Self::HalfTriplet
            | Self::QuarterTriplet
            | Self::EighthTriplet
            | Self::SixteenthTriplet
            | Self::ThirtySecondTriplet => GridDivisionFamily::Triplet,
            Self::HalfDotted | Self::QuarterDotted | Self::EighthDotted | Self::SixteenthDotted => {
                GridDivisionFamily::Dotted
            }
        }
    }

    pub fn is_triplet(&self) -> bool {
        self.family() == GridDivisionFamily::Triplet
    }

    pub fn is_dotted(&self) -> bool {
        self.family() == GridDivisionFamily::Dotted
    }

    pub fn is_straight(&self) -> bool {
        self.family() == GridDivisionFamily::Straight
    }

    pub fn label_zh(&self) -> &'static str {
        match self {
            Self::Bar4 => "4小节",
            Self::Bar2 => "2小节",
            Self::Bar1 => "1小节",
            Self::Half => "1/2音符",
            Self::Quarter => "1/4音符",
            Self::Eighth => "1/8音符",
            Self::Sixteenth => "1/16音符",
            Self::ThirtySecond => "1/32音符",
            Self::SixtyFourth => "1/64音符",
            Self::HalfTriplet => "1/2三连音",
            Self::QuarterTriplet => "1/4三连音",
            Self::EighthTriplet => "1/8三连音",
            Self::SixteenthTriplet => "1/16三连音",
            Self::ThirtySecondTriplet => "1/32三连音",
            Self::HalfDotted => "附点1/2音符",
            Self::QuarterDotted => "附点1/4音符",
            Self::EighthDotted => "附点1/8音符",
            Self::SixteenthDotted => "附点1/16音符",
        }
    }

    pub fn to_triplet_equivalent(&self) -> Result<Self, AdaptiveGridError> {
        match self {
            Self::Half => Ok(Self::HalfTriplet),
            Self::Quarter => Ok(Self::QuarterTriplet),
            Self::Eighth => Ok(Self::EighthTriplet),
            Self::Sixteenth => Ok(Self::SixteenthTriplet),
            Self::ThirtySecond => Ok(Self::ThirtySecondTriplet),
            Self::HalfTriplet
            | Self::QuarterTriplet
            | Self::EighthTriplet
            | Self::SixteenthTriplet
            | Self::ThirtySecondTriplet => Ok(*self),
            other => Err(AdaptiveGridError::DivisionTooCoarseForTriplet(*other)),
        }
    }

    pub fn to_straight_equivalent(&self) -> Self {
        match self {
            Self::HalfTriplet | Self::HalfDotted => Self::Half,
            Self::QuarterTriplet | Self::QuarterDotted => Self::Quarter,
            Self::EighthTriplet | Self::EighthDotted => Self::Eighth,
            Self::SixteenthTriplet | Self::SixteenthDotted => Self::Sixteenth,
            Self::ThirtySecondTriplet => Self::ThirtySecond,
            other => *other,
        }
    }

    pub fn ticks(&self, ppq: u32, time_sig: TimeSignature) -> Result<u64, AdaptiveGridError> {
        validate_ppq(ppq)?;
        time_sig.validate()?;
        let ppq_u64 = u64::from(ppq);
        let bar = time_sig.bar_ticks(ppq)?;
        let value = match self {
            Self::Bar4 => bar.checked_mul(4).ok_or(AdaptiveGridError::TickOverflow)?,
            Self::Bar2 => bar.checked_mul(2).ok_or(AdaptiveGridError::TickOverflow)?,
            Self::Bar1 => bar,
            Self::Half => ppq_u64
                .checked_mul(2)
                .ok_or(AdaptiveGridError::TickOverflow)?,
            Self::Quarter => ppq_u64,
            Self::Eighth => (ppq_u64 / 2).max(1),
            Self::Sixteenth => (ppq_u64 / 4).max(1),
            Self::ThirtySecond => (ppq_u64 / 8).max(1),
            Self::SixtyFourth => (ppq_u64 / 16).max(1),
            Self::HalfTriplet => (ppq_u64
                .checked_mul(4)
                .ok_or(AdaptiveGridError::TickOverflow)?
                / 3)
            .max(1),
            Self::QuarterTriplet => (ppq_u64
                .checked_mul(2)
                .ok_or(AdaptiveGridError::TickOverflow)?
                / 3)
            .max(1),
            Self::EighthTriplet => (ppq_u64 / 3).max(1),
            Self::SixteenthTriplet => (ppq_u64 / 6).max(1),
            Self::ThirtySecondTriplet => (ppq_u64 / 12).max(1),
            Self::HalfDotted => ppq_u64
                .checked_mul(3)
                .ok_or(AdaptiveGridError::TickOverflow)?,
            Self::QuarterDotted => (ppq_u64
                .checked_mul(3)
                .ok_or(AdaptiveGridError::TickOverflow)?
                / 2)
            .max(1),
            Self::EighthDotted => (ppq_u64
                .checked_mul(3)
                .ok_or(AdaptiveGridError::TickOverflow)?
                / 4)
            .max(1),
            Self::SixteenthDotted => (ppq_u64
                .checked_mul(3)
                .ok_or(AdaptiveGridError::TickOverflow)?
                / 8)
            .max(1),
        };
        Ok(value)
    }

    pub fn coarse_to_fine_for_family(family: GridDivisionFamily) -> Vec<Self> {
        match family {
            GridDivisionFamily::Straight => vec![
                Self::Bar4,
                Self::Bar2,
                Self::Bar1,
                Self::Half,
                Self::Quarter,
                Self::Eighth,
                Self::Sixteenth,
                Self::ThirtySecond,
                Self::SixtyFourth,
            ],
            GridDivisionFamily::Triplet => vec![
                Self::Bar4,
                Self::Bar2,
                Self::Bar1,
                Self::HalfTriplet,
                Self::QuarterTriplet,
                Self::EighthTriplet,
                Self::SixteenthTriplet,
                Self::ThirtySecondTriplet,
            ],
            GridDivisionFamily::Dotted => vec![
                Self::Bar4,
                Self::Bar2,
                Self::Bar1,
                Self::HalfDotted,
                Self::QuarterDotted,
                Self::EighthDotted,
                Self::SixteenthDotted,
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridSubdivisionMode {
    Adaptive,
    Fixed(GridDivision),
}

impl Default for GridSubdivisionMode {
    fn default() -> Self {
        Self::Adaptive
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct TimeSignature {
    pub numerator: u16,
    pub denominator: u16,
}

impl Default for TimeSignature {
    fn default() -> Self {
        Self {
            numerator: 4,
            denominator: 4,
        }
    }
}

impl TimeSignature {
    pub fn validate(&self) -> Result<(), AdaptiveGridError> {
        if self.numerator == 0 || self.numerator > 64 {
            return Err(AdaptiveGridError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        let valid_den = matches!(self.denominator, 1 | 2 | 4 | 8 | 16 | 32);
        if !valid_den {
            return Err(AdaptiveGridError::InvalidTimeSignature {
                numerator: self.numerator,
                denominator: self.denominator,
            });
        }
        Ok(())
    }

    pub fn is_compound(&self) -> bool {
        self.denominator == 8 && self.numerator >= 6 && self.numerator % 3 == 0
    }

    pub fn bar_ticks(&self, ppq: u32) -> Result<u64, AdaptiveGridError> {
        validate_ppq(ppq)?;
        self.validate()?;
        let num = u64::from(self.numerator);
        let den = u64::from(self.denominator);
        let whole_note = u64::from(ppq)
            .checked_mul(4)
            .ok_or(AdaptiveGridError::TickOverflow)?;
        let numerator_scaled = whole_note
            .checked_mul(num)
            .ok_or(AdaptiveGridError::TickOverflow)?;
        Ok((numerator_scaled / den).max(1))
    }

    pub fn beat_ticks(&self, ppq: u32) -> Result<u64, AdaptiveGridError> {
        validate_ppq(ppq)?;
        self.validate()?;
        let whole_note = u64::from(ppq)
            .checked_mul(4)
            .ok_or(AdaptiveGridError::TickOverflow)?;
        if self.is_compound() {
            let eighth = whole_note / 8;
            Ok(eighth
                .checked_mul(3)
                .ok_or(AdaptiveGridError::TickOverflow)?
                .max(1))
        } else {
            Ok((whole_note / u64::from(self.denominator)).max(1))
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DensityThresholdConfig {
    pub min_major_line_px: f64,
    pub min_minor_line_px: f64,
    pub min_label_px: f64,
    pub hysteresis_ratio: f64,
    pub fade_band_px: f64,
    pub max_visible_lines: usize,
}

impl Default for DensityThresholdConfig {
    fn default() -> Self {
        Self {
            min_major_line_px: 28.0,
            min_minor_line_px: 14.0,
            min_label_px: 56.0,
            hysteresis_ratio: 0.15,
            fade_band_px: 12.0,
            max_visible_lines: 512,
        }
    }
}

impl DensityThresholdConfig {
    pub fn validate(&self) -> Result<(), AdaptiveGridError> {
        if !self.min_minor_line_px.is_finite() || self.min_minor_line_px <= 0.0 {
            return Err(AdaptiveGridError::InvalidThreshold(
                "次级网格线最小像素间距必须为正有限数",
            ));
        }
        if !self.min_major_line_px.is_finite() || self.min_major_line_px < self.min_minor_line_px {
            return Err(AdaptiveGridError::InvalidThreshold(
                "主网格线最小像素间距必须不小于次级网格线间距",
            ));
        }
        if !self.min_label_px.is_finite() || self.min_label_px < self.min_major_line_px {
            return Err(AdaptiveGridError::InvalidThreshold(
                "刻度标签最小像素间距必须不小于主网格线间距",
            ));
        }
        if !self.hysteresis_ratio.is_finite()
            || self.hysteresis_ratio < 0.0
            || self.hysteresis_ratio >= 0.5
        {
            return Err(AdaptiveGridError::InvalidHysteresisRatio);
        }
        if !self.fade_band_px.is_finite() || self.fade_band_px < 0.0 {
            return Err(AdaptiveGridError::InvalidThreshold(
                "渐变过渡像素带宽必须为非负有限数",
            ));
        }
        if self.max_visible_lines == 0 {
            return Err(AdaptiveGridError::ZeroMaxVisibleLines);
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct TripletSwitchRule {
    pub auto_switch_on_compound_meter: bool,
    pub prefer_triplet_hint: bool,
    pub min_triplet_spacing_px: f64,
    pub max_triplet_fineness: GridDivision,
}

impl Default for TripletSwitchRule {
    fn default() -> Self {
        Self {
            auto_switch_on_compound_meter: true,
            prefer_triplet_hint: false,
            min_triplet_spacing_px: 16.0,
            max_triplet_fineness: GridDivision::SixteenthTriplet,
        }
    }
}

impl TripletSwitchRule {
    pub fn validate(&self) -> Result<(), AdaptiveGridError> {
        if !self.min_triplet_spacing_px.is_finite() || self.min_triplet_spacing_px <= 0.0 {
            return Err(AdaptiveGridError::InvalidThreshold(
                "三连音细分切换最小像素间距必须为正有限数",
            ));
        }
        if !self.max_triplet_fineness.is_triplet() {
            return Err(AdaptiveGridError::DivisionTooCoarseForTriplet(
                self.max_triplet_fineness,
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ZoomViewportState {
    pub ppq: u32,
    pub pixels_per_tick: f64,
    pub viewport_start_tick: u64,
    pub viewport_width_px: f64,
    pub time_signature: TimeSignature,
}

impl Default for ZoomViewportState {
    fn default() -> Self {
        Self {
            ppq: 960,
            pixels_per_tick: 0.1,
            viewport_start_tick: 0,
            viewport_width_px: 1280.0,
            time_signature: TimeSignature::default(),
        }
    }
}

impl ZoomViewportState {
    pub fn validate(&self) -> Result<(), AdaptiveGridError> {
        validate_ppq(self.ppq)?;
        self.time_signature.validate()?;
        if !self.pixels_per_tick.is_finite() || self.pixels_per_tick <= 0.0 {
            return Err(AdaptiveGridError::InvalidPixelsPerTick);
        }
        if !self.viewport_width_px.is_finite() || self.viewport_width_px <= 0.0 {
            return Err(AdaptiveGridError::InvalidViewportWidth);
        }
        Ok(())
    }

    pub fn pixels_per_division(&self, division: GridDivision) -> Result<f64, AdaptiveGridError> {
        self.validate()?;
        let ticks = division.ticks(self.ppq, self.time_signature)?;
        Ok((ticks as f64) * self.pixels_per_tick)
    }

    pub fn viewport_end_tick(&self) -> Result<u64, AdaptiveGridError> {
        self.validate()?;
        let span_f64 = (self.viewport_width_px / self.pixels_per_tick).ceil();
        if !span_f64.is_finite() || span_f64 < 0.0 || span_f64 > u64::MAX as f64 {
            return Err(AdaptiveGridError::TickOverflow);
        }
        self.viewport_start_tick
            .checked_add(span_f64 as u64)
            .ok_or(AdaptiveGridError::TickOverflow)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridLineKind {
    Bar,
    Beat,
    MajorSubdivision,
    MinorSubdivision,
    TripletSubdivision,
    DottedSubdivision,
}

#[derive(Debug, Clone, PartialEq)]
pub struct GridLineSpec {
    pub tick: u64,
    pub x_px: f64,
    pub kind: GridLineKind,
    pub opacity: f64,
    pub show_label: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedAdaptiveGrid {
    pub active_division: GridDivision,
    pub major_division: GridDivision,
    pub family: GridDivisionFamily,
    pub division_spacing_px: f64,
    pub major_spacing_px: f64,
    pub show_bar_labels: bool,
    pub show_beat_labels: bool,
    pub triplet_switched: bool,
    pub hysteresis_held: bool,
    pub truncated_by_budget: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GridTransitionRecord {
    pub seq: u64,
    pub from_division: Option<GridDivision>,
    pub to_division: GridDivision,
    pub family: GridDivisionFamily,
    pub reason_zh: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdaptiveGridError {
    InvalidPpq(u32),
    InvalidTimeSignature { numerator: u16, denominator: u16 },
    InvalidPixelsPerTick,
    InvalidViewportWidth,
    InvalidThreshold(&'static str),
    InvalidHysteresisRatio,
    ZeroMaxVisibleLines,
    TickOverflow,
    DivisionTooCoarseForTriplet(GridDivision),
    TripletDensityInsufficient { required_px: u32, actual_px: u32 },
    FamilyDisabled(GridDivisionFamily),
}

impl fmt::Display for AdaptiveGridError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidPpq(ppq) => {
                write!(f, "时间分辨率 PPQ 无效（{ppq}），允许范围为 96 至 192000")
            }
            Self::InvalidTimeSignature {
                numerator,
                denominator,
            } => {
                write!(f, "拍号无效（{numerator}/{denominator}）")
            }
            Self::InvalidPixelsPerTick => {
                write!(f, "每刻度像素密度必须为正有限数")
            }
            Self::InvalidViewportWidth => {
                write!(f, "时间轴视口宽度必须为正有限数")
            }
            Self::InvalidThreshold(msg) => write!(f, "{msg}"),
            Self::InvalidHysteresisRatio => {
                write!(f, "缩放迟滞系数必须位于 0.0 至 0.5 区间内（不含 0.5）")
            }
            Self::ZeroMaxVisibleLines => {
                write!(f, "单帧最大可见网格线预算必须大于零")
            }
            Self::TickOverflow => {
                write!(f, "时间轴刻度计算发生数值溢出")
            }
            Self::DivisionTooCoarseForTriplet(div) => {
                write!(f, "当前细分等级（{}）无法切换为三连音", div.label_zh())
            }
            Self::TripletDensityInsufficient {
                required_px,
                actual_px,
            } => {
                write!(
                    f,
                    "当前缩放密度不足以显示三连音细分（需要至少 {required_px} 像素，实际仅 {actual_px} 像素）"
                )
            }
            Self::FamilyDisabled(family) => {
                write!(f, "当前网格细分家族（{}）已禁用", family.label_zh())
            }
        }
    }
}

impl std::error::Error for AdaptiveGridError {}

fn validate_ppq(ppq: u32) -> Result<(), AdaptiveGridError> {
    if ppq < 96 || ppq > 192_000 {
        return Err(AdaptiveGridError::InvalidPpq(ppq));
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct AdaptiveGridResolver {
    pub config: DensityThresholdConfig,
    pub triplet_rule: TripletSwitchRule,
    pub mode: GridSubdivisionMode,
    previous_division: Option<GridDivision>,
    enabled_families: BTreeSet<GridDivisionFamily>,
    family_candidates: BTreeMap<GridDivisionFamily, Vec<GridDivision>>,
    transition_log: BTreeMap<u64, GridTransitionRecord>,
    next_seq: u64,
}

impl Default for AdaptiveGridResolver {
    fn default() -> Self {
        let mut enabled_families = BTreeSet::new();
        enabled_families.insert(GridDivisionFamily::Straight);
        enabled_families.insert(GridDivisionFamily::Triplet);
        enabled_families.insert(GridDivisionFamily::Dotted);

        let mut family_candidates = BTreeMap::new();
        family_candidates.insert(
            GridDivisionFamily::Straight,
            GridDivision::coarse_to_fine_for_family(GridDivisionFamily::Straight),
        );
        family_candidates.insert(
            GridDivisionFamily::Triplet,
            GridDivision::coarse_to_fine_for_family(GridDivisionFamily::Triplet),
        );
        family_candidates.insert(
            GridDivisionFamily::Dotted,
            GridDivision::coarse_to_fine_for_family(GridDivisionFamily::Dotted),
        );

        Self {
            config: DensityThresholdConfig::default(),
            triplet_rule: TripletSwitchRule::default(),
            mode: GridSubdivisionMode::Adaptive,
            previous_division: None,
            enabled_families,
            family_candidates,
            transition_log: BTreeMap::new(),
            next_seq: 1,
        }
    }
}

impl AdaptiveGridResolver {
    pub fn new(
        config: DensityThresholdConfig,
        triplet_rule: TripletSwitchRule,
    ) -> Result<Self, AdaptiveGridError> {
        config.validate()?;
        triplet_rule.validate()?;
        Ok(Self {
            config,
            triplet_rule,
            ..Self::default()
        })
    }

    pub fn set_family_enabled(&mut self, family: GridDivisionFamily, enabled: bool) {
        if enabled {
            self.enabled_families.insert(family);
        } else {
            self.enabled_families.remove(&family);
        }
    }

    pub fn is_family_enabled(&self, family: GridDivisionFamily) -> bool {
        self.enabled_families.contains(&family)
    }

    pub fn previous_division(&self) -> Option<GridDivision> {
        self.previous_division
    }

    pub fn transition_count(&self) -> usize {
        self.transition_log.len()
    }

    pub fn transitions(&self) -> &BTreeMap<u64, GridTransitionRecord> {
        &self.transition_log
    }

    pub fn reset_hysteresis(&mut self) {
        self.previous_division = None;
    }

    fn record_transition(
        &mut self,
        from_division: Option<GridDivision>,
        to_division: GridDivision,
        family: GridDivisionFamily,
        reason_zh: &str,
    ) {
        let seq = self.next_seq;
        self.next_seq = self.next_seq.saturating_add(1);
        self.transition_log.insert(
            seq,
            GridTransitionRecord {
                seq,
                from_division,
                to_division,
                family,
                reason_zh: reason_zh.to_string(),
            },
        );
    }

    fn choose_family(&self, viewport: &ZoomViewportState) -> (GridDivisionFamily, bool) {
        if self.enabled_families.contains(&GridDivisionFamily::Triplet)
            && (self.triplet_rule.prefer_triplet_hint
                || (self.triplet_rule.auto_switch_on_compound_meter
                    && viewport.time_signature.is_compound()))
        {
            return (GridDivisionFamily::Triplet, true);
        }
        if self
            .enabled_families
            .contains(&GridDivisionFamily::Straight)
        {
            return (GridDivisionFamily::Straight, false);
        }
        if self.enabled_families.contains(&GridDivisionFamily::Dotted) {
            return (GridDivisionFamily::Dotted, false);
        }
        (GridDivisionFamily::Triplet, true)
    }

    fn filter_candidates(
        &self,
        family: GridDivisionFamily,
        viewport: &ZoomViewportState,
    ) -> Result<Vec<GridDivision>, AdaptiveGridError> {
        let base = self
            .family_candidates
            .get(&family)
            .cloned()
            .unwrap_or_else(|| GridDivision::coarse_to_fine_for_family(family));
        if family != GridDivisionFamily::Triplet {
            return Ok(base);
        }
        let max_triplet_ticks = self
            .triplet_rule
            .max_triplet_fineness
            .ticks(viewport.ppq, viewport.time_signature)?;
        let mut out = Vec::new();
        for div in base {
            if !div.is_triplet() {
                out.push(div);
                continue;
            }
            let div_ticks = div.ticks(viewport.ppq, viewport.time_signature)?;
            if div_ticks >= max_triplet_ticks {
                out.push(div);
            }
        }
        Ok(out)
    }

    pub fn resolve(
        &mut self,
        viewport: &ZoomViewportState,
    ) -> Result<ResolvedAdaptiveGrid, AdaptiveGridError> {
        self.config.validate()?;
        self.triplet_rule.validate()?;
        viewport.validate()?;

        let (selected, family, triplet_switched, hysteresis_held, reason_zh) = match self.mode {
            GridSubdivisionMode::Fixed(fixed_div) => (
                fixed_div,
                fixed_div.family(),
                fixed_div.is_triplet(),
                false,
                "固定细分模式",
            ),
            GridSubdivisionMode::Adaptive => {
                let (preferred_family, want_triplet) = self.choose_family(viewport);
                let mut effective_family = preferred_family;
                let mut triplet_ok = want_triplet;

                if effective_family == GridDivisionFamily::Triplet {
                    let triplet_candidates =
                        self.filter_candidates(GridDivisionFamily::Triplet, viewport)?;
                    let mut any_triplet_visible = false;
                    for div in &triplet_candidates {
                        if div.is_triplet()
                            && viewport.pixels_per_division(*div)?
                                >= self.triplet_rule.min_triplet_spacing_px
                        {
                            any_triplet_visible = true;
                            break;
                        }
                    }
                    if !any_triplet_visible
                        && self
                            .enabled_families
                            .contains(&GridDivisionFamily::Straight)
                    {
                        effective_family = GridDivisionFamily::Straight;
                        triplet_ok = false;
                    }
                }

                let min_threshold = if effective_family == GridDivisionFamily::Triplet {
                    self.config
                        .min_minor_line_px
                        .max(self.triplet_rule.min_triplet_spacing_px)
                } else {
                    self.config.min_minor_line_px
                };

                let candidates = self.filter_candidates(effective_family, viewport)?;
                let mut chosen = candidates.first().copied().unwrap_or(GridDivision::Bar1);
                for div in &candidates {
                    let spacing = viewport.pixels_per_division(*div)?;
                    if spacing >= min_threshold {
                        chosen = *div;
                    }
                }

                let mut held = false;
                if let Some(prev) = self.previous_division
                    && prev.family() == effective_family
                    && prev != chosen
                {
                    let prev_spacing = viewport.pixels_per_division(prev)?;
                    let lower_guard = min_threshold * (1.0 - self.config.hysteresis_ratio);
                    let upper_guard = min_threshold * (1.0 + self.config.hysteresis_ratio);
                    if prev_spacing >= lower_guard && prev_spacing <= upper_guard {
                        chosen = prev;
                        held = true;
                    }
                }

                let reason = if held {
                    "迟滞带保持避免抖动"
                } else if triplet_ok {
                    "自适应切换至三连音细分"
                } else {
                    "自适应像素密度匹配"
                };
                (chosen, effective_family, triplet_ok, held, reason)
            }
        };

        if self.previous_division != Some(selected) {
            self.record_transition(self.previous_division, selected, family, reason_zh);
            self.previous_division = Some(selected);
        }

        let division_spacing_px = viewport.pixels_per_division(selected)?;
        let major_division = self.select_major_division(selected, viewport)?;
        let major_spacing_px = viewport.pixels_per_division(major_division)?;
        let bar_spacing_px = viewport.pixels_per_division(GridDivision::Bar1)?;
        let beat_spacing_px =
            (viewport.time_signature.beat_ticks(viewport.ppq)? as f64) * viewport.pixels_per_tick;

        let span_ticks = viewport
            .viewport_end_tick()?
            .saturating_sub(viewport.viewport_start_tick);
        let div_ticks = selected.ticks(viewport.ppq, viewport.time_signature)?;
        let estimated_lines = (span_ticks / div_ticks).saturating_add(2);
        let truncated_by_budget = estimated_lines > self.config.max_visible_lines as u64;

        Ok(ResolvedAdaptiveGrid {
            active_division: selected,
            major_division,
            family,
            division_spacing_px,
            major_spacing_px,
            show_bar_labels: bar_spacing_px >= self.config.min_label_px,
            show_beat_labels: beat_spacing_px >= self.config.min_label_px,
            triplet_switched,
            hysteresis_held,
            truncated_by_budget,
        })
    }

    fn select_major_division(
        &self,
        active: GridDivision,
        viewport: &ZoomViewportState,
    ) -> Result<GridDivision, AdaptiveGridError> {
        let active_ticks = active.ticks(viewport.ppq, viewport.time_signature)?;
        let candidates = [
            GridDivision::Bar4,
            GridDivision::Bar2,
            GridDivision::Bar1,
            GridDivision::Half,
            GridDivision::Quarter,
        ];
        let mut best = GridDivision::Bar1;
        for div in candidates {
            let ticks = div.ticks(viewport.ppq, viewport.time_signature)?;
            let spacing = viewport.pixels_per_division(div)?;
            if ticks >= active_ticks && spacing >= self.config.min_major_line_px {
                best = div;
            }
        }
        Ok(best)
    }

    pub fn build_visible_lines(
        &mut self,
        viewport: &ZoomViewportState,
    ) -> Result<(ResolvedAdaptiveGrid, Vec<GridLineSpec>), AdaptiveGridError> {
        let resolved = self.resolve(viewport)?;
        let step_ticks = resolved
            .active_division
            .ticks(viewport.ppq, viewport.time_signature)?;
        let bar_ticks = viewport.time_signature.bar_ticks(viewport.ppq)?;
        let beat_ticks = viewport.time_signature.beat_ticks(viewport.ppq)?;
        let major_ticks = resolved
            .major_division
            .ticks(viewport.ppq, viewport.time_signature)?;
        let start_tick = viewport.viewport_start_tick;
        let end_tick = viewport.viewport_end_tick()?;

        let first_tick = if start_tick == 0 {
            0
        } else {
            let rem = start_tick % step_ticks;
            if rem == 0 {
                start_tick
            } else {
                start_tick
                    .checked_add(step_ticks - rem)
                    .ok_or(AdaptiveGridError::TickOverflow)?
            }
        };

        let mut lines = Vec::new();
        let mut tick = first_tick;
        let minor_opacity = self.compute_minor_opacity(resolved.division_spacing_px);

        while tick <= end_tick && lines.len() < self.config.max_visible_lines {
            let x_px = ((tick.saturating_sub(start_tick)) as f64) * viewport.pixels_per_tick;
            let (kind, opacity, show_label) = if tick % bar_ticks == 0 {
                (GridLineKind::Bar, 1.0, resolved.show_bar_labels)
            } else if tick % beat_ticks == 0 {
                (GridLineKind::Beat, 0.78, resolved.show_beat_labels)
            } else if tick % major_ticks == 0 {
                (GridLineKind::MajorSubdivision, 0.58, false)
            } else if resolved.active_division.is_triplet() {
                (GridLineKind::TripletSubdivision, minor_opacity, false)
            } else if resolved.active_division.is_dotted() {
                (GridLineKind::DottedSubdivision, minor_opacity, false)
            } else {
                (GridLineKind::MinorSubdivision, minor_opacity, false)
            };

            lines.push(GridLineSpec {
                tick,
                x_px,
                kind,
                opacity,
                show_label,
            });

            match tick.checked_add(step_ticks) {
                Some(next) if next > tick => tick = next,
                _ => break,
            }
        }

        Ok((resolved, lines))
    }

    fn compute_minor_opacity(&self, spacing_px: f64) -> f64 {
        if self.config.fade_band_px <= 0.0 {
            return 0.42;
        }
        let ratio = ((spacing_px - self.config.min_minor_line_px) / self.config.fade_band_px)
            .clamp(0.0, 1.0);
        0.18 + 0.30 * ratio
    }

    pub fn snap_tick(
        &self,
        tick: u64,
        viewport: &ZoomViewportState,
        division: GridDivision,
    ) -> Result<u64, AdaptiveGridError> {
        viewport.validate()?;
        let step = division.ticks(viewport.ppq, viewport.time_signature)?;
        let rem = tick % step;
        if rem * 2 >= step {
            tick.checked_add(step - rem)
                .ok_or(AdaptiveGridError::TickOverflow)
        } else {
            Ok(tick - rem)
        }
    }

    pub fn switch_family_with_guard(
        &mut self,
        target: GridDivisionFamily,
        viewport: &ZoomViewportState,
    ) -> Result<GridDivision, AdaptiveGridError> {
        self.triplet_rule.validate()?;
        viewport.validate()?;
        if !self.enabled_families.contains(&target) {
            return Err(AdaptiveGridError::FamilyDisabled(target));
        }
        if target == GridDivisionFamily::Triplet {
            let candidates = self.filter_candidates(GridDivisionFamily::Triplet, viewport)?;
            let mut best: Option<(GridDivision, f64)> = None;
            let mut max_seen = 0.0_f64;
            for div in candidates {
                if !div.is_triplet() {
                    continue;
                }
                let spacing = viewport.pixels_per_division(div)?;
                if spacing > max_seen {
                    max_seen = spacing;
                }
                if spacing >= self.triplet_rule.min_triplet_spacing_px {
                    best = Some((div, spacing));
                }
            }
            if let Some((div, _)) = best {
                self.triplet_rule.prefer_triplet_hint = true;
                self.record_transition(self.previous_division, div, target, "手动切换至三连音家族");
                self.previous_division = Some(div);
                return Ok(div);
            }
            return Err(AdaptiveGridError::TripletDensityInsufficient {
                required_px: self.triplet_rule.min_triplet_spacing_px.ceil() as u32,
                actual_px: max_seen.floor().max(0.0) as u32,
            });
        }
        self.triplet_rule.prefer_triplet_hint = false;
        let resolved = self.resolve(viewport)?;
        Ok(resolved.active_division)
    }

    pub fn audit_density_curve(
        &self,
        base_viewport: &ZoomViewportState,
        zoom_factors: &[f64],
    ) -> Result<Vec<ResolvedAdaptiveGrid>, AdaptiveGridError> {
        let mut results = Vec::with_capacity(zoom_factors.len());
        let mut clone = self.clone();
        for factor in zoom_factors {
            if !factor.is_finite() || *factor <= 0.0 {
                return Err(AdaptiveGridError::InvalidPixelsPerTick);
            }
            let vp = ZoomViewportState {
                pixels_per_tick: base_viewport.pixels_per_tick * (*factor),
                ..*base_viewport
            };
            results.push(clone.resolve(&vp)?);
        }
        Ok(results)
    }
}

#[cfg(test)]
mod tests;
