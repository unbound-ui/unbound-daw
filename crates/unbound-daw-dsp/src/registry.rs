use std::collections::BTreeMap;

use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NodeRegistry, NodeSpec, NonEmptyString, ParamKey, ParamSpec,
    PortDirection, PortKind, PortName, PortSpec, StaticNodeRegistry,
};

pub const NODE_KIND_OUTPUT: &str = "output";
pub const NODE_KIND_SYNTH_POLY: &str = "synth.poly";
pub const NODE_KIND_SYNTH_BASS: &str = "synth.bass";
pub const NODE_KIND_DRUM_KIT: &str = "drum.kit";
pub const NODE_KIND_FX_SVF_FILTER: &str = "fx.svf_filter";
pub const NODE_KIND_FX_SOFT_LIMITER: &str = "fx.soft_limiter";

pub const PORT_AUDIO_IN: &str = "audio_in";
pub const PORT_AUDIO_OUT: &str = "audio_out";
pub const PORT_MIDI_IN: &str = "midi_in";

const ALL_NODE_KINDS: [&str; 6] = [
    NODE_KIND_OUTPUT,
    NODE_KIND_SYNTH_POLY,
    NODE_KIND_SYNTH_BASS,
    NODE_KIND_DRUM_KIT,
    NODE_KIND_FX_SVF_FILTER,
    NODE_KIND_FX_SOFT_LIMITER,
];

#[derive(Debug, Clone)]
pub struct DspNodeRegistry {
    inner: StaticNodeRegistry,
}

impl DspNodeRegistry {
    pub fn new() -> Self {
        let mut inner = StaticNodeRegistry::new();
        for spec in [
            build_output_spec(),
            build_synth_poly_spec(),
            build_synth_bass_spec(),
            build_drum_kit_spec(),
            build_svf_filter_spec(),
            build_soft_limiter_spec(),
        ]
        .into_iter()
        .flatten()
        {
            inner.register(spec);
        }
        Self { inner }
    }

