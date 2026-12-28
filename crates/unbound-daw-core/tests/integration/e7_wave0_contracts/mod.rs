mod proposal_contracts;
mod tempo_ts_ops;
mod transaction_bus;

use std::collections::BTreeMap;

use unbound_daw_core::{
    AudioAssetId, AudioClip, AudioClipId, AudioFadeCurve, AudioStretchMode, BeatUnit, BpmMilli,
    GainDb, NodeKindId, NodeSpec, NonEmptyString, PPQ, PatchGraph, PatchNode, PatchNodeId,
    PortDirection, PortKind, PortName, PortSpec, Project, StaticNodeRegistry, StretchRatioMilli,
    Tick, TickDuration, TimeSignature, Timebase,
};

fn bpm(milli: u32) -> BpmMilli {
    BpmMilli::new(milli).unwrap()
}

fn ts(num: u8, unit: BeatUnit) -> TimeSignature {
    TimeSignature::new(num, unit).unwrap()
}

fn ne(s: &str) -> NonEmptyString {
    NonEmptyString::new(s).unwrap()
}

fn base_project() -> Project {
    Project::new(
        ne("E7 Wave 0 Test"),
        Timebase::new(bpm(120_000), ts(4, BeatUnit::Quarter)),
    )
}

fn build_registry_and_patch(node_id: PatchNodeId) -> (StaticNodeRegistry, PatchGraph) {
    let mut registry = StaticNodeRegistry::new();
    let kind = NodeKindId::new("synth.basic").unwrap();
    registry.register(NodeSpec {
        kind: kind.clone(),
        ports: vec![PortSpec {
            name: PortName::new("out").unwrap(),
            kind: PortKind::Audio,
            direction: PortDirection::Output,
        }],
        params: BTreeMap::new(),
    });
    let patch = PatchGraph::new(PatchNode {
        id: node_id,
        kind,
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    });
    (registry, patch)
}

fn roundtrip<T: serde::Serialize + serde::de::DeserializeOwned + PartialEq + std::fmt::Debug>(
    val: &T,
) {
    let encoded = serde_json::to_string(val).unwrap();
    let decoded: T = serde_json::from_str(&encoded).unwrap();
    assert_eq!(&decoded, val);
}

fn sample_audio_clip(asset_id: AudioAssetId, clip_id: AudioClipId) -> AudioClip {
    AudioClip {
        id: clip_id,
        asset_id,
        name: ne("Loop Clip"),
        start: Tick::ZERO,
        duration: TickDuration::new(PPQ * 4).unwrap(),
        source_offset_frames: 0,
        gain_db: GainDb::new(0.0).unwrap(),
        fade_in_ticks: 0,
        fade_out_ticks: 0,
        fade_curve: AudioFadeCurve::Linear,
        muted: false,
        stretch_mode: AudioStretchMode::Off,
        stretch_ratio_milli: StretchRatioMilli::UNITY,
        source_bpm_milli: None,
        extra_fields: BTreeMap::new(),
    }
}
