use std::collections::BTreeSet;
use std::error::Error;
use std::fmt;

fn fnv1a_update(state: &mut u64, bytes: &[u8]) {
    let prime: u64 = 0x0000_0100_0000_01b3;
    for byte in bytes {
        *state ^= u64::from(*byte);
        *state = state.wrapping_mul(prime);
    }
}

fn fnv1a_update_f64(state: &mut u64, value: f64) {
    let normalized = if value == 0.0 { 0.0 } else { value };
    fnv1a_update(state, &normalized.to_le_bytes());
}

fn fnv1a_init() -> u64 {
    0xcbf2_9ce4_8422_2325
}

fn is_valid_sample_rate(sample_rate_hz: u32) -> bool {
    (8_000..=384_000).contains(&sample_rate_hz)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EarSide {
    Left,
    Right,
}

impl EarSide {
    pub fn as_code(self) -> u8 {
        match self {
            Self::Left => 0,
            Self::Right => 1,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Left => "左耳",
            Self::Right => "右耳",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum NotchBandKind {
    PrimaryPinnaNotch,
    SecondaryPinnaNotch,
    PinnaBoostPeak,
    ConchaResonance,
}

impl NotchBandKind {
    pub fn as_code(self) -> u8 {
        match self {
            Self::PrimaryPinnaNotch => 0,
            Self::SecondaryPinnaNotch => 1,
            Self::PinnaBoostPeak => 2,
            Self::ConchaResonance => 3,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::PrimaryPinnaNotch => "主耳廓凹口",
            Self::SecondaryPinnaNotch => "次耳廓凹口",
            Self::PinnaBoostPeak => "耳廓增益峰",
            Self::ConchaResonance => "耳甲腔共振",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HeightInterpMode {
    Linear,
    EqualPower,
    SphericalGreatCircle,
    DbMatchedCosine,
}

impl HeightInterpMode {
    pub fn as_code(self) -> u8 {
        match self {
            Self::Linear => 0,
            Self::EqualPower => 1,
            Self::SphericalGreatCircle => 2,
            Self::DbMatchedCosine => 3,
        }
    }

    pub fn requires_unit_energy(self) -> bool {
        match self {
            Self::Linear => false,
            Self::EqualPower | Self::SphericalGreatCircle | Self::DbMatchedCosine => true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum PinnaSpecError {
    EmptyLabel,
    InvalidSampleRateHz(u32),
    InvalidFrequencyHz(f64),
    NyquistExceeded {
        freq_hz: f64,
        nyquist_hz: f64,
    },
    InvalidQFactor(f64),
    InvalidGainDb(f64),
    InvalidElevationDeg(f64),
    InvalidAzimuthDeg(f64),
    InvalidNotchOrder {
        first_hz: f64,
        second_hz: f64,
    },
    InsufficientAnchors {
        min_required: usize,
        found: usize,
    },
    DuplicateElevationAnchor(i32),
    UnsortedElevationAnchor,
    ElevationOutOfRange {
        elevation_deg: f64,
        min_deg: f64,
        max_deg: f64,
    },
    InvalidAlpha(f64),
    InvalidStepCount(usize),
    InvalidTolerance(f64),
    EnergyNormViolation {
        sum_sq: f64,
        target: f64,
        tolerance: f64,
    },
    InvalidLayerSpan {
        lower_deg: f64,
        upper_deg: f64,
    },
    InvalidHeadGeometry,
    NonFiniteValue(&'static str),
    AsymmetryExceeded {
        elevation_deg: f64,
        freq_diff_hz: f64,
        gain_diff_db: f64,
    },
    AnchorCountMismatch {
        left: usize,
        right: usize,
    },
    EarSideMismatch,
}

impl fmt::Display for PinnaSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyLabel => write!(f, "耳廓映射配置标签不能为空"),
            Self::InvalidSampleRateHz(sr) => {
                write!(f, "采样率 {sr} Hz 超出有效范围（8000 至 384000 Hz）")
            }
            Self::InvalidFrequencyHz(freq) => {
                write!(f, "中心频率 {freq:.2} Hz 非法或非有限值")
            }
            Self::NyquistExceeded {
                freq_hz,
                nyquist_hz,
            } => {
                write!(
                    f,
                    "中心频率 {freq_hz:.2} Hz 超过奈奎斯特频率 {nyquist_hz:.2} Hz"
                )
            }
            Self::InvalidQFactor(q) => write!(f, "品质因数 Q={q:.3} 超出有效范围"),
            Self::InvalidGainDb(db) => write!(f, "增益 {db:.2} dB 超出有效范围"),
            Self::InvalidElevationDeg(deg) => {
                write!(f, "仰角 {deg:.2}° 超出有效范围（-90° 至 90°）")
            }
            Self::InvalidAzimuthDeg(deg) => {
                write!(f, "方位角 {deg:.2}° 超出有效范围（-180° 至 180°）")
            }
            Self::InvalidNotchOrder {
                first_hz,
                second_hz,
            } => {
                write!(
                    f,
                    "主凹口频率 {first_hz:.2} Hz 必须严格低于次凹口频率 {second_hz:.2} Hz"
                )
            }
            Self::InsufficientAnchors {
                min_required,
                found,
            } => {
                write!(
                    f,
                    "仰角锚点数量不足：至少需要 {min_required} 个，实际仅 {found} 个"
                )
            }
            Self::DuplicateElevationAnchor(milli_deg) => {
                write!(
                    f,
                    "存在重复仰角锚点（{:.3}°）",
                    f64::from(*milli_deg) / 1000.0
                )
            }
            Self::UnsortedElevationAnchor => write!(f, "仰角锚点必须按严格递增顺序排列"),
            Self::ElevationOutOfRange {
                elevation_deg,
                min_deg,
                max_deg,
            } => {
                write!(
                    f,
                    "查询仰角 {elevation_deg:.2}° 超出映射表范围（{min_deg:.2}° 至 {max_deg:.2}°）"
                )
            }
            Self::InvalidAlpha(alpha) => {
                write!(f, "插值系数 {alpha:.4} 超出有效范围（0.0 至 1.0）")
            }
            Self::InvalidStepCount(steps) => {
                write!(f, "高度扫频步数 {steps} 非法，必须至少为 2")
            }
            Self::InvalidTolerance(tol) => {
                write!(f, "能量容差 {tol:.6} 非法，必须为正有限值")
            }
            Self::EnergyNormViolation {
                sum_sq,
                target,
                tolerance,
            } => {
                write!(
                    f,
                    "高度声像能量平方和 {sum_sq:.6} 偏离目标 {target:.6}，超出容差 {tolerance:.6}"
                )
            }
            Self::InvalidLayerSpan {
                lower_deg,
                upper_deg,
            } => {
                write!(
                    f,
                    "高度层仰角范围非法：下层 {lower_deg:.2}° 必须严格低于上层 {upper_deg:.2}°"
                )
            }
            Self::InvalidHeadGeometry => write!(f, "头径或声速参数非法，必须为正有限值"),
            Self::NonFiniteValue(field) => write!(f, "字段“{field}”包含非有限浮点数值"),
            Self::AsymmetryExceeded {
                elevation_deg,
                freq_diff_hz,
                gain_diff_db,
            } => {
                write!(
                    f,
                    "仰角 {elevation_deg:.2}° 处双耳差异超限（频差 {freq_diff_hz:.2} Hz，增益差 {gain_diff_db:.2} dB）"
                )
            }
            Self::AnchorCountMismatch { left, right } => {
                write!(
                    f,
                    "左右耳仰角锚点数量不一致：左耳 {left} 个，右耳 {right} 个"
                )
            }
            Self::EarSideMismatch => write!(f, "双耳映射侧别不匹配，需要左耳与右耳各一份"),
        }
    }
}

impl Error for PinnaSpecError {}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PinnaNotchBand {
    pub kind: NotchBandKind,
    pub center_hz: f64,
    pub q_factor: f64,
    pub gain_db: f64,
}

impl PinnaNotchBand {
    pub fn validate(&self, sample_rate_hz: u32) -> Result<(), PinnaSpecError> {
        if !is_valid_sample_rate(sample_rate_hz) {
            return Err(PinnaSpecError::InvalidSampleRateHz(sample_rate_hz));
        }
        if !self.center_hz.is_finite() || self.center_hz < 200.0 {
            return Err(PinnaSpecError::InvalidFrequencyHz(self.center_hz));
        }
        let nyquist_hz = f64::from(sample_rate_hz) * 0.5;
        if self.center_hz >= nyquist_hz {
            return Err(PinnaSpecError::NyquistExceeded {
                freq_hz: self.center_hz,
                nyquist_hz,
            });
        }
        if !self.q_factor.is_finite() || !(0.4..=24.0).contains(&self.q_factor) {
            return Err(PinnaSpecError::InvalidQFactor(self.q_factor));
        }
        if !self.gain_db.is_finite() || !(-36.0..=24.0).contains(&self.gain_db) {
            return Err(PinnaSpecError::InvalidGainDb(self.gain_db));
        }
        Ok(())
    }

    pub fn bandwidth_hz(&self) -> f64 {
        self.center_hz / self.q_factor
    }

    pub fn lower_edge_hz(&self) -> f64 {
        let half = self.bandwidth_hz() * 0.5;
        (self.center_hz * self.center_hz + half * half).sqrt() - half
    }

    pub fn upper_edge_hz(&self) -> f64 {
        let half = self.bandwidth_hz() * 0.5;
        (self.center_hz * self.center_hz + half * half).sqrt() + half
    }

    pub fn interpolate_log(&self, other: &Self, t: f64) -> Result<Self, PinnaSpecError> {
        if !t.is_finite() || !(0.0..=1.0).contains(&t) {
            return Err(PinnaSpecError::InvalidAlpha(t));
        }
        let center_hz =
            (self.center_hz.ln() + (other.center_hz.ln() - self.center_hz.ln()) * t).exp();
        let q_factor = (self.q_factor.ln() + (other.q_factor.ln() - self.q_factor.ln()) * t).exp();
        let gain_db = self.gain_db + (other.gain_db - self.gain_db) * t;
        Ok(Self {
            kind: self.kind,
            center_hz,
            q_factor,
            gain_db,
        })
    }

    fn update_digest(&self, state: &mut u64) {
        fnv1a_update(state, &[self.kind.as_code()]);
        fnv1a_update_f64(state, self.center_hz);
        fnv1a_update_f64(state, self.q_factor);
        fnv1a_update_f64(state, self.gain_db);
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PinnaElevationAnchor {
    pub elevation_deg: f64,
    pub primary_notch: PinnaNotchBand,
    pub secondary_notch: PinnaNotchBand,
    pub boost_peak: PinnaNotchBand,
    pub concha_resonance: PinnaNotchBand,
}

impl PinnaElevationAnchor {
    pub fn validate(&self, sample_rate_hz: u32) -> Result<(), PinnaSpecError> {
        if !self.elevation_deg.is_finite() || !(-90.0..=90.0).contains(&self.elevation_deg) {
            return Err(PinnaSpecError::InvalidElevationDeg(self.elevation_deg));
        }
        self.primary_notch.validate(sample_rate_hz)?;
        self.secondary_notch.validate(sample_rate_hz)?;
        self.boost_peak.validate(sample_rate_hz)?;
        self.concha_resonance.validate(sample_rate_hz)?;
        if self.primary_notch.center_hz >= self.secondary_notch.center_hz {
            return Err(PinnaSpecError::InvalidNotchOrder {
                first_hz: self.primary_notch.center_hz,
                second_hz: self.secondary_notch.center_hz,
            });
        }
        Ok(())
    }

    pub fn interpolate(&self, other: &Self, t: f64) -> Result<Self, PinnaSpecError> {
        if !t.is_finite() || !(0.0..=1.0).contains(&t) {
            return Err(PinnaSpecError::InvalidAlpha(t));
        }
        Ok(Self {
            elevation_deg: self.elevation_deg + (other.elevation_deg - self.elevation_deg) * t,
            primary_notch: self
                .primary_notch
                .interpolate_log(&other.primary_notch, t)?,
            secondary_notch: self
                .secondary_notch
                .interpolate_log(&other.secondary_notch, t)?,
            boost_peak: self.boost_peak.interpolate_log(&other.boost_peak, t)?,
            concha_resonance: self
                .concha_resonance
                .interpolate_log(&other.concha_resonance, t)?,
        })
    }

    fn update_digest(&self, state: &mut u64) {
        fnv1a_update_f64(state, self.elevation_deg);
        self.primary_notch.update_digest(state);
        self.secondary_notch.update_digest(state);
        self.boost_peak.update_digest(state);
        self.concha_resonance.update_digest(state);
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PinnaElevationMap {
    pub label: String,
    pub sample_rate_hz: u32,
    pub ear: EarSide,
    pub anchors: Vec<PinnaElevationAnchor>,
}

impl PinnaElevationMap {
    pub fn new(
        label: impl Into<String>,
        sample_rate_hz: u32,
        ear: EarSide,
        anchors: Vec<PinnaElevationAnchor>,
    ) -> Result<Self, PinnaSpecError> {
        let map = Self {
            label: label.into(),
            sample_rate_hz,
            ear,
            anchors,
        };
        map.validate()?;
        Ok(map)
    }

    pub fn validate(&self) -> Result<(), PinnaSpecError> {
        if self.label.trim().is_empty() {
            return Err(PinnaSpecError::EmptyLabel);
        }
        if !is_valid_sample_rate(self.sample_rate_hz) {
            return Err(PinnaSpecError::InvalidSampleRateHz(self.sample_rate_hz));
        }
        if self.anchors.len() < 2 {
            return Err(PinnaSpecError::InsufficientAnchors {
                min_required: 2,
                found: self.anchors.len(),
            });
        }
        let mut seen = BTreeSet::new();
        let mut prev_deg: Option<f64> = None;
        for anchor in &self.anchors {
            anchor.validate(self.sample_rate_hz)?;
            let key = (anchor.elevation_deg * 1000.0).round() as i32;
            if !seen.insert(key) {
                return Err(PinnaSpecError::DuplicateElevationAnchor(key));
            }
            if let Some(prev) = prev_deg
                && anchor.elevation_deg <= prev
            {
                return Err(PinnaSpecError::UnsortedElevationAnchor);
            }
            prev_deg = Some(anchor.elevation_deg);
        }
        Ok(())
    }

    pub fn elevation_bounds(&self) -> Option<(f64, f64)> {
        let first = self.anchors.first()?;
        let last = self.anchors.last()?;
        Some((first.elevation_deg, last.elevation_deg))
    }

    pub fn interpolate(&self, elevation_deg: f64) -> Result<PinnaElevationAnchor, PinnaSpecError> {
        self.validate()?;
        if !elevation_deg.is_finite() || !(-90.0..=90.0).contains(&elevation_deg) {
            return Err(PinnaSpecError::InvalidElevationDeg(elevation_deg));
        }
        let (min_deg, max_deg) =
            self.elevation_bounds()
                .ok_or(PinnaSpecError::InsufficientAnchors {
                    min_required: 2,
                    found: 0,
                })?;
        if elevation_deg < min_deg || elevation_deg > max_deg {
            return Err(PinnaSpecError::ElevationOutOfRange {
                elevation_deg,
                min_deg,
                max_deg,
            });
        }
        for pair in self.anchors.windows(2) {
            let lo = &pair[0];
            let hi = &pair[1];
            if (elevation_deg - lo.elevation_deg).abs() <= f64::EPSILON {
                return Ok(*lo);
            }
            if (elevation_deg - hi.elevation_deg).abs() <= f64::EPSILON {
                return Ok(*hi);
            }
            if elevation_deg > lo.elevation_deg && elevation_deg < hi.elevation_deg {
                let span = hi.elevation_deg - lo.elevation_deg;
                let t = (elevation_deg - lo.elevation_deg) / span;
                return lo.interpolate(hi, t);
            }
        }
        Err(PinnaSpecError::ElevationOutOfRange {
            elevation_deg,
            min_deg,
            max_deg,
        })
    }

    pub fn verify_monotonic_primary_notch(&self) -> bool {
        self.anchors
            .windows(2)
            .all(|pair| pair[1].primary_notch.center_hz > pair[0].primary_notch.center_hz)
    }

    pub fn fingerprint_fnv1a64(&self) -> u64 {
        let mut state = fnv1a_init();
        fnv1a_update(&mut state, self.label.as_bytes());
        fnv1a_update(&mut state, &self.sample_rate_hz.to_le_bytes());
        fnv1a_update(&mut state, &[self.ear.as_code()]);
        fnv1a_update(&mut state, &(self.anchors.len() as u64).to_le_bytes());
        for anchor in &self.anchors {
            anchor.update_digest(&mut state);
        }
        state
    }

    pub fn default_reference_profile(
        ear: EarSide,
        sample_rate_hz: u32,
    ) -> Result<Self, PinnaSpecError> {
        let offset_hz = match ear {
            EarSide::Left => 0.0,
            EarSide::Right => 45.0,
        };
        let specs = [
            (
                -45.0, 5_600.0, -14.0, 9_800.0, -8.5, 3_600.0, 5.0, 3_050.0, 7.5,
            ),
            (
                -15.0, 6_450.0, -15.5, 10_900.0, -9.0, 4_100.0, 5.5, 3_180.0, 8.0,
            ),
            (
                0.0, 7_150.0, -17.0, 11_800.0, -9.5, 4_550.0, 6.0, 3_250.0, 8.5,
            ),
            (
                30.0, 8_250.0, -18.5, 12_900.0, -10.5, 5_200.0, 6.5, 3_400.0, 9.0,
            ),
            (
                60.0, 9_400.0, -19.0, 14_100.0, -11.0, 5_900.0, 7.0, 3_550.0, 8.5,
            ),
            (
                90.0, 10_500.0, -16.0, 15_200.0, -9.5, 6_500.0, 6.0, 3_700.0, 7.5,
            ),
        ];
        let mut anchors = Vec::with_capacity(specs.len());
        for (elev, n1_hz, n1_db, n2_hz, n2_db, p1_hz, p1_db, c1_hz, c1_db) in specs {
            anchors.push(PinnaElevationAnchor {
                elevation_deg: elev,
                primary_notch: PinnaNotchBand {
                    kind: NotchBandKind::PrimaryPinnaNotch,
                    center_hz: n1_hz + offset_hz,
                    q_factor: 4.8,
                    gain_db: n1_db,
                },
                secondary_notch: PinnaNotchBand {
                    kind: NotchBandKind::SecondaryPinnaNotch,
                    center_hz: n2_hz + offset_hz,
                    q_factor: 5.5,
                    gain_db: n2_db,
                },
                boost_peak: PinnaNotchBand {
                    kind: NotchBandKind::PinnaBoostPeak,
                    center_hz: p1_hz + offset_hz * 0.5,
                    q_factor: 2.6,
                    gain_db: p1_db,
                },
                concha_resonance: PinnaNotchBand {
                    kind: NotchBandKind::ConchaResonance,
                    center_hz: c1_hz,
                    q_factor: 2.1,
                    gain_db: c1_db,
                },
            });
        }
        let label = format!("参考耳廓剖面-{}", ear.label_zh());
        Self::new(label, sample_rate_hz, ear, anchors)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeightPanSample {
    pub elevation_deg: f64,
    pub azimuth_deg: f64,
    pub lower_gain: f64,
    pub upper_gain: f64,
    pub energy_sum_sq: f64,
    pub mode: HeightInterpMode,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeightPanSpec {
    pub lower_elevation_deg: f64,
    pub upper_elevation_deg: f64,
    pub mode: HeightInterpMode,
    pub energy_tolerance: f64,
}

impl HeightPanSpec {
    pub fn validate(&self) -> Result<(), PinnaSpecError> {
        if !self.lower_elevation_deg.is_finite()
            || !(-90.0..=90.0).contains(&self.lower_elevation_deg)
        {
            return Err(PinnaSpecError::InvalidElevationDeg(
                self.lower_elevation_deg,
            ));
        }
        if !self.upper_elevation_deg.is_finite()
            || !(-90.0..=90.0).contains(&self.upper_elevation_deg)
        {
            return Err(PinnaSpecError::InvalidElevationDeg(
                self.upper_elevation_deg,
            ));
        }
        if self.lower_elevation_deg >= self.upper_elevation_deg {
            return Err(PinnaSpecError::InvalidLayerSpan {
                lower_deg: self.lower_elevation_deg,
                upper_deg: self.upper_elevation_deg,
            });
        }
        if !self.energy_tolerance.is_finite() || self.energy_tolerance <= 0.0 {
            return Err(PinnaSpecError::InvalidTolerance(self.energy_tolerance));
        }
        Ok(())
    }

    pub fn evaluate_alpha(
        &self,
        alpha: f64,
        azimuth_deg: f64,
    ) -> Result<HeightPanSample, PinnaSpecError> {
        self.validate()?;
        if !alpha.is_finite() || !(0.0..=1.0).contains(&alpha) {
            return Err(PinnaSpecError::InvalidAlpha(alpha));
        }
        if !azimuth_deg.is_finite() || !(-180.0..=180.0).contains(&azimuth_deg) {
            return Err(PinnaSpecError::InvalidAzimuthDeg(azimuth_deg));
        }
        let half_pi = std::f64::consts::FRAC_PI_2;
        let (lower_gain, upper_gain) = match self.mode {
            HeightInterpMode::Linear => (1.0 - alpha, alpha),
            HeightInterpMode::EqualPower => {
                let theta = alpha * half_pi;
                (theta.cos(), theta.sin())
            }
            HeightInterpMode::SphericalGreatCircle => {
                let span_rad = (self.upper_elevation_deg - self.lower_elevation_deg).to_radians();
                let sin_span = span_rad.sin().abs();
                if sin_span <= 1.0e-6 {
                    let theta = alpha * half_pi;
                    (theta.cos(), theta.sin())
                } else {
                    let w0 = ((1.0 - alpha) * span_rad).sin() / sin_span;
                    let w1 = (alpha * span_rad).sin() / sin_span;
                    let norm = (w0 * w0 + w1 * w1).sqrt();
                    (w0 / norm, w1 / norm)
                }
            }
            HeightInterpMode::DbMatchedCosine => {
                let shaped = 0.5 - 0.5 * (std::f64::consts::PI * alpha).cos();
                let theta = shaped * half_pi;
                (theta.cos(), theta.sin())
            }
        };
        let energy_sum_sq = lower_gain * lower_gain + upper_gain * upper_gain;
        if self.mode.requires_unit_energy() && (energy_sum_sq - 1.0).abs() > self.energy_tolerance {
            return Err(PinnaSpecError::EnergyNormViolation {
                sum_sq: energy_sum_sq,
                target: 1.0,
                tolerance: self.energy_tolerance,
            });
        }
        let elevation_deg = self.lower_elevation_deg
            + (self.upper_elevation_deg - self.lower_elevation_deg) * alpha;
        Ok(HeightPanSample {
            elevation_deg,
            azimuth_deg,
            lower_gain,
            upper_gain,
            energy_sum_sq,
            mode: self.mode,
        })
    }

    pub fn evaluate_elevation(
        &self,
        elevation_deg: f64,
        azimuth_deg: f64,
    ) -> Result<HeightPanSample, PinnaSpecError> {
        self.validate()?;
        if !elevation_deg.is_finite() || !(-90.0..=90.0).contains(&elevation_deg) {
            return Err(PinnaSpecError::InvalidElevationDeg(elevation_deg));
        }
        if elevation_deg < self.lower_elevation_deg || elevation_deg > self.upper_elevation_deg {
            return Err(PinnaSpecError::ElevationOutOfRange {
                elevation_deg,
                min_deg: self.lower_elevation_deg,
                max_deg: self.upper_elevation_deg,
            });
        }
        let alpha = (elevation_deg - self.lower_elevation_deg)
            / (self.upper_elevation_deg - self.lower_elevation_deg);
        self.evaluate_alpha(alpha, azimuth_deg)
    }

    pub fn sweep_validation(
        &self,
        steps: usize,
        azimuth_deg: f64,
    ) -> Result<Vec<HeightPanSample>, PinnaSpecError> {
        self.validate()?;
        if steps < 2 {
            return Err(PinnaSpecError::InvalidStepCount(steps));
        }
        let mut samples = Vec::with_capacity(steps);
        let denom = (steps - 1) as f64;
        for idx in 0..steps {
            let alpha = (idx as f64) / denom;
            samples.push(self.evaluate_alpha(alpha, azimuth_deg)?);
        }
        Ok(samples)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ElevationEvaluationConfig {
    pub sample_rate_hz: u32,
    pub head_radius_m: f64,
    pub speed_of_sound_mps: f64,
    pub height_spec: HeightPanSpec,
}

impl ElevationEvaluationConfig {
    pub fn validate(&self) -> Result<(), PinnaSpecError> {
        if !is_valid_sample_rate(self.sample_rate_hz) {
            return Err(PinnaSpecError::InvalidSampleRateHz(self.sample_rate_hz));
        }
        if !self.head_radius_m.is_finite()
            || self.head_radius_m <= 0.0
            || !self.speed_of_sound_mps.is_finite()
            || self.speed_of_sound_mps <= 0.0
        {
            return Err(PinnaSpecError::InvalidHeadGeometry);
        }
        self.height_spec.validate()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BinauralElevationFrame {
    pub elevation_deg: f64,
    pub azimuth_deg: f64,
    pub itd_offset_ms: f64,
    pub left_anchor: PinnaElevationAnchor,
    pub right_anchor: PinnaElevationAnchor,
    pub height_pan: HeightPanSample,
    pub frame_digest: u64,
}

pub fn compute_woodworth_itd_ms(
    azimuth_deg: f64,
    elevation_deg: f64,
    head_radius_m: f64,
    speed_of_sound_mps: f64,
) -> Result<f64, PinnaSpecError> {
    if !azimuth_deg.is_finite() || !(-180.0..=180.0).contains(&azimuth_deg) {
        return Err(PinnaSpecError::InvalidAzimuthDeg(azimuth_deg));
    }
    if !elevation_deg.is_finite() || !(-90.0..=90.0).contains(&elevation_deg) {
        return Err(PinnaSpecError::InvalidElevationDeg(elevation_deg));
    }
    if !head_radius_m.is_finite()
        || head_radius_m <= 0.0
        || !speed_of_sound_mps.is_finite()
        || speed_of_sound_mps <= 0.0
    {
        return Err(PinnaSpecError::InvalidHeadGeometry);
    }
    let az_rad = azimuth_deg.to_radians();
    let el_rad = elevation_deg.to_radians();
    let lateral = (az_rad.sin() * el_rad.cos()).clamp(-1.0, 1.0);
    let theta = lateral.abs().asin();
    let signed = lateral.signum();
    let itd_sec = signed * (head_radius_m / speed_of_sound_mps) * (theta + theta.sin());
    let itd_ms = itd_sec * 1000.0;
    if !itd_ms.is_finite() {
        return Err(PinnaSpecError::NonFiniteValue("itd_offset_ms"));
    }
    Ok(itd_ms)
}

pub fn validate_binaural_symmetry(
    left_map: &PinnaElevationMap,
    right_map: &PinnaElevationMap,
    max_freq_diff_hz: f64,
    max_gain_diff_db: f64,
) -> Result<(), PinnaSpecError> {
    left_map.validate()?;
    right_map.validate()?;
    if left_map.ear != EarSide::Left || right_map.ear != EarSide::Right {
        return Err(PinnaSpecError::EarSideMismatch);
    }
    if !max_freq_diff_hz.is_finite() || max_freq_diff_hz <= 0.0 {
        return Err(PinnaSpecError::InvalidTolerance(max_freq_diff_hz));
    }
    if !max_gain_diff_db.is_finite() || max_gain_diff_db <= 0.0 {
        return Err(PinnaSpecError::InvalidTolerance(max_gain_diff_db));
    }
    if left_map.anchors.len() != right_map.anchors.len() {
        return Err(PinnaSpecError::AnchorCountMismatch {
            left: left_map.anchors.len(),
            right: right_map.anchors.len(),
        });
    }
    for (left, right) in left_map.anchors.iter().zip(right_map.anchors.iter()) {
        let freq_diff_hz = (left.primary_notch.center_hz - right.primary_notch.center_hz).abs();
        let gain_diff_db = (left.primary_notch.gain_db - right.primary_notch.gain_db).abs();
        if freq_diff_hz > max_freq_diff_hz || gain_diff_db > max_gain_diff_db {
            return Err(PinnaSpecError::AsymmetryExceeded {
                elevation_deg: left.elevation_deg,
                freq_diff_hz,
                gain_diff_db,
            });
        }
    }
    Ok(())
}

pub fn evaluate_binaural_elevation(
    left_map: &PinnaElevationMap,
    right_map: &PinnaElevationMap,
    config: &ElevationEvaluationConfig,
    elevation_deg: f64,
    azimuth_deg: f64,
) -> Result<BinauralElevationFrame, PinnaSpecError> {
    config.validate()?;
    left_map.validate()?;
    right_map.validate()?;
    if left_map.ear != EarSide::Left || right_map.ear != EarSide::Right {
        return Err(PinnaSpecError::EarSideMismatch);
    }
    let left_anchor = left_map.interpolate(elevation_deg)?;
    let right_anchor = right_map.interpolate(elevation_deg)?;
    let height_pan = config
        .height_spec
        .evaluate_elevation(elevation_deg, azimuth_deg)?;
    let itd_offset_ms = compute_woodworth_itd_ms(
        azimuth_deg,
        elevation_deg,
        config.head_radius_m,
        config.speed_of_sound_mps,
    )?;
    let mut state = fnv1a_init();
    fnv1a_update_f64(&mut state, elevation_deg);
    fnv1a_update_f64(&mut state, azimuth_deg);
    fnv1a_update_f64(&mut state, itd_offset_ms);
    left_anchor.update_digest(&mut state);
    right_anchor.update_digest(&mut state);
    fnv1a_update(&mut state, &[height_pan.mode.as_code()]);
    fnv1a_update_f64(&mut state, height_pan.lower_gain);
    fnv1a_update_f64(&mut state, height_pan.upper_gain);
    Ok(BinauralElevationFrame {
        elevation_deg,
        azimuth_deg,
        itd_offset_ms,
        left_anchor,
        right_anchor,
        height_pan,
        frame_digest: state,
    })
}

#[cfg(test)]
mod tests;
