use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DynamicLevel {
    Pp,
    P,
    Mp,
    Mf,
    F,
    Ff,
}

impl DynamicLevel {
    pub fn rank(self) -> u8 {
        match self {
            Self::Pp => 0,
            Self::P => 1,
            Self::Mp => 2,
            Self::Mf => 3,
            Self::F => 4,
            Self::Ff => 5,
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Self::Pp => "pp",
            Self::P => "p",
            Self::Mp => "mp",
            Self::Mf => "mf",
            Self::F => "f",
            Self::Ff => "ff",
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Pp => "极弱",
            Self::P => "弱",
            Self::Mp => "中弱",
            Self::Mf => "中强",
            Self::F => "强",
            Self::Ff => "极强",
        }
    }

    pub fn from_symbol(symbol: &str) -> Option<Self> {
        match symbol.trim() {
            "pp" => Some(Self::Pp),
            "p" => Some(Self::P),
            "mp" => Some(Self::Mp),
            "mf" => Some(Self::Mf),
            "f" => Some(Self::F),
            "ff" => Some(Self::Ff),
            _ => None,
        }
    }

    pub fn all() -> [Self; 6] {
        [Self::Pp, Self::P, Self::Mp, Self::Mf, Self::F, Self::Ff]
    }

    pub fn default_velocity(self) -> u8 {
        match self {
            Self::Pp => 36,
            Self::P => 52,
            Self::Mp => 68,
            Self::Mf => 84,
            Self::F => 102,
            Self::Ff => 118,
        }
    }

    pub fn midi_velocity_range(self) -> (u8, u8) {
        match self {
            Self::Pp => (1, 43),
            Self::P => (44, 59),
            Self::Mp => (60, 75),
            Self::Mf => (76, 92),
            Self::F => (93, 109),
            Self::Ff => (110, 127),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum HairpinKind {
    Crescendo,
    Decrescendo,
}

impl HairpinKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Crescendo => "渐强",
            Self::Decrescendo => "渐弱",
        }
    }

