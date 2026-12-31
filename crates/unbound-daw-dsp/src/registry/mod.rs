mod fx;
mod fx_adaptive_music_studio;
mod fx_analog_filterbank_studio;
mod fx_broadcast_loudness_qc;
mod fx_channel_vocoder_studio;
mod fx_control_room_monitor;
mod fx_control_surface_takeover;
mod fx_dj_stem_studio;
mod fx_drum_trigger_studio;
mod fx_expression_map_studio;
mod fx_film_scoring_cue;
mod fx_guitar_tab_studio;
mod fx_m7;
mod fx_multiband_saturator;
mod fx_multitap_bbd_mod;
mod fx_session_launch_studio;
mod fx_spatial;
mod fx_spatial_studio;
mod fx_spectral_dynamics;
mod fx_sync_audition;
mod fx_tape_console;
mod fx_vocal_pitch_harmony;
mod inst_multisample_builder;
mod instruments;
mod instruments_ext;
mod synth_acoustic_drum_studio;
mod synth_electric_piano_studio;
mod synth_fm_additive_studio;
mod synth_granular_morph;
mod synth_microtonal_tuning_studio;
mod synth_physical_model_studio;
mod synth_tonewheel_organ_studio;

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NodeRegistry, NodeSpec, NonEmptyString, ParamKey, ParamSpec, ParamValue,
    PortDirection, PortKind, PortName, PortSpec, StaticNodeRegistry,
};

use crate::ab_mix_compare_dsp::{
    AbMixCompareConfig, DEFAULT_CROSSFADE_MS, MAX_LOUDNESS_TRIM_DB, MAX_PHASE_ALIGN_SAMPLES,
};
use crate::foley_impact_dsp::{
    BrickwallLimiterConfig, FoleyImpactDspConfig, LIMITER_LOOKAHEAD_MAX_SAMPLES,
    MultibandTransientConfig, SubImpactSynthConfig,
};
use crate::nodes::drum_designer::build_drum_designer_descriptor;
use crate::nodes::fm_synth::build_synth_fm4_descriptor;
use crate::nodes::granular::build_synth_granular_descriptor;
use crate::nodes::phys_model::build_synth_phys_model_descriptor;
use crate::nodes::wavetable::build_synth_wavetable_descriptor;

pub use crate::nodes::drum_designer::NODE_KIND_DRUM_DESIGNER;
pub use crate::nodes::fm_synth::NODE_KIND_SYNTH_FM4;
pub use crate::nodes::granular::NODE_KIND_SYNTH_GRANULAR;
pub use crate::nodes::phys_model::NODE_KIND_SYNTH_PHYS_MODEL;
pub use crate::nodes::wavetable::NODE_KIND_SYNTH_WAVETABLE;

