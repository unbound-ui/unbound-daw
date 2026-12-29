use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamSpec, ParamValue, PortDirection,
    PortKind, PortName, PortSpec,
};

use crate::registry::{
    DspNodeDescriptor, DspParamMeta, NodeCategory, PORT_AUDIO_OUT, PORT_MIDI_IN, ParamCurve,
    ParamUnit,
};
use crate::smoother::param_key_hash;

use super::filter::{FilterRouting, WavetableFilterMode};
use super::modulation::{AdsrSettings, LfoSettings, LfoWaveform, MOD_MATRIX_SLOTS, ModMatrix};
use super::table::WavetableBankKind;
use super::warp::WarpMode;

pub const NODE_KIND_SYNTH_WAVETABLE: &str = "synth.wavetable";
pub const WAVETABLE_MAX_VOICES: usize = 16;
pub const WAVETABLE_MAX_UNISON: usize = 8;

pub const HASH_OSC_A_MORPH: u64 = param_key_hash("osc_a_morph");
pub const HASH_OSC_A_SEMI: u64 = param_key_hash("osc_a_semi");
pub const HASH_OSC_A_FINE_CENTS: u64 = param_key_hash("osc_a_fine_cents");
pub const HASH_OSC_A_PHASE: u64 = param_key_hash("osc_a_phase");
pub const HASH_OSC_A_LEVEL: u64 = param_key_hash("osc_a_level");
pub const HASH_OSC_A_WARP_AMOUNT: u64 = param_key_hash("osc_a_warp_amount");
pub const HASH_OSC_A_UNISON_VOICES: u64 = param_key_hash("osc_a_unison_voices");
pub const HASH_OSC_A_UNISON_DETUNE_CENTS: u64 = param_key_hash("osc_a_unison_detune_cents");
pub const HASH_OSC_A_UNISON_SPREAD: u64 = param_key_hash("osc_a_unison_spread");

pub const HASH_OSC_B_MORPH: u64 = param_key_hash("osc_b_morph");
pub const HASH_OSC_B_SEMI: u64 = param_key_hash("osc_b_semi");
pub const HASH_OSC_B_FINE_CENTS: u64 = param_key_hash("osc_b_fine_cents");
pub const HASH_OSC_B_PHASE: u64 = param_key_hash("osc_b_phase");
pub const HASH_OSC_B_LEVEL: u64 = param_key_hash("osc_b_level");
pub const HASH_OSC_B_WARP_AMOUNT: u64 = param_key_hash("osc_b_warp_amount");
pub const HASH_OSC_B_UNISON_VOICES: u64 = param_key_hash("osc_b_unison_voices");
pub const HASH_OSC_B_UNISON_DETUNE_CENTS: u64 = param_key_hash("osc_b_unison_detune_cents");
pub const HASH_OSC_B_UNISON_SPREAD: u64 = param_key_hash("osc_b_unison_spread");

pub const HASH_FM_B_TO_A: u64 = param_key_hash("fm_b_to_a");
pub const HASH_OSC_MIX: u64 = param_key_hash("osc_mix");

pub const HASH_FILTER1_CUTOFF_HZ: u64 = param_key_hash("filter1_cutoff_hz");
pub const HASH_FILTER1_RESONANCE: u64 = param_key_hash("filter1_resonance");
pub const HASH_FILTER1_DRIVE: u64 = param_key_hash("filter1_drive");
pub const HASH_FILTER2_CUTOFF_HZ: u64 = param_key_hash("filter2_cutoff_hz");
pub const HASH_FILTER2_RESONANCE: u64 = param_key_hash("filter2_resonance");
pub const HASH_FILTER2_DRIVE: u64 = param_key_hash("filter2_drive");
pub const HASH_FILTER_MIX: u64 = param_key_hash("filter_mix");

