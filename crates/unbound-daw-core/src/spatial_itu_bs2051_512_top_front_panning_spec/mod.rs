use std::collections::{BTreeMap, BTreeSet};
use std::f64::consts::FRAC_PI_2;

const DENORMAL_THRESHOLD: f64 = 1e-20;
const MIN_ENERGY_FLOOR: f64 = 1e-24;
const DEFAULT_TOP_FRONT_ELEVATION_DEG: f64 = 45.0;
const DEFAULT_REAR_TOP_FRONT_RATIO: f64 = 0.35;
const DEFAULT_ENERGY_TOLERANCE: f64 = 1e-9;
const FNV_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV_PRIME: u64 = 0x0100_0000_01b3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Channel512 {
    FrontLeft,
    FrontRight,
    FrontCenter,
    Lfe,
    SurroundLeft,
    SurroundRight,
    TopFrontLeft,
    TopFrontRight,
}

impl Channel512 {
    pub fn all() -> [Channel512; 8] {
        [
            Self::FrontLeft,
            Self::FrontRight,
            Self::FrontCenter,
            Self::Lfe,
            Self::SurroundLeft,
            Self::SurroundRight,
            Self::TopFrontLeft,
            Self::TopFrontRight,
        ]
    }

    pub fn main_channels() -> [Channel512; 7] {
        [
            Self::FrontLeft,
            Self::FrontRight,
            Self::FrontCenter,
            Self::SurroundLeft,
            Self::SurroundRight,
            Self::TopFrontLeft,
            Self::TopFrontRight,
        ]
    }

