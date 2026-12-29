use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamSpec, ParamValue, PortDirection,
    PortKind, PortName, PortSpec,
};

use crate::registry::{
    DspNodeDescriptor, DspParamMeta, NodeCategory, PORT_AUDIO_OUT, PORT_MIDI_IN, ParamCurve,
    ParamUnit,
};
use crate::smoother::param_key_hash;

pub const NODE_KIND_SYNTH_GRANULAR: &str = "synth.granular";

pub const HASH_DENSITY_HZ: u64 = param_key_hash("density_hz");
pub const HASH_GRAIN_SIZE_MS: u64 = param_key_hash("grain_size_ms");
pub const HASH_POSITION: u64 = param_key_hash("position");
pub const HASH_SCAN_SPEED: u64 = param_key_hash("scan_speed");
pub const HASH_PITCH_SEMITONES: u64 = param_key_hash("pitch_semitones");
pub const HASH_SPRAY_POS: u64 = param_key_hash("spray_pos");
pub const HASH_SPRAY_PITCH_CENTS: u64 = param_key_hash("spray_pitch_cents");
pub const HASH_SPRAY_PAN: u64 = param_key_hash("spray_pan");
pub const HASH_REVERSE_PROB: u64 = param_key_hash("reverse_prob");
pub const HASH_FREEZE: u64 = param_key_hash("freeze");
pub const HASH_WINDOW_KIND: u64 = param_key_hash("window_kind");
pub const HASH_ATTACK_MS: u64 = param_key_hash("attack_ms");
pub const HASH_DECAY_MS: u64 = param_key_hash("decay_ms");
pub const HASH_SUSTAIN: u64 = param_key_hash("sustain");
pub const HASH_RELEASE_MS: u64 = param_key_hash("release_ms");
pub const HASH_STEREO_WIDTH: u64 = param_key_hash("stereo_width");
pub const HASH_GAIN: u64 = param_key_hash("gain");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GranularWindowKind {
    Hann,
    Tukey,
    Gaussian,
    Triangle,
}

