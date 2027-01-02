use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

fn min_velocity_value() -> u8 {
    1
}

fn max_velocity_value() -> u8 {
    127
}

fn tie_epsilon() -> f64 {
    1e-9
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VelocityLaneError {
    InvalidGeometry(&'static str),
    InvalidTickRange,
    InvalidVelocityRange,
    EmptySelection,
    DuplicateStemId(u64),
    StemNotFound(u64),
    NonFiniteInput,
    InvalidCurveParameter,
}

impl fmt::Display for VelocityLaneError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidGeometry(detail) => write!(f, "泳道几何参数无效：{}", detail),
            Self::InvalidTickRange => write!(f, "时间刻度范围无效，结束刻度必须大于或等于起始刻度"),
            Self::InvalidVelocityRange => write!(f, "力度数值超出有效范围（1 至 127）"),
            Self::EmptySelection => write!(f, "当前没有可应用斜坡操作的目标音符"),
            Self::DuplicateStemId(id) => write!(f, "检测到重复的音符标识：{}", id),
            Self::StemNotFound(id) => write!(f, "未找到指定的音符标识：{}", id),
            Self::NonFiniteInput => write!(f, "坐标或缩放参数必须为有限数值"),
            Self::InvalidCurveParameter => write!(f, "斜坡曲线参数无效"),
        }
    }
}

impl std::error::Error for VelocityLaneError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LaneRect {
    pub x: f64,
    pub y: f64,
    pub width: f64,
    pub height: f64,
}

impl LaneRect {
    pub fn new(x: f64, y: f64, width: f64, height: f64) -> Result<Self, VelocityLaneError> {
        if !x.is_finite() || !y.is_finite() || !width.is_finite() || !height.is_finite() {
            return Err(VelocityLaneError::NonFiniteInput);
        }
        if width <= 0.0 || height <= 0.0 {
            return Err(VelocityLaneError::InvalidGeometry("宽高必须大于零"));
        }
        Ok(Self {
            x,
            y,
            width,
            height,
        })
    }

    pub fn right(self) -> f64 {
        self.x + self.width
    }

    pub fn bottom(self) -> f64 {
        self.y + self.height
    }