    pub fn itu_label(self) -> &'static str {
        match self {
            Self::FrontLeft => "M+030",
            Self::FrontRight => "M-030",
            Self::FrontCenter => "M+000",
            Self::Lfe => "LFE1",
            Self::SurroundLeft => "M+110",
            Self::SurroundRight => "M-110",
            Self::TopFrontLeft => "U+030",
            Self::TopFrontRight => "U-030",
        }
    }

    pub fn is_height(self) -> bool {
        matches!(self, Self::TopFrontLeft | Self::TopFrontRight)
    }

    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }

    pub fn is_ear_level(self) -> bool {
        !self.is_height() && !self.is_lfe()
    }

    pub fn nominal_position_deg(self) -> Option<(f64, f64)> {
        match self {
            Self::FrontLeft => Some((-30.0, 0.0)),
            Self::FrontRight => Some((30.0, 0.0)),
            Self::FrontCenter => Some((0.0, 0.0)),
            Self::Lfe => None,
            Self::SurroundLeft => Some((-110.0, 0.0)),
            Self::SurroundRight => Some((110.0, 0.0)),
            Self::TopFrontLeft => Some((-30.0, 45.0)),
            Self::TopFrontRight => Some((30.0, 45.0)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum ElevationPanningLaw {
    ConstantPowerSineCosine,
    TangentVector,
    LinearAmplitudeNormalized,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum RearHeightFoldPolicy {
    FoldToTopFront,
    FoldToEarSurround,
    HybridFrontAndSurround,
    EnergyConservingAzimuthBlend,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Panning512Error {
    NonFiniteInput { field: &'static str },
    AzimuthOutOfRange { degrees: f64 },
    ElevationOutOfRange { degrees: f64 },
    InvalidGainValue { gain: f64 },
    InvalidSpread { spread: f64 },
    InvalidRearFoldRatio { ratio: f64 },
    InvalidTopFrontElevation { degrees: f64 },
    InvalidEnergyTolerance { tolerance: f64 },
    InvalidCenterDivergence { divergence: f64 },
    InvalidSweepSteps { steps: usize },
    EmptyBatch,
}

impl Panning512Error {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteInput { .. } => "输入参数包含非法数值（NaN 或无穷大）",
            Self::AzimuthOutOfRange { .. } => "方位角超出 [-180.0, 180.0] 度有效范围",
            Self::ElevationOutOfRange { .. } => "仰角超出 [0.0, 90.0] 度上半球有效范围",
            Self::InvalidGainValue { .. } => "声源增益必须为非负有限数值",
            Self::InvalidSpread { .. } => "声源扩散度超出 [0.0, 1.0] 有效范围",
            Self::InvalidRearFoldRatio { .. } => "后方高度折叠比例超出 [0.0, 1.0] 有效范围",
            Self::InvalidTopFrontElevation { .. } => {
                "顶置前声道名义仰角必须处于 (10.0, 80.0] 度范围"
            }
            Self::InvalidEnergyTolerance { .. } => "能量守恒容差必须为正有限数值",
            Self::InvalidCenterDivergence { .. } => "中置散度超出 [0.0, 1.0] 有效范围",
            Self::InvalidSweepSteps { .. } => "仰角扫描步数必须至少为 2",
            Self::EmptyBatch => "批处理声源列表不能为空",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalSource512 {
    pub source_id: u32,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub gain: f64,
    pub spread: f64,
    pub lfe_send: f64,
}

impl SphericalSource512 {
    pub fn new(source_id: u32, azimuth_deg: f64, elevation_deg: f64, gain: f64) -> Self {
        Self {
            source_id,
            azimuth_deg,
            elevation_deg,
            gain,
            spread: 0.0,
            lfe_send: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CartesianSource512 {
    pub source_id: u32,
    pub x: f64,
    pub y: f64,
    pub z: f64,
    pub gain: f64,
    pub spread: f64,
    pub lfe_send: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Panning512Config {
    pub top_front_elevation_deg: f64,
    pub elevation_law: ElevationPanningLaw,
    pub rear_fold_policy: RearHeightFoldPolicy,
    pub rear_top_front_ratio: f64,
    pub energy_tolerance: f64,
    pub center_divergence: f64,
    pub normalize_output: bool,
}

impl Default for Panning512Config {
    fn default() -> Self {
        Self {
            top_front_elevation_deg: DEFAULT_TOP_FRONT_ELEVATION_DEG,
            elevation_law: ElevationPanningLaw::ConstantPowerSineCosine,
            rear_fold_policy: RearHeightFoldPolicy::EnergyConservingAzimuthBlend,
            rear_top_front_ratio: DEFAULT_REAR_TOP_FRONT_RATIO,
            energy_tolerance: DEFAULT_ENERGY_TOLERANCE,
            center_divergence: 0.0,
            normalize_output: true,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct Panning512Gains {
    pub gains: BTreeMap<Channel512, f64>,
    pub fold_weight: f64,
    pub applied_elevation_deg: f64,
    pub folded_rear_energy: f64,
    pub energy_norm_factor: f64,
}

impl Panning512Gains {
    pub fn channel_gain(&self, channel: Channel512) -> f64 {
        self.gains.get(&channel).copied().unwrap_or(0.0)
    }

    pub fn main_energy(&self) -> f64 {
        Channel512::main_channels()
            .into_iter()
            .map(|ch| {
                let g = self.channel_gain(ch);
                g * g
            })
            .sum()
    }

    pub fn total_energy(&self) -> f64 {
        Channel512::all()
            .into_iter()
            .map(|ch| {
                let g = self.channel_gain(ch);
                g * g
            })
            .sum()
    }

    pub fn ear_layer_energy(&self) -> f64 {
        Channel512::main_channels()
            .into_iter()
            .filter(|ch| ch.is_ear_level())
            .map(|ch| {
                let g = self.channel_gain(ch);
                g * g
            })
            .sum()
    }

    pub fn height_layer_energy(&self) -> f64 {
        let tfl = self.channel_gain(Channel512::TopFrontLeft);
        let tfr = self.channel_gain(Channel512::TopFrontRight);
        tfl * tfl + tfr * tfr
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnergyConservationReport {
    pub expected_energy: f64,
    pub actual_main_energy: f64,
    pub actual_total_energy: f64,
    pub ear_layer_energy: f64,
    pub height_layer_energy: f64,
    pub energy_error: f64,
    pub is_conserved: bool,
    pub peak_channel: Channel512,
    pub peak_gain: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Panning512Summary {
    pub source_count: usize,
    pub folded_source_count: usize,
    pub max_energy_error: f64,
    pub all_conserved: bool,
    pub channel_energy_totals: BTreeMap<Channel512, f64>,
    pub active_channels: BTreeSet<Channel512>,
    pub fingerprint_fnv1a64: u64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ItuBs2051_512Panner {
    config: Panning512Config,
}

impl ItuBs2051_512Panner {
    pub fn new(config: Panning512Config) -> Result<Self, Panning512Error> {
        validate_finite("top_front_elevation_deg", config.top_front_elevation_deg)?;
        if config.top_front_elevation_deg <= 10.0 || config.top_front_elevation_deg > 80.0 {
            return Err(Panning512Error::InvalidTopFrontElevation {
                degrees: config.top_front_elevation_deg,
            });
        }
        validate_finite("rear_top_front_ratio", config.rear_top_front_ratio)?;
        if !(0.0..=1.0).contains(&config.rear_top_front_ratio) {
            return Err(Panning512Error::InvalidRearFoldRatio {
                ratio: config.rear_top_front_ratio,
            });
        }
        validate_finite("energy_tolerance", config.energy_tolerance)?;
        if config.energy_tolerance <= 0.0 {
            return Err(Panning512Error::InvalidEnergyTolerance {
                tolerance: config.energy_tolerance,
            });
        }
        validate_finite("center_divergence", config.center_divergence)?;
        if !(0.0..=1.0).contains(&config.center_divergence) {
            return Err(Panning512Error::InvalidCenterDivergence {
                divergence: config.center_divergence,
            });
        }
        Ok(Self { config })
    }

    pub fn config(&self) -> Panning512Config {
        self.config
    }

    pub fn pan_spherical(
        &self,
        source: &SphericalSource512,
    ) -> Result<Panning512Gains, Panning512Error> {
        validate_finite("azimuth_deg", source.azimuth_deg)?;
        validate_finite("elevation_deg", source.elevation_deg)?;
        validate_finite("gain", source.gain)?;
        validate_finite("spread", source.spread)?;
        validate_finite("lfe_send", source.lfe_send)?;

        if !(-180.0..=180.0).contains(&source.azimuth_deg) {
            return Err(Panning512Error::AzimuthOutOfRange {
                degrees: source.azimuth_deg,
            });
        }
        if !(0.0..=90.0).contains(&source.elevation_deg) {
            return Err(Panning512Error::ElevationOutOfRange {
                degrees: source.elevation_deg,
            });
        }
        if source.gain < 0.0 {
            return Err(Panning512Error::InvalidGainValue { gain: source.gain });
        }
        if !(0.0..=1.0).contains(&source.spread) {
            return Err(Panning512Error::InvalidSpread {
                spread: source.spread,
            });
        }
        if source.lfe_send < 0.0 {
            return Err(Panning512Error::InvalidGainValue {
                gain: source.lfe_send,
            });
        }

        let az = sanitize_zero(source.azimuth_deg);
        let el = sanitize_zero(source.elevation_deg);
        let (ear_weight, height_weight) = self.elevation_weights(el);

        let mut energy_map = empty_channel_map();
        let ear_energy = ear_weight * ear_weight;
        let raw_height_energy = height_weight * height_weight;

        let ear_dist = distribute_ear_layer(az, self.config.center_divergence);
        for (ch, w) in ear_dist {
            add_energy(&mut energy_map, ch, ear_energy * w);
        }

        let (fold_weight, retained_height_energy, folded_to_ear_energy) =
            self.compute_rear_height_fold(az, raw_height_energy);

        let top_front_az = mirror_rear_azimuth_to_front(az);
        let top_dist = distribute_top_front_pair(top_front_az);
        for (ch, w) in top_dist {
            add_energy(&mut energy_map, ch, retained_height_energy * w);
        }

        if folded_to_ear_energy > 0.0 {
            let rear_dist = distribute_rear_surround_pair(az);
            for (ch, w) in rear_dist {
                add_energy(&mut energy_map, ch, folded_to_ear_energy * w);
            }
        }

        if source.spread > 0.0 {
            apply_spread_energy(&mut energy_map, source.spread);
        }

        let mut energy_norm_factor = 1.0;
        let main_sum: f64 = Channel512::main_channels()
            .into_iter()
            .map(|ch| energy_map.get(&ch).copied().unwrap_or(0.0))
            .sum();

        if self.config.normalize_output && main_sum > MIN_ENERGY_FLOOR {
            energy_norm_factor = (1.0 / main_sum).sqrt();
        }

        let mut gains = empty_channel_map();
        for ch in Channel512::main_channels() {
            let e = energy_map.get(&ch).copied().unwrap_or(0.0);
            let amp = sanitize_denormal(e.max(0.0).sqrt() * energy_norm_factor * source.gain);
            gains.insert(ch, amp);
        }
        let lfe_amp = sanitize_denormal(source.lfe_send * source.gain);
        gains.insert(Channel512::Lfe, lfe_amp);

        Ok(Panning512Gains {
            gains,
            fold_weight: sanitize_denormal(fold_weight),
            applied_elevation_deg: sanitize_denormal(el),
            folded_rear_energy: sanitize_denormal(folded_to_ear_energy * source.gain * source.gain),
            energy_norm_factor: sanitize_denormal(energy_norm_factor),
        })
    }

    pub fn pan_cartesian(
        &self,
        source: &CartesianSource512,
    ) -> Result<Panning512Gains, Panning512Error> {
        validate_finite("x", source.x)?;
        validate_finite("y", source.y)?;
        validate_finite("z", source.z)?;
        validate_finite("gain", source.gain)?;
        validate_finite("spread", source.spread)?;
        validate_finite("lfe_send", source.lfe_send)?;

        if source.z < 0.0 {
            return Err(Panning512Error::ElevationOutOfRange { degrees: -1.0 });
        }

        let r_xy = (source.x * source.x + source.y * source.y).sqrt();
        let r = (r_xy * r_xy + source.z * source.z).sqrt();
        let (azimuth_deg, elevation_deg) = if r <= MIN_ENERGY_FLOOR {
            (0.0, 0.0)
        } else {
            let az = source.x.atan2(source.y).to_degrees().clamp(-180.0, 180.0);
            let el = source.z.atan2(r_xy).to_degrees().clamp(0.0, 90.0);
            (az, el)
        };

        let spherical = SphericalSource512 {
            source_id: source.source_id,
            azimuth_deg,
            elevation_deg,
            gain: source.gain,
            spread: source.spread,
            lfe_send: source.lfe_send,
        };
        self.pan_spherical(&spherical)
    }

    pub fn audit_energy(
        &self,
        source_gain: f64,
        result: &Panning512Gains,
    ) -> EnergyConservationReport {
        let expected_energy = sanitize_denormal(source_gain * source_gain);
        let actual_main_energy = sanitize_denormal(result.main_energy());
        let actual_total_energy = sanitize_denormal(result.total_energy());
        let ear_layer_energy = sanitize_denormal(result.ear_layer_energy());
        let height_layer_energy = sanitize_denormal(result.height_layer_energy());
        let energy_error = sanitize_denormal((actual_main_energy - expected_energy).abs());

        let mut peak_channel = Channel512::FrontCenter;
        let mut peak_gain = -1.0;
        for ch in Channel512::main_channels() {
            let g = result.channel_gain(ch);
            if g > peak_gain {
                peak_gain = g;
                peak_channel = ch;
            }
        }
        if peak_gain < 0.0 {
            peak_gain = 0.0;
        }

        EnergyConservationReport {
            expected_energy,
            actual_main_energy,
            actual_total_energy,
            ear_layer_energy,
            height_layer_energy,
            energy_error,
            is_conserved: energy_error <= self.config.energy_tolerance,
            peak_channel,
            peak_gain: sanitize_denormal(peak_gain),
        }
    }

    pub fn pan_batch(
        &self,
        sources: &[SphericalSource512],
    ) -> Result<(Vec<Panning512Gains>, Panning512Summary), Panning512Error> {
        if sources.is_empty() {
            return Err(Panning512Error::EmptyBatch);
        }

        let mut results = Vec::with_capacity(sources.len());
        let mut channel_energy_totals = empty_channel_map();
        let mut active_channels = BTreeSet::new();
        let mut folded_source_count = 0usize;
        let mut max_energy_error = 0.0f64;
        let mut all_conserved = true;
        let mut hasher = FNV_OFFSET_BASIS;

        for source in sources {
            let panned = self.pan_spherical(source)?;
            let audit = self.audit_energy(source.gain, &panned);

            if panned.folded_rear_energy > MIN_ENERGY_FLOOR {
                folded_source_count += 1;
            }
            if audit.energy_error > max_energy_error {
                max_energy_error = audit.energy_error;
            }
            if !audit.is_conserved {
                all_conserved = false;
            }

            hash_u32(&mut hasher, source.source_id);
            for ch in Channel512::all() {
                let g = panned.channel_gain(ch);
                if g > DENORMAL_THRESHOLD {
                    active_channels.insert(ch);
                }
                add_energy(&mut channel_energy_totals, ch, g * g);
                hash_f64(&mut hasher, g);
            }
            results.push(panned);
        }

        Ok((
            results,
            Panning512Summary {
                source_count: sources.len(),
                folded_source_count,
                max_energy_error: sanitize_denormal(max_energy_error),
                all_conserved,
                channel_energy_totals,
                active_channels,
                fingerprint_fnv1a64: hasher,
            },
        ))
    }

    pub fn sweep_elevation_profile(
        &self,
        azimuth_deg: f64,
        steps: usize,
    ) -> Result<Vec<(f64, Panning512Gains, EnergyConservationReport)>, Panning512Error> {
        if steps < 2 {
            return Err(Panning512Error::InvalidSweepSteps { steps });
        }
        let mut profile = Vec::with_capacity(steps);
        let denom = (steps - 1) as f64;
        for idx in 0..steps {
            let el = 90.0 * (idx as f64 / denom);
            let source = SphericalSource512::new(idx as u32, azimuth_deg, el, 1.0);
            let gains = self.pan_spherical(&source)?;
            let audit = self.audit_energy(1.0, &gains);
            profile.push((sanitize_zero(el), gains, audit));
        }
        Ok(profile)
    }

    fn elevation_weights(&self, elevation_deg: f64) -> (f64, f64) {
        let t = (elevation_deg / self.config.top_front_elevation_deg).clamp(0.0, 1.0);
        match self.config.elevation_law {
            ElevationPanningLaw::ConstantPowerSineCosine => {
                let angle = t * FRAC_PI_2;
                (
                    sanitize_denormal(angle.cos()),
                    sanitize_denormal(angle.sin()),
                )
            }
            ElevationPanningLaw::TangentVector => {
                let angle = t * FRAC_PI_2;
                let s = angle.sin();
                let c = angle.cos();
                let w_ear = c * c;
                let w_top = s * s;
                let norm = (w_ear * w_ear + w_top * w_top).sqrt();
                if norm <= MIN_ENERGY_FLOOR {
                    (1.0, 0.0)
                } else {
                    (
                        sanitize_denormal(w_ear / norm),
                        sanitize_denormal(w_top / norm),
                    )
                }
            }
            ElevationPanningLaw::LinearAmplitudeNormalized => {
                let w_ear = 1.0 - t;
                let w_top = t;
                let norm = (w_ear * w_ear + w_top * w_top).sqrt();
                if norm <= MIN_ENERGY_FLOOR {
                    (1.0, 0.0)
                } else {
                    (
                        sanitize_denormal(w_ear / norm),
                        sanitize_denormal(w_top / norm),
                    )
                }
            }
        }
    }

    fn compute_rear_height_fold(&self, azimuth_deg: f64, height_energy: f64) -> (f64, f64, f64) {
        let abs_az = azimuth_deg.abs();
        if abs_az <= 90.0 || height_energy <= MIN_ENERGY_FLOOR {
            return (0.0, height_energy, 0.0);
        }

        let rear_depth = ((abs_az - 90.0) / 90.0).clamp(0.0, 1.0);
        match self.config.rear_fold_policy {
            RearHeightFoldPolicy::FoldToTopFront => (rear_depth, height_energy, 0.0),
            RearHeightFoldPolicy::FoldToEarSurround => (1.0, 0.0, height_energy),
            RearHeightFoldPolicy::HybridFrontAndSurround => {
                let retain = self.config.rear_top_front_ratio.clamp(0.0, 1.0);
                let retained = height_energy * retain;
                let folded = height_energy - retained;
                (1.0 - retain, retained, folded)
            }
            RearHeightFoldPolicy::EnergyConservingAzimuthBlend => {
                let fold_factor = (rear_depth * FRAC_PI_2).sin().powi(2);
                let folded = height_energy * fold_factor;
                let retained = height_energy - folded;
                (fold_factor, retained, folded)
            }
        }
    }
}

fn validate_finite(field: &'static str, value: f64) -> Result<(), Panning512Error> {
    if !value.is_finite() {
        return Err(Panning512Error::NonFiniteInput { field });
    }
    Ok(())
}

fn sanitize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn sanitize_denormal(value: f64) -> f64 {
    if !value.is_finite() || value.abs() < DENORMAL_THRESHOLD {
        0.0
    } else {
        sanitize_zero(value)
    }
}

fn empty_channel_map() -> BTreeMap<Channel512, f64> {
    let mut map = BTreeMap::new();
    for ch in Channel512::all() {
        map.insert(ch, 0.0);
    }
    map
}

fn add_energy(map: &mut BTreeMap<Channel512, f64>, ch: Channel512, delta: f64) {
    if let Some(slot) = map.get_mut(&ch) {
        *slot = sanitize_denormal(*slot + delta);
    }
}

fn pair_energy_weights(position: f64) -> (f64, f64) {
    let t = position.clamp(0.0, 1.0);
    let angle = t * FRAC_PI_2;
    let c = angle.cos();
    let s = angle.sin();
    (c * c, s * s)
}

fn distribute_ear_layer(azimuth_deg: f64, center_divergence: f64) -> [(Channel512, f64); 3] {
    let abs_az = azimuth_deg.abs();
    let is_left = azimuth_deg < 0.0;

    if abs_az <= 30.0 {
        let pos = abs_az / 30.0;
        let (c_w, side_w) = pair_energy_weights(pos);
        let side_ch = if is_left {
            Channel512::FrontLeft
        } else {
            Channel512::FrontRight
        };
        let c_retained = c_w * (1.0 - center_divergence);
        let c_spread = c_w * center_divergence;
        if is_left {
            [
                (Channel512::FrontCenter, c_retained),
                (side_ch, side_w + c_spread * 0.5),
                (Channel512::FrontRight, c_spread * 0.5),
            ]
        } else {
            [
                (Channel512::FrontCenter, c_retained),
                (side_ch, side_w + c_spread * 0.5),
                (Channel512::FrontLeft, c_spread * 0.5),
            ]
        }
    } else if abs_az <= 110.0 {
        let pos = (abs_az - 30.0) / 80.0;
        let (front_w, surr_w) = pair_energy_weights(pos);
        let front_ch = if is_left {
            Channel512::FrontLeft
        } else {
            Channel512::FrontRight
        };
        let surr_ch = if is_left {
            Channel512::SurroundLeft
        } else {
            Channel512::SurroundRight
        };
        [
            (front_ch, front_w),
            (surr_ch, surr_w),
            (Channel512::FrontCenter, 0.0),
        ]
    } else {
        let pos = (abs_az - 110.0) / 70.0;
        let (primary_w, rear_half_w) = pair_energy_weights(pos * 0.5);
        let primary_ch = if is_left {
            Channel512::SurroundLeft
        } else {
            Channel512::SurroundRight
        };
        let opposite_ch = if is_left {
            Channel512::SurroundRight
        } else {
            Channel512::SurroundLeft
        };
        [
            (primary_ch, primary_w),
            (opposite_ch, rear_half_w),
            (Channel512::FrontCenter, 0.0),
        ]
    }
}

fn mirror_rear_azimuth_to_front(azimuth_deg: f64) -> f64 {
    let abs_az = azimuth_deg.abs();
    let sign = if azimuth_deg < 0.0 { -1.0 } else { 1.0 };
    if abs_az <= 90.0 {
        azimuth_deg
    } else {
        sign * (180.0 - abs_az)
    }
}

fn distribute_top_front_pair(front_azimuth_deg: f64) -> [(Channel512, f64); 2] {
    let clamped = front_azimuth_deg.clamp(-30.0, 30.0);
    let pos = (clamped + 30.0) / 60.0;
    let (l_w, r_w) = pair_energy_weights(pos);
    [
        (Channel512::TopFrontLeft, l_w),
        (Channel512::TopFrontRight, r_w),
    ]
}

fn distribute_rear_surround_pair(azimuth_deg: f64) -> [(Channel512, f64); 2] {
    let abs_az = azimuth_deg.abs();
    let is_left = azimuth_deg < 0.0;
    let pos = ((abs_az - 90.0) / 90.0).clamp(0.0, 1.0);
    let (primary_w, opposite_w) = pair_energy_weights(pos * 0.5);
    if is_left {
        [
            (Channel512::SurroundLeft, primary_w),
            (Channel512::SurroundRight, opposite_w),
        ]
    } else {
        [
            (Channel512::SurroundRight, primary_w),
            (Channel512::SurroundLeft, opposite_w),
        ]
    }
}

fn apply_spread_energy(energy_map: &mut BTreeMap<Channel512, f64>, spread: f64) {
    let s = spread.clamp(0.0, 1.0);
    let total: f64 = Channel512::main_channels()
        .into_iter()
        .map(|ch| energy_map.get(&ch).copied().unwrap_or(0.0))
        .sum();
    if total <= MIN_ENERGY_FLOOR {
        return;
    }
    let uniform = total / (Channel512::main_channels().len() as f64);
    for ch in Channel512::main_channels() {
        if let Some(slot) = energy_map.get_mut(&ch) {
            *slot = sanitize_denormal(*slot * (1.0 - s) + uniform * s);
        }
    }
}

fn hash_u32(hasher: &mut u64, value: u32) {
    for b in value.to_le_bytes() {
        *hasher ^= u64::from(b);
        *hasher = hasher.wrapping_mul(FNV_PRIME);
    }
}

fn hash_f64(hasher: &mut u64, value: f64) {
    let normalized = sanitize_zero(value);
    for b in normalized.to_bits().to_le_bytes() {
        *hasher ^= u64::from(b);
        *hasher = hasher.wrapping_mul(FNV_PRIME);
    }
}

#[cfg(test)]
mod tests;