pub const HASH_ENV1_ATTACK_MS: u64 = param_key_hash("env1_attack_ms");
pub const HASH_ENV1_DECAY_MS: u64 = param_key_hash("env1_decay_ms");
pub const HASH_ENV1_SUSTAIN: u64 = param_key_hash("env1_sustain");
pub const HASH_ENV1_RELEASE_MS: u64 = param_key_hash("env1_release_ms");

pub const HASH_ENV2_ATTACK_MS: u64 = param_key_hash("env2_attack_ms");
pub const HASH_ENV2_DECAY_MS: u64 = param_key_hash("env2_decay_ms");
pub const HASH_ENV2_SUSTAIN: u64 = param_key_hash("env2_sustain");
pub const HASH_ENV2_RELEASE_MS: u64 = param_key_hash("env2_release_ms");

pub const HASH_ENV3_ATTACK_MS: u64 = param_key_hash("env3_attack_ms");
pub const HASH_ENV3_DECAY_MS: u64 = param_key_hash("env3_decay_ms");
pub const HASH_ENV3_SUSTAIN: u64 = param_key_hash("env3_sustain");
pub const HASH_ENV3_RELEASE_MS: u64 = param_key_hash("env3_release_ms");

pub const HASH_LFO1_RATE_HZ: u64 = param_key_hash("lfo1_rate_hz");
pub const HASH_LFO1_PHASE: u64 = param_key_hash("lfo1_phase");
pub const HASH_LFO2_RATE_HZ: u64 = param_key_hash("lfo2_rate_hz");
pub const HASH_LFO2_PHASE: u64 = param_key_hash("lfo2_phase");
pub const HASH_LFO3_RATE_HZ: u64 = param_key_hash("lfo3_rate_hz");
pub const HASH_LFO3_PHASE: u64 = param_key_hash("lfo3_phase");

pub const HASH_MOD_AMOUNT: [u64; MOD_MATRIX_SLOTS] = [
    param_key_hash("mod_1_amount"),
    param_key_hash("mod_2_amount"),
    param_key_hash("mod_3_amount"),
    param_key_hash("mod_4_amount"),
    param_key_hash("mod_5_amount"),
    param_key_hash("mod_6_amount"),
    param_key_hash("mod_7_amount"),
    param_key_hash("mod_8_amount"),
];

pub const HASH_MASTER_GAIN: u64 = param_key_hash("master_gain");

#[derive(Debug, Clone, Copy)]
pub struct OscParams {
    pub bank: WavetableBankKind,
    pub morph: f64,
    pub semi: f64,
    pub fine_cents: f64,
    pub phase: f64,
    pub level: f64,
    pub warp_mode: WarpMode,
    pub warp_amount: f64,
    pub unison_voices: usize,
    pub unison_detune_cents: f64,
    pub unison_spread: f64,
}

