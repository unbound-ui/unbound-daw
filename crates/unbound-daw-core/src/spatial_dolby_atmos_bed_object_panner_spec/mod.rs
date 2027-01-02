use std::collections::BTreeMap;
use std::error::Error;
use std::fmt;

#[derive(Debug, Clone, PartialEq)]
pub enum AtmosPannerError {
    InvalidSampleRate {
        sample_rate: u32,
    },
    InvalidChannelForLayout {
        layout: AtmosBedLayout,
        channel: SpeakerChannel,
    },
    InvalidCoordinate {
        axis: &'static str,
        value: f64,
    },
    InvalidDivergence {
        axis: &'static str,
        value: f64,
    },
    InvalidGainDb {
        value: f64,
    },
    InvalidThreshold {
        value: f64,
    },
    InvalidLfeSend {
        value: f64,
    },
    ObjectNotFound {
        id: u32,
    },
    DuplicateObject {
        id: u32,
    },
    EmptyAutomation {
        object_id: u32,
    },
    NonMonotonicTimestamp {
        object_id: u32,
        prev: u64,
        next: u64,
    },
    InvalidSnapshotIndex {
        index: usize,
        total: usize,
    },
    MismatchedObjectId {
        expected: u32,
        found: u32,
    },
}

impl fmt::Display for AtmosPannerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidSampleRate { sample_rate } => {
                write!(f, "采样率无效：{sample_rate}，必须大于零")
            }
            Self::InvalidChannelForLayout { layout, channel } => {
                write!(
                    f,
                    "声床布局 {} 不支持声道 {}",
                    layout.label(),
                    channel.label()
                )
            }
            Self::InvalidCoordinate { axis, value } => {
                write!(
                    f,
                    "坐标轴 {axis} 数值越界或非法：{value}，允许范围为 [-1.0, 1.0]"
                )
            }
            Self::InvalidDivergence { axis, value } => {
                write!(
                    f,
                    "发散度分量 {axis} 数值越界或非法：{value}，允许范围为 [0.0, 1.0]"
                )
            }
            Self::InvalidGainDb { value } => {
                write!(
                    f,
                    "增益数值无效：{value} dB，必须是有限浮点数且在 [-120.0, 24.0] 范围内"
                )
            }
            Self::InvalidThreshold { value } => {
                write!(f, "吸附阈值无效：{value}，必须为有限非负浮点数")
            }
            Self::InvalidLfeSend { value } => {
                write!(f, "低频效果发送量无效：{value}，允许范围为 [0.0, 1.0]")
            }
            Self::ObjectNotFound { id } => {
                write!(f, "未找到对象：{id}")
            }
            Self::DuplicateObject { id } => {
                write!(f, "对象编号重复：{id}")
            }
            Self::EmptyAutomation { object_id } => {
                write!(f, "对象 {object_id} 的元数据时间轴为空")
            }
            Self::NonMonotonicTimestamp {
                object_id,
                prev,
                next,
            } => {
                write!(
                    f,
                    "对象 {object_id} 的时间轴采样戳必须严格递增：前值为 {prev}，当前值为 {next}"
                )
            }
            Self::InvalidSnapshotIndex { index, total } => {
                write!(f, "快照索引越界：{index}，当前共有 {total} 条审计记录")
            }
            Self::MismatchedObjectId { expected, found } => {
                write!(f, "时间轴对象编号不匹配：期望 {expected}，实际 {found}")
            }
        }
    }
}

impl Error for AtmosPannerError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum AtmosBedLayout {
    Layout7_1_2,
    Layout7_1_4,
}

