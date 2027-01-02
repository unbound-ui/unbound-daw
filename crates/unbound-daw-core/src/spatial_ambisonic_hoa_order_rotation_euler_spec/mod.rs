use core::f64::consts::PI;
use core::fmt;
use std::collections::{BTreeMap, BTreeSet};

const MIN_HOA_ORDER: u8 = 1;
const MAX_HOA_ORDER: u8 = 5;
const MAX_RE_ANGLE_CONSTANT_DEG: f64 = 137.9;
const MAX_RE_ORDER_OFFSET: f64 = 1.51;
const DEFAULT_EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HoaSpecError {
    InvalidOrder {
        order: u8,
    },
    InvalidDegreeOrder {
        degree: u8,
        signed_order: i8,
    },
    InvalidAcnIndex {
        acn: usize,
        max_channels: usize,
    },
    InvalidSignalLength {
        expected: usize,
        actual: usize,
    },
    NonFiniteValue {
        field: &'static str,
    },
    InvalidSpeakerId {
        reason: &'static str,
    },
    DuplicateSpeakerId {
        id: String,
    },
    InsufficientSpeakers {
        required: usize,
        actual: usize,
    },
    MatrixDimensionMismatch {
        expected_rows: usize,
        expected_cols: usize,
        actual_rows: usize,
        actual_cols: usize,
    },
    SingularMatrix {
        pivot: usize,
    },
    EmptyVirtualGrid,
}

impl fmt::Display for HoaSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidOrder { order } => {
                write!(f, "不支持的 Ambisonics 阶数：{order}，仅支持 1 至 5 阶")
            }
            Self::InvalidDegreeOrder {
                degree,
                signed_order,
            } => {
                write!(
                    f,
                    "无效的球谐度与阶组合：degree={degree}, signed_order={signed_order}"
                )
            }
            Self::InvalidAcnIndex { acn, max_channels } => {
                write!(
                    f,
                    "ACN 通道索引越界：{acn}，当前阶数总通道数为 {max_channels}"
                )
            }
            Self::InvalidSignalLength { expected, actual } => {
                write!(f, "信号向量长度不匹配：期望 {expected}，实际 {actual}")
            }
            Self::NonFiniteValue { field } => {
                write!(f, "字段 {field} 包含非有限数值（NaN 或无穷大）")
            }
            Self::InvalidSpeakerId { reason } => {
                write!(f, "扬声器标识无效：{reason}")
            }
            Self::DuplicateSpeakerId { id } => {
                write!(f, "检测到重复的扬声器标识：{id}")
            }
            Self::InsufficientSpeakers { required, actual } => {
                write!(
                    f,
                    "扬声器数量不足：至少需要 {required} 个，实际 {actual} 个"
                )
            }
            Self::MatrixDimensionMismatch {
                expected_rows,
                expected_cols,
                actual_rows,
                actual_cols,
            } => {
                write!(
                    f,
                    "解码矩阵维度不匹配：期望 {expected_rows}x{expected_cols}，实际 {actual_rows}x{actual_cols}"
                )
            }
            Self::SingularMatrix { pivot } => {
                write!(f, "矩阵奇异或接近奇异，主元位置：{pivot}")
            }
            Self::EmptyVirtualGrid => {
                write!(f, "AllRAD 虚拟球面采样网格不能为空")
            }
        }
    }
}

impl std::error::Error for HoaSpecError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AmbisonicOrder {
    First = 1,
    Second = 2,
    Third = 3,
    Fourth = 4,
    Fifth = 5,
}

impl AmbisonicOrder {
    pub fn from_u8(order: u8) -> Result<Self, HoaSpecError> {
        match order {
            1 => Ok(Self::First),
            2 => Ok(Self::Second),
            3 => Ok(Self::Third),
            4 => Ok(Self::Fourth),
            5 => Ok(Self::Fifth),
            _ => Err(HoaSpecError::InvalidOrder { order }),
        }
    }

    pub fn as_u8(self) -> u8 {
        self as u8
    }

    pub fn channel_count(self) -> usize {
        let n = usize::from(self.as_u8()) + 1;
        n * n
    }

    pub fn per_order_channel_count(degree: u8) -> usize {
        2 * usize::from(degree) + 1
    }

