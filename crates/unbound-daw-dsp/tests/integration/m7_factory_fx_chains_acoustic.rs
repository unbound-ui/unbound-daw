use std::collections::BTreeMap;
use std::f64::consts::TAU;
use std::sync::Arc;

use unbound_daw_core::arrangement::MAX_MASTERING_TRUE_PEAK_CEILING_DBTP;
use unbound_daw_core::id::{BusId, ClipId, NoteId, PatchEdgeId, PatchNodeId, TrackId};
use unbound_daw_core::model::{
    BusKind, BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, MixerBus, Pan,
    Project, Track,
};
use unbound_daw_core::patch::{
    NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchEdge, PatchGraph, PatchNode, PortName,
    PortRef,
};
use unbound_daw_core::preset_library::{PresetPayload, build_factory_fx_chain_presets};
use unbound_daw_core::sampler_mastering::MasteringChainSpec;
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, SampleFrame, SampleRate, Tick, TickDuration, TimeSignature, Timebase,
};
use unbound_daw_dsp::{
    DspNodeRegistry, DynamicEqBandConfig, DynamicEqBandKind, DynamicEqConfig, MasteringChainConfig,
    MasteringLimiterConfig, NODE_KIND_OUTPUT, NODE_KIND_SYNTH_LEAD, OfflineRenderer, PORT_AUDIO_IN,
    PORT_AUDIO_OUT, RenderSeed, SidechainCompressorConfig, SidechainSource, analyze_stereo_slices,
    default_mastering_acoustic_policy, render_mastering_offline,
};

fn mk_node(id: u64, kind: &str, params: BTreeMap<ParamKey, ParamValue>) -> PatchNode {
    PatchNode {
        id: PatchNodeId::new(id),
        kind: NodeKindId::new(kind).unwrap(),
        bypass: false,
        params,
        extra_fields: BTreeMap::new(),
    }
}

fn mk_edge(id: u64, from: u64, to: u64) -> PatchEdge {
    PatchEdge {
        id: PatchEdgeId::new(id),
        from: PortRef {
            node_id: PatchNodeId::new(from),
            port: PortName::new(PORT_AUDIO_OUT).unwrap(),
        },
        to: PortRef {
            node_id: PatchNodeId::new(to),
            port: PortName::new(PORT_AUDIO_IN).unwrap(),
        },
        extra_fields: BTreeMap::new(),
    }
}

fn build_broadband_source_track(target: BusTarget) -> Track {
    let mut graph = PatchGraph::new(mk_node(202, NODE_KIND_OUTPUT, BTreeMap::new()));
    graph.nodes.insert(
        PatchNodeId::new(201),
        mk_node(201, NODE_KIND_SYNTH_LEAD, BTreeMap::new()),
    );
    graph
        .edges
        .insert(PatchEdgeId::new(201), mk_edge(201, 201, 202));

    let mut notes = BTreeMap::new();
    for (idx, pitch) in [48_u8, 55, 64, 71].into_iter().enumerate() {
        let note_id = NoteId::new((idx as u64) + 1);
        notes.insert(
            note_id,
            MidiNote {
                id: note_id,
                start_offset: Tick::ZERO,
                duration: TickDuration::new(960 * 2).unwrap(),
                pitch: MidiPitch::new(pitch).unwrap(),
                velocity: MidiVelocity::new(100).unwrap(),
                extra_fields: BTreeMap::new(),
            },
        );
    }

    let clip = MidiClip {
        id: ClipId::new(1),
        name: NonEmptyString::new("BroadbandTestClip").unwrap(),
        start: Tick::ZERO,
        duration: TickDuration::new(960 * 4).unwrap(),
        notes,
        extra_fields: BTreeMap::new(),
    };
    let mut clips = BTreeMap::new();
    clips.insert(clip.id, clip);

    Track {
        id: TrackId::new(1),
        name: NonEmptyString::new("SourceTrack").unwrap(),
        color_index: 0,
        mute: false,
        solo: false,
        gain_db: GainDb::new(-12.0).unwrap(),
        pan: Pan::new(0.0).unwrap(),
        output_target: target,
        sends: BTreeMap::new(),
        record_arm: Default::default(),
        clips,
        audio_clips: BTreeMap::new(),
        patch: graph,
        freeze_state: Default::default(),
        extra_fields: BTreeMap::new(),
    }
}