impl AtmosBedLayout {
    pub fn label(self) -> &'static str {
        match self {
            Self::Layout7_1_2 => "7.1.2",
            Self::Layout7_1_4 => "7.1.4",
        }
    }

    pub fn channels(self) -> &'static [SpeakerChannel] {
        match self {
            Self::Layout7_1_2 => &[
                SpeakerChannel::L,
                SpeakerChannel::R,
                SpeakerChannel::C,
                SpeakerChannel::Lfe,
                SpeakerChannel::Ls,
                SpeakerChannel::Rs,
                SpeakerChannel::Lrs,
                SpeakerChannel::Rrs,
                SpeakerChannel::Ltf,
                SpeakerChannel::Rtf,
            ],
            Self::Layout7_1_4 => &[
                SpeakerChannel::L,
                SpeakerChannel::R,
                SpeakerChannel::C,
                SpeakerChannel::Lfe,
                SpeakerChannel::Ls,
                SpeakerChannel::Rs,
                SpeakerChannel::Lrs,
                SpeakerChannel::Rrs,
                SpeakerChannel::Ltf,
                SpeakerChannel::Rtf,
                SpeakerChannel::Ltr,
                SpeakerChannel::Rtr,
            ],
        }
    }

    pub fn contains(self, channel: SpeakerChannel) -> bool {
        self.channels().contains(&channel)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum DownmixTarget {
    Stereo2_0,
    Surround5_1,
}

impl DownmixTarget {
    pub fn output_channels(self) -> &'static [SpeakerChannel] {
        match self {
            Self::Stereo2_0 => &[SpeakerChannel::L, SpeakerChannel::R],
            Self::Surround5_1 => &[
                SpeakerChannel::L,
                SpeakerChannel::R,
                SpeakerChannel::C,
                SpeakerChannel::Lfe,
                SpeakerChannel::Ls,
                SpeakerChannel::Rs,
            ],
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum SpeakerChannel {
    L,
    R,
    C,
    Lfe,
    Ls,
    Rs,
    Lrs,
    Rrs,
    Ltf,
    Rtf,
    Ltr,
    Rtr,
}

impl SpeakerChannel {
    pub fn label(self) -> &'static str {
        match self {
            Self::L => "L",
            Self::R => "R",
            Self::C => "C",
            Self::Lfe => "LFE",
            Self::Ls => "Ls",
            Self::Rs => "Rs",
            Self::Lrs => "Lrs",
            Self::Rrs => "Rrs",
            Self::Ltf => "Ltf",
            Self::Rtf => "Rtf",
            Self::Ltr => "Ltr",
            Self::Rtr => "Rtr",
        }
    }

    pub fn is_height(self) -> bool {
        matches!(self, Self::Ltf | Self::Rtf | Self::Ltr | Self::Rtr)
    }

    pub fn is_lfe(self) -> bool {
        matches!(self, Self::Lfe)
    }

    pub fn position(self) -> CartesianPos {
        let (x, y, z) = match self {
            Self::L => (-1.0, 1.0, -1.0),
            Self::R => (1.0, 1.0, -1.0),
            Self::C => (0.0, 1.0, -1.0),
            Self::Lfe => (0.0, 0.5, -1.0),
            Self::Ls => (-1.0, 0.0, -1.0),
            Self::Rs => (1.0, 0.0, -1.0),
            Self::Lrs => (-0.8, -1.0, -1.0),
            Self::Rrs => (0.8, -1.0, -1.0),
            Self::Ltf => (-1.0, 0.7, 1.0),
            Self::Rtf => (1.0, 0.7, 1.0),
            Self::Ltr => (-1.0, -0.7, 1.0),
            Self::Rtr => (1.0, -0.7, 1.0),
        };
        CartesianPos { x, y, z }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BoundaryMode {
    Clamp,
    Reject,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum SnapMode {
    Off,
    NearestSpeaker { threshold: f64 },
    ZoneLock { height_only: bool },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum InterpolationMode {
    Step,
    Linear,
    Spherical,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CartesianPos {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl CartesianPos {
    pub fn new(x: f64, y: f64, z: f64, mode: BoundaryMode) -> Result<Self, AtmosPannerError> {
        let x = normalize_axis("X", x, mode)?;
        let y = normalize_axis("Y", y, mode)?;
        let z = normalize_axis("Z", z, mode)?;
        Ok(Self { x, y, z })
    }

    pub fn center() -> Self {
        Self {
            x: 0.0,
            y: 0.0,
            z: -1.0,
        }
    }

    pub fn is_finite(self) -> bool {
        self.x.is_finite() && self.y.is_finite() && self.z.is_finite()
    }

    pub fn magnitude(self) -> f64 {
        (self.x * self.x + self.y * self.y + self.z * self.z).sqrt()
    }

    pub fn distance_to(self, other: Self) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    pub fn clamped(self) -> Self {
        Self {
            x: self.x.clamp(-1.0, 1.0),
            y: self.y.clamp(-1.0, 1.0),
            z: self.z.clamp(-1.0, 1.0),
        }
    }

    pub fn lerp(self, other: Self, t: f64) -> Self {
        Self {
            x: self.x + (other.x - self.x) * t,
            y: self.y + (other.y - self.y) * t,
            z: self.z + (other.z - self.z) * t,
        }
        .clamped()
    }

    pub fn slerp(self, other: Self, t: f64) -> Self {
        let mag_a = self.magnitude();
        let mag_b = other.magnitude();
        if mag_a <= 1e-9 || mag_b <= 1e-9 {
            return self.lerp(other, t);
        }
        let ax = self.x / mag_a;
        let ay = self.y / mag_a;
        let az = self.z / mag_a;
        let bx = other.x / mag_b;
        let by = other.y / mag_b;
        let bz = other.z / mag_b;
        let dot = (ax * bx + ay * by + az * bz).clamp(-1.0, 1.0);
        let mag = mag_a + (mag_b - mag_a) * t;
        if dot > 0.9995 {
            let rx = ax + (bx - ax) * t;
            let ry = ay + (by - ay) * t;
            let rz = az + (bz - az) * t;
            let r_mag = (rx * rx + ry * ry + rz * rz).sqrt();
            if r_mag <= 1e-9 {
                return self.lerp(other, t);
            }
            return Self {
                x: (rx / r_mag) * mag,
                y: (ry / r_mag) * mag,
                z: (rz / r_mag) * mag,
            }
            .clamped();
        }
        if dot < -0.9995 {
            return self.lerp(other, t);
        }
        let theta = dot.acos();
        let sin_theta = theta.sin();
        if sin_theta.abs() <= 1e-9 {
            return self.lerp(other, t);
        }
        let wa = ((1.0 - t) * theta).sin() / sin_theta;
        let wb = (t * theta).sin() / sin_theta;
        Self {
            x: (ax * wa + bx * wb) * mag,
            y: (ay * wa + by * wb) * mag,
            z: (az * wa + bz * wb) * mag,
        }
        .clamped()
    }
}

fn normalize_axis(
    axis: &'static str,
    value: f64,
    mode: BoundaryMode,
) -> Result<f64, AtmosPannerError> {
    if !value.is_finite() {
        return Err(AtmosPannerError::InvalidCoordinate { axis, value });
    }
    match mode {
        BoundaryMode::Clamp => Ok(value.clamp(-1.0, 1.0)),
        BoundaryMode::Reject => {
            if !(-1.0..=1.0).contains(&value) {
                Err(AtmosPannerError::InvalidCoordinate { axis, value })
            } else {
                Ok(value)
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObjectDivergence {
    pub size_x: f64,
    pub size_y: f64,
    pub size_z: f64,
    pub diffuse: f64,
}

impl ObjectDivergence {
    pub fn point() -> Self {
        Self {
            size_x: 0.0,
            size_y: 0.0,
            size_z: 0.0,
            diffuse: 0.0,
        }
    }

    pub fn new(
        size_x: f64,
        size_y: f64,
        size_z: f64,
        diffuse: f64,
    ) -> Result<Self, AtmosPannerError> {
        validate_unit("size_x", size_x)?;
        validate_unit("size_y", size_y)?;
        validate_unit("size_z", size_z)?;
        validate_unit("diffuse", diffuse)?;
        Ok(Self {
            size_x,
            size_y,
            size_z,
            diffuse,
        })
    }

    pub fn effective_spread(self) -> f64 {
        let spatial = (self.size_x + self.size_y + self.size_z) / 3.0;
        (spatial * 0.7 + self.diffuse * 0.3).clamp(0.0, 1.0)
    }

    pub fn lerp(self, other: Self, t: f64) -> Self {
        Self {
            size_x: (self.size_x + (other.size_x - self.size_x) * t).clamp(0.0, 1.0),
            size_y: (self.size_y + (other.size_y - self.size_y) * t).clamp(0.0, 1.0),
            size_z: (self.size_z + (other.size_z - self.size_z) * t).clamp(0.0, 1.0),
            diffuse: (self.diffuse + (other.diffuse - self.diffuse) * t).clamp(0.0, 1.0),
        }
    }
}

fn validate_unit(axis: &'static str, value: f64) -> Result<(), AtmosPannerError> {
    if !value.is_finite() || !(0.0..=1.0).contains(&value) {
        return Err(AtmosPannerError::InvalidDivergence { axis, value });
    }
    Ok(())
}

pub fn validate_gain_db(value: f64) -> Result<f64, AtmosPannerError> {
    if !value.is_finite() || !(-120.0..=24.0).contains(&value) {
        return Err(AtmosPannerError::InvalidGainDb { value });
    }
    Ok(value)
}

pub fn db_to_linear(db: f64) -> f64 {
    if db <= -120.0 {
        0.0
    } else {
        10.0_f64.powf(db / 20.0)
    }
}

pub fn linear_to_db(linear: f64) -> f64 {
    if linear <= 1e-6 {
        -120.0
    } else {
        20.0 * linear.log10()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeightLayerWeights {
    pub floor: f64,
    pub ceiling: f64,
}

impl HeightLayerWeights {
    pub fn from_z(z: f64) -> Self {
        let norm = ((z.clamp(-1.0, 1.0) + 1.0) * 0.5).clamp(0.0, 1.0);
        let angle = norm * std::f64::consts::FRAC_PI_2;
        Self {
            floor: angle.cos(),
            ceiling: angle.sin(),
        }
    }

    pub fn energy_sum(self) -> f64 {
        self.floor * self.floor + self.ceiling * self.ceiling
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OffAxisAttenuation {
    pub distance_factor: f64,
    pub azimuth_atten: f64,
    pub elevation_atten: f64,
    pub combined_gain: f64,
}

pub fn compute_off_axis_attenuation(pos: CartesianPos) -> OffAxisAttenuation {
    let clamped = pos.clamped();
    let dist = (clamped.x * clamped.x + clamped.y * clamped.y).sqrt();
    let distance_factor = 1.0 / (1.0 + 0.15 * dist);
    let rear_ratio = ((-clamped.y).max(0.0)).clamp(0.0, 1.0);
    let azimuth_atten = 1.0 - 0.18 * rear_ratio;
    let elevation_norm = ((clamped.z + 1.0) * 0.5).clamp(0.0, 1.0);
    let elevation_atten = 1.0 - 0.10 * elevation_norm;
    let combined_gain = (distance_factor * azimuth_atten * elevation_atten).clamp(0.25, 1.0);
    OffAxisAttenuation {
        distance_factor,
        azimuth_atten,
        elevation_atten,
        combined_gain,
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct BedBus {
    pub layout: AtmosBedLayout,
    pub trim_db: f64,
    pub lfe_send_db: f64,
    pub routing: BTreeMap<SpeakerChannel, f64>,
}

impl BedBus {
    pub fn new(layout: AtmosBedLayout) -> Self {
        let mut routing = BTreeMap::new();
        for &channel in layout.channels() {
            routing.insert(channel, 0.0);
        }
        Self {
            layout,
            trim_db: 0.0,
            lfe_send_db: -6.0,
            routing,
        }
    }

    pub fn set_channel_gain_db(
        &mut self,
        channel: SpeakerChannel,
        gain_db: f64,
    ) -> Result<(), AtmosPannerError> {
        if !self.layout.contains(channel) {
            return Err(AtmosPannerError::InvalidChannelForLayout {
                layout: self.layout,
                channel,
            });
        }
        let valid = validate_gain_db(gain_db)?;
        self.routing.insert(channel, valid);
        Ok(())
    }

    pub fn set_trim_db(&mut self, trim_db: f64) -> Result<(), AtmosPannerError> {
        self.trim_db = validate_gain_db(trim_db)?;
        Ok(())
    }

    pub fn set_lfe_send_db(&mut self, lfe_send_db: f64) -> Result<(), AtmosPannerError> {
        self.lfe_send_db = validate_gain_db(lfe_send_db)?;
        Ok(())
    }

    pub fn effective_gains(&self) -> BTreeMap<SpeakerChannel, f64> {
        let trim_lin = db_to_linear(self.trim_db);
        let lfe_lin = db_to_linear(self.lfe_send_db);
        let mut out = BTreeMap::new();
        for &channel in self.layout.channels() {
            let ch_db = self.routing.get(&channel).copied().unwrap_or(-120.0);
            let mut lin = db_to_linear(ch_db) * trim_lin;
            if channel.is_lfe() {
                lin *= lfe_lin;
            }
            out.insert(channel, lin);
        }
        out
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObjectPannerConfig {
    pub snap_mode: SnapMode,
    pub boundary_mode: BoundaryMode,
    pub lfe_bleed_disabled: bool,
    pub normalize_energy: bool,
    pub ceiling_db: f64,
}

impl Default for ObjectPannerConfig {
    fn default() -> Self {
        Self {
            snap_mode: SnapMode::Off,
            boundary_mode: BoundaryMode::Clamp,
            lfe_bleed_disabled: true,
            normalize_energy: true,
            ceiling_db: -0.1,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObjectGainDistribution {
    pub object_id: u32,
    pub effective_pos: CartesianPos,
    pub height_weights: HeightLayerWeights,
    pub off_axis: OffAxisAttenuation,
    pub channel_gains: BTreeMap<SpeakerChannel, f64>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AtmosObject {
    pub id: u32,
    pub name: String,
    pub pos: CartesianPos,
    pub divergence: ObjectDivergence,
    pub gain_db: f64,
    pub muted: bool,
    pub lfe_send: f64,
}

impl AtmosObject {
    pub fn new(
        id: u32,
        name: String,
        pos: CartesianPos,
        divergence: ObjectDivergence,
        gain_db: f64,
    ) -> Result<Self, AtmosPannerError> {
        let valid_db = validate_gain_db(gain_db)?;
        Ok(Self {
            id,
            name,
            pos,
            divergence,
            gain_db: valid_db,
            muted: false,
            lfe_send: 0.0,
        })
    }

    pub fn set_lfe_send(&mut self, value: f64) -> Result<(), AtmosPannerError> {
        if !value.is_finite() || !(0.0..=1.0).contains(&value) {
            return Err(AtmosPannerError::InvalidLfeSend { value });
        }
        self.lfe_send = value;
        Ok(())
    }

    pub fn effective_position(
        &self,
        layout: AtmosBedLayout,
        snap_mode: SnapMode,
    ) -> Result<CartesianPos, AtmosPannerError> {
        match snap_mode {
            SnapMode::Off => Ok(self.pos),
            SnapMode::NearestSpeaker { threshold } => {
                if !threshold.is_finite() || threshold < 0.0 {
                    return Err(AtmosPannerError::InvalidThreshold { value: threshold });
                }
                let mut best_pos = self.pos;
                let mut best_dist = f64::INFINITY;
                for &channel in layout.channels() {
                    if channel.is_lfe() {
                        continue;
                    }
                    let sp = channel.position();
                    let dist = self.pos.distance_to(sp);
                    if dist < best_dist {
                        best_dist = dist;
                        best_pos = sp;
                    }
                }
                if best_dist <= threshold {
                    Ok(best_pos)
                } else {
                    Ok(self.pos)
                }
            }
            SnapMode::ZoneLock { height_only } => {
                if height_only {
                    Ok(CartesianPos {
                        x: self.pos.x,
                        y: self.pos.y,
                        z: 1.0,
                    })
                } else {
                    Ok(CartesianPos {
                        x: self.pos.x,
                        y: self.pos.y,
                        z: -1.0,
                    })
                }
            }
        }
    }

    pub fn compute_gains(
        &self,
        layout: AtmosBedLayout,
        config: &ObjectPannerConfig,
    ) -> Result<ObjectGainDistribution, AtmosPannerError> {
        let checked_pos =
            CartesianPos::new(self.pos.x, self.pos.y, self.pos.z, config.boundary_mode)?;
        let temp_obj = Self {
            id: self.id,
            name: self.name.clone(),
            pos: checked_pos,
            divergence: self.divergence,
            gain_db: self.gain_db,
            muted: self.muted,
            lfe_send: self.lfe_send,
        };
        let eff_pos = temp_obj.effective_position(layout, config.snap_mode)?;
        let height_weights = HeightLayerWeights::from_z(eff_pos.z);
        let off_axis = compute_off_axis_attenuation(eff_pos);
        let mut gains = BTreeMap::new();
        for &channel in layout.channels() {
            gains.insert(channel, 0.0);
        }
        if self.muted {
            return Ok(ObjectGainDistribution {
                object_id: self.id,
                effective_pos: eff_pos,
                height_weights,
                off_axis,
                channel_gains: gains,
            });
        }
        let spread = self.divergence.effective_spread();
        let sharpness = 1.0 + (1.0 - spread) * 5.0;
        let non_lfe_channels: Vec<SpeakerChannel> = layout
            .channels()
            .iter()
            .copied()
            .filter(|ch| !ch.is_lfe())
            .collect();
        let uniform = if non_lfe_channels.is_empty() {
            0.0
        } else {
            1.0 / (non_lfe_channels.len() as f64)
        };
        let mut raw_energy = 0.0;
        for &channel in &non_lfe_channels {
            let sp = channel.position();
            let dx = eff_pos.x - sp.x;
            let dy = eff_pos.y - sp.y;
            let plane_dist = (dx * dx + dy * dy).sqrt();
            let base_weight = 1.0 / (0.15 + plane_dist).powf(sharpness);
            let layer_weight = if channel.is_height() {
                height_weights.ceiling
            } else {
                height_weights.floor
            };
            let blended = (base_weight * (1.0 - spread) + uniform * spread) * layer_weight;
            gains.insert(channel, blended);
            raw_energy += blended * blended;
        }
        let obj_lin = db_to_linear(self.gain_db) * off_axis.combined_gain;
        if config.normalize_energy && raw_energy > 1e-12 {
            let norm = 1.0 / raw_energy.sqrt();
            for &channel in &non_lfe_channels {
                if let Some(entry) = gains.get_mut(&channel) {
                    *entry *= norm * obj_lin;
                }
            }
        } else {
            for &channel in &non_lfe_channels {
                if let Some(entry) = gains.get_mut(&channel) {
                    *entry *= obj_lin;
                }
            }
        }
        if !config.lfe_bleed_disabled && layout.contains(SpeakerChannel::Lfe) {
            gains.insert(
                SpeakerChannel::Lfe,
                self.lfe_send * db_to_linear(self.gain_db),
            );
        }
        Ok(ObjectGainDistribution {
            object_id: self.id,
            effective_pos: eff_pos,
            height_weights,
            off_axis,
            channel_gains: gains,
        })
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ObjectKeyframe {
    pub sample_frame: u64,
    pub pos: CartesianPos,
    pub divergence: ObjectDivergence,
    pub gain_db: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct ObjectTimeline {
    pub object_id: u32,
    pub mode: InterpolationMode,
    pub keyframes: Vec<ObjectKeyframe>,
}

impl ObjectTimeline {
    pub fn new(object_id: u32, mode: InterpolationMode) -> Self {
        Self {
            object_id,
            mode,
            keyframes: Vec::new(),
        }
    }

    pub fn push_keyframe(&mut self, keyframe: ObjectKeyframe) -> Result<(), AtmosPannerError> {
        let _ = validate_gain_db(keyframe.gain_db)?;
        let _ = ObjectDivergence::new(
            keyframe.divergence.size_x,
            keyframe.divergence.size_y,
            keyframe.divergence.size_z,
            keyframe.divergence.diffuse,
        )?;
        if !keyframe.pos.is_finite() {
            return Err(AtmosPannerError::InvalidCoordinate {
                axis: "X/Y/Z",
                value: f64::NAN,
            });
        }
        if let Some(last) = self.keyframes.last()
            && keyframe.sample_frame <= last.sample_frame
        {
            return Err(AtmosPannerError::NonMonotonicTimestamp {
                object_id: self.object_id,
                prev: last.sample_frame,
                next: keyframe.sample_frame,
            });
        }
        self.keyframes.push(keyframe);
        Ok(())
    }

    pub fn sample_at(&self, frame: u64) -> Result<ObjectKeyframe, AtmosPannerError> {
        let Some(first) = self.keyframes.first() else {
            return Err(AtmosPannerError::EmptyAutomation {
                object_id: self.object_id,
            });
        };
        if frame <= first.sample_frame {
            return Ok(*first);
        }
        let Some(last) = self.keyframes.last() else {
            return Err(AtmosPannerError::EmptyAutomation {
                object_id: self.object_id,
            });
        };
        if frame >= last.sample_frame {
            return Ok(*last);
        }
        let idx = self
            .keyframes
            .partition_point(|kf| kf.sample_frame <= frame);
        let prev = self.keyframes[idx - 1];
        let next = self.keyframes[idx];
        let span = (next.sample_frame - prev.sample_frame) as f64;
        let t = ((frame - prev.sample_frame) as f64 / span).clamp(0.0, 1.0);
        let (pos, divergence, gain_db) = match self.mode {
            InterpolationMode::Step => (prev.pos, prev.divergence, prev.gain_db),
            InterpolationMode::Linear => (
                prev.pos.lerp(next.pos, t),
                prev.divergence.lerp(next.divergence, t),
                prev.gain_db + (next.gain_db - prev.gain_db) * t,
            ),
            InterpolationMode::Spherical => (
                prev.pos.slerp(next.pos, t),
                prev.divergence.lerp(next.divergence, t),
                prev.gain_db + (next.gain_db - prev.gain_db) * t,
            ),
        };
        Ok(ObjectKeyframe {
            sample_frame: frame,
            pos,
            divergence,
            gain_db,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct DownmixMatrix {
    pub target: DownmixTarget,
    pub rows: BTreeMap<SpeakerChannel, BTreeMap<SpeakerChannel, f64>>,
}

impl DownmixMatrix {
    pub fn energy_conserving(target: DownmixTarget) -> Self {
        let inv_sqrt2 = std::f64::consts::FRAC_1_SQRT_2;
        let mut rows: BTreeMap<SpeakerChannel, BTreeMap<SpeakerChannel, f64>> = BTreeMap::new();
        match target {
            DownmixTarget::Surround5_1 => {
                let mut l_row = BTreeMap::new();
                l_row.insert(SpeakerChannel::L, 1.0);
                l_row.insert(SpeakerChannel::Ltf, inv_sqrt2);
                rows.insert(SpeakerChannel::L, l_row);

                let mut r_row = BTreeMap::new();
                r_row.insert(SpeakerChannel::R, 1.0);
                r_row.insert(SpeakerChannel::Rtf, inv_sqrt2);
                rows.insert(SpeakerChannel::R, r_row);

                let mut c_row = BTreeMap::new();
                c_row.insert(SpeakerChannel::C, 1.0);
                rows.insert(SpeakerChannel::C, c_row);

                let mut lfe_row = BTreeMap::new();
                lfe_row.insert(SpeakerChannel::Lfe, 1.0);
                rows.insert(SpeakerChannel::Lfe, lfe_row);

                let mut ls_row = BTreeMap::new();
                ls_row.insert(SpeakerChannel::Ls, inv_sqrt2);
                ls_row.insert(SpeakerChannel::Lrs, inv_sqrt2);
                ls_row.insert(SpeakerChannel::Ltr, inv_sqrt2);
                rows.insert(SpeakerChannel::Ls, ls_row);

                let mut rs_row = BTreeMap::new();
                rs_row.insert(SpeakerChannel::Rs, inv_sqrt2);
                rs_row.insert(SpeakerChannel::Rrs, inv_sqrt2);
                rs_row.insert(SpeakerChannel::Rtr, inv_sqrt2);
                rows.insert(SpeakerChannel::Rs, rs_row);
            }
            DownmixTarget::Stereo2_0 => {
                let mut l_row = BTreeMap::new();
                l_row.insert(SpeakerChannel::L, 1.0);
                l_row.insert(SpeakerChannel::C, inv_sqrt2);
                l_row.insert(SpeakerChannel::Ls, inv_sqrt2);
                l_row.insert(SpeakerChannel::Lrs, 0.5);
                l_row.insert(SpeakerChannel::Ltf, inv_sqrt2);
                l_row.insert(SpeakerChannel::Ltr, 0.5);
                rows.insert(SpeakerChannel::L, l_row);

                let mut r_row = BTreeMap::new();
                r_row.insert(SpeakerChannel::R, 1.0);
                r_row.insert(SpeakerChannel::C, inv_sqrt2);
                r_row.insert(SpeakerChannel::Rs, inv_sqrt2);
                r_row.insert(SpeakerChannel::Rrs, 0.5);
                r_row.insert(SpeakerChannel::Rtf, inv_sqrt2);
                r_row.insert(SpeakerChannel::Rtr, 0.5);
                rows.insert(SpeakerChannel::R, r_row);
            }
        }
        Self { target, rows }
    }

    pub fn apply(&self, input: &BTreeMap<SpeakerChannel, f64>) -> BTreeMap<SpeakerChannel, f64> {
        let mut output = BTreeMap::new();
        for &out_ch in self.target.output_channels() {
            let mut sum = 0.0;
            if let Some(row) = self.rows.get(&out_ch) {
                for (in_ch, coeff) in row {
                    if let Some(val) = input.get(in_ch) {
                        sum += val * coeff;
                    }
                }
            }
            output.insert(out_ch, sum);
        }
        output
    }

    pub fn energy_norm_factor(&self, input: &BTreeMap<SpeakerChannel, f64>) -> f64 {
        let mut in_energy = 0.0;
        for (ch, val) in input {
            if self.target == DownmixTarget::Stereo2_0 && ch.is_lfe() {
                continue;
            }
            in_energy += val * val;
        }
        let raw_out = self.apply(input);
        let mut out_energy = 0.0;
        for val in raw_out.values() {
            out_energy += val * val;
        }
        if in_energy <= 1e-12 || out_energy <= 1e-12 {
            1.0
        } else {
            (in_energy / out_energy).sqrt()
        }
    }

    pub fn apply_energy_conserved(
        &self,
        input: &BTreeMap<SpeakerChannel, f64>,
    ) -> BTreeMap<SpeakerChannel, f64> {
        let raw = self.apply(input);
        let factor = self.energy_norm_factor(input);
        raw.into_iter().map(|(ch, v)| (ch, v * factor)).collect()
    }
}

pub fn total_signal_energy(gains: &BTreeMap<SpeakerChannel, f64>, exclude_lfe: bool) -> f64 {
    gains
        .iter()
        .filter(|(ch, _)| !(exclude_lfe && ch.is_lfe()))
        .map(|(_, v)| v * v)
        .sum()
}

#[derive(Debug, Clone, PartialEq)]
pub struct OverloadEvent {
    pub channel: SpeakerChannel,
    pub peak_linear: f64,
    pub peak_db: f64,
    pub reduction_db: f64,
    pub clamped_linear: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct LimiterReport {
    pub ceiling_db: f64,
    pub ceiling_linear: f64,
    pub events: Vec<OverloadEvent>,
    pub max_peak_db: f64,
    pub has_overload: bool,
}

pub fn detect_and_limit(
    gains: &BTreeMap<SpeakerChannel, f64>,
    ceiling_db: f64,
) -> Result<(BTreeMap<SpeakerChannel, f64>, LimiterReport), AtmosPannerError> {
    let valid_ceiling_db = validate_gain_db(ceiling_db)?;
    let ceiling_linear = db_to_linear(valid_ceiling_db);
    let mut limited = BTreeMap::new();
    let mut events = Vec::new();
    let mut max_peak_db = -120.0_f64;

    for (&channel, &val) in gains {
        let abs_val = val.abs();
        let peak_db = linear_to_db(abs_val);
        if peak_db > max_peak_db {
            max_peak_db = peak_db;
        }
        if abs_val > ceiling_linear {
            let clamped = ceiling_linear.copysign(val);
            let reduction_db = peak_db - valid_ceiling_db;
            events.push(OverloadEvent {
                channel,
                peak_linear: abs_val,
                peak_db,
                reduction_db,
                clamped_linear: clamped,
            });
            limited.insert(channel, clamped);
        } else {
            limited.insert(channel, val);
        }
    }

    let has_overload = !events.is_empty();
    Ok((
        limited,
        LimiterReport {
            ceiling_db: valid_ceiling_db,
            ceiling_linear,
            events,
            max_peak_db,
            has_overload,
        },
    ))
}

#[derive(Debug, Clone, PartialEq)]
pub struct AtmosSessionSnapshot {
    pub sample_frame: u64,
    pub sample_rate: u32,
    pub bed_layout: AtmosBedLayout,
    pub object_count: usize,
    pub bed_gains: BTreeMap<SpeakerChannel, f64>,
    pub object_gains: BTreeMap<u32, BTreeMap<SpeakerChannel, f64>>,
    pub summed_gains: BTreeMap<SpeakerChannel, f64>,
    pub limited_gains: BTreeMap<SpeakerChannel, f64>,
    pub limiter_report: LimiterReport,
    pub downmix_5_1: BTreeMap<SpeakerChannel, f64>,
    pub downmix_2_0: BTreeMap<SpeakerChannel, f64>,
    pub total_energy_in: f64,
    pub total_energy_out_5_1: f64,
    pub total_energy_out_2_0: f64,
    pub snapshot_digest: u64,
}

#[derive(Debug, Clone)]
pub struct AtmosPannerEngine {
    pub sample_rate: u32,
    pub bed: BedBus,
    pub config: ObjectPannerConfig,
    objects: BTreeMap<u32, AtmosObject>,
    timelines: BTreeMap<u32, ObjectTimeline>,
    snapshots: Vec<AtmosSessionSnapshot>,
}

impl AtmosPannerEngine {
    pub fn new(
        sample_rate: u32,
        layout: AtmosBedLayout,
        config: ObjectPannerConfig,
    ) -> Result<Self, AtmosPannerError> {
        if sample_rate == 0 {
            return Err(AtmosPannerError::InvalidSampleRate { sample_rate });
        }
        let _ = validate_gain_db(config.ceiling_db)?;
        Ok(Self {
            sample_rate,
            bed: BedBus::new(layout),
            config,
            objects: BTreeMap::new(),
            timelines: BTreeMap::new(),
            snapshots: Vec::new(),
        })
    }

    pub fn add_object(&mut self, obj: AtmosObject) -> Result<(), AtmosPannerError> {
        if self.objects.contains_key(&obj.id) {
            return Err(AtmosPannerError::DuplicateObject { id: obj.id });
        }
        self.objects.insert(obj.id, obj);
        Ok(())
    }

    pub fn get_object(&self, id: u32) -> Result<&AtmosObject, AtmosPannerError> {
        self.objects
            .get(&id)
            .ok_or(AtmosPannerError::ObjectNotFound { id })
    }

    pub fn set_timeline(
        &mut self,
        object_id: u32,
        timeline: ObjectTimeline,
    ) -> Result<(), AtmosPannerError> {
        if !self.objects.contains_key(&object_id) {
            return Err(AtmosPannerError::ObjectNotFound { id: object_id });
        }
        if timeline.object_id != object_id {
            return Err(AtmosPannerError::MismatchedObjectId {
                expected: object_id,
                found: timeline.object_id,
            });
        }
        self.timelines.insert(object_id, timeline);
        Ok(())
    }

    pub fn render_snapshot(
        &mut self,
        sample_frame: u64,
    ) -> Result<AtmosSessionSnapshot, AtmosPannerError> {
        let bed_gains = self.bed.effective_gains();
        let mut summed_gains = bed_gains.clone();
        let mut object_gains = BTreeMap::new();

        for (&obj_id, obj) in &self.objects {
            let mut active = obj.clone();
            if let Some(timeline) = self.timelines.get(&obj_id) {
                let kf = timeline.sample_at(sample_frame)?;
                active.pos = kf.pos;
                active.divergence = kf.divergence;
                active.gain_db = kf.gain_db;
            }
            let dist = active.compute_gains(self.bed.layout, &self.config)?;
            for (&ch, &val) in &dist.channel_gains {
                *summed_gains.entry(ch).or_insert(0.0) += val;
            }
            object_gains.insert(obj_id, dist.channel_gains);
        }

        let (limited_gains, limiter_report) =
            detect_and_limit(&summed_gains, self.config.ceiling_db)?;
        let dm_5_1 = DownmixMatrix::energy_conserving(DownmixTarget::Surround5_1);
        let dm_2_0 = DownmixMatrix::energy_conserving(DownmixTarget::Stereo2_0);
        let downmix_5_1 = dm_5_1.apply_energy_conserved(&limited_gains);
        let downmix_2_0 = dm_2_0.apply_energy_conserved(&limited_gains);
        let total_energy_in = total_signal_energy(&limited_gains, false);
        let total_energy_out_5_1 = total_signal_energy(&downmix_5_1, false);
        let total_energy_out_2_0 = total_signal_energy(&downmix_2_0, true);
        let snapshot_digest = compute_snapshot_digest(
            sample_frame,
            self.sample_rate,
            self.bed.layout,
            &limited_gains,
            &downmix_5_1,
            &downmix_2_0,
        );

        let snapshot = AtmosSessionSnapshot {
            sample_frame,
            sample_rate: self.sample_rate,
            bed_layout: self.bed.layout,
            object_count: self.objects.len(),
            bed_gains,
            object_gains,
            summed_gains,
            limited_gains,
            limiter_report,
            downmix_5_1,
            downmix_2_0,
            total_energy_in,
            total_energy_out_5_1,
            total_energy_out_2_0,
            snapshot_digest,
        };
        self.snapshots.push(snapshot.clone());
        Ok(snapshot)
    }

    pub fn audit_snapshot(&self, index: usize) -> Result<&AtmosSessionSnapshot, AtmosPannerError> {
        let total = self.snapshots.len();
        self.snapshots
            .get(index)
            .ok_or(AtmosPannerError::InvalidSnapshotIndex { index, total })
    }

    pub fn snapshots(&self) -> &[AtmosSessionSnapshot] {
        &self.snapshots
    }
}

fn fnv1a_update(hash: &mut u64, bytes: &[u8]) {
    for &b in bytes {
        *hash ^= u64::from(b);
        *hash = hash.wrapping_mul(0x0000_0100_0000_01B3);
    }
}

fn compute_snapshot_digest(
    sample_frame: u64,
    sample_rate: u32,
    layout: AtmosBedLayout,
    limited_gains: &BTreeMap<SpeakerChannel, f64>,
    downmix_5_1: &BTreeMap<SpeakerChannel, f64>,
    downmix_2_0: &BTreeMap<SpeakerChannel, f64>,
) -> u64 {
    let mut hash = 0xCBF2_9CE4_8422_2325_u64;
    fnv1a_update(&mut hash, &sample_frame.to_le_bytes());
    fnv1a_update(&mut hash, &sample_rate.to_le_bytes());
    fnv1a_update(&mut hash, layout.label().as_bytes());
    for (&ch, &val) in limited_gains {
        fnv1a_update(&mut hash, ch.label().as_bytes());
        fnv1a_update(&mut hash, &val.to_bits().to_le_bytes());
    }
    for (&ch, &val) in downmix_5_1 {
        fnv1a_update(&mut hash, ch.label().as_bytes());
        fnv1a_update(&mut hash, &val.to_bits().to_le_bytes());
    }
    for (&ch, &val) in downmix_2_0 {
        fnv1a_update(&mut hash, ch.label().as_bytes());
        fnv1a_update(&mut hash, &val.to_bits().to_le_bytes());
    }
    hash
}

#[cfg(test)]
mod tests;
