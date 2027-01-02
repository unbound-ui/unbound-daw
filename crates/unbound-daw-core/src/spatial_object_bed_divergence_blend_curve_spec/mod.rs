use core::f64::consts::FRAC_PI_2;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MAX_ATMOS_TOTAL_CHANNELS: usize = 128;
const MAX_SPEAKER_CHANNELS: usize = 16;
const DENORMAL_THRESHOLD: f64 = 1e-20;
const ENERGY_EPSILON: f64 = 1e-9;
const DEFAULT_LUT_SAMPLES: usize = 65;
const MIN_LUT_SAMPLES: usize = 2;
const MAX_LUT_SAMPLES: usize = 4097;
const MAX_EXPONENT: f64 = 8.0;
const BINAURAL_FOCUS_DAMPING: f64 = 0.65;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum UnifiedBedLayout {
    Stereo20,
    Surround51,
    Atmos712,
    Atmos714,
    Atmos914,
    Atmos916,
}

impl UnifiedBedLayout {
    pub fn channel_count(self) -> usize {
        match self {
            Self::Stereo20 => 2,
            Self::Surround51 => 6,
            Self::Atmos712 => 10,
            Self::Atmos714 => 12,
            Self::Atmos914 => 14,
            Self::Atmos916 => 16,
        }
    }

    pub fn max_object_count(self) -> usize {
        MAX_ATMOS_TOTAL_CHANNELS.saturating_sub(self.channel_count())
    }

