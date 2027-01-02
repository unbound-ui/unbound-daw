use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::PI;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Vbap2dError {
    NonFiniteInput { field: &'static str },
    InvalidSpeakerId { speaker_id: u16 },
    DuplicateSpeakerId { speaker_id: u16 },
    TooFewSpeakers { count: usize, min_required: usize },
    TooManySpeakers { count: usize, max_allowed: usize },
    SingularPairMatrix { first_id: u16, second_id: u16 },
    ZeroNormVector { field: &'static str },
    WideAperturePair { first_id: u16, second_id: u16 },
    NoCoveringPair,
    InvalidGainEpsilon,
    InvalidApertureLimit,
    NegativeTargetEnergy,
    EmptyPairRegistry,
}

impl Vbap2dError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteInput { .. } => "输入参数包含非法数值（NaN 或无穷大）",
            Self::InvalidSpeakerId { .. } => "扬声器编号非法，必须大于零",
            Self::DuplicateSpeakerId { .. } => "扬声器编号重复，无法构建唯一映射",
            Self::TooFewSpeakers { .. } => "扬声器数量不足，无法构建有效声像对",
            Self::TooManySpeakers { .. } => "扬声器数量超过规范上限（16 声道）",
            Self::SingularPairMatrix { .. } => "扬声器对基矩阵奇异，无法求逆求解增益",
            Self::ZeroNormVector { .. } => "方向向量长度为零，无法归一化",
            Self::WideAperturePair { .. } => "相邻扬声器张角过大，超出稳定声像对上限",
            Self::NoCoveringPair => "未找到覆盖目标声源方位的非负增益扬声器对",
            Self::InvalidGainEpsilon => "增益容差阈值非法，必须为有限非负值",
            Self::InvalidApertureLimit => "最大张角限制非法，必须在 0 到 180 度之间",
            Self::NegativeTargetEnergy => "目标归一化能量非法，必须为有限非负值",
            Self::EmptyPairRegistry => "扬声器对矩阵表为空，无法执行审计或求解",
        }
    }
}

fn flush_zero(v: f64) -> f64 {
    if v.abs() < 1e-20 { 0.0 } else { v }
}

fn ensure_finite(v: f64, field: &'static str) -> Result<f64, Vbap2dError> {
    if !v.is_finite() {
        return Err(Vbap2dError::NonFiniteInput { field });
    }
    Ok(flush_zero(v))
}