impl Default for OscParams {
    fn default() -> Self {
        Self {
            bank: WavetableBankKind::BasicAnalog,
            morph: 0.35,
            semi: 0.0,
            fine_cents: 0.0,
            phase: 0.0,
            level: 1.0,
            warp_mode: WarpMode::None,
            warp_amount: 0.0,
            unison_voices: 1,
            unison_detune_cents: 18.0,
            unison_spread: 0.6,
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct SynthWavetableParams {
    pub osc_a: OscParams,
    pub osc_b: OscParams,
    pub fm_b_to_a: f64,
    pub osc_mix: f64,
    pub filter_routing: FilterRouting,
    pub filter1_mode: WavetableFilterMode,
    pub filter1_cutoff_hz: f64,
    pub filter1_resonance: f64,
    pub filter1_drive: f64,
    pub filter2_mode: WavetableFilterMode,
    pub filter2_cutoff_hz: f64,
    pub filter2_resonance: f64,
    pub filter2_drive: f64,
    pub filter_mix: f64,
    pub env1: AdsrSettings,
    pub env2: AdsrSettings,
    pub env3: AdsrSettings,
    pub lfo1: LfoSettings,
    pub lfo2: LfoSettings,
    pub lfo3: LfoSettings,
    pub mod_matrix: ModMatrix,
    pub master_gain: f64,
    pub dc_block_enabled: bool,
}

impl Default for SynthWavetableParams {
    fn default() -> Self {
        let osc_b = OscParams {
            bank: WavetableBankKind::HarmonicSeries,
            morph: 0.25,
            semi: -12.0,
            level: 0.7,
            ..OscParams::default()
        };

        Self {
            osc_a: OscParams::default(),
            osc_b,
            fm_b_to_a: 0.0,
            osc_mix: 0.35,
            filter_routing: FilterRouting::Serial,
            filter1_mode: WavetableFilterMode::Lp24,
            filter1_cutoff_hz: 6_500.0,
            filter1_resonance: 0.85,
            filter1_drive: 1.15,
            filter2_mode: WavetableFilterMode::Bypass,
            filter2_cutoff_hz: 12_000.0,
            filter2_resonance: 0.707,
            filter2_drive: 1.0,
            filter_mix: 0.5,
            env1: AdsrSettings::new(4.0, 220.0, 0.75, 180.0),
            env2: AdsrSettings::new(8.0, 320.0, 0.35, 260.0),
            env3: AdsrSettings::new(25.0, 480.0, 0.5, 350.0),
            lfo1: LfoSettings::new(LfoWaveform::Sine, 1.5, 0.0),
            lfo2: LfoSettings::new(LfoWaveform::Triangle, 0.4, 0.0),
            lfo3: LfoSettings::new(LfoWaveform::SampleHold, 4.0, 0.0),
            mod_matrix: ModMatrix::default(),
            master_gain: 0.85,
            dc_block_enabled: true,
        }
    }
}

fn port(name: &str, kind: PortKind, direction: PortDirection) -> Option<PortSpec> {
    Some(PortSpec {
        name: PortName::new(name).ok()?,
        kind,
        direction,
    })
}

#[expect(clippy::too_many_arguments)]
fn float_meta(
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

fn enum_meta(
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

fn bool_meta(key: &str, display_name: &str, group: &str, default: bool) -> Option<DspParamMeta> {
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

pub fn build_synth_wavetable_descriptor() -> Option<DspNodeDescriptor> {
    let banks = [
        "basic_analog",
        "pwm_sync",
        "formant",
        "digital_bell",
        "harmonic_series",
    ];
    let warps = [
        "none",
        "bend_plus",
        "bend_minus",
        "asym",
        "fold",
        "hard_sync",
    ];
    let filter_modes = ["bypass", "lp12", "lp24", "hp12", "bp12", "notch"];
    let lfo_waves = ["sine", "triangle", "saw", "square", "sample_hold"];
    let mod_sources = [
        "none",
        "env1",
        "env2",
        "env3",
        "lfo1",
        "lfo2",
        "lfo3",
        "velocity",
        "key_track",
    ];
    let mod_targets = [
        "none",
        "osc_a_morph",
        "osc_b_morph",
        "osc_a_warp",
        "osc_b_warp",
        "osc_pitch",
        "fm_amount",
        "filter1_cutoff",
        "filter1_resonance",
        "filter2_cutoff",
        "filter2_resonance",
        "osc_mix",
        "amp_gain",
    ];

    let mut params = vec![
        enum_meta(
            "osc_a_bank",
            "振荡器 A 波表库",
            "振荡器 A",
            &banks,
            "basic_analog",
        )?,
        float_meta(
            "osc_a_morph",
            "振荡器 A 形态位置",
            "振荡器 A",
            0.0,
            1.0,
            0.35,
            0.005,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?,
        float_meta(
            "osc_a_semi",
            "振荡器 A 半音",
            "振荡器 A",
            -24.0,
            24.0,
            0.0,
            1.0,
            ParamUnit::None,
            ParamCurve::Linear,
        )?,
        float_meta(
            "osc_a_fine_cents",
            "振荡器 A 音分微调",
            "振荡器 A",
            -100.0,
            100.0,
            0.0,
            1.0,
            ParamUnit::Cents,
            ParamCurve::Linear,
        )?,
        float_meta(
            "osc_a_phase",
            "振荡器 A 起始相位",
            "振荡器 A",
            0.0,
            1.0,
            0.0,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?,
        float_meta(
            "osc_a_level",
            "振荡器 A 电平",
            "振荡器 A",
            0.0,
            1.5,
            1.0,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?,
        enum_meta(
            "osc_a_warp_mode",
            "振荡器 A 畸变模式",
            "畸变与合唱",
            &warps,
            "none",
        )?,
        float_meta(
            "osc_a_warp_amount",
            "振荡器 A 畸变深度",
            "畸变与合唱",
            0.0,
            1.0,
            0.0,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?,
        float_meta(
            "osc_a_unison_voices",
            "振荡器 A 齐奏声部",
            "畸变与合唱",
            1.0,
            8.0,
            1.0,
            1.0,
            ParamUnit::None,
            ParamCurve::Linear,
        )?,
        float_meta(
            "osc_a_unison_detune_cents",
            "振荡器 A 齐奏失谐",
            "畸变与合唱",
            0.0,
            100.0,
            18.0,
            0.5,
            ParamUnit::Cents,
            ParamCurve::Linear,
        )?,
        float_meta(
            "osc_a_unison_spread",
            "振荡器 A 立体声展宽",
            "畸变与合唱",
            0.0,
            1.0,
            0.6,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?,
        enum_meta(
            "osc_b_bank",
            "振荡器 B 波表库",
            "振荡器 B",
            &banks,
            "harmonic_series",
        )?,
        float_meta(
            "osc_b_morph",
            "振荡器 B 形态位置",
            "振荡器 B",
            0.0,
            1.0,
            0.25,
            0.005,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?,
        float_meta(
            "osc_b_semi",
            "振荡器 B 半音",
            "振荡器 B",
            -24.0,
            24.0,
            -12.0,
            1.0,
            ParamUnit::None,
            ParamCurve::Linear,
        )?,
        float_meta(
            "osc_b_fine_cents",
            "振荡器 B 音分微调",
            "振荡器 B",
            -100.0,
            100.0,
            0.0,
            1.0,
            ParamUnit::Cents,
            ParamCurve::Linear,
        )?,
        float_meta(
            "osc_b_phase",
            "振荡器 B 起始相位",
            "振荡器 B",
            0.0,
            1.0,
            0.0,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?,
        float_meta(
            "osc_b_level",
            "振荡器 B 电平",
            "振荡器 B",
            0.0,
            1.5,
            0.7,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?,
        enum_meta(
            "osc_b_warp_mode",
            "振荡器 B 畸变模式",
            "畸变与合唱",
            &warps,
            "none",
        )?,
        float_meta(
            "osc_b_warp_amount",
            "振荡器 B 畸变深度",
            "畸变与合唱",
            0.0,
            1.0,
            0.0,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?,
        float_meta(
            "osc_b_unison_voices",
            "振荡器 B 齐奏声部",
            "畸变与合唱",
            1.0,
            8.0,
            1.0,
            1.0,
            ParamUnit::None,
            ParamCurve::Linear,
        )?,
        float_meta(
            "osc_b_unison_detune_cents",
            "振荡器 B 齐奏失谐",
            "畸变与合唱",
            0.0,
            100.0,
            18.0,
            0.5,
            ParamUnit::Cents,
            ParamCurve::Linear,
        )?,
        float_meta(
            "osc_b_unison_spread",
            "振荡器 B 立体声展宽",
            "畸变与合唱",
            0.0,
            1.0,
            0.6,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?,
        float_meta(
            "fm_b_to_a",
            "跨振荡器 FM 深度",
            "畸变与合唱",
            0.0,
            1.0,
            0.0,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?,
        float_meta(
            "osc_mix",
            "振荡器混合比",
            "畸变与合唱",
            0.0,
            1.0,
            0.35,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?,
        enum_meta(
            "filter_routing",
            "双滤波器路由",
            "滤波器 1",
            &["serial", "parallel"],
            "serial",
        )?,
        enum_meta(
            "filter1_mode",
            "滤波器 1 模式",
            "滤波器 1",
            &filter_modes,
            "lp24",
        )?,
        float_meta(
            "filter1_cutoff_hz",
            "滤波器 1 截止频率",
            "滤波器 1",
            20.0,
            20_000.0,
            6_500.0,
            1.0,
            ParamUnit::Hz,
            ParamCurve::Logarithmic,
        )?,
        float_meta(
            "filter1_resonance",
            "滤波器 1 共振",
            "滤波器 1",
            0.5,
            10.0,
            0.85,
            0.05,
            ParamUnit::Ratio,
            ParamCurve::Linear,
        )?,
        float_meta(
            "filter1_drive",
            "滤波器 1 饱和驱动",
            "滤波器 1",
            1.0,
            8.0,
            1.15,
            0.05,
            ParamUnit::Ratio,
            ParamCurve::Linear,
        )?,
        enum_meta(
            "filter2_mode",
            "滤波器 2 模式",
            "滤波器 2",
            &filter_modes,
            "bypass",
        )?,
        float_meta(
            "filter2_cutoff_hz",
            "滤波器 2 截止频率",
            "滤波器 2",
            20.0,
            20_000.0,
            12_000.0,
            1.0,
            ParamUnit::Hz,
            ParamCurve::Logarithmic,
        )?,
        float_meta(
            "filter2_resonance",
            "滤波器 2 共振",
            "滤波器 2",
            0.5,
            10.0,
            0.707,
            0.05,
            ParamUnit::Ratio,
            ParamCurve::Linear,
        )?,
        float_meta(
            "filter2_drive",
            "滤波器 2 饱和驱动",
            "滤波器 2",
            1.0,
            8.0,
            1.0,
            0.05,
            ParamUnit::Ratio,
            ParamCurve::Linear,
        )?,
        float_meta(
            "filter_mix",
            "双滤波器并联混合",
            "滤波器 2",
            0.0,
            1.0,
            0.5,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?,
        float_meta(
            "env1_attack_ms",
            "包络 1 起音",
            "包络",
            0.5,
            5_000.0,
            4.0,
            1.0,
            ParamUnit::Ms,
            ParamCurve::Logarithmic,
        )?,
        float_meta(
            "env1_decay_ms",
            "包络 1 衰减",
            "包络",
            2.0,
            5_000.0,
            220.0,
            1.0,
            ParamUnit::Ms,
            ParamCurve::Logarithmic,
        )?,
        float_meta(
            "env1_sustain",
            "包络 1 延音",
            "包络",
            0.0,
            1.0,
            0.75,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?,
        float_meta(
            "env1_release_ms",
            "包络 1 释音",
            "包络",
            2.0,
            8_000.0,
            180.0,
            1.0,
            ParamUnit::Ms,
            ParamCurve::Logarithmic,
        )?,
        float_meta(
            "env2_attack_ms",
            "包络 2 起音",
            "包络",
            0.5,
            5_000.0,
            8.0,
            1.0,
            ParamUnit::Ms,
            ParamCurve::Logarithmic,
        )?,
        float_meta(
            "env2_decay_ms",
            "包络 2 衰减",
            "包络",
            2.0,
            5_000.0,
            320.0,
            1.0,
            ParamUnit::Ms,
            ParamCurve::Logarithmic,
        )?,
        float_meta(
            "env2_sustain",
            "包络 2 延音",
            "包络",
            0.0,
            1.0,
            0.35,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?,
        float_meta(
            "env2_release_ms",
            "包络 2 释音",
            "包络",
            2.0,
            8_000.0,
            260.0,
            1.0,
            ParamUnit::Ms,
            ParamCurve::Logarithmic,
        )?,
        float_meta(
            "env3_attack_ms",
            "包络 3 起音",
            "包络",
            0.5,
            5_000.0,
            25.0,
            1.0,
            ParamUnit::Ms,
            ParamCurve::Logarithmic,
        )?,
        float_meta(
            "env3_decay_ms",
            "包络 3 衰减",
            "包络",
            2.0,
            5_000.0,
            480.0,
            1.0,
            ParamUnit::Ms,
            ParamCurve::Logarithmic,
        )?,
        float_meta(
            "env3_sustain",
            "包络 3 延音",
            "包络",
            0.0,
            1.0,
            0.5,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?,
        float_meta(
            "env3_release_ms",
            "包络 3 释音",
            "包络",
            2.0,
            8_000.0,
            350.0,
            1.0,
            ParamUnit::Ms,
            ParamCurve::Logarithmic,
        )?,
        enum_meta("lfo1_waveform", "LFO 1 波形", "LFO", &lfo_waves, "sine")?,
        float_meta(
            "lfo1_rate_hz",
            "LFO 1 速率",
            "LFO",
            0.05,
            40.0,
            1.5,
            0.05,
            ParamUnit::Hz,
            ParamCurve::Logarithmic,
        )?,
        float_meta(
            "lfo1_phase",
            "LFO 1 相位",
            "LFO",
            0.0,
            1.0,
            0.0,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?,
        enum_meta("lfo2_waveform", "LFO 2 波形", "LFO", &lfo_waves, "triangle")?,
        float_meta(
            "lfo2_rate_hz",
            "LFO 2 速率",
            "LFO",
            0.05,
            40.0,
            0.4,
            0.05,
            ParamUnit::Hz,
            ParamCurve::Logarithmic,
        )?,
        float_meta(
            "lfo2_phase",
            "LFO 2 相位",
            "LFO",
            0.0,
            1.0,
            0.0,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?,
        enum_meta(
            "lfo3_waveform",
            "LFO 3 波形",
            "LFO",
            &lfo_waves,
            "sample_hold",
        )?,
        float_meta(
            "lfo3_rate_hz",
            "LFO 3 速率",
            "LFO",
            0.05,
            40.0,
            4.0,
            0.05,
            ParamUnit::Hz,
            ParamCurve::Logarithmic,
        )?,
        float_meta(
            "lfo3_phase",
            "LFO 3 相位",
            "LFO",
            0.0,
            1.0,
            0.0,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?,
    ];

    let default_matrix = ModMatrix::default();
    for (idx, &slot) in default_matrix.slots.iter().enumerate() {
        let slot_num = idx + 1;
        let src_key = format!("mod_{slot_num}_source");
        let dst_key = format!("mod_{slot_num}_target");
        let amt_key = format!("mod_{slot_num}_amount");
        let src_name = format!("调制槽 {slot_num} 源");
        let dst_name = format!("调制槽 {slot_num} 目标");
        let amt_name = format!("调制槽 {slot_num} 深度");
        params.push(enum_meta(
            &src_key,
            &src_name,
            "调制矩阵",
            &mod_sources,
            slot.source.as_str(),
        )?);
        params.push(enum_meta(
            &dst_key,
            &dst_name,
            "调制矩阵",
            &mod_targets,
            slot.target.as_str(),
        )?);
        params.push(float_meta(
            &amt_key,
            &amt_name,
            "调制矩阵",
            -1.0,
            1.0,
            slot.amount,
            0.01,
            ParamUnit::Percent,
            ParamCurve::Linear,
        )?);
    }

    params.push(float_meta(
        "master_gain",
        "主输出增益",
        "输出",
        0.0,
        2.0,
        0.85,
        0.01,
        ParamUnit::Percent,
        ParamCurve::Linear,
    )?);
    params.push(bool_meta("dc_block_enabled", "直流阻断开关", "输出", true)?);

    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_SYNTH_WAVETABLE).ok()?,
        display_name: "双振荡器波表合成器".to_owned(),
        category: NodeCategory::Instrument,
        ports: vec![
            port(PORT_MIDI_IN, PortKind::Midi, PortDirection::Input)?,
            port(PORT_AUDIO_OUT, PortKind::Audio, PortDirection::Output)?,
        ],
        params,
    })
}