pub const NODE_KIND_OUTPUT: &str = "output";
pub const NODE_KIND_SYNTH_POLY: &str = "synth.poly";
pub const NODE_KIND_SYNTH_BASS: &str = "synth.bass";
pub const NODE_KIND_DRUM_KIT: &str = "drum.kit";
pub const NODE_KIND_SYNTH_LEAD: &str = "synth.lead";
pub const NODE_KIND_SYNTH_PAD: &str = "synth.pad";
pub const NODE_KIND_SYNTH_PLUCK: &str = "synth.pluck";
pub const NODE_KIND_SYNTH_WIND: &str = "synth.wind";
pub const NODE_KIND_FX_PARAMETRIC_EQ: &str = "fx.parametric_eq";
pub const NODE_KIND_FX_SVF_FILTER: &str = "fx.svf_filter";
pub const NODE_KIND_FX_COMPRESSOR: &str = "fx.compressor";
pub const NODE_KIND_FX_SOFT_LIMITER: &str = "fx.soft_limiter";
pub const NODE_KIND_FX_STEREO_DELAY: &str = "fx.stereo_delay";
pub const NODE_KIND_FX_STEREO_CHORUS: &str = "fx.stereo_chorus";
pub const NODE_KIND_FX_STEREO_IMAGER: &str = "fx.stereo_imager";
pub const NODE_KIND_FX_REVERB: &str = "fx.reverb";
pub const NODE_KIND_FX_TAPE_DELAY: &str = "fx.tape_delay";
pub const NODE_KIND_FX_CHORUS_ENSEMBLE: &str = "fx.chorus_ensemble";
pub const NODE_KIND_FX_STEREO_FLANGER: &str = "fx.stereo_flanger";
pub const NODE_KIND_FX_MULTI_PHASER: &str = "fx.multi_phaser";
pub const NODE_KIND_FX_REVERB_SUITE: &str = "fx.reverb_suite";
pub const NODE_KIND_FX_MULTIBAND_COMP: &str = "fx.multiband_comp";
pub const NODE_KIND_FX_TRANSIENT_SHAPER: &str = "fx.transient_shaper";
pub const NODE_KIND_FX_MID_SIDE_EQ: &str = "fx.mid_side_eq";
pub const NODE_KIND_FX_ANALOG_SATURATOR: &str = "fx.analog_saturator";
pub const NODE_KIND_FX_LOFI_BITCRUSHER: &str = "fx.lofi_bitcrusher";
pub const NODE_KIND_FX_PITCH_CORRECT: &str = "fx.pitch_correct";
pub const NODE_KIND_FX_TAPE_CONSOLE_STUDIO: &str = "fx.tape_console_studio";
pub const NODE_KIND_SYNTH_GRANULAR_MORPH: &str = "synth.granular_morph_v1";
pub const NODE_KIND_FX_SPECTRAL_DYNAMICS_STUDIO: &str = "fx.spectral_dynamics_studio";
pub const NODE_KIND_SYNTH_PHYS_MODEL_STUDIO: &str = "synth.physical_model_studio";
pub const NODE_KIND_FX_MULTITAP_BBD_MOD: &str = "fx.multitap_bbd_mod_v1";
pub const NODE_KIND_SYNTH_FM_ADDITIVE_STUDIO: &str = "synth.fm_additive_studio";
pub const NODE_KIND_FX_VOCAL_PITCH_HARMONY_STUDIO: &str = "fx.vocal_pitch_harmony_studio";
pub const NODE_KIND_FX_DRUM_TRIGGER_STUDIO: &str = "fx.drum_trigger_studio_v1";
pub const NODE_KIND_FX_DJ_STEM_STUDIO: &str = "fx.dj_stem_studio";
pub const NODE_KIND_FX_MULTIBAND_SATURATOR_STUDIO: &str = "fx.multiband_saturator_studio";
pub const NODE_KIND_FX_CHANNEL_VOCODER_STUDIO: &str = "fx.channel_vocoder_studio";
pub const NODE_KIND_SYNTH_ELECTRIC_PIANO_STUDIO: &str = "synth.electric_piano_studio";
pub const NODE_KIND_SYNTH_TONEWHEEL_ORGAN_STUDIO: &str = "synth.tonewheel_organ_studio";
pub const NODE_KIND_FX_ANALOG_FILTERBANK_STUDIO: &str = "fx.analog_filterbank_studio_v1";
pub const NODE_KIND_SYNTH_ACOUSTIC_DRUM_STUDIO: &str = "synth.acoustic_drum_studio";
pub const NODE_KIND_FX_CONTROL_SURFACE_TAKEOVER: &str = "fx.control_surface_takeover_v1";
pub const NODE_KIND_FX_BROADCAST_LOUDNESS_QC: &str = "fx.broadcast_loudness_qc_v1";
pub const NODE_KIND_FX_SESSION_LAUNCH_STUDIO: &str = "fx.session_launch_studio_v1";
pub const NODE_KIND_FX_GUITAR_TAB_STUDIO: &str = "fx.guitar_tab_studio";
pub const NODE_KIND_FX_CONTROL_ROOM_MONITOR: &str = "fx.control_room_monitor_v1";
pub const NODE_KIND_FX_SYNC_AUDITION: &str = "fx.sync_audition_v1";
pub const NODE_KIND_FX_EXPRESSION_MAP_STUDIO: &str = "fx.expression_map_studio";
pub const NODE_KIND_FX_FILM_SCORING_CUE: &str = "fx.film_scoring_cue";
pub const NODE_KIND_SYNTH_MICROTONAL_TUNING_STUDIO: &str = "synth.microtonal_tuning_studio_v1";
pub const NODE_KIND_FX_SPATIAL_STUDIO: &str = "fx.spatial_studio_v1";
pub const NODE_KIND_INST_MULTISAMPLE_BUILDER: &str = "inst.multisample_builder";
pub const NODE_KIND_FX_ADAPTIVE_MUSIC_STUDIO: &str = "fx.adaptive_music_studio";
pub const NODE_KIND_FX_FOLEY_IMPACT_ENGINE: &str = "fx.foley_impact_engine";
pub const NODE_KIND_FX_AB_MIX_COMPARE: &str = "fx.ab_mix_compare";

