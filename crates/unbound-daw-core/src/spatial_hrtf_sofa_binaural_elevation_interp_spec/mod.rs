use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const SOFA_CONVENTION_FREE_FIELD: &str = "SimpleFreeFieldHRIR";
const MIN_SAMPLE_RATE_HZ: u32 = 8_000;
const MAX_SAMPLE_RATE_HZ: u32 = 384_000;
const MIN_HEAD_RADIUS_M: f64 = 0.04;
const MAX_HEAD_RADIUS_M: f64 = 0.16;
const SPEED_OF_SOUND_M_PER_S: f64 = 343.2;
const POLE_NODE_MIN_ELEVATION_DEG: f64 = 88.5;
const BARYCENTRIC_EPSILON: f64 = 1e-7;

#[derive(Debug, Clone, PartialEq)]
pub enum SofaHrtfError {
    InvalidConvention {
        found: String,
    },
    InvalidSampleRate {
        hz: u32,
    },
    EmptyMeasurementGrid,
    InsufficientGridVertices {
        count: usize,
    },
    InvalidImpulseLength {
        measurement_id: u32,
        left_len: usize,
        right_len: usize,
        target_len: usize,
    },
    NonFiniteSample {
        measurement_id: u32,
    },
    InvalidRadius {
        radius_m: f64,
    },
    InvalidElevation {
        deg: f64,
    },
    DuplicateMeasurementId {
        id: u32,
    },
    DegenerateTriangle {
        ids: [u32; 3],
    },
    TargetDirectionUnresolved,
    InvalidHeadRadius {
        radius_m: f64,
    },
    InvalidResampleConfig {
        reason: String,
    },
}

impl fmt::Display for SofaHrtfError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidConvention { found } => {
                write!(
                    f,
                    "不支持的 SOFA 约定“{}”，当前规范仅支持 AES69 SimpleFreeFieldHRIR",
                    found
                )
            }
            Self::InvalidSampleRate { hz } => {
                write!(
                    f,
                    "采样率 {} Hz 超出允许范围（{}..={} Hz）",
                    hz, MIN_SAMPLE_RATE_HZ, MAX_SAMPLE_RATE_HZ
                )
            }
            Self::EmptyMeasurementGrid => {
                write!(f, "SOFA 球面测量网格为空，无法建立索引")
            }
            Self::InsufficientGridVertices { count } => {
                write!(
                    f,
                    "球面三角插值网格节点数不足：当前 {} 个，至少需要 3 个有效测量节点",
                    count
                )
            }
            Self::InvalidImpulseLength {
                measurement_id,
                left_len,
                right_len,
                target_len,
            } => {
                write!(
                    f,
                    "测量节点 {} 的双耳脉冲响应长度无效（左耳 {}、右耳 {}，规范长度 {}）",
                    measurement_id, left_len, right_len, target_len
                )
            }
            Self::NonFiniteSample { measurement_id } => {
                write!(
                    f,
                    "测量节点 {} 包含非有限浮点数值（NaN 或无穷大）",
                    measurement_id
                )
            }
            Self::InvalidRadius { radius_m } => {
                write!(
                    f,
                    "声源距离 {:.4} m 无效，必须为正且大于头部安全半径",
                    radius_m
                )
            }
            Self::InvalidElevation { deg } => {
                write!(f, "仰角 {:.3}° 超出合法区间 [-90.0°, 90.0°]", deg)
            }
            Self::DuplicateMeasurementId { id } => {
                write!(f, "检测到重复的测量节点编号 {}", id)
            }
            Self::DegenerateTriangle { ids } => {
                write!(
                    f,
                    "球面三角形节点 {:?} 共线或立体角退化，无法用于重心插值",
                    ids
                )
            }
            Self::TargetDirectionUnresolved => {
                write!(f, "无法在球面网格中为目标方向求解有效插值权重")
            }
            Self::InvalidHeadRadius { radius_m } => {
                write!(
                    f,
                    "头部等效半径 {:.4} m 超出合法区间 [{:.3}, {:.3}] m",
                    radius_m, MIN_HEAD_RADIUS_M, MAX_HEAD_RADIUS_M
                )
            }
            Self::InvalidResampleConfig { reason } => {
                write!(f, "重采样配置无效：{}", reason)
            }
        }
    }
}