impl GranularWindowKind {
    pub const ALL: [Self; 4] = [Self::Hann, Self::Tukey, Self::Gaussian, Self::Triangle];

    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Hann => "hann",
            Self::Tukey => "tukey",
            Self::Gaussian => "gaussian",
            Self::Triangle => "triangle",
        }
    }

    pub fn from_str_name(name: &str) -> Option<Self> {
        match name {
            "hann" => Some(Self::Hann),
            "tukey" => Some(Self::Tukey),
            "gaussian" => Some(Self::Gaussian),
            "triangle" => Some(Self::Triangle),
            _ => None,
        }
    }

    pub fn from_index(index: usize) -> Self {
        match index {
            1 => Self::Tukey,
            2 => Self::Gaussian,
            3 => Self::Triangle,
            _ => Self::Hann,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GranularBuiltinSource {
    HarmonicPad,
    BellChord,
    WarmSaw,
    PureSine440,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GranularParams {
    pub density_hz: f64,
    pub grain_size_ms: f64,
    pub position: f64,
    pub scan_speed: f64,
    pub pitch_semitones: f64,
    pub spray_pos: f64,
    pub spray_pitch_cents: f64,
    pub spray_pan: f64,
    pub reverse_prob: f64,
    pub freeze: bool,
    pub window_kind: GranularWindowKind,
    pub attack_ms: f64,
    pub decay_ms: f64,
    pub sustain: f64,
    pub release_ms: f64,
    pub stereo_width: f64,
    pub gain: f64,
}

impl Default for GranularParams {
    fn default() -> Self {
        Self {
            density_hz: 24.0,
            grain_size_ms: 85.0,
            position: 0.25,
            scan_speed: 0.15,
            pitch_semitones: 0.0,
            spray_pos: 0.08,
            spray_pitch_cents: 12.0,
            spray_pan: 0.65,
            reverse_prob: 0.1,
            freeze: false,
            window_kind: GranularWindowKind::Hann,
            attack_ms: 60.0,
            decay_ms: 250.0,
            sustain: 0.85,
            release_ms: 420.0,
            stereo_width: 0.85,
            gain: 0.85,
        }
    }
}

impl GranularParams {
    pub fn sanitized(self) -> Self {
        Self {
            density_hz: sanitize_clamped(self.density_hz, 0.5, 200.0, 24.0),
            grain_size_ms: sanitize_clamped(self.grain_size_ms, 5.0, 1_000.0, 85.0),
            position: sanitize_clamped(self.position, 0.0, 1.0, 0.25),
            scan_speed: sanitize_clamped(self.scan_speed, -4.0, 4.0, 0.15),
            pitch_semitones: sanitize_clamped(self.pitch_semitones, -36.0, 36.0, 0.0),
            spray_pos: sanitize_clamped(self.spray_pos, 0.0, 0.5, 0.08),
            spray_pitch_cents: sanitize_clamped(self.spray_pitch_cents, 0.0, 1_200.0, 12.0),
            spray_pan: sanitize_clamped(self.spray_pan, 0.0, 1.0, 0.65),
            reverse_prob: sanitize_clamped(self.reverse_prob, 0.0, 1.0, 0.1),
            freeze: self.freeze,
            window_kind: self.window_kind,
            attack_ms: sanitize_clamped(self.attack_ms, 1.0, 8_000.0, 60.0),
            decay_ms: sanitize_clamped(self.decay_ms, 5.0, 8_000.0, 250.0),
            sustain: sanitize_clamped(self.sustain, 0.0, 1.0, 0.85),
            release_ms: sanitize_clamped(self.release_ms, 5.0, 12_000.0, 420.0),
            stereo_width: sanitize_clamped(self.stereo_width, 0.0, 1.0, 0.85),
            gain: sanitize_clamped(self.gain, 0.0, 2.0, 0.85),
        }
    }
}

fn sanitize_clamped(value: f64, min: f64, max: f64, fallback: f64) -> f64 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback
    }
}

pub fn build_synth_granular_descriptor() -> Option<DspNodeDescriptor> {
    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_SYNTH_GRANULAR).ok()?,
        display_name: "颗粒纹理合成器".to_owned(),
        category: NodeCategory::Instrument,
        ports: vec![
            make_port(PORT_MIDI_IN, PortKind::Midi, PortDirection::Input)?,
            make_port(PORT_AUDIO_OUT, PortKind::Audio, PortDirection::Output)?,
        ],
        params: vec![
            make_float_meta(
                "density_hz",
                "颗粒发射密度",
                "颗粒云",
                0.5,
                200.0,
                24.0,
                0.5,
                ParamUnit::Hz,
                ParamCurve::Logarithmic,
            )?,
            make_float_meta(
                "grain_size_ms",
                "颗粒长度",
                "颗粒云",
                5.0,
                1_000.0,
                85.0,
                1.0,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            make_float_meta(
                "position",
                "播放头位置",
                "扫描",
                0.0,
                1.0,
                0.25,
                0.005,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            make_float_meta(
                "scan_speed",
                "扫描速率",
                "扫描",
                -4.0,
                4.0,
                0.15,
                0.01,
                ParamUnit::Ratio,
                ParamCurve::Linear,
            )?,
            make_bool_meta("freeze", "位置冻结", "扫描", false)?,
            make_float_meta(
                "pitch_semitones",
                "音高移调",
                "音高",
                -36.0,
                36.0,
                0.0,
                0.1,
                ParamUnit::None,
                ParamCurve::Linear,
            )?,
            make_float_meta(
                "spray_pos",
                "位置喷洒",
                "喷洒",
                0.0,
                0.5,
                0.08,
                0.005,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            make_float_meta(
                "spray_pitch_cents",
                "音高微随机",
                "喷洒",
                0.0,
                1_200.0,
                12.0,
                1.0,
                ParamUnit::Cents,
                ParamCurve::Logarithmic,
            )?,
            make_float_meta(
                "spray_pan",
                "声像散布",
                "空间",
                0.0,
                1.0,
                0.65,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            make_float_meta(
                "stereo_width",
                "立体声宽度",
                "空间",
                0.0,
                1.0,
                0.85,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            make_enum_meta(
                "window_kind",
                "颗粒窗函数",
                "窗形",
                &["hann", "tukey", "gaussian", "triangle"],
                "hann",
            )?,
            make_float_meta(
                "reverse_prob",
                "倒放概率",
                "窗形",
                0.0,
                1.0,
                0.1,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            make_float_meta(
                "attack_ms",
                "起音时间",
                "包络",
                1.0,
                8_000.0,
                60.0,
                1.0,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            make_float_meta(
                "decay_ms",
                "衰减时间",
                "包络",
                5.0,
                8_000.0,
                250.0,
                5.0,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            make_float_meta(
                "sustain",
                "延音电平",
                "包络",
                0.0,
                1.0,
                0.85,
                0.01,
                ParamUnit::Percent,
                ParamCurve::Linear,
            )?,
            make_float_meta(
                "release_ms",
                "释音时间",
                "包络",
                5.0,
                12_000.0,
                420.0,
                5.0,
                ParamUnit::Ms,
                ParamCurve::Logarithmic,
            )?,
            make_float_meta(
                "gain",
                "输出增益",
                "输出",
                0.0,
                2.0,
                0.85,
                0.01,
                ParamUnit::Ratio,
                ParamCurve::Linear,
            )?,
        ],
    })
}

fn make_port(name: &str, kind: PortKind, direction: PortDirection) -> Option<PortSpec> {
    Some(PortSpec {
        name: PortName::new(name).ok()?,
        kind,
        direction,
    })
}

#[expect(clippy::too_many_arguments)]
fn make_float_meta(
    key: &str,
    display_name: &str,
    group: &str,
    min: f64,
    max: f64,
    default: f64,
    step: f64,
    unit: ParamUnit,
    curve: ParamCurve,
) -> Option<DspParamMeta> {
    Some(DspParamMeta {
        key: ParamKey::new(key).ok()?,
        display_name: display_name.to_owned(),
        group: group.to_owned(),
        value_spec: ParamSpec::Float {
            min: FiniteF64::new(min).ok()?,
            max: FiniteF64::new(max).ok()?,
            required: false,
        },
        default_value: ParamValue::Float(FiniteF64::new(default).ok()?),
        step: Some(step),
        unit,
        curve,
    })
}

fn make_bool_meta(
    key: &str,
    display_name: &str,
    group: &str,
    default: bool,
) -> Option<DspParamMeta> {
    Some(DspParamMeta {
        key: ParamKey::new(key).ok()?,
        display_name: display_name.to_owned(),
        group: group.to_owned(),
        value_spec: ParamSpec::Bool { required: false },
        default_value: ParamValue::Bool(default),
        step: None,
        unit: ParamUnit::None,
        curve: ParamCurve::Linear,
    })
}

fn make_enum_meta(
    key: &str,
    display_name: &str,
    group: &str,
    variants: &[&str],
    default: &str,
) -> Option<DspParamMeta> {
    let mut list = Vec::with_capacity(variants.len());
    for &item in variants {
        list.push(NonEmptyString::new(item).ok()?);
    }
    Some(DspParamMeta {
        key: ParamKey::new(key).ok()?,
        display_name: display_name.to_owned(),
        group: group.to_owned(),
        value_spec: ParamSpec::Enum {
            variants: list,
            required: false,
        },
        default_value: ParamValue::Enum(NonEmptyString::new(default).ok()?),
        step: None,
        unit: ParamUnit::None,
        curve: ParamCurve::Linear,
    })
}
