use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::f64::consts::PI;
use std::fmt;

const SCHEMA_MAJOR: u32 = 1;
const SCHEMA_MINOR: u32 = 0;
const MIN_ROOM_DIM_M: f64 = 1.5;
const MAX_ROOM_DIM_M: f64 = 60.0;
const MIN_RT60_S: f64 = 0.08;
const MAX_RT60_S: f64 = 5.0;
const MIN_SPEAKER_DIST_M: f64 = 0.25;
const MAX_SPEAKER_DIST_M: f64 = 40.0;
const MAX_DELAY_MS: f64 = 200.0;
const MIN_TRIM_DB: f64 = -24.0;
const MAX_TRIM_DB: f64 = 12.0;
const MIN_TARGET_SPL_DB: f64 = 50.0;
const MAX_TARGET_SPL_DB: f64 = 105.0;
const MIN_FREQ_HZ: f64 = 10.0;
const MAX_FREQ_HZ: f64 = 24000.0;
const MIN_Q: f64 = 0.25;
const MAX_Q: f64 = 24.0;
const MAX_PEQ_BANDS: usize = 32;
const DEFAULT_SAMPLE_RATE_HZ: u32 = 48000;
const LFE_OFFSET_DB: f64 = 10.0;
const DEFAULT_PHASE_REF_HZ: f64 = 80.0;
const EPS: f64 = 1e-9;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CalibrationError {
    InvalidRoom(String),
    InvalidEnvironment(String),
    InvalidSampleRate(u32),
    EmptySpeakerLayout,
    DuplicateSpeakerId(String),
    SpeakerNotFound(String),
    InvalidSpeaker(String, String),
    InvalidDelayAnchor(String),
    DelayOutOfRange(String, String),
    InvalidSpl(String, String),
    InvalidPeqBand(String, usize, String),
    InvalidCurve(String),
    InvalidConstraints(String),
    TooManyBands(String, usize),
    InvalidProfile(String),
    IncompatibleProfiles(String),
}

impl fmt::Display for CalibrationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidRoom(msg) => write!(f, "听音室尺寸参数无效：{msg}"),
            Self::InvalidEnvironment(msg) => write!(f, "环境参数无效：{msg}"),
            Self::InvalidSampleRate(sr) => write!(f, "采样率无效：{sr} Hz"),
            Self::EmptySpeakerLayout => write!(f, "音箱布局为空，至少需要一个声道"),
            Self::DuplicateSpeakerId(id) => write!(f, "重复音箱标识：{id}"),
            Self::SpeakerNotFound(id) => write!(f, "未找到音箱：{id}"),
            Self::InvalidSpeaker(id, msg) => write!(f, "音箱配置无效（{id}）：{msg}"),
            Self::InvalidDelayAnchor(msg) => write!(f, "延迟基准无效：{msg}"),
            Self::DelayOutOfRange(id, ms) => write!(f, "延迟超限（{id}）：{ms} ms"),
            Self::InvalidSpl(id, msg) => write!(f, "声压参数无效（{id}）：{msg}"),
            Self::InvalidPeqBand(id, idx, msg) => write!(f, "均衡频段无效（{id}，#{idx}）：{msg}"),
            Self::InvalidCurve(msg) => write!(f, "频响曲线无效：{msg}"),
            Self::InvalidConstraints(msg) => write!(f, "均衡约束无效：{msg}"),
            Self::TooManyBands(id, n) => write!(f, "音箱 {id} 频段数超限：{n} > {MAX_PEQ_BANDS}"),
            Self::InvalidProfile(msg) => write!(f, "校准档案无效：{msg}"),
            Self::IncompatibleProfiles(msg) => write!(f, "档案不兼容：{msg}"),
        }
    }
}

impl Error for CalibrationError {}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerLayer {
    EarLevel,
    Height,
    LowFrequency,
}

impl SpeakerLayer {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::EarLevel => "耳平层",
            Self::Height => "天空层",
            Self::LowFrequency => "超低音层",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerRole {
    FrontLeft,
    FrontRight,
    Center,
    Lfe,
    SideLeft,
    SideRight,
    RearLeft,
    RearRight,
    FrontWideLeft,
    FrontWideRight,
    TopFrontLeft,
    TopFrontRight,
    TopMiddleLeft,
    TopMiddleRight,
    TopRearLeft,
    TopRearRight,
}

impl SpeakerRole {
    pub fn code(self) -> &'static str {
        match self {
            Self::FrontLeft => "L",
            Self::FrontRight => "R",
            Self::Center => "C",
            Self::Lfe => "LFE",
            Self::SideLeft => "Ls",
            Self::SideRight => "Rs",
            Self::RearLeft => "Lrs",
            Self::RearRight => "Rrs",
            Self::FrontWideLeft => "Lw",
            Self::FrontWideRight => "Rw",
            Self::TopFrontLeft => "Tfl",
            Self::TopFrontRight => "Tfr",
            Self::TopMiddleLeft => "Tml",
            Self::TopMiddleRight => "Tmr",
            Self::TopRearLeft => "Trl",
            Self::TopRearRight => "Trr",
        }
    }

    pub fn layer(self) -> SpeakerLayer {
        match self {
            Self::Lfe => SpeakerLayer::LowFrequency,
            Self::TopFrontLeft
            | Self::TopFrontRight
            | Self::TopMiddleLeft
            | Self::TopMiddleRight
            | Self::TopRearLeft
            | Self::TopRearRight => SpeakerLayer::Height,
            _ => SpeakerLayer::EarLevel,
        }
    }

    pub fn is_subwoofer(self) -> bool {
        matches!(self, Self::Lfe)
    }

    pub fn nominal_azimuth_deg(self) -> f64 {
        match self {
            Self::Center => 0.0,
            Self::FrontLeft => -30.0,
            Self::FrontRight => 30.0,
            Self::FrontWideLeft => -60.0,
            Self::FrontWideRight => 60.0,
            Self::SideLeft => -100.0,
            Self::SideRight => 100.0,
            Self::RearLeft => -140.0,
            Self::RearRight => 140.0,
            Self::TopFrontLeft => -45.0,
            Self::TopFrontRight => 45.0,
            Self::TopMiddleLeft => -90.0,
            Self::TopMiddleRight => 90.0,
            Self::TopRearLeft => -135.0,
            Self::TopRearRight => 135.0,
            Self::Lfe => 20.0,
        }
    }