    pub fn has_height_bed(self) -> bool {
        matches!(
            self,
            Self::Atmos712 | Self::Atmos714 | Self::Atmos914 | Self::Atmos916
        )
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Stereo20 => "立体声 2.0",
            Self::Surround51 => "环绕声 5.1",
            Self::Atmos712 => "全景声 7.1.2",
            Self::Atmos714 => "全景声 7.1.4",
            Self::Atmos914 => "全景声 9.1.4",
            Self::Atmos916 => "全景声 9.1.6",
        }
    }

    pub fn code_id(self) -> u8 {
        match self {
            Self::Stereo20 => 0,
            Self::Surround51 => 1,
            Self::Atmos712 => 2,
            Self::Atmos714 => 3,
            Self::Atmos914 => 4,
            Self::Atmos916 => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DivergenceBlendCurveKind {
    Linear,
    EqualPower,
    SmoothStep,
    SCurveEqualPower,
    ExponentialFocus,
    CenterWeighted,
}

impl DivergenceBlendCurveKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Linear => "线性混合",
            Self::EqualPower => "等功率正余弦",
            Self::SmoothStep => "平滑阶跃幅度",
            Self::SCurveEqualPower => "S 曲线等功率",
            Self::ExponentialFocus => "指数聚焦等功率",
            Self::CenterWeighted => "中心加权扩散",
        }
    }

    pub fn code_id(self) -> u8 {
        match self {
            Self::Linear => 0,
            Self::EqualPower => 1,
            Self::SmoothStep => 2,
            Self::SCurveEqualPower => 3,
            Self::ExponentialFocus => 4,
            Self::CenterWeighted => 5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DivergenceMode {
    Disabled,
    PanOnly,
    FullSpatial,
    BedLock,
}

impl DivergenceMode {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Disabled => "关闭散射（纯对象）",
            Self::PanOnly => "仅水平声像散射",
            Self::FullSpatial => "全三维空间散射",
            Self::BedLock => "锁定声床（纯声床）",
        }
    }

    pub fn code_id(self) -> u8 {
        match self {
            Self::Disabled => 0,
            Self::PanOnly => 1,
            Self::FullSpatial => 2,
            Self::BedLock => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BinauralDivergencePolicy {
    FollowBlend,
    PreserveObjectFocus,
    BypassCrossfeedLock,
}

impl BinauralDivergencePolicy {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::FollowBlend => "跟随混合曲线",
            Self::PreserveObjectFocus => "双耳监听优先保持对象聚焦",
            Self::BypassCrossfeedLock => "双耳监听互锁旁路交叉馈电",
        }
    }

    pub fn code_id(self) -> u8 {
        match self {
            Self::FollowBlend => 0,
            Self::PreserveObjectFocus => 1,
            Self::BypassCrossfeedLock => 2,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum DivergenceSpecError {
    NonFiniteInput {
        field: &'static str,
    },
    OutOfRangeDivergence {
        value: f64,
    },
    InvalidExponent {
        exponent: f64,
    },
    InvalidBlendBias {
        bias: f64,
    },
    InvalidHeightCoupling {
        value: f64,
    },
    InvalidGainBoundary {
        min_object: f64,
        max_bed: f64,
    },
    InvalidCoordinate {
        field: &'static str,
        value: f64,
    },
    ChannelBudgetExceeded {
        requested: usize,
        max_allowed: usize,
    },
    InvalidChannelIndex {
        index: usize,
        max_channels: usize,
    },
    EmptySpeakerWeightTable,
    ZeroTotalWeight,
    InvalidLutSize {
        size: usize,
    },
    InvalidStepCount {
        steps: usize,
    },
    DuplicateRouteId {
        route_id: u32,
    },
    RouteNotFound {
        route_id: u32,
    },
}

impl DivergenceSpecError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteInput { .. } => "输入参数包含非法数值（NaN 或无穷大）",
            Self::OutOfRangeDivergence { .. } => "散射度参数超出合法范围 [0.0, 1.0]",
            Self::InvalidExponent { .. } => "曲线指数超出合法范围 (0.0, 8.0]",
            Self::InvalidBlendBias { .. } => "中心偏置参数超出合法范围 [0.0, 1.0]",
            Self::InvalidHeightCoupling { .. } => "高度耦合系数超出合法范围 [0.0, 1.0]",
            Self::InvalidGainBoundary { .. } => "对象最小增益下限或声床最大增益上限非法",
            Self::InvalidCoordinate { .. } => "空间坐标超出归一化范围",
            Self::ChannelBudgetExceeded { .. } => "动态对象数量超出当前声床布局可用通道上限",
            Self::InvalidChannelIndex { .. } => "目标声床声道索引超出当前布局声道数",
            Self::EmptySpeakerWeightTable => "扬声器声床权重表为空",
            Self::ZeroTotalWeight => "扬声器声床权重总和为零或非法",
            Self::InvalidLutSize { .. } => "混合曲线查找表采样点数超出合法范围 [2, 4097]",
            Self::InvalidStepCount { .. } => "单调性校验步数必须大于等于 2",
            Self::DuplicateRouteId { .. } => "对象散射路由编号已存在",
            Self::RouteNotFound { .. } => "未找到指定的对象散射路由编号",
        }
    }
}

impl fmt::Display for DivergenceSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DivergenceCurveParams {
    pub kind: DivergenceBlendCurveKind,
    pub mode: DivergenceMode,
    pub exponent: f64,
    pub center_bias: f64,
    pub height_coupling: f64,
    pub min_object_floor_gain: f64,
    pub max_bed_ceiling_gain: f64,
    pub binaural_policy: BinauralDivergencePolicy,
}

impl Default for DivergenceCurveParams {
    fn default() -> Self {
        Self {
            kind: DivergenceBlendCurveKind::EqualPower,
            mode: DivergenceMode::FullSpatial,
            exponent: 1.0,
            center_bias: 0.5,
            height_coupling: 1.0,
            min_object_floor_gain: 0.0,
            max_bed_ceiling_gain: 1.0,
            binaural_policy: BinauralDivergencePolicy::BypassCrossfeedLock,
        }
    }
}

impl DivergenceCurveParams {
    pub fn validate(&self) -> Result<(), DivergenceSpecError> {
        if !self.exponent.is_finite() {
            return Err(DivergenceSpecError::NonFiniteInput { field: "exponent" });
        }
        if self.exponent <= 0.0 || self.exponent > MAX_EXPONENT {
            return Err(DivergenceSpecError::InvalidExponent {
                exponent: self.exponent,
            });
        }
        if !self.center_bias.is_finite() {
            return Err(DivergenceSpecError::NonFiniteInput {
                field: "center_bias",
            });
        }
        if self.center_bias < 0.0 || self.center_bias > 1.0 {
            return Err(DivergenceSpecError::InvalidBlendBias {
                bias: self.center_bias,
            });
        }
        if !self.height_coupling.is_finite() {
            return Err(DivergenceSpecError::NonFiniteInput {
                field: "height_coupling",
            });
        }
        if self.height_coupling < 0.0 || self.height_coupling > 1.0 {
            return Err(DivergenceSpecError::InvalidHeightCoupling {
                value: self.height_coupling,
            });
        }
        if !self.min_object_floor_gain.is_finite() || !self.max_bed_ceiling_gain.is_finite() {
            return Err(DivergenceSpecError::NonFiniteInput {
                field: "gain_boundary",
            });
        }
        if self.min_object_floor_gain < 0.0
            || self.min_object_floor_gain > 0.5
            || self.max_bed_ceiling_gain < 0.5
            || self.max_bed_ceiling_gain > 1.0
        {
            return Err(DivergenceSpecError::InvalidGainBoundary {
                min_object: self.min_object_floor_gain,
                max_bed: self.max_bed_ceiling_gain,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DivergenceBlendGains {
    pub effective_divergence: f64,
    pub object_gain: f64,
    pub bed_gain: f64,
    pub height_bed_gain: f64,
    pub energy_sum: f64,
    pub amplitude_sum: f64,
}

impl DivergenceBlendGains {
    pub fn is_energy_conserved(&self, tolerance: f64) -> bool {
        if !tolerance.is_finite() || tolerance < 0.0 {
            return false;
        }
        (self.energy_sum - 1.0).abs() <= tolerance
    }

    pub fn energy_error_db(&self) -> f64 {
        let clamped = self.energy_sum.max(ENERGY_EPSILON);
        sanitize_f64(10.0 * clamped.log10())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialObjectPosition {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl SpatialObjectPosition {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, DivergenceSpecError> {
        let pos = Self {
            x: sanitize_f64(x),
            y: sanitize_f64(y),
            z: sanitize_f64(z),
        };
        pos.validate()?;
        Ok(pos)
    }

    pub fn validate(&self) -> Result<(), DivergenceSpecError> {
        if !self.x.is_finite() {
            return Err(DivergenceSpecError::NonFiniteInput { field: "x" });
        }
        if !self.y.is_finite() {
            return Err(DivergenceSpecError::NonFiniteInput { field: "y" });
        }
        if !self.z.is_finite() {
            return Err(DivergenceSpecError::NonFiniteInput { field: "z" });
        }
        if self.x < -1.0 || self.x > 1.0 {
            return Err(DivergenceSpecError::InvalidCoordinate {
                field: "x",
                value: self.x,
            });
        }
        if self.y < -1.0 || self.y > 1.0 {
            return Err(DivergenceSpecError::InvalidCoordinate {
                field: "y",
                value: self.y,
            });
        }
        if self.z < 0.0 || self.z > 1.0 {
            return Err(DivergenceSpecError::InvalidCoordinate {
                field: "z",
                value: self.z,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObjectBedDivergenceRoute {
    pub route_id: u32,
    pub label_zh: String,
    pub divergence: f64,
    pub position: SpatialObjectPosition,
    pub params: DivergenceCurveParams,
    pub muted: bool,
    pub solo: bool,
    pub target_bed_channels: BTreeSet<usize>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DivergenceLut {
    params: DivergenceCurveParams,
    samples: Vec<DivergenceBlendGains>,
}

impl DivergenceLut {
    pub fn build(
        params: DivergenceCurveParams,
        sample_count: usize,
    ) -> Result<Self, DivergenceSpecError> {
        params.validate()?;
        if !(MIN_LUT_SAMPLES..=MAX_LUT_SAMPLES).contains(&sample_count) {
            return Err(DivergenceSpecError::InvalidLutSize { size: sample_count });
        }
        let denom = (sample_count - 1) as f64;
        let mut samples = Vec::with_capacity(sample_count);
        for idx in 0..sample_count {
            let d = (idx as f64) / denom;
            samples.push(evaluate_blend_curve(d, &params)?);
        }
        Ok(Self { params, samples })
    }

    pub fn params(&self) -> DivergenceCurveParams {
        self.params
    }

    pub fn len(&self) -> usize {
        self.samples.len()
    }

    pub fn is_empty(&self) -> bool {
        self.samples.is_empty()
    }

    pub fn lookup_interpolated(
        &self,
        divergence: f64,
    ) -> Result<DivergenceBlendGains, DivergenceSpecError> {
        if !divergence.is_finite() {
            return Err(DivergenceSpecError::NonFiniteInput {
                field: "divergence",
            });
        }
        if !(0.0..=1.0).contains(&divergence) {
            return Err(DivergenceSpecError::OutOfRangeDivergence { value: divergence });
        }
        let last_idx = self.samples.len().saturating_sub(1);
        let scaled = divergence * (last_idx as f64);
        let lo = scaled.floor() as usize;
        let hi = (lo + 1).min(last_idx);
        let frac = scaled - (lo as f64);
        let a = self.samples[lo];
        let b = self.samples[hi];
        let eff = sanitize_f64(lerp(a.effective_divergence, b.effective_divergence, frac));
        let obj = sanitize_f64(lerp(a.object_gain, b.object_gain, frac));
        let bed = sanitize_f64(lerp(a.bed_gain, b.bed_gain, frac));
        let height = sanitize_f64(lerp(a.height_bed_gain, b.height_bed_gain, frac));
        let energy_sum = compute_energy_sum(obj, bed);
        let amplitude_sum = sanitize_f64(obj + bed);
        Ok(DivergenceBlendGains {
            effective_divergence: eff,
            object_gain: obj,
            bed_gain: bed,
            height_bed_gain: height,
            energy_sum,
            amplitude_sum,
        })
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = fnv1a_byte(hash, self.params.kind.code_id());
        hash = fnv1a_byte(hash, self.params.mode.code_id());
        hash = fnv1a_byte(hash, self.params.binaural_policy.code_id());
        hash = fnv1a_f64(hash, self.params.exponent);
        hash = fnv1a_f64(hash, self.params.center_bias);
        hash = fnv1a_f64(hash, self.params.height_coupling);
        hash = fnv1a_u64(hash, self.samples.len() as u64);
        for item in &self.samples {
            hash = fnv1a_f64(hash, item.effective_divergence);
            hash = fnv1a_f64(hash, item.object_gain);
            hash = fnv1a_f64(hash, item.bed_gain);
            hash = fnv1a_f64(hash, item.height_bed_gain);
        }
        hash
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObjectBedDivergenceMatrix {
    layout: UnifiedBedLayout,
    binaural_monitor_enabled: bool,
    crossfeed_auto_bypassed: bool,
    routes: BTreeMap<u32, ObjectBedDivergenceRoute>,
}

impl ObjectBedDivergenceMatrix {
    pub fn new(layout: UnifiedBedLayout) -> Self {
        Self {
            layout,
            binaural_monitor_enabled: false,
            crossfeed_auto_bypassed: false,
            routes: BTreeMap::new(),
        }
    }

    pub fn layout(&self) -> UnifiedBedLayout {
        self.layout
    }

    pub fn binaural_monitor_enabled(&self) -> bool {
        self.binaural_monitor_enabled
    }

    pub fn crossfeed_auto_bypassed(&self) -> bool {
        self.crossfeed_auto_bypassed
    }

    pub fn set_binaural_monitor(&mut self, enabled: bool) {
        self.binaural_monitor_enabled = enabled;
        self.crossfeed_auto_bypassed = enabled;
    }

    pub fn route_count(&self) -> usize {
        self.routes.len()
    }

    pub fn insert_route(
        &mut self,
        route: ObjectBedDivergenceRoute,
    ) -> Result<(), DivergenceSpecError> {
        if self.routes.contains_key(&route.route_id) {
            return Err(DivergenceSpecError::DuplicateRouteId {
                route_id: route.route_id,
            });
        }
        self.validate_route(&route)?;
        let next_count = self.routes.len().saturating_add(1);
        let max_allowed = self.layout.max_object_count();
        if next_count > max_allowed {
            return Err(DivergenceSpecError::ChannelBudgetExceeded {
                requested: next_count,
                max_allowed,
            });
        }
        self.routes.insert(route.route_id, route);
        Ok(())
    }

    pub fn update_route(
        &mut self,
        route: ObjectBedDivergenceRoute,
    ) -> Result<(), DivergenceSpecError> {
        if !self.routes.contains_key(&route.route_id) {
            return Err(DivergenceSpecError::RouteNotFound {
                route_id: route.route_id,
            });
        }
        self.validate_route(&route)?;
        self.routes.insert(route.route_id, route);
        Ok(())
    }

    pub fn remove_route(
        &mut self,
        route_id: u32,
    ) -> Result<ObjectBedDivergenceRoute, DivergenceSpecError> {
        self.routes
            .remove(&route_id)
            .ok_or(DivergenceSpecError::RouteNotFound { route_id })
    }

    pub fn evaluate_route(
        &self,
        route_id: u32,
    ) -> Result<DivergenceBlendGains, DivergenceSpecError> {
        let route = self
            .routes
            .get(&route_id)
            .ok_or(DivergenceSpecError::RouteNotFound { route_id })?;
        if route.muted {
            return Ok(DivergenceBlendGains {
                effective_divergence: 0.0,
                object_gain: 0.0,
                bed_gain: 0.0,
                height_bed_gain: 0.0,
                energy_sum: 0.0,
                amplitude_sum: 0.0,
            });
        }
        evaluate_curve_with_binaural(
            route.divergence,
            &route.params,
            self.binaural_monitor_enabled,
        )
    }

    pub fn evaluate_all(&self) -> Result<BTreeMap<u32, DivergenceBlendGains>, DivergenceSpecError> {
        let has_solo = self.routes.values().any(|r| r.solo);
        let mut results = BTreeMap::new();
        for (&route_id, route) in &self.routes {
            let silenced = route.muted || (has_solo && !route.solo);
            if silenced {
                results.insert(
                    route_id,
                    DivergenceBlendGains {
                        effective_divergence: 0.0,
                        object_gain: 0.0,
                        bed_gain: 0.0,
                        height_bed_gain: 0.0,
                        energy_sum: 0.0,
                        amplitude_sum: 0.0,
                    },
                );
            } else {
                let gains = evaluate_curve_with_binaural(
                    route.divergence,
                    &route.params,
                    self.binaural_monitor_enabled,
                )?;
                results.insert(route_id, gains);
            }
        }
        Ok(results)
    }

    pub fn active_route_ids(&self) -> BTreeSet<u32> {
        let has_solo = self.routes.values().any(|r| r.solo);
        let mut active = BTreeSet::new();
        for (&route_id, route) in &self.routes {
            if !route.muted && (!has_solo || route.solo) {
                active.insert(route_id);
            }
        }
        active
    }

    pub fn normalize_bed_weights(
        &self,
        weights: &BTreeMap<usize, f64>,
    ) -> Result<BTreeMap<usize, f64>, DivergenceSpecError> {
        if weights.is_empty() {
            return Err(DivergenceSpecError::EmptySpeakerWeightTable);
        }
        let max_channels = self.layout.channel_count();
        let mut total_energy = 0.0;
        for (&channel_idx, &w) in weights {
            if channel_idx >= max_channels {
                return Err(DivergenceSpecError::InvalidChannelIndex {
                    index: channel_idx,
                    max_channels,
                });
            }
            if !w.is_finite() || w < 0.0 {
                return Err(DivergenceSpecError::NonFiniteInput { field: "weight" });
            }
            total_energy += w * w;
        }
        if total_energy <= ENERGY_EPSILON {
            return Err(DivergenceSpecError::ZeroTotalWeight);
        }
        let inv_norm = 1.0 / total_energy.sqrt();
        let mut normalized = BTreeMap::new();
        for (&channel_idx, &w) in weights {
            normalized.insert(channel_idx, sanitize_f64(w * inv_norm));
        }
        Ok(normalized)
    }

    pub fn fingerprint_fnv1a64(&self) -> Result<u64, DivergenceSpecError> {
        let evaluated = self.evaluate_all()?;
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = fnv1a_byte(hash, self.layout.code_id());
        hash = fnv1a_byte(hash, u8::from(self.binaural_monitor_enabled));
        hash = fnv1a_byte(hash, u8::from(self.crossfeed_auto_bypassed));
        hash = fnv1a_u64(hash, self.routes.len() as u64);
        for (&route_id, gains) in &evaluated {
            hash = fnv1a_u64(hash, u64::from(route_id));
            hash = fnv1a_f64(hash, gains.effective_divergence);
            hash = fnv1a_f64(hash, gains.object_gain);
            hash = fnv1a_f64(hash, gains.bed_gain);
            hash = fnv1a_f64(hash, gains.height_bed_gain);
        }
        Ok(hash)
    }

    fn validate_route(&self, route: &ObjectBedDivergenceRoute) -> Result<(), DivergenceSpecError> {
        if !route.divergence.is_finite() {
            return Err(DivergenceSpecError::NonFiniteInput {
                field: "divergence",
            });
        }
        if !(0.0..=1.0).contains(&route.divergence) {
            return Err(DivergenceSpecError::OutOfRangeDivergence {
                value: route.divergence,
            });
        }
        route.position.validate()?;
        route.params.validate()?;
        let max_channels = self.layout.channel_count();
        for &channel_idx in &route.target_bed_channels {
            if channel_idx >= max_channels {
                return Err(DivergenceSpecError::InvalidChannelIndex {
                    index: channel_idx,
                    max_channels,
                });
            }
        }
        Ok(())
    }
}

pub fn max_atmos_total_channels() -> usize {
    MAX_ATMOS_TOTAL_CHANNELS
}

pub fn max_speaker_channels() -> usize {
    MAX_SPEAKER_CHANNELS
}

pub fn default_lut_samples() -> usize {
    DEFAULT_LUT_SAMPLES
}

pub fn sanitize_f64(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        value
    }
}

pub fn compute_energy_sum(object_gain: f64, bed_gain: f64) -> f64 {
    sanitize_f64(object_gain * object_gain + bed_gain * bed_gain)
}

pub fn default_params_for_layout(layout: UnifiedBedLayout) -> DivergenceCurveParams {
    let height_coupling = if layout.has_height_bed() { 1.0 } else { 0.0 };
    let mode = if layout.has_height_bed() {
        DivergenceMode::FullSpatial
    } else {
        DivergenceMode::PanOnly
    };
    DivergenceCurveParams {
        kind: DivergenceBlendCurveKind::EqualPower,
        mode,
        exponent: 1.0,
        center_bias: 0.5,
        height_coupling,
        min_object_floor_gain: 0.0,
        max_bed_ceiling_gain: 1.0,
        binaural_policy: BinauralDivergencePolicy::BypassCrossfeedLock,
    }
}

pub fn evaluate_blend_curve(
    divergence: f64,
    params: &DivergenceCurveParams,
) -> Result<DivergenceBlendGains, DivergenceSpecError> {
    if !divergence.is_finite() {
        return Err(DivergenceSpecError::NonFiniteInput {
            field: "divergence",
        });
    }
    if !(0.0..=1.0).contains(&divergence) {
        return Err(DivergenceSpecError::OutOfRangeDivergence { value: divergence });
    }
    params.validate()?;

    let d = sanitize_f64(divergence);
    let effective = match params.mode {
        DivergenceMode::Disabled => 0.0,
        DivergenceMode::BedLock => 1.0,
        DivergenceMode::PanOnly | DivergenceMode::FullSpatial => d,
    };

    let (raw_obj, raw_bed) = match params.kind {
        DivergenceBlendCurveKind::Linear => (1.0 - effective, effective),
        DivergenceBlendCurveKind::EqualPower => {
            let theta = FRAC_PI_2 * effective;
            (theta.cos(), theta.sin())
        }
        DivergenceBlendCurveKind::SmoothStep => {
            let s = smoothstep(effective);
            (1.0 - s, s)
        }
        DivergenceBlendCurveKind::SCurveEqualPower => {
            let s = smoothstep(effective);
            let theta = FRAC_PI_2 * s;
            (theta.cos(), theta.sin())
        }
        DivergenceBlendCurveKind::ExponentialFocus => {
            let shaped = effective.powf(params.exponent);
            let theta = FRAC_PI_2 * shaped;
            (theta.cos(), theta.sin())
        }
        DivergenceBlendCurveKind::CenterWeighted => {
            let bias_exp = 0.5 + params.center_bias * 1.5;
            let shaped = effective.powf(bias_exp);
            let theta = FRAC_PI_2 * shaped;
            (theta.cos(), theta.sin())
        }
    };

    let clamped_obj = sanitize_f64(raw_obj.max(params.min_object_floor_gain).min(1.0));
    let clamped_bed = sanitize_f64(raw_bed.min(params.max_bed_ceiling_gain).max(0.0));

    let height_bed_gain = match params.mode {
        DivergenceMode::FullSpatial | DivergenceMode::BedLock => {
            sanitize_f64(clamped_bed * params.height_coupling)
        }
        DivergenceMode::Disabled | DivergenceMode::PanOnly => 0.0,
    };

    let energy_sum = compute_energy_sum(clamped_obj, clamped_bed);
    let amplitude_sum = sanitize_f64(clamped_obj + clamped_bed);

    Ok(DivergenceBlendGains {
        effective_divergence: effective,
        object_gain: clamped_obj,
        bed_gain: clamped_bed,
        height_bed_gain,
        energy_sum,
        amplitude_sum,
    })
}

pub fn evaluate_curve_with_binaural(
    divergence: f64,
    params: &DivergenceCurveParams,
    binaural_active: bool,
) -> Result<DivergenceBlendGains, DivergenceSpecError> {
    if !divergence.is_finite() {
        return Err(DivergenceSpecError::NonFiniteInput {
            field: "divergence",
        });
    }
    if !(0.0..=1.0).contains(&divergence) {
        return Err(DivergenceSpecError::OutOfRangeDivergence { value: divergence });
    }
    params.validate()?;

    let adjusted_divergence = if binaural_active
        && params.binaural_policy == BinauralDivergencePolicy::PreserveObjectFocus
    {
        sanitize_f64(divergence * BINAURAL_FOCUS_DAMPING)
    } else {
        divergence
    };

    evaluate_blend_curve(adjusted_divergence, params)
}

pub fn verify_curve_monotonicity(
    params: &DivergenceCurveParams,
    steps: usize,
) -> Result<bool, DivergenceSpecError> {
    params.validate()?;
    if steps < MIN_LUT_SAMPLES {
        return Err(DivergenceSpecError::InvalidStepCount { steps });
    }
    let denom = (steps - 1) as f64;
    let mut prev = evaluate_blend_curve(0.0, params)?;
    for idx in 1..steps {
        let d = (idx as f64) / denom;
        let curr = evaluate_blend_curve(d, params)?;
        if curr.object_gain > prev.object_gain + ENERGY_EPSILON {
            return Ok(false);
        }
        if curr.bed_gain + ENERGY_EPSILON < prev.bed_gain {
            return Ok(false);
        }
        prev = curr;
    }
    Ok(true)
}

pub fn compute_divergence_fingerprint(
    layout: UnifiedBedLayout,
    gains: &DivergenceBlendGains,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    hash = fnv1a_byte(hash, layout.code_id());
    hash = fnv1a_f64(hash, gains.effective_divergence);
    hash = fnv1a_f64(hash, gains.object_gain);
    hash = fnv1a_f64(hash, gains.bed_gain);
    hash = fnv1a_f64(hash, gains.height_bed_gain);
    hash
}

fn smoothstep(t: f64) -> f64 {
    let clamped = t.clamp(0.0, 1.0);
    clamped * clamped * (3.0 - 2.0 * clamped)
}

fn lerp(a: f64, b: f64, t: f64) -> f64 {
    a + (b - a) * t
}

fn fnv1a_byte(hash: u64, byte: u8) -> u64 {
    (hash ^ u64::from(byte)).wrapping_mul(FNV1A_PRIME)
}

fn fnv1a_u64(mut hash: u64, value: u64) -> u64 {
    for b in value.to_le_bytes() {
        hash = fnv1a_byte(hash, b);
    }
    hash
}

fn fnv1a_f64(hash: u64, value: f64) -> u64 {
    fnv1a_u64(hash, sanitize_f64(value).to_bits())
}

#[cfg(test)]
mod tests;
