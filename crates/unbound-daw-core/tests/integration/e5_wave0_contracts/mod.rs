mod automix_and_patch;
mod commands_and_compat;
mod diff_overlay;
mod midi_and_audio_clip;

use std::collections::BTreeMap;

use unbound_daw_core::acoustic::{
    AcousticReport, BandEnergies, DetailedAcousticReport, SpectralBandProfile,
};
use unbound_daw_core::id::PatchNodeId;
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NodeSpec, ParamKey, ParamSpec, PatchGraph, PatchNode, PortDirection,
    PortKind, PortName, PortSpec, StaticNodeRegistry,
};

pub(super) fn test_registry() -> StaticNodeRegistry {
    let mut registry = StaticNodeRegistry::new();

    let mut eq_params = BTreeMap::new();
    eq_params.insert(
        ParamKey::new("low_gain_db").unwrap(),
        ParamSpec::Float {
            min: FiniteF64::new(-18.0).unwrap(),
            max: FiniteF64::new(18.0).unwrap(),
            required: false,
        },
    );
    registry.register(NodeSpec {
        kind: NodeKindId::new("fx.parametric_eq").unwrap(),
        ports: vec![
            PortSpec {
                name: PortName::new("in").unwrap(),
                direction: PortDirection::Input,
                kind: PortKind::Audio,
            },
            PortSpec {
                name: PortName::new("out").unwrap(),
                direction: PortDirection::Output,
                kind: PortKind::Audio,
            },
        ],
        params: eq_params,
    });

    let mut lim_params = BTreeMap::new();
    lim_params.insert(
        ParamKey::new("threshold_db").unwrap(),
        ParamSpec::Float {
            min: FiniteF64::new(-24.0).unwrap(),
            max: FiniteF64::new(0.0).unwrap(),
            required: false,
        },
    );
    registry.register(NodeSpec {
        kind: NodeKindId::new("fx.soft_limiter").unwrap(),
        ports: vec![
            PortSpec {
                name: PortName::new("in").unwrap(),
                direction: PortDirection::Input,
                kind: PortKind::Audio,
            },
            PortSpec {
                name: PortName::new("out").unwrap(),
                direction: PortDirection::Output,
                kind: PortKind::Audio,
            },
        ],
        params: lim_params,
    });

    registry.register(NodeSpec {
        kind: NodeKindId::new("io.audio_out").unwrap(),
        ports: vec![PortSpec {
            name: PortName::new("in").unwrap(),
            direction: PortDirection::Input,
            kind: PortKind::Audio,
        }],
        params: BTreeMap::new(),
    });

    registry
}

pub(super) fn minimal_output_patch(node_id: PatchNodeId) -> PatchGraph {
    let mut nodes = BTreeMap::new();
    nodes.insert(
        node_id,
        PatchNode {
            id: node_id,
            kind: NodeKindId::new("io.audio_out").unwrap(),
            params: BTreeMap::new(),
            bypass: false,
            extra_fields: BTreeMap::new(),
        },
    );
    PatchGraph {
        nodes,
        edges: BTreeMap::new(),
        output_node: node_id,
        extra_fields: BTreeMap::new(),
    }
}

pub(super) fn sample_detailed_report() -> DetailedAcousticReport {
    DetailedAcousticReport {
        core: AcousticReport {
            frame_count: 48_000,
            peak_abs: 0.5,
            peak_dbfs: -6.02,
            rms_abs: 0.14,
            rms_dbfs: -17.08,
            dc_offset_l: 0.0,
            dc_offset_r: 0.0,
            clip_sample_count: 0,
            nan_inf_count: 0,
            band_energies: BandEnergies {
                low_dbfs: -18.0,
                mid_dbfs: -16.0,
                high_dbfs: -20.0,
            },
            approx_lufs: -15.5,
            max_step_delta: 0.1,
        },
        sample_rate_hz: 48_000,
        integrated_lufs: -14.1,
        lufs_gated: true,
        true_peak_abs: 0.52,
        true_peak_dbtp: -5.68,
        clip_ratio: 0.0,
        spectral_bands: SpectralBandProfile {
            sub_bass_dbfs: -24.0,
            bass_dbfs: -18.0,
            low_mid_dbfs: -16.5,
            high_mid_dbfs: -17.5,
            presence_dbfs: -20.0,
            brilliance_dbfs: -25.0,
        },
        acoustic_features: None,
    }
}
