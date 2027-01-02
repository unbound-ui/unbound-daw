use std::collections::BTreeMap;
use std::fmt;

const REFERENCE_TEMPERATURE_KELVIN: f64 = 293.15;
const TRIPLE_POINT_KELVIN: f64 = 273.16;
const REFERENCE_PRESSURE_KPA: f64 = 101.325;
const CELSIUS_TO_KELVIN_OFFSET: f64 = 273.15;
const THREE_DB_TARGET: f64 = 3.010299956639812;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV1A_PRIME: u64 = 0x100000001b3;
const STANDARD_ABSORPTION_BANDS_HZ: [u32; 9] =
    [125, 250, 500, 1000, 2000, 4000, 8000, 12000, 16000];

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DistanceRolloffModel {
    InverseSquare,
    InverseClamped,
    LinearRolloff,
    ExponentialRolloff,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum NearFieldProtectionMode {
    HardClamp,
    SoftKnee,
    NearFieldShelf,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AtmosphereCondition {
    pub temperature_celsius: f64,
    pub relative_humidity_percent: f64,
    pub ambient_pressure_kpa: f64,
}

impl AtmosphereCondition {
    pub fn standard_studio() -> Self {
        Self {
            temperature_celsius: 20.0,
            relative_humidity_percent: 50.0,
            ambient_pressure_kpa: REFERENCE_PRESSURE_KPA,
        }
    }

    pub fn dry_concert_hall() -> Self {
        Self {
            temperature_celsius: 22.0,
            relative_humidity_percent: 30.0,
            ambient_pressure_kpa: REFERENCE_PRESSURE_KPA,
        }
    }

    pub fn humid_outdoor() -> Self {
        Self {
            temperature_celsius: 28.0,
            relative_humidity_percent: 85.0,
            ambient_pressure_kpa: REFERENCE_PRESSURE_KPA,
        }
    }

    pub fn validate(&self) -> Result<(), SpatialDistanceSpecError> {
        if !self.temperature_celsius.is_finite() {
            return Err(SpatialDistanceSpecError::NonFiniteParameter {
                field: "环境温度"
            });
        }
        if !self.relative_humidity_percent.is_finite() {
            return Err(SpatialDistanceSpecError::NonFiniteParameter {
                field: "相对湿度"
            });
        }
        if !self.ambient_pressure_kpa.is_finite() {
            return Err(SpatialDistanceSpecError::NonFiniteParameter {
                field: "环境气压"
            });
        }
        if self.temperature_celsius < -40.0 || self.temperature_celsius > 60.0 {
            return Err(SpatialDistanceSpecError::InvalidAtmosphere {
                field: "环境温度",
                value: self.temperature_celsius,
            });
        }
        if self.relative_humidity_percent < 0.0 || self.relative_humidity_percent > 100.0 {
            return Err(SpatialDistanceSpecError::InvalidAtmosphere {
                field: "相对湿度",
                value: self.relative_humidity_percent,
            });
        }
        if self.ambient_pressure_kpa < 50.0 || self.ambient_pressure_kpa > 120.0 {
            return Err(SpatialDistanceSpecError::InvalidAtmosphere {
                field: "环境气压",
                value: self.ambient_pressure_kpa,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DistanceAttenuationConfig {
    pub model: DistanceRolloffModel,
    pub near_field_mode: NearFieldProtectionMode,
    pub ref_distance_m: f64,
    pub max_distance_m: f64,
    pub min_safe_distance_m: f64,
    pub near_field_knee_m: f64,
    pub rolloff_factor: f64,
    pub max_gain_db: f64,
    pub min_gain_floor_db: f64,
    pub sample_rate_hz: f64,
    pub atmosphere: AtmosphereCondition,
    pub air_absorption_enabled: bool,
}

impl DistanceAttenuationConfig {
    pub fn studio_default() -> Self {
        Self {
            model: DistanceRolloffModel::InverseSquare,
            near_field_mode: NearFieldProtectionMode::SoftKnee,
            ref_distance_m: 1.0,
            max_distance_m: 100.0,
            min_safe_distance_m: 0.15,
            near_field_knee_m: 0.35,
            rolloff_factor: 1.0,
            max_gain_db: 0.0,
            min_gain_floor_db: -96.0,
            sample_rate_hz: 48000.0,
            atmosphere: AtmosphereCondition::standard_studio(),
            air_absorption_enabled: true,
        }
    }

    pub fn validate(&self) -> Result<(), SpatialDistanceSpecError> {
        check_finite(self.ref_distance_m, "参考距离")?;
        check_finite(self.max_distance_m, "最大衰减距离")?;
        check_finite(self.min_safe_distance_m, "近场安全下限距离")?;
        check_finite(self.near_field_knee_m, "近场软拐点宽度")?;
        check_finite(self.rolloff_factor, "距离滚降系数")?;
        check_finite(self.max_gain_db, "最大增益上限")?;
        check_finite(self.min_gain_floor_db, "最小增益下限")?;
        check_finite(self.sample_rate_hz, "采样率")?;

        if self.ref_distance_m <= 0.0 || self.max_distance_m <= self.ref_distance_m {
            return Err(SpatialDistanceSpecError::InvalidDistanceRange {
                ref_distance_m: self.ref_distance_m,
                max_distance_m: self.max_distance_m,
            });
        }
        if self.min_safe_distance_m <= 0.0
            || self.min_safe_distance_m > self.ref_distance_m
            || self.near_field_knee_m < 0.0
        {
            return Err(SpatialDistanceSpecError::InvalidNearFieldParameter {
                min_safe_distance_m: self.min_safe_distance_m,
                ref_distance_m: self.ref_distance_m,
                knee_m: self.near_field_knee_m,
            });
        }
        if self.rolloff_factor < 0.0 || self.rolloff_factor > 4.0 {
            return Err(SpatialDistanceSpecError::InvalidRolloffFactor {
                value: self.rolloff_factor,
            });
        }
        if self.min_gain_floor_db < -144.0
            || self.max_gain_db > 12.0
            || self.min_gain_floor_db >= self.max_gain_db
        {
            return Err(SpatialDistanceSpecError::InvalidGainBounds {
                min_gain_floor_db: self.min_gain_floor_db,
                max_gain_db: self.max_gain_db,
            });
        }
        if self.sample_rate_hz < 8000.0 || self.sample_rate_hz > 384000.0 {
            return Err(SpatialDistanceSpecError::InvalidSampleRate {
                sample_rate_hz: self.sample_rate_hz,
            });
        }
        self.atmosphere.validate()?;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Iso9613RelaxationState {
    pub temperature_kelvin: f64,
    pub pressure_ratio: f64,
    pub water_vapor_molar_percent: f64,
    pub oxygen_relaxation_hz: f64,
    pub nitrogen_relaxation_hz: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AirAbsorptionFilterSpec {
    pub distance_m: f64,
    pub attenuation_db_per_meter_at_1khz: f64,
    pub attenuation_db_per_meter_at_4khz: f64,
    pub attenuation_db_per_meter_at_8khz: f64,
    pub attenuation_db_per_meter_at_16khz: f64,
    pub total_loss_db_by_band_hz: BTreeMap<u32, f64>,
    pub equivalent_lpf_cutoff_hz: f64,
    pub one_pole_b0: f64,
    pub one_pole_a1: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct NearFieldProtectionState {
    pub triggered: bool,
    pub raw_distance_m: f64,
    pub effective_distance_m: f64,
    pub gain_clamped_db: f64,
    pub proximity_low_shelf_db: f64,
    pub diagnostic_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpatialDistanceEvaluation {
    pub source_id: u32,
    pub raw_distance_m: f64,
    pub effective_distance_m: f64,
    pub distance_gain_db: f64,
    pub distance_gain_linear: f64,
    pub near_field: NearFieldProtectionState,
    pub air_absorption: AirAbsorptionFilterSpec,
    pub combined_1khz_gain_db: f64,
    pub combined_8khz_gain_db: f64,
    pub deterministic_fingerprint: u64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpatialDistanceSceneSpec {
    pub config: DistanceAttenuationConfig,
    pub listener_position: [f64; 3],
    pub source_positions: BTreeMap<u32, [f64; 3]>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum SpatialDistanceSpecError {
    NonFiniteParameter {
        field: &'static str,
    },
    InvalidDistanceRange {
        ref_distance_m: f64,
        max_distance_m: f64,
    },
    InvalidNearFieldParameter {
        min_safe_distance_m: f64,
        ref_distance_m: f64,
        knee_m: f64,
    },
    InvalidRolloffFactor {
        value: f64,
    },
    InvalidGainBounds {
        min_gain_floor_db: f64,
        max_gain_db: f64,
    },
    InvalidSampleRate {
        sample_rate_hz: f64,
    },
    InvalidAtmosphere {
        field: &'static str,
        value: f64,
    },
    NegativeDistance {
        distance_m: f64,
    },
    InvalidFrequency {
        frequency_hz: f64,
    },
    EmptyScene,
}

impl SpatialDistanceSpecError {
    pub fn message_zh(&self) -> String {
        match self {
            Self::NonFiniteParameter { field } => {
                format!("参数「{}」包含非法非有限数值（NaN 或无穷大）", field)
            }
            Self::InvalidDistanceRange {
                ref_distance_m,
                max_distance_m,
            } => format!(
                "距离范围非法：参考距离 {:.3} 米必须大于零且小于最大衰减距离 {:.3} 米",
                ref_distance_m, max_distance_m
            ),
            Self::InvalidNearFieldParameter {
                min_safe_distance_m,
                ref_distance_m,
                knee_m,
            } => format!(
                "近场保护参数非法：安全下限 {:.3} 米需在 (0, {:.3}] 内且软拐点宽度 {:.3} 米不可为负",
                min_safe_distance_m, ref_distance_m, knee_m
            ),
            Self::InvalidRolloffFactor { value } => {
                format!("距离滚降系数 {:.3} 超出合法区间 [0.0, 4.0]", value)
            }
            Self::InvalidGainBounds {
                min_gain_floor_db,
                max_gain_db,
            } => format!(
                "增益边界非法：下限 {:.2} dB 需不低于 -144.0 dB，上限 {:.2} dB 需不高于 12.0 dB 且下限小于上限",
                min_gain_floor_db, max_gain_db
            ),
            Self::InvalidSampleRate { sample_rate_hz } => {
                format!(
                    "采样率 {:.1} Hz 超出支持区间 [8000.0, 384000.0] Hz",
                    sample_rate_hz
                )
            }
            Self::InvalidAtmosphere { field, value } => {
                format!(
                    "大气环境参数「{}」取值 {:.3} 超出物理有效区间",
                    field, value
                )
            }
            Self::NegativeDistance { distance_m } => {
                format!("声源距离 {:.4} 米不可为负数", distance_m)
            }
            Self::InvalidFrequency { frequency_hz } => {
                format!("频率 {:.2} Hz 必须为正有限数值", frequency_hz)
            }
            Self::EmptyScene => String::from("空间声源场景为空，至少需要注册一个声源"),
        }
    }
}

impl fmt::Display for SpatialDistanceSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message_zh())
    }
}

impl std::error::Error for SpatialDistanceSpecError {}

pub fn compute_iso9613_relaxation_state(
    atmosphere: &AtmosphereCondition,
) -> Result<Iso9613RelaxationState, SpatialDistanceSpecError> {
    atmosphere.validate()?;
    let temperature_kelvin = atmosphere.temperature_celsius + CELSIUS_TO_KELVIN_OFFSET;
    let pressure_ratio = atmosphere.ambient_pressure_kpa / REFERENCE_PRESSURE_KPA;
    let temp_ratio = temperature_kelvin / REFERENCE_TEMPERATURE_KELVIN;
    let exponent = -6.8346 * (TRIPLE_POINT_KELVIN / temperature_kelvin).powf(1.261) + 4.6151;
    let psat_over_pr = 10.0_f64.powf(exponent);
    let water_vapor_molar_percent =
        atmosphere.relative_humidity_percent * (psat_over_pr / pressure_ratio);

    let oxygen_relaxation_hz = pressure_ratio
        * (24.0
            + 4.04e4
                * water_vapor_molar_percent
                * ((0.02 + water_vapor_molar_percent) / (0.391 + water_vapor_molar_percent)));

    let nitrogen_relaxation_hz = pressure_ratio
        * temp_ratio.powf(-0.5)
        * (9.0
            + 280.0
                * water_vapor_molar_percent
                * (-4.170 * (temp_ratio.powf(-1.0 / 3.0) - 1.0)).exp());

    Ok(Iso9613RelaxationState {
        temperature_kelvin: canonical_zero(temperature_kelvin),
        pressure_ratio: canonical_zero(pressure_ratio),
        water_vapor_molar_percent: canonical_zero(water_vapor_molar_percent),
        oxygen_relaxation_hz: canonical_zero(oxygen_relaxation_hz),
        nitrogen_relaxation_hz: canonical_zero(nitrogen_relaxation_hz),
    })
}

pub fn compute_iso9613_attenuation_db_per_meter(
    frequency_hz: f64,
    atmosphere: &AtmosphereCondition,
) -> Result<f64, SpatialDistanceSpecError> {
    if !frequency_hz.is_finite() || frequency_hz <= 0.0 {
        return Err(SpatialDistanceSpecError::InvalidFrequency { frequency_hz });
    }
    let state = compute_iso9613_relaxation_state(atmosphere)?;
    Ok(canonical_zero(attenuation_db_per_meter_from_state(
        frequency_hz,
        &state,
    )))
}

pub fn evaluate_air_absorption_filter(
    distance_m: f64,
    config: &DistanceAttenuationConfig,
) -> Result<AirAbsorptionFilterSpec, SpatialDistanceSpecError> {
    config.validate()?;
    check_distance(distance_m)?;
    let clean_distance = canonical_zero(distance_m);

    if !config.air_absorption_enabled {
        let mut bands = BTreeMap::new();
        for band_hz in STANDARD_ABSORPTION_BANDS_HZ {
            bands.insert(band_hz, 0.0);
        }
        return Ok(AirAbsorptionFilterSpec {
            distance_m: clean_distance,
            attenuation_db_per_meter_at_1khz: 0.0,
            attenuation_db_per_meter_at_4khz: 0.0,
            attenuation_db_per_meter_at_8khz: 0.0,
            attenuation_db_per_meter_at_16khz: 0.0,
            total_loss_db_by_band_hz: bands,
            equivalent_lpf_cutoff_hz: canonical_zero(0.45 * config.sample_rate_hz),
            one_pole_b0: 1.0,
            one_pole_a1: 0.0,
        });
    }

    let state = compute_iso9613_relaxation_state(&config.atmosphere)?;
    let alpha_1k = attenuation_db_per_meter_from_state(1000.0, &state);
    let alpha_4k = attenuation_db_per_meter_from_state(4000.0, &state);
    let alpha_8k = attenuation_db_per_meter_from_state(8000.0, &state);
    let alpha_16k = attenuation_db_per_meter_from_state(16000.0, &state);

    let mut total_loss_db_by_band_hz = BTreeMap::new();
    for band_hz in STANDARD_ABSORPTION_BANDS_HZ {
        let alpha = attenuation_db_per_meter_from_state(f64::from(band_hz), &state);
        let loss_db = (alpha * clean_distance).min(144.0);
        total_loss_db_by_band_hz.insert(band_hz, canonical_zero(loss_db));
    }

    let max_cutoff_hz = (0.45 * config.sample_rate_hz).max(200.0);
    let min_cutoff_hz = 120.0_f64.min(max_cutoff_hz);
    let (equivalent_lpf_cutoff_hz, one_pole_b0, one_pole_a1) = solve_equivalent_one_pole_filter(
        clean_distance,
        &state,
        config.sample_rate_hz,
        min_cutoff_hz,
        max_cutoff_hz,
    );

    Ok(AirAbsorptionFilterSpec {
        distance_m: clean_distance,
        attenuation_db_per_meter_at_1khz: canonical_zero(alpha_1k),
        attenuation_db_per_meter_at_4khz: canonical_zero(alpha_4k),
        attenuation_db_per_meter_at_8khz: canonical_zero(alpha_8k),
        attenuation_db_per_meter_at_16khz: canonical_zero(alpha_16k),
        total_loss_db_by_band_hz,
        equivalent_lpf_cutoff_hz: canonical_zero(equivalent_lpf_cutoff_hz),
        one_pole_b0: canonical_zero(one_pole_b0),
        one_pole_a1: canonical_zero(one_pole_a1),
    })
}

pub fn evaluate_distance_attenuation(
    source_id: u32,
    raw_distance_m: f64,
    config: &DistanceAttenuationConfig,
) -> Result<SpatialDistanceEvaluation, SpatialDistanceSpecError> {
    config.validate()?;
    check_distance(raw_distance_m)?;
    let clean_raw_distance = canonical_zero(raw_distance_m);

    let (effective_distance_m, triggered, proximity_low_shelf_db) =
        apply_near_field_protection(clean_raw_distance, config);

    let raw_gain_db = compute_model_gain_db(effective_distance_m, config);
    let clamped_gain_db = raw_gain_db.clamp(config.min_gain_floor_db, config.max_gain_db);
    let distance_gain_db = canonical_zero(clamped_gain_db);
    let distance_gain_linear = canonical_zero(db_to_linear(distance_gain_db));
    let gain_clamped_db = canonical_zero((raw_gain_db - clamped_gain_db).abs());

    let diagnostic_zh = build_near_field_diagnostic_zh(
        triggered,
        config.near_field_mode,
        clean_raw_distance,
        effective_distance_m,
        proximity_low_shelf_db,
    );

    let near_field = NearFieldProtectionState {
        triggered,
        raw_distance_m: clean_raw_distance,
        effective_distance_m: canonical_zero(effective_distance_m),
        gain_clamped_db,
        proximity_low_shelf_db: canonical_zero(proximity_low_shelf_db),
        diagnostic_zh,
    };

    let air_absorption = evaluate_air_absorption_filter(effective_distance_m, config)?;
    let loss_1k = match air_absorption.total_loss_db_by_band_hz.get(&1000) {
        Some(value) => *value,
        None => 0.0,
    };
    let loss_8k = match air_absorption.total_loss_db_by_band_hz.get(&8000) {
        Some(value) => *value,
        None => 0.0,
    };
    let combined_1khz_gain_db =
        canonical_zero((distance_gain_db - loss_1k).max(config.min_gain_floor_db));
    let combined_8khz_gain_db =
        canonical_zero((distance_gain_db - loss_8k).max(config.min_gain_floor_db));

    let deterministic_fingerprint = compute_evaluation_fingerprint(
        source_id,
        clean_raw_distance,
        near_field.effective_distance_m,
        distance_gain_db,
        combined_1khz_gain_db,
        combined_8khz_gain_db,
        air_absorption.equivalent_lpf_cutoff_hz,
        air_absorption.one_pole_b0,
        air_absorption.one_pole_a1,
        near_field.proximity_low_shelf_db,
    );

    Ok(SpatialDistanceEvaluation {
        source_id,
        raw_distance_m: clean_raw_distance,
        effective_distance_m: near_field.effective_distance_m,
        distance_gain_db,
        distance_gain_linear,
        near_field,
        air_absorption,
        combined_1khz_gain_db,
        combined_8khz_gain_db,
        deterministic_fingerprint,
    })
}

impl SpatialDistanceSceneSpec {
    pub fn new(config: DistanceAttenuationConfig, listener_position: [f64; 3]) -> Self {
        Self {
            config,
            listener_position,
            source_positions: BTreeMap::new(),
        }
    }

    pub fn insert_source(&mut self, source_id: u32, position: [f64; 3]) {
        self.source_positions.insert(source_id, position);
    }

    pub fn evaluate_all(
        &self,
    ) -> Result<BTreeMap<u32, SpatialDistanceEvaluation>, SpatialDistanceSpecError> {
        self.config.validate()?;
        check_point3(&self.listener_position, "听者坐标")?;
        if self.source_positions.is_empty() {
            return Err(SpatialDistanceSpecError::EmptyScene);
        }

        let mut results = BTreeMap::new();
        for (&source_id, position) in &self.source_positions {
            check_point3(position, "声源坐标")?;
            let dx = position[0] - self.listener_position[0];
            let dy = position[1] - self.listener_position[1];
            let dz = position[2] - self.listener_position[2];
            let raw_distance_m = (dx * dx + dy * dy + dz * dz).sqrt();
            let evaluation =
                evaluate_distance_attenuation(source_id, raw_distance_m, &self.config)?;
            results.insert(source_id, evaluation);
        }
        Ok(results)
    }

    pub fn scene_fingerprint(&self) -> Result<u64, SpatialDistanceSpecError> {
        let evaluations = self.evaluate_all()?;
        let mut hash = FNV1A_OFFSET_BASIS;
        for (&source_id, eval) in &evaluations {
            hash = fnv1a_mix_u64(hash, u64::from(source_id));
            hash = fnv1a_mix_u64(hash, eval.deterministic_fingerprint);
        }
        Ok(hash)
    }
}

fn check_finite(value: f64, field: &'static str) -> Result<(), SpatialDistanceSpecError> {
    if !value.is_finite() {
        return Err(SpatialDistanceSpecError::NonFiniteParameter { field });
    }
    Ok(())
}

fn check_distance(distance_m: f64) -> Result<(), SpatialDistanceSpecError> {
    if !distance_m.is_finite() {
        return Err(SpatialDistanceSpecError::NonFiniteParameter {
            field: "声源距离"
        });
    }
    if distance_m < 0.0 {
        return Err(SpatialDistanceSpecError::NegativeDistance { distance_m });
    }
    Ok(())
}

fn check_point3(point: &[f64; 3], field: &'static str) -> Result<(), SpatialDistanceSpecError> {
    if !point[0].is_finite() || !point[1].is_finite() || !point[2].is_finite() {
        return Err(SpatialDistanceSpecError::NonFiniteParameter { field });
    }
    Ok(())
}

fn canonical_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn attenuation_db_per_meter_from_state(frequency_hz: f64, state: &Iso9613RelaxationState) -> f64 {
    let f2 = frequency_hz * frequency_hz;
    let temp_ratio = state.temperature_kelvin / REFERENCE_TEMPERATURE_KELVIN;
    let classical = 1.84e-11 * (1.0 / state.pressure_ratio) * temp_ratio.sqrt();
    let oxygen_term = 0.01275 * (-2239.1 / state.temperature_kelvin).exp()
        / (state.oxygen_relaxation_hz + f2 / state.oxygen_relaxation_hz);
    let nitrogen_term = 0.1068 * (-3352.0 / state.temperature_kelvin).exp()
        / (state.nitrogen_relaxation_hz + f2 / state.nitrogen_relaxation_hz);
    let rotational = temp_ratio.powf(-2.5) * (oxygen_term + nitrogen_term);
    let alpha = 8.686 * f2 * (classical + rotational);
    if alpha < 0.0 { 0.0 } else { alpha }
}

fn solve_equivalent_one_pole_filter(
    distance_m: f64,
    state: &Iso9613RelaxationState,
    sample_rate_hz: f64,
    min_cutoff_hz: f64,
    max_cutoff_hz: f64,
) -> (f64, f64, f64) {
    if distance_m <= 1e-6 {
        return (max_cutoff_hz, 1.0, 0.0);
    }

    let loss_at_max = attenuation_db_per_meter_from_state(max_cutoff_hz, state) * distance_m;
    if loss_at_max <= 1e-4 {
        return (max_cutoff_hz, 1.0, 0.0);
    }

    let cutoff_hz = if loss_at_max <= THREE_DB_TARGET {
        let ratio = (loss_at_max / THREE_DB_TARGET).clamp(0.0, 1.0);
        let blended = max_cutoff_hz * (1.0 - 0.15 * ratio);
        blended.clamp(min_cutoff_hz, max_cutoff_hz)
    } else {
        let loss_at_min = attenuation_db_per_meter_from_state(min_cutoff_hz, state) * distance_m;
        if loss_at_min >= THREE_DB_TARGET {
            min_cutoff_hz
        } else {
            let mut low = min_cutoff_hz;
            let mut high = max_cutoff_hz;
            for _ in 0..36 {
                let mid = 0.5 * (low + high);
                let loss_mid = attenuation_db_per_meter_from_state(mid, state) * distance_m;
                if loss_mid < THREE_DB_TARGET {
                    low = mid;
                } else {
                    high = mid;
                }
            }
            0.5 * (low + high)
        }
    };

    let a1 = (-2.0 * std::f64::consts::PI * cutoff_hz / sample_rate_hz)
        .exp()
        .clamp(0.0, 0.999999);
    let b0 = 1.0 - a1;
    (cutoff_hz, b0, a1)
}

fn apply_near_field_protection(
    raw_distance_m: f64,
    config: &DistanceAttenuationConfig,
) -> (f64, bool, f64) {
    match config.near_field_mode {
        NearFieldProtectionMode::HardClamp => {
            let triggered = raw_distance_m < config.ref_distance_m;
            let effective = raw_distance_m.max(config.ref_distance_m);
            (effective, triggered, 0.0)
        }
        NearFieldProtectionMode::SoftKnee => {
            let knee = config.near_field_knee_m;
            let triggered = raw_distance_m < (config.ref_distance_m + knee);
            let effective = if knee <= 1e-9 {
                raw_distance_m.max(config.ref_distance_m)
            } else {
                let delta = raw_distance_m - config.ref_distance_m;
                let smooth = 0.5
                    * (raw_distance_m
                        + config.ref_distance_m
                        + (delta * delta + knee * knee).sqrt());
                smooth.max(config.min_safe_distance_m)
            };
            (effective, triggered, 0.0)
        }
        NearFieldProtectionMode::NearFieldShelf => {
            let knee = config.near_field_knee_m;
            let triggered = raw_distance_m < (config.ref_distance_m + knee);
            let delta = raw_distance_m - config.ref_distance_m;
            let effective = if knee <= 1e-9 {
                raw_distance_m.max(config.ref_distance_m)
            } else {
                (0.5 * (raw_distance_m
                    + config.ref_distance_m
                    + (delta * delta + knee * knee).sqrt()))
                .max(config.min_safe_distance_m)
            };
            let proximity_low_shelf_db = if raw_distance_m < config.ref_distance_m {
                let closeness = ((config.ref_distance_m - raw_distance_m) / config.ref_distance_m)
                    .clamp(0.0, 1.0);
                let shaped = closeness * closeness * (3.0 - 2.0 * closeness);
                6.0 * shaped
            } else {
                0.0
            };
            (effective, triggered, proximity_low_shelf_db)
        }
    }
}

fn compute_model_gain_db(effective_distance_m: f64, config: &DistanceAttenuationConfig) -> f64 {
    let ref_d = config.ref_distance_m;
    let max_d = config.max_distance_m;
    let rolloff = config.rolloff_factor;
    if rolloff == 0.0 {
        return 0.0;
    }

    match config.model {
        DistanceRolloffModel::InverseSquare => {
            let ratio = (effective_distance_m / ref_d).max(1e-9);
            -20.0 * rolloff * ratio.log10()
        }
        DistanceRolloffModel::InverseClamped => {
            let clamped_d = effective_distance_m.clamp(ref_d, max_d);
            let ratio = (clamped_d / ref_d).max(1e-9);
            -20.0 * rolloff * ratio.log10()
        }
        DistanceRolloffModel::LinearRolloff => {
            let span = (max_d - ref_d).max(1e-9);
            let norm = ((effective_distance_m - ref_d) / span).clamp(0.0, 1.0);
            let linear = 1.0 - rolloff * norm;
            let floor_linear = db_to_linear(config.min_gain_floor_db);
            if linear <= floor_linear {
                config.min_gain_floor_db
            } else {
                20.0 * linear.log10()
            }
        }
        DistanceRolloffModel::ExponentialRolloff => {
            let clamped_d = effective_distance_m.max(ref_d);
            let ratio = clamped_d / ref_d;
            let linear = ratio.powf(-rolloff);
            let floor_linear = db_to_linear(config.min_gain_floor_db);
            if linear <= floor_linear {
                config.min_gain_floor_db
            } else {
                20.0 * linear.log10()
            }
        }
    }
}

fn build_near_field_diagnostic_zh(
    triggered: bool,
    mode: NearFieldProtectionMode,
    raw_distance_m: f64,
    effective_distance_m: f64,
    proximity_low_shelf_db: f64,
) -> String {
    if !triggered {
        return format!(
            "声源位于常规远场区（原始距离 {:.3} 米，有效距离 {:.3} 米），未触发近场滚降保护",
            raw_distance_m, effective_distance_m
        );
    }
    match mode {
        NearFieldProtectionMode::HardClamp => format!(
            "已触发近场硬钳位保护：原始距离 {:.3} 米已钳位至参考距离 {:.3} 米以防止增益溢出",
            raw_distance_m, effective_distance_m
        ),
        NearFieldProtectionMode::SoftKnee => format!(
            "已触发近场软拐点保护：原始距离 {:.3} 米平滑映射至有效距离 {:.3} 米",
            raw_distance_m, effective_distance_m
        ),
        NearFieldProtectionMode::NearFieldShelf => format!(
            "已触发近场架式补偿保护：原始距离 {:.3} 米映射至 {:.3} 米，低频近讲补偿 {:.2} dB",
            raw_distance_m, effective_distance_m, proximity_low_shelf_db
        ),
    }
}

#[allow(clippy::too_many_arguments)]
fn compute_evaluation_fingerprint(
    source_id: u32,
    raw_distance_m: f64,
    effective_distance_m: f64,
    distance_gain_db: f64,
    combined_1khz_gain_db: f64,
    combined_8khz_gain_db: f64,
    cutoff_hz: f64,
    b0: f64,
    a1: f64,
    proximity_db: f64,
) -> u64 {
    let mut hash = FNV1A_OFFSET_BASIS;
    hash = fnv1a_mix_u64(hash, u64::from(source_id));
    hash = fnv1a_mix_f64(hash, raw_distance_m);
    hash = fnv1a_mix_f64(hash, effective_distance_m);
    hash = fnv1a_mix_f64(hash, distance_gain_db);
    hash = fnv1a_mix_f64(hash, combined_1khz_gain_db);
    hash = fnv1a_mix_f64(hash, combined_8khz_gain_db);
    hash = fnv1a_mix_f64(hash, cutoff_hz);
    hash = fnv1a_mix_f64(hash, b0);
    hash = fnv1a_mix_f64(hash, a1);
    hash = fnv1a_mix_f64(hash, proximity_db);
    hash
}

fn fnv1a_mix_f64(hash: u64, value: f64) -> u64 {
    let normalized = canonical_zero(value);
    fnv1a_mix_u64(hash, normalized.to_bits())
}

fn fnv1a_mix_u64(mut hash: u64, value: u64) -> u64 {
    for byte in value.to_le_bytes() {
        hash ^= u64::from(byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

#[cfg(test)]
mod tests;