    pub fn contains_point(self, px: f64, py: f64) -> bool {
        px.is_finite()
            && py.is_finite()
            && px >= self.x
            && px <= self.right()
            && py >= self.y
            && py <= self.bottom()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Viewport {
    pub start_tick: u64,
    pub ticks_per_px: f64,
    pub rect: LaneRect,
}

impl Viewport {
    pub fn new(
        start_tick: u64,
        ticks_per_px: f64,
        rect: LaneRect,
    ) -> Result<Self, VelocityLaneError> {
        if !ticks_per_px.is_finite() {
            return Err(VelocityLaneError::NonFiniteInput);
        }
        if ticks_per_px <= 0.0 {
            return Err(VelocityLaneError::InvalidGeometry("每像素刻度数必须大于零"));
        }
        let _ = LaneRect::new(rect.x, rect.y, rect.width, rect.height)?;
        Ok(Self {
            start_tick,
            ticks_per_px,
            rect,
        })
    }

    pub fn tick_to_x(self, tick: u64) -> Result<f64, VelocityLaneError> {
        let _ = LaneRect::new(self.rect.x, self.rect.y, self.rect.width, self.rect.height)?;
        if !self.ticks_per_px.is_finite() || self.ticks_per_px <= 0.0 {
            return Err(VelocityLaneError::InvalidGeometry("每像素刻度数必须大于零"));
        }
        let delta = tick as f64 - self.start_tick as f64;
        let x = self.rect.x + delta / self.ticks_per_px;
        if !x.is_finite() {
            return Err(VelocityLaneError::NonFiniteInput);
        }
        Ok(x)
    }

    pub fn x_to_tick(self, px: f64) -> Result<u64, VelocityLaneError> {
        if !px.is_finite() || !self.ticks_per_px.is_finite() {
            return Err(VelocityLaneError::NonFiniteInput);
        }
        if self.ticks_per_px <= 0.0 {
            return Err(VelocityLaneError::InvalidGeometry("每像素刻度数必须大于零"));
        }
        let offset = (px - self.rect.x) * self.ticks_per_px;
        let raw = self.start_tick as f64 + offset;
        if !raw.is_finite() {
            return Err(VelocityLaneError::NonFiniteInput);
        }
        if raw <= 0.0 {
            Ok(0)
        } else {
            Ok(raw.round() as u64)
        }
    }

    pub fn velocity_to_y(self, velocity: u8) -> Result<f64, VelocityLaneError> {
        validate_velocity(velocity)?;
        let _ = LaneRect::new(self.rect.x, self.rect.y, self.rect.width, self.rect.height)?;
        let span = (max_velocity_value() - min_velocity_value()) as f64;
        let norm = (velocity - min_velocity_value()) as f64 / span;
        Ok(self.rect.bottom() - norm * self.rect.height)
    }

    pub fn y_to_velocity(self, py: f64) -> Result<u8, VelocityLaneError> {
        if !py.is_finite() {
            return Err(VelocityLaneError::NonFiniteInput);
        }
        let _ = LaneRect::new(self.rect.x, self.rect.y, self.rect.width, self.rect.height)?;
        let norm = ((self.rect.bottom() - py) / self.rect.height).clamp(0.0, 1.0);
        let span = (max_velocity_value() - min_velocity_value()) as f64;
        let raw = min_velocity_value() as f64 + norm * span;
        Ok(clamp_velocity(raw.round() as i32))
    }
}

pub fn validate_velocity(velocity: u8) -> Result<u8, VelocityLaneError> {
    if velocity < min_velocity_value() || velocity > max_velocity_value() {
        return Err(VelocityLaneError::InvalidVelocityRange);
    }
    Ok(velocity)
}

pub fn clamp_velocity(value: i32) -> u8 {
    let lo = min_velocity_value() as i32;
    let hi = max_velocity_value() as i32;
    value.clamp(lo, hi) as u8
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitTolerance {
    pub cap_radius_px: f64,
    pub stalk_half_width_px: f64,
    pub min_bar_height_px: f64,
}

impl Default for HitTolerance {
    fn default() -> Self {
        Self {
            cap_radius_px: 7.0,
            stalk_half_width_px: 4.5,
            min_bar_height_px: 4.0,
        }
    }
}

impl HitTolerance {
    pub fn validate(self) -> Result<Self, VelocityLaneError> {
        if !self.cap_radius_px.is_finite()
            || !self.stalk_half_width_px.is_finite()
            || !self.min_bar_height_px.is_finite()
        {
            return Err(VelocityLaneError::NonFiniteInput);
        }
        if self.cap_radius_px <= 0.0
            || self.stalk_half_width_px <= 0.0
            || self.min_bar_height_px < 0.0
        {
            return Err(VelocityLaneError::InvalidGeometry("命中容差参数必须合法"));
        }
        Ok(self)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OverlapPolicy {
    SelectedFirst,
    HigherVelocityFirst,
    LowerVelocityFirst,
    HigherIdFirst,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitTestConfig {
    pub tolerance: HitTolerance,
    pub ignore_muted: bool,
    pub filter_channel: Option<u8>,
    pub overlap_policy: OverlapPolicy,
}

impl Default for HitTestConfig {
    fn default() -> Self {
        Self {
            tolerance: HitTolerance::default(),
            ignore_muted: true,
            filter_channel: None,
            overlap_policy: OverlapPolicy::SelectedFirst,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HitZone {
    Cap,
    Stalk,
    Background,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HitResult {
    pub stem_id: u64,
    pub zone: HitZone,
    pub distance_px: f64,
    pub velocity: u8,
    pub tick: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VelocityStem {
    pub id: u64,
    pub tick: u64,
    pub velocity: u8,
    pub channel: u8,
    pub pitch: u8,
    pub selected: bool,
    pub muted: bool,
}

impl VelocityStem {
    pub fn new(
        id: u64,
        tick: u64,
        velocity: u8,
        channel: u8,
        pitch: u8,
    ) -> Result<Self, VelocityLaneError> {
        validate_velocity(velocity)?;
        if channel > 15 {
            return Err(VelocityLaneError::InvalidGeometry(
                "通道编号必须在 0 至 15 之间",
            ));
        }
        if pitch > 127 {
            return Err(VelocityLaneError::InvalidGeometry(
                "音高编号必须在 0 至 127 之间",
            ));
        }
        Ok(Self {
            id,
            tick,
            velocity,
            channel,
            pitch,
            selected: false,
            muted: false,
        })
    }
}

#[derive(Debug, Clone, Default)]
pub struct VelocityLaneIndex {
    stems: BTreeMap<u64, VelocityStem>,
}

impl VelocityLaneIndex {
    pub fn new() -> Self {
        Self {
            stems: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, stem: VelocityStem) -> Result<(), VelocityLaneError> {
        validate_velocity(stem.velocity)?;
        if self.stems.contains_key(&stem.id) {
            return Err(VelocityLaneError::DuplicateStemId(stem.id));
        }
        self.stems.insert(stem.id, stem);
        Ok(())
    }

    pub fn remove(&mut self, id: u64) -> Option<VelocityStem> {
        self.stems.remove(&id)
    }

    pub fn get(&self, id: u64) -> Option<&VelocityStem> {
        self.stems.get(&id)
    }

    pub fn len(&self) -> usize {
        self.stems.len()
    }

    pub fn is_empty(&self) -> bool {
        self.stems.is_empty()
    }

    pub fn clear(&mut self) {
        self.stems.clear();
    }

    pub fn set_selected(&mut self, id: u64, selected: bool) -> Result<(), VelocityLaneError> {
        let stem = self
            .stems
            .get_mut(&id)
            .ok_or(VelocityLaneError::StemNotFound(id))?;
        stem.selected = selected;
        Ok(())
    }

    pub fn set_muted(&mut self, id: u64, muted: bool) -> Result<(), VelocityLaneError> {
        let stem = self
            .stems
            .get_mut(&id)
            .ok_or(VelocityLaneError::StemNotFound(id))?;
        stem.muted = muted;
        Ok(())
    }

    pub fn selected_ids(&self) -> BTreeSet<u64> {
        let mut ids = BTreeSet::new();
        for (id, stem) in &self.stems {
            if stem.selected {
                ids.insert(*id);
            }
        }
        ids
    }

    pub fn hit_test(
        &self,
        viewport: Viewport,
        config: HitTestConfig,
        px: f64,
        py: f64,
    ) -> Result<Option<HitResult>, VelocityLaneError> {
        if !px.is_finite() || !py.is_finite() {
            return Err(VelocityLaneError::NonFiniteInput);
        }
        let tol = config.tolerance.validate()?;
        if !viewport.rect.contains_point(px, py) {
            return Ok(None);
        }
        let mut best: Option<(HitResult, bool)> = None;
        for stem in self.stems.values() {
            if config.ignore_muted && stem.muted {
                continue;
            }
            if let Some(ch) = config.filter_channel
                && stem.channel != ch
            {
                continue;
            }
            let cx = viewport.tick_to_x(stem.tick)?;
            let margin = tol.cap_radius_px.max(tol.stalk_half_width_px);
            if cx < viewport.rect.x - margin || cx > viewport.rect.right() + margin {
                continue;
            }
            let raw_top = viewport.velocity_to_y(stem.velocity)?;
            let bottom = viewport.rect.bottom();
            let top = raw_top
                .min(bottom - tol.min_bar_height_px)
                .max(viewport.rect.y);

            let dx = (px - cx).abs();
            let dy_cap = py - top;
            let cap_dist = (dx * dx + dy_cap * dy_cap).sqrt();

            let candidate = if cap_dist <= tol.cap_radius_px {
                Some(HitResult {
                    stem_id: stem.id,
                    zone: HitZone::Cap,
                    distance_px: cap_dist,
                    velocity: stem.velocity,
                    tick: stem.tick,
                })
            } else if dx <= tol.stalk_half_width_px && py >= top && py <= bottom {
                Some(HitResult {
                    stem_id: stem.id,
                    zone: HitZone::Stalk,
                    distance_px: dx,
                    velocity: stem.velocity,
                    tick: stem.tick,
                })
            } else {
                None
            };

            if let Some(cand) = candidate {
                best = match best {
                    None => Some((cand, stem.selected)),
                    Some((cur, cur_sel)) => {
                        if prefers_candidate(
                            cand,
                            stem.selected,
                            cur,
                            cur_sel,
                            config.overlap_policy,
                        ) {
                            Some((cand, stem.selected))
                        } else {
                            Some((cur, cur_sel))
                        }
                    }
                };
            }
        }
        Ok(best.map(|(res, _)| res))
    }

    pub fn marquee_select(
        &self,
        viewport: Viewport,
        x0: f64,
        y0: f64,
        x1: f64,
        y1: f64,
        ignore_muted: bool,
    ) -> Result<BTreeSet<u64>, VelocityLaneError> {
        if !x0.is_finite() || !y0.is_finite() || !x1.is_finite() || !y1.is_finite() {
            return Err(VelocityLaneError::NonFiniteInput);
        }
        let min_x = x0.min(x1);
        let max_x = x0.max(x1);
        let min_y = y0.min(y1);
        let max_y = y0.max(y1);
        let mut hits = BTreeSet::new();
        for stem in self.stems.values() {
            if ignore_muted && stem.muted {
                continue;
            }
            let cx = viewport.tick_to_x(stem.tick)?;
            let top = viewport.velocity_to_y(stem.velocity)?;
            let bottom = viewport.rect.bottom();
            let in_x = cx >= min_x && cx <= max_x;
            let overlaps_y = max_y >= top && min_y <= bottom;
            if in_x && overlaps_y {
                hits.insert(stem.id);
            }
        }
        Ok(hits)
    }
}

fn zone_rank(zone: HitZone) -> u8 {
    match zone {
        HitZone::Cap => 0,
        HitZone::Stalk => 1,
        HitZone::Background => 2,
    }
}

fn prefers_candidate(
    cand: HitResult,
    cand_selected: bool,
    cur: HitResult,
    cur_selected: bool,
    policy: OverlapPolicy,
) -> bool {
    let cz = zone_rank(cand.zone);
    let kz = zone_rank(cur.zone);
    if cz != kz {
        return cz < kz;
    }
    if (cand.distance_px - cur.distance_px).abs() > tie_epsilon() {
        return cand.distance_px < cur.distance_px;
    }
    match policy {
        OverlapPolicy::SelectedFirst => {
            if cand_selected != cur_selected {
                cand_selected
            } else {
                cand.stem_id > cur.stem_id
            }
        }
        OverlapPolicy::HigherVelocityFirst => {
            if cand.velocity != cur.velocity {
                cand.velocity > cur.velocity
            } else {
                cand.stem_id > cur.stem_id
            }
        }
        OverlapPolicy::LowerVelocityFirst => {
            if cand.velocity != cur.velocity {
                cand.velocity < cur.velocity
            } else {
                cand.stem_id > cur.stem_id
            }
        }
        OverlapPolicy::HigherIdFirst => cand.stem_id > cur.stem_id,
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum RampCurve {
    Linear,
    Exponential { tension: f64 },
    SCurve { sharpness: f64 },
    Stepped { levels: u8 },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RampBlendMode {
    Replace,
    Scale,
    RelativeOffset,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RampSpec {
    pub start_tick: u64,
    pub end_tick: u64,
    pub start_velocity: u8,
    pub end_velocity: u8,
    pub curve: RampCurve,
    pub blend_mode: RampBlendMode,
    pub only_selected: bool,
    pub ignore_muted: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RampSample {
    pub stem_id: u64,
    pub tick: u64,
    pub normalized_t: f64,
    pub target_velocity: u8,
    pub delta: i16,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RampPlan {
    pub affected: BTreeMap<u64, u8>,
    pub samples: Vec<RampSample>,
    pub min_velocity: u8,
    pub max_velocity: u8,
}

pub fn evaluate_curve(curve: RampCurve, t: f64) -> Result<f64, VelocityLaneError> {
    if !t.is_finite() {
        return Err(VelocityLaneError::NonFiniteInput);
    }
    let u = t.clamp(0.0, 1.0);
    match curve {
        RampCurve::Linear => Ok(u),
        RampCurve::Exponential { tension } => {
            if !tension.is_finite() || !(-1.0..=1.0).contains(&tension) {
                return Err(VelocityLaneError::InvalidCurveParameter);
            }
            if tension.abs() <= tie_epsilon() {
                return Ok(u);
            }
            let power = 2.0_f64.powf(tension * 3.0);
            Ok(u.powf(power).clamp(0.0, 1.0))
        }
        RampCurve::SCurve { sharpness } => {
            if !sharpness.is_finite() || sharpness <= 0.0 || sharpness > 12.0 {
                return Err(VelocityLaneError::InvalidCurveParameter);
            }
            let k = sharpness;
            let num = u.powf(k);
            let den = num + (1.0 - u).powf(k);
            if den <= 0.0 || !den.is_finite() {
                return Err(VelocityLaneError::InvalidCurveParameter);
            }
            Ok((num / den).clamp(0.0, 1.0))
        }
        RampCurve::Stepped { levels } => {
            if levels < 2 {
                return Err(VelocityLaneError::InvalidCurveParameter);
            }
            let steps = (levels - 1) as f64;
            let idx = (u * steps).floor().clamp(0.0, steps);
            Ok(idx / steps)
        }
    }
}

pub fn plan_ramp(index: &VelocityLaneIndex, spec: RampSpec) -> Result<RampPlan, VelocityLaneError> {
    if spec.end_tick < spec.start_tick {
        return Err(VelocityLaneError::InvalidTickRange);
    }
    validate_velocity(spec.start_velocity)?;
    validate_velocity(spec.end_velocity)?;
    let _ = evaluate_curve(spec.curve, 0.0)?;

    let mut targets: Vec<&VelocityStem> = Vec::new();
    for stem in index.stems.values() {
        if stem.tick < spec.start_tick || stem.tick > spec.end_tick {
            continue;
        }
        if spec.only_selected && !stem.selected {
            continue;
        }
        if spec.ignore_muted && stem.muted {
            continue;
        }
        targets.push(stem);
    }

    if targets.is_empty() {
        return Err(VelocityLaneError::EmptySelection);
    }

    targets.sort_by_key(|s| (s.tick, s.id));
    let span = (spec.end_tick - spec.start_tick) as f64;
    let v_start = spec.start_velocity as f64;
    let v_end = spec.end_velocity as f64;

    let mut affected = BTreeMap::new();
    let mut samples = Vec::with_capacity(targets.len());
    let mut min_v = max_velocity_value();
    let mut max_v = min_velocity_value();

    for stem in targets {
        let t = if span <= 0.0 {
            1.0
        } else {
            (stem.tick - spec.start_tick) as f64 / span
        };
        let eased = evaluate_curve(spec.curve, t)?;
        let ramp_val = v_start + (v_end - v_start) * eased;
        let next = match spec.blend_mode {
            RampBlendMode::Replace => clamp_velocity(ramp_val.round() as i32),
            RampBlendMode::Scale => {
                let factor = ramp_val / max_velocity_value() as f64;
                clamp_velocity((stem.velocity as f64 * factor).round() as i32)
            }
            RampBlendMode::RelativeOffset => {
                let offset = ramp_val - v_start;
                clamp_velocity((stem.velocity as f64 + offset).round() as i32)
            }
        };
        if next < min_v {
            min_v = next;
        }
        if next > max_v {
            max_v = next;
        }
        affected.insert(stem.id, next);
        samples.push(RampSample {
            stem_id: stem.id,
            tick: stem.tick,
            normalized_t: t,
            target_velocity: next,
            delta: next as i16 - stem.velocity as i16,
        });
    }

    Ok(RampPlan {
        affected,
        samples,
        min_velocity: min_v,
        max_velocity: max_v,
    })
}

pub fn apply_ramp(
    index: &mut VelocityLaneIndex,
    spec: RampSpec,
) -> Result<RampPlan, VelocityLaneError> {
    let plan = plan_ramp(index, spec)?;
    for (id, next_vel) in &plan.affected {
        let stem = index
            .stems
            .get_mut(id)
            .ok_or(VelocityLaneError::StemNotFound(*id))?;
        stem.velocity = *next_vel;
    }
    Ok(plan)
}

pub fn capture_snapshot(index: &VelocityLaneIndex) -> BTreeMap<u64, u8> {
    let mut snap = BTreeMap::new();
    for (id, stem) in &index.stems {
        snap.insert(*id, stem.velocity);
    }
    snap
}

pub fn restore_snapshot(
    index: &mut VelocityLaneIndex,
    snapshot: &BTreeMap<u64, u8>,
) -> Result<usize, VelocityLaneError> {
    for vel in snapshot.values() {
        validate_velocity(*vel)?;
    }
    let mut restored = 0usize;
    for (id, vel) in snapshot {
        if let Some(stem) = index.stems.get_mut(id) {
            stem.velocity = *vel;
            restored += 1;
        }
    }
    Ok(restored)
}

pub fn spec_summary_rules() -> BTreeMap<&'static str, &'static str> {
    let mut rules = BTreeMap::new();
    rules.insert("cap_priority", "柱帽圆形命中区始终优先于柱体矩形命中区");
    rules.insert(
        "overlap_tie_break",
        "距离相等时按重叠裁决策略与高标识优先确定结果",
    );
    rules.insert("velocity_bounds", "力度值严格约束在 1 至 127 闭区间");
    rules.insert(
        "ramp_atomicity",
        "斜坡应用前完成全部校验与规划，失败不修改任何音符",
    );
    rules
}

#[cfg(test)]
mod tests;