pub const PORT_AUDIO_IN: &str = "audio_in";
pub const PORT_AUDIO_OUT: &str = "audio_out";
pub const PORT_MIDI_IN: &str = "midi_in";

const ALL_NODE_KINDS: [&str; 61] = [
    NODE_KIND_OUTPUT,
    NODE_KIND_SYNTH_POLY,
    NODE_KIND_SYNTH_BASS,
    NODE_KIND_DRUM_KIT,
    NODE_KIND_SYNTH_LEAD,
    NODE_KIND_SYNTH_PAD,
    NODE_KIND_SYNTH_PLUCK,
    NODE_KIND_SYNTH_WIND,
    NODE_KIND_FX_PARAMETRIC_EQ,
    NODE_KIND_FX_SVF_FILTER,
    NODE_KIND_FX_COMPRESSOR,
    NODE_KIND_FX_SOFT_LIMITER,
    NODE_KIND_FX_STEREO_DELAY,
    NODE_KIND_FX_STEREO_CHORUS,
    NODE_KIND_FX_STEREO_IMAGER,
    NODE_KIND_FX_REVERB,
    NODE_KIND_SYNTH_WAVETABLE,
    NODE_KIND_SYNTH_FM4,
    NODE_KIND_SYNTH_GRANULAR,
    NODE_KIND_SYNTH_PHYS_MODEL,
    NODE_KIND_DRUM_DESIGNER,
    NODE_KIND_FX_TAPE_DELAY,
    NODE_KIND_FX_CHORUS_ENSEMBLE,
    NODE_KIND_FX_STEREO_FLANGER,
    NODE_KIND_FX_MULTI_PHASER,
    NODE_KIND_FX_REVERB_SUITE,
    NODE_KIND_FX_MULTIBAND_COMP,
    NODE_KIND_FX_TRANSIENT_SHAPER,
    NODE_KIND_FX_MID_SIDE_EQ,
    NODE_KIND_FX_ANALOG_SATURATOR,
    NODE_KIND_FX_LOFI_BITCRUSHER,
    NODE_KIND_FX_PITCH_CORRECT,
    NODE_KIND_FX_TAPE_CONSOLE_STUDIO,
    NODE_KIND_SYNTH_GRANULAR_MORPH,
    NODE_KIND_FX_SPECTRAL_DYNAMICS_STUDIO,
    NODE_KIND_SYNTH_PHYS_MODEL_STUDIO,
    NODE_KIND_FX_MULTITAP_BBD_MOD,
    NODE_KIND_SYNTH_FM_ADDITIVE_STUDIO,
    NODE_KIND_FX_VOCAL_PITCH_HARMONY_STUDIO,
    NODE_KIND_FX_DRUM_TRIGGER_STUDIO,
    NODE_KIND_FX_DJ_STEM_STUDIO,
    NODE_KIND_FX_MULTIBAND_SATURATOR_STUDIO,
    NODE_KIND_FX_CHANNEL_VOCODER_STUDIO,
    NODE_KIND_SYNTH_ELECTRIC_PIANO_STUDIO,
    NODE_KIND_SYNTH_TONEWHEEL_ORGAN_STUDIO,
    NODE_KIND_FX_ANALOG_FILTERBANK_STUDIO,
    NODE_KIND_SYNTH_ACOUSTIC_DRUM_STUDIO,
    NODE_KIND_FX_CONTROL_SURFACE_TAKEOVER,
    NODE_KIND_FX_BROADCAST_LOUDNESS_QC,
    NODE_KIND_FX_SESSION_LAUNCH_STUDIO,
    NODE_KIND_FX_GUITAR_TAB_STUDIO,
    NODE_KIND_FX_CONTROL_ROOM_MONITOR,
    NODE_KIND_FX_SYNC_AUDITION,
    NODE_KIND_FX_EXPRESSION_MAP_STUDIO,
    NODE_KIND_FX_FILM_SCORING_CUE,
    NODE_KIND_SYNTH_MICROTONAL_TUNING_STUDIO,
    NODE_KIND_FX_SPATIAL_STUDIO,
    NODE_KIND_INST_MULTISAMPLE_BUILDER,
    NODE_KIND_FX_ADAPTIVE_MUSIC_STUDIO,
    NODE_KIND_FX_FOLEY_IMPACT_ENGINE,
    NODE_KIND_FX_AB_MIX_COMPARE,
];

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum NodeCategory {
    Instrument,
    Fx,
    Utility,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParamUnit {
    Hz,
    Db,
    Ms,
    Percent,
    Cents,
    Ratio,
    None,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ParamCurve {
    Linear,
    Logarithmic,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DspParamMeta {
    pub key: ParamKey,
    pub display_name: String,
    pub group: String,
    pub value_spec: ParamSpec,
    pub default_value: ParamValue,
    pub step: Option<f64>,
    pub unit: ParamUnit,
    pub curve: ParamCurve,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DspNodeDescriptor {
    pub kind: NodeKindId,
    pub display_name: String,
    pub category: NodeCategory,
    pub ports: Vec<PortSpec>,
    pub params: Vec<DspParamMeta>,
}

impl DspNodeDescriptor {
    pub fn to_node_spec(&self) -> NodeSpec {
        let mut params = BTreeMap::new();
        for meta in &self.params {
            params.insert(meta.key.clone(), meta.value_spec.clone());
        }
        NodeSpec {
            kind: self.kind.clone(),
            ports: self.ports.clone(),
            params,
        }
    }

    pub fn param(&self, key: &str) -> Option<&DspParamMeta> {
        self.params.iter().find(|p| p.key.as_str() == key)
    }
}

#[derive(Debug, Clone)]
pub struct DspNodeRegistry {
    inner: StaticNodeRegistry,
    descriptors: BTreeMap<NodeKindId, DspNodeDescriptor>,
}

impl DspNodeRegistry {
    pub fn new() -> Self {
        let mut inner = StaticNodeRegistry::new();
        let mut descriptors = BTreeMap::new();
        for desc in [
            instruments::build_output_descriptor(),
            instruments::build_synth_poly_descriptor(),
            instruments::build_synth_bass_descriptor(),
            instruments::build_drum_kit_descriptor(),
            instruments::build_synth_lead_descriptor(),
            instruments_ext::build_synth_pad_descriptor(),
            instruments_ext::build_synth_pluck_descriptor(),
            instruments_ext::build_synth_wind_descriptor(),
            fx::build_parametric_eq_descriptor(),
            fx::build_svf_filter_descriptor(),
            fx::build_compressor_descriptor(),
            fx::build_soft_limiter_descriptor(),
            fx_spatial::build_stereo_delay_descriptor(),
            fx_spatial::build_stereo_chorus_descriptor(),
            fx_spatial::build_stereo_imager_descriptor(),
            fx_spatial::build_reverb_descriptor(),
            build_synth_wavetable_descriptor(),
            build_synth_fm4_descriptor(),
            build_synth_granular_descriptor(),
            build_synth_phys_model_descriptor(),
            build_drum_designer_descriptor(),
            fx_m7::build_tape_delay_descriptor(),
            fx_m7::build_chorus_ensemble_descriptor(),
            fx_m7::build_stereo_flanger_descriptor(),
            fx_m7::build_multi_phaser_descriptor(),
            fx_m7::build_reverb_suite_descriptor(),
            fx_m7::build_multiband_comp_descriptor(),
            fx_m7::build_transient_shaper_descriptor(),
            fx_m7::build_mid_side_eq_descriptor(),
            fx_m7::build_analog_saturator_descriptor(),
            fx_m7::build_lofi_bitcrusher_descriptor(),
            fx_m7::build_pitch_correct_descriptor(),
            fx_tape_console::build_tape_console_studio_descriptor(),
            synth_granular_morph::build_granular_morph_synth_descriptor(),
            fx_spectral_dynamics::build_spectral_dynamics_studio_descriptor(),
            synth_physical_model_studio::build_physical_model_studio_descriptor(),
            fx_multitap_bbd_mod::build_multitap_bbd_mod_descriptor(),
            synth_fm_additive_studio::build_fm_additive_studio_descriptor(),
            fx_vocal_pitch_harmony::build_vocal_pitch_harmony_studio_descriptor(),
            fx_drum_trigger_studio::build_drum_trigger_studio_descriptor(),
            fx_dj_stem_studio::build_dj_stem_studio_descriptor(),
            fx_multiband_saturator::build_multiband_saturator_studio_descriptor(),
            fx_channel_vocoder_studio::build_channel_vocoder_studio_descriptor(),
            synth_electric_piano_studio::build_electric_piano_studio_descriptor(),
            synth_tonewheel_organ_studio::build_tonewheel_organ_studio_descriptor(),
            fx_analog_filterbank_studio::build_analog_filterbank_studio_descriptor(),
            synth_acoustic_drum_studio::build_acoustic_drum_studio_descriptor(),
            fx_control_surface_takeover::build_control_surface_takeover_descriptor(),
            fx_broadcast_loudness_qc::build_broadcast_loudness_qc_descriptor(),
            fx_session_launch_studio::build_session_launch_studio_descriptor(),
            fx_guitar_tab_studio::build_guitar_tab_studio_descriptor(),
            fx_control_room_monitor::build_control_room_monitor_descriptor(),
            fx_sync_audition::build_sync_audition_descriptor(),
            fx_expression_map_studio::build_expression_map_studio_descriptor(),
            fx_film_scoring_cue::build_film_scoring_cue_descriptor(),
            synth_microtonal_tuning_studio::build_microtonal_tuning_studio_descriptor(),
            fx_spatial_studio::build_spatial_studio_descriptor(),
            inst_multisample_builder::build_multisample_builder_descriptor(),
            fx_adaptive_music_studio::build_adaptive_music_studio_descriptor(),
            build_foley_impact_engine_descriptor(),
            build_ab_mix_compare_descriptor(),
        ]
        .into_iter()
        .flatten()
        {
            inner.register(desc.to_node_spec());
            descriptors.insert(desc.kind.clone(), desc);
        }
        Self { inner, descriptors }
    }

    pub fn default_registry() -> Self {
        Self::new()
    }

    pub const fn node_kinds() -> &'static [&'static str] {
        &ALL_NODE_KINDS
    }

    pub fn contains(&self, kind: &NodeKindId) -> bool {
        self.inner.lookup(kind).is_some()
    }

    pub fn iter_specs(&self) -> impl Iterator<Item = &NodeSpec> {
        self.inner.iter_specs()
    }

    pub fn descriptor(&self, kind: &NodeKindId) -> Option<&DspNodeDescriptor> {
        self.descriptors.get(kind)
    }

    pub fn descriptor_by_str(&self, kind: &str) -> Option<&DspNodeDescriptor> {
        let id = NodeKindId::new(kind).ok()?;
        self.descriptors.get(&id)
    }

    pub fn all_descriptors(&self) -> impl Iterator<Item = &DspNodeDescriptor> {
        self.descriptors.values()
    }
}

impl Default for DspNodeRegistry {
    fn default() -> Self {
        Self::new()
    }
}

impl NodeRegistry for DspNodeRegistry {
    fn lookup(&self, kind: &NodeKindId) -> Option<&NodeSpec> {
        self.inner.lookup(kind)
    }
}

pub(super) fn port(name: &str, kind: PortKind, direction: PortDirection) -> Option<PortSpec> {
    Some(PortSpec {
        name: PortName::new(name).ok()?,
        kind,
        direction,
    })
}

#[expect(clippy::too_many_arguments)]
pub(super) fn float_meta(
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

pub(super) fn bool_meta(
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

pub(super) fn enum_meta(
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

pub(super) fn instrument_ports() -> Option<Vec<PortSpec>> {
    Some(vec![
        port(PORT_MIDI_IN, PortKind::Midi, PortDirection::Input)?,
        port(PORT_AUDIO_OUT, PortKind::Audio, PortDirection::Output)?,
    ])
}

pub(super) fn fx_ports() -> Option<Vec<PortSpec>> {
    Some(vec![
        port(PORT_AUDIO_IN, PortKind::Audio, PortDirection::Input)?,
        port(PORT_AUDIO_OUT, PortKind::Audio, PortDirection::Output)?,
    ])
}

fn build_foley_impact_engine_descriptor() -> Option<DspNodeDescriptor> {
    let default_cfg = FoleyImpactDspConfig::default();
    let default_transient: MultibandTransientConfig = default_cfg.transient;
    let default_sub: SubImpactSynthConfig = default_cfg.sub_synth;
    let default_limiter: BrickwallLimiterConfig = default_cfg.limiter;
    let max_lookahead_ms =
        (LIMITER_LOOKAHEAD_MAX_SAMPLES as f64 / default_cfg.sample_rate_hz) * 1_000.0;
    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_FX_FOLEY_IMPACT_ENGINE).ok()?,
        display_name: "拟音分层冲击引擎".to_owned(),
        category: NodeCategory::Fx,
        ports: fx_ports()?,
        params: vec![
            bool_meta(
                "transient_enabled",
                "多段瞬态开关",
                "多段瞬态",
                default_transient.enabled,
            )?,
            float_meta(
                "low_crossover_hz",
                "低中分频点",
                "多段瞬态",
                20.0,
                2_000.0,
                default_transient.low_crossover_hz,
                10.0,
                ParamUnit::Hz,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "high_crossover_hz",
                "中高分频点",
                "多段瞬态",
                400.0,
                16_000.0,
                default_transient.high_crossover_hz,
                50.0,
                ParamUnit::Hz,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "low_attack_db",
                "低频起音增益",
                "多段瞬态",
                -12.0,
                12.0,
                default_transient.low_attack_db,
                0.5,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
            float_meta(
                "low_sustain_db",
                "低频延音增益",
                "多段瞬态",
                -12.0,
                12.0,
                default_transient.low_sustain_db,
                0.5,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
            float_meta(
                "mid_attack_db",
                "中频起音增益",
                "多段瞬态",
                -12.0,
                12.0,
                default_transient.mid_attack_db,
                0.5,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
            float_meta(
                "mid_sustain_db",
                "中频延音增益",
                "多段瞬态",
                -12.0,
                12.0,
                default_transient.mid_sustain_db,
                0.5,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
            float_meta(
                "high_attack_db",
                "高频起音增益",
                "多段瞬态",
                -12.0,
                12.0,
                default_transient.high_attack_db,
                0.5,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
            float_meta(
                "high_sustain_db",
                "高频延音增益",
                "多段瞬态",
                -12.0,
                12.0,
                default_transient.high_sustain_db,
                0.5,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
            bool_meta(
                "sub_synth_enabled",
                "亚低频合成开关",
                "亚低频冲击",
                default_sub.enabled,
            )?,
            float_meta(
                "sub_start_freq_hz",
                "起始频率",
                "亚低频冲击",
                20.0,
                500.0,
                default_sub.start_freq_hz,
                1.0,
                ParamUnit::Hz,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "sub_end_freq_hz",
                "终止频率",
                "亚低频冲击",
                15.0,
                300.0,
                default_sub.end_freq_hz,
                1.0,
                ParamUnit::Hz,
                ParamCurve::Logarithmic,
            )?,
            float_meta(
                "sub_pitch_decay_ms",
                "音高下滑时间",
                "亚低频冲击",
                10.0,
                400.0,
                default_sub.pitch_decay_ms,
                1.0,
                ParamUnit::Ms,
                ParamCurve::Linear,
            )?,
            float_meta(
                "sub_attack_ms",
                "冲击起音时间",
                "亚低频冲击",
                0.5,
                20.0,
                default_sub.attack_ms,
                0.5,
                ParamUnit::Ms,
                ParamCurve::Linear,
            )?,
            float_meta(
                "sub_amp_decay_ms",
                "冲击衰减时间",
                "亚低频冲击",
                40.0,
                1_500.0,
                default_sub.amp_decay_ms,
                5.0,
                ParamUnit::Ms,
                ParamCurve::Linear,
            )?,
            float_meta(
                "sub_harmonic_drive",
                "谐波饱和激励",
                "亚低频冲击",
                0.0,
                1.0,
                default_sub.harmonic_drive,
                0.01,
                ParamUnit::None,
                ParamCurve::Linear,
            )?,
            float_meta(
                "sub_click_mix",
                "击打瞬态混合",
                "亚低频冲击",
                0.0,
                1.0,
                default_sub.click_mix,
                0.01,
                ParamUnit::None,
                ParamCurve::Linear,
            )?,
            float_meta(
                "sub_gain_db",
                "亚低频增益",
                "亚低频冲击",
                -60.0,
                12.0,
                default_sub.gain_db,
                0.5,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
            bool_meta(
                "limiter_enabled",
                "真峰值限幅开关",
                "真峰值限幅",
                default_limiter.enabled,
            )?,
            float_meta(
                "ceiling_dbtp",
                "真峰值天花板",
                "真峰值限幅",
                -24.0,
                0.0,
                default_limiter.ceiling_dbtp,
                0.1,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
            float_meta(
                "lookahead_ms",
                "限幅前瞻时间",
                "真峰值限幅",
                0.1,
                max_lookahead_ms,
                default_limiter.lookahead_ms,
                0.1,
                ParamUnit::Ms,
                ParamCurve::Linear,
            )?,
            float_meta(
                "release_ms",
                "限幅释放时间",
                "真峰值限幅",
                5.0,
                1_000.0,
                default_limiter.release_ms,
                5.0,
                ParamUnit::Ms,
                ParamCurve::Linear,
            )?,
            bool_meta("bypass", "旁通开关", "全局", false)?,
        ],
    })
}

fn build_ab_mix_compare_descriptor() -> Option<DspNodeDescriptor> {
    let default_cfg = AbMixCompareConfig::default();
    Some(DspNodeDescriptor {
        kind: NodeKindId::new(NODE_KIND_FX_AB_MIX_COMPARE).ok()?,
        display_name: "多版本混音对比引擎".to_owned(),
        category: NodeCategory::Fx,
        ports: fx_ports()?,
        params: vec![
            enum_meta(
                "audition_mode",
                "监听模式",
                "监听切换",
                &["slot_a", "slot_b", "slot_c", "delta_ab", "delta_ac"],
                "slot_a",
            )?,
            enum_meta(
                "reference_slot",
                "参考基准槽位",
                "监听切换",
                &["slot_a", "slot_b", "slot_c"],
                "slot_a",
            )?,
            float_meta(
                "crossfade_ms",
                "交叉淡变时间",
                "监听切换",
                0.5,
                250.0,
                DEFAULT_CROSSFADE_MS,
                0.5,
                ParamUnit::Ms,
                ParamCurve::Linear,
            )?,
            bool_meta(
                "loudness_match_enabled",
                "响度自动对齐",
                "响度对齐",
                default_cfg.loudness_match_enabled,
            )?,
            bool_meta(
                "freeze_loudness_trim",
                "锁定补偿增益",
                "响度对齐",
                default_cfg.freeze_loudness_trim,
            )?,
            float_meta(
                "manual_trim_a_db",
                "版本 A 手动增益",
                "响度对齐",
                -MAX_LOUDNESS_TRIM_DB,
                MAX_LOUDNESS_TRIM_DB,
                default_cfg.manual_trim_db[0],
                0.1,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
            float_meta(
                "manual_trim_b_db",
                "版本 B 手动增益",
                "响度对齐",
                -MAX_LOUDNESS_TRIM_DB,
                MAX_LOUDNESS_TRIM_DB,
                default_cfg.manual_trim_db[1],
                0.1,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
            float_meta(
                "manual_trim_c_db",
                "版本 C 手动增益",
                "响度对齐",
                -MAX_LOUDNESS_TRIM_DB,
                MAX_LOUDNESS_TRIM_DB,
                default_cfg.manual_trim_db[2],
                0.1,
                ParamUnit::Db,
                ParamCurve::Linear,
            )?,
            float_meta(
                "delay_a_samples",
                "版本 A 相位延迟",
                "相位对齐",
                0.0,
                MAX_PHASE_ALIGN_SAMPLES as f64,
                default_cfg.slot_delay_samples[0] as f64,
                1.0,
                ParamUnit::None,
                ParamCurve::Linear,
            )?,
            float_meta(
                "delay_b_samples",
                "版本 B 相位延迟",
                "相位对齐",
                0.0,
                MAX_PHASE_ALIGN_SAMPLES as f64,
                default_cfg.slot_delay_samples[1] as f64,
                1.0,
                ParamUnit::None,
                ParamCurve::Linear,
            )?,
            float_meta(
                "delay_c_samples",
                "版本 C 相位延迟",
                "相位对齐",
                0.0,
                MAX_PHASE_ALIGN_SAMPLES as f64,
                default_cfg.slot_delay_samples[2] as f64,
                1.0,
                ParamUnit::None,
                ParamCurve::Linear,
            )?,
            bool_meta(
                "polarity_invert_a",
                "版本 A 极性反转",
                "相位对齐",
                default_cfg.slot_polarity_invert[0],
            )?,
            bool_meta(
                "polarity_invert_b",
                "版本 B 极性反转",
                "相位对齐",
                default_cfg.slot_polarity_invert[1],
            )?,
            bool_meta(
                "polarity_invert_c",
                "版本 C 极性反转",
                "相位对齐",
                default_cfg.slot_polarity_invert[2],
            )?,
            bool_meta("bypass", "旁通开关", "全局", false)?,
        ],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::BTreeSet;

    #[test]
    fn registry_registers_foley_impact_engine_descriptor() {
        let registry = DspNodeRegistry::default_registry();
        assert!(FoleyImpactDspConfig::default().validate().is_ok());
        assert!(DspNodeRegistry::node_kinds().contains(&NODE_KIND_FX_FOLEY_IMPACT_ENGINE));

        let id = NodeKindId::new(NODE_KIND_FX_FOLEY_IMPACT_ENGINE);
        assert!(id.is_ok());
        if let Ok(kind_id) = id {
            assert!(registry.contains(&kind_id));
            assert!(registry.lookup(&kind_id).is_some());
        }

        let desc = registry.descriptor_by_str(NODE_KIND_FX_FOLEY_IMPACT_ENGINE);
        assert!(desc.is_some());
        if let Some(d) = desc {
            assert_eq!(d.category, NodeCategory::Fx);
            assert_eq!(d.ports.len(), 2);
            assert_eq!(d.params.len(), 23);
            assert!(d.param("low_crossover_hz").is_some());
            assert!(d.param("high_crossover_hz").is_some());
            assert!(d.param("sub_start_freq_hz").is_some());
            assert!(d.param("ceiling_dbtp").is_some());
            assert!(d.param("lookahead_ms").is_some());
            assert!(d.param("bypass").is_some());
            let spec = d.to_node_spec();
            assert_eq!(spec.params.len(), d.params.len());
        }
    }

    #[test]
    fn registry_registers_ab_mix_compare_descriptor() {
        let registry = DspNodeRegistry::default_registry();
        assert!(AbMixCompareConfig::default().validate().is_ok());
        assert!(DspNodeRegistry::node_kinds().contains(&NODE_KIND_FX_AB_MIX_COMPARE));

        let id = NodeKindId::new(NODE_KIND_FX_AB_MIX_COMPARE);
        assert!(id.is_ok());
        if let Ok(kind_id) = id {
            assert!(registry.contains(&kind_id));
            assert!(registry.lookup(&kind_id).is_some());
        }

        let desc = registry.descriptor_by_str(NODE_KIND_FX_AB_MIX_COMPARE);
        assert!(desc.is_some());
        if let Some(d) = desc {
            assert_eq!(d.category, NodeCategory::Fx);
            assert_eq!(d.ports.len(), 2);
            assert_eq!(d.params.len(), 15);
            assert!(d.param("audition_mode").is_some());
            assert!(d.param("reference_slot").is_some());
            assert!(d.param("crossfade_ms").is_some());
            assert!(d.param("loudness_match_enabled").is_some());
            assert!(d.param("delay_b_samples").is_some());
            assert!(d.param("polarity_invert_b").is_some());
            assert!(d.param("bypass").is_some());
            let spec = d.to_node_spec();
            assert_eq!(spec.params.len(), d.params.len());
        }
    }

    #[test]
    fn registry_node_kinds_are_unique_and_registered() {
        let registry = DspNodeRegistry::default_registry();
        let kinds = DspNodeRegistry::node_kinds();
        let mut seen = BTreeSet::new();
        for &kind in kinds {
            assert!(seen.insert(kind));
            assert!(registry.descriptor_by_str(kind).is_some());
        }
        assert_eq!(seen.len(), kinds.len());
    }
}