fn normalize_azimuth_deg(deg: f64) -> Result<f64, Vbap2dError> {
    let clean = ensure_finite(deg, "azimuth_deg")?;
    let mut a = clean % 360.0;
    if a >= 180.0 {
        a -= 360.0;
    } else if a < -180.0 {
        a += 360.0;
    }
    Ok(flush_zero(a))
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vbap2dVector {
    pub x: f64,
    pub y: f64,
}

impl Vbap2dVector {
    pub fn new(x: f64, y: f64) -> Result<Self, Vbap2dError> {
        Ok(Self {
            x: ensure_finite(x, "x")?,
            y: ensure_finite(y, "y")?,
        })
    }

    pub fn from_azimuth_deg(azimuth_deg: f64) -> Result<Self, Vbap2dError> {
        let deg = normalize_azimuth_deg(azimuth_deg)?;
        let rad = deg * (PI / 180.0);
        Ok(Self {
            x: flush_zero(rad.sin()),
            y: flush_zero(rad.cos()),
        })
    }

    pub fn dot(self, other: Self) -> f64 {
        flush_zero(self.x * other.x + self.y * other.y)
    }

    pub fn det(self, other: Self) -> f64 {
        flush_zero(self.x * other.y - self.y * other.x)
    }

    pub fn norm_sq(self) -> f64 {
        flush_zero(self.x * self.x + self.y * self.y)
    }

    pub fn norm(self) -> f64 {
        flush_zero(self.norm_sq().sqrt())
    }

    pub fn normalized(self, field: &'static str) -> Result<Self, Vbap2dError> {
        let n = self.norm();
        if n <= 1e-12 || !n.is_finite() {
            return Err(Vbap2dError::ZeroNormVector { field });
        }
        Ok(Self {
            x: flush_zero(self.x / n),
            y: flush_zero(self.y / n),
        })
    }

    pub fn azimuth_deg(self) -> f64 {
        let raw = self.x.atan2(self.y) * (180.0 / PI);
        flush_zero(raw)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vbap2dSpeaker {
    pub speaker_id: u16,
    pub azimuth_deg: f64,
    pub unit_vec: Vbap2dVector,
}

impl Vbap2dSpeaker {
    pub fn new(speaker_id: u16, azimuth_deg: f64) -> Result<Self, Vbap2dError> {
        if speaker_id == 0 {
            return Err(Vbap2dError::InvalidSpeakerId { speaker_id });
        }
        let deg = normalize_azimuth_deg(azimuth_deg)?;
        let unit_vec = Vbap2dVector::from_azimuth_deg(deg)?;
        Ok(Self {
            speaker_id,
            azimuth_deg: deg,
            unit_vec,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vbap2dPairMatrix {
    pub pair_index: u16,
    pub first_id: u16,
    pub second_id: u16,
    pub first_vec: Vbap2dVector,
    pub second_vec: Vbap2dVector,
    pub determinant: f64,
    pub inv_l11: f64,
    pub inv_l12: f64,
    pub inv_l21: f64,
    pub inv_l22: f64,
    pub aperture_deg: f64,
}

impl Vbap2dPairMatrix {
    pub fn from_speakers(
        pair_index: u16,
        first: Vbap2dSpeaker,
        second: Vbap2dSpeaker,
        determinant_eps: f64,
        max_aperture_deg: f64,
    ) -> Result<Self, Vbap2dError> {
        let eps = ensure_finite(determinant_eps, "determinant_eps")?;
        if eps <= 0.0 {
            return Err(Vbap2dError::InvalidGainEpsilon);
        }
        let limit = ensure_finite(max_aperture_deg, "max_aperture_deg")?;
        if limit <= 0.0 || limit >= 180.0 {
            return Err(Vbap2dError::InvalidApertureLimit);
        }

        let u1 = first.unit_vec.normalized("first_vec")?;
        let u2 = second.unit_vec.normalized("second_vec")?;
        let determinant = u1.det(u2);
        if determinant.abs() < eps {
            return Err(Vbap2dError::SingularPairMatrix {
                first_id: first.speaker_id,
                second_id: second.speaker_id,
            });
        }

        let cos_angle = u1.dot(u2).clamp(-1.0, 1.0);
        let aperture_deg = flush_zero(cos_angle.acos() * (180.0 / PI));
        if aperture_deg >= limit {
            return Err(Vbap2dError::WideAperturePair {
                first_id: first.speaker_id,
                second_id: second.speaker_id,
            });
        }

        let inv_det = 1.0 / determinant;
        Ok(Self {
            pair_index,
            first_id: first.speaker_id,
            second_id: second.speaker_id,
            first_vec: u1,
            second_vec: u2,
            determinant,
            inv_l11: flush_zero(u2.y * inv_det),
            inv_l12: flush_zero(-u2.x * inv_det),
            inv_l21: flush_zero(-u1.y * inv_det),
            inv_l22: flush_zero(u1.x * inv_det),
            aperture_deg,
        })
    }

    pub fn solve_raw_gains(self, source: Vbap2dVector) -> Result<(f64, f64), Vbap2dError> {
        let p = source.normalized("source")?;
        let g1 = flush_zero(self.inv_l11 * p.x + self.inv_l12 * p.y);
        let g2 = flush_zero(self.inv_l21 * p.x + self.inv_l22 * p.y);
        Ok((g1, g2))
    }

    pub fn reconstruct_vector(self, g1: f64, g2: f64) -> Result<Vbap2dVector, Vbap2dError> {
        let a = ensure_finite(g1, "g1")?;
        let b = ensure_finite(g2, "g2")?;
        Vbap2dVector::new(
            self.first_vec.x * a + self.second_vec.x * b,
            self.first_vec.y * a + self.second_vec.y * b,
        )
    }

    pub fn covers(self, g1: f64, g2: f64, gain_eps: f64) -> bool {
        g1 >= -gain_eps && g2 >= -gain_eps
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Vbap2dNormalizationMode {
    ConstantPowerL2,
    ConstantAmplitudeL1,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Vbap2dPairSolution {
    pub pair_index: u16,
    pub first_id: u16,
    pub second_id: u16,
    pub raw_gain_first: f64,
    pub raw_gain_second: f64,
    pub norm_gain_first: f64,
    pub norm_gain_second: f64,
    pub energy_sum: f64,
    pub amplitude_sum: f64,
    pub min_raw_gain: f64,
    pub mode: Vbap2dNormalizationMode,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Vbap2dSpecAudit {
    pub speaker_count: usize,
    pub pair_count: usize,
    pub max_pair_aperture_deg: f64,
    pub min_abs_determinant: f64,
    pub layout_fingerprint: u64,
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    let mut h = *hash;
    for b in bytes {
        h ^= u64::from(*b);
        h = h.wrapping_mul(1099511628211_u64);
    }
    *hash = h;
}

fn sort_speakers_by_azimuth(list: &mut [Vbap2dSpeaker]) {
    let len = list.len();
    for i in 0..len {
        let mut best = i;
        for j in (i + 1)..len {
            let a = list[j].azimuth_deg;
            let b = list[best].azimuth_deg;
            if a < b || ((a - b).abs() < 1e-12 && list[j].speaker_id < list[best].speaker_id) {
                best = j;
            }
        }
        if best != i {
            list.swap(i, best);
        }
    }
}

fn normalize_gain_pair(
    raw1: f64,
    raw2: f64,
    mode: Vbap2dNormalizationMode,
    target_energy: f64,
) -> Result<(f64, f64), Vbap2dError> {
    let c1 = if raw1 < 0.0 { 0.0 } else { flush_zero(raw1) };
    let c2 = if raw2 < 0.0 { 0.0 } else { flush_zero(raw2) };
    let e = ensure_finite(target_energy, "target_energy")?;
    if e <= 0.0 {
        return Err(Vbap2dError::NegativeTargetEnergy);
    }
    let scale = match mode {
        Vbap2dNormalizationMode::ConstantPowerL2 => {
            let norm = (c1 * c1 + c2 * c2).sqrt();
            if norm <= 1e-12 || !norm.is_finite() {
                return Err(Vbap2dError::ZeroNormVector { field: "gain_pair" });
            }
            e.sqrt() / norm
        }
        Vbap2dNormalizationMode::ConstantAmplitudeL1 => {
            let sum = c1 + c2;
            if sum <= 1e-12 || !sum.is_finite() {
                return Err(Vbap2dError::ZeroNormVector { field: "gain_pair" });
            }
            e.sqrt() / sum
        }
    };
    Ok((flush_zero(c1 * scale), flush_zero(c2 * scale)))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Vbap2dRingLayout {
    pub speakers: BTreeMap<u16, Vbap2dSpeaker>,
    pub ordered_ids: Vec<u16>,
    pub pairs: BTreeMap<u16, Vbap2dPairMatrix>,
    pub determinant_eps: f64,
    pub max_aperture_deg: f64,
}

impl Vbap2dRingLayout {
    pub fn build_ring(
        input: &[Vbap2dSpeaker],
        determinant_eps: f64,
        max_aperture_deg: f64,
    ) -> Result<Self, Vbap2dError> {
        if input.len() < 3 {
            return Err(Vbap2dError::TooFewSpeakers {
                count: input.len(),
                min_required: 3,
            });
        }
        if input.len() > 16 {
            return Err(Vbap2dError::TooManySpeakers {
                count: input.len(),
                max_allowed: 16,
            });
        }
        let det_eps = ensure_finite(determinant_eps, "determinant_eps")?;
        if det_eps <= 0.0 {
            return Err(Vbap2dError::InvalidGainEpsilon);
        }
        let max_ap = ensure_finite(max_aperture_deg, "max_aperture_deg")?;
        if max_ap <= 0.0 || max_ap >= 180.0 {
            return Err(Vbap2dError::InvalidApertureLimit);
        }

        let mut speakers = BTreeMap::new();
        let mut sorted = Vec::with_capacity(input.len());
        for spk in input {
            if spk.speaker_id == 0 {
                return Err(Vbap2dError::InvalidSpeakerId {
                    speaker_id: spk.speaker_id,
                });
            }
            if speakers.contains_key(&spk.speaker_id) {
                return Err(Vbap2dError::DuplicateSpeakerId {
                    speaker_id: spk.speaker_id,
                });
            }
            let normalized = Vbap2dSpeaker::new(spk.speaker_id, spk.azimuth_deg)?;
            speakers.insert(normalized.speaker_id, normalized);
            sorted.push(normalized);
        }

        sort_speakers_by_azimuth(&mut sorted);
        let mut ordered_ids = Vec::with_capacity(sorted.len());
        for spk in &sorted {
            ordered_ids.push(spk.speaker_id);
        }

        let mut pairs = BTreeMap::new();
        let count = sorted.len();
        for idx in 0..count {
            let next = (idx + 1) % count;
            let pair_index = idx as u16;
            let matrix = Vbap2dPairMatrix::from_speakers(
                pair_index,
                sorted[idx],
                sorted[next],
                det_eps,
                max_ap,
            )?;
            pairs.insert(pair_index, matrix);
        }

        Ok(Self {
            speakers,
            ordered_ids,
            pairs,
            determinant_eps: det_eps,
            max_aperture_deg: max_ap,
        })
    }

    pub fn surround_51() -> Result<Self, Vbap2dError> {
        let list = [
            Vbap2dSpeaker::new(1, -30.0)?,
            Vbap2dSpeaker::new(2, 30.0)?,
            Vbap2dSpeaker::new(3, 0.0)?,
            Vbap2dSpeaker::new(4, -110.0)?,
            Vbap2dSpeaker::new(5, 110.0)?,
        ];
        Self::build_ring(&list, 1e-4, 160.0)
    }

    pub fn atmos_71_horizontal() -> Result<Self, Vbap2dError> {
        let list = [
            Vbap2dSpeaker::new(1, -30.0)?,
            Vbap2dSpeaker::new(2, 30.0)?,
            Vbap2dSpeaker::new(3, 0.0)?,
            Vbap2dSpeaker::new(4, -90.0)?,
            Vbap2dSpeaker::new(5, 90.0)?,
            Vbap2dSpeaker::new(6, -140.0)?,
            Vbap2dSpeaker::new(7, 140.0)?,
        ];
        Self::build_ring(&list, 1e-4, 160.0)
    }

    pub fn solve_direction(
        &self,
        azimuth_deg: f64,
        mode: Vbap2dNormalizationMode,
        target_energy: f64,
        gain_eps: f64,
    ) -> Result<Vbap2dPairSolution, Vbap2dError> {
        let vec = Vbap2dVector::from_azimuth_deg(azimuth_deg)?;
        self.solve_vector(vec, mode, target_energy, gain_eps)
    }

    pub fn solve_vector(
        &self,
        source: Vbap2dVector,
        mode: Vbap2dNormalizationMode,
        target_energy: f64,
        gain_eps: f64,
    ) -> Result<Vbap2dPairSolution, Vbap2dError> {
        if self.pairs.is_empty() {
            return Err(Vbap2dError::EmptyPairRegistry);
        }
        let eps = ensure_finite(gain_eps, "gain_eps")?;
        if eps < 0.0 {
            return Err(Vbap2dError::InvalidGainEpsilon);
        }
        let e = ensure_finite(target_energy, "target_energy")?;
        if e <= 0.0 {
            return Err(Vbap2dError::NegativeTargetEnergy);
        }
        let p = source.normalized("source")?;

        let mut best: Option<Vbap2dPairSolution> = None;
        for matrix in self.pairs.values() {
            let (g1, g2) = matrix.solve_raw_gains(p)?;
            if !matrix.covers(g1, g2, eps) {
                continue;
            }
            let min_raw = if g1 < g2 { g1 } else { g2 };
            let should_replace = match best {
                None => true,
                Some(prev) => min_raw > prev.min_raw_gain + 1e-12,
            };
            if should_replace {
                let (n1, n2) = normalize_gain_pair(g1, g2, mode, e)?;
                let energy_sum = flush_zero(n1 * n1 + n2 * n2);
                let amplitude_sum = flush_zero(n1.abs() + n2.abs());
                best = Some(Vbap2dPairSolution {
                    pair_index: matrix.pair_index,
                    first_id: matrix.first_id,
                    second_id: matrix.second_id,
                    raw_gain_first: g1,
                    raw_gain_second: g2,
                    norm_gain_first: n1,
                    norm_gain_second: n2,
                    energy_sum,
                    amplitude_sum,
                    min_raw_gain: min_raw,
                    mode,
                });
            }
        }

        match best {
            Some(sol) => Ok(sol),
            None => Err(Vbap2dError::NoCoveringPair),
        }
    }

    pub fn channel_gain_map(&self, solution: &Vbap2dPairSolution) -> BTreeMap<u16, f64> {
        let mut gains = BTreeMap::new();
        for id in self.speakers.keys() {
            gains.insert(*id, 0.0);
        }
        if gains.contains_key(&solution.first_id) {
            gains.insert(solution.first_id, solution.norm_gain_first);
        }
        if gains.contains_key(&solution.second_id) {
            gains.insert(solution.second_id, solution.norm_gain_second);
        }
        gains
    }

    pub fn active_pair_ids(&self, solution: &Vbap2dPairSolution) -> BTreeSet<u16> {
        let mut ids = BTreeSet::new();
        ids.insert(solution.first_id);
        ids.insert(solution.second_id);
        ids
    }

    pub fn direction_reconstruction_error(
        &self,
        source: Vbap2dVector,
        solution: &Vbap2dPairSolution,
    ) -> Result<f64, Vbap2dError> {
        let matrix = match self.pairs.get(&solution.pair_index) {
            Some(m) => m,
            None => return Err(Vbap2dError::NoCoveringPair),
        };
        let target = source.normalized("source")?;
        let recon = matrix
            .reconstruct_vector(solution.norm_gain_first, solution.norm_gain_second)?
            .normalized("reconstructed")?;
        let dx = recon.x - target.x;
        let dy = recon.y - target.y;
        Ok(flush_zero((dx * dx + dy * dy).sqrt()))
    }

    pub fn validate_power_invariance(
        &self,
        solution: &Vbap2dPairSolution,
        target_energy: f64,
        tolerance: f64,
    ) -> bool {
        if !target_energy.is_finite() || !tolerance.is_finite() || tolerance < 0.0 {
            return false;
        }
        (solution.energy_sum - target_energy).abs() <= tolerance
    }

    pub fn fingerprint_fnv1a_64(&self) -> u64 {
        let mut hash: u64 = 14695981039346656037_u64;
        for id in &self.ordered_ids {
            fnv1a_update(&mut hash, &id.to_le_bytes());
            if let Some(spk) = self.speakers.get(id) {
                let q = (spk.azimuth_deg * 1000.0).round() as i64;
                fnv1a_update(&mut hash, &q.to_le_bytes());
            }
        }
        for pair in self.pairs.values() {
            fnv1a_update(&mut hash, &pair.pair_index.to_le_bytes());
            fnv1a_update(&mut hash, &pair.first_id.to_le_bytes());
            fnv1a_update(&mut hash, &pair.second_id.to_le_bytes());
        }
        hash
    }

    pub fn audit(&self) -> Result<Vbap2dSpecAudit, Vbap2dError> {
        if self.pairs.is_empty() {
            return Err(Vbap2dError::EmptyPairRegistry);
        }
        let mut max_aperture = 0.0_f64;
        let mut min_abs_det = f64::MAX;
        for pair in self.pairs.values() {
            if pair.aperture_deg > max_aperture {
                max_aperture = pair.aperture_deg;
            }
            let d = pair.determinant.abs();
            if d < min_abs_det {
                min_abs_det = d;
            }
        }
        Ok(Vbap2dSpecAudit {
            speaker_count: self.speakers.len(),
            pair_count: self.pairs.len(),
            max_pair_aperture_deg: flush_zero(max_aperture),
            min_abs_determinant: flush_zero(min_abs_det),
            layout_fingerprint: self.fingerprint_fnv1a_64(),
        })
    }
}

#[cfg(test)]
mod tests;