impl Error for SofaHrtfError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DiagnosticSeverity {
    Info,
    Warning,
    Critical,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SofaDiagnostic {
    pub code: String,
    pub severity: DiagnosticSeverity,
    pub message: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SofaCoordinateSystem {
    SphericalDegMeter,
    CartesianMeter,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SofaMetadata {
    pub convention: String,
    pub version: String,
    pub database_name: String,
    pub listener_short_name: String,
    pub nominal_sample_rate_hz: u32,
    pub ir_length_samples: usize,
    pub default_source_radius_m: f64,
    pub head_radius_m: f64,
    pub coordinate_system: SofaCoordinateSystem,
}

impl SofaMetadata {
    pub fn validate(&self) -> Result<(), SofaHrtfError> {
        if self.convention != SOFA_CONVENTION_FREE_FIELD {
            return Err(SofaHrtfError::InvalidConvention {
                found: self.convention.clone(),
            });
        }
        if self.nominal_sample_rate_hz < MIN_SAMPLE_RATE_HZ
            || self.nominal_sample_rate_hz > MAX_SAMPLE_RATE_HZ
        {
            return Err(SofaHrtfError::InvalidSampleRate {
                hz: self.nominal_sample_rate_hz,
            });
        }
        if !self.head_radius_m.is_finite()
            || self.head_radius_m < MIN_HEAD_RADIUS_M
            || self.head_radius_m > MAX_HEAD_RADIUS_M
        {
            return Err(SofaHrtfError::InvalidHeadRadius {
                radius_m: self.head_radius_m,
            });
        }
        if !self.default_source_radius_m.is_finite()
            || self.default_source_radius_m <= self.head_radius_m
        {
            return Err(SofaHrtfError::InvalidRadius {
                radius_m: self.default_source_radius_m,
            });
        }
        if self.ir_length_samples == 0 {
            return Err(SofaHrtfError::InvalidImpulseLength {
                measurement_id: 0,
                left_len: 0,
                right_len: 0,
                target_len: 1,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalDirection {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub radius_m: f64,
}

impl SphericalDirection {
    pub fn new(azimuth_deg: f64, elevation_deg: f64, radius_m: f64) -> Result<Self, SofaHrtfError> {
        if !azimuth_deg.is_finite() || !elevation_deg.is_finite() || !radius_m.is_finite() {
            return Err(SofaHrtfError::NonFiniteSample { measurement_id: 0 });
        }
        if !(-90.0..=90.0).contains(&elevation_deg) {
            return Err(SofaHrtfError::InvalidElevation { deg: elevation_deg });
        }
        if radius_m <= 0.0 {
            return Err(SofaHrtfError::InvalidRadius { radius_m });
        }
        Ok(Self {
            azimuth_deg: normalize_azimuth_deg(azimuth_deg),
            elevation_deg,
            radius_m,
        })
    }

    pub fn to_unit_vec3(&self) -> [f64; 3] {
        let az = self.azimuth_deg.to_radians();
        let el = self.elevation_deg.to_radians();
        let cos_el = el.cos();
        [cos_el * az.cos(), cos_el * az.sin(), el.sin()]
    }

    pub fn to_cartesian_m(&self) -> [f64; 3] {
        let u = self.to_unit_vec3();
        [
            u[0] * self.radius_m,
            u[1] * self.radius_m,
            u[2] * self.radius_m,
        ]
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MinPhaseHrirNode {
    pub measurement_id: u32,
    pub direction: SphericalDirection,
    pub unit_vec: [f64; 3],
    pub left_min_phase_ir: Vec<f64>,
    pub right_min_phase_ir: Vec<f64>,
    pub left_delay_samples: f64,
    pub right_delay_samples: f64,
    pub itd_samples: f64,
}

impl MinPhaseHrirNode {
    pub fn new(
        measurement_id: u32,
        direction: SphericalDirection,
        left_min_phase_ir: Vec<f64>,
        right_min_phase_ir: Vec<f64>,
        left_delay_samples: f64,
        right_delay_samples: f64,
    ) -> Result<Self, SofaHrtfError> {
        if !left_delay_samples.is_finite()
            || !right_delay_samples.is_finite()
            || left_delay_samples < 0.0
            || right_delay_samples < 0.0
        {
            return Err(SofaHrtfError::NonFiniteSample { measurement_id });
        }
        if left_min_phase_ir.iter().any(|v| !v.is_finite())
            || right_min_phase_ir.iter().any(|v| !v.is_finite())
        {
            return Err(SofaHrtfError::NonFiniteSample { measurement_id });
        }
        let unit_vec = direction.to_unit_vec3();
        let itd_samples = right_delay_samples - left_delay_samples;
        Ok(Self {
            measurement_id,
            direction,
            unit_vec,
            left_min_phase_ir,
            right_min_phase_ir,
            left_delay_samples,
            right_delay_samples,
            itd_samples,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalTriangle {
    pub vertex_ids: [u32; 3],
    pub centroid_unit: [f64; 3],
    pub solid_angle_sr: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoleCapMode {
    NormalSurface,
    NorthPoleCap,
    SouthPoleCap,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BarycentricSelection {
    pub pole_mode: PoleCapMode,
    pub vertex_ids: [u32; 3],
    pub weights: [f64; 3],
    pub angular_error_deg: f64,
    pub fallback_used: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct InterpolationConfig {
    pub pole_threshold_deg: f64,
    pub allow_fallback_knn: bool,
}

impl Default for InterpolationConfig {
    fn default() -> Self {
        Self {
            pole_threshold_deg: 84.0,
            allow_fallback_knn: true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NearFieldConfig {
    pub enabled: bool,
    pub reference_radius_m: f64,
    pub head_radius_m: f64,
    pub min_safe_distance_m: f64,
    pub max_gain_db: f64,
    pub head_shadow_strength: f64,
    pub proximal_low_shelf_boost_max_db: f64,
}

impl NearFieldConfig {
    pub fn for_metadata(metadata: &SofaMetadata) -> Self {
        Self {
            enabled: true,
            reference_radius_m: metadata.default_source_radius_m,
            head_radius_m: metadata.head_radius_m,
            min_safe_distance_m: (metadata.head_radius_m * 1.8).max(0.15),
            max_gain_db: 18.0,
            head_shadow_strength: 1.0,
            proximal_low_shelf_boost_max_db: 6.0,
        }
    }

    pub fn validate(&self) -> Result<(), SofaHrtfError> {
        if !self.head_radius_m.is_finite()
            || self.head_radius_m < MIN_HEAD_RADIUS_M
            || self.head_radius_m > MAX_HEAD_RADIUS_M
        {
            return Err(SofaHrtfError::InvalidHeadRadius {
                radius_m: self.head_radius_m,
            });
        }
        if !self.reference_radius_m.is_finite()
            || self.reference_radius_m <= self.head_radius_m
            || !self.min_safe_distance_m.is_finite()
            || self.min_safe_distance_m <= self.head_radius_m
        {
            return Err(SofaHrtfError::InvalidRadius {
                radius_m: self.min_safe_distance_m,
            });
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct NearFieldCompensation {
    pub clamped_distance_m: f64,
    pub distance_gain_linear: f64,
    pub distance_gain_db: f64,
    pub left_ear_distance_m: f64,
    pub right_ear_distance_m: f64,
    pub left_ear_gain_linear: f64,
    pub right_ear_gain_linear: f64,
    pub ild_enhancement_db: f64,
    pub contralateral_shadow_cutoff_hz: f64,
    pub near_field_itd_delta_samples: f64,
    pub is_near_field_active: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResampleQuality {
    FastLinear,
    StandardSinc32,
    HighPrecisionSinc64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ResampleAction {
    PassThrough,
    Upsample,
    Downsample,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ResamplePlan {
    pub source_sample_rate_hz: u32,
    pub target_sample_rate_hz: u32,
    pub action: ResampleAction,
    pub ratio_num: u32,
    pub ratio_den: u32,
    pub scale_factor: f64,
    pub source_ir_len: usize,
    pub target_ir_len: usize,
    pub delay_scale_factor: f64,
    pub anti_aliasing_cutoff_hz: Option<f64>,
    pub estimated_group_delay_samples: f64,
    pub quality: ResampleQuality,
    pub diagnostics: Vec<SofaDiagnostic>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinauralEvalRequest {
    pub direction: SphericalDirection,
    pub target_sample_rate_hz: u32,
    pub resample_quality: ResampleQuality,
    pub interpolation: InterpolationConfig,
    pub near_field: NearFieldConfig,
    pub reconstruct_full_phase: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct BinauralHrirResult {
    pub selection: BarycentricSelection,
    pub near_field: NearFieldCompensation,
    pub resample_plan: ResamplePlan,
    pub left_min_phase_ir: Vec<f64>,
    pub right_min_phase_ir: Vec<f64>,
    pub left_delay_samples: f64,
    pub right_delay_samples: f64,
    pub itd_samples: f64,
    pub itd_microseconds: f64,
    pub reconstructed_left_ir: Option<Vec<f64>>,
    pub reconstructed_right_ir: Option<Vec<f64>>,
    pub diagnostics: Vec<SofaDiagnostic>,
}

#[derive(Debug, Clone)]
pub struct SofaSphericalGridIndex {
    metadata: SofaMetadata,
    nodes: BTreeMap<u32, MinPhaseHrirNode>,
    elevation_bands: BTreeMap<i32, BTreeSet<u32>>,
    triangles: Vec<SphericalTriangle>,
    north_pole_ids: BTreeSet<u32>,
    south_pole_ids: BTreeSet<u32>,
}

impl SofaSphericalGridIndex {
    pub fn from_measurements(
        metadata: SofaMetadata,
        measurements: Vec<MinPhaseHrirNode>,
    ) -> Result<Self, SofaHrtfError> {
        metadata.validate()?;
        if measurements.is_empty() {
            return Err(SofaHrtfError::EmptyMeasurementGrid);
        }
        if measurements.len() < 3 {
            return Err(SofaHrtfError::InsufficientGridVertices {
                count: measurements.len(),
            });
        }

        let mut nodes = BTreeMap::new();
        let mut elevation_bands: BTreeMap<i32, BTreeSet<u32>> = BTreeMap::new();
        let mut north_pole_ids = BTreeSet::new();
        let mut south_pole_ids = BTreeSet::new();

        for node in measurements {
            if node.left_min_phase_ir.len() != metadata.ir_length_samples
                || node.right_min_phase_ir.len() != metadata.ir_length_samples
            {
                return Err(SofaHrtfError::InvalidImpulseLength {
                    measurement_id: node.measurement_id,
                    left_len: node.left_min_phase_ir.len(),
                    right_len: node.right_min_phase_ir.len(),
                    target_len: metadata.ir_length_samples,
                });
            }
            if nodes.contains_key(&node.measurement_id) {
                return Err(SofaHrtfError::DuplicateMeasurementId {
                    id: node.measurement_id,
                });
            }
            let el = node.direction.elevation_deg;
            if el >= POLE_NODE_MIN_ELEVATION_DEG {
                north_pole_ids.insert(node.measurement_id);
            } else if el <= -POLE_NODE_MIN_ELEVATION_DEG {
                south_pole_ids.insert(node.measurement_id);
            }
            let band_key = quantize_elevation_band(el);
            elevation_bands
                .entry(band_key)
                .or_default()
                .insert(node.measurement_id);
            nodes.insert(node.measurement_id, node);
        }

        let triangles = build_spherical_triangulation(
            &nodes,
            &elevation_bands,
            &north_pole_ids,
            &south_pole_ids,
        );

        Ok(Self {
            metadata,
            nodes,
            elevation_bands,
            triangles,
            north_pole_ids,
            south_pole_ids,
        })
    }

    pub fn metadata(&self) -> &SofaMetadata {
        &self.metadata
    }

    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    pub fn triangle_count(&self) -> usize {
        self.triangles.len()
    }

    pub fn elevation_band_count(&self) -> usize {
        self.elevation_bands.len()
    }

    pub fn node(&self, id: u32) -> Option<&MinPhaseHrirNode> {
        self.nodes.get(&id)
    }

    pub fn triangles(&self) -> &[SphericalTriangle] {
        &self.triangles
    }

    pub fn has_north_pole_node(&self) -> bool {
        !self.north_pole_ids.is_empty()
    }

    pub fn has_south_pole_node(&self) -> bool {
        !self.south_pole_ids.is_empty()
    }

    pub fn locate_barycentric(
        &self,
        direction: SphericalDirection,
        config: InterpolationConfig,
    ) -> Result<BarycentricSelection, SofaHrtfError> {
        let pole_threshold = config.pole_threshold_deg.clamp(60.0, 89.9);
        if direction.elevation_deg >= pole_threshold {
            return self.resolve_pole_cap(direction, true, pole_threshold);
        }
        if direction.elevation_deg <= -pole_threshold {
            return self.resolve_pole_cap(direction, false, pole_threshold);
        }

        let target_vec = direction.to_unit_vec3();
        let mut best_match: Option<(f64, BarycentricSelection)> = None;

        for tri in &self.triangles {
            let (Some(n0), Some(n1), Some(n2)) = (
                self.nodes.get(&tri.vertex_ids[0]),
                self.nodes.get(&tri.vertex_ids[1]),
                self.nodes.get(&tri.vertex_ids[2]),
            ) else {
                continue;
            };
            if let Some(weights) =
                solve_spherical_barycentric(target_vec, n0.unit_vec, n1.unit_vec, n2.unit_vec)
            {
                let blended = normalize_vec3([
                    weights[0] * n0.unit_vec[0]
                        + weights[1] * n1.unit_vec[0]
                        + weights[2] * n2.unit_vec[0],
                    weights[0] * n0.unit_vec[1]
                        + weights[1] * n1.unit_vec[1]
                        + weights[2] * n2.unit_vec[1],
                    weights[0] * n0.unit_vec[2]
                        + weights[1] * n1.unit_vec[2]
                        + weights[2] * n2.unit_vec[2],
                ]);
                let err_deg = angular_distance_deg(target_vec, blended);
                let sel = BarycentricSelection {
                    pole_mode: PoleCapMode::NormalSurface,
                    vertex_ids: tri.vertex_ids,
                    weights,
                    angular_error_deg: err_deg,
                    fallback_used: false,
                };
                let replace = match &best_match {
                    None => true,
                    Some((best_sa, _)) => tri.solid_angle_sr < *best_sa,
                };
                if replace {
                    best_match = Some((tri.solid_angle_sr, sel));
                }
            }
        }

        if let Some((_, sel)) = best_match {
            return Ok(sel);
        }

        if !config.allow_fallback_knn {
            return Err(SofaHrtfError::TargetDirectionUnresolved);
        }
        self.fallback_knn_selection(target_vec)
    }

    pub fn evaluate_binaural(
        &self,
        request: &BinauralEvalRequest,
    ) -> Result<BinauralHrirResult, SofaHrtfError> {
        request.near_field.validate()?;
        let resample_plan = plan_resampling(
            self.metadata.nominal_sample_rate_hz,
            request.target_sample_rate_hz,
            self.metadata.ir_length_samples,
            request.resample_quality,
        )?;

        let selection = self.locate_barycentric(request.direction, request.interpolation)?;
        let mut diagnostics = resample_plan.diagnostics.clone();

        if selection.pole_mode != PoleCapMode::NormalSurface {
            let pole_label = match selection.pole_mode {
                PoleCapMode::NorthPoleCap => "北极（天顶）",
                PoleCapMode::SouthPoleCap => "南极（天底）",
                PoleCapMode::NormalSurface => "",
            };
            diagnostics.push(SofaDiagnostic {
                code: "POLE_CAP_STABILIZED".to_string(),
                severity: DiagnosticSeverity::Info,
                message: format!(
                    "目标仰角 {:.2}° 触发{}极点退化平滑策略，已自动抑制方位角奇异跳变",
                    request.direction.elevation_deg, pole_label
                ),
            });
        }
        if selection.fallback_used {
            diagnostics.push(SofaDiagnostic {
                code: "BARYCENTRIC_FALLBACK_KNN".to_string(),
                severity: DiagnosticSeverity::Warning,
                message: format!(
                    "目标方向不在已剖分球面三角形内部，已回退为最近邻三点反距离加权插值（角误差 {:.2}°）",
                    selection.angular_error_deg
                ),
            });
        }

        let (Some(n0), Some(n1), Some(n2)) = (
            self.nodes.get(&selection.vertex_ids[0]),
            self.nodes.get(&selection.vertex_ids[1]),
            self.nodes.get(&selection.vertex_ids[2]),
        ) else {
            return Err(SofaHrtfError::TargetDirectionUnresolved);
        };

        let ir_len = self.metadata.ir_length_samples;
        let mut left_ir = vec![0.0; ir_len];
        let mut right_ir = vec![0.0; ir_len];
        let w = selection.weights;

        for idx in 0..ir_len {
            left_ir[idx] = w[0] * n0.left_min_phase_ir[idx]
                + w[1] * n1.left_min_phase_ir[idx]
                + w[2] * n2.left_min_phase_ir[idx];
            right_ir[idx] = w[0] * n0.right_min_phase_ir[idx]
                + w[1] * n1.right_min_phase_ir[idx]
                + w[2] * n2.right_min_phase_ir[idx];
        }

        let mut left_delay = w[0] * n0.left_delay_samples
            + w[1] * n1.left_delay_samples
            + w[2] * n2.left_delay_samples;
        let mut right_delay = w[0] * n0.right_delay_samples
            + w[1] * n1.right_delay_samples
            + w[2] * n2.right_delay_samples;

        if selection.pole_mode != PoleCapMode::NormalSurface {
            let pole_t = smoothstep(
                (request.direction.elevation_deg.abs() - request.interpolation.pole_threshold_deg)
                    / (90.0 - request.interpolation.pole_threshold_deg).max(0.1),
            );
            let mean_delay = 0.5 * (left_delay + right_delay);
            left_delay = left_delay * (1.0 - pole_t) + mean_delay * pole_t;
            right_delay = right_delay * (1.0 - pole_t) + mean_delay * pole_t;
        }

        let near_field = compute_near_field_compensation(
            request.direction,
            request.near_field,
            self.metadata.nominal_sample_rate_hz,
        )?;

        if near_field.is_near_field_active {
            diagnostics.push(SofaDiagnostic {
                code: "NEAR_FIELD_COMPENSATION_ACTIVE".to_string(),
                severity: DiagnosticSeverity::Info,
                message: format!(
                    "已启用近场补偿（距头心 {:.3} m，增益 {:+.2} dB，头影增强 ILD {:+.2} dB）",
                    near_field.clamped_distance_m,
                    near_field.distance_gain_db,
                    near_field.ild_enhancement_db
                ),
            });
            apply_near_field_to_binaural_ir(
                &mut left_ir,
                &mut right_ir,
                request.direction,
                &near_field,
                self.metadata.nominal_sample_rate_hz,
            );
            if near_field.near_field_itd_delta_samples >= 0.0 {
                right_delay += near_field.near_field_itd_delta_samples;
            } else {
                left_delay += -near_field.near_field_itd_delta_samples;
            }
        } else {
            for sample in &mut left_ir {
                *sample *= near_field.left_ear_gain_linear;
            }
            for sample in &mut right_ir {
                *sample *= near_field.right_ear_gain_linear;
            }
        }

        let left_resampled = resample_hrir_with_plan(&left_ir, &resample_plan)?;
        let right_resampled = resample_hrir_with_plan(&right_ir, &resample_plan)?;
        let scaled_left_delay = left_delay * resample_plan.delay_scale_factor;
        let scaled_right_delay = right_delay * resample_plan.delay_scale_factor;
        let itd_samples = scaled_right_delay - scaled_left_delay;
        let itd_microseconds = itd_samples * 1_000_000.0 / (request.target_sample_rate_hz as f64);

        let (reconstructed_left_ir, reconstructed_right_ir) = if request.reconstruct_full_phase {
            (
                Some(apply_fractional_delay(&left_resampled, scaled_left_delay)),
                Some(apply_fractional_delay(&right_resampled, scaled_right_delay)),
            )
        } else {
            (None, None)
        };

        Ok(BinauralHrirResult {
            selection,
            near_field,
            resample_plan,
            left_min_phase_ir: left_resampled,
            right_min_phase_ir: right_resampled,
            left_delay_samples: scaled_left_delay,
            right_delay_samples: scaled_right_delay,
            itd_samples,
            itd_microseconds,
            reconstructed_left_ir,
            reconstructed_right_ir,
            diagnostics,
        })
    }

    fn resolve_pole_cap(
        &self,
        direction: SphericalDirection,
        is_north: bool,
        pole_threshold_deg: f64,
    ) -> Result<BarycentricSelection, SofaHrtfError> {
        let pole_mode = if is_north {
            PoleCapMode::NorthPoleCap
        } else {
            PoleCapMode::SouthPoleCap
        };
        let target_vec = direction.to_unit_vec3();
        let pole_set = if is_north {
            &self.north_pole_ids
        } else {
            &self.south_pole_ids
        };

        let pole_t = smoothstep(
            (direction.elevation_deg.abs() - pole_threshold_deg)
                / (90.0 - pole_threshold_deg).max(0.1),
        );

        if let Some(&pole_id) = pole_set.iter().next() {
            let mut ring_candidates: Vec<(f64, u32)> = self
                .nodes
                .values()
                .filter(|n| n.measurement_id != pole_id)
                .map(|n| {
                    (
                        angular_distance_deg(target_vec, n.unit_vec),
                        n.measurement_id,
                    )
                })
                .collect();
            ring_candidates.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
            if ring_candidates.len() < 2 {
                return Err(SofaHrtfError::TargetDirectionUnresolved);
            }
            let r1 = ring_candidates[0];
            let r2 = ring_candidates[1];
            let inv1 = 1.0 / r1.0.max(0.05);
            let inv2 = 1.0 / r2.0.max(0.05);
            let rem = 1.0 - pole_t;
            let w0 = pole_t;
            let w1 = rem * (inv1 / (inv1 + inv2));
            let w2 = rem * (inv2 / (inv1 + inv2));
            let err_deg =
                compute_blended_error(&self.nodes, target_vec, [pole_id, r1.1, r2.1], [w0, w1, w2]);
            return Ok(BarycentricSelection {
                pole_mode,
                vertex_ids: [pole_id, r1.1, r2.1],
                weights: [w0, w1, w2],
                angular_error_deg: err_deg,
                fallback_used: false,
            });
        }

        let band_ids = if is_north {
            self.elevation_bands.values().next_back()
        } else {
            self.elevation_bands.values().next()
        };
        let mut ring_nodes: Vec<(f64, u32)> = match band_ids {
            Some(ids) if ids.len() >= 3 => ids
                .iter()
                .filter_map(|id| self.nodes.get(id))
                .map(|n| {
                    (
                        angular_distance_deg(target_vec, n.unit_vec),
                        n.measurement_id,
                    )
                })
                .collect(),
            _ => self
                .nodes
                .values()
                .map(|n| {
                    (
                        angular_distance_deg(target_vec, n.unit_vec),
                        n.measurement_id,
                    )
                })
                .collect(),
        };
        ring_nodes.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        if ring_nodes.len() < 3 {
            return Err(SofaHrtfError::TargetDirectionUnresolved);
        }

        let chosen = [ring_nodes[0], ring_nodes[1], ring_nodes[2]];
        let inv0 = 1.0 / chosen[0].0.max(0.05);
        let inv1 = 1.0 / chosen[1].0.max(0.05);
        let inv2 = 1.0 / chosen[2].0.max(0.05);
        let inv_sum = inv0 + inv1 + inv2;
        let idw = [inv0 / inv_sum, inv1 / inv_sum, inv2 / inv_sum];
        let uniform = 1.0 / 3.0;
        let weights = [
            idw[0] * (1.0 - pole_t) + uniform * pole_t,
            idw[1] * (1.0 - pole_t) + uniform * pole_t,
            idw[2] * (1.0 - pole_t) + uniform * pole_t,
        ];
        let ids = [chosen[0].1, chosen[1].1, chosen[2].1];
        let err_deg = compute_blended_error(&self.nodes, target_vec, ids, weights);
        Ok(BarycentricSelection {
            pole_mode,
            vertex_ids: ids,
            weights,
            angular_error_deg: err_deg,
            fallback_used: false,
        })
    }

    fn fallback_knn_selection(
        &self,
        target_vec: [f64; 3],
    ) -> Result<BarycentricSelection, SofaHrtfError> {
        let mut ranked: Vec<(f64, u32)> = self
            .nodes
            .values()
            .map(|n| {
                (
                    angular_distance_deg(target_vec, n.unit_vec),
                    n.measurement_id,
                )
            })
            .collect();
        ranked.sort_by(|a, b| a.0.total_cmp(&b.0).then(a.1.cmp(&b.1)));
        if ranked.len() < 3 {
            return Err(SofaHrtfError::TargetDirectionUnresolved);
        }
        let ids = [ranked[0].1, ranked[1].1, ranked[2].1];
        let d0 = ranked[0].0;
        let weights = if d0 <= 1e-6 {
            [1.0, 0.0, 0.0]
        } else {
            let inv0 = 1.0 / d0;
            let inv1 = 1.0 / ranked[1].0.max(1e-6);
            let inv2 = 1.0 / ranked[2].0.max(1e-6);
            let sum = inv0 + inv1 + inv2;
            [inv0 / sum, inv1 / sum, inv2 / sum]
        };
        let err_deg = compute_blended_error(&self.nodes, target_vec, ids, weights);
        Ok(BarycentricSelection {
            pole_mode: PoleCapMode::NormalSurface,
            vertex_ids: ids,
            weights,
            angular_error_deg: err_deg,
            fallback_used: true,
        })
    }
}

pub fn compute_near_field_compensation(
    direction: SphericalDirection,
    config: NearFieldConfig,
    sample_rate_hz: u32,
) -> Result<NearFieldCompensation, SofaHrtfError> {
    config.validate()?;
    if sample_rate_hz < MIN_SAMPLE_RATE_HZ || sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(SofaHrtfError::InvalidSampleRate { hz: sample_rate_hz });
    }
    let clamped_r = direction.radius_m.max(config.min_safe_distance_m);
    let max_linear = db_to_linear(config.max_gain_db);
    let unit = direction.to_unit_vec3();
    let src_pos = [
        unit[0] * clamped_r,
        unit[1] * clamped_r,
        unit[2] * clamped_r,
    ];
    let ref_pos = [
        unit[0] * config.reference_radius_m,
        unit[1] * config.reference_radius_m,
        unit[2] * config.reference_radius_m,
    ];
    let left_ear = [0.0, config.head_radius_m, 0.0];
    let right_ear = [0.0, -config.head_radius_m, 0.0];

    let left_ear_distance_m = euclidean_dist3(src_pos, left_ear).max(0.02);
    let right_ear_distance_m = euclidean_dist3(src_pos, right_ear).max(0.02);
    let ref_left_dist = euclidean_dist3(ref_pos, left_ear).max(0.02);
    let ref_right_dist = euclidean_dist3(ref_pos, right_ear).max(0.02);

    let base_gain = (config.reference_radius_m / clamped_r).clamp(1e-4, max_linear);
    let base_gain_db = linear_to_db(base_gain);

    if !config.enabled || clamped_r >= config.reference_radius_m {
        return Ok(NearFieldCompensation {
            clamped_distance_m: clamped_r,
            distance_gain_linear: base_gain,
            distance_gain_db: base_gain_db,
            left_ear_distance_m,
            right_ear_distance_m,
            left_ear_gain_linear: base_gain,
            right_ear_gain_linear: base_gain,
            ild_enhancement_db: 0.0,
            contralateral_shadow_cutoff_hz: (sample_rate_hz as f64) * 0.45,
            near_field_itd_delta_samples: 0.0,
            is_near_field_active: false,
        });
    }

    let left_ear_gain_linear = (ref_left_dist / left_ear_distance_m).clamp(1e-4, max_linear);
    let right_ear_gain_linear = (ref_right_dist / right_ear_distance_m).clamp(1e-4, max_linear);
    let ild_enhancement_db = linear_to_db(left_ear_gain_linear / right_ear_gain_linear);

    let proximity = ((config.reference_radius_m - clamped_r)
        / (config.reference_radius_m - config.min_safe_distance_m).max(0.05))
    .clamp(0.0, 1.0);
    let lateral = unit[1].abs().clamp(0.0, 1.0);
    let shadow_factor =
        (proximity * lateral * config.head_shadow_strength.clamp(0.0, 1.0)).clamp(0.0, 1.0);
    let nyquist_cap = (sample_rate_hz as f64) * 0.45;
    let max_cutoff = 14_000.0_f64.min(nyquist_cap);
    let min_cutoff = 1_800.0_f64.min(max_cutoff);
    let contralateral_shadow_cutoff_hz = max_cutoff - shadow_factor * (max_cutoff - min_cutoff);

    let near_path_diff = right_ear_distance_m - left_ear_distance_m;
    let ref_path_diff = ref_right_dist - ref_left_dist;
    let near_field_itd_delta_samples =
        ((near_path_diff - ref_path_diff) / SPEED_OF_SOUND_M_PER_S) * (sample_rate_hz as f64);

    Ok(NearFieldCompensation {
        clamped_distance_m: clamped_r,
        distance_gain_linear: base_gain,
        distance_gain_db: base_gain_db,
        left_ear_distance_m,
        right_ear_distance_m,
        left_ear_gain_linear,
        right_ear_gain_linear,
        ild_enhancement_db,
        contralateral_shadow_cutoff_hz,
        near_field_itd_delta_samples,
        is_near_field_active: true,
    })
}

pub fn plan_resampling(
    source_sample_rate_hz: u32,
    target_sample_rate_hz: u32,
    source_ir_len: usize,
    quality: ResampleQuality,
) -> Result<ResamplePlan, SofaHrtfError> {
    if source_sample_rate_hz < MIN_SAMPLE_RATE_HZ || source_sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(SofaHrtfError::InvalidSampleRate {
            hz: source_sample_rate_hz,
        });
    }
    if target_sample_rate_hz < MIN_SAMPLE_RATE_HZ || target_sample_rate_hz > MAX_SAMPLE_RATE_HZ {
        return Err(SofaHrtfError::InvalidSampleRate {
            hz: target_sample_rate_hz,
        });
    }
    if source_ir_len == 0 {
        return Err(SofaHrtfError::InvalidResampleConfig {
            reason: "源脉冲响应长度不能为 0".to_string(),
        });
    }

    let divisor = gcd_u32(target_sample_rate_hz, source_sample_rate_hz);
    let ratio_num = target_sample_rate_hz / divisor;
    let ratio_den = source_sample_rate_hz / divisor;
    let scale_factor = (target_sample_rate_hz as f64) / (source_sample_rate_hz as f64);
    let target_ir_len = ((source_ir_len as f64) * scale_factor).round().max(1.0) as usize;

    let (action, anti_aliasing_cutoff_hz) = if source_sample_rate_hz == target_sample_rate_hz {
        (ResampleAction::PassThrough, None)
    } else if target_sample_rate_hz > source_sample_rate_hz {
        (ResampleAction::Upsample, None)
    } else {
        (
            ResampleAction::Downsample,
            Some((target_sample_rate_hz as f64) * 0.45),
        )
    };

    let estimated_group_delay_samples = match (action, quality) {
        (ResampleAction::PassThrough, _) => 0.0,
        (_, ResampleQuality::FastLinear) => 0.5,
        (_, ResampleQuality::StandardSinc32) => 16.0,
        (_, ResampleQuality::HighPrecisionSinc64) => 32.0,
    };

    let mut diagnostics = Vec::new();
    match action {
        ResampleAction::PassThrough => {
            diagnostics.push(SofaDiagnostic {
                code: "SR_EXACT_MATCH".to_string(),
                severity: DiagnosticSeverity::Info,
                message: format!(
                    "SOFA 数据集采样率与宿主工程采样率一致（{} Hz），无需重采样",
                    source_sample_rate_hz
                ),
            });
        }
        ResampleAction::Upsample => {
            diagnostics.push(SofaDiagnostic {
                code: "SR_MISMATCH_UPSAMPLE".to_string(),
                severity: DiagnosticSeverity::Warning,
                message: format!(
                    "检测到采样率不匹配：SOFA {} Hz -> 宿主 {} Hz（比例 {}/{}），已生成升采样计划",
                    source_sample_rate_hz, target_sample_rate_hz, ratio_num, ratio_den
                ),
            });
        }
        ResampleAction::Downsample => {
            let cutoff = match anti_aliasing_cutoff_hz {
                Some(v) => v,
                None => 0.0,
            };
            diagnostics.push(SofaDiagnostic {
                code: "SR_MISMATCH_DOWNSAMPLE".to_string(),
                severity: DiagnosticSeverity::Warning,
                message: format!(
                    "检测到采样率不匹配：SOFA {} Hz -> 宿主 {} Hz（比例 {}/{}），已启用抗混叠降采样计划（截止 {:.0} Hz）",
                    source_sample_rate_hz, target_sample_rate_hz, ratio_num, ratio_den, cutoff
                ),
            });
        }
    }

    if !(0.25..=4.0).contains(&scale_factor) {
        diagnostics.push(SofaDiagnostic {
            code: "SR_EXTREME_RATIO".to_string(),
            severity: DiagnosticSeverity::Critical,
            message: format!(
                "采样率缩放倍率 {:.3} 超出常规推荐区间 [0.25, 4.0]，高频定位精度可能显著下降",
                scale_factor
            ),
        });
    }

    Ok(ResamplePlan {
        source_sample_rate_hz,
        target_sample_rate_hz,
        action,
        ratio_num,
        ratio_den,
        scale_factor,
        source_ir_len,
        target_ir_len,
        delay_scale_factor: scale_factor,
        anti_aliasing_cutoff_hz,
        estimated_group_delay_samples,
        quality,
        diagnostics,
    })
}

pub fn resample_hrir_with_plan(ir: &[f64], plan: &ResamplePlan) -> Result<Vec<f64>, SofaHrtfError> {
    if ir.len() != plan.source_ir_len {
        return Err(SofaHrtfError::InvalidResampleConfig {
            reason: format!(
                "输入脉冲响应长度 {} 与重采样计划源长度 {} 不一致",
                ir.len(),
                plan.source_ir_len
            ),
        });
    }
    if plan.action == ResampleAction::PassThrough {
        return Ok(ir.to_vec());
    }

    let mut output = vec![0.0; plan.target_ir_len];
    let half_taps: isize = match plan.quality {
        ResampleQuality::FastLinear => 1,
        ResampleQuality::StandardSinc32 => 16,
        ResampleQuality::HighPrecisionSinc64 => 32,
    };

    let cutoff_scale = if plan.scale_factor < 1.0 {
        0.9 * plan.scale_factor
    } else {
        1.0
    };

    for (out_idx, slot) in output.iter_mut().enumerate() {
        let src_pos = (out_idx as f64) / plan.scale_factor;
        if plan.quality == ResampleQuality::FastLinear {
            let i0 = src_pos.floor() as isize;
            let frac = src_pos - (i0 as f64);
            let s0 = sample_clamped_zero(ir, i0);
            let s1 = sample_clamped_zero(ir, i0 + 1);
            *slot = s0 * (1.0 - frac) + s1 * frac;
            continue;
        }

        let center = src_pos.floor() as isize;
        let mut acc = 0.0;
        let mut weight_sum = 0.0;
        for offset in (-half_taps + 1)..=half_taps {
            let tap_idx = center + offset;
            if tap_idx < 0 || (tap_idx as usize) >= ir.len() {
                continue;
            }
            let x = src_pos - (tap_idx as f64);
            let win = hann_window(x, half_taps as f64);
            let k = sinc(x * cutoff_scale) * cutoff_scale * win;
            acc += ir[tap_idx as usize] * k;
            weight_sum += k;
        }
        *slot = if weight_sum.abs() > 1e-12 {
            acc / weight_sum
        } else {
            0.0
        };
    }

    Ok(output)
}

pub fn apply_fractional_delay(ir: &[f64], delay_samples: f64) -> Vec<f64> {
    if ir.is_empty() || !delay_samples.is_finite() || delay_samples <= 0.0 {
        return ir.to_vec();
    }
    let mut output = vec![0.0; ir.len()];
    let half_taps: isize = 8;
    for (out_idx, slot) in output.iter_mut().enumerate() {
        let src_pos = (out_idx as f64) - delay_samples;
        if src_pos < -(half_taps as f64) {
            continue;
        }
        let center = src_pos.floor() as isize;
        let mut acc = 0.0;
        for offset in (-half_taps + 1)..=half_taps {
            let tap_idx = center + offset;
            if tap_idx < 0 || (tap_idx as usize) >= ir.len() {
                continue;
            }
            let x = src_pos - (tap_idx as f64);
            let win = hann_window(x, half_taps as f64);
            acc += ir[tap_idx as usize] * sinc(x) * win;
        }
        *slot = acc;
    }
    output
}

pub fn estimate_onset_delay_samples(ir: &[f64], threshold_ratio: f64) -> f64 {
    if ir.is_empty() {
        return 0.0;
    }
    let peak = ir
        .iter()
        .map(|v| v.abs())
        .fold(0.0_f64, |acc, v| if v > acc { v } else { acc });
    if peak <= 1e-12 {
        return 0.0;
    }
    let thresh = peak * threshold_ratio.clamp(0.01, 0.95);
    for (idx, &v) in ir.iter().enumerate() {
        if v.abs() >= thresh {
            if idx == 0 {
                return 0.0;
            }
            let prev = ir[idx - 1].abs();
            let curr = v.abs();
            let denom = (curr - prev).abs();
            let frac = if denom > 1e-12 {
                ((thresh - prev) / denom).clamp(0.0, 1.0)
            } else {
                0.0
            };
            return (idx - 1) as f64 + frac;
        }
    }
    0.0
}

pub fn solve_spherical_barycentric(
    target: [f64; 3],
    a: [f64; 3],
    b: [f64; 3],
    c: [f64; 3],
) -> Option<[f64; 3]> {
    let det_abc = scalar_triple(a, b, c);
    if det_abc.abs() <= 1e-12 {
        return None;
    }
    let w_a = scalar_triple(target, b, c) / det_abc;
    let w_b = scalar_triple(a, target, c) / det_abc;
    let w_c = scalar_triple(a, b, target) / det_abc;

    if w_a < -BARYCENTRIC_EPSILON || w_b < -BARYCENTRIC_EPSILON || w_c < -BARYCENTRIC_EPSILON {
        return None;
    }
    let c_a = w_a.max(0.0);
    let c_b = w_b.max(0.0);
    let c_c = w_c.max(0.0);
    let sum = c_a + c_b + c_c;
    if sum <= 1e-12 {
        return None;
    }
    Some([c_a / sum, c_b / sum, c_c / sum])
}

pub fn spherical_triangle_solid_angle(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    let num = scalar_triple(a, b, c).abs();
    let den = 1.0 + dot3(a, b) + dot3(b, c) + dot3(c, a);
    2.0 * num.atan2(den)
}

pub fn angular_distance_deg(a: [f64; 3], b: [f64; 3]) -> f64 {
    dot3(a, b).clamp(-1.0, 1.0).acos().to_degrees()
}

fn apply_near_field_to_binaural_ir(
    left_ir: &mut [f64],
    right_ir: &mut [f64],
    direction: SphericalDirection,
    comp: &NearFieldCompensation,
    sample_rate_hz: u32,
) {
    for sample in left_ir.iter_mut() {
        *sample *= comp.left_ear_gain_linear;
    }
    for sample in right_ir.iter_mut() {
        *sample *= comp.right_ear_gain_linear;
    }
    let unit = direction.to_unit_vec3();
    if unit[1].abs() <= 0.05 {
        return;
    }
    if unit[1] > 0.0 {
        apply_one_pole_lowpass(
            right_ir,
            comp.contralateral_shadow_cutoff_hz,
            sample_rate_hz,
        );
    } else {
        apply_one_pole_lowpass(left_ir, comp.contralateral_shadow_cutoff_hz, sample_rate_hz);
    }
}

fn apply_one_pole_lowpass(ir: &mut [f64], cutoff_hz: f64, sample_rate_hz: u32) {
    let sr = sample_rate_hz as f64;
    if cutoff_hz >= sr * 0.44 || cutoff_hz <= 20.0 {
        return;
    }
    let omega = 2.0 * PI * cutoff_hz / sr;
    let alpha = (omega / (omega + 1.0)).clamp(0.01, 1.0);
    let mut prev = 0.0;
    for sample in ir.iter_mut() {
        let filtered = prev + alpha * (*sample - prev);
        *sample = filtered;
        prev = filtered;
    }
}

fn build_spherical_triangulation(
    nodes: &BTreeMap<u32, MinPhaseHrirNode>,
    elevation_bands: &BTreeMap<i32, BTreeSet<u32>>,
    north_pole_ids: &BTreeSet<u32>,
    south_pole_ids: &BTreeSet<u32>,
) -> Vec<SphericalTriangle> {
    let mut ring_lists: Vec<Vec<u32>> = Vec::new();
    for ids in elevation_bands.values() {
        let mut ring: Vec<u32> = ids
            .iter()
            .copied()
            .filter(|id| !north_pole_ids.contains(id) && !south_pole_ids.contains(id))
            .collect();
        if ring.is_empty() {
            continue;
        }
        ring.sort_by(|a, b| {
            let az_a = match nodes.get(a) {
                Some(n) => n.direction.azimuth_deg,
                None => 0.0,
            };
            let az_b = match nodes.get(b) {
                Some(n) => n.direction.azimuth_deg,
                None => 0.0,
            };
            az_a.total_cmp(&az_b).then(a.cmp(b))
        });
        ring_lists.push(ring);
    }

    let mut seen: BTreeSet<[u32; 3]> = BTreeSet::new();
    let mut triangles = Vec::new();

    for pair in ring_lists.windows(2) {
        let lo = &pair[0];
        let hi = &pair[1];
        if lo.len() >= 2 && hi.len() >= 2 {
            triangulate_ring_strip(lo, hi, nodes, &mut seen, &mut triangles);
        }
    }

    if let Some(top_ring) = ring_lists.last() {
        if let Some(&pole_id) = north_pole_ids.iter().next() {
            connect_pole_to_ring(pole_id, top_ring, nodes, &mut seen, &mut triangles);
        }
    }
    if let Some(bot_ring) = ring_lists.first() {
        if let Some(&pole_id) = south_pole_ids.iter().next() {
            connect_pole_to_ring(pole_id, bot_ring, nodes, &mut seen, &mut triangles);
        }
    }

    triangles
}

fn triangulate_ring_strip(
    lo: &[u32],
    hi: &[u32],
    nodes: &BTreeMap<u32, MinPhaseHrirNode>,
    seen: &mut BTreeSet<[u32; 3]>,
    out: &mut Vec<SphericalTriangle>,
) {
    let n_lo = lo.len();
    let n_hi = hi.len();
    let mut i = 0usize;
    let mut j = 0usize;
    let mut steps = 0usize;
    let max_steps = n_lo + n_hi;

    while steps < max_steps {
        let a = lo[i % n_lo];
        let a_next = lo[(i + 1) % n_lo];
        let b = hi[j % n_hi];
        let b_next = hi[(j + 1) % n_hi];

        let advance_lo = if i >= n_lo {
            false
        } else if j >= n_hi {
            true
        } else {
            let d_lo = pair_angular_dist(nodes, a_next, b);
            let d_hi = pair_angular_dist(nodes, a, b_next);
            d_lo <= d_hi
        };

        if advance_lo {
            push_triangle_if_valid([a, a_next, b], nodes, seen, out);
            i += 1;
        } else {
            push_triangle_if_valid([a, b_next, b], nodes, seen, out);
            j += 1;
        }
        steps += 1;
    }
}

fn connect_pole_to_ring(
    pole_id: u32,
    ring: &[u32],
    nodes: &BTreeMap<u32, MinPhaseHrirNode>,
    seen: &mut BTreeSet<[u32; 3]>,
    out: &mut Vec<SphericalTriangle>,
) {
    if ring.len() < 2 {
        return;
    }
    for idx in 0..ring.len() {
        let a = ring[idx];
        let b = ring[(idx + 1) % ring.len()];
        push_triangle_if_valid([pole_id, a, b], nodes, seen, out);
    }
}

fn push_triangle_if_valid(
    ids: [u32; 3],
    nodes: &BTreeMap<u32, MinPhaseHrirNode>,
    seen: &mut BTreeSet<[u32; 3]>,
    out: &mut Vec<SphericalTriangle>,
) {
    if ids[0] == ids[1] || ids[1] == ids[2] || ids[0] == ids[2] {
        return;
    }
    let mut key = ids;
    key.sort();
    if !seen.insert(key) {
        return;
    }
    let (Some(n0), Some(n1), Some(n2)) =
        (nodes.get(&ids[0]), nodes.get(&ids[1]), nodes.get(&ids[2]))
    else {
        return;
    };
    let det = scalar_triple(n0.unit_vec, n1.unit_vec, n2.unit_vec);
    if det.abs() <= 1e-9 {
        return;
    }
    let solid_angle_sr = spherical_triangle_solid_angle(n0.unit_vec, n1.unit_vec, n2.unit_vec);
    if solid_angle_sr <= 1e-9 {
        return;
    }
    let centroid_unit = normalize_vec3([
        n0.unit_vec[0] + n1.unit_vec[0] + n2.unit_vec[0],
        n0.unit_vec[1] + n1.unit_vec[1] + n2.unit_vec[1],
        n0.unit_vec[2] + n1.unit_vec[2] + n2.unit_vec[2],
    ]);
    out.push(SphericalTriangle {
        vertex_ids: ids,
        centroid_unit,
        solid_angle_sr,
    });
}

fn pair_angular_dist(nodes: &BTreeMap<u32, MinPhaseHrirNode>, a: u32, b: u32) -> f64 {
    match (nodes.get(&a), nodes.get(&b)) {
        (Some(na), Some(nb)) => angular_distance_deg(na.unit_vec, nb.unit_vec),
        _ => 180.0,
    }
}

fn compute_blended_error(
    nodes: &BTreeMap<u32, MinPhaseHrirNode>,
    target: [f64; 3],
    ids: [u32; 3],
    w: [f64; 3],
) -> f64 {
    let (Some(n0), Some(n1), Some(n2)) =
        (nodes.get(&ids[0]), nodes.get(&ids[1]), nodes.get(&ids[2]))
    else {
        return 180.0;
    };
    let blended = normalize_vec3([
        w[0] * n0.unit_vec[0] + w[1] * n1.unit_vec[0] + w[2] * n2.unit_vec[0],
        w[0] * n0.unit_vec[1] + w[1] * n1.unit_vec[1] + w[2] * n2.unit_vec[1],
        w[0] * n0.unit_vec[2] + w[1] * n1.unit_vec[2] + w[2] * n2.unit_vec[2],
    ]);
    angular_distance_deg(target, blended)
}

fn quantize_elevation_band(elevation_deg: f64) -> i32 {
    (elevation_deg * 2.0).round() as i32
}

fn normalize_azimuth_deg(deg: f64) -> f64 {
    let m = deg.rem_euclid(360.0);
    if (m - 360.0).abs() < 1e-12 { 0.0 } else { m }
}

fn dot3(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn cross3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [
        a[1] * b[2] - a[2] * b[1],
        a[2] * b[0] - a[0] * b[2],
        a[0] * b[1] - a[1] * b[0],
    ]
}

fn scalar_triple(a: [f64; 3], b: [f64; 3], c: [f64; 3]) -> f64 {
    dot3(a, cross3(b, c))
}

fn normalize_vec3(v: [f64; 3]) -> [f64; 3] {
    let norm = dot3(v, v).sqrt();
    if norm <= 1e-12 {
        [1.0, 0.0, 0.0]
    } else {
        [v[0] / norm, v[1] / norm, v[2] / norm]
    }
}

fn euclidean_dist3(a: [f64; 3], b: [f64; 3]) -> f64 {
    let dx = a[0] - b[0];
    let dy = a[1] - b[1];
    let dz = a[2] - b[2];
    (dx * dx + dy * dy + dz * dz).sqrt()
}

fn smoothstep(t: f64) -> f64 {
    let x = t.clamp(0.0, 1.0);
    x * x * (3.0 - 2.0 * x)
}

fn db_to_linear(db: f64) -> f64 {
    10.0_f64.powf(db / 20.0)
}

fn linear_to_db(linear: f64) -> f64 {
    20.0 * linear.max(1e-12).log10()
}

fn gcd_u32(mut a: u32, mut b: u32) -> u32 {
    while b != 0 {
        let r = a % b;
        a = b;
        b = r;
    }
    a.max(1)
}

fn sinc(x: f64) -> f64 {
    if x.abs() < 1e-9 {
        1.0
    } else {
        let px = PI * x;
        px.sin() / px
    }
}

fn hann_window(x: f64, half_width: f64) -> f64 {
    if x.abs() >= half_width {
        0.0
    } else {
        0.5 * (1.0 + (PI * x / half_width).cos())
    }
}

fn sample_clamped_zero(ir: &[f64], idx: isize) -> f64 {
    if idx < 0 || (idx as usize) >= ir.len() {
        0.0
    } else {
        ir[idx as usize]
    }
}

#[cfg(test)]
mod tests;
