use std::collections::{BTreeMap, BTreeSet};
use std::fmt;

const MAX_ATMOS_TOTAL_CHANNELS: usize = 128;
const CHNA_ENTRY_BYTE_LEN: usize = 40;
const CHNA_TRACK_UID_LEN: usize = 12;
const CHNA_TRACK_FORMAT_ID_LEN: usize = 14;
const CHNA_PACK_FORMAT_ID_LEN: usize = 11;
const MIN_AZIMUTH_DEG: f64 = -180.0;
const MAX_AZIMUTH_DEG: f64 = 180.0;
const MIN_ELEVATION_DEG: f64 = -90.0;
const MAX_ELEVATION_DEG: f64 = 90.0;
const MIN_DISTANCE: f64 = 0.0;
const MAX_DISTANCE: f64 = 1.0;
const MIN_CARTESIAN_XY: f64 = -1.0;
const MAX_CARTESIAN_XY: f64 = 1.0;
const MIN_CARTESIAN_Z: f64 = 0.0;
const MAX_CARTESIAN_Z: f64 = 1.0;
const MIN_UNIT_PARAM: f64 = 0.0;
const MAX_UNIT_PARAM: f64 = 1.0;
const MAX_GAIN_LINEAR: f64 = 10.0;
const NANOS_PER_SECOND: u64 = 1_000_000_000;
const NANOS_PER_MILLI: u64 = 1_000_000;
const SECONDS_PER_MINUTE: u64 = 60;
const MINUTES_PER_HOUR: u64 = 60;
const GIMBAL_EPS_DEG: f64 = 1e-9;
const FNV1A_OFFSET_BASIS: u64 = 0xcbf2_9ce4_8422_2325;
const FNV1A_PRIME: u64 = 0x0000_0100_0000_01b3;

pub fn max_atmos_channels() -> usize {
    MAX_ATMOS_TOTAL_CHANNELS
}

pub fn chna_entry_byte_len() -> usize {
    CHNA_ENTRY_BYTE_LEN
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AdmCoordSpecError {
    NonFiniteValue {
        field: &'static str,
    },
    ValueOutOfRange {
        field: &'static str,
    },
    InvalidIdentifier {
        field: &'static str,
        value: String,
    },
    InvalidTimecodeFormat {
        raw: String,
    },
    ZeroBlockDuration {
        rtime_ns: u64,
    },
    BlockOverlap {
        object_id: String,
        prev_end_ns: u64,
        next_start_ns: u64,
    },
    BlockGap {
        object_id: String,
        prev_end_ns: u64,
        next_start_ns: u64,
    },
    BlockExceedsProgramme {
        object_id: String,
        block_end_ns: u64,
        programme_duration_ns: u64,
    },
    InvalidInterpolationLength {
        interpolation_ns: u64,
        duration_ns: u64,
    },
    JumpWithInterpolation {
        rtime_ns: u64,
    },
    EmptyObjectTimeline {
        object_id: String,
    },
    InvalidChnaByteLength {
        actual: usize,
        required: usize,
    },
    InvalidChnaTrackIndex {
        track_index: u16,
    },
    NonZeroChnaPadding {
        padding: u8,
    },
    DuplicateChnaTrackIndex {
        track_index: u16,
    },
    DuplicateChnaTrackUid {
        uid: String,
    },
    ChnaChannelBudgetExceeded {
        requested: usize,
        max_allowed: usize,
    },
    InvalidChnaAscii {
        field: &'static str,
    },
    TimeOverflow,
}

impl AdmCoordSpecError {
    pub fn message_zh(&self) -> &'static str {
        match self {
            Self::NonFiniteValue { .. } => "空间坐标或元数据参数包含非法数值（NaN 或无穷大）",
            Self::ValueOutOfRange { .. } => "空间坐标或元数据参数超出 ITU-R BS.2076 允许范围",
            Self::InvalidIdentifier { .. } => "ADM 元数据标识符前缀或十六进制格式非法",
            Self::InvalidTimecodeFormat { .. } => "ADM 时间戳格式非法，应为 HH:MM:SS.nnnnnnnnn",
            Self::ZeroBlockDuration { .. } => "动态音频对象坐标块持续时间必须大于 0 纳秒",
            Self::BlockOverlap { .. } => "同一音频对象时间线上存在重叠的坐标块时间区间",
            Self::BlockGap { .. } => "同一音频对象时间线上存在未覆盖的坐标块时间空洞",
            Self::BlockExceedsProgramme { .. } => "音频对象坐标块结束时间超出节目总时长",
            Self::InvalidInterpolationLength { .. } => "插值时长超过当前坐标块自身持续时间",
            Self::JumpWithInterpolation { .. } => "启用瞬跳标记的坐标块不得同时设置非零插值时长",
            Self::EmptyObjectTimeline { .. } => "音频对象时间线不能为空，至少需要一个坐标块",
            Self::InvalidChnaByteLength { .. } => "chna 块字节长度不是 40 字节记录的整数倍",
            Self::InvalidChnaTrackIndex { .. } => "chna 轨道序号必须为大于等于 1 的正整数",
            Self::NonZeroChnaPadding { .. } => "chna 记录末尾保留填充字节必须为 0x00",
            Self::DuplicateChnaTrackIndex { .. } => "chna 块中存在重复的轨道序号",
            Self::DuplicateChnaTrackUid { .. } => "chna 块中存在重复的 audioTrackUID",
            Self::ChnaChannelBudgetExceeded { .. } => "chna 轨道数量超出 128 通道全景声上限",
            Self::InvalidChnaAscii { .. } => "chna 标识符字段包含非 ASCII 可打印字符",
            Self::TimeOverflow => "时间计算发生 64 位无符号整数溢出",
        }
    }
}

