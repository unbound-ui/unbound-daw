use std::fmt;

#[cfg(test)]
mod tests;

const MAX_PITCH_BEND_SEMITONES: f64 = 96.0;
const DEFAULT_PITCH_BEND_SEMITONES: f64 = 48.0;
const MAX_MEMBER_CHANNELS: u8 = 15;
const MIDI_MIN_CHANNEL: u8 = 1;
const MIDI_MAX_CHANNEL: u8 = 16;
const MIDI_MAX_DATA_VALUE: u8 = 127;
const PITCH_BEND_14BIT_CENTER: f64 = 8192.0;
const PITCH_BEND_14BIT_MAX: u16 = 16383;
const EPSILON: f64 = 1e-9;

#[derive(Debug, Clone, PartialEq)]
pub enum MpeCurveSpecError {
    InvalidZoneMemberCount {
        count: u8,
    },
    InvalidPitchBendRange {
        semitones: f64,
    },
    NonFiniteValue {
        field: &'static str,
        value: f64,
    },
    ValueOutOfRange {
        field: &'static str,
        value: f64,
        min: f64,
        max: f64,
    },
    InvalidMidiNote {
        note: u8,
    },
    EmptyCurve,
    NonMonotonicTime {
        index: usize,
        previous_ms: f64,
        current_ms: f64,
    },
    InvalidReleaseTail {
        release_tail_ms: f64,
    },
    InvalidCurveTension {
        tension: f64,
    },
    InvalidChannel {
        channel: u8,
    },
    ChannelNotInZone {
        channel: u8,
    },
    NoteNotFound {
        note_id: u64,
    },
    DuplicateNoteId {
        note_id: u64,
    },
    TimeRegression {
        current_ms: f64,
        target_ms: f64,
    },
    NoChannelAvailable,
    InvalidSampleRange {
        start_ms: f64,
        end_ms: f64,
    },
    InvalidSampleStep {
        step_ms: f64,
    },
}

impl fmt::Display for MpeCurveSpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidZoneMemberCount { count } => {
                write!(f, "成员通道数量无效：{count}（必须在 1 到 15 之间）")
            }
            Self::InvalidPitchBendRange { semitones } => {
                write!(
                    f,
                    "弯音范围无效：{semitones}（必须为有限正数且不超过 96 半音）"
                )
            }
            Self::NonFiniteValue { field, value } => {
                write!(f, "字段“{field}”数值非有限值：{value}")
            }
            Self::ValueOutOfRange {
                field,
                value,
                min,
                max,
            } => {
                write!(f, "字段“{field}”数值 {value} 超出允许范围 [{min}, {max}]")
            }
            Self::InvalidMidiNote { note } => {
                write!(f, "MIDI 音符编号无效：{note}（必须在 0 到 127 之间）")
            }
            Self::EmptyCurve => write!(f, "表情曲线至少需要包含一个控制点"),
            Self::NonMonotonicTime {
                index,
                previous_ms,
                current_ms,
            } => {
                write!(
                    f,
                    "控制点 {index} 的时间 {current_ms} 毫秒未严格大于前一控制点时间 {previous_ms} 毫秒"
                )
            }
            Self::InvalidReleaseTail { release_tail_ms } => {
                write!(
                    f,
                    "释放尾音时长无效：{release_tail_ms} 毫秒（必须为有限非负数）"
                )
            }
            Self::InvalidCurveTension { tension } => {
                write!(f, "曲线张力参数无效：{tension}（必须在 -1.0 到 1.0 之间）")
            }
            Self::InvalidChannel { channel } => {
                write!(f, "MIDI 通道编号无效：{channel}（必须在 1 到 16 之间）")
            }
            Self::ChannelNotInZone { channel } => {
                write!(f, "通道 {channel} 不属于当前 MPE 分区的成员通道范围")
            }
            Self::NoteNotFound { note_id } => {
                write!(f, "未找到音符编号：{note_id}")
            }
            Self::DuplicateNoteId { note_id } => {
                write!(f, "音符编号 {note_id} 已存在且尚未完成释放")
            }
            Self::TimeRegression {
                current_ms,
                target_ms,
            } => {
                write!(
                    f,
                    "目标时间 {target_ms} 毫秒不得早于当前时钟 {current_ms} 毫秒"
                )
            }
            Self::NoChannelAvailable => {
                write!(f, "当前 MPE 分区没有可分配或可抢占的成员通道")
            }
            Self::InvalidSampleRange { start_ms, end_ms } => {
                write!(
                    f,
                    "采样时间区间无效：[{start_ms}, {end_ms}] 毫秒（起始时间不得大于结束时间）"
                )
            }
            Self::InvalidSampleStep { step_ms } => {
                write!(f, "采样步长无效：{step_ms} 毫秒（必须为有限正数）")
            }
        }
    }
}