    pub fn nominal_elevation_deg(self) -> f64 {
        match self {
            Self::TopFrontLeft | Self::TopFrontRight | Self::TopRearLeft | Self::TopRearRight => {
                45.0
            }
            Self::TopMiddleLeft | Self::TopMiddleRight => 70.0,
            Self::Lfe => -20.0,
            _ => 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerLayoutPreset {
    Stereo2_0,
    Surround5_1,
    Surround7_1,
    Atmos5_1_4,
    Atmos7_1_4,
    Atmos9_1_6,
    Custom,
}

impl SpeakerLayoutPreset {
    pub fn label(self) -> &'static str {
        match self {
            Self::Stereo2_0 => "2.0",
            Self::Surround5_1 => "5.1",
            Self::Surround7_1 => "7.1",
            Self::Atmos5_1_4 => "5.1.4",
            Self::Atmos7_1_4 => "7.1.4",
            Self::Atmos9_1_6 => "9.1.6",
            Self::Custom => "自定义",
        }
    }

    pub fn roles(self) -> Vec<SpeakerRole> {
        use SpeakerRole::*;
        match self {
            Self::Stereo2_0 => vec![FrontLeft, FrontRight],
            Self::Surround5_1 => vec![FrontLeft, FrontRight, Center, Lfe, SideLeft, SideRight],
            Self::Surround7_1 => vec![
                FrontLeft, FrontRight, Center, Lfe, SideLeft, SideRight, RearLeft, RearRight,
            ],
            Self::Atmos5_1_4 => vec![
                FrontLeft,
                FrontRight,
                Center,
                Lfe,
                SideLeft,
                SideRight,
                TopFrontLeft,
                TopFrontRight,
                TopRearLeft,
                TopRearRight,
            ],
            Self::Atmos7_1_4 => vec![
                FrontLeft,
                FrontRight,
                Center,
                Lfe,
                SideLeft,
                SideRight,
                RearLeft,
                RearRight,
                TopFrontLeft,
                TopFrontRight,
                TopRearLeft,
                TopRearRight,
            ],
            Self::Atmos9_1_6 => vec![
                FrontLeft,
                FrontRight,
                Center,
                Lfe,
                FrontWideLeft,
                FrontWideRight,
                SideLeft,
                SideRight,
                RearLeft,
                RearRight,
                TopFrontLeft,
                TopFrontRight,
                TopMiddleLeft,
                TopMiddleRight,
                TopRearLeft,
                TopRearRight,
            ],
            Self::Custom => Vec::new(),
        }
    }

    pub fn build_nominal_speakers(
        self,
        radius_m: f64,
        height_m: f64,
    ) -> Result<Vec<SpeakerEndpoint>, CalibrationError> {
        if !radius_m.is_finite() || !(MIN_SPEAKER_DIST_M..=MAX_SPEAKER_DIST_M).contains(&radius_m) {
            return Err(CalibrationError::InvalidSpeaker(
                "布局预设".into(),
                "监听半径超出有效范围".into(),
            ));
        }
        let roles = self.roles();
        if roles.is_empty() {
            return Err(CalibrationError::EmptySpeakerLayout);
        }
        Ok(roles
            .into_iter()
            .map(|role| {
                let az = role.nominal_azimuth_deg().to_radians();
                let z = match role.layer() {
                    SpeakerLayer::Height => height_m,
                    SpeakerLayer::LowFrequency => -0.65,
                    SpeakerLayer::EarLevel => 0.0,
                };
                let pos = AcousticCoord3D::new(radius_m * az.sin(), radius_m * az.cos(), z);
                SpeakerEndpoint {
                    id: role.code().into(),
                    role,
                    nominal_position: pos,
                    measured_position: pos,
                    sensitivity_db_spl: 88.0,
                    max_spl_db: 112.0,
                    crossover_hz: if role.is_subwoofer() { 120.0 } else { 80.0 },
                    internal_group_delay_ms: if role.is_subwoofer() { 2.5 } else { 0.0 },
                    polarity_inverted: false,
                    bass_managed: !role.is_subwoofer(),
                }
            })
            .collect())
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AcousticCoord3D {
    pub x_m: f64,
    pub y_m: f64,
    pub z_m: f64,
}

impl AcousticCoord3D {
    pub fn new(x_m: f64, y_m: f64, z_m: f64) -> Self {
        Self { x_m, y_m, z_m }
    }

    pub fn origin() -> Self {
        Self::new(0.0, 0.0, 0.0)
    }

    pub fn is_finite(self) -> bool {
        self.x_m.is_finite() && self.y_m.is_finite() && self.z_m.is_finite()
    }

    pub fn distance_to(self, other: Self) -> f64 {
        let (dx, dy, dz) = (
            self.x_m - other.x_m,
            self.y_m - other.y_m,
            self.z_m - other.z_m,
        );
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    pub fn azimuth_deg(self) -> f64 {
        self.x_m.atan2(self.y_m).to_degrees()
    }

    pub fn elevation_deg(self) -> f64 {
        self.z_m
            .atan2((self.x_m * self.x_m + self.y_m * self.y_m).sqrt())
            .to_degrees()
    }

    pub fn angular_separation_deg(self, other: Self) -> f64 {
        let a = self.distance_to(Self::origin());
        let b = other.distance_to(Self::origin());
        if a <= EPS || b <= EPS {
            return 0.0;
        }
        let dot = (self.x_m * other.x_m + self.y_m * other.y_m + self.z_m * other.z_m) / (a * b);
        dot.clamp(-1.0, 1.0).acos().to_degrees()
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerEndpoint {
    pub id: String,
    pub role: SpeakerRole,
    pub nominal_position: AcousticCoord3D,
    pub measured_position: AcousticCoord3D,
    pub sensitivity_db_spl: f64,
    pub max_spl_db: f64,
    pub crossover_hz: f64,
    pub internal_group_delay_ms: f64,
    pub polarity_inverted: bool,
    pub bass_managed: bool,
}

impl SpeakerEndpoint {
    pub fn validate(&self, listener: AcousticCoord3D) -> Result<(), CalibrationError> {
        if self.id.trim().is_empty() {
            return Err(CalibrationError::InvalidSpeaker(
                "(空)".into(),
                "标识不能为空".into(),
            ));
        }
        if !self.nominal_position.is_finite() || !self.measured_position.is_finite() {
            return Err(CalibrationError::InvalidSpeaker(
                self.id.clone(),
                "坐标非有限值".into(),
            ));
        }
        let dist = self.measured_position.distance_to(listener);
        if !(MIN_SPEAKER_DIST_M..=MAX_SPEAKER_DIST_M).contains(&dist) {
            return Err(CalibrationError::InvalidSpeaker(
                self.id.clone(),
                format!("实测距离 {dist:.2} m 超出有效范围"),
            ));
        }
        if !self.sensitivity_db_spl.is_finite()
            || !(65.0..=115.0).contains(&self.sensitivity_db_spl)
            || !self.max_spl_db.is_finite()
            || self.max_spl_db < self.sensitivity_db_spl
        {
            return Err(CalibrationError::InvalidSpeaker(
                self.id.clone(),
                "灵敏度或最大声压级无效".into(),
            ));
        }
        if !self.crossover_hz.is_finite() || !(30.0..=500.0).contains(&self.crossover_hz) {
            return Err(CalibrationError::InvalidSpeaker(
                self.id.clone(),
                "分频点超出 30-500 Hz".into(),
            ));
        }
        if !self.internal_group_delay_ms.is_finite()
            || !(0.0..=50.0).contains(&self.internal_group_delay_ms)
        {
            return Err(CalibrationError::InvalidSpeaker(
                self.id.clone(),
                "群延迟超出 0-50 ms".into(),
            ));
        }
        Ok(())
    }

    pub fn position_error_m(&self) -> f64 {
        self.measured_position.distance_to(self.nominal_position)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct RoomDimensions {
    pub width_m: f64,
    pub length_m: f64,
    pub height_m: f64,
    pub estimated_rt60_s: f64,
}

impl RoomDimensions {
    pub fn validate(&self) -> Result<(), CalibrationError> {
        for val in [self.width_m, self.length_m, self.height_m] {
            if !val.is_finite() || !(MIN_ROOM_DIM_M..=MAX_ROOM_DIM_M).contains(&val) {
                return Err(CalibrationError::InvalidRoom("长宽高超出 1.5-60 m".into()));
            }
        }
        if !self.estimated_rt60_s.is_finite()
            || !(MIN_RT60_S..=MAX_RT60_S).contains(&self.estimated_rt60_s)
        {
            return Err(CalibrationError::InvalidRoom("RT60 超出 0.08-5.0 s".into()));
        }
        Ok(())
    }

    pub fn volume_m3(&self) -> f64 {
        self.width_m * self.length_m * self.height_m
    }

    pub fn surface_area_m2(&self) -> f64 {
        2.0 * (self.width_m * self.length_m
            + self.width_m * self.height_m
            + self.length_m * self.height_m)
    }

    pub fn schroeder_frequency_hz(&self) -> f64 {
        2000.0 * (self.estimated_rt60_s / self.volume_m3().max(EPS)).sqrt()
    }

    pub fn compute_room_modes(
        &self,
        speed_mps: f64,
        max_order: u8,
        max_freq_hz: f64,
    ) -> Vec<RoomMode> {
        let mut modes = Vec::new();
        let half_c = speed_mps * 0.5;
        for nx in 0..=max_order {
            for ny in 0..=max_order {
                for nz in 0..=max_order {
                    let count = u8::from(nx > 0) + u8::from(ny > 0) + u8::from(nz > 0);
                    if count == 0 {
                        continue;
                    }
                    let tx = f64::from(nx) / self.width_m;
                    let ty = f64::from(ny) / self.length_m;
                    let tz = f64::from(nz) / self.height_m;
                    let freq_hz = half_c * (tx * tx + ty * ty + tz * tz).sqrt();
                    if freq_hz <= max_freq_hz {
                        let kind = match count {
                            1 => RoomModeKind::Axial,
                            2 => RoomModeKind::Tangential,
                            _ => RoomModeKind::Oblique,
                        };
                        modes.push(RoomMode {
                            nx,
                            ny,
                            nz,
                            freq_hz,
                            kind,
                        });
                    }
                }
            }
        }
        modes.sort_by(|a, b| a.freq_hz.total_cmp(&b.freq_hz));
        modes
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoomModeKind {
    Axial,
    Tangential,
    Oblique,
}

impl RoomModeKind {
    pub fn severity_weight(self) -> f64 {
        match self {
            Self::Axial => 1.0,
            Self::Tangential => 0.5,
            Self::Oblique => 0.25,
        }
    }

    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Axial => "轴向驻波",
            Self::Tangential => "切向驻波",
            Self::Oblique => "斜向驻波",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomMode {
    pub nx: u8,
    pub ny: u8,
    pub nz: u8,
    pub freq_hz: f64,
    pub kind: RoomModeKind,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EnvironmentConditions {
    pub temperature_c: f64,
    pub relative_humidity_pct: f64,
    pub barometric_pressure_hpa: f64,
}

impl EnvironmentConditions {
    pub fn standard() -> Self {
        Self {
            temperature_c: 22.0,
            relative_humidity_pct: 50.0,
            barometric_pressure_hpa: 1013.25,
        }
    }

    pub fn validate(&self) -> Result<(), CalibrationError> {
        if !self.temperature_c.is_finite() || !(-10.0..=55.0).contains(&self.temperature_c) {
            return Err(CalibrationError::InvalidEnvironment(
                "温度超出 -10 至 55 C".into(),
            ));
        }
        if !self.relative_humidity_pct.is_finite()
            || !(0.0..=100.0).contains(&self.relative_humidity_pct)
        {
            return Err(CalibrationError::InvalidEnvironment(
                "湿度超出 0-100%".into(),
            ));
        }
        if !self.barometric_pressure_hpa.is_finite()
            || !(700.0..=1100.0).contains(&self.barometric_pressure_hpa)
        {
            return Err(CalibrationError::InvalidEnvironment(
                "气压超出 700-1100 hPa".into(),
            ));
        }
        Ok(())
    }

    pub fn speed_of_sound_mps(&self) -> f64 {
        let base = 331.3 + 0.606 * self.temperature_c + 0.0124 * self.relative_humidity_pct;
        base * (1.0 + (self.barometric_pressure_hpa - 1013.25) * 0.00001)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CalibrationStandard {
    ItuRB2051,
    DolbyAtmosHome,
    SmpteRp200,
    EbuR128Monitor,
}

impl CalibrationStandard {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::ItuRB2051 => "ITU-R BS.2051",
            Self::DolbyAtmosHome => "Dolby Atmos 家庭参考",
            Self::SmpteRp200 => "SMPTE RP 200",
            Self::EbuR128Monitor => "EBU R128 监听基准",
        }
    }

    pub fn default_reference_spl_db(self) -> f64 {
        match self {
            Self::ItuRB2051 | Self::EbuR128Monitor => 79.0,
            Self::DolbyAtmosHome => 75.0,
            Self::SmpteRp200 => 85.0,
        }
    }

    pub fn default_lfe_offset_db(self) -> f64 {
        match self {
            Self::EbuR128Monitor => 0.0,
            _ => LFE_OFFSET_DB,
        }
    }

    pub fn max_allowed_delay_spread_ms(self) -> f64 {
        match self {
            Self::ItuRB2051 | Self::EbuR128Monitor => 0.10,
            Self::DolbyAtmosHome => 0.20,
            Self::SmpteRp200 => 0.50,
        }
    }

    pub fn max_allowed_spl_deviation_db(self) -> f64 {
        match self {
            Self::ItuRB2051 | Self::EbuR128Monitor => 0.5,
            Self::DolbyAtmosHome | Self::SmpteRp200 => 1.0,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum DelayAlignmentMode {
    FarthestSpeakerReference,
    FixedTargetLatencyMs(f64),
    ManualAnchorSpeaker(String),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DelayRoundingMode {
    NearestSample,
    FloorSample,
    CeilSample,
    SubSampleFractional,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerDelayResult {
    pub speaker_id: String,
    pub distance_m: f64,
    pub acoustic_flight_ms: f64,
    pub internal_group_delay_ms: f64,
    pub total_arrival_ms: f64,
    pub compensating_delay_ms: f64,
    pub integer_samples: u64,
    pub fractional_sample_remainder: f64,
    pub residual_phase_error_deg: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DelayAlignmentReport {
    pub sample_rate_hz: u32,
    pub speed_of_sound_mps: f64,
    pub reference_speaker_id: String,
    pub target_arrival_ms: f64,
    pub max_delay_ms: f64,
    pub max_residual_phase_error_deg: f64,
    pub entries: BTreeMap<String, SpeakerDelayResult>,
}

pub fn validate_speakers(
    speakers: &[SpeakerEndpoint],
    listener: AcousticCoord3D,
) -> Result<(), CalibrationError> {
    if speakers.is_empty() {
        return Err(CalibrationError::EmptySpeakerLayout);
    }
    let mut seen = BTreeSet::new();
    for spk in speakers {
        spk.validate(listener)?;
        if !seen.insert(spk.id.clone()) {
            return Err(CalibrationError::DuplicateSpeakerId(spk.id.clone()));
        }
    }
    Ok(())
}

pub fn compute_delay_alignment(
    speakers: &[SpeakerEndpoint],
    listener: AcousticCoord3D,
    environment: EnvironmentConditions,
    sample_rate_hz: u32,
    mode: &DelayAlignmentMode,
    rounding: DelayRoundingMode,
    phase_ref_freq_hz: f64,
) -> Result<DelayAlignmentReport, CalibrationError> {
    environment.validate()?;
    if !(44100..=384000).contains(&sample_rate_hz) {
        return Err(CalibrationError::InvalidSampleRate(sample_rate_hz));
    }
    validate_speakers(speakers, listener)?;
    let speed = environment.speed_of_sound_mps();
    let mut arrivals = Vec::with_capacity(speakers.len());
    for spk in speakers {
        let dist = spk.measured_position.distance_to(listener);
        let flight = (dist / speed) * 1000.0;
        arrivals.push((spk, dist, flight, flight + spk.internal_group_delay_ms));
    }
    let max_total = arrivals.iter().map(|x| x.3).fold(0.0_f64, f64::max);
    let (reference_speaker_id, target_arrival_ms) = match mode {
        DelayAlignmentMode::FarthestSpeakerReference => {
            let mut best = (String::new(), f64::NEG_INFINITY);
            for (spk, _, _, t) in &arrivals {
                if *t > best.1 {
                    best = (spk.id.clone(), *t);
                }
            }
            best
        }
        DelayAlignmentMode::FixedTargetLatencyMs(target) => {
            if !target.is_finite()
                || *target < 0.0
                || *target > MAX_DELAY_MS
                || *target + EPS < max_total
            {
                return Err(CalibrationError::InvalidDelayAnchor(format!(
                    "固定目标延迟无效或小于最远到达时间 {max_total:.3} ms"
                )));
            }
            ("固定基准".into(), *target)
        }
        DelayAlignmentMode::ManualAnchorSpeaker(anchor_id) => {
            let found = arrivals.iter().find(|(s, _, _, _)| s.id == *anchor_id);
            let anchor_ms = match found {
                Some(entry) => entry.3,
                None => return Err(CalibrationError::SpeakerNotFound(anchor_id.clone())),
            };
            if anchor_ms + EPS < max_total {
                return Err(CalibrationError::InvalidDelayAnchor(format!(
                    "基准音箱 {anchor_id} 小于最远音箱"
                )));
            }
            (anchor_id.clone(), anchor_ms)
        }
    };
    let ref_freq = if phase_ref_freq_hz.is_finite() && phase_ref_freq_hz > 0.0 {
        phase_ref_freq_hz
    } else {
        DEFAULT_PHASE_REF_HZ
    };
    let sr = f64::from(sample_rate_hz);
    let mut entries = BTreeMap::new();
    let (mut max_delay_ms, mut max_phase_err) = (0.0_f64, 0.0_f64);
    for (spk, distance_m, acoustic_flight_ms, total_arrival_ms) in arrivals {
        let comp = (target_arrival_ms - total_arrival_ms).max(0.0);
        if comp > MAX_DELAY_MS {
            return Err(CalibrationError::DelayOutOfRange(
                spk.id.clone(),
                format!("{comp:.3}"),
            ));
        }
        let exact = (comp / 1000.0) * sr;
        let (integer_samples, fractional_sample_remainder, compensating_delay_ms) = match rounding {
            DelayRoundingMode::NearestSample => {
                let r = exact.round();
                (r as u64, exact - r, (r / sr) * 1000.0)
            }
            DelayRoundingMode::FloorSample => {
                let f = exact.floor();
                (f as u64, exact - f, (f / sr) * 1000.0)
            }
            DelayRoundingMode::CeilSample => {
                let c = exact.ceil();
                (c as u64, exact - c, (c / sr) * 1000.0)
            }
            DelayRoundingMode::SubSampleFractional => {
                let f = exact.floor();
                (f as u64, exact - f, comp)
            }
        };
        let residual_phase_error_deg =
            ((comp - compensating_delay_ms).abs() / 1000.0) * ref_freq * 360.0;
        max_delay_ms = max_delay_ms.max(compensating_delay_ms);
        max_phase_err = max_phase_err.max(residual_phase_error_deg);
        entries.insert(
            spk.id.clone(),
            SpeakerDelayResult {
                speaker_id: spk.id.clone(),
                distance_m,
                acoustic_flight_ms,
                internal_group_delay_ms: spk.internal_group_delay_ms,
                total_arrival_ms,
                compensating_delay_ms,
                integer_samples,
                fractional_sample_remainder,
                residual_phase_error_deg,
            },
        );
    }
    Ok(DelayAlignmentReport {
        sample_rate_hz,
        speed_of_sound_mps: speed,
        reference_speaker_id,
        target_arrival_ms,
        max_delay_ms,
        max_residual_phase_error_deg: max_phase_err,
        entries,
    })
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerSplMeasurement {
    pub speaker_id: String,
    pub measured_spl_db: f64,
    pub ambient_noise_floor_db: f64,
    pub headroom_db: f64,
    pub polarity_in_phase: bool,
    pub clipping_detected: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerTrimResult {
    pub speaker_id: String,
    pub target_spl_db: f64,
    pub measured_spl_db: f64,
    pub applied_trim_db: f64,
    pub residual_error_db: f64,
    pub snr_db: f64,
    pub safety_limited: bool,
    pub low_snr_warning: bool,
    pub polarity_inverted_warning: bool,
    pub clipping_warning: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SplTrimReport {
    pub target_reference_spl_db: f64,
    pub lfe_offset_db: f64,
    pub max_abs_residual_db: f64,
    pub balance_score: f64,
    pub entries: BTreeMap<String, SpeakerTrimResult>,
}

pub fn compute_spl_trim_calibration(
    speakers: &[SpeakerEndpoint],
    measurements: &[SpeakerSplMeasurement],
    target_reference_spl_db: f64,
    lfe_offset_db: f64,
    min_trim_db: f64,
    max_trim_db: f64,
) -> Result<SplTrimReport, CalibrationError> {
    if speakers.is_empty() {
        return Err(CalibrationError::EmptySpeakerLayout);
    }
    if !target_reference_spl_db.is_finite()
        || !(MIN_TARGET_SPL_DB..=MAX_TARGET_SPL_DB).contains(&target_reference_spl_db)
        || !lfe_offset_db.is_finite()
        || !(0.0..=15.0).contains(&lfe_offset_db)
        || !min_trim_db.is_finite()
        || !max_trim_db.is_finite()
        || min_trim_db < MIN_TRIM_DB
        || max_trim_db > MAX_TRIM_DB
        || min_trim_db >= max_trim_db
    {
        return Err(CalibrationError::InvalidSpl(
            "目标声压或微调范围".into(),
            "超出允许边界".into(),
        ));
    }
    let mut spk_map = BTreeMap::new();
    for s in speakers {
        if spk_map.insert(s.id.clone(), s).is_some() {
            return Err(CalibrationError::DuplicateSpeakerId(s.id.clone()));
        }
    }
    let mut meas_map = BTreeMap::new();
    for m in measurements {
        if !m.measured_spl_db.is_finite()
            || !(20.0..=135.0).contains(&m.measured_spl_db)
            || !m.ambient_noise_floor_db.is_finite()
            || !(10.0..=100.0).contains(&m.ambient_noise_floor_db)
            || !m.headroom_db.is_finite()
            || m.headroom_db < 0.0
        {
            return Err(CalibrationError::InvalidSpl(
                m.speaker_id.clone(),
                "测量数据越界".into(),
            ));
        }
        meas_map.insert(m.speaker_id.clone(), m);
    }
    let mut entries = BTreeMap::new();
    let mut max_abs_residual_db = 0.0_f64;
    for (id, spk) in spk_map {
        let m = match meas_map.get(&id) {
            Some(v) => v,
            None => return Err(CalibrationError::InvalidSpl(id, "缺少声压测量记录".into())),
        };
        let target = if spk.role.is_subwoofer() {
            target_reference_spl_db + lfe_offset_db
        } else {
            target_reference_spl_db
        };
        let raw = target - m.measured_spl_db;
        let applied = raw.clamp(min_trim_db, max_trim_db.min(m.headroom_db));
        let residual = raw - applied;
        let snr = m.measured_spl_db - m.ambient_noise_floor_db;
        max_abs_residual_db = max_abs_residual_db.max(residual.abs());
        entries.insert(
            id.clone(),
            SpeakerTrimResult {
                speaker_id: id,
                target_spl_db: target,
                measured_spl_db: m.measured_spl_db,
                applied_trim_db: applied,
                residual_error_db: residual,
                snr_db: snr,
                safety_limited: (applied - raw).abs() > 1e-6,
                low_snr_warning: snr < 18.0,
                polarity_inverted_warning: !m.polarity_in_phase,
                clipping_warning: m.clipping_detected,
            },
        );
    }
    Ok(SplTrimReport {
        target_reference_spl_db,
        lfe_offset_db,
        max_abs_residual_db,
        balance_score: (100.0 - max_abs_residual_db * 20.0).clamp(0.0, 100.0),
        entries,
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PeqFilterKind {
    Bell,
    LowShelf,
    HighShelf,
    HighPass,
    LowPass,
    Notch,
}

impl PeqFilterKind {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Bell => "峰值均衡",
            Self::LowShelf => "低架滤波",
            Self::HighShelf => "高架滤波",
            Self::HighPass => "高通滤波",
            Self::LowPass => "低通滤波",
            Self::Notch => "陷波滤波",
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct PeqBandSpec {
    pub band_index: usize,
    pub kind: PeqFilterKind,
    pub center_freq_hz: f64,
    pub gain_db: f64,
    pub q_factor: f64,
    pub enabled: bool,
}

impl PeqBandSpec {
    pub fn validate(&self, speaker_id: &str) -> Result<(), CalibrationError> {
        if !self.center_freq_hz.is_finite()
            || !(MIN_FREQ_HZ..=MAX_FREQ_HZ).contains(&self.center_freq_hz)
            || !self.gain_db.is_finite()
            || !(-24.0..=18.0).contains(&self.gain_db)
            || !self.q_factor.is_finite()
            || !(MIN_Q..=MAX_Q).contains(&self.q_factor)
        {
            return Err(CalibrationError::InvalidPeqBand(
                speaker_id.into(),
                self.band_index,
                "频率/增益/Q 值越界".into(),
            ));
        }
        Ok(())
    }

    pub fn magnitude_response_db(&self, freq_hz: f64, sample_rate_hz: u32) -> f64 {
        if !self.enabled || freq_hz <= 0.0 || sample_rate_hz == 0 {
            return 0.0;
        }
        let fs = f64::from(sample_rate_hz);
        let nyq = fs * 0.495;
        let f0 = self.center_freq_hz.clamp(MIN_FREQ_HZ, nyq);
        let f = freq_hz.clamp(1.0, nyq);
        let w0 = 2.0 * PI * f0 / fs;
        let cw0 = w0.cos();
        let alpha = w0.sin() / (2.0 * self.q_factor.max(MIN_Q));
        let a = 10.0_f64.powf(self.gain_db / 40.0);
        let sq = 2.0 * a.sqrt() * alpha;
        let (b0, b1, b2, a0, a1, a2) = match self.kind {
            PeqFilterKind::Bell => (
                1.0 + alpha * a,
                -2.0 * cw0,
                1.0 - alpha * a,
                1.0 + alpha / a,
                -2.0 * cw0,
                1.0 - alpha / a,
            ),
            PeqFilterKind::LowShelf => (
                a * ((a + 1.0) - (a - 1.0) * cw0 + sq),
                2.0 * a * ((a - 1.0) - (a + 1.0) * cw0),
                a * ((a + 1.0) - (a - 1.0) * cw0 - sq),
                (a + 1.0) + (a - 1.0) * cw0 + sq,
                -2.0 * ((a - 1.0) + (a + 1.0) * cw0),
                (a + 1.0) + (a - 1.0) * cw0 - sq,
            ),
            PeqFilterKind::HighShelf => (
                a * ((a + 1.0) + (a - 1.0) * cw0 + sq),
                -2.0 * a * ((a - 1.0) + (a + 1.0) * cw0),
                a * ((a + 1.0) + (a - 1.0) * cw0 - sq),
                (a + 1.0) - (a - 1.0) * cw0 + sq,
                2.0 * ((a - 1.0) - (a + 1.0) * cw0),
                (a + 1.0) - (a - 1.0) * cw0 - sq,
            ),
            PeqFilterKind::HighPass => (
                (1.0 + cw0) * 0.5,
                -(1.0 + cw0),
                (1.0 + cw0) * 0.5,
                1.0 + alpha,
                -2.0 * cw0,
                1.0 - alpha,
            ),
            PeqFilterKind::LowPass => (
                (1.0 - cw0) * 0.5,
                1.0 - cw0,
                (1.0 - cw0) * 0.5,
                1.0 + alpha,
                -2.0 * cw0,
                1.0 - alpha,
            ),
            PeqFilterKind::Notch => (1.0, -2.0 * cw0, 1.0, 1.0 + alpha, -2.0 * cw0, 1.0 - alpha),
        };
        let w = 2.0 * PI * f / fs;
        let (cw, sw, c2w, s2w) = (w.cos(), w.sin(), (2.0 * w).cos(), (2.0 * w).sin());
        let num_re = b0 + b1 * cw + b2 * c2w;
        let num_im = -(b1 * sw + b2 * s2w);
        let den_re = a0 + a1 * cw + a2 * c2w;
        let den_im = -(a1 * sw + a2 * s2w);
        let ratio =
            (num_re * num_re + num_im * num_im) / (den_re * den_re + den_im * den_im).max(1e-24);
        10.0 * ratio.max(1e-12).log10()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetCurvePreset {
    Flat,
    HarmanRoom,
    XCurveCinema,
    Custom,
}

impl TargetCurvePreset {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Flat => "平直参考曲线",
            Self::HarmanRoom => "Harman 听音室曲线",
            Self::XCurveCinema => "SMPTE X-Curve 影院曲线",
            Self::Custom => "自定义目标曲线",
        }
    }

    pub fn points(self) -> Vec<TargetCurvePoint> {
        let p = TargetCurvePoint::new;
        match self {
            Self::Flat => vec![p(20.0, 0.0), p(20000.0, 0.0)],
            Self::HarmanRoom => vec![
                p(20.0, 4.5),
                p(60.0, 3.5),
                p(150.0, 1.5),
                p(300.0, 0.2),
                p(1000.0, 0.0),
                p(4000.0, -0.8),
                p(10000.0, -2.0),
                p(20000.0, -3.5),
            ],
            Self::XCurveCinema => vec![
                p(20.0, 0.0),
                p(2000.0, 0.0),
                p(4000.0, -1.5),
                p(8000.0, -3.0),
                p(10000.0, -4.5),
                p(20000.0, -9.0),
            ],
            Self::Custom => Vec::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TargetCurvePoint {
    pub freq_hz: f64,
    pub target_db: f64,
}

impl TargetCurvePoint {
    pub fn new(freq_hz: f64, target_db: f64) -> Self {
        Self { freq_hz, target_db }
    }
}

pub fn validate_target_curve(points: &[TargetCurvePoint]) -> Result<(), CalibrationError> {
    if points.len() < 2 {
        return Err(CalibrationError::InvalidCurve(
            "目标曲线至少需要 2 个点".into(),
        ));
    }
    let mut prev = 0.0_f64;
    for pt in points {
        if !pt.freq_hz.is_finite()
            || !(MIN_FREQ_HZ..=MAX_FREQ_HZ).contains(&pt.freq_hz)
            || !pt.target_db.is_finite()
            || !(-24.0..=18.0).contains(&pt.target_db)
            || pt.freq_hz <= prev
        {
            return Err(CalibrationError::InvalidCurve(
                "目标曲线控制点无效或未递增".into(),
            ));
        }
        prev = pt.freq_hz;
    }
    Ok(())
}

pub fn interpolate_target_db(points: &[TargetCurvePoint], freq_hz: f64) -> f64 {
    if points.is_empty() {
        return 0.0;
    }
    if freq_hz <= points[0].freq_hz {
        return points[0].target_db;
    }
    if let Some(last) = points.last()
        && freq_hz >= last.freq_hz
    {
        return last.target_db;
    }
    let lf = freq_hz.max(1.0).log10();
    for pair in points.windows(2) {
        if freq_hz >= pair[0].freq_hz && freq_hz <= pair[1].freq_hz {
            let (l0, l1) = (pair[0].freq_hz.log10(), pair[1].freq_hz.log10());
            let t = ((lf - l0) / (l1 - l0).max(EPS)).clamp(0.0, 1.0);
            return pair[0].target_db + t * (pair[1].target_db - pair[0].target_db);
        }
    }
    0.0
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrequencyResponsePoint {
    pub freq_hz: f64,
    pub magnitude_db: f64,
    pub coherence: f64,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerMeasurementCurve {
    pub speaker_id: String,
    pub points: Vec<FrequencyResponsePoint>,
}

impl SpeakerMeasurementCurve {
    pub fn validate(&self) -> Result<(), CalibrationError> {
        if self.points.len() < 4 {
            return Err(CalibrationError::InvalidCurve(
                "实测曲线至少需要 4 个点".into(),
            ));
        }
        let mut prev = 0.0_f64;
        for pt in &self.points {
            if !pt.freq_hz.is_finite()
                || !(MIN_FREQ_HZ..=MAX_FREQ_HZ).contains(&pt.freq_hz)
                || !pt.magnitude_db.is_finite()
                || !pt.coherence.is_finite()
                || !(0.0..=1.0).contains(&pt.coherence)
                || pt.freq_hz <= prev
            {
                return Err(CalibrationError::InvalidCurve(
                    "实测曲线采样点无效或未递增".into(),
                ));
            }
            prev = pt.freq_hz;
        }
        Ok(())
    }

    pub fn reference_median_db(&self, low_hz: f64, high_hz: f64) -> f64 {
        let mut vals: Vec<f64> = self
            .points
            .iter()
            .filter(|p| p.freq_hz >= low_hz && p.freq_hz <= high_hz)
            .map(|p| p.magnitude_db)
            .collect();
        if vals.is_empty() {
            vals = self.points.iter().map(|p| p.magnitude_db).collect();
        }
        vals.sort_by(|a, b| a.total_cmp(b));
        let mid = vals.len() / 2;
        if vals.len().is_multiple_of(2) && mid > 0 {
            (vals[mid - 1] + vals[mid]) * 0.5
        } else {
            vals[mid]
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct EqSolverConstraints {
    pub max_bands: usize,
    pub max_boost_db: f64,
    pub max_cut_db: f64,
    pub min_freq_hz: f64,
    pub max_freq_hz: f64,
    pub min_q: f64,
    pub max_q: f64,
    pub min_coherence: f64,
    pub min_error_threshold_db: f64,
    pub allow_boost_below_schroeder: bool,
}

impl EqSolverConstraints {
    pub fn conservative_room_eq() -> Self {
        Self {
            max_bands: 10,
            max_boost_db: 3.0,
            max_cut_db: 12.0,
            min_freq_hz: 25.0,
            max_freq_hz: 16000.0,
            min_q: 0.7,
            max_q: 12.0,
            min_coherence: 0.65,
            min_error_threshold_db: 1.0,
            allow_boost_below_schroeder: false,
        }
    }

    pub fn validate(&self) -> Result<(), CalibrationError> {
        if self.max_bands == 0
            || self.max_bands > MAX_PEQ_BANDS
            || !(0.0..=12.0).contains(&self.max_boost_db)
            || !(0.0..=24.0).contains(&self.max_cut_db)
            || self.min_freq_hz < MIN_FREQ_HZ
            || self.max_freq_hz > MAX_FREQ_HZ
            || self.min_freq_hz >= self.max_freq_hz
            || self.min_q < MIN_Q
            || self.max_q > MAX_Q
            || self.min_q >= self.max_q
            || !(0.0..=1.0).contains(&self.min_coherence)
            || self.min_error_threshold_db < 0.1
        {
            return Err(CalibrationError::InvalidConstraints(
                "均衡求解约束越界".into(),
            ));
        }
        Ok(())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerEqCorrection {
    pub speaker_id: String,
    pub target_preset: TargetCurvePreset,
    pub reference_level_db: f64,
    pub bands: Vec<PeqBandSpec>,
    pub pre_rms_error_db: f64,
    pub post_rms_error_db: f64,
    pub improvement_db: f64,
}

impl SpeakerEqCorrection {
    pub fn total_eq_gain_db(&self, freq_hz: f64, sample_rate_hz: u32) -> f64 {
        self.bands
            .iter()
            .map(|b| b.magnitude_response_db(freq_hz, sample_rate_hz))
            .sum()
    }

    pub fn validate(&self) -> Result<(), CalibrationError> {
        if self.bands.len() > MAX_PEQ_BANDS {
            return Err(CalibrationError::TooManyBands(
                self.speaker_id.clone(),
                self.bands.len(),
            ));
        }
        for band in &self.bands {
            band.validate(&self.speaker_id)?;
        }
        Ok(())
    }
}

pub fn solve_room_eq(
    measurement: &SpeakerMeasurementCurve,
    target_preset: TargetCurvePreset,
    target_points: &[TargetCurvePoint],
    constraints: &EqSolverConstraints,
    schroeder_freq_hz: f64,
    sample_rate_hz: u32,
) -> Result<SpeakerEqCorrection, CalibrationError> {
    measurement.validate()?;
    validate_target_curve(target_points)?;
    constraints.validate()?;
    if !(44100..=384000).contains(&sample_rate_hz) {
        return Err(CalibrationError::InvalidSampleRate(sample_rate_hz));
    }
    let ref_level = measurement.reference_median_db(300.0, 2000.0);
    let mut residual: Vec<f64> = measurement
        .points
        .iter()
        .map(|pt| pt.magnitude_db - (ref_level + interpolate_target_db(target_points, pt.freq_hz)))
        .collect();
    let pre_rms = masked_rms(&measurement.points, &residual, constraints);
    let mut bands = Vec::new();
    let mut used_freqs: Vec<f64> = Vec::new();

    for band_idx in 0..constraints.max_bands {
        let mut best: Option<(usize, f64)> = None;
        for (idx, pt) in measurement.points.iter().enumerate() {
            if pt.freq_hz < constraints.min_freq_hz
                || pt.freq_hz > constraints.max_freq_hz
                || pt.coherence < constraints.min_coherence
            {
                continue;
            }
            let err = residual[idx];
            if err < 0.0
                && !constraints.allow_boost_below_schroeder
                && pt.freq_hz < schroeder_freq_hz
            {
                continue;
            }
            if used_freqs
                .iter()
                .any(|uf| (pt.freq_hz / uf).log2().abs() < 0.12)
            {
                continue;
            }
            let a = err.abs();
            if a < constraints.min_error_threshold_db {
                continue;
            }
            match best {
                None => best = Some((idx, a)),
                Some((_, prev)) if a > prev => best = Some((idx, a)),
                _ => {}
            }
        }
        let (peak_idx, _) = match best {
            Some(pair) => pair,
            None => break,
        };
        let center_freq_hz = measurement.points[peak_idx].freq_hz;
        let peak_err = residual[peak_idx];
        let gain_db = if peak_err > 0.0 {
            (-peak_err).clamp(-constraints.max_cut_db, 0.0)
        } else {
            (-peak_err).clamp(0.0, constraints.max_boost_db)
        };
        if gain_db.abs() < 0.25 {
            break;
        }
        let q_factor = estimate_band_q(&measurement.points, &residual, peak_idx, constraints);
        let cand = PeqBandSpec {
            band_index: band_idx,
            kind: PeqFilterKind::Bell,
            center_freq_hz,
            gain_db,
            q_factor,
            enabled: true,
        };
        cand.validate(&measurement.speaker_id)?;
        let next_res: Vec<f64> = measurement
            .points
            .iter()
            .zip(residual.iter())
            .map(|(pt, r)| r + cand.magnitude_response_db(pt.freq_hz, sample_rate_hz))
            .collect();
        let cur_rms = masked_rms(&measurement.points, &residual, constraints);
        let new_rms = masked_rms(&measurement.points, &next_res, constraints);
        used_freqs.push(center_freq_hz);
        if new_rms + 0.01 < cur_rms {
            residual = next_res;
            bands.push(cand);
        }
    }

    let post_rms = masked_rms(&measurement.points, &residual, constraints);
    Ok(SpeakerEqCorrection {
        speaker_id: measurement.speaker_id.clone(),
        target_preset,
        reference_level_db: ref_level,
        bands,
        pre_rms_error_db: pre_rms,
        post_rms_error_db: post_rms,
        improvement_db: (pre_rms - post_rms).max(0.0),
    })
}

fn masked_rms(
    points: &[FrequencyResponsePoint],
    residual: &[f64],
    constraints: &EqSolverConstraints,
) -> f64 {
    let mut sum_sq = 0.0;
    let mut count = 0usize;
    for (pt, err) in points.iter().zip(residual.iter()) {
        if pt.freq_hz >= constraints.min_freq_hz
            && pt.freq_hz <= constraints.max_freq_hz
            && pt.coherence >= constraints.min_coherence
        {
            sum_sq += err * err;
            count += 1;
        }
    }
    if count == 0 {
        0.0
    } else {
        (sum_sq / count as f64).sqrt()
    }
}

fn estimate_band_q(
    points: &[FrequencyResponsePoint],
    residual: &[f64],
    peak_idx: usize,
    constraints: &EqSolverConstraints,
) -> f64 {
    let f0 = points[peak_idx].freq_hz;
    let half = residual[peak_idx].abs() * 0.5;
    let sign = residual[peak_idx].signum();
    let (mut f_low, mut f_high) = (f0, f0);
    let mut i = peak_idx;
    while i > 0 {
        i -= 1;
        f_low = points[i].freq_hz;
        if residual[i] * sign <= half {
            break;
        }
    }
    i = peak_idx;
    while i + 1 < points.len() {
        i += 1;
        f_high = points[i].freq_hz;
        if residual[i] * sign <= half {
            break;
        }
    }
    (f0 / (f_high - f_low).max(f0 * 0.08)).clamp(constraints.min_q, constraints.max_q)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum AuditSeverity {
    Info,
    Warning,
    Critical,
}

impl AuditSeverity {
    pub fn label_zh(self) -> &'static str {
        match self {
            Self::Info => "提示",
            Self::Warning => "警告",
            Self::Critical => "严重",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CalibrationAuditIssue {
    pub severity: AuditSeverity,
    pub speaker_id: Option<String>,
    pub code: String,
    pub message_zh: String,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationAuditReport {
    pub compliant: bool,
    pub compliance_score: f64,
    pub issues: Vec<CalibrationAuditIssue>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CalibrationProfile {
    pub schema_major: u32,
    pub schema_minor: u32,
    pub profile_id: String,
    pub revision: u32,
    pub layout_preset: SpeakerLayoutPreset,
    pub standard: CalibrationStandard,
    pub target_curve_preset: TargetCurvePreset,
    pub room: RoomDimensions,
    pub environment: EnvironmentConditions,
    pub sample_rate_hz: u32,
    pub listener_position: AcousticCoord3D,
    pub speakers: Vec<SpeakerEndpoint>,
    pub delay_report: Option<DelayAlignmentReport>,
    pub trim_report: Option<SplTrimReport>,
    pub eq_corrections: BTreeMap<String, SpeakerEqCorrection>,
}

impl CalibrationProfile {
    pub fn new(
        profile_id: impl Into<String>,
        layout_preset: SpeakerLayoutPreset,
        standard: CalibrationStandard,
        target_curve_preset: TargetCurvePreset,
        room: RoomDimensions,
        environment: EnvironmentConditions,
        sample_rate_hz: u32,
        listener_position: AcousticCoord3D,
        speakers: Vec<SpeakerEndpoint>,
    ) -> Result<Self, CalibrationError> {
        let pid = profile_id.into();
        if pid.trim().is_empty() || !listener_position.is_finite() {
            return Err(CalibrationError::InvalidProfile(
                "档案标识或听音位坐标无效".into(),
            ));
        }
        room.validate()?;
        environment.validate()?;
        if !(44100..=384000).contains(&sample_rate_hz) {
            return Err(CalibrationError::InvalidSampleRate(sample_rate_hz));
        }
        validate_speakers(&speakers, listener_position)?;
        Ok(Self {
            schema_major: SCHEMA_MAJOR,
            schema_minor: SCHEMA_MINOR,
            profile_id: pid,
            revision: 1,
            layout_preset,
            standard,
            target_curve_preset,
            room,
            environment,
            sample_rate_hz,
            listener_position,
            speakers,
            delay_report: None,
            trim_report: None,
            eq_corrections: BTreeMap::new(),
        })
    }

    pub fn run_delay_calibration(
        &mut self,
        mode: &DelayAlignmentMode,
        rounding: DelayRoundingMode,
        phase_ref_freq_hz: f64,
    ) -> Result<&DelayAlignmentReport, CalibrationError> {
        let report = compute_delay_alignment(
            &self.speakers,
            self.listener_position,
            self.environment,
            self.sample_rate_hz,
            mode,
            rounding,
            phase_ref_freq_hz,
        )?;
        self.delay_report = Some(report);
        self.revision += 1;
        match self.delay_report.as_ref() {
            Some(r) => Ok(r),
            None => Err(CalibrationError::InvalidDelayAnchor(
                "延迟报告生成失败".into(),
            )),
        }
    }

    pub fn run_trim_calibration(
        &mut self,
        measurements: &[SpeakerSplMeasurement],
    ) -> Result<&SplTrimReport, CalibrationError> {
        let report = compute_spl_trim_calibration(
            &self.speakers,
            measurements,
            self.standard.default_reference_spl_db(),
            self.standard.default_lfe_offset_db(),
            MIN_TRIM_DB,
            MAX_TRIM_DB,
        )?;
        self.trim_report = Some(report);
        self.revision += 1;
        match self.trim_report.as_ref() {
            Some(r) => Ok(r),
            None => Err(CalibrationError::InvalidSpl(
                "声压".into(),
                "报告生成失败".into(),
            )),
        }
    }

    pub fn run_room_eq_calibration(
        &mut self,
        measurements: &[SpeakerMeasurementCurve],
        target_points: &[TargetCurvePoint],
        constraints: &EqSolverConstraints,
    ) -> Result<usize, CalibrationError> {
        let schroeder = self.room.schroeder_frequency_hz();
        let valid_ids: BTreeSet<String> = self.speakers.iter().map(|s| s.id.clone()).collect();
        let mut solved = 0usize;
        for meas in measurements {
            if !valid_ids.contains(&meas.speaker_id) {
                return Err(CalibrationError::SpeakerNotFound(meas.speaker_id.clone()));
            }
            let corr = solve_room_eq(
                meas,
                self.target_curve_preset,
                target_points,
                constraints,
                schroeder,
                self.sample_rate_hz,
            )?;
            self.eq_corrections.insert(meas.speaker_id.clone(), corr);
            solved += 1;
        }
        self.revision += 1;
        Ok(solved)
    }

    pub fn audit(&self) -> CalibrationAuditReport {
        let mut issues = Vec::new();
        let mut score = 100.0_f64;
        let schroeder = self.room.schroeder_frequency_hz();
        if schroeder > 300.0 {
            issues.push(CalibrationAuditIssue {
                severity: AuditSeverity::Info,
                speaker_id: None,
                code: "ROOM_HIGH_SCHROEDER".into(),
                message_zh: format!("施罗德频率较高（{schroeder:.1} Hz），建议加强低频吸声"),
            });
        }
        match &self.delay_report {
            None => {
                score -= 25.0;
                issues.push(CalibrationAuditIssue {
                    severity: AuditSeverity::Critical,
                    speaker_id: None,
                    code: "DELAY_MISSING".into(),
                    message_zh: "尚未执行距离延迟补偿".into(),
                });
            }
            Some(dr) => {
                let allowed_deg = self.standard.max_allowed_delay_spread_ms()
                    * 0.001
                    * DEFAULT_PHASE_REF_HZ
                    * 360.0;
                if dr.max_residual_phase_error_deg > allowed_deg {
                    score -= 10.0;
                    issues.push(CalibrationAuditIssue {
                        severity: AuditSeverity::Warning,
                        speaker_id: None,
                        code: "DELAY_PHASE_RESIDUAL".into(),
                        message_zh: format!(
                            "最大残余相位误差 {:.2} 度超限",
                            dr.max_residual_phase_error_deg
                        ),
                    });
                }
            }
        }
        match &self.trim_report {
            None => {
                score -= 25.0;
                issues.push(CalibrationAuditIssue {
                    severity: AuditSeverity::Critical,
                    speaker_id: None,
                    code: "TRIM_MISSING".into(),
                    message_zh: "尚未执行声压级微调".into(),
                });
            }
            Some(tr) => {
                let allowed_db = self.standard.max_allowed_spl_deviation_db();
                for (id, e) in &tr.entries {
                    if e.clipping_warning || e.polarity_inverted_warning {
                        score -= 10.0;
                        issues.push(CalibrationAuditIssue {
                            severity: AuditSeverity::Critical,
                            speaker_id: Some(id.clone()),
                            code: "SPL_HARDWARE_FAULT".into(),
                            message_zh: format!("音箱 {id} 检测到削波或反相"),
                        });
                    }
                    if e.low_snr_warning || e.residual_error_db.abs() > allowed_db {
                        score -= 5.0;
                        issues.push(CalibrationAuditIssue {
                            severity: AuditSeverity::Warning,
                            speaker_id: Some(id.clone()),
                            code: "SPL_DEVIATION".into(),
                            message_zh: format!("音箱 {id} 信噪比偏低或残余偏差超限"),
                        });
                    }
                }
            }
        }
        if self.eq_corrections.is_empty() {
            score -= 15.0;
            issues.push(CalibrationAuditIssue {
                severity: AuditSeverity::Warning,
                speaker_id: None,
                code: "EQ_MISSING".into(),
                message_zh: "尚未生成房间均衡修正".into(),
            });
        }
        let has_critical = issues.iter().any(|i| i.severity == AuditSeverity::Critical);
        CalibrationAuditReport {
            compliant: !has_critical && score >= 80.0,
            compliance_score: score.clamp(0.0, 100.0),
            issues,
        }
    }

    pub fn to_canonical_report(&self) -> String {
        let mut lines = vec![
            format!(
                "CALIBRATION_PROFILE v{}.{} id={} rev={}",
                self.schema_major, self.schema_minor, self.profile_id, self.revision
            ),
            format!(
                "LAYOUT={} STANDARD={} TARGET={} SR={}Hz",
                self.layout_preset.label(),
                self.standard.label_zh(),
                self.target_curve_preset.label_zh(),
                self.sample_rate_hz
            ),
        ];
        for spk in &self.speakers {
            let d = self
                .delay_report
                .as_ref()
                .and_then(|r| r.entries.get(&spk.id))
                .map_or_else(
                    || "delay=NONE".into(),
                    |x| format!("delay={:.3}ms", x.compensating_delay_ms),
                );
            let t = self
                .trim_report
                .as_ref()
                .and_then(|r| r.entries.get(&spk.id))
                .map_or_else(
                    || "trim=NONE".into(),
                    |x| format!("trim={:+.2}dB", x.applied_trim_db),
                );
            let e = self.eq_corrections.get(&spk.id).map_or_else(
                || "eq=NONE".into(),
                |x| format!("eq_bands={}", x.bands.len()),
            );
            lines.push(format!("SPEAKER[{}] {d} {t} {e}", spk.id));
        }
        let audit = self.audit();
        lines.push(format!(
            "AUDIT compliant={} score={:.1}",
            audit.compliant, audit.compliance_score
        ));
        lines.join("\n")
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpeakerDelta {
    pub speaker_id: String,
    pub delay_delta_ms: Option<f64>,
    pub trim_delta_db: Option<f64>,
    pub band_count_delta: Option<isize>,
}

pub fn diff_calibration_profiles(
    base: &CalibrationProfile,
    next: &CalibrationProfile,
) -> Result<BTreeMap<String, SpeakerDelta>, CalibrationError> {
    if base.layout_preset != next.layout_preset {
        return Err(CalibrationError::IncompatibleProfiles(format!(
            "布局不一致：{} 与 {}",
            base.layout_preset.label(),
            next.layout_preset.label()
        )));
    }
    let mut ids = BTreeSet::new();
    for s in &base.speakers {
        ids.insert(s.id.clone());
    }
    for s in &next.speakers {
        ids.insert(s.id.clone());
    }
    let mut out = BTreeMap::new();
    for id in ids {
        let delay_delta_ms = match (
            base.delay_report.as_ref().and_then(|r| r.entries.get(&id)),
            next.delay_report.as_ref().and_then(|r| r.entries.get(&id)),
        ) {
            (Some(a), Some(b)) => Some(b.compensating_delay_ms - a.compensating_delay_ms),
            _ => None,
        };
        let trim_delta_db = match (
            base.trim_report.as_ref().and_then(|r| r.entries.get(&id)),
            next.trim_report.as_ref().and_then(|r| r.entries.get(&id)),
        ) {
            (Some(a), Some(b)) => Some(b.applied_trim_db - a.applied_trim_db),
            _ => None,
        };
        let band_count_delta = match (base.eq_corrections.get(&id), next.eq_corrections.get(&id)) {
            (Some(a), Some(b)) => Some(b.bands.len() as isize - a.bands.len() as isize),
            _ => None,
        };
        out.insert(
            id.clone(),
            SpeakerDelta {
                speaker_id: id,
                delay_delta_ms,
                trim_delta_db,
                band_count_delta,
            },
        );
    }
    Ok(out)
}

pub fn default_sample_rate_hz() -> u32 {
    DEFAULT_SAMPLE_RATE_HZ
}

#[cfg(test)]
mod tests;
