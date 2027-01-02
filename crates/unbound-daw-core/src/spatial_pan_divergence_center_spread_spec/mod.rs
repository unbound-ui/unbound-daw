use core::f64::consts::FRAC_1_SQRT_2;
use core::f64::consts::FRAC_PI_2;
use core::f64::consts::FRAC_PI_4;
use core::fmt;
use std::collections::BTreeMap;
use std::collections::BTreeSet;
use std::error::Error;

const MIN_PAN: f64 = -1.0;
const MAX_PAN: f64 = 1.0;
const MIN_UNIT: f64 = 0.0;
const MAX_UNIT: f64 = 1.0;
const MIN_CENTER_TRIM_DB: f64 = -12.0;
const MAX_CENTER_TRIM_DB: f64 = 6.0;
const MAX_ENERGY_TOLERANCE: f64 = 0.25;
const EPSILON: f64 = 1e-12;
const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DivergencePanLaw {
    ConstantPower,
    BalancedPower,
    Linear,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DivergenceSpreadMode {
    ClassicLcr,
    WidthFocused,
    EnergyMatched,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum PanChannelRole {
    Left,
    Center,
    Right,
    LeftSurround,
    RightSurround,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DivergenceSpecError {
    NonFiniteInput {
        field: &'static str,
    },
    PanOutOfRange {
        value: f64,
    },
    DivergenceOutOfRange {
        value: f64,
    },
    WidthOutOfRange {
        value: f64,
    },
    CenterTrimDbOutOfRange {
        value: f64,
    },
    EnergyToleranceOutOfRange {
        value: f64,
    },
    EmptyProfileSet,
    DuplicateProfileId {
        id: u32,
    },
    ProfileNotFound {
        id: u32,
    },
    EnergyConservationViolated {
        expected: f64,
        actual: f64,
        drift: f64,
    },
    InvalidChannelWeight {
        channel: PanChannelRole,
        value: f64,
    },
}

impl DivergenceSpecError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteInput { .. } => "输入参数包含非法数值（NaN 或无穷大）",
            Self::PanOutOfRange { .. } => "声像位置超出允许范围 [-1.0, 1.0]",
            Self::DivergenceOutOfRange { .. } => "离散度参数超出允许范围 [0.0, 1.0]",
            Self::WidthOutOfRange { .. } => "宽度展开参数超出允许范围 [0.0, 1.0]",
            Self::CenterTrimDbOutOfRange { .. } => "中置微调增益超出允许范围 [-12.0, 6.0] dB",
            Self::EnergyToleranceOutOfRange { .. } => "能量守恒容差超出允许范围 (0.0, 0.25]",
            Self::EmptyProfileSet => "离散度预设集合不能为空",
            Self::DuplicateProfileId { .. } => "离散度预设编号重复",
            Self::ProfileNotFound { .. } => "未找到指定的离散度预设编号",
            Self::EnergyConservationViolated { .. } => "LCR 声道输出能量不满足守恒约束",
            Self::InvalidChannelWeight { .. } => "声道增益权重包含非法负值或非有限数",
        }
    }
}

impl fmt::Display for DivergenceSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl Error for DivergenceSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LcrDivergenceParams {
    pub pan: f64,
    pub divergence: f64,
    pub width: f64,
    pub center_trim_db: f64,
    pub pan_law: DivergencePanLaw,
    pub spread_mode: DivergenceSpreadMode,
}

