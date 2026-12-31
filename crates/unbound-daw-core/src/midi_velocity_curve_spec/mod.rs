use std::collections::{BTreeMap, BTreeSet};
use std::error::Error;
use std::fmt;

#[cfg(test)]
mod tests;

pub const MIDI_VELOCITY_CURVE_SCHEMA_VERSION_V1: u32 = 1;
pub const MIDI_VELOCITY_MIN: u8 = 0;
pub const MIDI_VELOCITY_MAX: u8 = 127;
pub const MIN_CURVE_AMOUNT: f64 = 0.1;
pub const MAX_CURVE_AMOUNT: f64 = 10.0;
pub const MIN_SCALE_FACTOR: f64 = 0.0;
pub const MAX_SCALE_FACTOR: f64 = 4.0;
pub const MIN_COMPRESSION_RATIO: f64 = 1.0;
pub const MAX_COMPRESSION_RATIO: f64 = 64.0;
pub const MIN_GLOBAL_OFFSET: i16 = -127;
pub const MAX_GLOBAL_OFFSET: i16 = 127;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum VelocityCurveError {
    UnsupportedSchemaVersion {
        version: u32,
    },
    NonFiniteParameter {
        field: &'static str,
    },
    OutOfRange {
        field: &'static str,
        detail: String,
    },
    InvalidClampRange {
        field: &'static str,
        min_value: u8,
        max_value: u8,
    },
    EmptyNoteId,
    EmptyCurveName,
    InvalidJson {
        message: String,
    },
    MissingField {
        field: &'static str,
    },
    UnknownField {
        field: String,
    },
    DuplicateField {
        field: String,
    },
    UnknownVariant {
        field: &'static str,
        value: String,
    },
}

impl fmt::Display for VelocityCurveError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnsupportedSchemaVersion { version } => {
                write!(f, "不支持的力度曲线规范版本：{version}")
            }
            Self::NonFiniteParameter { field } => {
                write!(f, "参数「{field}」必须为有限数值")
            }
            Self::OutOfRange { field, detail } => {
                write!(f, "参数「{field}」超出有效范围：{detail}")
            }
            Self::InvalidClampRange {
                field,
                min_value,
                max_value,
            } => {
                write!(
                    f,
                    "「{field}」范围无效：最小值 {min_value} 大于最大值 {max_value}"
                )
            }
            Self::EmptyNoteId => write!(f, "音符标识不能为空"),
            Self::EmptyCurveName => write!(f, "力度曲线名称不能为空"),
            Self::InvalidJson { message } => write!(f, "JSON 解析失败：{message}"),
            Self::MissingField { field } => write!(f, "JSON 缺少必填字段「{field}」"),
            Self::UnknownField { field } => write!(f, "JSON 包含未知字段「{field}」"),
            Self::DuplicateField { field } => write!(f, "JSON 包含重复字段「{field}」"),
            Self::UnknownVariant { field, value } => {
                write!(f, "字段「{field}」包含未知枚举值：{value}")
            }
        }
    }
}

impl Error for VelocityCurveError {}

#[derive(Clone, Debug, PartialEq)]
pub enum VelocityCurveKind {
    Linear,
    Logarithmic {
        exponent: f64,
    },
    Exponential {
        exponent: f64,
    },
    SCurve {
        steepness: f64,
    },
    Fixed {
        velocity: u8,
    },
    Compress {
        threshold: f64,
        ratio: f64,
        makeup_offset: f64,
    },
}

