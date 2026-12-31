use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

const MAX_KEYFRAMES: usize = 4096;
const MIN_COORD: f64 = -1.0;
const MAX_COORD: f64 = 1.0;
const MIN_SIZE: f64 = 0.0;
const MAX_SIZE: f64 = 1.0;
const MAX_OBJECT_ID_LEN: usize = 64;
const FORMAT_HEADER: &str = "SOTK1";

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CoordinateSystem {
    Cartesian,
    Spherical,
}

impl CoordinateSystem {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Cartesian => "cartesian",
            Self::Spherical => "spherical",
        }
    }

    pub fn parse_label(label: &str) -> Result<Self, TrajectoryError> {
        match label {
            "cartesian" => Ok(Self::Cartesian),
            "spherical" => Ok(Self::Spherical),
            _ => Err(TrajectoryError::InvalidFormat {
                line: 1,
                detail: "不支持的坐标系标识",
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InterpolationMode {
    Hold,
    Linear,
    EaseIn,
    EaseOut,
    EaseInOut,
    CatmullRom,
}

impl InterpolationMode {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Hold => "hold",
            Self::Linear => "linear",
            Self::EaseIn => "ease_in",
            Self::EaseOut => "ease_out",
            Self::EaseInOut => "ease_in_out",
            Self::CatmullRom => "catmull_rom",
        }
    }

    pub fn parse_label(label: &str, line: usize) -> Result<Self, TrajectoryError> {
        match label {
            "hold" => Ok(Self::Hold),
            "linear" => Ok(Self::Linear),
            "ease_in" => Ok(Self::EaseIn),
            "ease_out" => Ok(Self::EaseOut),
            "ease_in_out" => Ok(Self::EaseInOut),
            "catmull_rom" => Ok(Self::CatmullRom),
            _ => Err(TrajectoryError::InvalidFormat {
                line,
                detail: "不支持的插值模式",
            }),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Vec3 {
    pub x: f64,
    pub y: f64,
    pub z: f64,
}

impl Vec3 {
    pub fn new(x: f64, y: f64, z: f64) -> Result<Self, TrajectoryError> {
        let value = Self { x, y, z };
        value.validate()?;
        Ok(value)
    }

    pub fn validate(&self) -> Result<(), TrajectoryError> {
        validate_coord("x", self.x)?;
        validate_coord("y", self.y)?;
        validate_coord("z", self.z)?;
        Ok(())
    }

    pub fn distance_to(&self, other: &Self) -> f64 {
        let dx = self.x - other.x;
        let dy = self.y - other.y;
        let dz = self.z - other.z;
        (dx * dx + dy * dy + dz * dz).sqrt()
    }

    pub fn lerp(&self, other: &Self, t: f64) -> Self {
        Self {
            x: self.x + (other.x - self.x) * t,
            y: self.y + (other.y - self.y) * t,
            z: self.z + (other.z - self.z) * t,
        }
    }

    pub fn clamp_unit(&self) -> Self {
        Self {
            x: self.x.clamp(MIN_COORD, MAX_COORD),
            y: self.y.clamp(MIN_COORD, MAX_COORD),
            z: self.z.clamp(MIN_COORD, MAX_COORD),
        }
    }

    pub fn to_spherical_degrees(&self) -> (f64, f64, f64) {
        let radius = (self.x * self.x + self.y * self.y + self.z * self.z).sqrt();
        if radius == 0.0 {
            return (0.0, 0.0, 0.0);
        }
        let azimuth = self.x.atan2(self.y).to_degrees();
        let elevation = (self.z / radius).clamp(-1.0, 1.0).asin().to_degrees();
        (azimuth, elevation, radius)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct TrajectoryKeyframe {
    pub time_ms: u64,
    pub position: Vec3,
    pub size: f64,
    pub interpolation: InterpolationMode,
}

impl TrajectoryKeyframe {
    pub fn new(
        time_ms: u64,
        position: Vec3,
        size: f64,
        interpolation: InterpolationMode,
    ) -> Result<Self, TrajectoryError> {
        let keyframe = Self {
            time_ms,
            position,
            size,
            interpolation,
        };
        keyframe.validate()?;
        Ok(keyframe)
    }

    pub fn validate(&self) -> Result<(), TrajectoryError> {
        self.position.validate()?;
        validate_size(self.size)?;
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct SampledObjectState {
    pub time_ms: u64,
    pub position: Vec3,
    pub size: f64,
}

#[derive(Clone, Debug, PartialEq)]
pub struct ObjectTrajectory {
    object_id: String,
    coordinate_system: CoordinateSystem,
    duration_ms: u64,
    keyframes: Vec<TrajectoryKeyframe>,
}

impl ObjectTrajectory {
    pub fn new(
        object_id: String,
        coordinate_system: CoordinateSystem,
        duration_ms: u64,
    ) -> Result<Self, TrajectoryError> {
        validate_object_id(&object_id)?;
        if duration_ms == 0 {
            return Err(TrajectoryError::InvalidDuration);
        }
        Ok(Self {
            object_id,
            coordinate_system,
            duration_ms,
            keyframes: Vec::new(),
        })
    }

    pub fn object_id(&self) -> &str {
        &self.object_id
    }

    pub fn coordinate_system(&self) -> CoordinateSystem {
        self.coordinate_system
    }

    pub fn duration_ms(&self) -> u64 {
        self.duration_ms
    }

    pub fn keyframes(&self) -> &[TrajectoryKeyframe] {
        &self.keyframes
    }

    pub fn add_keyframe(&mut self, keyframe: TrajectoryKeyframe) -> Result<(), TrajectoryError> {
        keyframe.validate()?;
        if keyframe.time_ms > self.duration_ms {
            return Err(TrajectoryError::TimestampOutOfRange {
                time_ms: keyframe.time_ms,
                duration_ms: self.duration_ms,
            });
        }
        if self.keyframes.len() >= MAX_KEYFRAMES {
            return Err(TrajectoryError::KeyframeLimitExceeded {
                max_count: MAX_KEYFRAMES,
            });
        }
        match self
            .keyframes
            .binary_search_by_key(&keyframe.time_ms, |item| item.time_ms)
        {
            Ok(_) => Err(TrajectoryError::DuplicateTimestamp {
                time_ms: keyframe.time_ms,
            }),
            Err(index) => {
                self.keyframes.insert(index, keyframe);
                Ok(())
            }
        }
    }

    pub fn remove_keyframe_at(
        &mut self,
        time_ms: u64,
    ) -> Result<TrajectoryKeyframe, TrajectoryError> {
        match self
            .keyframes
            .binary_search_by_key(&time_ms, |item| item.time_ms)
        {
            Ok(index) => Ok(self.keyframes.remove(index)),
            Err(_) => Err(TrajectoryError::KeyframeNotFound { time_ms }),
        }
    }

    pub fn validate(&self) -> Result<(), TrajectoryError> {
        validate_object_id(&self.object_id)?;
        if self.duration_ms == 0 {
            return Err(TrajectoryError::InvalidDuration);
        }
        if self.keyframes.is_empty() {
            return Err(TrajectoryError::EmptyKeyframes);
        }
        if self.keyframes.len() > MAX_KEYFRAMES {
            return Err(TrajectoryError::KeyframeLimitExceeded {
                max_count: MAX_KEYFRAMES,
            });
        }
        let mut previous_ms: Option<u64> = None;
        for frame in &self.keyframes {
            frame.validate()?;
            if frame.time_ms > self.duration_ms {
                return Err(TrajectoryError::TimestampOutOfRange {
                    time_ms: frame.time_ms,
                    duration_ms: self.duration_ms,
                });
            }
            if let Some(prev_ms) = previous_ms {
                if frame.time_ms == prev_ms {
                    return Err(TrajectoryError::DuplicateTimestamp {
                        time_ms: frame.time_ms,
                    });
                }
                if frame.time_ms < prev_ms {
                    return Err(TrajectoryError::UnsortedKeyframes {
                        prev_ms,
                        next_ms: frame.time_ms,
                    });
                }
            }
            previous_ms = Some(frame.time_ms);
        }
        Ok(())
    }

    pub fn sample_at(&self, time_ms: u64) -> Result<SampledObjectState, TrajectoryError> {
        self.validate()?;
        if time_ms > self.duration_ms {
            return Err(TrajectoryError::TimestampOutOfRange {
                time_ms,
                duration_ms: self.duration_ms,
            });
        }
        let first = &self.keyframes[0];
        if time_ms <= first.time_ms {
            return Ok(SampledObjectState {
                time_ms,
                position: first.position,
                size: first.size,
            });
        }
        let last_index = self.keyframes.len() - 1;
        let last = &self.keyframes[last_index];
        if time_ms >= last.time_ms {
            return Ok(SampledObjectState {
                time_ms,
                position: last.position,
                size: last.size,
            });
        }
        let right_index = match self
            .keyframes
            .binary_search_by_key(&time_ms, |item| item.time_ms)
        {
            Ok(index) => {
                let exact = &self.keyframes[index];
                return Ok(SampledObjectState {
                    time_ms,
                    position: exact.position,
                    size: exact.size,
                });
            }
            Err(index) => index,
        };
        let left_index = right_index - 1;
        let left = &self.keyframes[left_index];
        let right = &self.keyframes[right_index];
        let span = (right.time_ms - left.time_ms) as f64;
        let u = (time_ms - left.time_ms) as f64 / span;
        let (position, size) = match left.interpolation {
            InterpolationMode::Hold => (left.position, left.size),
            InterpolationMode::Linear => {
                let pos = left.position.lerp(&right.position, u);
                let sz = left.size + (right.size - left.size) * u;
                (pos, sz)
            }
            InterpolationMode::EaseIn => {
                let t = u * u;
                let pos = left.position.lerp(&right.position, t);
                let sz = left.size + (right.size - left.size) * t;
                (pos, sz)
            }
            InterpolationMode::EaseOut => {
                let inv = 1.0 - u;
                let t = 1.0 - inv * inv;
                let pos = left.position.lerp(&right.position, t);
                let sz = left.size + (right.size - left.size) * t;
                (pos, sz)
            }
            InterpolationMode::EaseInOut => {
                let t = u * u * (3.0 - 2.0 * u);
                let pos = left.position.lerp(&right.position, t);
                let sz = left.size + (right.size - left.size) * t;
                (pos, sz)
            }
            InterpolationMode::CatmullRom => {
                let p0 = if left_index > 0 {
                    &self.keyframes[left_index - 1]
                } else {
                    left
                };
                let p3 = if right_index + 1 < self.keyframes.len() {
                    &self.keyframes[right_index + 1]
                } else {
                    right
                };
                let pos = Vec3 {
                    x: catmull_rom(
                        p0.position.x,
                        left.position.x,
                        right.position.x,
                        p3.position.x,
                        u,
                    ),
                    y: catmull_rom(
                        p0.position.y,
                        left.position.y,
                        right.position.y,
                        p3.position.y,
                        u,
                    ),
                    z: catmull_rom(
                        p0.position.z,
                        left.position.z,
                        right.position.z,
                        p3.position.z,
                        u,
                    ),
                }
                .clamp_unit();
                let sz = catmull_rom(p0.size, left.size, right.size, p3.size, u)
                    .clamp(MIN_SIZE, MAX_SIZE);
                (pos, sz)
            }
        };
        Ok(SampledObjectState {
            time_ms,
            position,
            size,
        })
    }

    pub fn total_path_length(&self, step_ms: u64) -> Result<f64, TrajectoryError> {
        self.validate()?;
        if step_ms == 0 {
            return Err(TrajectoryError::InvalidStep { step_ms });
        }
        let mut total = 0.0;
        let mut previous = self.sample_at(0)?;
        let mut cursor = step_ms;
        while cursor < self.duration_ms {
            let current = self.sample_at(cursor)?;
            total += previous.position.distance_to(&current.position);
            previous = current;
            cursor = cursor.saturating_add(step_ms);
        }
        if previous.time_ms < self.duration_ms {
            let end_state = self.sample_at(self.duration_ms)?;
            total += previous.position.distance_to(&end_state.position);
        }
        Ok(total)
    }

    pub fn max_segment_speed(&self) -> Result<f64, TrajectoryError> {
        self.validate()?;
        let mut max_speed = 0.0_f64;
        for pair in self.keyframes.windows(2) {
            let dt_sec = (pair[1].time_ms - pair[0].time_ms) as f64 / 1000.0;
            let dist = pair[0].position.distance_to(&pair[1].position);
            let speed = dist / dt_sec;
            if speed > max_speed {
                max_speed = speed;
            }
        }
        Ok(max_speed)
    }

    pub fn encode_text(&self) -> Result<String, TrajectoryError> {
        self.validate()?;
        let mut out = String::new();
        out.push_str(FORMAT_HEADER);
        out.push('|');
        out.push_str(&self.object_id);
        out.push('|');
        out.push_str(self.coordinate_system.as_str());
        out.push('|');
        out.push_str(&self.duration_ms.to_string());
        out.push('\n');
        for frame in &self.keyframes {
            out.push_str(&format!(
                "{}|{:.6}|{:.6}|{:.6}|{:.6}|{}\n",
                frame.time_ms,
                frame.position.x,
                frame.position.y,
                frame.position.z,
                frame.size,
                frame.interpolation.as_str()
            ));
        }
        Ok(out)
    }

    pub fn decode_text(input: &str) -> Result<Self, TrajectoryError> {
        let mut lines = input.lines();
        let header = lines.next().ok_or(TrajectoryError::InvalidFormat {
            line: 1,
            detail: "缺少轨迹头信息",
        })?;
        let parts: Vec<&str> = header.split('|').collect();
        if parts.len() != 4 || parts[0] != FORMAT_HEADER {
            return Err(TrajectoryError::InvalidFormat {
                line: 1,
                detail: "轨迹头格式无效",
            });
        }
        let object_id = parts[1].to_string();
        let coordinate_system = CoordinateSystem::parse_label(parts[2])?;
        let duration_ms = parts[3]
            .parse::<u64>()
            .map_err(|_| TrajectoryError::InvalidFormat {
                line: 1,
                detail: "轨迹总时长解析失败",
            })?;
        let mut trajectory = Self::new(object_id, coordinate_system, duration_ms)?;
        for (idx, raw_line) in lines.enumerate() {
            let line_no = idx + 2;
            let trimmed = raw_line.trim();
            if trimmed.is_empty() {
                continue;
            }
            let fields: Vec<&str> = trimmed.split('|').collect();
            if fields.len() != 6 {
                return Err(TrajectoryError::InvalidFormat {
                    line: line_no,
                    detail: "关键帧字段数量不正确",
                });
            }
            let time_ms = fields[0]
                .parse::<u64>()
                .map_err(|_| TrajectoryError::InvalidFormat {
                    line: line_no,
                    detail: "关键帧时间戳解析失败",
                })?;
            let x = parse_f64(fields[1], line_no, "x 坐标解析失败")?;
            let y = parse_f64(fields[2], line_no, "y 坐标解析失败")?;
            let z = parse_f64(fields[3], line_no, "z 坐标解析失败")?;
            let size = parse_f64(fields[4], line_no, "对象尺寸解析失败")?;
            let interpolation = InterpolationMode::parse_label(fields[5], line_no)?;
            let position = Vec3::new(x, y, z)?;
            let keyframe = TrajectoryKeyframe::new(time_ms, position, size, interpolation)?;
            trajectory.add_keyframe(keyframe)?;
        }
        trajectory.validate()?;
        Ok(trajectory)
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum TrajectoryError {
    EmptyObjectId,
    ObjectIdTooLong { max_len: usize },
    InvalidObjectIdChar,
    InvalidDuration,
    NonFiniteValue { field: &'static str },
    CoordinateOutOfRange { field: &'static str, value: f64 },
    SizeOutOfRange { value: f64 },
    TimestampOutOfRange { time_ms: u64, duration_ms: u64 },
    DuplicateTimestamp { time_ms: u64 },
    UnsortedKeyframes { prev_ms: u64, next_ms: u64 },
    EmptyKeyframes,
    KeyframeLimitExceeded { max_count: usize },
    KeyframeNotFound { time_ms: u64 },
    InvalidStep { step_ms: u64 },
    InvalidFormat { line: usize, detail: &'static str },
}

impl fmt::Display for TrajectoryError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::EmptyObjectId => write!(f, "对象标识不能为空"),
            Self::ObjectIdTooLong { max_len } => {
                write!(f, "对象标识长度超过上限 {max_len}")
            }
            Self::InvalidObjectIdChar => write!(f, "对象标识包含非法字符"),
            Self::InvalidDuration => write!(f, "轨迹总时长必须大于 0 毫秒"),
            Self::NonFiniteValue { field } => write!(f, "字段 {field} 不是有限浮点数"),
            Self::CoordinateOutOfRange { field, value } => {
                write!(f, "坐标字段 {field} 超出 [-1.0, 1.0] 范围: {value}")
            }
            Self::SizeOutOfRange { value } => {
                write!(f, "对象尺寸超出 [0.0, 1.0] 范围: {value}")
            }
            Self::TimestampOutOfRange {
                time_ms,
                duration_ms,
            } => write!(
                f,
                "关键帧时间戳 {time_ms} 毫秒超出总时长 {duration_ms} 毫秒"
            ),
            Self::DuplicateTimestamp { time_ms } => {
                write!(f, "存在重复的关键帧时间戳: {time_ms} 毫秒")
            }
            Self::UnsortedKeyframes { prev_ms, next_ms } => {
                write!(
                    f,
                    "关键帧未按时间递增排列: {prev_ms} 毫秒之后出现 {next_ms} 毫秒"
                )
            }
            Self::EmptyKeyframes => write!(f, "轨迹至少需要包含一个关键帧"),
            Self::KeyframeLimitExceeded { max_count } => {
                write!(f, "关键帧数量超过上限 {max_count}")
            }
            Self::KeyframeNotFound { time_ms } => {
                write!(f, "未找到时间戳为 {time_ms} 毫秒的关键帧")
            }
            Self::InvalidStep { step_ms } => {
                write!(f, "采样步长必须大于 0 毫秒，当前为 {step_ms}")
            }
            Self::InvalidFormat { line, detail } => {
                write!(f, "第 {line} 行格式错误: {detail}")
            }
        }
    }
}

impl Error for TrajectoryError {}

fn validate_object_id(object_id: &str) -> Result<(), TrajectoryError> {
    if object_id.is_empty() {
        return Err(TrajectoryError::EmptyObjectId);
    }
    if object_id.len() > MAX_OBJECT_ID_LEN {
        return Err(TrajectoryError::ObjectIdTooLong {
            max_len: MAX_OBJECT_ID_LEN,
        });
    }
    if object_id
        .chars()
        .any(|ch| ch == '|' || ch == '\n' || ch == '\r' || ch.is_control())
    {
        return Err(TrajectoryError::InvalidObjectIdChar);
    }
    Ok(())
}

fn validate_coord(field: &'static str, value: f64) -> Result<(), TrajectoryError> {
    if !value.is_finite() {
        return Err(TrajectoryError::NonFiniteValue { field });
    }
    if !(MIN_COORD..=MAX_COORD).contains(&value) {
        return Err(TrajectoryError::CoordinateOutOfRange { field, value });
    }
    Ok(())
}

fn validate_size(value: f64) -> Result<(), TrajectoryError> {
    if !value.is_finite() {
        return Err(TrajectoryError::NonFiniteValue { field: "size" });
    }
    if !(MIN_SIZE..=MAX_SIZE).contains(&value) {
        return Err(TrajectoryError::SizeOutOfRange { value });
    }
    Ok(())
}

fn parse_f64(raw: &str, line: usize, detail: &'static str) -> Result<f64, TrajectoryError> {
    raw.parse::<f64>()
        .map_err(|_| TrajectoryError::InvalidFormat { line, detail })
}

fn catmull_rom(p0: f64, p1: f64, p2: f64, p3: f64, t: f64) -> f64 {
    let t2 = t * t;
    let t3 = t2 * t;
    0.5 * ((2.0 * p1)
        + (-p0 + p2) * t
        + (2.0 * p0 - 5.0 * p1 + 4.0 * p2 - p3) * t2
        + (-p0 + 3.0 * p1 - 3.0 * p2 + p3) * t3)
}
