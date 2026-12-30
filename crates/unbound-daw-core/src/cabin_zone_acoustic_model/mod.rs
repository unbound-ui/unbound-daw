use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use thiserror::Error;

pub const CABIN_ZONE_ACOUSTIC_MODEL_EXTRA_KEY: &str = "cabin_zone_acoustic_model_v1";
pub const CABIN_ZONE_SCHEMA_VERSION: u32 = 1;
pub const MAX_CABIN_SPEAKERS: usize = 24;
pub const MAX_CABIN_ZONES: usize = 6;
pub const SPEED_OF_SOUND_M_PER_S_DEFAULT: f64 = 343.2;

const MIN_CABIN_LENGTH_M: f64 = 1.2;
const MAX_CABIN_LENGTH_M: f64 = 8.0;
const MIN_CABIN_WIDTH_M: f64 = 1.0;
const MAX_CABIN_WIDTH_M: f64 = 3.2;
const MIN_CABIN_HEIGHT_M: f64 = 0.8;
const MAX_CABIN_HEIGHT_M: f64 = 2.8;
const MIN_CABIN_TEMP_C: f64 = -40.0;
const MAX_CABIN_TEMP_C: f64 = 85.0;
const MIN_TRIM_DB: f64 = -30.0;
const MAX_TRIM_DB: f64 = 18.0;
const MIN_EXTRA_DELAY_MS: f64 = 0.0;
const MAX_EXTRA_DELAY_MS: f64 = 50.0;
const MIN_HIGHPASS_HZ: f64 = 0.0;
const MAX_HIGHPASS_HZ: f64 = 20_000.0;
const MIN_LOWPASS_HZ: f64 = 20.0;
const MAX_LOWPASS_HZ: f64 = 24_000.0;
const ZERO_C_KELVIN: f64 = 273.15;
const ZERO_C_SPEED_OF_SOUND_M_PER_S: f64 = 331.3;
const MIN_ACOUSTIC_DISTANCE_M: f64 = 0.05;
const MAX_HEADREST_BAFFLE_BONUS_DB: f64 = 6.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CabinSeatZoneId {
    Driver,
    FrontPassenger,
    RearLeft,
    RearRight,
    ThirdRowLeft,
    ThirdRowRight,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CabinSpeakerRole {
    DoorWoofer,
    DashMidTweeter,
    CenterDash,
    HeadrestLeft,
    HeadrestRight,
    RoofHeight,
    RearDeckSurround,
    TrunkSubwoofer,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
pub enum CabinFocusMode {
    AllSeatsBalanced,
    DriverSweetSpot,
    FrontRowStage,
    RearExecutiveLounge,
    IndependentHeadrestZones,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct CabinPoint3D {
    pub x_m: f64,
    pub y_m: f64,
    pub z_m: f64,
}

impl CabinPoint3D {
    pub fn distance_to(&self, other: &Self) -> f64 {
        let dx = self.x_m - other.x_m;
        let dy = self.y_m - other.y_m;
        let dz = self.z_m - other.z_m;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    fn is_finite(&self) -> bool {
        self.x_m.is_finite() && self.y_m.is_finite() && self.z_m.is_finite()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CabinSpeakerChannelSpec {
    pub channel_index: u8,
    pub label: String,
    pub role: CabinSpeakerRole,
    pub primary_zone: CabinSeatZoneId,
    pub position_m: CabinPoint3D,
    pub trim_db: f64,
    pub extra_delay_ms: f64,
    pub polarity_inverted: bool,
    pub highpass_hz: f64,
    pub lowpass_hz: f64,
    pub enabled: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CabinSeatListeningTarget {
    pub zone: CabinSeatZoneId,
    pub listener_head_m: CabinPoint3D,
    pub target_spl_offset_db: f64,
    pub headrest_isolation_target_db: f64,
    pub muted: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CabinChannelAlignmentResult {
    pub channel_index: u8,
    pub distance_m: f64,
    pub auto_delay_ms: f64,
    pub total_delay_ms: f64,
    pub effective_gain_db: f64,
    pub polarity_inverted: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CabinZoneIsolationEstimate {
    pub source_zone: CabinSeatZoneId,
    pub leakage_zone: CabinSeatZoneId,
    pub estimated_isolation_db: f64,
    pub meets_target: bool,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CabinZoneAcousticModel {
    pub schema_version: u32,
    pub vehicle_profile_name: String,
    pub cabin_length_m: f64,
    pub cabin_width_m: f64,
    pub cabin_height_m: f64,
    pub cabin_temp_celsius: f64,
    pub focus_mode: CabinFocusMode,
    pub seat_targets: BTreeMap<CabinSeatZoneId, CabinSeatListeningTarget>,
    pub speakers: BTreeMap<u8, CabinSpeakerChannelSpec>,
}

#[derive(Debug, Error, Clone, PartialEq)]
pub enum CabinZoneModelError {
    #[error("座舱几何尺寸无效：长、宽、高必须为有限正数且在合理车厢范围内")]
    InvalidCabinDimensions,
    #[error("座舱温度超出有效声速计算范围（-40.0 至 85.0 摄氏度）")]
    InvalidCabinTemperature,
    #[error("扬声器通道数量超出上限（最多 {MAX_CABIN_SPEAKERS} 通道）")]
    SpeakerCapacityExceeded,
    #[error("扬声器通道 {channel_index} 参数非法：{reason}")]
    InvalidSpeakerSpec { channel_index: u8, reason: String },
    #[error("席位监听目标数量无效或缺少主驾席位配置")]
    MissingDriverSeatTarget,
    #[error("模型序列化失败：{0}")]
    SerializationFailed(String),
    #[error("模型反序列化失败：{0}")]
    DeserializationFailed(String),
}

fn make_seat_target(
    zone: CabinSeatZoneId,
    x_m: f64,
    y_m: f64,
    z_m: f64,
    target_spl_offset_db: f64,
    headrest_isolation_target_db: f64,
) -> (CabinSeatZoneId, CabinSeatListeningTarget) {
    (
        zone,
        CabinSeatListeningTarget {
            zone,
            listener_head_m: CabinPoint3D { x_m, y_m, z_m },
            target_spl_offset_db,
            headrest_isolation_target_db,
            muted: false,
        },
    )
}

#[allow(clippy::too_many_arguments)]
fn make_speaker(
    channel_index: u8,
    label: &str,
    role: CabinSpeakerRole,
    primary_zone: CabinSeatZoneId,
    x_m: f64,
    y_m: f64,
    z_m: f64,
    trim_db: f64,
    highpass_hz: f64,
    lowpass_hz: f64,
) -> (u8, CabinSpeakerChannelSpec) {
    (
        channel_index,
        CabinSpeakerChannelSpec {
            channel_index,
            label: label.to_string(),
            role,
            primary_zone,
            position_m: CabinPoint3D { x_m, y_m, z_m },
            trim_db,
            extra_delay_ms: 0.0,
            polarity_inverted: false,
            highpass_hz,
            lowpass_hz,
            enabled: true,
        },
    )
}

fn focus_mode_gain_offset_db(
    focus_mode: CabinFocusMode,
    speaker_zone: CabinSeatZoneId,
    speaker_role: CabinSpeakerRole,
    reference_zone: CabinSeatZoneId,
) -> f64 {
    let is_headrest = matches!(
        speaker_role,
        CabinSpeakerRole::HeadrestLeft | CabinSpeakerRole::HeadrestRight
    );
    match focus_mode {
        CabinFocusMode::AllSeatsBalanced => 0.0,
        CabinFocusMode::DriverSweetSpot => {
            if speaker_zone == CabinSeatZoneId::Driver {
                1.5
            } else {
                -2.0
            }
        }
        CabinFocusMode::FrontRowStage => {
            if matches!(
                speaker_zone,
                CabinSeatZoneId::Driver | CabinSeatZoneId::FrontPassenger
            ) {
                1.0
            } else {
                -3.0
            }
        }
        CabinFocusMode::RearExecutiveLounge => {
            if matches!(
                speaker_zone,
                CabinSeatZoneId::RearLeft | CabinSeatZoneId::RearRight
            ) {
                1.5
            } else if matches!(
                speaker_zone,
                CabinSeatZoneId::Driver | CabinSeatZoneId::FrontPassenger
            ) {
                -2.5
            } else {
                0.0
            }
        }
        CabinFocusMode::IndependentHeadrestZones => {
            if is_headrest && speaker_zone == reference_zone {
                2.0
            } else if is_headrest {
                -1.5
            } else {
                -6.0
            }
        }
    }
}

impl CabinZoneAcousticModel {
    pub fn preset_ev_sedan_16ch() -> Self {
        let mut seat_targets = BTreeMap::new();
        for (zone, target) in [
            make_seat_target(CabinSeatZoneId::Driver, 1.15, -0.38, 1.05, 0.0, 12.0),
            make_seat_target(CabinSeatZoneId::FrontPassenger, 1.15, 0.38, 1.05, 0.0, 12.0),
            make_seat_target(CabinSeatZoneId::RearLeft, 2.05, -0.36, 1.04, -0.5, 10.0),
            make_seat_target(CabinSeatZoneId::RearRight, 2.05, 0.36, 1.04, -0.5, 10.0),
        ] {
            seat_targets.insert(zone, target);
        }

        let mut speakers = BTreeMap::new();
        let list = [
            make_speaker(
                0,
                "主驾门低音",
                CabinSpeakerRole::DoorWoofer,
                CabinSeatZoneId::Driver,
                0.72,
                -0.74,
                0.42,
                0.0,
                60.0,
                450.0,
            ),
            make_speaker(
                1,
                "副驾门低音",
                CabinSpeakerRole::DoorWoofer,
                CabinSeatZoneId::FrontPassenger,
                0.72,
                0.74,
                0.42,
                0.0,
                60.0,
                450.0,
            ),
            make_speaker(
                2,
                "主驾仪表高音",
                CabinSpeakerRole::DashMidTweeter,
                CabinSeatZoneId::Driver,
                0.58,
                -0.56,
                0.92,
                -0.5,
                450.0,
                20_000.0,
            ),
            make_speaker(
                3,
                "副驾仪表高音",
                CabinSpeakerRole::DashMidTweeter,
                CabinSeatZoneId::FrontPassenger,
                0.58,
                0.56,
                0.92,
                -0.5,
                450.0,
                20_000.0,
            ),
            make_speaker(
                4,
                "前排中置",
                CabinSpeakerRole::CenterDash,
                CabinSeatZoneId::Driver,
                0.55,
                0.0,
                0.90,
                -1.5,
                250.0,
                18_000.0,
            ),
            make_speaker(
                5,
                "主驾头枕左",
                CabinSpeakerRole::HeadrestLeft,
                CabinSeatZoneId::Driver,
                1.24,
                -0.49,
                1.03,
                -2.0,
                180.0,
                16_000.0,
            ),
            make_speaker(
                6,
                "主驾头枕右",
                CabinSpeakerRole::HeadrestRight,
                CabinSeatZoneId::Driver,
                1.24,
                -0.27,
                1.03,
                -2.0,
                180.0,
                16_000.0,
            ),
            make_speaker(
                7,
                "副驾头枕左",
                CabinSpeakerRole::HeadrestLeft,
                CabinSeatZoneId::FrontPassenger,
                1.24,
                0.27,
                1.03,
                -2.0,
                180.0,
                16_000.0,
            ),
            make_speaker(
                8,
                "副驾头枕右",
                CabinSpeakerRole::HeadrestRight,
                CabinSeatZoneId::FrontPassenger,
                1.24,
                0.49,
                1.03,
                -2.0,
                180.0,
                16_000.0,
            ),
            make_speaker(
                9,
                "后左门低音",
                CabinSpeakerRole::DoorWoofer,
                CabinSeatZoneId::RearLeft,
                1.72,
                -0.73,
                0.44,
                -0.5,
                70.0,
                450.0,
            ),
            make_speaker(
                10,
                "后右门低音",
                CabinSpeakerRole::DoorWoofer,
                CabinSeatZoneId::RearRight,
                1.72,
                0.73,
                0.44,
                -0.5,
                70.0,
                450.0,
            ),
            make_speaker(
                11,
                "顶棚前左天空",
                CabinSpeakerRole::RoofHeight,
                CabinSeatZoneId::Driver,
                1.02,
                -0.42,
                1.34,
                -1.5,
                300.0,
                18_000.0,
            ),
            make_speaker(
                12,
                "顶棚前右天空",
                CabinSpeakerRole::RoofHeight,
                CabinSeatZoneId::FrontPassenger,
                1.02,
                0.42,
                1.34,
                -1.5,
                300.0,
                18_000.0,
            ),
            make_speaker(
                13,
                "后置环绕左",
                CabinSpeakerRole::RearDeckSurround,
                CabinSeatZoneId::RearLeft,
                2.38,
                -0.48,
                0.98,
                -1.0,
                150.0,
                18_000.0,
            ),
            make_speaker(
                14,
                "后置环绕右",
                CabinSpeakerRole::RearDeckSurround,
                CabinSeatZoneId::RearRight,
                2.38,
                0.48,
                0.98,
                -1.0,
                150.0,
                18_000.0,
            ),
            make_speaker(
                15,
                "后备厢低音炮",
                CabinSpeakerRole::TrunkSubwoofer,
                CabinSeatZoneId::Driver,
                2.65,
                0.0,
                0.45,
                2.0,
                25.0,
                90.0,
            ),
        ];
        for (ch, spec) in list {
            speakers.insert(ch, spec);
        }

        Self {
            schema_version: CABIN_ZONE_SCHEMA_VERSION,
            vehicle_profile_name: "纯电中大型轿车 16 扬声器预设".to_string(),
            cabin_length_m: 3.15,
            cabin_width_m: 1.56,
            cabin_height_m: 1.42,
            cabin_temp_celsius: 20.0,
            focus_mode: CabinFocusMode::AllSeatsBalanced,
            seat_targets,
            speakers,
        }
    }

    pub fn preset_suv_6seat_22ch() -> Self {
        let mut seat_targets = BTreeMap::new();
        for (zone, target) in [
            make_seat_target(CabinSeatZoneId::Driver, 1.18, -0.44, 1.24, 0.0, 12.0),
            make_seat_target(CabinSeatZoneId::FrontPassenger, 1.18, 0.44, 1.24, 0.0, 12.0),
            make_seat_target(CabinSeatZoneId::RearLeft, 2.15, -0.44, 1.23, 0.0, 10.0),
            make_seat_target(CabinSeatZoneId::RearRight, 2.15, 0.44, 1.23, 0.0, 10.0),
            make_seat_target(CabinSeatZoneId::ThirdRowLeft, 3.05, -0.42, 1.20, -0.5, 9.0),
            make_seat_target(CabinSeatZoneId::ThirdRowRight, 3.05, 0.42, 1.20, -0.5, 9.0),
        ] {
            seat_targets.insert(zone, target);
        }

        let mut speakers = BTreeMap::new();
        let list = [
            make_speaker(
                0,
                "主驾门低音",
                CabinSpeakerRole::DoorWoofer,
                CabinSeatZoneId::Driver,
                0.78,
                -0.86,
                0.50,
                0.0,
                55.0,
                420.0,
            ),
            make_speaker(
                1,
                "副驾门低音",
                CabinSpeakerRole::DoorWoofer,
                CabinSeatZoneId::FrontPassenger,
                0.78,
                0.86,
                0.50,
                0.0,
                55.0,
                420.0,
            ),
            make_speaker(
                2,
                "主驾仪表高音",
                CabinSpeakerRole::DashMidTweeter,
                CabinSeatZoneId::Driver,
                0.62,
                -0.66,
                1.10,
                -0.5,
                420.0,
                20_000.0,
            ),
            make_speaker(
                3,
                "副驾仪表高音",
                CabinSpeakerRole::DashMidTweeter,
                CabinSeatZoneId::FrontPassenger,
                0.62,
                0.66,
                1.10,
                -0.5,
                420.0,
                20_000.0,
            ),
            make_speaker(
                4,
                "前排中置",
                CabinSpeakerRole::CenterDash,
                CabinSeatZoneId::Driver,
                0.58,
                0.0,
                1.08,
                -1.0,
                240.0,
                18_000.0,
            ),
            make_speaker(
                5,
                "主驾头枕左",
                CabinSpeakerRole::HeadrestLeft,
                CabinSeatZoneId::Driver,
                1.27,
                -0.55,
                1.22,
                -2.0,
                180.0,
                16_000.0,
            ),
            make_speaker(
                6,
                "主驾头枕右",
                CabinSpeakerRole::HeadrestRight,
                CabinSeatZoneId::Driver,
                1.27,
                -0.33,
                1.22,
                -2.0,
                180.0,
                16_000.0,
            ),
            make_speaker(
                7,
                "副驾头枕左",
                CabinSpeakerRole::HeadrestLeft,
                CabinSeatZoneId::FrontPassenger,
                1.27,
                0.33,
                1.22,
                -2.0,
                180.0,
                16_000.0,
            ),
            make_speaker(
                8,
                "副驾头枕右",
                CabinSpeakerRole::HeadrestRight,
                CabinSeatZoneId::FrontPassenger,
                1.27,
                0.55,
                1.22,
                -2.0,
                180.0,
                16_000.0,
            ),
            make_speaker(
                9,
                "二排左门低音",
                CabinSpeakerRole::DoorWoofer,
                CabinSeatZoneId::RearLeft,
                1.80,
                -0.86,
                0.52,
                -0.5,
                65.0,
                420.0,
            ),
            make_speaker(
                10,
                "二排右门低音",
                CabinSpeakerRole::DoorWoofer,
                CabinSeatZoneId::RearRight,
                1.80,
                0.86,
                0.52,
                -0.5,
                65.0,
                420.0,
            ),
            make_speaker(
                11,
                "二排左头枕左",
                CabinSpeakerRole::HeadrestLeft,
                CabinSeatZoneId::RearLeft,
                2.24,
                -0.55,
                1.21,
                -2.0,
                180.0,
                16_000.0,
            ),
            make_speaker(
                12,
                "二排左头枕右",
                CabinSpeakerRole::HeadrestRight,
                CabinSeatZoneId::RearLeft,
                2.24,
                -0.33,
                1.21,
                -2.0,
                180.0,
                16_000.0,
            ),
            make_speaker(
                13,
                "二排右头枕左",
                CabinSpeakerRole::HeadrestLeft,
                CabinSeatZoneId::RearRight,
                2.24,
                0.33,
                1.21,
                -2.0,
                180.0,
                16_000.0,
            ),
            make_speaker(
                14,
                "二排右头枕右",
                CabinSpeakerRole::HeadrestRight,
                CabinSeatZoneId::RearRight,
                2.24,
                0.55,
                1.21,
                -2.0,
                180.0,
                16_000.0,
            ),
            make_speaker(
                15,
                "顶棚前左天空",
                CabinSpeakerRole::RoofHeight,
                CabinSeatZoneId::Driver,
                1.05,
                -0.48,
                1.62,
                -1.5,
                300.0,
                18_000.0,
            ),
            make_speaker(
                16,
                "顶棚前右天空",
                CabinSpeakerRole::RoofHeight,
                CabinSeatZoneId::FrontPassenger,
                1.05,
                0.48,
                1.62,
                -1.5,
                300.0,
                18_000.0,
            ),
            make_speaker(
                17,
                "顶棚后左天空",
                CabinSpeakerRole::RoofHeight,
                CabinSeatZoneId::RearLeft,
                2.35,
                -0.48,
                1.62,
                -1.5,
                300.0,
                18_000.0,
            ),
            make_speaker(
                18,
                "顶棚后右天空",
                CabinSpeakerRole::RoofHeight,
                CabinSeatZoneId::RearRight,
                2.35,
                0.48,
                1.62,
                -1.5,
                300.0,
                18_000.0,
            ),
            make_speaker(
                19,
                "三排左环绕",
                CabinSpeakerRole::RearDeckSurround,
                CabinSeatZoneId::ThirdRowLeft,
                3.28,
                -0.68,
                1.15,
                -1.0,
                130.0,
                18_000.0,
            ),
            make_speaker(
                20,
                "三排右环绕",
                CabinSpeakerRole::RearDeckSurround,
                CabinSeatZoneId::ThirdRowRight,
                3.28,
                0.68,
                1.15,
                -1.0,
                130.0,
                18_000.0,
            ),
            make_speaker(
                21,
                "后备厢低音炮",
                CabinSpeakerRole::TrunkSubwoofer,
                CabinSeatZoneId::Driver,
                3.65,
                0.0,
                0.52,
                2.5,
                22.0,
                85.0,
            ),
        ];
        for (ch, spec) in list {
            speakers.insert(ch, spec);
        }

        Self {
            schema_version: CABIN_ZONE_SCHEMA_VERSION,
            vehicle_profile_name: "六座大型 SUV 22 扬声器预设".to_string(),
            cabin_length_m: 4.10,
            cabin_width_m: 1.82,
            cabin_height_m: 1.72,
            cabin_temp_celsius: 20.0,
            focus_mode: CabinFocusMode::AllSeatsBalanced,
            seat_targets,
            speakers,
        }
    }

    pub fn validate(&self) -> Result<(), CabinZoneModelError> {
        let length_ok = self.cabin_length_m.is_finite()
            && (MIN_CABIN_LENGTH_M..=MAX_CABIN_LENGTH_M).contains(&self.cabin_length_m);
        let width_ok = self.cabin_width_m.is_finite()
            && (MIN_CABIN_WIDTH_M..=MAX_CABIN_WIDTH_M).contains(&self.cabin_width_m);
        let height_ok = self.cabin_height_m.is_finite()
            && (MIN_CABIN_HEIGHT_M..=MAX_CABIN_HEIGHT_M).contains(&self.cabin_height_m);
        if !length_ok || !width_ok || !height_ok {
            return Err(CabinZoneModelError::InvalidCabinDimensions);
        }

        if !self.cabin_temp_celsius.is_finite()
            || !(MIN_CABIN_TEMP_C..=MAX_CABIN_TEMP_C).contains(&self.cabin_temp_celsius)
        {
            return Err(CabinZoneModelError::InvalidCabinTemperature);
        }

        if self.seat_targets.is_empty()
            || self.seat_targets.len() > MAX_CABIN_ZONES
            || !self.seat_targets.contains_key(&CabinSeatZoneId::Driver)
        {
            return Err(CabinZoneModelError::MissingDriverSeatTarget);
        }

        for (zone, target) in &self.seat_targets {
            if *zone != target.zone
                || !target.listener_head_m.is_finite()
                || !target.target_spl_offset_db.is_finite()
                || !target.headrest_isolation_target_db.is_finite()
                || target.headrest_isolation_target_db < 0.0
            {
                return Err(CabinZoneModelError::MissingDriverSeatTarget);
            }
        }

        if self.speakers.len() > MAX_CABIN_SPEAKERS {
            return Err(CabinZoneModelError::SpeakerCapacityExceeded);
        }

        for (key, spec) in &self.speakers {
            if *key != spec.channel_index {
                return Err(CabinZoneModelError::InvalidSpeakerSpec {
                    channel_index: *key,
                    reason: "通道键与规格索引不一致".to_string(),
                });
            }
            if spec.label.trim().is_empty() {
                return Err(CabinZoneModelError::InvalidSpeakerSpec {
                    channel_index: spec.channel_index,
                    reason: "通道名称不能为空".to_string(),
                });
            }
            if !spec.position_m.is_finite() {
                return Err(CabinZoneModelError::InvalidSpeakerSpec {
                    channel_index: spec.channel_index,
                    reason: "三维坐标必须为有限数值".to_string(),
                });
            }
            if !spec.trim_db.is_finite() || !(MIN_TRIM_DB..=MAX_TRIM_DB).contains(&spec.trim_db) {
                return Err(CabinZoneModelError::InvalidSpeakerSpec {
                    channel_index: spec.channel_index,
                    reason: "电平微调超出允许范围（-30.0 至 18.0 dB）".to_string(),
                });
            }
            if !spec.extra_delay_ms.is_finite()
                || !(MIN_EXTRA_DELAY_MS..=MAX_EXTRA_DELAY_MS).contains(&spec.extra_delay_ms)
            {
                return Err(CabinZoneModelError::InvalidSpeakerSpec {
                    channel_index: spec.channel_index,
                    reason: "附加延时超出允许范围（0.0 至 50.0 ms）".to_string(),
                });
            }
            let hp_ok = spec.highpass_hz.is_finite()
                && (MIN_HIGHPASS_HZ..=MAX_HIGHPASS_HZ).contains(&spec.highpass_hz);
            let lp_ok = spec.lowpass_hz.is_finite()
                && (MIN_LOWPASS_HZ..=MAX_LOWPASS_HZ).contains(&spec.lowpass_hz);
            if !hp_ok || !lp_ok || spec.highpass_hz >= spec.lowpass_hz {
                return Err(CabinZoneModelError::InvalidSpeakerSpec {
                    channel_index: spec.channel_index,
                    reason: "分频点非法：高通频率必须低于低通频率且位于有效频带内".to_string(),
                });
            }
        }

        Ok(())
    }

    pub fn speed_of_sound_m_per_s(&self) -> f64 {
        let temp_clamped = if self.cabin_temp_celsius.is_finite() {
            self.cabin_temp_celsius
                .clamp(MIN_CABIN_TEMP_C, MAX_CABIN_TEMP_C)
        } else {
            20.0
        };
        ZERO_C_SPEED_OF_SOUND_M_PER_S * (1.0 + temp_clamped / ZERO_C_KELVIN).sqrt()
    }

    pub fn compute_time_alignment(
        &self,
        reference_zone: CabinSeatZoneId,
    ) -> Result<BTreeMap<u8, CabinChannelAlignmentResult>, CabinZoneModelError> {
        self.validate()?;
        let ref_target = self
            .seat_targets
            .get(&reference_zone)
            .ok_or(CabinZoneModelError::MissingDriverSeatTarget)?;
        let ref_point = ref_target.listener_head_m;
        let speed = self.speed_of_sound_m_per_s();

        let mut distances = BTreeMap::new();
        let mut max_enabled_distance = 0.0_f64;
        let mut any_enabled = false;
        let mut max_all_distance = 0.0_f64;

        for (ch, spec) in &self.speakers {
            let dist = spec.position_m.distance_to(&ref_point);
            distances.insert(*ch, dist);
            if dist > max_all_distance {
                max_all_distance = dist;
            }
            if spec.enabled {
                any_enabled = true;
                if dist > max_enabled_distance {
                    max_enabled_distance = dist;
                }
            }
        }

        let max_distance = if any_enabled {
            max_enabled_distance
        } else {
            max_all_distance
        };

        let mut results = BTreeMap::new();
        for (ch, spec) in &self.speakers {
            let distance_m = distances.get(ch).copied().unwrap_or(0.0);
            let auto_delay_ms = ((max_distance - distance_m).max(0.0) / speed) * 1000.0;
            let total_delay_ms = auto_delay_ms + spec.extra_delay_ms;
            let zone_offset_db = self
                .seat_targets
                .get(&spec.primary_zone)
                .map(|t| t.target_spl_offset_db)
                .unwrap_or(0.0);
            let focus_offset_db = focus_mode_gain_offset_db(
                self.focus_mode,
                spec.primary_zone,
                spec.role,
                reference_zone,
            );
            let effective_gain_db = spec.trim_db + zone_offset_db + focus_offset_db;
            results.insert(
                *ch,
                CabinChannelAlignmentResult {
                    channel_index: *ch,
                    distance_m,
                    auto_delay_ms,
                    total_delay_ms,
                    effective_gain_db,
                    polarity_inverted: spec.polarity_inverted,
                },
            );
        }

        Ok(results)
    }

    pub fn estimate_headrest_zone_isolation(&self) -> Vec<CabinZoneIsolationEstimate> {
        let mut estimates = Vec::new();
        for (source_zone, source_target) in &self.seat_targets {
            let headrest_positions: Vec<CabinPoint3D> = self
                .speakers
                .values()
                .filter(|s| {
                    s.enabled
                        && s.primary_zone == *source_zone
                        && matches!(
                            s.role,
                            CabinSpeakerRole::HeadrestLeft | CabinSpeakerRole::HeadrestRight
                        )
                })
                .map(|s| s.position_m)
                .collect();

            if headrest_positions.is_empty() {
                continue;
            }

            let count = headrest_positions.len() as f64;
            let avg_self_dist = headrest_positions
                .iter()
                .map(|p| p.distance_to(&source_target.listener_head_m))
                .sum::<f64>()
                / count;
            let safe_self = avg_self_dist.max(MIN_ACOUSTIC_DISTANCE_M);

            for (leakage_zone, leakage_target) in &self.seat_targets {
                if leakage_zone == source_zone {
                    continue;
                }
                let avg_leak_dist = headrest_positions
                    .iter()
                    .map(|p| p.distance_to(&leakage_target.listener_head_m))
                    .sum::<f64>()
                    / count;
                let safe_leak = avg_leak_dist.max(MIN_ACOUSTIC_DISTANCE_M);
                let ratio = safe_leak / safe_self;
                let spreading_db = 20.0 * ratio.log10();
                let baffle_bonus_db = (ratio - 1.0).clamp(0.0, 1.0) * MAX_HEADREST_BAFFLE_BONUS_DB;
                let estimated_isolation_db = (spreading_db + baffle_bonus_db).max(0.0);
                estimates.push(CabinZoneIsolationEstimate {
                    source_zone: *source_zone,
                    leakage_zone: *leakage_zone,
                    estimated_isolation_db,
                    meets_target: estimated_isolation_db
                        >= source_target.headrest_isolation_target_db,
                });
            }
        }
        estimates
    }

    pub fn to_extra_field_json(&self) -> Result<serde_json::Value, CabinZoneModelError> {
        self.validate()?;
        serde_json::to_value(self)
            .map_err(|err| CabinZoneModelError::SerializationFailed(err.to_string()))
    }

    pub fn from_extra_field_json(value: &serde_json::Value) -> Result<Self, CabinZoneModelError> {
        let model: Self = serde_json::from_value(value.clone())
            .map_err(|err| CabinZoneModelError::DeserializationFailed(err.to_string()))?;
        model.validate()?;
        Ok(model)
    }
}

#[cfg(test)]
mod tests;