fn build_fx_test_project(fx_chain: Option<PatchGraph>) -> Project {
    let mut project = Project::new(
        NonEmptyString::new("M7FxAcousticVerify").unwrap(),
        Timebase::new(
            BpmMilli::new(120_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    let target = if let Some(chain) = fx_chain {
        project.buses.insert(
            BusId::new(1),
            MixerBus {
                id: BusId::new(1),
                name: NonEmptyString::new("FxVerifyBus").unwrap(),
                kind: BusKind::Group,
                gain_db: GainDb::new(0.0).unwrap(),
                pan: Pan::new(0.0).unwrap(),
                mute: false,
                solo: false,
                output_target: BusTarget::Master,
                fx_chain: chain,
                extra_fields: BTreeMap::new(),
            },
        );
        BusTarget::Bus(BusId::new(1))
    } else {
        BusTarget::Master
    };

    project
        .tracks
        .insert(TrackId::new(1), build_broadband_source_track(target));
    project.id_allocator.ensure_above(10_000).unwrap();
    project
}

fn synth_broadband_program_f32(sample_rate_hz: f64, frames: usize) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = (i as f64) / sample_rate_hz;
        let beat_phase = (t * 2.0).fract();
        let kick_env = (-beat_phase * 14.0).exp();
        let bass = 0.44 * (TAU * 68.0 * t).sin() * (0.4 + 0.6 * kick_env);
        let pad_l = 0.28 * (TAU * 330.0 * t).sin() + 0.18 * (TAU * 1_120.0 * t).sin();
        let pad_r = 0.28 * (TAU * 331.5 * t + 0.4).sin() + 0.18 * (TAU * 1_118.0 * t + 0.7).sin();
        let shimmer_l = 0.14 * (TAU * 4_400.0 * t).sin() + 0.08 * (TAU * 9_200.0 * t).sin();
        let shimmer_r =
            0.14 * (TAU * 4_412.0 * t + 0.2).sin() + 0.08 * (TAU * 9_180.0 * t + 0.5).sin();
        left.push((bass + pad_l + shimmer_l) as f32);
        right.push((bass + pad_r + shimmer_r) as f32);
    }
    (left, right)
}

fn stereo_rms_delta_f32(a_l: &[f32], a_r: &[f32], b_l: &[f32], b_r: &[f32]) -> f64 {
    let n = a_l.len().min(b_l.len()).min(a_r.len()).min(b_r.len());
    if n == 0 {
        return 0.0;
    }
    let mut sum_sq = 0.0_f64;
    for i in 0..n {
        let dl = f64::from(a_l[i]) - f64::from(b_l[i]);
        let dr = f64::from(a_r[i]) - f64::from(b_r[i]);
        sum_sq += 0.5 * (dl * dl + dr * dr);
    }
    (sum_sq / (n as f64)).sqrt()
}

fn map_mastering_spec_to_dsp_config(
    spec: &MasteringChainSpec,
    sample_rate_hz: f64,
) -> MasteringChainConfig {
    let bands = spec
        .dynamic_eq_bands
        .iter()
        .map(|b| DynamicEqBandConfig {
            enabled: b.enabled,
            kind: DynamicEqBandKind::Bell,
            freq_hz: b.frequency_hz,
            q: b.q,
            static_gain_db: b.static_gain_db,
            dynamic_threshold_db: b.dynamic_threshold_db,
            max_dynamic_gain_db: b.max_dynamic_gain_db,
            attack_ms: b.attack_ms,
            release_ms: b.release_ms,
        })
        .collect();

    MasteringChainConfig {
        sample_rate_hz,
        compressor: SidechainCompressorConfig {
            enabled: true,
            sidechain_source: SidechainSource::Internal,
            threshold_db: -18.0,
            ratio: 2.2,
            attack_ms: 15.0,
            release_ms: 120.0,
            knee_db: 4.0,
            makeup_gain_db: 0.5,
            dry_wet: 0.65,
            sidechain_hpf_hz: 60.0,
            smoothing_tau_ms: 8.0,
        },
        dynamic_eq: DynamicEqConfig {
            enabled: true,
            bands,
            output_gain_db: 0.0,
            dry_wet: 1.0,
            smoothing_tau_ms: 10.0,
        },
        limiter: MasteringLimiterConfig {
            enabled: true,
            drive_db: spec.saturation_drive_db.clamp(0.0, 24.0),
            ceiling_dbtp: spec
                .limiter
                .true_peak_ceiling_dbtp
                .min(MAX_MASTERING_TRUE_PEAK_CEILING_DBTP),
            release_ms: spec.limiter.release_ms.clamp(10.0, 1000.0),
            tape_warmth: (spec.saturation_drive_db / 12.0).clamp(0.0, 1.0),
            dc_block_enabled: true,
            smoothing_tau_ms: 8.0,
        },
    }
}

#[test]
fn all_factory_fx_chain_presets_render_cleanly_with_measurable_acoustic_transformation() {
    let presets = build_factory_fx_chain_presets().unwrap();
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(777);
    let end = SampleFrame::new(24_000);

    let dry_project = Arc::new(build_fx_test_project(None));
    let dry_buf =
        OfflineRenderer::render_buffer(&dry_project, sr, seed, SampleFrame::ZERO, end, &registry)
            .unwrap();
    let dry_report = analyze_stereo_slices(&dry_buf.left, &dry_buf.right, sr);
    assert_eq!(dry_report.nan_inf_count, 0);
    assert!(dry_report.peak_abs > 0.02);

    let mut fx_checked = 0usize;
    for preset in &presets {
        let PresetPayload::SynthPatch(payload) = &preset.payload else {
            continue;
        };
        let preset_id = preset.metadata.id.as_str();
        let project = Arc::new(build_fx_test_project(Some(payload.patch.clone())));
        let wet_buf =
            OfflineRenderer::render_buffer(&project, sr, seed, SampleFrame::ZERO, end, &registry)
                .unwrap_or_else(|err| panic!("fx preset {preset_id} failed to render: {err:?}"));
        let report = analyze_stereo_slices(&wet_buf.left, &wet_buf.right, sr);

        assert_eq!(
            report.nan_inf_count, 0,
            "fx preset {preset_id} produced NaN/Inf"
        );
        assert!(
            report.dc_offset_l.abs() < 0.01 && report.dc_offset_r.abs() < 0.01,
            "fx preset {preset_id} exceeded DC offset limit: L={}, R={}",
            report.dc_offset_l,
            report.dc_offset_r
        );
        assert!(
            report.peak_abs > 1e-4,
            "fx preset {preset_id} rendered silent output"
        );
        assert!(
            report.peak_abs <= 1.0,
            "fx preset {preset_id} clipped output: peak_abs={}",
            report.peak_abs
        );

        let delta =
            stereo_rms_delta_f32(&dry_buf.left, &dry_buf.right, &wet_buf.left, &wet_buf.right);
        assert!(
            delta > 1e-4,
            "fx preset {preset_id} produced no measurable acoustic transformation: delta={delta}"
        );
        fx_checked += 1;
    }

    assert_eq!(fx_checked, 31);
}

#[test]
fn all_factory_mastering_presets_meet_strict_true_peak_ceiling_and_acoustic_gate() {
    let presets = build_factory_fx_chain_presets().unwrap();
    let sr_hz = 48_000.0;
    let (in_l, in_r) = synth_broadband_program_f32(sr_hz, 24_000);
    let policy = default_mastering_acoustic_policy();

    let mut mastering_checked = 0usize;
    for preset in &presets {
        let PresetPayload::MasteringChain(payload) = &preset.payload else {
            continue;
        };
        let preset_id = preset.metadata.id.as_str();
        let dsp_config = map_mastering_spec_to_dsp_config(&payload.chain, sr_hz);
        dsp_config
            .validate()
            .unwrap_or_else(|err| panic!("mastering preset {preset_id} invalid config: {err:?}"));

        let rendered = render_mastering_offline(&dsp_config, &[], &[], &in_l, &in_r, None, &policy)
            .unwrap_or_else(|err| {
                panic!("mastering preset {preset_id} failed offline render: {err:?}")
            });

        assert_eq!(
            rendered.acoustic_report.core.nan_inf_count, 0,
            "mastering preset {preset_id} produced NaN/Inf"
        );
        assert!(
            rendered.acoustic_report.core.dc_offset_l.abs() < 0.01
                && rendered.acoustic_report.core.dc_offset_r.abs() < 0.01,
            "mastering preset {preset_id} produced excessive DC offset"
        );
        assert!(
            rendered.acoustic_report.true_peak_dbtp <= MAX_MASTERING_TRUE_PEAK_CEILING_DBTP,
            "mastering preset {preset_id} exceeded -1.0 dBTP ceiling: {:.3} dBTP",
            rendered.acoustic_report.true_peak_dbtp
        );
        assert!(
            rendered.acoustic_report.true_peak_dbtp <= dsp_config.limiter.ceiling_dbtp,
            "mastering preset {preset_id} exceeded configured ceiling {:.3} dBTP: actual {:.3} dBTP",
            dsp_config.limiter.ceiling_dbtp,
            rendered.acoustic_report.true_peak_dbtp
        );
        assert!(
            rendered.gate_verdict.passed(),
            "mastering preset {preset_id} failed acoustic gate: {:?}",
            rendered.gate_verdict.findings
        );

        let delta = stereo_rms_delta_f32(&in_l, &in_r, &rendered.left, &rendered.right);
        assert!(
            delta > 1e-4,
            "mastering preset {preset_id} produced no measurable acoustic transformation: delta={delta}"
        );
        mastering_checked += 1;
    }

    assert_eq!(mastering_checked, 15);
}