    pub fn symbol(self) -> &'static str {
        match self {
            Self::Crescendo => "<",
            Self::Decrescendo => ">",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DynamicMark {
    pub id: u64,
    pub staff_id: u32,
    pub voice_id: u16,
    pub tick: u64,
    pub level: DynamicLevel,
    pub velocity_override: Option<u8>,
}

impl DynamicMark {
    pub fn effective_velocity(&self) -> u8 {
        match self.velocity_override {
            Some(vel) => vel,
            None => self.level.default_velocity(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HairpinSpan {
    pub id: u64,
    pub staff_id: u32,
    pub voice_id: u16,
    pub kind: HairpinKind,
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_dynamic: Option<DynamicLevel>,
    pub target_dynamic: Option<DynamicLevel>,
    pub start_mark_id: Option<u64>,
    pub end_mark_id: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SpanLimits {
    pub min_span_ticks: u64,
    pub max_span_ticks: u64,
    pub max_staff_tick: u64,
    pub allow_touching_endpoints: bool,
    pub require_target_dynamic: bool,
    pub require_monotonic_level: bool,
}

impl SpanLimits {
    pub fn default_spec() -> Self {
        Self {
            min_span_ticks: 120,
            max_span_ticks: 15_360,
            max_staff_tick: 3_840_000,
            allow_touching_endpoints: true,
            require_target_dynamic: true,
            require_monotonic_level: true,
        }
    }

    pub fn validate(&self) -> Result<(), DynamicsSpecError> {
        if self.min_span_ticks == 0 {
            return Err(DynamicsSpecError::new(
                DynamicsSpecErrorKind::InvalidLimits,
                0,
                "最小渐强渐弱跨度必须大于零刻度".to_string(),
            ));
        }
        if self.max_span_ticks < self.min_span_ticks {
            return Err(DynamicsSpecError::new(
                DynamicsSpecErrorKind::InvalidLimits,
                0,
                "最大渐强渐弱跨度不得小于最小跨度".to_string(),
            ));
        }
        if self.max_staff_tick < self.max_span_ticks {
            return Err(DynamicsSpecError::new(
                DynamicsSpecErrorKind::InvalidLimits,
                0,
                "谱表最大刻度上限不得小于最大楔形线跨度".to_string(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DynamicsSpecErrorKind {
    InvalidLimits,
    DuplicateMarkId,
    DuplicateHairpinId,
    DuplicateMarkAtTick,
    TickOutOfBounds,
    InvalidVelocityOverride,
    EmptyOrReversedSpan,
    SpanTooShort,
    SpanTooLong,
    MissingStartDynamic,
    MissingTargetDynamic,
    UnknownAnchorMark,
    AnchorScopeMismatch,
    AnchorTickMismatch,
    AnchorLevelMismatch,
    CrescendoNotIncreasing,
    DecrescendoNotDecreasing,
    OverlappingHairpins,
    VelocityNotMonotonic,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DynamicsSpecError {
    pub kind: DynamicsSpecErrorKind,
    pub entity_id: u64,
    pub message: String,
}

impl DynamicsSpecError {
    pub fn new(kind: DynamicsSpecErrorKind, entity_id: u64, message: String) -> Self {
        Self {
            kind,
            entity_id,
            message,
        }
    }
}

impl fmt::Display for DynamicsSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl Error for DynamicsSpecError {}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ResolvedHairpin {
    pub hairpin_id: u64,
    pub staff_id: u32,
    pub voice_id: u16,
    pub kind: HairpinKind,
    pub start_tick: u64,
    pub end_tick: u64,
    pub duration_ticks: u64,
    pub start_level: DynamicLevel,
    pub target_level: DynamicLevel,
    pub level_delta: i8,
    pub start_velocity: u8,
    pub target_velocity: u8,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LaneDynamicsSummary {
    pub staff_id: u32,
    pub voice_id: u16,
    pub mark_count: usize,
    pub hairpin_count: usize,
    pub min_level: Option<DynamicLevel>,
    pub max_level: Option<DynamicLevel>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DynamicsValidationReport {
    pub marks_by_id: BTreeMap<u64, DynamicMark>,
    pub marks_by_lane: BTreeMap<(u32, u16), BTreeMap<u64, u64>>,
    pub resolved_hairpins: Vec<ResolvedHairpin>,
    pub touched_lanes: BTreeSet<(u32, u16)>,
    pub total_marks: usize,
    pub total_hairpins: usize,
    pub crescendo_count: usize,
    pub decrescendo_count: usize,
    pub max_span_ticks_observed: u64,
    pub errors: Vec<DynamicsSpecError>,
}

impl DynamicsValidationReport {
    pub fn is_valid(&self) -> bool {
        self.errors.is_empty()
    }

    pub fn error_count_by_kind(&self) -> BTreeMap<DynamicsSpecErrorKind, usize> {
        let mut counts = BTreeMap::new();
        for err in &self.errors {
            let entry = counts.entry(err.kind).or_insert(0usize);
            *entry += 1;
        }
        counts
    }

    pub fn sample_velocity_at(&self, staff_id: u32, voice_id: u16, tick: u64) -> Option<u8> {
        for hp in &self.resolved_hairpins {
            if hp.staff_id == staff_id
                && hp.voice_id == voice_id
                && tick >= hp.start_tick
                && tick <= hp.end_tick
            {
                return interpolate_velocity(
                    hp.start_tick,
                    hp.end_tick,
                    hp.start_velocity,
                    hp.target_velocity,
                    tick,
                );
            }
        }
        let lane_marks = self.marks_by_lane.get(&(staff_id, voice_id))?;
        let (_, mark_id) = lane_marks.range(..=tick).next_back()?;
        let mark = self.marks_by_id.get(mark_id)?;
        Some(mark.effective_velocity())
    }

    pub fn lane_summary(&self, staff_id: u32, voice_id: u16) -> Option<LaneDynamicsSummary> {
        let key = (staff_id, voice_id);
        if !self.touched_lanes.contains(&key) {
            return None;
        }
        let mut mark_count = 0usize;
        let mut min_level: Option<DynamicLevel> = None;
        let mut max_level: Option<DynamicLevel> = None;
        if let Some(lane_marks) = self.marks_by_lane.get(&key) {
            for mark_id in lane_marks.values() {
                if let Some(mark) = self.marks_by_id.get(mark_id) {
                    mark_count += 1;
                    min_level = match min_level {
                        Some(cur) if cur <= mark.level => Some(cur),
                        _ => Some(mark.level),
                    };
                    max_level = match max_level {
                        Some(cur) if cur >= mark.level => Some(cur),
                        _ => Some(mark.level),
                    };
                }
            }
        }
        let mut hairpin_count = 0usize;
        for hp in &self.resolved_hairpins {
            if hp.staff_id == staff_id && hp.voice_id == voice_id {
                hairpin_count += 1;
                min_level = match min_level {
                    Some(cur) if cur <= hp.start_level => Some(cur),
                    _ => Some(hp.start_level),
                };
                min_level = match min_level {
                    Some(cur) if cur <= hp.target_level => Some(cur),
                    _ => Some(hp.target_level),
                };
                max_level = match max_level {
                    Some(cur) if cur >= hp.start_level => Some(cur),
                    _ => Some(hp.start_level),
                };
                max_level = match max_level {
                    Some(cur) if cur >= hp.target_level => Some(cur),
                    _ => Some(hp.target_level),
                };
            }
        }
        Some(LaneDynamicsSummary {
            staff_id,
            voice_id,
            mark_count,
            hairpin_count,
            min_level,
            max_level,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScoreDynamicsValidator {
    limits: SpanLimits,
    marks: BTreeMap<u64, DynamicMark>,
    hairpins: BTreeMap<u64, HairpinSpan>,
}

impl ScoreDynamicsValidator {
    pub fn new(limits: SpanLimits) -> Result<Self, DynamicsSpecError> {
        limits.validate()?;
        Ok(Self {
            limits,
            marks: BTreeMap::new(),
            hairpins: BTreeMap::new(),
        })
    }

    pub fn with_default_limits() -> Self {
        Self {
            limits: SpanLimits::default_spec(),
            marks: BTreeMap::new(),
            hairpins: BTreeMap::new(),
        }
    }

    pub fn limits(&self) -> SpanLimits {
        self.limits
    }

    pub fn add_mark(&mut self, mark: DynamicMark) -> Result<(), DynamicsSpecError> {
        if self.marks.contains_key(&mark.id) {
            return Err(DynamicsSpecError::new(
                DynamicsSpecErrorKind::DuplicateMarkId,
                mark.id,
                format!("力度记号编号 {} 重复", mark.id),
            ));
        }
        self.marks.insert(mark.id, mark);
        Ok(())
    }

    pub fn add_hairpin(&mut self, hairpin: HairpinSpan) -> Result<(), DynamicsSpecError> {
        if self.hairpins.contains_key(&hairpin.id) {
            return Err(DynamicsSpecError::new(
                DynamicsSpecErrorKind::DuplicateHairpinId,
                hairpin.id,
                format!("楔形线编号 {} 重复", hairpin.id),
            ));
        }
        self.hairpins.insert(hairpin.id, hairpin);
        Ok(())
    }

    pub fn validate_all(&self) -> DynamicsValidationReport {
        let mut errors = Vec::new();
        if let Err(err) = self.limits.validate() {
            errors.push(err);
        }

        let mut marks_by_lane: BTreeMap<(u32, u16), BTreeMap<u64, u64>> = BTreeMap::new();
        let mut touched_lanes: BTreeSet<(u32, u16)> = BTreeSet::new();

        for mark in self.marks.values() {
            let lane = (mark.staff_id, mark.voice_id);
            touched_lanes.insert(lane);

            if mark.tick > self.limits.max_staff_tick {
                errors.push(DynamicsSpecError::new(
                    DynamicsSpecErrorKind::TickOutOfBounds,
                    mark.id,
                    format!(
                        "力度记号 {} 位于刻度 {}，超出上限 {}",
                        mark.id, mark.tick, self.limits.max_staff_tick
                    ),
                ));
            }

            if let Some(vel) = mark.velocity_override
                && (vel == 0 || vel > 127)
            {
                errors.push(DynamicsSpecError::new(
                    DynamicsSpecErrorKind::InvalidVelocityOverride,
                    mark.id,
                    format!(
                        "力度记号 {} 的覆盖力度值 {} 超出有效范围 1..=127",
                        mark.id, vel
                    ),
                ));
            }

            let lane_map = marks_by_lane.entry(lane).or_default();
            if let Some(existing_id) = lane_map.get(&mark.tick) {
                errors.push(DynamicsSpecError::new(
                    DynamicsSpecErrorKind::DuplicateMarkAtTick,
                    mark.id,
                    format!(
                        "声部 ({}, {}) 刻度 {} 存在冲突力度记号 {} 与 {}",
                        mark.staff_id, mark.voice_id, mark.tick, existing_id, mark.id
                    ),
                ));
            } else {
                lane_map.insert(mark.tick, mark.id);
            }
        }

        let mut hairpins_by_lane: BTreeMap<(u32, u16), Vec<&HairpinSpan>> = BTreeMap::new();
        let mut resolved_hairpins = Vec::new();
        let mut crescendo_count = 0usize;
        let mut decrescendo_count = 0usize;
        let mut max_span_ticks_observed = 0u64;

        for hp in self.hairpins.values() {
            let lane = (hp.staff_id, hp.voice_id);
            touched_lanes.insert(lane);
            hairpins_by_lane.entry(lane).or_default().push(hp);

            match hp.kind {
                HairpinKind::Crescendo => crescendo_count += 1,
                HairpinKind::Decrescendo => decrescendo_count += 1,
            }

            if hp.start_tick > self.limits.max_staff_tick
                || hp.end_tick > self.limits.max_staff_tick
            {
                errors.push(DynamicsSpecError::new(
                    DynamicsSpecErrorKind::TickOutOfBounds,
                    hp.id,
                    format!(
                        "楔形线 {} 起止刻度 {}..{} 超出上限 {}",
                        hp.id, hp.start_tick, hp.end_tick, self.limits.max_staff_tick
                    ),
                ));
            }

            if hp.end_tick <= hp.start_tick {
                errors.push(DynamicsSpecError::new(
                    DynamicsSpecErrorKind::EmptyOrReversedSpan,
                    hp.id,
                    format!(
                        "楔形线 {} 结束刻度 {} 必须大于起始刻度 {}",
                        hp.id, hp.end_tick, hp.start_tick
                    ),
                ));
                continue;
            }

            let span = hp.end_tick - hp.start_tick;
            if span > max_span_ticks_observed {
                max_span_ticks_observed = span;
            }
            if span < self.limits.min_span_ticks {
                errors.push(DynamicsSpecError::new(
                    DynamicsSpecErrorKind::SpanTooShort,
                    hp.id,
                    format!(
                        "楔形线 {} 跨度 {} 刻度低于最小允许值 {}",
                        hp.id, span, self.limits.min_span_ticks
                    ),
                ));
            }
            if span > self.limits.max_span_ticks {
                errors.push(DynamicsSpecError::new(
                    DynamicsSpecErrorKind::SpanTooLong,
                    hp.id,
                    format!(
                        "楔形线 {} 跨度 {} 刻度超过最大允许值 {}",
                        hp.id, span, self.limits.max_span_ticks
                    ),
                ));
            }

            let start_anchor = resolve_anchor(
                &self.marks,
                hp,
                hp.start_mark_id,
                hp.start_tick,
                hp.start_dynamic,
                "起始",
                &mut errors,
            );
            let end_anchor = resolve_anchor(
                &self.marks,
                hp,
                hp.end_mark_id,
                hp.end_tick,
                hp.target_dynamic,
                "目标",
                &mut errors,
            );

            let start_level = start_anchor
                .map(|m| m.level)
                .or(hp.start_dynamic)
                .or_else(|| {
                    find_preceding_mark(&self.marks, &marks_by_lane, lane, hp.start_tick)
                        .map(|m| m.level)
                });
            let target_level = end_anchor
                .map(|m| m.level)
                .or(hp.target_dynamic)
                .or_else(|| {
                    find_exact_mark(&self.marks, &marks_by_lane, lane, hp.end_tick).map(|m| m.level)
                });

            let resolved_start = match start_level {
                Some(level) => level,
                None => {
                    errors.push(DynamicsSpecError::new(
                        DynamicsSpecErrorKind::MissingStartDynamic,
                        hp.id,
                        format!("楔形线 {} 缺少可用的起始力度记号", hp.id),
                    ));
                    continue;
                }
            };

            let resolved_target = match target_level {
                Some(level) => level,
                None => {
                    if self.limits.require_target_dynamic {
                        errors.push(DynamicsSpecError::new(
                            DynamicsSpecErrorKind::MissingTargetDynamic,
                            hp.id,
                            format!("楔形线 {} 缺少目标力度记号", hp.id),
                        ));
                    }
                    continue;
                }
            };

            let level_delta = resolved_target.rank() as i8 - resolved_start.rank() as i8;
            if self.limits.require_monotonic_level {
                match hp.kind {
                    HairpinKind::Crescendo if level_delta <= 0 => {
                        errors.push(DynamicsSpecError::new(
                            DynamicsSpecErrorKind::CrescendoNotIncreasing,
                            hp.id,
                            format!(
                                "渐强楔形线 {} 的目标力度 {} 未高于起始力度 {}",
                                hp.id,
                                resolved_target.symbol(),
                                resolved_start.symbol()
                            ),
                        ));
                    }
                    HairpinKind::Decrescendo if level_delta >= 0 => {
                        errors.push(DynamicsSpecError::new(
                            DynamicsSpecErrorKind::DecrescendoNotDecreasing,
                            hp.id,
                            format!(
                                "渐弱楔形线 {} 的目标力度 {} 未低于起始力度 {}",
                                hp.id,
                                resolved_target.symbol(),
                                resolved_start.symbol()
                            ),
                        ));
                    }
                    _ => {}
                }
            }

            let start_velocity = start_anchor
                .or_else(|| find_preceding_mark(&self.marks, &marks_by_lane, lane, hp.start_tick))
                .filter(|m| m.level == resolved_start)
                .map(DynamicMark::effective_velocity)
                .unwrap_or_else(|| resolved_start.default_velocity());
            let target_velocity = end_anchor
                .or_else(|| find_exact_mark(&self.marks, &marks_by_lane, lane, hp.end_tick))
                .filter(|m| m.level == resolved_target)
                .map(DynamicMark::effective_velocity)
                .unwrap_or_else(|| resolved_target.default_velocity());

            if self.limits.require_monotonic_level {
                match hp.kind {
                    HairpinKind::Crescendo if target_velocity <= start_velocity => {
                        errors.push(DynamicsSpecError::new(
                            DynamicsSpecErrorKind::VelocityNotMonotonic,
                            hp.id,
                            format!(
                                "渐强楔形线 {} 实际目标力度值 {} 未高于起始力度值 {}",
                                hp.id, target_velocity, start_velocity
                            ),
                        ));
                    }
                    HairpinKind::Decrescendo if target_velocity >= start_velocity => {
                        errors.push(DynamicsSpecError::new(
                            DynamicsSpecErrorKind::VelocityNotMonotonic,
                            hp.id,
                            format!(
                                "渐弱楔形线 {} 实际目标力度值 {} 未低于起始力度值 {}",
                                hp.id, target_velocity, start_velocity
                            ),
                        ));
                    }
                    _ => {}
                }
            }

            resolved_hairpins.push(ResolvedHairpin {
                hairpin_id: hp.id,
                staff_id: hp.staff_id,
                voice_id: hp.voice_id,
                kind: hp.kind,
                start_tick: hp.start_tick,
                end_tick: hp.end_tick,
                duration_ticks: span,
                start_level: resolved_start,
                target_level: resolved_target,
                level_delta,
                start_velocity,
                target_velocity,
            });
        }

        for ((staff_id, voice_id), mut list) in hairpins_by_lane {
            list.sort_by_key(|hp| (hp.start_tick, hp.end_tick, hp.id));
            let mut prev: Option<&HairpinSpan> = None;
            for cur in list {
                if cur.end_tick <= cur.start_tick {
                    continue;
                }
                if let Some(p) = prev {
                    let overlaps = if self.limits.allow_touching_endpoints {
                        cur.start_tick < p.end_tick
                    } else {
                        cur.start_tick <= p.end_tick
                    };
                    if overlaps {
                        errors.push(DynamicsSpecError::new(
                            DynamicsSpecErrorKind::OverlappingHairpins,
                            cur.id,
                            format!(
                                "声部 ({}, {}) 的楔形线 {} 与前序楔形线 {} 存在跨度重叠",
                                staff_id, voice_id, cur.id, p.id
                            ),
                        ));
                    }
                }
                prev = Some(cur);
            }
        }

        resolved_hairpins
            .sort_by_key(|hp| (hp.staff_id, hp.voice_id, hp.start_tick, hp.hairpin_id));

        DynamicsValidationReport {
            total_marks: self.marks.len(),
            total_hairpins: self.hairpins.len(),
            marks_by_id: self.marks.clone(),
            marks_by_lane,
            resolved_hairpins,
            touched_lanes,
            crescendo_count,
            decrescendo_count,
            max_span_ticks_observed,
            errors,
        }
    }

    pub fn validate_strict(&self) -> Result<DynamicsValidationReport, Vec<DynamicsSpecError>> {
        let report = self.validate_all();
        if report.is_valid() {
            Ok(report)
        } else {
            Err(report.errors)
        }
    }
}

fn resolve_anchor<'a>(
    marks: &'a BTreeMap<u64, DynamicMark>,
    hp: &HairpinSpan,
    mark_id: Option<u64>,
    expected_tick: u64,
    declared_level: Option<DynamicLevel>,
    role_label: &str,
    errors: &mut Vec<DynamicsSpecError>,
) -> Option<&'a DynamicMark> {
    let id = mark_id?;
    let mark = match marks.get(&id) {
        Some(m) => m,
        None => {
            errors.push(DynamicsSpecError::new(
                DynamicsSpecErrorKind::UnknownAnchorMark,
                hp.id,
                format!(
                    "楔形线 {} 引用的{}力度记号 {} 不存在",
                    hp.id, role_label, id
                ),
            ));
            return None;
        }
    };
    if mark.staff_id != hp.staff_id || mark.voice_id != hp.voice_id {
        errors.push(DynamicsSpecError::new(
            DynamicsSpecErrorKind::AnchorScopeMismatch,
            hp.id,
            format!(
                "楔形线 {} 的{}锚点记号 {} 所在声部不匹配",
                hp.id, role_label, id
            ),
        ));
    }
    if mark.tick != expected_tick {
        errors.push(DynamicsSpecError::new(
            DynamicsSpecErrorKind::AnchorTickMismatch,
            hp.id,
            format!(
                "楔形线 {} 的{}锚点记号 {} 刻度 {} 与端点 {} 不一致",
                hp.id, role_label, id, mark.tick, expected_tick
            ),
        ));
    }
    if let Some(level) = declared_level
        && level != mark.level
    {
        errors.push(DynamicsSpecError::new(
            DynamicsSpecErrorKind::AnchorLevelMismatch,
            hp.id,
            format!(
                "楔形线 {} 的{}声明力度 {} 与锚点记号 {} 的力度 {} 不一致",
                hp.id,
                role_label,
                level.symbol(),
                id,
                mark.level.symbol()
            ),
        ));
    }
    Some(mark)
}

fn find_preceding_mark<'a>(
    marks: &'a BTreeMap<u64, DynamicMark>,
    marks_by_lane: &BTreeMap<(u32, u16), BTreeMap<u64, u64>>,
    lane: (u32, u16),
    tick: u64,
) -> Option<&'a DynamicMark> {
    let lane_map = marks_by_lane.get(&lane)?;
    let (_, mark_id) = lane_map.range(..=tick).next_back()?;
    marks.get(mark_id)
}

fn find_exact_mark<'a>(
    marks: &'a BTreeMap<u64, DynamicMark>,
    marks_by_lane: &BTreeMap<(u32, u16), BTreeMap<u64, u64>>,
    lane: (u32, u16),
    tick: u64,
) -> Option<&'a DynamicMark> {
    let lane_map = marks_by_lane.get(&lane)?;
    let mark_id = lane_map.get(&tick)?;
    marks.get(mark_id)
}

pub fn validate_hairpin_monotonicity(
    kind: HairpinKind,
    start: DynamicLevel,
    target: DynamicLevel,
) -> Result<i8, String> {
    let delta = target.rank() as i8 - start.rank() as i8;
    match kind {
        HairpinKind::Crescendo if delta <= 0 => Err(format!(
            "渐强目标力度 {} 必须高于起始力度 {}",
            target.symbol(),
            start.symbol()
        )),
        HairpinKind::Decrescendo if delta >= 0 => Err(format!(
            "渐弱目标力度 {} 必须低于起始力度 {}",
            target.symbol(),
            start.symbol()
        )),
        _ => Ok(delta),
    }
}

pub fn interpolate_velocity(
    start_tick: u64,
    end_tick: u64,
    start_vel: u8,
    target_vel: u8,
    query_tick: u64,
) -> Option<u8> {
    if end_tick <= start_tick || query_tick < start_tick || query_tick > end_tick {
        return None;
    }
    let span = (end_tick - start_tick) as i128;
    let elapsed = (query_tick - start_tick) as i128;
    let s = start_vel as i128;
    let t = target_vel as i128;
    let interpolated = s + ((t - s) * elapsed) / span;
    Some(interpolated.clamp(1, 127) as u8)
}

pub fn validate_dynamics_score(
    marks: &[DynamicMark],
    hairpins: &[HairpinSpan],
    limits: SpanLimits,
) -> DynamicsValidationReport {
    let mut validator = ScoreDynamicsValidator {
        limits,
        marks: BTreeMap::new(),
        hairpins: BTreeMap::new(),
    };
    let mut duplicate_errors = Vec::new();
    for mark in marks {
        if let Err(err) = validator.add_mark(mark.clone()) {
            duplicate_errors.push(err);
        }
    }
    for hp in hairpins {
        if let Err(err) = validator.add_hairpin(hp.clone()) {
            duplicate_errors.push(err);
        }
    }
    let mut report = validator.validate_all();
    if !duplicate_errors.is_empty() {
        duplicate_errors.extend(report.errors);
        report.errors = duplicate_errors;
    }
    report
}

#[cfg(test)]
mod tests;