impl VelocityCurveKind {
    pub fn kind_name(&self) -> &'static str {
        match self {
            Self::Linear => "linear",
            Self::Logarithmic { .. } => "logarithmic",
            Self::Exponential { .. } => "exponential",
            Self::SCurve { .. } => "s_curve",
            Self::Fixed { .. } => "fixed",
            Self::Compress { .. } => "compress",
        }
    }

    pub fn validate(&self) -> Result<(), VelocityCurveError> {
        match self {
            Self::Linear => Ok(()),
            Self::Logarithmic { exponent } => validate_f64_range(
                "curve.exponent",
                *exponent,
                MIN_CURVE_AMOUNT,
                MAX_CURVE_AMOUNT,
            ),
            Self::Exponential { exponent } => validate_f64_range(
                "curve.exponent",
                *exponent,
                MIN_CURVE_AMOUNT,
                MAX_CURVE_AMOUNT,
            ),
            Self::SCurve { steepness } => validate_f64_range(
                "curve.steepness",
                *steepness,
                MIN_CURVE_AMOUNT,
                MAX_CURVE_AMOUNT,
            ),
            Self::Fixed { velocity } => {
                if *velocity > MIDI_VELOCITY_MAX {
                    return Err(VelocityCurveError::OutOfRange {
                        field: "curve.velocity",
                        detail: format!(
                            "允许范围 {MIDI_VELOCITY_MIN}..={MIDI_VELOCITY_MAX}，实际为 {velocity}"
                        ),
                    });
                }
                Ok(())
            }
            Self::Compress {
                threshold,
                ratio,
                makeup_offset,
            } => {
                validate_f64_range("curve.threshold", *threshold, 0.0, 1.0)?;
                validate_f64_range(
                    "curve.ratio",
                    *ratio,
                    MIN_COMPRESSION_RATIO,
                    MAX_COMPRESSION_RATIO,
                )?;
                validate_f64_range("curve.makeup_offset", *makeup_offset, -1.0, 1.0)?;
                Ok(())
            }
        }
    }

    pub fn apply_normalized(&self, x: f64) -> f64 {
        let clamped = x.clamp(0.0, 1.0);
        match self {
            Self::Linear => clamped,
            Self::Logarithmic { exponent } => clamped.powf(1.0 / *exponent).clamp(0.0, 1.0),
            Self::Exponential { exponent } => clamped.powf(*exponent).clamp(0.0, 1.0),
            Self::SCurve { steepness } => {
                let k = *steepness * 2.0;
                let s = |v: f64| 1.0 / (1.0 + (-k * (v - 0.5)).exp());
                let low = s(0.0);
                let high = s(1.0);
                let span = high - low;
                if span.abs() <= f64::EPSILON {
                    clamped
                } else {
                    ((s(clamped) - low) / span).clamp(0.0, 1.0)
                }
            }
            Self::Fixed { velocity } => f64::from(*velocity) / f64::from(MIDI_VELOCITY_MAX),
            Self::Compress {
                threshold,
                ratio,
                makeup_offset,
            } => {
                let base = if clamped <= *threshold {
                    clamped
                } else {
                    *threshold + (clamped - *threshold) / *ratio
                };
                (base + *makeup_offset).clamp(0.0, 1.0)
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum GhostNoteMode {
    PassThrough,
    Floor { min_velocity: u8 },
    Mute,
    Cap { max_velocity: u8 },
}

impl GhostNoteMode {
    pub fn mode_name(&self) -> &'static str {
        match self {
            Self::PassThrough => "pass_through",
            Self::Floor { .. } => "floor",
            Self::Mute => "mute",
            Self::Cap { .. } => "cap",
        }
    }

    pub fn validate(&self) -> Result<(), VelocityCurveError> {
        match self {
            Self::PassThrough | Self::Mute => Ok(()),
            Self::Floor { min_velocity } => {
                if *min_velocity > MIDI_VELOCITY_MAX {
                    return Err(VelocityCurveError::OutOfRange {
                        field: "ghost_clamp.min_velocity",
                        detail: format!(
                            "允许范围 {MIDI_VELOCITY_MIN}..={MIDI_VELOCITY_MAX}，实际为 {min_velocity}"
                        ),
                    });
                }
                Ok(())
            }
            Self::Cap { max_velocity } => {
                if *max_velocity > MIDI_VELOCITY_MAX {
                    return Err(VelocityCurveError::OutOfRange {
                        field: "ghost_clamp.max_velocity",
                        detail: format!(
                            "允许范围 {MIDI_VELOCITY_MIN}..={MIDI_VELOCITY_MAX}，实际为 {max_velocity}"
                        ),
                    });
                }
                Ok(())
            }
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct GhostNoteClamp {
    pub threshold: u8,
    pub mode: GhostNoteMode,
}

impl GhostNoteClamp {
    pub fn disabled() -> Self {
        Self {
            threshold: 0,
            mode: GhostNoteMode::PassThrough,
        }
    }

    pub fn validate(&self) -> Result<(), VelocityCurveError> {
        if self.threshold > MIDI_VELOCITY_MAX {
            return Err(VelocityCurveError::OutOfRange {
                field: "ghost_clamp.threshold",
                detail: format!(
                    "允许范围 {MIDI_VELOCITY_MIN}..={MIDI_VELOCITY_MAX}，实际为 {}",
                    self.threshold
                ),
            });
        }
        self.mode.validate()
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct VelocityCurveSpec {
    pub schema_version: u32,
    pub name: String,
    pub curve: VelocityCurveKind,
    pub input_min: u8,
    pub input_max: u8,
    pub output_min: u8,
    pub output_max: u8,
    pub ghost_clamp: GhostNoteClamp,
    pub global_scale: f64,
    pub global_offset: i16,
    pub note_scales: BTreeMap<String, f64>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct VelocityRemapInput {
    pub note_id: String,
    pub velocity: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct VelocityRemapResult {
    pub note_id: String,
    pub input_velocity: u8,
    pub output_velocity: u8,
    pub ghost_clamped: bool,
    pub note_scale_applied: f64,
}

impl VelocityCurveSpec {
    pub fn default_linear() -> Self {
        Self {
            schema_version: MIDI_VELOCITY_CURVE_SCHEMA_VERSION_V1,
            name: "线性默认".to_owned(),
            curve: VelocityCurveKind::Linear,
            input_min: MIDI_VELOCITY_MIN,
            input_max: MIDI_VELOCITY_MAX,
            output_min: MIDI_VELOCITY_MIN,
            output_max: MIDI_VELOCITY_MAX,
            ghost_clamp: GhostNoteClamp::disabled(),
            global_scale: 1.0,
            global_offset: 0,
            note_scales: BTreeMap::new(),
        }
    }

    pub fn validate(&self) -> Result<(), VelocityCurveError> {
        if self.schema_version != MIDI_VELOCITY_CURVE_SCHEMA_VERSION_V1 {
            return Err(VelocityCurveError::UnsupportedSchemaVersion {
                version: self.schema_version,
            });
        }
        if self.name.trim().is_empty() {
            return Err(VelocityCurveError::EmptyCurveName);
        }
        self.curve.validate()?;
        if self.input_max > MIDI_VELOCITY_MAX {
            return Err(VelocityCurveError::OutOfRange {
                field: "input_max",
                detail: format!(
                    "允许范围 {MIDI_VELOCITY_MIN}..={MIDI_VELOCITY_MAX}，实际为 {}",
                    self.input_max
                ),
            });
        }
        if self.input_min > self.input_max {
            return Err(VelocityCurveError::InvalidClampRange {
                field: "input_range",
                min_value: self.input_min,
                max_value: self.input_max,
            });
        }
        if self.output_max > MIDI_VELOCITY_MAX {
            return Err(VelocityCurveError::OutOfRange {
                field: "output_max",
                detail: format!(
                    "允许范围 {MIDI_VELOCITY_MIN}..={MIDI_VELOCITY_MAX}，实际为 {}",
                    self.output_max
                ),
            });
        }
        if self.output_min > self.output_max {
            return Err(VelocityCurveError::InvalidClampRange {
                field: "output_range",
                min_value: self.output_min,
                max_value: self.output_max,
            });
        }
        self.ghost_clamp.validate()?;
        validate_f64_range(
            "global_scale",
            self.global_scale,
            MIN_SCALE_FACTOR,
            MAX_SCALE_FACTOR,
        )?;
        if self.global_offset < MIN_GLOBAL_OFFSET || self.global_offset > MAX_GLOBAL_OFFSET {
            return Err(VelocityCurveError::OutOfRange {
                field: "global_offset",
                detail: format!(
                    "允许范围 {MIN_GLOBAL_OFFSET}..={MAX_GLOBAL_OFFSET}，实际为 {}",
                    self.global_offset
                ),
            });
        }
        for (note_id, scale) in &self.note_scales {
            if note_id.trim().is_empty() {
                return Err(VelocityCurveError::EmptyNoteId);
            }
            validate_f64_range("note_scales", *scale, MIN_SCALE_FACTOR, MAX_SCALE_FACTOR)?;
        }
        Ok(())
    }

    pub fn remap_velocity(
        &self,
        velocity: u8,
        note_id: Option<&str>,
    ) -> Result<VelocityRemapResult, VelocityCurveError> {
        self.validate()?;
        if velocity > MIDI_VELOCITY_MAX {
            return Err(VelocityCurveError::OutOfRange {
                field: "velocity",
                detail: format!(
                    "允许范围 {MIDI_VELOCITY_MIN}..={MIDI_VELOCITY_MAX}，实际为 {velocity}"
                ),
            });
        }
        let resolved_id = note_id.unwrap_or("").to_owned();
        let note_scale = match note_id {
            Some(id) => self.note_scales.get(id).copied().unwrap_or(1.0),
            None => 1.0,
        };
        if velocity == 0 {
            return Ok(VelocityRemapResult {
                note_id: resolved_id,
                input_velocity: 0,
                output_velocity: 0,
                ghost_clamped: false,
                note_scale_applied: note_scale,
            });
        }

        let mut mapped = match self.curve {
            VelocityCurveKind::Fixed { velocity: fixed } => f64::from(fixed),
            _ => {
                let norm_in = if self.input_min == self.input_max {
                    if velocity >= self.input_max { 1.0 } else { 0.0 }
                } else {
                    (f64::from(velocity) - f64::from(self.input_min))
                        / (f64::from(self.input_max) - f64::from(self.input_min))
                }
                .clamp(0.0, 1.0);
                let shaped = self.curve.apply_normalized(norm_in);
                f64::from(self.output_min)
                    + shaped * (f64::from(self.output_max) - f64::from(self.output_min))
            }
        };

        mapped = mapped * self.global_scale * note_scale + f64::from(self.global_offset);
        let mut out = mapped
            .round()
            .clamp(f64::from(MIDI_VELOCITY_MIN), f64::from(MIDI_VELOCITY_MAX))
            as u8;

        let mut ghost_clamped = false;
        if velocity <= self.ghost_clamp.threshold {
            match self.ghost_clamp.mode {
                GhostNoteMode::PassThrough => {}
                GhostNoteMode::Floor { min_velocity } => {
                    if out < min_velocity {
                        out = min_velocity;
                        ghost_clamped = true;
                    }
                }
                GhostNoteMode::Mute => {
                    out = 0;
                    ghost_clamped = true;
                }
                GhostNoteMode::Cap { max_velocity } => {
                    if out > max_velocity {
                        out = max_velocity;
                        ghost_clamped = true;
                    }
                }
            }
        }

        Ok(VelocityRemapResult {
            note_id: resolved_id,
            input_velocity: velocity,
            output_velocity: out,
            ghost_clamped,
            note_scale_applied: note_scale,
        })
    }

    pub fn remap_batch(
        &self,
        notes: &[VelocityRemapInput],
    ) -> Result<Vec<VelocityRemapResult>, VelocityCurveError> {
        self.validate()?;
        let mut results = Vec::with_capacity(notes.len());
        for note in notes {
            results.push(self.remap_velocity(note.velocity, Some(&note.note_id))?);
        }
        Ok(results)
    }

    pub fn build_lookup_table(
        &self,
        note_id: Option<&str>,
    ) -> Result<[u8; 128], VelocityCurveError> {
        self.validate()?;
        let mut table = [0_u8; 128];
        for (idx, slot) in table.iter_mut().enumerate() {
            let res = self.remap_velocity(idx as u8, note_id)?;
            *slot = res.output_velocity;
        }
        Ok(table)
    }

    pub fn to_json_canonical(&self) -> Result<String, VelocityCurveError> {
        self.validate()?;
        let mut out = String::new();
        out.push('{');
        push_json_key(&mut out, "schema_version");
        out.push_str(&self.schema_version.to_string());
        out.push(',');
        push_json_key(&mut out, "name");
        push_json_string(&mut out, &self.name);
        out.push(',');
        push_json_key(&mut out, "curve");
        push_curve_json(&mut out, &self.curve);
        out.push(',');
        push_json_key(&mut out, "input_min");
        out.push_str(&self.input_min.to_string());
        out.push(',');
        push_json_key(&mut out, "input_max");
        out.push_str(&self.input_max.to_string());
        out.push(',');
        push_json_key(&mut out, "output_min");
        out.push_str(&self.output_min.to_string());
        out.push(',');
        push_json_key(&mut out, "output_max");
        out.push_str(&self.output_max.to_string());
        out.push(',');
        push_json_key(&mut out, "ghost_clamp");
        push_ghost_clamp_json(&mut out, &self.ghost_clamp);
        out.push(',');
        push_json_key(&mut out, "global_scale");
        out.push_str(&format_canonical_f64(self.global_scale));
        out.push(',');
        push_json_key(&mut out, "global_offset");
        out.push_str(&self.global_offset.to_string());
        out.push(',');
        push_json_key(&mut out, "note_scales");
        out.push('{');
        for (idx, (note_id, scale)) in self.note_scales.iter().enumerate() {
            if idx > 0 {
                out.push(',');
            }
            push_json_key(&mut out, note_id);
            out.push_str(&format_canonical_f64(*scale));
        }
        out.push('}');
        out.push('}');
        Ok(out)
    }

    pub fn from_json(input: &str) -> Result<Self, VelocityCurveError> {
        let mut parser = JsonParser::new(input);
        let value = parser.parse_value()?;
        parser.skip_whitespace();
        if !parser.is_eof() {
            return Err(VelocityCurveError::InvalidJson {
                message: "根对象之后存在多余字符".to_owned(),
            });
        }
        let obj = value.as_object()?;
        check_allowed_fields(
            obj,
            &[
                "schema_version",
                "name",
                "curve",
                "input_min",
                "input_max",
                "output_min",
                "output_max",
                "ghost_clamp",
                "global_scale",
                "global_offset",
                "note_scales",
            ],
        )?;

        let schema_version = require_u32(obj, "schema_version")?;
        if schema_version != MIDI_VELOCITY_CURVE_SCHEMA_VERSION_V1 {
            return Err(VelocityCurveError::UnsupportedSchemaVersion {
                version: schema_version,
            });
        }
        let name = require_string(obj, "name")?;
        let curve = parse_curve(require_object(obj, "curve")?)?;
        let input_min = require_u8(obj, "input_min")?;
        let input_max = require_u8(obj, "input_max")?;
        let output_min = require_u8(obj, "output_min")?;
        let output_max = require_u8(obj, "output_max")?;
        let ghost_clamp = parse_ghost_clamp(require_object(obj, "ghost_clamp")?)?;
        let global_scale = require_f64(obj, "global_scale")?;
        let global_offset = require_i16(obj, "global_offset")?;
        let note_scales_obj = require_object(obj, "note_scales")?;
        let mut note_scales = BTreeMap::new();
        for (k, v) in note_scales_obj {
            note_scales.insert(k.clone(), v.as_f64("note_scales")?);
        }

        let spec = Self {
            schema_version,
            name,
            curve,
            input_min,
            input_max,
            output_min,
            output_max,
            ghost_clamp,
            global_scale,
            global_offset,
            note_scales,
        };
        spec.validate()?;
        Ok(spec)
    }
}

fn validate_f64_range(
    field: &'static str,
    value: f64,
    min_value: f64,
    max_value: f64,
) -> Result<(), VelocityCurveError> {
    if !value.is_finite() {
        return Err(VelocityCurveError::NonFiniteParameter { field });
    }
    if value < min_value || value > max_value {
        return Err(VelocityCurveError::OutOfRange {
            field,
            detail: format!("允许范围 {min_value}..={max_value}，实际为 {value}"),
        });
    }
    Ok(())
}

fn format_canonical_f64(value: f64) -> String {
    let normalized = if value == 0.0 { 0.0 } else { value };
    let text = format!("{normalized}");
    if text == "-0" { "0".to_owned() } else { text }
}

fn push_json_key(out: &mut String, key: &str) {
    push_json_string(out, key);
    out.push(':');
}

fn push_json_string(out: &mut String, text: &str) {
    out.push('"');
    for ch in text.chars() {
        match ch {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            '\u{08}' => out.push_str("\\b"),
            '\u{0C}' => out.push_str("\\f"),
            c if (c as u32) < 0x20 => {
                out.push_str(&format!("\\u{:04x}", c as u32));
            }
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_curve_json(out: &mut String, curve: &VelocityCurveKind) {
    out.push('{');
    push_json_key(out, "kind");
    push_json_string(out, curve.kind_name());
    match curve {
        VelocityCurveKind::Linear => {}
        VelocityCurveKind::Logarithmic { exponent }
        | VelocityCurveKind::Exponential { exponent } => {
            out.push(',');
            push_json_key(out, "exponent");
            out.push_str(&format_canonical_f64(*exponent));
        }
        VelocityCurveKind::SCurve { steepness } => {
            out.push(',');
            push_json_key(out, "steepness");
            out.push_str(&format_canonical_f64(*steepness));
        }
        VelocityCurveKind::Fixed { velocity } => {
            out.push(',');
            push_json_key(out, "velocity");
            out.push_str(&velocity.to_string());
        }
        VelocityCurveKind::Compress {
            threshold,
            ratio,
            makeup_offset,
        } => {
            out.push(',');
            push_json_key(out, "threshold");
            out.push_str(&format_canonical_f64(*threshold));
            out.push(',');
            push_json_key(out, "ratio");
            out.push_str(&format_canonical_f64(*ratio));
            out.push(',');
            push_json_key(out, "makeup_offset");
            out.push_str(&format_canonical_f64(*makeup_offset));
        }
    }
    out.push('}');
}

fn push_ghost_clamp_json(out: &mut String, clamp: &GhostNoteClamp) {
    out.push('{');
    push_json_key(out, "threshold");
    out.push_str(&clamp.threshold.to_string());
    out.push(',');
    push_json_key(out, "mode");
    push_json_string(out, clamp.mode.mode_name());
    match clamp.mode {
        GhostNoteMode::PassThrough | GhostNoteMode::Mute => {}
        GhostNoteMode::Floor { min_velocity } => {
            out.push(',');
            push_json_key(out, "min_velocity");
            out.push_str(&min_velocity.to_string());
        }
        GhostNoteMode::Cap { max_velocity } => {
            out.push(',');
            push_json_key(out, "max_velocity");
            out.push_str(&max_velocity.to_string());
        }
    }
    out.push('}');
}

#[derive(Clone, Debug)]
enum JsonValue {
    String(String),
    Number(f64),
    Object(BTreeMap<String, JsonValue>),
    Array,
    Bool,
    Null,
}

impl JsonValue {
    fn as_object(&self) -> Result<&BTreeMap<String, JsonValue>, VelocityCurveError> {
        match self {
            Self::Object(map) => Ok(map),
            _ => Err(VelocityCurveError::InvalidJson {
                message: "期望为 JSON 对象".to_owned(),
            }),
        }
    }

    fn as_string(&self, field: &'static str) -> Result<String, VelocityCurveError> {
        match self {
            Self::String(s) => Ok(s.clone()),
            _ => Err(VelocityCurveError::InvalidJson {
                message: format!("字段「{field}」期望为字符串"),
            }),
        }
    }

    fn as_f64(&self, field: &'static str) -> Result<f64, VelocityCurveError> {
        match self {
            Self::Number(n) if n.is_finite() => Ok(*n),
            Self::Number(_) => Err(VelocityCurveError::NonFiniteParameter { field }),
            _ => Err(VelocityCurveError::InvalidJson {
                message: format!("字段「{field}」期望为数值"),
            }),
        }
    }
}

struct JsonParser<'a> {
    bytes: &'a [u8],
    pos: usize,
}

impl<'a> JsonParser<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            bytes: input.as_bytes(),
            pos: 0,
        }
    }

    fn is_eof(&self) -> bool {
        self.pos >= self.bytes.len()
    }

    fn peek(&self) -> Option<u8> {
        self.bytes.get(self.pos).copied()
    }

    fn bump(&mut self) -> Option<u8> {
        let ch = self.peek()?;
        self.pos += 1;
        Some(ch)
    }

    fn skip_whitespace(&mut self) {
        while let Some(b) = self.peek() {
            if matches!(b, b' ' | b'\t' | b'\r' | b'\n') {
                self.pos += 1;
            } else {
                break;
            }
        }
    }

    fn parse_value(&mut self) -> Result<JsonValue, VelocityCurveError> {
        self.skip_whitespace();
        let ch = self.peek().ok_or_else(|| VelocityCurveError::InvalidJson {
            message: "意外的输入结束".to_owned(),
        })?;
        match ch {
            b'"' => self.parse_string().map(JsonValue::String),
            b'{' => self.parse_object().map(JsonValue::Object),
            b'[' => {
                self.skip_array()?;
                Ok(JsonValue::Array)
            }
            b't' => {
                self.expect_literal(b"true")?;
                Ok(JsonValue::Bool)
            }
            b'f' => {
                self.expect_literal(b"false")?;
                Ok(JsonValue::Bool)
            }
            b'n' => {
                self.expect_literal(b"null")?;
                Ok(JsonValue::Null)
            }
            b'-' | b'0'..=b'9' => self.parse_number().map(JsonValue::Number),
            other => Err(VelocityCurveError::InvalidJson {
                message: format!("意外的字符：{}", other as char),
            }),
        }
    }

    fn expect_literal(&mut self, literal: &[u8]) -> Result<(), VelocityCurveError> {
        for expected in literal {
            match self.bump() {
                Some(actual) if actual == *expected => {}
                _ => {
                    return Err(VelocityCurveError::InvalidJson {
                        message: "无效的字面量".to_owned(),
                    });
                }
            }
        }
        Ok(())
    }

    fn parse_string(&mut self) -> Result<String, VelocityCurveError> {
        if self.bump() != Some(b'"') {
            return Err(VelocityCurveError::InvalidJson {
                message: "期望以双引号开头的字符串".to_owned(),
            });
        }
        let mut out = String::new();
        while let Some(b) = self.bump() {
            match b {
                b'"' => return Ok(out),
                b'\\' => {
                    let esc = self.bump().ok_or_else(|| VelocityCurveError::InvalidJson {
                        message: "转义序列不完整".to_owned(),
                    })?;
                    match esc {
                        b'"' => out.push('"'),
                        b'\\' => out.push('\\'),
                        b'/' => out.push('/'),
                        b'b' => out.push('\u{08}'),
                        b'f' => out.push('\u{0C}'),
                        b'n' => out.push('\n'),
                        b'r' => out.push('\r'),
                        b't' => out.push('\t'),
                        b'u' => {
                            let code = self.parse_hex_u16()?;
                            if (0xD800..=0xDBFF).contains(&code) {
                                if self.bump() != Some(b'\\') || self.bump() != Some(b'u') {
                                    return Err(VelocityCurveError::InvalidJson {
                                        message: "Unicode 代理对不完整".to_owned(),
                                    });
                                }
                                let low = self.parse_hex_u16()?;
                                if !(0xDC00..=0xDFFF).contains(&low) {
                                    return Err(VelocityCurveError::InvalidJson {
                                        message: "Unicode 低位代理无效".to_owned(),
                                    });
                                }
                                let scalar = 0x10000
                                    + ((u32::from(code) - 0xD800) << 10)
                                    + (u32::from(low) - 0xDC00);
                                let ch = char::from_u32(scalar).ok_or_else(|| {
                                    VelocityCurveError::InvalidJson {
                                        message: "无效的 Unicode 码点".to_owned(),
                                    }
                                })?;
                                out.push(ch);
                            } else {
                                let ch = char::from_u32(u32::from(code)).ok_or_else(|| {
                                    VelocityCurveError::InvalidJson {
                                        message: "无效的 Unicode 码点".to_owned(),
                                    }
                                })?;
                                out.push(ch);
                            }
                        }
                        _ => {
                            return Err(VelocityCurveError::InvalidJson {
                                message: "不支持的字符串转义符".to_owned(),
                            });
                        }
                    }
                }
                c if c < 0x20 => {
                    return Err(VelocityCurveError::InvalidJson {
                        message: "字符串中包含未转义控制字符".to_owned(),
                    });
                }
                c if c < 0x80 => out.push(c as char),
                c => {
                    let start = self.pos - 1;
                    let width = if c & 0xE0 == 0xC0 {
                        2
                    } else if c & 0xF0 == 0xE0 {
                        3
                    } else if c & 0xF8 == 0xF0 {
                        4
                    } else {
                        return Err(VelocityCurveError::InvalidJson {
                            message: "无效的 UTF-8 字节序列".to_owned(),
                        });
                    };
                    let end = start + width;
                    if end > self.bytes.len() {
                        return Err(VelocityCurveError::InvalidJson {
                            message: "UTF-8 字符被截断".to_owned(),
                        });
                    }
                    let slice = std::str::from_utf8(&self.bytes[start..end]).map_err(|_| {
                        VelocityCurveError::InvalidJson {
                            message: "无效的 UTF-8 字符".to_owned(),
                        }
                    })?;
                    out.push_str(slice);
                    self.pos = end;
                }
            }
        }
        Err(VelocityCurveError::InvalidJson {
            message: "字符串缺少闭合双引号".to_owned(),
        })
    }

    fn parse_hex_u16(&mut self) -> Result<u16, VelocityCurveError> {
        let mut val: u16 = 0;
        for _ in 0..4 {
            let b = self.bump().ok_or_else(|| VelocityCurveError::InvalidJson {
                message: "Unicode 转义长度不足".to_owned(),
            })?;
            let digit = match b {
                b'0'..=b'9' => u16::from(b - b'0'),
                b'a'..=b'f' => u16::from(b - b'a' + 10),
                b'A'..=b'F' => u16::from(b - b'A' + 10),
                _ => {
                    return Err(VelocityCurveError::InvalidJson {
                        message: "Unicode 转义包含非十六进制字符".to_owned(),
                    });
                }
            };
            val = (val << 4) | digit;
        }
        Ok(val)
    }

    fn parse_number(&mut self) -> Result<f64, VelocityCurveError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let digits_start = self.pos;
        while let Some(b) = self.peek() {
            if b.is_ascii_digit() {
                self.pos += 1;
            } else {
                break;
            }
        }
        if self.pos == digits_start {
            return Err(VelocityCurveError::InvalidJson {
                message: "数值缺少整数部分".to_owned(),
            });
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            let frac_start = self.pos;
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if self.pos == frac_start {
                return Err(VelocityCurveError::InvalidJson {
                    message: "数值小数点后缺少数字".to_owned(),
                });
            }
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            let exp_start = self.pos;
            while let Some(b) = self.peek() {
                if b.is_ascii_digit() {
                    self.pos += 1;
                } else {
                    break;
                }
            }
            if self.pos == exp_start {
                return Err(VelocityCurveError::InvalidJson {
                    message: "数值指数部分缺少数字".to_owned(),
                });
            }
        }
        let text = std::str::from_utf8(&self.bytes[start..self.pos]).map_err(|_| {
            VelocityCurveError::InvalidJson {
                message: "数值编码无效".to_owned(),
            }
        })?;
        let num = text
            .parse::<f64>()
            .map_err(|_| VelocityCurveError::InvalidJson {
                message: format!("无法解析数值：{text}"),
            })?;
        if !num.is_finite() {
            return Err(VelocityCurveError::InvalidJson {
                message: format!("数值超出有限范围：{text}"),
            });
        }
        Ok(num)
    }

    fn parse_object(&mut self) -> Result<BTreeMap<String, JsonValue>, VelocityCurveError> {
        if self.bump() != Some(b'{') {
            return Err(VelocityCurveError::InvalidJson {
                message: "期望以左花括号开头的对象".to_owned(),
            });
        }
        let mut map = BTreeMap::new();
        self.skip_whitespace();
        if self.peek() == Some(b'}') {
            self.pos += 1;
            return Ok(map);
        }
        loop {
            self.skip_whitespace();
            let key = self.parse_string()?;
            if map.contains_key(&key) {
                return Err(VelocityCurveError::DuplicateField { field: key });
            }
            self.skip_whitespace();
            if self.bump() != Some(b':') {
                return Err(VelocityCurveError::InvalidJson {
                    message: "对象键后缺少冒号".to_owned(),
                });
            }
            let val = self.parse_value()?;
            map.insert(key, val);
            self.skip_whitespace();
            match self.bump() {
                Some(b',') => continue,
                Some(b'}') => return Ok(map),
                _ => {
                    return Err(VelocityCurveError::InvalidJson {
                        message: "对象成员后期望逗号或右花括号".to_owned(),
                    });
                }
            }
        }
    }

    fn skip_array(&mut self) -> Result<(), VelocityCurveError> {
        if self.bump() != Some(b'[') {
            return Err(VelocityCurveError::InvalidJson {
                message: "期望以左方括号开头的数组".to_owned(),
            });
        }
        self.skip_whitespace();
        if self.peek() == Some(b']') {
            self.pos += 1;
            return Ok(());
        }
        loop {
            let _ = self.parse_value()?;
            self.skip_whitespace();
            match self.bump() {
                Some(b',') => continue,
                Some(b']') => return Ok(()),
                _ => {
                    return Err(VelocityCurveError::InvalidJson {
                        message: "数组元素后期望逗号或右方括号".to_owned(),
                    });
                }
            }
        }
    }
}

fn check_allowed_fields(
    obj: &BTreeMap<String, JsonValue>,
    allowed: &[&'static str],
) -> Result<(), VelocityCurveError> {
    let set: BTreeSet<&str> = allowed.iter().copied().collect();
    for key in obj.keys() {
        if !set.contains(key.as_str()) {
            return Err(VelocityCurveError::UnknownField { field: key.clone() });
        }
    }
    Ok(())
}

fn require_object<'a>(
    obj: &'a BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<&'a BTreeMap<String, JsonValue>, VelocityCurveError> {
    obj.get(field)
        .ok_or(VelocityCurveError::MissingField { field })?
        .as_object()
}

fn require_string(
    obj: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<String, VelocityCurveError> {
    obj.get(field)
        .ok_or(VelocityCurveError::MissingField { field })?
        .as_string(field)
}

fn require_f64(
    obj: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<f64, VelocityCurveError> {
    obj.get(field)
        .ok_or(VelocityCurveError::MissingField { field })?
        .as_f64(field)
}

fn require_u8(
    obj: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<u8, VelocityCurveError> {
    let val = require_f64(obj, field)?;
    if val.fract() != 0.0 || val < 0.0 || val > f64::from(u8::MAX) {
        return Err(VelocityCurveError::OutOfRange {
            field,
            detail: format!("期望为 0..=255 的整数，实际为 {val}"),
        });
    }
    Ok(val as u8)
}

fn require_u32(
    obj: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<u32, VelocityCurveError> {
    let val = require_f64(obj, field)?;
    if val.fract() != 0.0 || val < 0.0 || val > f64::from(u32::MAX) {
        return Err(VelocityCurveError::OutOfRange {
            field,
            detail: format!("期望为非负 32 位整数，实际为 {val}"),
        });
    }
    Ok(val as u32)
}

fn require_i16(
    obj: &BTreeMap<String, JsonValue>,
    field: &'static str,
) -> Result<i16, VelocityCurveError> {
    let val = require_f64(obj, field)?;
    if val.fract() != 0.0 || val < f64::from(i16::MIN) || val > f64::from(i16::MAX) {
        return Err(VelocityCurveError::OutOfRange {
            field,
            detail: format!("期望为 16 位有符号整数，实际为 {val}"),
        });
    }
    Ok(val as i16)
}

fn parse_curve(obj: &BTreeMap<String, JsonValue>) -> Result<VelocityCurveKind, VelocityCurveError> {
    let kind = require_string(obj, "kind")?;
    match kind.as_str() {
        "linear" => {
            check_allowed_fields(obj, &["kind"])?;
            Ok(VelocityCurveKind::Linear)
        }
        "logarithmic" => {
            check_allowed_fields(obj, &["kind", "exponent"])?;
            Ok(VelocityCurveKind::Logarithmic {
                exponent: require_f64(obj, "exponent")?,
            })
        }
        "exponential" => {
            check_allowed_fields(obj, &["kind", "exponent"])?;
            Ok(VelocityCurveKind::Exponential {
                exponent: require_f64(obj, "exponent")?,
            })
        }
        "s_curve" => {
            check_allowed_fields(obj, &["kind", "steepness"])?;
            Ok(VelocityCurveKind::SCurve {
                steepness: require_f64(obj, "steepness")?,
            })
        }
        "fixed" => {
            check_allowed_fields(obj, &["kind", "velocity"])?;
            Ok(VelocityCurveKind::Fixed {
                velocity: require_u8(obj, "velocity")?,
            })
        }
        "compress" => {
            check_allowed_fields(obj, &["kind", "threshold", "ratio", "makeup_offset"])?;
            Ok(VelocityCurveKind::Compress {
                threshold: require_f64(obj, "threshold")?,
                ratio: require_f64(obj, "ratio")?,
                makeup_offset: require_f64(obj, "makeup_offset")?,
            })
        }
        other => Err(VelocityCurveError::UnknownVariant {
            field: "curve.kind",
            value: other.to_owned(),
        }),
    }
}

fn parse_ghost_clamp(
    obj: &BTreeMap<String, JsonValue>,
) -> Result<GhostNoteClamp, VelocityCurveError> {
    let threshold = require_u8(obj, "threshold")?;
    let mode_name = require_string(obj, "mode")?;
    let mode = match mode_name.as_str() {
        "pass_through" => {
            check_allowed_fields(obj, &["threshold", "mode"])?;
            GhostNoteMode::PassThrough
        }
        "mute" => {
            check_allowed_fields(obj, &["threshold", "mode"])?;
            GhostNoteMode::Mute
        }
        "floor" => {
            check_allowed_fields(obj, &["threshold", "mode", "min_velocity"])?;
            GhostNoteMode::Floor {
                min_velocity: require_u8(obj, "min_velocity")?,
            }
        }
        "cap" => {
            check_allowed_fields(obj, &["threshold", "mode", "max_velocity"])?;
            GhostNoteMode::Cap {
                max_velocity: require_u8(obj, "max_velocity")?,
            }
        }
        other => {
            return Err(VelocityCurveError::UnknownVariant {
                field: "ghost_clamp.mode",
                value: other.to_owned(),
            });
        }
    };
    Ok(GhostNoteClamp { threshold, mode })
}