impl fmt::Display for AdmCoordSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message_zh())
    }
}

impl std::error::Error for AdmCoordSpecError {}

fn normalize_zero(value: f64) -> f64 {
    if value == 0.0 { 0.0 } else { value }
}

fn validate_finite_range(
    value: f64,
    min: f64,
    max: f64,
    field: &'static str,
) -> Result<f64, AdmCoordSpecError> {
    if !value.is_finite() {
        return Err(AdmCoordSpecError::NonFiniteValue { field });
    }
    if value < min || value > max {
        return Err(AdmCoordSpecError::ValueOutOfRange { field });
    }
    Ok(normalize_zero(value))
}

fn is_upper_hex_str(s: &str) -> bool {
    !s.is_empty()
        && s.bytes()
            .all(|b| b.is_ascii_digit() || (b'A'..=b'F').contains(&b))
}

fn is_valid_adm_id(value: &str, prefix: &str, hex_len: usize) -> bool {
    match value.strip_prefix(prefix) {
        Some(rest) => rest.len() == hex_len && is_upper_hex_str(rest),
        None => false,
    }
}

fn is_valid_adm_suffixed_id(
    value: &str,
    prefix: &str,
    head_len: usize,
    tail_lens: &[usize],
) -> bool {
    let rest = match value.strip_prefix(prefix) {
        Some(r) => r,
        None => return false,
    };
    let (head, tail) = match rest.split_once('_') {
        Some(pair) => pair,
        None => return false,
    };
    head.len() == head_len
        && is_upper_hex_str(head)
        && tail_lens.contains(&tail.len())
        && is_upper_hex_str(tail)
}

fn validate_adm_id(
    value: &str,
    prefix: &str,
    hex_len: usize,
    field: &'static str,
) -> Result<(), AdmCoordSpecError> {
    if is_valid_adm_id(value, prefix, hex_len) {
        Ok(())
    } else {
        Err(AdmCoordSpecError::InvalidIdentifier {
            field,
            value: value.to_string(),
        })
    }
}

fn validate_adm_suffixed_id(
    value: &str,
    prefix: &str,
    head_len: usize,
    tail_lens: &[usize],
    field: &'static str,
) -> Result<(), AdmCoordSpecError> {
    if is_valid_adm_suffixed_id(value, prefix, head_len, tail_lens) {
        Ok(())
    } else {
        Err(AdmCoordSpecError::InvalidIdentifier {
            field,
            value: value.to_string(),
        })
    }
}

fn update_fnv1a(mut hash: u64, bytes: &[u8]) -> u64 {
    for byte in bytes {
        hash ^= u64::from(*byte);
        hash = hash.wrapping_mul(FNV1A_PRIME);
    }
    hash
}

fn encode_fixed_ascii<const N: usize>(
    value: &str,
    field: &'static str,
) -> Result<[u8; N], AdmCoordSpecError> {
    let raw = value.as_bytes();
    if raw.len() > N {
        return Err(AdmCoordSpecError::InvalidIdentifier {
            field,
            value: value.to_string(),
        });
    }
    let mut out = [b' '; N];
    for (idx, byte) in raw.iter().enumerate() {
        if !byte.is_ascii_graphic() && *byte != b'_' {
            return Err(AdmCoordSpecError::InvalidChnaAscii { field });
        }
        out[idx] = *byte;
    }
    Ok(out)
}