impl LcrDivergenceParams {
    pub fn centered_default() -> Self {
        Self {
            pan: 0.0,
            divergence: 0.5,
            width: 0.5,
            center_trim_db: 0.0,
            pan_law: DivergencePanLaw::ConstantPower,
            spread_mode: DivergenceSpreadMode::ClassicLcr,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LcrGainVector {
    pub left: f64,
    pub center: f64,
    pub right: f64,
}

impl LcrGainVector {
    pub fn energy_sum(&self) -> f64 {
        clean_zero(self.left * self.left + self.center * self.center + self.right * self.right)
    }

    pub fn amplitude_sum(&self) -> f64 {
        clean_zero(self.left + self.center + self.right)
    }

    pub fn center_share(&self) -> f64 {
        let total = self.energy_sum();
        if total <= EPSILON {
            0.0
        } else {
            clean_zero((self.center * self.center) / total)
        }
    }

    pub fn side_balance(&self) -> f64 {
        let side_sum = self.left + self.right;
        if side_sum <= EPSILON {
            0.0
        } else {
            clean_zero((self.right - self.left) / side_sum)
        }
    }

    pub fn is_finite(&self) -> bool {
        self.left.is_finite() && self.center.is_finite() && self.right.is_finite()
    }

    pub fn normalize_energy(&self, target_energy: f64) -> Result<Self, DivergenceSpecError> {
        if !target_energy.is_finite() || target_energy < 0.0 {
            return Err(DivergenceSpecError::NonFiniteInput {
                field: "target_energy",
            });
        }
        self.validate_weights()?;
        let current = self.energy_sum();
        if current <= EPSILON || target_energy <= EPSILON {
            return Ok(Self {
                left: 0.0,
                center: 0.0,
                right: 0.0,
            });
        }
        let scale = (target_energy / current).sqrt();
        Ok(Self {
            left: clean_zero(self.left * scale),
            center: clean_zero(self.center * scale),
            right: clean_zero(self.right * scale),
        })
    }

    pub fn as_btreemap(&self) -> BTreeMap<PanChannelRole, f64> {
        let mut map = BTreeMap::new();
        map.insert(PanChannelRole::Left, self.left);
        map.insert(PanChannelRole::Center, self.center);
        map.insert(PanChannelRole::Right, self.right);
        map
    }

    fn validate_weights(&self) -> Result<(), DivergenceSpecError> {
        if !self.left.is_finite() || self.left < 0.0 {
            return Err(DivergenceSpecError::InvalidChannelWeight {
                channel: PanChannelRole::Left,
                value: self.left,
            });
        }
        if !self.center.is_finite() || self.center < 0.0 {
            return Err(DivergenceSpecError::InvalidChannelWeight {
                channel: PanChannelRole::Center,
                value: self.center,
            });
        }
        if !self.right.is_finite() || self.right < 0.0 {
            return Err(DivergenceSpecError::InvalidChannelWeight {
                channel: PanChannelRole::Right,
                value: self.right,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DivergenceSpreadProfile {
    pub profile_id: u32,
    pub label: String,
    pub params: LcrDivergenceParams,
    pub tolerance: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DivergenceEvaluation {
    pub gains: LcrGainVector,
    pub raw_energy: f64,
    pub conserved_energy: f64,
    pub energy_drift: f64,
    pub center_leak_ratio: f64,
    pub effective_width: f64,
    pub stereo_fold_down_left: f64,
    pub stereo_fold_down_right: f64,
    pub conservation_ok: bool,
    pub fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DivergenceProfileRegistry {
    profiles: BTreeMap<u32, DivergenceSpreadProfile>,
}

impl Default for DivergenceProfileRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl DivergenceProfileRegistry {
    pub fn new() -> Self {
        Self {
            profiles: BTreeMap::new(),
        }
    }

    pub fn register(
        &mut self,
        profile: DivergenceSpreadProfile,
    ) -> Result<(), DivergenceSpecError> {
        validate_params(&profile.params)?;
        validate_tolerance(profile.tolerance)?;
        if self.profiles.contains_key(&profile.profile_id) {
            return Err(DivergenceSpecError::DuplicateProfileId {
                id: profile.profile_id,
            });
        }
        self.profiles.insert(profile.profile_id, profile);
        Ok(())
    }

    pub fn get(&self, profile_id: u32) -> Result<&DivergenceSpreadProfile, DivergenceSpecError> {
        self.profiles
            .get(&profile_id)
            .ok_or(DivergenceSpecError::ProfileNotFound { id: profile_id })
    }

    pub fn active_ids(&self) -> BTreeSet<u32> {
        self.profiles.keys().copied().collect()
    }

    pub fn evaluate_all(&self) -> Result<BTreeMap<u32, DivergenceEvaluation>, DivergenceSpecError> {
        if self.profiles.is_empty() {
            return Err(DivergenceSpecError::EmptyProfileSet);
        }
        let mut results = BTreeMap::new();
        for (id, profile) in &self.profiles {
            let eval = compute_lcr_gains(&profile.params, profile.tolerance)?;
            results.insert(*id, eval);
        }
        Ok(results)
    }
}

fn clean_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn validate_tolerance(tolerance: f64) -> Result<(), DivergenceSpecError> {
    if !tolerance.is_finite() {
        return Err(DivergenceSpecError::NonFiniteInput {
            field: "energy_tolerance",
        });
    }
    if tolerance <= 0.0 || tolerance > MAX_ENERGY_TOLERANCE {
        return Err(DivergenceSpecError::EnergyToleranceOutOfRange { value: tolerance });
    }
    Ok(())
}

pub fn validate_params(params: &LcrDivergenceParams) -> Result<(), DivergenceSpecError> {
    if !params.pan.is_finite() {
        return Err(DivergenceSpecError::NonFiniteInput { field: "pan" });
    }
    if !params.divergence.is_finite() {
        return Err(DivergenceSpecError::NonFiniteInput {
            field: "divergence",
        });
    }
    if !params.width.is_finite() {
        return Err(DivergenceSpecError::NonFiniteInput { field: "width" });
    }
    if !params.center_trim_db.is_finite() {
        return Err(DivergenceSpecError::NonFiniteInput {
            field: "center_trim_db",
        });
    }
    if params.pan < MIN_PAN || params.pan > MAX_PAN {
        return Err(DivergenceSpecError::PanOutOfRange { value: params.pan });
    }
    if params.divergence < MIN_UNIT || params.divergence > MAX_UNIT {
        return Err(DivergenceSpecError::DivergenceOutOfRange {
            value: params.divergence,
        });
    }
    if params.width < MIN_UNIT || params.width > MAX_UNIT {
        return Err(DivergenceSpecError::WidthOutOfRange {
            value: params.width,
        });
    }
    if params.center_trim_db < MIN_CENTER_TRIM_DB || params.center_trim_db > MAX_CENTER_TRIM_DB {
        return Err(DivergenceSpecError::CenterTrimDbOutOfRange {
            value: params.center_trim_db,
        });
    }
    Ok(())
}

pub fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

pub fn compute_center_spread_ratio(divergence: f64, width: f64, mode: DivergenceSpreadMode) -> f64 {
    let clamped_div = divergence.clamp(MIN_UNIT, MAX_UNIT);
    let clamped_width = width.clamp(MIN_UNIT, MAX_UNIT);
    let attenuation = match mode {
        DivergenceSpreadMode::ClassicLcr => 0.35,
        DivergenceSpreadMode::WidthFocused => 0.55,
        DivergenceSpreadMode::EnergyMatched => 0.25,
    };
    clean_zero((clamped_div * (1.0 - attenuation * clamped_width)).clamp(MIN_UNIT, MAX_UNIT))
}

pub fn compute_lcr_gains(
    params: &LcrDivergenceParams,
    energy_tolerance: f64,
) -> Result<DivergenceEvaluation, DivergenceSpecError> {
    validate_params(params)?;
    validate_tolerance(energy_tolerance)?;

    let pan = clean_zero(params.pan);
    let divergence = clean_zero(params.divergence);
    let width = clean_zero(params.width);
    let theta = (pan + 1.0) * FRAC_PI_4;
    let base_left = clean_zero(theta.cos().max(0.0));
    let base_right = clean_zero(theta.sin().max(0.0));
    let center_focus = clean_zero((pan * FRAC_PI_2).cos().max(0.0));
    let spread_ratio = compute_center_spread_ratio(divergence, width, params.spread_mode);

    let center_trim = db_to_linear(params.center_trim_db);
    let focused_center = center_focus * (1.0 - divergence);
    let diffused_center = center_focus * divergence * 0.5;
    let raw_center = (focused_center + diffused_center * (1.0 - width * 0.5)) * center_trim;

    let side_boost = 1.0 - (1.0 - spread_ratio) * center_focus * 0.65;
    let spread_floor = spread_ratio * center_focus * (0.25 + 0.5 * width);
    let raw_left = base_left * side_boost + spread_floor;
    let raw_right = base_right * side_boost + spread_floor;

    let raw_vector = LcrGainVector {
        left: clean_zero(raw_left.max(0.0)),
        center: clean_zero(raw_center.max(0.0)),
        right: clean_zero(raw_right.max(0.0)),
    };
    let raw_energy = raw_vector.energy_sum();

    let gains = match params.pan_law {
        DivergencePanLaw::ConstantPower | DivergencePanLaw::BalancedPower => {
            raw_vector.normalize_energy(1.0)?
        }
        DivergencePanLaw::Linear => {
            let amp_sum = raw_vector.amplitude_sum();
            if amp_sum <= EPSILON {
                LcrGainVector {
                    left: 0.0,
                    center: 0.0,
                    right: 0.0,
                }
            } else {
                LcrGainVector {
                    left: clean_zero(raw_vector.left / amp_sum),
                    center: clean_zero(raw_vector.center / amp_sum),
                    right: clean_zero(raw_vector.right / amp_sum),
                }
            }
        }
    };

    let conserved_energy = gains.energy_sum();
    let expected_energy = match params.pan_law {
        DivergencePanLaw::ConstantPower | DivergencePanLaw::BalancedPower => 1.0,
        DivergencePanLaw::Linear => conserved_energy,
    };
    let energy_drift = clean_zero((conserved_energy - expected_energy).abs());
    let conservation_ok = energy_drift <= energy_tolerance;
    if !conservation_ok {
        return Err(DivergenceSpecError::EnergyConservationViolated {
            expected: expected_energy,
            actual: conserved_energy,
            drift: energy_drift,
        });
    }

    let center_leak_ratio = gains.center_share();
    let effective_width =
        clean_zero((1.0 - center_leak_ratio * (1.0 - width * 0.5)).clamp(0.0, 1.0));
    let fold_left = clean_zero(gains.left + gains.center * FRAC_1_SQRT_2);
    let fold_right = clean_zero(gains.right + gains.center * FRAC_1_SQRT_2);
    let fingerprint = fnv1a_64_gains(&gains, params);

    Ok(DivergenceEvaluation {
        gains,
        raw_energy,
        conserved_energy,
        energy_drift,
        center_leak_ratio,
        effective_width,
        stereo_fold_down_left: fold_left,
        stereo_fold_down_right: fold_right,
        conservation_ok,
        fingerprint,
    })
}

pub fn sweep_pan_energy_drift(
    base: &LcrDivergenceParams,
    steps: usize,
    tolerance: f64,
) -> Result<f64, DivergenceSpecError> {
    validate_params(base)?;
    validate_tolerance(tolerance)?;
    let count = steps.max(2);
    let mut max_drift = 0.0_f64;
    for index in 0..count {
        let t = index as f64 / (count - 1) as f64;
        let pan = -1.0 + 2.0 * t;
        let mut current = *base;
        current.pan = pan;
        let eval = compute_lcr_gains(&current, tolerance)?;
        if eval.energy_drift > max_drift {
            max_drift = eval.energy_drift;
        }
    }
    Ok(clean_zero(max_drift))
}

pub fn fnv1a_64_gains(gains: &LcrGainVector, params: &LcrDivergenceParams) -> u64 {
    let mut hash = FNV_OFFSET_BASIS;
    let fields = [
        gains.left.to_bits(),
        gains.center.to_bits(),
        gains.right.to_bits(),
        params.pan.to_bits(),
        params.divergence.to_bits(),
        params.width.to_bits(),
        params.center_trim_db.to_bits(),
    ];
    for value in fields {
        for byte in value.to_le_bytes() {
            hash ^= u64::from(byte);
            hash = hash.wrapping_mul(FNV_PRIME);
        }
    }
    let mode_tag = match params.spread_mode {
        DivergenceSpreadMode::ClassicLcr => 1_u8,
        DivergenceSpreadMode::WidthFocused => 2_u8,
        DivergenceSpreadMode::EnergyMatched => 3_u8,
    };
    let law_tag = match params.pan_law {
        DivergencePanLaw::ConstantPower => 1_u8,
        DivergencePanLaw::BalancedPower => 2_u8,
        DivergencePanLaw::Linear => 3_u8,
    };
    for byte in [mode_tag, law_tag] {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV_PRIME);
    }
    hash
}

pub fn build_default_lcr_profiles() -> Result<DivergenceProfileRegistry, DivergenceSpecError> {
    let mut registry = DivergenceProfileRegistry::new();
    registry.register(DivergenceSpreadProfile {
        profile_id: 1,
        label: String::from("聚焦中置对白"),
        params: LcrDivergenceParams {
            pan: 0.0,
            divergence: 0.1,
            width: 0.2,
            center_trim_db: 0.0,
            pan_law: DivergencePanLaw::ConstantPower,
            spread_mode: DivergenceSpreadMode::ClassicLcr,
        },
        tolerance: 1e-6,
    })?;
    registry.register(DivergenceSpreadProfile {
        profile_id: 2,
        label: String::from("均衡 LCR 混音"),
        params: LcrDivergenceParams::centered_default(),
        tolerance: 1e-6,
    })?;
    registry.register(DivergenceSpreadProfile {
        profile_id: 3,
        label: String::from("宽声场乐器铺展"),
        params: LcrDivergenceParams {
            pan: 0.0,
            divergence: 0.75,
            width: 0.85,
            center_trim_db: -1.5,
            pan_law: DivergencePanLaw::BalancedPower,
            spread_mode: DivergenceSpreadMode::WidthFocused,
        },
        tolerance: 1e-6,
    })?;
    registry.register(DivergenceSpreadProfile {
        profile_id: 4,
        label: String::from("全发散环绕床"),
        params: LcrDivergenceParams {
            pan: 0.0,
            divergence: 1.0,
            width: 1.0,
            center_trim_db: -3.0,
            pan_law: DivergencePanLaw::ConstantPower,
            spread_mode: DivergenceSpreadMode::EnergyMatched,
        },
        tolerance: 1e-6,
    })?;
    Ok(registry)
}

#[cfg(test)]
mod tests;