    pub fn is_supported(order: u8) -> bool {
        (MIN_HOA_ORDER..=MAX_HOA_ORDER).contains(&order)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct AcnChannel {
    pub acn: usize,
    pub degree: u8,
    pub signed_order: i8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NormalizationScheme {
    Sn3d,
    N3d,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EulerRotationSequence {
    Zyx,
    Xyz,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerAnglesDeg {
    pub yaw_deg: f64,
    pub pitch_deg: f64,
    pub roll_deg: f64,
}

impl EulerAnglesDeg {
    pub fn new(yaw_deg: f64, pitch_deg: f64, roll_deg: f64) -> Result<Self, HoaSpecError> {
        ensure_finite(yaw_deg, "yaw_deg")?;
        ensure_finite(pitch_deg, "pitch_deg")?;
        ensure_finite(roll_deg, "roll_deg")?;
        Ok(Self {
            yaw_deg,
            pitch_deg,
            roll_deg,
        })
    }

    pub fn to_radians(self) -> EulerAnglesRad {
        EulerAnglesRad {
            yaw_rad: self.yaw_deg.to_radians(),
            pitch_rad: self.pitch_deg.to_radians(),
            roll_rad: self.roll_deg.to_radians(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EulerAnglesRad {
    pub yaw_rad: f64,
    pub pitch_rad: f64,
    pub roll_rad: f64,
}

impl EulerAnglesRad {
    pub fn new(yaw_rad: f64, pitch_rad: f64, roll_rad: f64) -> Result<Self, HoaSpecError> {
        ensure_finite(yaw_rad, "yaw_rad")?;
        ensure_finite(pitch_rad, "pitch_rad")?;
        ensure_finite(roll_rad, "roll_rad")?;
        Ok(Self {
            yaw_rad,
            pitch_rad,
            roll_rad,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DecoderWeighting {
    Basic,
    MaxRe,
    InPhase,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerNode {
    pub id: String,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
}

impl SpeakerNode {
    pub fn new(
        id: impl Into<String>,
        azimuth_deg: f64,
        elevation_deg: f64,
    ) -> Result<Self, HoaSpecError> {
        let id = id.into();
        if id.trim().is_empty() {
            return Err(HoaSpecError::InvalidSpeakerId {
                reason: "标识不能为空或全空白",
            });
        }
        ensure_finite(azimuth_deg, "azimuth_deg")?;
        ensure_finite(elevation_deg, "elevation_deg")?;
        Ok(Self {
            id,
            azimuth_deg,
            elevation_deg,
        })
    }

    pub fn unit_vector(&self) -> [f64; 3] {
        spherical_to_cartesian(
            self.azimuth_deg.to_radians(),
            self.elevation_deg.to_radians(),
        )
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerLayout {
    pub speakers: Vec<SpeakerNode>,
    pub id_to_index: BTreeMap<String, usize>,
}

impl SpeakerLayout {
    pub fn from_speakers(speakers: Vec<SpeakerNode>) -> Result<Self, HoaSpecError> {
        let mut id_to_index = BTreeMap::new();
        for (idx, speaker) in speakers.iter().enumerate() {
            if speaker.id.trim().is_empty() {
                return Err(HoaSpecError::InvalidSpeakerId {
                    reason: "标识不能为空或全空白",
                });
            }
            ensure_finite(speaker.azimuth_deg, "azimuth_deg")?;
            ensure_finite(speaker.elevation_deg, "elevation_deg")?;
            if id_to_index.insert(speaker.id.clone(), idx).is_some() {
                return Err(HoaSpecError::DuplicateSpeakerId {
                    id: speaker.id.clone(),
                });
            }
        }
        Ok(Self {
            speakers,
            id_to_index,
        })
    }

    pub fn len(&self) -> usize {
        self.speakers.len()
    }

    pub fn is_empty(&self) -> bool {
        self.speakers.is_empty()
    }

    pub fn index_of(&self, id: &str) -> Option<usize> {
        self.id_to_index.get(id).copied()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct HoaRotationMatrix {
    pub order: AmbisonicOrder,
    pub blocks: Vec<Vec<f64>>,
}

impl HoaRotationMatrix {
    pub fn from_euler_deg(
        order: AmbisonicOrder,
        angles: EulerAnglesDeg,
        sequence: EulerRotationSequence,
    ) -> Result<Self, HoaSpecError> {
        Self::from_euler_rad(order, angles.to_radians(), sequence)
    }

    pub fn from_euler_rad(
        order: AmbisonicOrder,
        angles: EulerAnglesRad,
        sequence: EulerRotationSequence,
    ) -> Result<Self, HoaSpecError> {
        ensure_finite(angles.yaw_rad, "yaw_rad")?;
        ensure_finite(angles.pitch_rad, "pitch_rad")?;
        ensure_finite(angles.roll_rad, "roll_rad")?;
        let r_xyz = build_cartesian_rotation_matrix(angles, sequence);
        Ok(Self::from_cartesian_matrix(order, r_xyz))
    }

    pub fn from_cartesian_matrix(order: AmbisonicOrder, r_xyz: [[f64; 3]; 3]) -> Self {
        let max_l = usize::from(order.as_u8());
        let mut blocks: Vec<Vec<f64>> = Vec::with_capacity(max_l + 1);
        blocks.push(vec![1.0]);

        let r1 = [
            r_xyz[1][1],
            r_xyz[1][2],
            r_xyz[1][0],
            r_xyz[2][1],
            r_xyz[2][2],
            r_xyz[2][0],
            r_xyz[0][1],
            r_xyz[0][2],
            r_xyz[0][0],
        ];
        blocks.push(r1.to_vec());

        for l in 2..=max_l {
            let dim = 2 * l + 1;
            let mut block = vec![0.0; dim * dim];
            let l_i = l as isize;
            let prev = &blocks[l - 1];
            let prev_dim = 2 * l - 1;
            let r1_ref = &blocks[1];

            for m in -l_i..=l_i {
                for n in -l_i..=l_i {
                    let row = (m + l_i) as usize;
                    let col = (n + l_i) as usize;
                    let val = compute_ir_entry(l_i, m, n, prev, prev_dim, r1_ref);
                    block[row * dim + col] = val;
                }
            }
            blocks.push(block);
        }

        Self { order, blocks }
    }

    pub fn block_entry(&self, degree: usize, row: usize, col: usize) -> Option<f64> {
        let dim = 2 * degree + 1;
        self.blocks
            .get(degree)
            .and_then(|block| block.get(row * dim + col).copied())
    }

    pub fn multiply_vec(&self, input: &[f64]) -> Result<Vec<f64>, HoaSpecError> {
        let expected = self.order.channel_count();
        if input.len() != expected {
            return Err(HoaSpecError::InvalidSignalLength {
                expected,
                actual: input.len(),
            });
        }
        let mut out = vec![0.0; expected];
        let mut offset = 0usize;
        for (l, block) in self.blocks.iter().enumerate() {
            let dim = 2 * l + 1;
            for r in 0..dim {
                let mut acc = 0.0;
                for c in 0..dim {
                    acc += block[r * dim + c] * input[offset + c];
                }
                out[offset + r] = acc;
            }
            offset += dim;
        }
        Ok(out)
    }

    pub fn transpose(&self) -> Self {
        let mut blocks = Vec::with_capacity(self.blocks.len());
        for (l, block) in self.blocks.iter().enumerate() {
            let dim = 2 * l + 1;
            let mut t = vec![0.0; dim * dim];
            for r in 0..dim {
                for c in 0..dim {
                    t[c * dim + r] = block[r * dim + c];
                }
            }
            blocks.push(t);
        }
        Self {
            order: self.order,
            blocks,
        }
    }

    pub fn max_orthogonality_error(&self) -> f64 {
        let mut max_err = 0.0_f64;
        for (l, block) in self.blocks.iter().enumerate() {
            let dim = 2 * l + 1;
            for i in 0..dim {
                for j in 0..dim {
                    let mut dot = 0.0;
                    for k in 0..dim {
                        dot += block[k * dim + i] * block[k * dim + j];
                    }
                    let target = if i == j { 1.0 } else { 0.0 };
                    let err = (dot - target).abs();
                    if err > max_err {
                        max_err = err;
                    }
                }
            }
        }
        max_err
    }

    pub fn to_full_matrix(&self) -> Vec<Vec<f64>> {
        let total = self.order.channel_count();
        let mut full = vec![vec![0.0; total]; total];
        let mut offset = 0usize;
        for (l, block) in self.blocks.iter().enumerate() {
            let dim = 2 * l + 1;
            for r in 0..dim {
                for c in 0..dim {
                    full[offset + r][offset + c] = block[r * dim + c];
                }
            }
            offset += dim;
        }
        full
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EnergyVectorResult {
    pub vector: [f64; 3],
    pub magnitude: f64,
    pub velocity_vector: [f64; 3],
    pub velocity_magnitude: f64,
    pub angular_error_deg: f64,
    pub energy: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AllRadValidationReport {
    pub is_valid: bool,
    pub speaker_count: usize,
    pub channel_count: usize,
    pub mean_energy_error: f64,
    pub max_energy_error: f64,
    pub mean_re_magnitude: f64,
    pub min_re_magnitude: f64,
    pub max_angular_error_deg: f64,
    pub max_abs_gain: f64,
    pub active_acn_count: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AllRadDecoderSpec {
    pub order: AmbisonicOrder,
    pub weighting: DecoderWeighting,
    pub layout: SpeakerLayout,
    pub matrix: Vec<Vec<f64>>,
    pub active_acn_set: BTreeSet<usize>,
}

impl AllRadDecoderSpec {
    pub fn build_mode_matching(
        order: AmbisonicOrder,
        weighting: DecoderWeighting,
        layout: SpeakerLayout,
    ) -> Result<Self, HoaSpecError> {
        let channels = order.channel_count();
        let speakers = layout.len();
        if speakers < channels {
            return Err(HoaSpecError::InsufficientSpeakers {
                required: channels,
                actual: speakers,
            });
        }

        let mut enc = vec![vec![0.0; channels]; speakers];
        for (s_idx, spk) in layout.speakers.iter().enumerate() {
            let basis = evaluate_sh_basis_sn3d(
                order,
                spk.azimuth_deg.to_radians(),
                spk.elevation_deg.to_radians(),
            )?;
            enc[s_idx] = basis;
        }

        let mut ata = vec![vec![0.0; channels]; channels];
        for i in 0..channels {
            for j in 0..channels {
                let mut sum = 0.0;
                for s_idx in 0..speakers {
                    sum += enc[s_idx][i] * enc[s_idx][j];
                }
                ata[i][j] = sum;
            }
        }

        let ata_inv = invert_square_matrix(&ata)?;
        let weights = expand_channel_weights(order, weighting);

        let mut matrix = vec![vec![0.0; channels]; speakers];
        let mut active_acn_set = BTreeSet::new();

        for s_idx in 0..speakers {
            for c_idx in 0..channels {
                let mut sum = 0.0;
                for k in 0..channels {
                    sum += enc[s_idx][k] * ata_inv[k][c_idx];
                }
                let val = sum * weights[c_idx];
                matrix[s_idx][c_idx] = val;
                if val.abs() > DEFAULT_EPSILON {
                    active_acn_set.insert(c_idx);
                }
            }
        }

        Ok(Self {
            order,
            weighting,
            layout,
            matrix,
            active_acn_set,
        })
    }

    pub fn from_raw_matrix(
        order: AmbisonicOrder,
        weighting: DecoderWeighting,
        layout: SpeakerLayout,
        matrix: Vec<Vec<f64>>,
    ) -> Result<Self, HoaSpecError> {
        let expected_rows = layout.len();
        let expected_cols = order.channel_count();
        if matrix.len() != expected_rows {
            return Err(HoaSpecError::MatrixDimensionMismatch {
                expected_rows,
                expected_cols,
                actual_rows: matrix.len(),
                actual_cols: matrix.first().map_or(0, Vec::len),
            });
        }
        let mut active_acn_set = BTreeSet::new();
        for row in &matrix {
            if row.len() != expected_cols {
                return Err(HoaSpecError::MatrixDimensionMismatch {
                    expected_rows,
                    expected_cols,
                    actual_rows: matrix.len(),
                    actual_cols: row.len(),
                });
            }
            for (c_idx, &val) in row.iter().enumerate() {
                ensure_finite(val, "decoder_matrix_entry")?;
                if val.abs() > DEFAULT_EPSILON {
                    active_acn_set.insert(c_idx);
                }
            }
        }
        Ok(Self {
            order,
            weighting,
            layout,
            matrix,
            active_acn_set,
        })
    }

    pub fn decode(&self, acn_signal: &[f64]) -> Result<Vec<f64>, HoaSpecError> {
        let expected = self.order.channel_count();
        if acn_signal.len() != expected {
            return Err(HoaSpecError::InvalidSignalLength {
                expected,
                actual: acn_signal.len(),
            });
        }
        let mut gains = vec![0.0; self.layout.len()];
        for (s_idx, row) in self.matrix.iter().enumerate() {
            let mut sum = 0.0;
            for c_idx in 0..expected {
                sum += row[c_idx] * acn_signal[c_idx];
            }
            gains[s_idx] = sum;
        }
        Ok(gains)
    }

    pub fn evaluate_energy_vector(
        &self,
        azimuth_deg: f64,
        elevation_deg: f64,
    ) -> Result<EnergyVectorResult, HoaSpecError> {
        ensure_finite(azimuth_deg, "azimuth_deg")?;
        ensure_finite(elevation_deg, "elevation_deg")?;
        let az_rad = azimuth_deg.to_radians();
        let el_rad = elevation_deg.to_radians();
        let sh = evaluate_sh_basis_sn3d(self.order, az_rad, el_rad)?;
        let speaker_gains = self.decode(&sh)?;

        let mut pressure = 0.0;
        let mut energy = 0.0;
        let mut rv = [0.0_f64; 3];
        let mut re = [0.0_f64; 3];

        for (spk, &g) in self.layout.speakers.iter().zip(speaker_gains.iter()) {
            let dir = spk.unit_vector();
            let g2 = g * g;
            pressure += g;
            energy += g2;
            rv[0] += g * dir[0];
            rv[1] += g * dir[1];
            rv[2] += g * dir[2];
            re[0] += g2 * dir[0];
            re[1] += g2 * dir[1];
            re[2] += g2 * dir[2];
        }

        let velocity_vector = if pressure.abs() > DEFAULT_EPSILON {
            [rv[0] / pressure, rv[1] / pressure, rv[2] / pressure]
        } else {
            [0.0, 0.0, 0.0]
        };
        let energy_vector = if energy > DEFAULT_EPSILON {
            [re[0] / energy, re[1] / energy, re[2] / energy]
        } else {
            [0.0, 0.0, 0.0]
        };

        let velocity_magnitude = vec3_norm(velocity_vector);
        let magnitude = vec3_norm(energy_vector);
        let target = spherical_to_cartesian(az_rad, el_rad);
        let angular_error_deg = if magnitude > DEFAULT_EPSILON {
            let dot = (vec3_dot(energy_vector, target) / magnitude).clamp(-1.0, 1.0);
            dot.acos().to_degrees()
        } else {
            180.0
        };

        Ok(EnergyVectorResult {
            vector: energy_vector,
            magnitude,
            velocity_vector,
            velocity_magnitude,
            angular_error_deg,
            energy,
        })
    }

    pub fn validate_on_grid(
        &self,
        virtual_grid_deg: &[(f64, f64)],
        energy_tolerance: f64,
        min_re_threshold: f64,
        max_angular_error_threshold_deg: f64,
    ) -> Result<AllRadValidationReport, HoaSpecError> {
        if virtual_grid_deg.is_empty() {
            return Err(HoaSpecError::EmptyVirtualGrid);
        }
        ensure_finite(energy_tolerance, "energy_tolerance")?;
        ensure_finite(min_re_threshold, "min_re_threshold")?;
        ensure_finite(
            max_angular_error_threshold_deg,
            "max_angular_error_threshold_deg",
        )?;

        let mut energies = Vec::with_capacity(virtual_grid_deg.len());
        let mut re_mags = Vec::with_capacity(virtual_grid_deg.len());
        let mut max_ang_err = 0.0_f64;

        for &(az_deg, el_deg) in virtual_grid_deg {
            let res = self.evaluate_energy_vector(az_deg, el_deg)?;
            energies.push(res.energy);
            re_mags.push(res.magnitude);
            if res.angular_error_deg > max_ang_err {
                max_ang_err = res.angular_error_deg;
            }
        }

        let mean_energy = energies.iter().sum::<f64>() / energies.len() as f64;
        let mut sum_err = 0.0;
        let mut max_err = 0.0_f64;
        for &e in &energies {
            let err = if mean_energy > DEFAULT_EPSILON {
                (e - mean_energy).abs() / mean_energy
            } else {
                1.0
            };
            sum_err += err;
            if err > max_err {
                max_err = err;
            }
        }
        let mean_energy_error = sum_err / energies.len() as f64;
        let mean_re_magnitude = re_mags.iter().sum::<f64>() / re_mags.len() as f64;
        let min_re_magnitude = re_mags.iter().copied().fold(f64::INFINITY, f64::min);

        let mut max_abs_gain = 0.0_f64;
        for row in &self.matrix {
            for &v in row {
                let av = v.abs();
                if av > max_abs_gain {
                    max_abs_gain = av;
                }
            }
        }

        let is_valid = mean_energy_error <= energy_tolerance
            && min_re_magnitude >= min_re_threshold
            && max_ang_err <= max_angular_error_threshold_deg
            && mean_energy > DEFAULT_EPSILON;

        Ok(AllRadValidationReport {
            is_valid,
            speaker_count: self.layout.len(),
            channel_count: self.order.channel_count(),
            mean_energy_error,
            max_energy_error: max_err,
            mean_re_magnitude,
            min_re_magnitude,
            max_angular_error_deg: max_ang_err,
            max_abs_gain,
            active_acn_count: self.active_acn_set.len(),
        })
    }
}

pub fn acn_from_degree_order(degree: u8, signed_order: i8) -> Result<usize, HoaSpecError> {
    if degree > MAX_HOA_ORDER {
        return Err(HoaSpecError::InvalidDegreeOrder {
            degree,
            signed_order,
        });
    }
    let abs_m = signed_order.unsigned_abs();
    if abs_m > degree {
        return Err(HoaSpecError::InvalidDegreeOrder {
            degree,
            signed_order,
        });
    }
    let l = isize::from(degree);
    let m = isize::from(signed_order);
    Ok((l * l + l + m) as usize)
}

pub fn degree_order_from_acn(
    order: AmbisonicOrder,
    acn: usize,
) -> Result<AcnChannel, HoaSpecError> {
    let max_channels = order.channel_count();
    if acn >= max_channels {
        return Err(HoaSpecError::InvalidAcnIndex { acn, max_channels });
    }
    let degree_usize = (acn as f64).sqrt().floor() as usize;
    let l = degree_usize as isize;
    let m = acn as isize - l * l - l;
    Ok(AcnChannel {
        acn,
        degree: degree_usize as u8,
        signed_order: m as i8,
    })
}

pub fn build_acn_channel_table(order: AmbisonicOrder) -> Vec<AcnChannel> {
    let count = order.channel_count();
    let mut table = Vec::with_capacity(count);
    for l in 0..=order.as_u8() {
        let l_i = l as i8;
        for m in -l_i..=l_i {
            let acn = usize::from(l) * usize::from(l) + usize::from(l);
            let acn = (acn as isize + isize::from(m)) as usize;
            table.push(AcnChannel {
                acn,
                degree: l,
                signed_order: m,
            });
        }
    }
    table
}

pub fn sn3d_normalization_factor(degree: u8, signed_order: i8) -> Result<f64, HoaSpecError> {
    let _ = acn_from_degree_order(degree, signed_order)?;
    let abs_m = usize::from(signed_order.unsigned_abs());
    let l = usize::from(degree);
    if abs_m == 0 {
        return Ok(1.0);
    }
    let num = factorial_f64(l - abs_m);
    let den = factorial_f64(l + abs_m);
    Ok((2.0 * num / den).sqrt())
}

pub fn normalization_conversion_factor(
    degree: u8,
    from: NormalizationScheme,
    to: NormalizationScheme,
) -> Result<f64, HoaSpecError> {
    if degree > MAX_HOA_ORDER {
        return Err(HoaSpecError::InvalidOrder { order: degree });
    }
    let n3d_scale = (2.0 * f64::from(degree) + 1.0).sqrt();
    match (from, to) {
        (NormalizationScheme::Sn3d, NormalizationScheme::Sn3d)
        | (NormalizationScheme::N3d, NormalizationScheme::N3d) => Ok(1.0),
        (NormalizationScheme::Sn3d, NormalizationScheme::N3d) => Ok(n3d_scale),
        (NormalizationScheme::N3d, NormalizationScheme::Sn3d) => Ok(1.0 / n3d_scale),
    }
}

pub fn evaluate_sh_basis_sn3d(
    order: AmbisonicOrder,
    azimuth_rad: f64,
    elevation_rad: f64,
) -> Result<Vec<f64>, HoaSpecError> {
    ensure_finite(azimuth_rad, "azimuth_rad")?;
    ensure_finite(elevation_rad, "elevation_rad")?;
    let max_l = usize::from(order.as_u8());
    let sin_el = elevation_rad.sin();
    let mut values = vec![0.0; order.channel_count()];

    for l in 0..=max_l {
        for m in 0..=l {
            let p_lm = associated_legendre_unsigned(l, m, sin_el);
            let norm = sn3d_normalization_factor(l as u8, m as i8)?;
            if m == 0 {
                let acn = l * l + l;
                values[acn] = norm * p_lm;
            } else {
                let angle = m as f64 * azimuth_rad;
                let acn_pos = l * l + l + m;
                let acn_neg = l * l + l - m;
                values[acn_pos] = norm * p_lm * angle.cos();
                values[acn_neg] = norm * p_lm * angle.sin();
            }
        }
    }
    Ok(values)
}

pub fn compute_weighting_gains(order: AmbisonicOrder, weighting: DecoderWeighting) -> Vec<f64> {
    let n_order = usize::from(order.as_u8());
    let mut gains = Vec::with_capacity(n_order + 1);
    match weighting {
        DecoderWeighting::Basic => {
            gains.resize(n_order + 1, 1.0);
        }
        DecoderWeighting::MaxRe => {
            let theta_deg = MAX_RE_ANGLE_CONSTANT_DEG / (n_order as f64 + MAX_RE_ORDER_OFFSET);
            let x = theta_deg.to_radians().cos();
            for n in 0..=n_order {
                gains.push(legendre_polynomial(n, x));
            }
        }
        DecoderWeighting::InPhase => {
            let n_fact = factorial_f64(n_order);
            let n_fact_sq = n_fact * n_fact;
            for n in 0..=n_order {
                let denom = factorial_f64(n_order + n) * factorial_f64(n_order - n);
                gains.push(n_fact_sq / denom);
            }
        }
    }
    gains
}

pub fn expand_channel_weights(order: AmbisonicOrder, weighting: DecoderWeighting) -> Vec<f64> {
    let per_degree = compute_weighting_gains(order, weighting);
    let mut expanded = Vec::with_capacity(order.channel_count());
    for (degree, &gain) in per_degree.iter().enumerate() {
        let count = 2 * degree + 1;
        for _ in 0..count {
            expanded.push(gain);
        }
    }
    expanded
}

pub fn generate_virtual_sphere_directions(
    azimuth_steps: usize,
    elevation_rings: usize,
) -> Vec<(f64, f64)> {
    let az_n = azimuth_steps.max(4);
    let el_n = elevation_rings.max(1);
    let mut grid = Vec::with_capacity(az_n * el_n + 2);
    grid.push((0.0, 90.0));
    grid.push((0.0, -90.0));
    for r in 1..=el_n {
        let frac = r as f64 / (el_n as f64 + 1.0);
        let el_deg = 90.0 - 180.0 * frac;
        let offset = if r % 2 == 0 { 180.0 / az_n as f64 } else { 0.0 };
        for k in 0..az_n {
            let mut az_deg = (360.0 * k as f64 / az_n as f64) + offset;
            if az_deg >= 180.0 {
                az_deg -= 360.0;
            }
            grid.push((az_deg, el_deg));
        }
    }
    grid
}

fn ensure_finite(value: f64, field: &'static str) -> Result<(), HoaSpecError> {
    if value.is_finite() {
        Ok(())
    } else {
        Err(HoaSpecError::NonFiniteValue { field })
    }
}

fn factorial_f64(n: usize) -> f64 {
    let mut acc = 1.0_f64;
    for k in 2..=n {
        acc *= k as f64;
    }
    acc
}

fn legendre_polynomial(degree: usize, x: f64) -> f64 {
    if degree == 0 {
        return 1.0;
    }
    if degree == 1 {
        return x;
    }
    let mut p_prev2 = 1.0;
    let mut p_prev1 = x;
    for n in 2..=degree {
        let n_f = n as f64;
        let p_curr = ((2.0 * n_f - 1.0) * x * p_prev1 - (n_f - 1.0) * p_prev2) / n_f;
        p_prev2 = p_prev1;
        p_prev1 = p_curr;
    }
    p_prev1
}

fn associated_legendre_unsigned(degree: usize, abs_order: usize, x: f64) -> f64 {
    let mut p_mm = 1.0;
    if abs_order > 0 {
        let somx2 = (1.0 - x * x).max(0.0).sqrt();
        let mut fact = 1.0;
        for _ in 1..=abs_order {
            p_mm *= fact * somx2;
            fact += 2.0;
        }
    }
    if degree == abs_order {
        return p_mm;
    }
    let mut p_mmp1 = x * (2.0 * abs_order as f64 + 1.0) * p_mm;
    if degree == abs_order + 1 {
        return p_mmp1;
    }
    let mut p_ll = 0.0;
    for ll in (abs_order + 2)..=degree {
        let ll_f = ll as f64;
        let m_f = abs_order as f64;
        p_ll = ((2.0 * ll_f - 1.0) * x * p_mmp1 - (ll_f + m_f - 1.0) * p_mm) / (ll_f - m_f);
        p_mm = p_mmp1;
        p_mmp1 = p_ll;
    }
    p_ll
}

fn spherical_to_cartesian(azimuth_rad: f64, elevation_rad: f64) -> [f64; 3] {
    let cos_el = elevation_rad.cos();
    [
        cos_el * azimuth_rad.cos(),
        cos_el * azimuth_rad.sin(),
        elevation_rad.sin(),
    ]
}

fn vec3_dot(a: [f64; 3], b: [f64; 3]) -> f64 {
    a[0] * b[0] + a[1] * b[1] + a[2] * b[2]
}

fn vec3_norm(v: [f64; 3]) -> f64 {
    vec3_dot(v, v).sqrt()
}

fn mat3_mul(a: [[f64; 3]; 3], b: [[f64; 3]; 3]) -> [[f64; 3]; 3] {
    let mut c = [[0.0; 3]; 3];
    for i in 0..3 {
        for j in 0..3 {
            c[i][j] = a[i][0] * b[0][j] + a[i][1] * b[1][j] + a[i][2] * b[2][j];
        }
    }
    c
}

fn build_cartesian_rotation_matrix(
    angles: EulerAnglesRad,
    sequence: EulerRotationSequence,
) -> [[f64; 3]; 3] {
    let (sy, cy) = angles.yaw_rad.sin_cos();
    let (sp, cp) = angles.pitch_rad.sin_cos();
    let (sr, cr) = angles.roll_rad.sin_cos();

    let rz = [[cy, -sy, 0.0], [sy, cy, 0.0], [0.0, 0.0, 1.0]];
    let ry = [[cp, 0.0, sp], [0.0, 1.0, 0.0], [-sp, 0.0, cp]];
    let rx = [[1.0, 0.0, 0.0], [0.0, cr, -sr], [0.0, sr, cr]];

    match sequence {
        EulerRotationSequence::Zyx => mat3_mul(rz, mat3_mul(ry, rx)),
        EulerRotationSequence::Xyz => mat3_mul(rx, mat3_mul(ry, rz)),
    }
}

fn kronecker_delta(a: isize, b: isize) -> f64 {
    if a == b { 1.0 } else { 0.0 }
}

fn r1_at(r1: &[f64], m: isize, n: isize) -> f64 {
    let row = (m + 1) as usize;
    let col = (n + 1) as usize;
    r1[row * 3 + col]
}

fn r_prev_at(prev: &[f64], prev_dim: usize, l_prev: isize, m: isize, n: isize) -> f64 {
    if m.abs() > l_prev || n.abs() > l_prev {
        return 0.0;
    }
    let row = (m + l_prev) as usize;
    let col = (n + l_prev) as usize;
    prev[row * prev_dim + col]
}

fn p_coeff(
    i: isize,
    l: isize,
    a: isize,
    b: isize,
    prev: &[f64],
    prev_dim: usize,
    r1: &[f64],
) -> f64 {
    let l_prev = l - 1;
    if b == l {
        r1_at(r1, i, 1) * r_prev_at(prev, prev_dim, l_prev, a, l_prev)
            - r1_at(r1, i, -1) * r_prev_at(prev, prev_dim, l_prev, a, -l_prev)
    } else if b == -l {
        r1_at(r1, i, 1) * r_prev_at(prev, prev_dim, l_prev, a, -l_prev)
            + r1_at(r1, i, -1) * r_prev_at(prev, prev_dim, l_prev, a, l_prev)
    } else {
        r1_at(r1, i, 0) * r_prev_at(prev, prev_dim, l_prev, a, b)
    }
}

fn u_coeff(l: isize, m: isize, n: isize, prev: &[f64], prev_dim: usize, r1: &[f64]) -> f64 {
    p_coeff(0, l, m, n, prev, prev_dim, r1)
}

fn v_coeff(l: isize, m: isize, n: isize, prev: &[f64], prev_dim: usize, r1: &[f64]) -> f64 {
    if m == 0 {
        let p1 = p_coeff(1, l, 1, n, prev, prev_dim, r1);
        let p2 = p_coeff(-1, l, -1, n, prev, prev_dim, r1);
        p1 + p2
    } else if m > 0 {
        let d = kronecker_delta(m, 1);
        let s1 = (1.0 + d).sqrt();
        let s2 = (1.0 - d).sqrt();
        p_coeff(1, l, m - 1, n, prev, prev_dim, r1) * s1
            - p_coeff(-1, l, -(m - 1), n, prev, prev_dim, r1) * s2
    } else {
        let d = kronecker_delta(m, -1);
        let s1 = (1.0 - d).sqrt();
        let s2 = (1.0 + d).sqrt();
        p_coeff(1, l, m + 1, n, prev, prev_dim, r1) * s1
            + p_coeff(-1, l, -(m + 1), n, prev, prev_dim, r1) * s2
    }
}

fn w_coeff(l: isize, m: isize, n: isize, prev: &[f64], prev_dim: usize, r1: &[f64]) -> f64 {
    if m == 0 {
        0.0
    } else if m > 0 {
        p_coeff(1, l, m + 1, n, prev, prev_dim, r1)
            + p_coeff(-1, l, -(m + 1), n, prev, prev_dim, r1)
    } else {
        p_coeff(1, l, m - 1, n, prev, prev_dim, r1)
            - p_coeff(-1, l, -(m - 1), n, prev, prev_dim, r1)
    }
}

fn compute_ir_entry(
    l: isize,
    m: isize,
    n: isize,
    prev: &[f64],
    prev_dim: usize,
    r1: &[f64],
) -> f64 {
    let d_m0 = kronecker_delta(m, 0);
    let denom = if n.abs() == l {
        (2 * l * (2 * l - 1)) as f64
    } else {
        ((l + n) * (l - n)) as f64
    };

    let u_w = ((l + m) * (l - m)) as f64 / denom;
    let u = if u_w != 0.0 {
        u_w.sqrt() * u_coeff(l, m, n, prev, prev_dim, r1)
    } else {
        0.0
    };

    let v_w = (1.0 + d_m0) * ((l + m.abs() - 1) * (l + m.abs())) as f64 / denom;
    let v = if v_w != 0.0 {
        0.5 * v_w.sqrt() * (1.0 - 2.0 * d_m0) * v_coeff(l, m, n, prev, prev_dim, r1)
    } else {
        0.0
    };

    let w_w = (l - m.abs() - 1) * (l - m.abs());
    let w = if w_w > 0 {
        -0.5 * (w_w as f64 / denom).sqrt() * (1.0 - d_m0) * w_coeff(l, m, n, prev, prev_dim, r1)
    } else {
        0.0
    };

    u + v + w
}

fn invert_square_matrix(matrix: &[Vec<f64>]) -> Result<Vec<Vec<f64>>, HoaSpecError> {
    let n = matrix.len();
    let mut aug = vec![vec![0.0; 2 * n]; n];
    for i in 0..n {
        for j in 0..n {
            aug[i][j] = matrix[i][j];
        }
        aug[i][n + i] = 1.0;
    }

    for col in 0..n {
        let mut pivot_row = col;
        let mut max_val = aug[col][col].abs();
        for row in (col + 1)..n {
            let v = aug[row][col].abs();
            if v > max_val {
                max_val = v;
                pivot_row = row;
            }
        }
        if max_val < 1e-10 {
            return Err(HoaSpecError::SingularMatrix { pivot: col });
        }
        if pivot_row != col {
            aug.swap(pivot_row, col);
        }
        let diag = aug[col][col];
        for j in col..(2 * n) {
            aug[col][j] /= diag;
        }
        for row in 0..n {
            if row == col {
                continue;
            }
            let factor = aug[row][col];
            if factor.abs() > 0.0 {
                for j in col..(2 * n) {
                    let val = aug[col][j];
                    aug[row][j] -= factor * val;
                }
            }
        }
    }

    let mut inv = vec![vec![0.0; n]; n];
    for i in 0..n {
        for j in 0..n {
            inv[i][j] = aug[i][n + j];
        }
    }
    Ok(inv)
}

pub fn angle_diff_deg(a_deg: f64, b_deg: f64) -> f64 {
    let mut d = (a_deg - b_deg) % 360.0;
    if d > 180.0 {
        d -= 360.0;
    }
    if d < -180.0 {
        d += 360.0;
    }
    d.abs()
}

pub fn pi_constant() -> f64 {
    PI
}

#[cfg(test)]
mod tests;