fn decode_fixed_ascii(raw: &[u8], field: &'static str) -> Result<String, AdmCoordSpecError> {
    let mut end = raw.len();
    while end > 0 && (raw[end - 1] == b' ' || raw[end - 1] == 0) {
        end -= 1;
    }
    let slice = &raw[..end];
    for byte in slice {
        if !byte.is_ascii_graphic() && *byte != b'_' {
            return Err(AdmCoordSpecError::InvalidChnaAscii { field });
        }
    }
    String::from_utf8(slice.to_vec()).map_err(|_| AdmCoordSpecError::InvalidChnaAscii { field })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum BinauralRenderMode {
    Off,
    Near,
    Mid,
    Far,
}

impl BinauralRenderMode {
    pub fn as_adm_str(self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::Near => "near",
            Self::Mid => "mid",
            Self::Far => "far",
        }
    }

    pub fn as_label_zh(self) -> &'static str {
        match self {
            Self::Off => "关闭",
            Self::Near => "近场",
            Self::Mid => "中场",
            Self::Far => "远场",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdmPolarCoord {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdmCartesianCoord {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AdmCoordValue {
    Polar(AdmPolarCoord),
    Cartesian(AdmCartesianCoord),
}

impl AdmPolarCoord {
    pub fn new(
        azimuth_deg: f64,
        elevation_deg: f64,
        distance: f64,
    ) -> Result<Self, AdmCoordSpecError> {
        let az = validate_finite_range(azimuth_deg, MIN_AZIMUTH_DEG, MAX_AZIMUTH_DEG, "azimuth")?;
        let el = validate_finite_range(
            elevation_deg,
            MIN_ELEVATION_DEG,
            MAX_ELEVATION_DEG,
            "elevation",
        )?;
        let d = validate_finite_range(distance, MIN_DISTANCE, MAX_DISTANCE, "distance")?;
        let normalized_az = if (el.abs() - MAX_ELEVATION_DEG).abs() <= GIMBAL_EPS_DEG || d == 0.0 {
            0.0
        } else {
            az
        };
        Ok(Self {
            azimuth_deg: normalize_zero(normalized_az),
            elevation_deg: el,
            distance: d,
        })
    }

    pub fn to_cartesian(self) -> Result<AdmCartesianCoord, AdmCoordSpecError> {
        let valid = Self::new(self.azimuth_deg, self.elevation_deg, self.distance)?;
        let az_rad = valid.azimuth_deg.to_radians();
        let el_rad = valid.elevation_deg.to_radians();
        let cos_el = el_rad.cos();
        let x = normalize_zero(-valid.distance * az_rad.sin() * cos_el);
        let y = normalize_zero(valid.distance * az_rad.cos() * cos_el);
        let z_raw = valid.distance * el_rad.sin();
        let z = normalize_zero(z_raw.clamp(MIN_CARTESIAN_Z, MAX_CARTESIAN_Z));
        Ok(AdmCartesianCoord {
            x: x.clamp(MIN_CARTESIAN_XY, MAX_CARTESIAN_XY),
            y: y.clamp(MIN_CARTESIAN_XY, MAX_CARTESIAN_XY),
            z,
        })
    }
}

impl AdmCartesianCoord {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, AdmCoordSpecError> {
        let vx = validate_finite_range(x, MIN_CARTESIAN_XY, MAX_CARTESIAN_XY, "x")?;
        let vy = validate_finite_range(y, MIN_CARTESIAN_XY, MAX_CARTESIAN_XY, "y")?;
        let vz = validate_finite_range(z, MIN_CARTESIAN_Z, MAX_CARTESIAN_Z, "z")?;
        Ok(Self {
            x: vx,
            y: vy,
            z: vz,
        })
    }

    pub fn to_polar(self) -> Result<AdmPolarCoord, AdmCoordSpecError> {
        let valid = Self::new(self.x, self.y, self.z)?;
        let raw_dist = (valid.x * valid.x + valid.y * valid.y + valid.z * valid.z).sqrt();
        if raw_dist <= 0.0 {
            return Ok(AdmPolarCoord {
                azimuth_deg: 0.0,
                elevation_deg: 0.0,
                distance: 0.0,
            });
        }
        let clamped_dist = raw_dist.clamp(MIN_DISTANCE, MAX_DISTANCE);
        let sin_el = (valid.z / raw_dist).clamp(-1.0, 1.0);
        let el_deg = sin_el.asin().to_degrees();
        let az_deg = if (el_deg.abs() - MAX_ELEVATION_DEG).abs() <= GIMBAL_EPS_DEG {
            0.0
        } else {
            (-valid.x).atan2(valid.y).to_degrees()
        };
        AdmPolarCoord::new(az_deg, el_deg, clamped_dist)
    }

    pub fn lerp(self, other: Self, t: f64) -> Result<Self, AdmCoordSpecError> {
        let clamped_t = validate_finite_range(t, 0.0, 1.0, "interpolation_t")?;
        let inv_t = 1.0 - clamped_t;
        Self::new(
            self.x * inv_t + other.x * clamped_t,
            self.y * inv_t + other.y * clamped_t,
            self.z * inv_t + other.z * clamped_t,
        )
    }
}

impl AdmCoordValue {
    pub fn validate(self) -> Result<Self, AdmCoordSpecError> {
        match self {
            Self::Polar(p) => Ok(Self::Polar(AdmPolarCoord::new(
                p.azimuth_deg,
                p.elevation_deg,
                p.distance,
            )?)),
            Self::Cartesian(c) => Ok(Self::Cartesian(AdmCartesianCoord::new(c.x, c.y, c.z)?)),
        }
    }

    pub fn is_cartesian(self) -> bool {
        matches!(self, Self::Cartesian(_))
    }

    pub fn as_cartesian(self) -> Result<AdmCartesianCoord, AdmCoordSpecError> {
        match self {
            Self::Polar(p) => p.to_cartesian(),
            Self::Cartesian(c) => AdmCartesianCoord::new(c.x, c.y, c.z),
        }
    }

    pub fn as_polar(self) -> Result<AdmPolarCoord, AdmCoordSpecError> {
        match self {
            Self::Polar(p) => AdmPolarCoord::new(p.azimuth_deg, p.elevation_deg, p.distance),
            Self::Cartesian(c) => c.to_polar(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct AdmExtent {
    pub width: f64,
    pub height: f64,
    pub depth: f64,
}

impl AdmExtent {
    pub fn new(width: f64, height: f64, depth: f64) -> Result<Self, AdmCoordSpecError> {
        let w = validate_finite_range(width, MIN_UNIT_PARAM, MAX_UNIT_PARAM, "width")?;
        let h = validate_finite_range(height, MIN_UNIT_PARAM, MAX_UNIT_PARAM, "height")?;
        let d = validate_finite_range(depth, MIN_UNIT_PARAM, MAX_UNIT_PARAM, "depth")?;
        Ok(Self {
            width: w,
            height: h,
            depth: d,
        })
    }

    pub fn point_source() -> Self {
        Self {
            width: 0.0,
            height: 0.0,
            depth: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub struct AdmTimecode {
    pub total_ns: u64,
}

impl AdmTimecode {
    pub fn from_nanos(total_ns: u64) -> Self {
        Self { total_ns }
    }

    pub fn format_adm(self) -> String {
        let total_sec = self.total_ns / NANOS_PER_SECOND;
        let nanos = self.total_ns % NANOS_PER_SECOND;
        let hours = total_sec / (SECONDS_PER_MINUTE * MINUTES_PER_HOUR);
        let rem_sec = total_sec % (SECONDS_PER_MINUTE * MINUTES_PER_HOUR);
        let minutes = rem_sec / SECONDS_PER_MINUTE;
        let seconds = rem_sec % SECONDS_PER_MINUTE;
        format!("{hours:02}:{minutes:02}:{seconds:02}.{nanos:09}")
    }

    pub fn parse_adm(raw: &str) -> Result<Self, AdmCoordSpecError> {
        let mut parts = raw.split(':');
        let h_str = parts
            .next()
            .ok_or_else(|| AdmCoordSpecError::InvalidTimecodeFormat {
                raw: raw.to_string(),
            })?;
        let m_str = parts
            .next()
            .ok_or_else(|| AdmCoordSpecError::InvalidTimecodeFormat {
                raw: raw.to_string(),
            })?;
        let s_part = parts
            .next()
            .ok_or_else(|| AdmCoordSpecError::InvalidTimecodeFormat {
                raw: raw.to_string(),
            })?;
        if parts.next().is_some() {
            return Err(AdmCoordSpecError::InvalidTimecodeFormat {
                raw: raw.to_string(),
            });
        }
        let hours: u64 = h_str
            .parse()
            .map_err(|_| AdmCoordSpecError::InvalidTimecodeFormat {
                raw: raw.to_string(),
            })?;
        let minutes: u64 = m_str
            .parse()
            .map_err(|_| AdmCoordSpecError::InvalidTimecodeFormat {
                raw: raw.to_string(),
            })?;
        if minutes >= SECONDS_PER_MINUTE {
            return Err(AdmCoordSpecError::InvalidTimecodeFormat {
                raw: raw.to_string(),
            });
        }
        let (sec_str, frac_str) = match s_part.split_once('.') {
            Some((s, f)) => (s, f),
            None => (s_part, ""),
        };
        let seconds: u64 =
            sec_str
                .parse()
                .map_err(|_| AdmCoordSpecError::InvalidTimecodeFormat {
                    raw: raw.to_string(),
                })?;
        if seconds >= SECONDS_PER_MINUTE {
            return Err(AdmCoordSpecError::InvalidTimecodeFormat {
                raw: raw.to_string(),
            });
        }
        if frac_str.len() > 9 || !frac_str.bytes().all(|b| b.is_ascii_digit()) {
            return Err(AdmCoordSpecError::InvalidTimecodeFormat {
                raw: raw.to_string(),
            });
        }
        let mut frac_ns: u64 = 0;
        if !frac_str.is_empty() {
            let parsed_frac: u64 =
                frac_str
                    .parse()
                    .map_err(|_| AdmCoordSpecError::InvalidTimecodeFormat {
                        raw: raw.to_string(),
                    })?;
            let scale_pow = 9u32.saturating_sub(frac_str.len() as u32);
            let scale = 10u64.pow(scale_pow);
            frac_ns = parsed_frac
                .checked_mul(scale)
                .ok_or(AdmCoordSpecError::TimeOverflow)?;
        }
        let total_sec = hours
            .checked_mul(SECONDS_PER_MINUTE * MINUTES_PER_HOUR)
            .and_then(|v| v.checked_add(minutes.checked_mul(SECONDS_PER_MINUTE)?))
            .and_then(|v| v.checked_add(seconds))
            .ok_or(AdmCoordSpecError::TimeOverflow)?;
        let total_ns = total_sec
            .checked_mul(NANOS_PER_SECOND)
            .and_then(|v| v.checked_add(frac_ns))
            .ok_or(AdmCoordSpecError::TimeOverflow)?;
        Ok(Self { total_ns })
    }

    pub fn from_millis(ms: u64) -> Result<Self, AdmCoordSpecError> {
        let total_ns = ms
            .checked_mul(NANOS_PER_MILLI)
            .ok_or(AdmCoordSpecError::TimeOverflow)?;
        Ok(Self { total_ns })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdmBlockFormat {
    pub block_id: String,
    pub rtime_ns: u64,
    pub duration_ns: u64,
    pub coord: AdmCoordValue,
    pub extent: AdmExtent,
    pub gain_linear: f64,
    pub diffuse: f64,
    pub jump_position: bool,
    pub interpolation_length_ns: u64,
    pub binaural_mode: BinauralRenderMode,
}

impl AdmBlockFormat {
    pub fn validate(&self) -> Result<(), AdmCoordSpecError> {
        validate_adm_suffixed_id(&self.block_id, "AB_", 8, &[2, 8], "audioBlockFormatID")?;
        if self.duration_ns == 0 {
            return Err(AdmCoordSpecError::ZeroBlockDuration {
                rtime_ns: self.rtime_ns,
            });
        }
        self.coord.validate()?;
        AdmExtent::new(self.extent.width, self.extent.height, self.extent.depth)?;
        validate_finite_range(self.gain_linear, 0.0, MAX_GAIN_LINEAR, "gain_linear")?;
        validate_finite_range(self.diffuse, MIN_UNIT_PARAM, MAX_UNIT_PARAM, "diffuse")?;
        if self.jump_position && self.interpolation_length_ns > 0 {
            return Err(AdmCoordSpecError::JumpWithInterpolation {
                rtime_ns: self.rtime_ns,
            });
        }
        if self.interpolation_length_ns > self.duration_ns {
            return Err(AdmCoordSpecError::InvalidInterpolationLength {
                interpolation_ns: self.interpolation_length_ns,
                duration_ns: self.duration_ns,
            });
        }
        self.end_ns()?;
        Ok(())
    }

    pub fn end_ns(&self) -> Result<u64, AdmCoordSpecError> {
        self.rtime_ns
            .checked_add(self.duration_ns)
            .ok_or(AdmCoordSpecError::TimeOverflow)
    }

    pub fn to_axml_fragment(&self) -> Result<String, AdmCoordSpecError> {
        self.validate()?;
        let rtime_str = AdmTimecode::from_nanos(self.rtime_ns).format_adm();
        let dur_str = AdmTimecode::from_nanos(self.duration_ns).format_adm();
        let cart_flag = if self.coord.is_cartesian() { "1" } else { "0" };
        let jump_flag = if self.jump_position { "1" } else { "0" };
        let interp_attr = if self.interpolation_length_ns > 0 {
            let interp_str = AdmTimecode::from_nanos(self.interpolation_length_ns).format_adm();
            format!(" interpolationLength=\"{interp_str}\"")
        } else {
            String::new()
        };
        let pos_xml = match self.coord {
            AdmCoordValue::Cartesian(c) => format!(
                "<position coordinate=\"X\">{:.6}</position><position coordinate=\"Y\">{:.6}</position><position coordinate=\"Z\">{:.6}</position>",
                normalize_zero(c.x),
                normalize_zero(c.y),
                normalize_zero(c.z),
            ),
            AdmCoordValue::Polar(p) => format!(
                "<position coordinate=\"azimuth\">{:.6}</position><position coordinate=\"elevation\">{:.6}</position><position coordinate=\"distance\">{:.6}</position>",
                normalize_zero(p.azimuth_deg),
                normalize_zero(p.elevation_deg),
                normalize_zero(p.distance),
            ),
        };
        Ok(format!(
            "<audioBlockFormat audioBlockFormatID=\"{}\" rtime=\"{}\" duration=\"{}\"><cartesian>{}</cartesian>{}<width>{:.6}</width><height>{:.6}</height><depth>{:.6}</depth><gain>{:.6}</gain><diffuse>{:.6}</diffuse><jumpPosition{}>{}</jumpPosition><binauralRenderMode>{}</binauralRenderMode></audioBlockFormat>",
            self.block_id,
            rtime_str,
            dur_str,
            cart_flag,
            pos_xml,
            normalize_zero(self.extent.width),
            normalize_zero(self.extent.height),
            normalize_zero(self.extent.depth),
            normalize_zero(self.gain_linear),
            normalize_zero(self.diffuse),
            interp_attr,
            jump_flag,
            self.binaural_mode.as_adm_str(),
        ))
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmChnaEntry {
    pub track_index: u16,
    pub audio_track_uid: String,
    pub audio_track_format_id: String,
    pub audio_pack_format_id: String,
}

impl AdmChnaEntry {
    pub fn validate(&self) -> Result<(), AdmCoordSpecError> {
        if self.track_index == 0 {
            return Err(AdmCoordSpecError::InvalidChnaTrackIndex {
                track_index: self.track_index,
            });
        }
        validate_adm_id(&self.audio_track_uid, "ATU_", 8, "audioTrackUID")?;
        validate_adm_suffixed_id(
            &self.audio_track_format_id,
            "AT_",
            8,
            &[2],
            "audioTrackFormatID",
        )?;
        validate_adm_id(&self.audio_pack_format_id, "AP_", 8, "audioPackFormatID")?;
        Ok(())
    }

    pub fn encode_bytes(&self) -> Result<[u8; CHNA_ENTRY_BYTE_LEN], AdmCoordSpecError> {
        self.validate()?;
        let uid_bytes =
            encode_fixed_ascii::<CHNA_TRACK_UID_LEN>(&self.audio_track_uid, "audioTrackUID")?;
        let tf_bytes = encode_fixed_ascii::<CHNA_TRACK_FORMAT_ID_LEN>(
            &self.audio_track_format_id,
            "audioTrackFormatID",
        )?;
        let pf_bytes = encode_fixed_ascii::<CHNA_PACK_FORMAT_ID_LEN>(
            &self.audio_pack_format_id,
            "audioPackFormatID",
        )?;
        let mut buf = [0u8; CHNA_ENTRY_BYTE_LEN];
        let idx_bytes = self.track_index.to_le_bytes();
        buf[0] = idx_bytes[0];
        buf[1] = idx_bytes[1];
        buf[2..14].copy_from_slice(&uid_bytes);
        buf[14..28].copy_from_slice(&tf_bytes);
        buf[28..39].copy_from_slice(&pf_bytes);
        buf[39] = 0;
        Ok(buf)
    }

    pub fn decode_bytes(raw: &[u8]) -> Result<Self, AdmCoordSpecError> {
        if raw.len() != CHNA_ENTRY_BYTE_LEN {
            return Err(AdmCoordSpecError::InvalidChnaByteLength {
                actual: raw.len(),
                required: CHNA_ENTRY_BYTE_LEN,
            });
        }
        let track_index = u16::from_le_bytes([raw[0], raw[1]]);
        let padding = raw[39];
        if padding != 0 {
            return Err(AdmCoordSpecError::NonZeroChnaPadding { padding });
        }
        let audio_track_uid = decode_fixed_ascii(&raw[2..14], "audioTrackUID")?;
        let audio_track_format_id = decode_fixed_ascii(&raw[14..28], "audioTrackFormatID")?;
        let audio_pack_format_id = decode_fixed_ascii(&raw[28..39], "audioPackFormatID")?;
        let entry = Self {
            track_index,
            audio_track_uid,
            audio_track_format_id,
            audio_pack_format_id,
        };
        entry.validate()?;
        Ok(entry)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AdmChnaChunk {
    pub entries: BTreeMap<u16, AdmChnaEntry>,
}

impl AdmChnaChunk {
    pub fn new() -> Self {
        Self {
            entries: BTreeMap::new(),
        }
    }

    pub fn insert(&mut self, entry: AdmChnaEntry) -> Result<(), AdmCoordSpecError> {
        entry.validate()?;
        if self.entries.contains_key(&entry.track_index) {
            return Err(AdmCoordSpecError::DuplicateChnaTrackIndex {
                track_index: entry.track_index,
            });
        }
        if self.entries.len() >= MAX_ATMOS_TOTAL_CHANNELS {
            return Err(AdmCoordSpecError::ChnaChannelBudgetExceeded {
                requested: self.entries.len() + 1,
                max_allowed: MAX_ATMOS_TOTAL_CHANNELS,
            });
        }
        for existing in self.entries.values() {
            if existing.audio_track_uid == entry.audio_track_uid {
                return Err(AdmCoordSpecError::DuplicateChnaTrackUid {
                    uid: entry.audio_track_uid,
                });
            }
        }
        self.entries.insert(entry.track_index, entry);
        Ok(())
    }

    pub fn validate(&self) -> Result<(), AdmCoordSpecError> {
        if self.entries.len() > MAX_ATMOS_TOTAL_CHANNELS {
            return Err(AdmCoordSpecError::ChnaChannelBudgetExceeded {
                requested: self.entries.len(),
                max_allowed: MAX_ATMOS_TOTAL_CHANNELS,
            });
        }
        let mut seen_uids = BTreeSet::new();
        for (key, entry) in &self.entries {
            if *key != entry.track_index {
                return Err(AdmCoordSpecError::InvalidChnaTrackIndex {
                    track_index: entry.track_index,
                });
            }
            entry.validate()?;
            if !seen_uids.insert(&entry.audio_track_uid) {
                return Err(AdmCoordSpecError::DuplicateChnaTrackUid {
                    uid: entry.audio_track_uid.clone(),
                });
            }
        }
        Ok(())
    }

    pub fn encode_all(&self) -> Result<Vec<u8>, AdmCoordSpecError> {
        self.validate()?;
        let mut out = Vec::with_capacity(self.entries.len() * CHNA_ENTRY_BYTE_LEN);
        for entry in self.entries.values() {
            let record = entry.encode_bytes()?;
            out.extend_from_slice(&record);
        }
        Ok(out)
    }

    pub fn decode_all(raw: &[u8]) -> Result<Self, AdmCoordSpecError> {
        if raw.len() % CHNA_ENTRY_BYTE_LEN != 0 {
            return Err(AdmCoordSpecError::InvalidChnaByteLength {
                actual: raw.len(),
                required: CHNA_ENTRY_BYTE_LEN,
            });
        }
        let mut chunk = Self::new();
        let mut offset = 0usize;
        while offset < raw.len() {
            let slice = &raw[offset..offset + CHNA_ENTRY_BYTE_LEN];
            let entry = AdmChnaEntry::decode_bytes(slice)?;
            chunk.insert(entry)?;
            offset += CHNA_ENTRY_BYTE_LEN;
        }
        Ok(chunk)
    }
}

impl Default for AdmChnaChunk {
    fn default() -> Self {
        Self::new()
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TimelineBoundaryReport {
    pub object_id: String,
    pub block_count: usize,
    pub first_start_ns: u64,
    pub last_end_ns: u64,
    pub contiguous: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdmObjectTimeline {
    pub object_id: String,
    pub channel_format_id: String,
    pub blocks: BTreeMap<u64, AdmBlockFormat>,
}

impl AdmObjectTimeline {
    pub fn new(object_id: String, channel_format_id: String) -> Result<Self, AdmCoordSpecError> {
        validate_adm_id(&object_id, "AO_", 4, "audioObjectID")?;
        validate_adm_id(&channel_format_id, "AC_", 8, "audioChannelFormatID")?;
        Ok(Self {
            object_id,
            channel_format_id,
            blocks: BTreeMap::new(),
        })
    }

    pub fn insert_block(&mut self, block: AdmBlockFormat) -> Result<(), AdmCoordSpecError> {
        block.validate()?;
        self.blocks.insert(block.rtime_ns, block);
        Ok(())
    }

    pub fn validate_boundaries(
        &self,
        programme_duration_ns: u64,
        require_contiguous: bool,
    ) -> Result<TimelineBoundaryReport, AdmCoordSpecError> {
        if self.blocks.is_empty() {
            return Err(AdmCoordSpecError::EmptyObjectTimeline {
                object_id: self.object_id.clone(),
            });
        }
        let mut prev_end: Option<u64> = None;
        let mut first_start_ns = 0u64;
        let mut last_end_ns = 0u64;
        let mut contiguous = true;
        for (idx, (key, block)) in self.blocks.iter().enumerate() {
            block.validate()?;
            if *key != block.rtime_ns {
                return Err(AdmCoordSpecError::BlockOverlap {
                    object_id: self.object_id.clone(),
                    prev_end_ns: *key,
                    next_start_ns: block.rtime_ns,
                });
            }
            let end_ns = block.end_ns()?;
            if end_ns > programme_duration_ns {
                return Err(AdmCoordSpecError::BlockExceedsProgramme {
                    object_id: self.object_id.clone(),
                    block_end_ns: end_ns,
                    programme_duration_ns,
                });
            }
            if idx == 0 {
                first_start_ns = block.rtime_ns;
            }
            if let Some(prev) = prev_end {
                if block.rtime_ns < prev {
                    return Err(AdmCoordSpecError::BlockOverlap {
                        object_id: self.object_id.clone(),
                        prev_end_ns: prev,
                        next_start_ns: block.rtime_ns,
                    });
                }
                if block.rtime_ns > prev {
                    contiguous = false;
                    if require_contiguous {
                        return Err(AdmCoordSpecError::BlockGap {
                            object_id: self.object_id.clone(),
                            prev_end_ns: prev,
                            next_start_ns: block.rtime_ns,
                        });
                    }
                }
            }
            prev_end = Some(end_ns);
            last_end_ns = end_ns;
        }
        Ok(TimelineBoundaryReport {
            object_id: self.object_id.clone(),
            block_count: self.blocks.len(),
            first_start_ns,
            last_end_ns,
            contiguous,
        })
    }

    pub fn sample_cartesian_at(
        &self,
        query_time_ns: u64,
    ) -> Result<Option<AdmCartesianCoord>, AdmCoordSpecError> {
        let mut active: Option<&AdmBlockFormat> = None;
        let mut prev_block: Option<&AdmBlockFormat> = None;
        for block in self.blocks.values() {
            let end_ns = block.end_ns()?;
            if query_time_ns >= block.rtime_ns && query_time_ns < end_ns {
                active = Some(block);
                break;
            }
            prev_block = Some(block);
        }
        let current = match active {
            Some(b) => b,
            None => return Ok(None),
        };
        let target_cart = current.coord.as_cartesian()?;
        if current.jump_position || current.interpolation_length_ns == 0 {
            return Ok(Some(target_cart));
        }
        let elapsed = query_time_ns.saturating_sub(current.rtime_ns);
        if elapsed >= current.interpolation_length_ns {
            return Ok(Some(target_cart));
        }
        let start_cart = match prev_block {
            Some(prev) => prev.coord.as_cartesian()?,
            None => return Ok(Some(target_cart)),
        };
        let t = (elapsed as f64) / (current.interpolation_length_ns as f64);
        Ok(Some(start_cart.lerp(target_cart, t)?))
    }

    pub fn to_axml_fragment(&self) -> Result<String, AdmCoordSpecError> {
        let mut body = String::new();
        for block in self.blocks.values() {
            body.push_str(&block.to_axml_fragment()?);
        }
        Ok(format!(
            "<audioChannelFormat audioChannelFormatID=\"{}\" typeLabel=\"0003\" typeDefinition=\"Objects\">{}</audioChannelFormat>",
            self.channel_format_id, body
        ))
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AdmObjectCoordSpec {
    pub programme_duration_ns: u64,
    pub chna: AdmChnaChunk,
    pub objects: BTreeMap<String, AdmObjectTimeline>,
}

impl AdmObjectCoordSpec {
    pub fn validate_all(
        &self,
        require_contiguous: bool,
    ) -> Result<Vec<TimelineBoundaryReport>, AdmCoordSpecError> {
        self.chna.validate()?;
        let mut reports = Vec::with_capacity(self.objects.len());
        for timeline in self.objects.values() {
            let report =
                timeline.validate_boundaries(self.programme_duration_ns, require_contiguous)?;
            reports.push(report);
        }
        Ok(reports)
    }

    pub fn fingerprint_fnv1a64(&self) -> Result<u64, AdmCoordSpecError> {
        let chna_bytes = self.chna.encode_all()?;
        let mut hash = FNV1A_OFFSET_BASIS;
        hash = update_fnv1a(hash, &self.programme_duration_ns.to_le_bytes());
        hash = update_fnv1a(hash, &chna_bytes);
        for timeline in self.objects.values() {
            let axml = timeline.to_axml_fragment()?;
            hash = update_fnv1a(hash, timeline.object_id.as_bytes());
            hash = update_fnv1a(hash, axml.as_bytes());
        }
        Ok(hash)
    }
}

#[cfg(test)]
mod tests;