    pub const fn node_kinds() -> &'static [&'static str; 6] {
        &ALL_NODE_KINDS
    }

    pub fn contains(&self, kind: &NodeKindId) -> bool {
        self.inner.lookup(kind).is_some()
    }

    pub fn iter_specs(&self) -> impl Iterator<Item = &NodeSpec> {
        self.inner.iter_specs()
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

fn port(name: &str, kind: PortKind, direction: PortDirection) -> Option<PortSpec> {
    Some(PortSpec {
        name: PortName::new(name).ok()?,
        kind,
        direction,
    })
}

fn float_param(min: f64, max: f64, required: bool) -> Option<ParamSpec> {
    Some(ParamSpec::Float {
        min: FiniteF64::new(min).ok()?,
        max: FiniteF64::new(max).ok()?,
        required,
    })
}

fn enum_param(variants: &[&str], required: bool) -> Option<ParamSpec> {
    let mut list = Vec::with_capacity(variants.len());
    for &item in variants {
        list.push(NonEmptyString::new(item).ok()?);
    }
    Some(ParamSpec::Enum {
        variants: list,
        required,
    })
}

fn insert_param(
    map: &mut BTreeMap<ParamKey, ParamSpec>,
    name: &str,
    spec: Option<ParamSpec>,
) -> Option<()> {
    let key = ParamKey::new(name).ok()?;
    map.insert(key, spec?);
    Some(())
}

fn build_output_spec() -> Option<NodeSpec> {
    let mut params = BTreeMap::new();
    insert_param(&mut params, "gain_db", float_param(-96.0, 12.0, false))?;
    Some(NodeSpec {
        kind: NodeKindId::new(NODE_KIND_OUTPUT).ok()?,
        ports: vec![port(PORT_AUDIO_IN, PortKind::Audio, PortDirection::Input)?],
        params,
    })
}

fn build_synth_poly_spec() -> Option<NodeSpec> {
    let mut params = BTreeMap::new();
    insert_param(
        &mut params,
        "waveform",
        enum_param(&["sine", "saw", "square", "triangle"], false),
    )?;
    insert_param(&mut params, "attack_ms", float_param(0.5, 5000.0, false))?;
    insert_param(&mut params, "decay_ms", float_param(1.0, 5000.0, false))?;
    insert_param(&mut params, "sustain", float_param(0.0, 1.0, false))?;
    insert_param(&mut params, "release_ms", float_param(1.0, 10000.0, false))?;
    insert_param(
        &mut params,
        "detune_cents",
        float_param(-100.0, 100.0, false),
    )?;
    insert_param(&mut params, "gain", float_param(0.0, 2.0, false))?;
    Some(NodeSpec {
        kind: NodeKindId::new(NODE_KIND_SYNTH_POLY).ok()?,
        ports: vec![
            port(PORT_MIDI_IN, PortKind::Midi, PortDirection::Input)?,
            port(PORT_AUDIO_OUT, PortKind::Audio, PortDirection::Output)?,
        ],
        params,
    })
}

fn build_synth_bass_spec() -> Option<NodeSpec> {
    let mut params = BTreeMap::new();
    insert_param(&mut params, "sub_mix", float_param(0.0, 1.0, false))?;
    insert_param(&mut params, "cutoff_hz", float_param(20.0, 12000.0, false))?;
    insert_param(&mut params, "resonance", float_param(0.1, 12.0, false))?;
    insert_param(
        &mut params,
        "env_amount_hz",
        float_param(0.0, 10000.0, false),
    )?;
    insert_param(&mut params, "decay_ms", float_param(5.0, 3000.0, false))?;
    insert_param(&mut params, "drive", float_param(1.0, 10.0, false))?;
    insert_param(&mut params, "gain", float_param(0.0, 2.0, false))?;
    Some(NodeSpec {
        kind: NodeKindId::new(NODE_KIND_SYNTH_BASS).ok()?,
        ports: vec![
            port(PORT_MIDI_IN, PortKind::Midi, PortDirection::Input)?,
            port(PORT_AUDIO_OUT, PortKind::Audio, PortDirection::Output)?,
        ],
        params,
    })
}

fn build_drum_kit_spec() -> Option<NodeSpec> {
    let mut params = BTreeMap::new();
    insert_param(
        &mut params,
        "kick_decay_ms",
        float_param(30.0, 1000.0, false),
    )?;
    insert_param(&mut params, "snare_tone", float_param(0.0, 1.0, false))?;
    insert_param(&mut params, "hat_decay_ms", float_param(10.0, 800.0, false))?;
    insert_param(&mut params, "gain", float_param(0.0, 2.0, false))?;
    Some(NodeSpec {
        kind: NodeKindId::new(NODE_KIND_DRUM_KIT).ok()?,
        ports: vec![
            port(PORT_MIDI_IN, PortKind::Midi, PortDirection::Input)?,
            port(PORT_AUDIO_OUT, PortKind::Audio, PortDirection::Output)?,
        ],
        params,
    })
}

fn build_svf_filter_spec() -> Option<NodeSpec> {
    let mut params = BTreeMap::new();
    insert_param(
        &mut params,
        "mode",
        enum_param(&["lowpass", "highpass", "bandpass"], false),
    )?;
    insert_param(&mut params, "cutoff_hz", float_param(20.0, 20000.0, false))?;
    insert_param(&mut params, "q", float_param(0.1, 18.0, false))?;
    insert_param(&mut params, "mix", float_param(0.0, 1.0, false))?;
    Some(NodeSpec {
        kind: NodeKindId::new(NODE_KIND_FX_SVF_FILTER).ok()?,
        ports: vec![
            port(PORT_AUDIO_IN, PortKind::Audio, PortDirection::Input)?,
            port(PORT_AUDIO_OUT, PortKind::Audio, PortDirection::Output)?,
        ],
        params,
    })
}

fn build_soft_limiter_spec() -> Option<NodeSpec> {
    let mut params = BTreeMap::new();
    insert_param(&mut params, "threshold_db", float_param(-36.0, 0.0, false))?;
    insert_param(&mut params, "drive_db", float_param(0.0, 24.0, false))?;
    insert_param(
        &mut params,
        "output_gain_db",
        float_param(-24.0, 6.0, false),
    )?;
    Some(NodeSpec {
        kind: NodeKindId::new(NODE_KIND_FX_SOFT_LIMITER).ok()?,
        ports: vec![
            port(PORT_AUDIO_IN, PortKind::Audio, PortDirection::Input)?,
            port(PORT_AUDIO_OUT, PortKind::Audio, PortDirection::Output)?,
        ],
        params,
    })
}