impl std::error::Error for MpeCurveSpecError {}

fn validate_finite(field: &'static str, value: f64) -> Result<f64, MpeCurveSpecError> {
    if !value.is_finite() {
        return Err(MpeCurveSpecError::NonFiniteValue { field, value });
    }
    Ok(value)
}

fn validate_range(
    field: &'static str,
    value: f64,
    min: f64,
    max: f64,
) -> Result<f64, MpeCurveSpecError> {
    let checked = validate_finite(field, value)?;
    if checked < min || checked > max {
        return Err(MpeCurveSpecError::ValueOutOfRange {
            field,
            value: checked,
            min,
            max,
        });
    }
    Ok(checked)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MpeZoneKind {
    Lower,
    Upper,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MpeZoneSpec {
    kind: MpeZoneKind,
    member_count: u8,
    pitch_bend_range_semitones: f64,
}

impl MpeZoneSpec {
    pub fn new(
        kind: MpeZoneKind,
        member_count: u8,
        pitch_bend_range_semitones: f64,
    ) -> Result<Self, MpeCurveSpecError> {
        if member_count == 0 || member_count > MAX_MEMBER_CHANNELS {
            return Err(MpeCurveSpecError::InvalidZoneMemberCount {
                count: member_count,
            });
        }
        if !pitch_bend_range_semitones.is_finite()
            || pitch_bend_range_semitones <= 0.0
            || pitch_bend_range_semitones > MAX_PITCH_BEND_SEMITONES
        {
            return Err(MpeCurveSpecError::InvalidPitchBendRange {
                semitones: pitch_bend_range_semitones,
            });
        }
        Ok(Self {
            kind,
            member_count,
            pitch_bend_range_semitones,
        })
    }

    pub fn lower_default() -> Self {
        Self {
            kind: MpeZoneKind::Lower,
            member_count: MAX_MEMBER_CHANNELS,
            pitch_bend_range_semitones: DEFAULT_PITCH_BEND_SEMITONES,
        }
    }

    pub fn upper_default() -> Self {
        Self {
            kind: MpeZoneKind::Upper,
            member_count: MAX_MEMBER_CHANNELS,
            pitch_bend_range_semitones: DEFAULT_PITCH_BEND_SEMITONES,
        }
    }

    pub fn kind(&self) -> MpeZoneKind {
        self.kind
    }

    pub fn member_count(&self) -> u8 {
        self.member_count
    }

    pub fn pitch_bend_range_semitones(&self) -> f64 {
        self.pitch_bend_range_semitones
    }

    pub fn master_channel(&self) -> u8 {
        match self.kind {
            MpeZoneKind::Lower => MIDI_MIN_CHANNEL,
            MpeZoneKind::Upper => MIDI_MAX_CHANNEL,
        }
    }

    pub fn member_channels(&self) -> Vec<u8> {
        match self.kind {
            MpeZoneKind::Lower => (2..=(1 + self.member_count)).collect(),
            MpeZoneKind::Upper => ((MIDI_MAX_CHANNEL - self.member_count)..=15).collect(),
        }
    }

    pub fn is_member_channel(&self, channel: u8) -> bool {
        if !(MIDI_MIN_CHANNEL..=MIDI_MAX_CHANNEL).contains(&channel) {
            return false;
        }
        match self.kind {
            MpeZoneKind::Lower => channel >= 2 && channel <= 1 + self.member_count,
            MpeZoneKind::Upper => {
                channel >= MIDI_MAX_CHANNEL - self.member_count && channel <= MAX_MEMBER_CHANNELS
            }
        }
    }

    pub fn contains_channel(&self, channel: u8) -> bool {
        channel == self.master_channel() || self.is_member_channel(channel)
    }

    pub fn normalize_pitch_bend(&self, semitones: f64) -> Result<f64, MpeCurveSpecError> {
        let checked = validate_range(
            "滑音半音",
            semitones,
            -self.pitch_bend_range_semitones,
            self.pitch_bend_range_semitones,
        )?;
        Ok(checked / self.pitch_bend_range_semitones)
    }

    pub fn denormalize_pitch_bend(&self, normalized: f64) -> Result<f64, MpeCurveSpecError> {
        let checked = validate_range("归一化滑音", normalized, -1.0, 1.0)?;
        Ok(checked * self.pitch_bend_range_semitones)
    }

    pub fn encode_pitch_bend_14bit(&self, semitones: f64) -> Result<u16, MpeCurveSpecError> {
        let normalized = self.normalize_pitch_bend(semitones)?;
        let scaled = if normalized >= 0.0 {
            PITCH_BEND_14BIT_CENTER + normalized * f64::from(PITCH_BEND_14BIT_MAX - 8192)
        } else {
            PITCH_BEND_14BIT_CENTER + normalized * PITCH_BEND_14BIT_CENTER
        };
        Ok(scaled.round().clamp(0.0, f64::from(PITCH_BEND_14BIT_MAX)) as u16)
    }

    pub fn decode_pitch_bend_14bit(&self, raw: u16) -> Result<f64, MpeCurveSpecError> {
        if raw > PITCH_BEND_14BIT_MAX {
            return Err(MpeCurveSpecError::ValueOutOfRange {
                field: "弯音十四位值",
                value: f64::from(raw),
                min: 0.0,
                max: f64::from(PITCH_BEND_14BIT_MAX),
            });
        }
        let normalized = if raw >= 8192 {
            f64::from(raw - 8192) / f64::from(PITCH_BEND_14BIT_MAX - 8192)
        } else {
            (f64::from(raw) - PITCH_BEND_14BIT_CENTER) / PITCH_BEND_14BIT_CENTER
        };
        Ok(normalized * self.pitch_bend_range_semitones)
    }

    pub fn encode_cc7_normalized(value: f64) -> Result<u8, MpeCurveSpecError> {
        let checked = validate_range("控制器归一化值", value, 0.0, 1.0)?;
        Ok((checked * f64::from(MIDI_MAX_DATA_VALUE))
            .round()
            .clamp(0.0, f64::from(MIDI_MAX_DATA_VALUE)) as u8)
    }

    pub fn decode_cc7_normalized(raw: u8) -> Result<f64, MpeCurveSpecError> {
        if raw > MIDI_MAX_DATA_VALUE {
            return Err(MpeCurveSpecError::ValueOutOfRange {
                field: "控制器七位值",
                value: f64::from(raw),
                min: 0.0,
                max: f64::from(MIDI_MAX_DATA_VALUE),
            });
        }
        Ok(f64::from(raw) / f64::from(MIDI_MAX_DATA_VALUE))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum CurveInterpolation {
    Step,
    Linear,
    SmoothStep,
    Curved { tension: f64 },
}

impl CurveInterpolation {
    pub fn validate(&self) -> Result<(), MpeCurveSpecError> {
        if let Self::Curved { tension } = *self
            && (!tension.is_finite() || !(-1.0..=1.0).contains(&tension))
        {
            return Err(MpeCurveSpecError::InvalidCurveTension { tension });
        }
        Ok(())
    }

    pub fn shape(&self, alpha: f64) -> Result<f64, MpeCurveSpecError> {
        self.validate()?;
        let t = validate_range("插值系数", alpha, 0.0, 1.0)?;
        let shaped = match *self {
            Self::Step => {
                if t >= 1.0 - EPSILON {
                    1.0
                } else {
                    0.0
                }
            }
            Self::Linear => t,
            Self::SmoothStep => t * t * (3.0 - 2.0 * t),
            Self::Curved { tension } => {
                if tension.abs() <= EPSILON {
                    t
                } else {
                    let exponent = 2.0_f64.powf(tension * 2.0);
                    t.powf(exponent)
                }
            }
        };
        Ok(shaped.clamp(0.0, 1.0))
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MpeExpression3d {
    pub pitch_bend_semitones: f64,
    pub pressure: f64,
    pub brightness: f64,
}

impl MpeExpression3d {
    pub fn new(
        pitch_bend_semitones: f64,
        pressure: f64,
        brightness: f64,
    ) -> Result<Self, MpeCurveSpecError> {
        let pitch_bend_semitones = validate_range(
            "滑音半音",
            pitch_bend_semitones,
            -MAX_PITCH_BEND_SEMITONES,
            MAX_PITCH_BEND_SEMITONES,
        )?;
        let pressure = validate_range("压力", pressure, 0.0, 1.0)?;
        let brightness = validate_range("亮度", brightness, 0.0, 1.0)?;
        Ok(Self {
            pitch_bend_semitones,
            pressure,
            brightness,
        })
    }

    pub fn neutral(neutral_brightness: f64) -> Result<Self, MpeCurveSpecError> {
        Self::new(0.0, 0.0, neutral_brightness)
    }

    pub fn validate_against_zone(&self, zone: &MpeZoneSpec) -> Result<(), MpeCurveSpecError> {
        let _ = zone.normalize_pitch_bend(self.pitch_bend_semitones)?;
        let _ = validate_range("压力", self.pressure, 0.0, 1.0)?;
        let _ = validate_range("亮度", self.brightness, 0.0, 1.0)?;
        Ok(())
    }

    pub fn interpolate(
        start: Self,
        end: Self,
        alpha: f64,
        mode: CurveInterpolation,
    ) -> Result<Self, MpeCurveSpecError> {
        let w = mode.shape(alpha)?;
        let pitch = start.pitch_bend_semitones
            + (end.pitch_bend_semitones - start.pitch_bend_semitones) * w;
        let pressure = start.pressure + (end.pressure - start.pressure) * w;
        let brightness = start.brightness + (end.brightness - start.brightness) * w;
        Self::new(pitch, pressure, brightness)
    }

    pub fn distance_to(&self, other: &Self, pitch_bend_range_semitones: f64) -> f64 {
        let scale = if pitch_bend_range_semitones.is_finite() && pitch_bend_range_semitones > 0.0 {
            pitch_bend_range_semitones
        } else {
            DEFAULT_PITCH_BEND_SEMITONES
        };
        let dp = (self.pitch_bend_semitones - other.pitch_bend_semitones) / scale;
        let dr = self.pressure - other.pressure;
        let db = self.brightness - other.brightness;
        (dp * dp + dr * dr + db * db).sqrt()
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MpeCurvePoint {
    pub time_ms: f64,
    pub expression: MpeExpression3d,
    pub interpolation_to_next: CurveInterpolation,
}

impl MpeCurvePoint {
    pub fn new(
        time_ms: f64,
        expression: MpeExpression3d,
        interpolation_to_next: CurveInterpolation,
    ) -> Result<Self, MpeCurveSpecError> {
        let time_ms = validate_range("控制点时间", time_ms, 0.0, f64::MAX)?;
        interpolation_to_next.validate()?;
        Ok(Self {
            time_ms,
            expression,
            interpolation_to_next,
        })
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct MpePerNoteCurve {
    note_id: u64,
    midi_note: u8,
    max_pitch_bend_semitones: f64,
    points: Vec<MpeCurvePoint>,
}

impl MpePerNoteCurve {
    pub fn new(
        note_id: u64,
        midi_note: u8,
        points: Vec<MpeCurvePoint>,
        max_pitch_bend_semitones: f64,
    ) -> Result<Self, MpeCurveSpecError> {
        if midi_note > MIDI_MAX_DATA_VALUE {
            return Err(MpeCurveSpecError::InvalidMidiNote { note: midi_note });
        }
        if !max_pitch_bend_semitones.is_finite()
            || max_pitch_bend_semitones <= 0.0
            || max_pitch_bend_semitones > MAX_PITCH_BEND_SEMITONES
        {
            return Err(MpeCurveSpecError::InvalidPitchBendRange {
                semitones: max_pitch_bend_semitones,
            });
        }
        if points.is_empty() {
            return Err(MpeCurveSpecError::EmptyCurve);
        }
        let mut prev_time: Option<f64> = None;
        for (index, point) in points.iter().enumerate() {
            let t = validate_range("控制点时间", point.time_ms, 0.0, f64::MAX)?;
            point.interpolation_to_next.validate()?;
            let _ = validate_range(
                "滑音半音",
                point.expression.pitch_bend_semitones,
                -max_pitch_bend_semitones,
                max_pitch_bend_semitones,
            )?;
            let _ = validate_range("压力", point.expression.pressure, 0.0, 1.0)?;
            let _ = validate_range("亮度", point.expression.brightness, 0.0, 1.0)?;
            if let Some(prev) = prev_time
                && t <= prev
            {
                return Err(MpeCurveSpecError::NonMonotonicTime {
                    index,
                    previous_ms: prev,
                    current_ms: t,
                });
            }
            prev_time = Some(t);
        }
        Ok(Self {
            note_id,
            midi_note,
            max_pitch_bend_semitones,
            points,
        })
    }

    pub fn note_id(&self) -> u64 {
        self.note_id
    }

    pub fn midi_note(&self) -> u8 {
        self.midi_note
    }

    pub fn max_pitch_bend_semitones(&self) -> f64 {
        self.max_pitch_bend_semitones
    }

    pub fn points(&self) -> &[MpeCurvePoint] {
        &self.points
    }

    pub fn start_time_ms(&self) -> f64 {
        match self.points.first() {
            Some(first) => first.time_ms,
            None => 0.0,
        }
    }

    pub fn end_time_ms(&self) -> f64 {
        match self.points.last() {
            Some(last) => last.time_ms,
            None => 0.0,
        }
    }

    pub fn duration_ms(&self) -> f64 {
        self.end_time_ms() - self.start_time_ms()
    }

    pub fn peak_pressure(&self) -> f64 {
        let mut peak = 0.0_f64;
        for point in &self.points {
            if point.expression.pressure > peak {
                peak = point.expression.pressure;
            }
        }
        peak
    }

    pub fn max_abs_pitch_bend(&self) -> f64 {
        let mut peak = 0.0_f64;
        for point in &self.points {
            let value = point.expression.pitch_bend_semitones.abs();
            if value > peak {
                peak = value;
            }
        }
        peak
    }

    pub fn push_point(&mut self, point: MpeCurvePoint) -> Result<(), MpeCurveSpecError> {
        let t = validate_range("控制点时间", point.time_ms, 0.0, f64::MAX)?;
        point.interpolation_to_next.validate()?;
        let _ = validate_range(
            "滑音半音",
            point.expression.pitch_bend_semitones,
            -self.max_pitch_bend_semitones,
            self.max_pitch_bend_semitones,
        )?;
        let _ = validate_range("压力", point.expression.pressure, 0.0, 1.0)?;
        let _ = validate_range("亮度", point.expression.brightness, 0.0, 1.0)?;
        if let Some(last) = self.points.last()
            && t <= last.time_ms
        {
            return Err(MpeCurveSpecError::NonMonotonicTime {
                index: self.points.len(),
                previous_ms: last.time_ms,
                current_ms: t,
            });
        }
        self.points.push(point);
        Ok(())
    }

    pub fn sample_at(&self, time_ms: f64) -> Result<MpeExpression3d, MpeCurveSpecError> {
        let t = validate_range("采样时间", time_ms, 0.0, f64::MAX)?;
        let first = match self.points.first() {
            Some(p) => p,
            None => return Err(MpeCurveSpecError::EmptyCurve),
        };
        if t <= first.time_ms {
            return Ok(first.expression);
        }
        let last = match self.points.last() {
            Some(p) => p,
            None => return Err(MpeCurveSpecError::EmptyCurve),
        };
        if t >= last.time_ms {
            return Ok(last.expression);
        }
        for pair in self.points.windows(2) {
            let left = pair[0];
            let right = pair[1];
            if t >= left.time_ms && t <= right.time_ms {
                let span = right.time_ms - left.time_ms;
                let alpha = if span <= EPSILON {
                    1.0
                } else {
                    ((t - left.time_ms) / span).clamp(0.0, 1.0)
                };
                return MpeExpression3d::interpolate(
                    left.expression,
                    right.expression,
                    alpha,
                    left.interpolation_to_next,
                );
            }
        }
        Ok(last.expression)
    }

    pub fn sample_uniform(
        &self,
        start_ms: f64,
        end_ms: f64,
        step_ms: f64,
    ) -> Result<Vec<(f64, MpeExpression3d)>, MpeCurveSpecError> {
        let start = validate_range("采样起始时间", start_ms, 0.0, f64::MAX)?;
        let end = validate_range("采样结束时间", end_ms, 0.0, f64::MAX)?;
        if start > end {
            return Err(MpeCurveSpecError::InvalidSampleRange {
                start_ms: start,
                end_ms: end,
            });
        }
        let step = validate_finite("采样步长", step_ms)?;
        if step <= 0.0 {
            return Err(MpeCurveSpecError::InvalidSampleStep { step_ms: step });
        }
        let mut out = Vec::new();
        let mut cursor = start;
        while cursor < end - EPSILON {
            out.push((cursor, self.sample_at(cursor)?));
            cursor += step;
        }
        out.push((end, self.sample_at(end)?));
        Ok(out)
    }

    pub fn slice(
        &self,
        start_ms: f64,
        end_ms: f64,
    ) -> Result<Vec<MpeCurvePoint>, MpeCurveSpecError> {
        let start = validate_range("切片起始时间", start_ms, 0.0, f64::MAX)?;
        let end = validate_range("切片结束时间", end_ms, 0.0, f64::MAX)?;
        if start > end {
            return Err(MpeCurveSpecError::InvalidSampleRange {
                start_ms: start,
                end_ms: end,
            });
        }
        let start_expr = self.sample_at(start)?;
        let mut result = vec![MpeCurvePoint::new(
            start,
            start_expr,
            self.interpolation_mode_at(start),
        )?];
        for point in &self.points {
            if point.time_ms > start + EPSILON && point.time_ms < end - EPSILON {
                result.push(*point);
            }
        }
        if end > start + EPSILON {
            let end_expr = self.sample_at(end)?;
            result.push(MpeCurvePoint::new(
                end,
                end_expr,
                CurveInterpolation::Linear,
            )?);
        }
        Ok(result)
    }

    fn interpolation_mode_at(&self, time_ms: f64) -> CurveInterpolation {
        let mut mode = CurveInterpolation::Linear;
        for point in &self.points {
            if point.time_ms <= time_ms + EPSILON {
                mode = point.interpolation_to_next;
            } else {
                break;
            }
        }
        mode
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MpeReleaseDecayMode {
    HoldLast,
    LinearFade,
    SmoothFade,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MpeReleasePolicy {
    pub release_tail_ms: f64,
    pub decay_mode: MpeReleaseDecayMode,
    pub preserve_pitch_bend_on_release: bool,
    pub neutral_brightness: f64,
    pub allow_voice_stealing: bool,
}

impl MpeReleasePolicy {
    pub fn new(
        release_tail_ms: f64,
        decay_mode: MpeReleaseDecayMode,
        preserve_pitch_bend_on_release: bool,
        neutral_brightness: f64,
        allow_voice_stealing: bool,
    ) -> Result<Self, MpeCurveSpecError> {
        if !release_tail_ms.is_finite() || release_tail_ms < 0.0 {
            return Err(MpeCurveSpecError::InvalidReleaseTail { release_tail_ms });
        }
        let neutral_brightness = validate_range("中性亮度", neutral_brightness, 0.0, 1.0)?;
        Ok(Self {
            release_tail_ms,
            decay_mode,
            preserve_pitch_bend_on_release,
            neutral_brightness,
            allow_voice_stealing,
        })
    }

    pub fn immediate_reset() -> Self {
        Self {
            release_tail_ms: 0.0,
            decay_mode: MpeReleaseDecayMode::LinearFade,
            preserve_pitch_bend_on_release: true,
            neutral_brightness: 0.0,
            allow_voice_stealing: true,
        }
    }

    pub fn evaluate_release_expression(
        &self,
        release_start_expr: MpeExpression3d,
        elapsed_ms: f64,
    ) -> Result<MpeExpression3d, MpeCurveSpecError> {
        let elapsed = validate_range("释放经过时间", elapsed_ms, 0.0, f64::MAX)?;
        let neutral = MpeExpression3d::neutral(self.neutral_brightness)?;
        if self.release_tail_ms <= EPSILON || elapsed >= self.release_tail_ms - EPSILON {
            return Ok(neutral);
        }
        let progress = (elapsed / self.release_tail_ms).clamp(0.0, 1.0);
        let weight = match self.decay_mode {
            MpeReleaseDecayMode::HoldLast => 0.0,
            MpeReleaseDecayMode::LinearFade => progress,
            MpeReleaseDecayMode::SmoothFade => progress * progress * (3.0 - 2.0 * progress),
        };
        let pitch = if self.preserve_pitch_bend_on_release {
            release_start_expr.pitch_bend_semitones
        } else {
            release_start_expr.pitch_bend_semitones * (1.0 - weight)
        };
        let pressure = release_start_expr.pressure * (1.0 - weight);
        let brightness = release_start_expr.brightness
            + (neutral.brightness - release_start_expr.brightness) * weight;
        MpeExpression3d::new(pitch, pressure, brightness)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MpeVoiceState {
    Idle,
    Active,
    Releasing,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MpeChannelSlot {
    pub channel: u8,
    pub state: MpeVoiceState,
    pub note_id: Option<u64>,
    pub midi_note: Option<u8>,
    pub started_at_ms: f64,
    pub released_at_ms: Option<f64>,
    pub release_end_ms: Option<f64>,
    pub last_expression: MpeExpression3d,
    pub release_start_expression: Option<MpeExpression3d>,
    pub last_used_seq: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MpeAllocationResult {
    pub channel: u8,
    pub note_id: u64,
    pub stolen_note_id: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MpeReleaseEvent {
    pub channel: u8,
    pub note_id: u64,
    pub completed_at_ms: f64,
    pub reset_expression: MpeExpression3d,
}

#[derive(Debug, Clone, PartialEq)]
pub struct MpeChannelPool {
    zone: MpeZoneSpec,
    policy: MpeReleasePolicy,
    slots: Vec<MpeChannelSlot>,
    clock_ms: f64,
    seq_counter: u64,
}

impl MpeChannelPool {
    pub fn new(zone: MpeZoneSpec, policy: MpeReleasePolicy) -> Result<Self, MpeCurveSpecError> {
        let neutral = MpeExpression3d::neutral(policy.neutral_brightness)?;
        let slots = zone
            .member_channels()
            .into_iter()
            .map(|channel| MpeChannelSlot {
                channel,
                state: MpeVoiceState::Idle,
                note_id: None,
                midi_note: None,
                started_at_ms: 0.0,
                released_at_ms: None,
                release_end_ms: None,
                last_expression: neutral,
                release_start_expression: None,
                last_used_seq: 0,
            })
            .collect();
        Ok(Self {
            zone,
            policy,
            slots,
            clock_ms: 0.0,
            seq_counter: 0,
        })
    }

    pub fn zone(&self) -> &MpeZoneSpec {
        &self.zone
    }

    pub fn policy(&self) -> &MpeReleasePolicy {
        &self.policy
    }

    pub fn clock_ms(&self) -> f64 {
        self.clock_ms
    }

    pub fn slots(&self) -> &[MpeChannelSlot] {
        &self.slots
    }

    pub fn active_count(&self) -> usize {
        self.slots
            .iter()
            .filter(|slot| slot.state == MpeVoiceState::Active)
            .count()
    }

    pub fn releasing_count(&self) -> usize {
        self.slots
            .iter()
            .filter(|slot| slot.state == MpeVoiceState::Releasing)
            .count()
    }

    pub fn idle_count(&self) -> usize {
        self.slots
            .iter()
            .filter(|slot| slot.state == MpeVoiceState::Idle)
            .count()
    }

    pub fn find_channel_for_note(&self, note_id: u64) -> Option<u8> {
        self.slots
            .iter()
            .find(|slot| slot.note_id == Some(note_id) && slot.state != MpeVoiceState::Idle)
            .map(|slot| slot.channel)
    }

    pub fn allocate_note(
        &mut self,
        note_id: u64,
        midi_note: u8,
        initial_expression: MpeExpression3d,
    ) -> Result<MpeAllocationResult, MpeCurveSpecError> {
        if midi_note > MIDI_MAX_DATA_VALUE {
            return Err(MpeCurveSpecError::InvalidMidiNote { note: midi_note });
        }
        initial_expression.validate_against_zone(&self.zone)?;
        if self.find_channel_for_note(note_id).is_some() {
            return Err(MpeCurveSpecError::DuplicateNoteId { note_id });
        }

        let target_index = self.select_slot_index()?;
        self.seq_counter += 1;
        let seq = self.seq_counter;
        let clock = self.clock_ms;

        let slot = &mut self.slots[target_index];
        let stolen_note_id = if slot.state == MpeVoiceState::Idle {
            None
        } else {
            slot.note_id
        };
        let channel = slot.channel;
        slot.state = MpeVoiceState::Active;
        slot.note_id = Some(note_id);
        slot.midi_note = Some(midi_note);
        slot.started_at_ms = clock;
        slot.released_at_ms = None;
        slot.release_end_ms = None;
        slot.last_expression = initial_expression;
        slot.release_start_expression = None;
        slot.last_used_seq = seq;

        Ok(MpeAllocationResult {
            channel,
            note_id,
            stolen_note_id,
        })
    }

    pub fn update_expression(
        &mut self,
        note_id: u64,
        expression: MpeExpression3d,
    ) -> Result<u8, MpeCurveSpecError> {
        expression.validate_against_zone(&self.zone)?;
        let slot = self
            .slots
            .iter_mut()
            .find(|slot| slot.note_id == Some(note_id) && slot.state == MpeVoiceState::Active)
            .ok_or(MpeCurveSpecError::NoteNotFound { note_id })?;
        slot.last_expression = expression;
        Ok(slot.channel)
    }

    pub fn release_note(
        &mut self,
        note_id: u64,
    ) -> Result<Option<MpeReleaseEvent>, MpeCurveSpecError> {
        let neutral = MpeExpression3d::neutral(self.policy.neutral_brightness)?;
        let clock = self.clock_ms;
        let tail_ms = self.policy.release_tail_ms;

        let slot = self
            .slots
            .iter_mut()
            .find(|slot| slot.note_id == Some(note_id) && slot.state == MpeVoiceState::Active)
            .ok_or(MpeCurveSpecError::NoteNotFound { note_id })?;

        if tail_ms <= EPSILON {
            let channel = slot.channel;
            slot.state = MpeVoiceState::Idle;
            slot.note_id = None;
            slot.midi_note = None;
            slot.released_at_ms = None;
            slot.release_end_ms = None;
            slot.last_expression = neutral;
            slot.release_start_expression = None;
            return Ok(Some(MpeReleaseEvent {
                channel,
                note_id,
                completed_at_ms: clock,
                reset_expression: neutral,
            }));
        }

        slot.state = MpeVoiceState::Releasing;
        slot.released_at_ms = Some(clock);
        slot.release_end_ms = Some(clock + tail_ms);
        slot.release_start_expression = Some(slot.last_expression);
        Ok(None)
    }

    pub fn advance_to(
        &mut self,
        target_ms: f64,
    ) -> Result<Vec<MpeReleaseEvent>, MpeCurveSpecError> {
        let target = validate_range("目标时间", target_ms, 0.0, f64::MAX)?;
        if target + EPSILON < self.clock_ms {
            return Err(MpeCurveSpecError::TimeRegression {
                current_ms: self.clock_ms,
                target_ms: target,
            });
        }
        let neutral = MpeExpression3d::neutral(self.policy.neutral_brightness)?;
        let mut completed = Vec::new();
        for slot in &mut self.slots {
            if slot.state != MpeVoiceState::Releasing {
                continue;
            }
            let release_end = match slot.release_end_ms {
                Some(end) => end,
                None => continue,
            };
            if target >= release_end - EPSILON {
                let note_id = match slot.note_id {
                    Some(id) => id,
                    None => 0,
                };
                let channel = slot.channel;
                slot.state = MpeVoiceState::Idle;
                slot.note_id = None;
                slot.midi_note = None;
                slot.released_at_ms = None;
                slot.release_end_ms = None;
                slot.last_expression = neutral;
                slot.release_start_expression = None;
                completed.push(MpeReleaseEvent {
                    channel,
                    note_id,
                    completed_at_ms: release_end.min(target),
                    reset_expression: neutral,
                });
            } else if let (Some(released_at), Some(start_expr)) =
                (slot.released_at_ms, slot.release_start_expression)
            {
                let elapsed = (target - released_at).max(0.0);
                slot.last_expression = self
                    .policy
                    .evaluate_release_expression(start_expr, elapsed)?;
            }
        }
        self.clock_ms = target;
        Ok(completed)
    }

    pub fn release_all(&mut self) -> Result<Vec<MpeReleaseEvent>, MpeCurveSpecError> {
        let neutral = MpeExpression3d::neutral(self.policy.neutral_brightness)?;
        let clock = self.clock_ms;
        let mut events = Vec::new();
        for slot in &mut self.slots {
            if slot.state == MpeVoiceState::Idle {
                continue;
            }
            let note_id = match slot.note_id {
                Some(id) => id,
                None => 0,
            };
            let channel = slot.channel;
            slot.state = MpeVoiceState::Idle;
            slot.note_id = None;
            slot.midi_note = None;
            slot.released_at_ms = None;
            slot.release_end_ms = None;
            slot.last_expression = neutral;
            slot.release_start_expression = None;
            events.push(MpeReleaseEvent {
                channel,
                note_id,
                completed_at_ms: clock,
                reset_expression: neutral,
            });
        }
        Ok(events)
    }

    pub fn sample_slot_expression(
        &self,
        channel: u8,
        at_ms: f64,
    ) -> Result<MpeExpression3d, MpeCurveSpecError> {
        if !(MIDI_MIN_CHANNEL..=MIDI_MAX_CHANNEL).contains(&channel) {
            return Err(MpeCurveSpecError::InvalidChannel { channel });
        }
        if !self.zone.is_member_channel(channel) {
            return Err(MpeCurveSpecError::ChannelNotInZone { channel });
        }
        let t = validate_range("采样时间", at_ms, 0.0, f64::MAX)?;
        let slot = self
            .slots
            .iter()
            .find(|slot| slot.channel == channel)
            .ok_or(MpeCurveSpecError::ChannelNotInZone { channel })?;
        match slot.state {
            MpeVoiceState::Idle => MpeExpression3d::neutral(self.policy.neutral_brightness),
            MpeVoiceState::Active => Ok(slot.last_expression),
            MpeVoiceState::Releasing => {
                let (Some(released_at), Some(start_expr)) =
                    (slot.released_at_ms, slot.release_start_expression)
                else {
                    return MpeExpression3d::neutral(self.policy.neutral_brightness);
                };
                if t <= released_at {
                    return Ok(start_expr);
                }
                self.policy
                    .evaluate_release_expression(start_expr, t - released_at)
            }
        }
    }

    fn select_slot_index(&self) -> Result<usize, MpeCurveSpecError> {
        if let Some((index, _)) = self
            .slots
            .iter()
            .enumerate()
            .filter(|(_, slot)| slot.state == MpeVoiceState::Idle)
            .min_by_key(|(_, slot)| slot.last_used_seq)
        {
            return Ok(index);
        }

        if !self.policy.allow_voice_stealing {
            return Err(MpeCurveSpecError::NoChannelAvailable);
        }

        if let Some((index, _)) = self
            .slots
            .iter()
            .enumerate()
            .filter(|(_, slot)| slot.state == MpeVoiceState::Releasing)
            .min_by(|(_, a), (_, b)| {
                let ta = match a.released_at_ms {
                    Some(v) => v,
                    None => f64::MAX,
                };
                let tb = match b.released_at_ms {
                    Some(v) => v,
                    None => f64::MAX,
                };
                ta.total_cmp(&tb)
                    .then_with(|| a.last_used_seq.cmp(&b.last_used_seq))
            })
        {
            return Ok(index);
        }

        self.slots
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| {
                a.started_at_ms
                    .total_cmp(&b.started_at_ms)
                    .then_with(|| a.last_used_seq.cmp(&b.last_used_seq))
            })
            .map(|(index, _)| index)
            .ok_or(MpeCurveSpecError::NoChannelAvailable)
    }
}
