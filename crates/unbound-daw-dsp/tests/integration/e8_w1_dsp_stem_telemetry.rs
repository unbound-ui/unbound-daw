use std::collections::BTreeMap;
use std::f64::consts::TAU;
use std::sync::Arc;

use unbound_daw_core::freeze::{FreezeAssetMeta, StemTelemetryReport, TrackFreezeState};
use unbound_daw_core::id::{AudioAssetId, ClipId, NoteId, PatchEdgeId, PatchNodeId, TrackId};
use unbound_daw_core::midi_record::TrackRecordArm;
use unbound_daw_core::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::patch::{
    NodeKindId, NonEmptyString, PatchEdge, PatchGraph, PatchNode, PortName, PortRef,
};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, SampleFrame, SampleRate, Tick, TickDuration, TimeSignature, Timebase,
};
use unbound_daw_dsp::{
    AudioAssetStore, DspError, DspNodeRegistry, NODE_KIND_FX_COMPRESSOR,
    NODE_KIND_FX_PARAMETRIC_EQ, NODE_KIND_FX_REVERB, NODE_KIND_FX_SOFT_LIMITER,
    NODE_KIND_FX_STEREO_CHORUS, NODE_KIND_FX_STEREO_DELAY, NODE_KIND_FX_STEREO_IMAGER,
    NODE_KIND_FX_SVF_FILTER, NODE_KIND_OUTPUT, NODE_KIND_SYNTH_PAD, NODE_KIND_SYNTH_POLY,
    PORT_AUDIO_IN, PORT_AUDIO_OUT, RenderSeed, SILENCE_DBFS, STEM_CPU_SAVING_RATIO_MAX,
    analyze_project_stems, analyze_track_stem, count_active_dsp_nodes,
    estimate_track_cpu_saving_ratio, node_kind_cpu_weight, render_and_analyze_project_stems,
    sort_stem_freeze_recommendations,
};

fn make_node(id: u64, kind: &str, bypass: bool) -> PatchNode {
    PatchNode {
        id: PatchNodeId::new(id),
        kind: NodeKindId::new(kind).unwrap(),
        bypass,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    }
}

fn make_edge(id: u64, from_node: u64, to_node: u64) -> PatchEdge {
    PatchEdge {
        id: PatchEdgeId::new(id),
        from: PortRef {
            node_id: PatchNodeId::new(from_node),
            port: PortName::new(PORT_AUDIO_OUT).unwrap(),
        },
        to: PortRef {
            node_id: PatchNodeId::new(to_node),
            port: PortName::new(PORT_AUDIO_IN).unwrap(),
        },
        extra_fields: BTreeMap::new(),
    }
}

fn build_chain_patch(kinds: &[(&str, bool)]) -> PatchGraph {
    let output_id = (kinds.len() as u64) + 1;
    let mut graph = PatchGraph::new(make_node(output_id, NODE_KIND_OUTPUT, false));
    for (idx, &(kind, bypass)) in kinds.iter().enumerate() {
        let node_id = (idx as u64) + 1;
        graph
            .nodes
            .insert(PatchNodeId::new(node_id), make_node(node_id, kind, bypass));
        let next_id = if idx + 1 < kinds.len() {
            node_id + 1
        } else {
            output_id
        };
        graph.edges.insert(
            PatchEdgeId::new(node_id),
            make_edge(node_id, node_id, next_id),
        );
    }
    graph
}

fn build_track(
    id: u64,
    name: &str,
    kinds: &[(&str, bool)],
    freeze_state: TrackFreezeState,
) -> Track {
    Track {
        id: TrackId::new(id),
        name: NonEmptyString::new(name).unwrap(),
        mute: false,
        solo: false,
        gain_db: GainDb::new(0.0).unwrap(),
        pan: Pan::new(0.0).unwrap(),
        color_index: 0,
        output_target: BusTarget::Master,
        sends: BTreeMap::new(),
        record_arm: TrackRecordArm::default(),
        patch: build_chain_patch(kinds),
        clips: BTreeMap::new(),
        audio_clips: BTreeMap::new(),
        freeze_state,
        extra_fields: BTreeMap::new(),
    }
}

fn add_quarter_note_clip(track: &mut Track, clip_id: u64, note_id: u64, pitch: u8) {
    let mut notes = BTreeMap::new();
    notes.insert(
        NoteId::new(note_id),
        MidiNote {
            id: NoteId::new(note_id),
            start_offset: Tick::new(0),
            duration: TickDuration::new(960).unwrap(),
            pitch: MidiPitch::new(pitch).unwrap(),
            velocity: MidiVelocity::new(100).unwrap(),
            extra_fields: BTreeMap::new(),
        },
    );
    track.clips.insert(
        ClipId::new(clip_id),
        MidiClip {
            id: ClipId::new(clip_id),
            name: NonEmptyString::new("Clip 1").unwrap(),
            start: Tick::new(0),
            duration: TickDuration::new(1920).unwrap(),
            notes,
            extra_fields: BTreeMap::new(),
        },
    );
}

fn frozen_state(asset_id: u64) -> TrackFreezeState {
    TrackFreezeState::Frozen(FreezeAssetMeta {
        asset_id: AudioAssetId::new(asset_id),
        sha256_hex: "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef".to_owned(),
        sample_rate: 48_000,
        channels: 2,
        frame_count: 96_000,
        tail_frames: 4_800,
        source_revision: 1,
    })
}

fn assert_reports_bit_identical(lhs: &StemTelemetryReport, rhs: &StemTelemetryReport) {
    assert_eq!(lhs.track_id, rhs.track_id);
    assert_eq!(lhs.rms_dbfs.to_bits(), rhs.rms_dbfs.to_bits());
    assert_eq!(lhs.lufs_integrated.to_bits(), rhs.lufs_integrated.to_bits());
    assert_eq!(lhs.true_peak_dbtp.to_bits(), rhs.true_peak_dbtp.to_bits());
    assert_eq!(lhs.active_dsp_nodes, rhs.active_dsp_nodes);
    assert_eq!(
        lhs.estimated_cpu_saving_ratio.to_bits(),
        rhs.estimated_cpu_saving_ratio.to_bits()
    );
    assert_eq!(lhs.freeze_recommended, rhs.freeze_recommended);
}

#[test]
fn silence_track_reports_silence_floor_and_no_freeze_recommendation() {
    let sr = SampleRate::new(48_000).unwrap();
    let track = build_track(1, "Empty Track", &[], TrackFreezeState::Unfrozen);

    let empty_rep = analyze_track_stem(&track, &[], &[], sr);
    assert_eq!(empty_rep.track_id, TrackId::new(1));
    assert_eq!(empty_rep.rms_dbfs, SILENCE_DBFS as f32);
    assert_eq!(empty_rep.lufs_integrated, SILENCE_DBFS as f32);
    assert_eq!(empty_rep.true_peak_dbtp, SILENCE_DBFS as f32);
    assert_eq!(empty_rep.active_dsp_nodes, 0);
    assert_eq!(empty_rep.estimated_cpu_saving_ratio, 0.0);
    assert!(!empty_rep.freeze_recommended);

    let zeros = vec![0.0_f32; 48_000];
    let zero_rep = analyze_track_stem(&track, &zeros, &zeros, sr);
    assert_eq!(zero_rep.rms_dbfs, SILENCE_DBFS as f32);
    assert_eq!(zero_rep.lufs_integrated, SILENCE_DBFS as f32);
    assert_eq!(zero_rep.true_peak_dbtp, SILENCE_DBFS as f32);
    assert_eq!(zero_rep.active_dsp_nodes, 0);
    assert_eq!(zero_rep.estimated_cpu_saving_ratio, 0.0);
    assert!(!zero_rep.freeze_recommended);
}

#[test]
fn calibrated_sine_signal_matches_rms_lufs_and_true_peak_targets() {
    let sr = SampleRate::new(48_000).unwrap();
    let frames = 96_000;
    let peak_db = -18.0_f64;
    let amp = 10.0_f64.powf(peak_db / 20.0);
    let mut sine = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = (i as f64) / 48_000.0;
        sine.push((amp * (TAU * 1000.0 * t).sin()) as f32);
    }

    let track = build_track(
        2,
        "Ref Sine",
        &[(NODE_KIND_FX_SVF_FILTER, false)],
        TrackFreezeState::Unfrozen,
    );
    let report = analyze_track_stem(&track, &sine, &sine, sr);
    assert_eq!(report.track_id, TrackId::new(2));
    assert!(
        (report.rms_dbfs - (-21.01)).abs() <= 0.15,
        "unexpected rms_dbfs: {}",
        report.rms_dbfs
    );
    assert!(
        (report.lufs_integrated - (-18.04)).abs() <= 0.3,
        "unexpected lufs_integrated: {}",
        report.lufs_integrated
    );
    assert!(
        (report.true_peak_dbtp - (-18.0)).abs() <= 0.3,
        "unexpected true_peak_dbtp: {}",
        report.true_peak_dbtp
    );
    assert_eq!(report.active_dsp_nodes, 1);
    assert!(report.estimated_cpu_saving_ratio > 0.0 && report.estimated_cpu_saving_ratio < 0.35);
    assert!(!report.freeze_recommended);

    let mut isp = Vec::with_capacity(4096);
    let phase_offset = std::f64::consts::FRAC_PI_4;
    for i in 0..4096 {
        let sample = (std::f64::consts::FRAC_PI_2 * (i as f64) + phase_offset).sin() as f32;
        isp.push(sample * 0.5);
    }
    let isp_rep = analyze_track_stem(&track, &isp, &isp, sr);
    let sample_peak_dbfs = 20.0 * (0.5 * std::f64::consts::FRAC_1_SQRT_2).log10();
    assert!(
        f64::from(isp_rep.true_peak_dbtp) > sample_peak_dbfs + 1.0,
        "expected 4x oversampled true peak ({}) to exceed sample peak ({})",
        isp_rep.true_peak_dbtp,
        sample_peak_dbfs
    );
}

#[test]
fn heavy_dsp_chain_triggers_freeze_recommendation_and_respects_bypass_and_frozen_bounds() {
    let sr = SampleRate::new(48_000).unwrap();
    let audio = vec![0.1_f32; 4096];

    let light_track = build_track(
        10,
        "Light Track",
        &[
            (NODE_KIND_FX_SVF_FILTER, false),
            (NODE_KIND_FX_STEREO_IMAGER, false),
        ],
        TrackFreezeState::Unfrozen,
    );
    let light_rep = analyze_track_stem(&light_track, &audio, &audio, sr);
    assert_eq!(light_rep.active_dsp_nodes, 2);
    assert!(!light_rep.freeze_recommended);

    let three_light_nodes = build_track(
        11,
        "Three Light Nodes",
        &[
            (NODE_KIND_FX_SVF_FILTER, false),
            (NODE_KIND_FX_STEREO_IMAGER, false),
            (NODE_KIND_FX_SOFT_LIMITER, false),
        ],
        TrackFreezeState::Unfrozen,
    );
    let three_rep = analyze_track_stem(&three_light_nodes, &audio, &audio, sr);
    assert_eq!(three_rep.active_dsp_nodes, 3);
    assert!(three_rep.freeze_recommended);

    let heavy_track = build_track(
        12,
        "Heavy Synth + FX",
        &[
            (NODE_KIND_SYNTH_PAD, false),
            (NODE_KIND_FX_PARAMETRIC_EQ, false),
            (NODE_KIND_FX_COMPRESSOR, false),
            (NODE_KIND_FX_STEREO_CHORUS, false),
            (NODE_KIND_FX_STEREO_DELAY, false),
            (NODE_KIND_FX_REVERB, false),
        ],
        TrackFreezeState::Unfrozen,
    );
    let heavy_rep = analyze_track_stem(&heavy_track, &audio, &audio, sr);
    assert_eq!(heavy_rep.active_dsp_nodes, 6);
    assert!(heavy_rep.estimated_cpu_saving_ratio > light_rep.estimated_cpu_saving_ratio);
    assert!(heavy_rep.estimated_cpu_saving_ratio >= 0.35);
    assert!(heavy_rep.estimated_cpu_saving_ratio <= STEM_CPU_SAVING_RATIO_MAX as f32);
    assert!(heavy_rep.freeze_recommended);

    let bypassed_heavy = build_track(
        13,
        "Bypassed Heavy",
        &[
            (NODE_KIND_SYNTH_PAD, true),
            (NODE_KIND_FX_REVERB, true),
            (NODE_KIND_FX_SVF_FILTER, false),
        ],
        TrackFreezeState::Unfrozen,
    );
    let bypassed_rep = analyze_track_stem(&bypassed_heavy, &audio, &audio, sr);
    assert_eq!(bypassed_rep.active_dsp_nodes, 1);
    assert!(!bypassed_rep.freeze_recommended);

    let frozen_heavy = build_track(
        14,
        "Frozen Heavy",
        &[
            (NODE_KIND_SYNTH_PAD, false),
            (NODE_KIND_FX_COMPRESSOR, false),
            (NODE_KIND_FX_STEREO_DELAY, false),
            (NODE_KIND_FX_REVERB, false),
        ],
        frozen_state(77),
    );
    let frozen_rep = analyze_track_stem(&frozen_heavy, &audio, &audio, sr);
    assert_eq!(count_active_dsp_nodes(&frozen_heavy), 0);
    assert_eq!(estimate_track_cpu_saving_ratio(&frozen_heavy), 0.0);
    assert_eq!(frozen_rep.active_dsp_nodes, 0);
    assert_eq!(frozen_rep.estimated_cpu_saving_ratio, 0.0);
    assert!(!frozen_rep.freeze_recommended);
    assert!(frozen_rep.rms_dbfs > SILENCE_DBFS as f32);

    assert_eq!(node_kind_cpu_weight(NODE_KIND_OUTPUT), 0.0);
    assert!(
        node_kind_cpu_weight(NODE_KIND_SYNTH_PAD) > node_kind_cpu_weight(NODE_KIND_FX_SVF_FILTER)
    );
    assert!(
        node_kind_cpu_weight(NODE_KIND_FX_REVERB)
            > node_kind_cpu_weight(NODE_KIND_FX_STEREO_IMAGER)
    );

    let extreme_kinds: Vec<(&str, bool)> = (0..40).map(|_| (NODE_KIND_FX_REVERB, false)).collect();
    let extreme_track = build_track(15, "Extreme", &extreme_kinds, TrackFreezeState::Unfrozen);
    let extreme_ratio = estimate_track_cpu_saving_ratio(&extreme_track);
    assert_eq!(extreme_ratio, STEM_CPU_SAVING_RATIO_MAX as f32);
}

#[test]
fn project_batch_analysis_and_offline_render_are_deterministic() {
    let sr = SampleRate::new(48_000).unwrap();
    let registry = DspNodeRegistry::new();
    let assets = AudioAssetStore::new();
    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let mut project = Project::new(
        NonEmptyString::new("Stem Telemetry Project").unwrap(),
        timebase,
    );

    let mut t1 = build_track(
        1,
        "Lead",
        &[
            (NODE_KIND_SYNTH_POLY, false),
            (NODE_KIND_FX_STEREO_DELAY, false),
            (NODE_KIND_FX_REVERB, false),
        ],
        TrackFreezeState::Unfrozen,
    );
    add_quarter_note_clip(&mut t1, 101, 1001, 60);

    let mut t2 = build_track(
        2,
        "Frozen Pad",
        &[
            (NODE_KIND_SYNTH_PAD, false),
            (NODE_KIND_FX_REVERB, false),
            (NODE_KIND_FX_COMPRESSOR, false),
        ],
        frozen_state(202),
    );
    add_quarter_note_clip(&mut t2, 102, 1002, 64);

    let t3 = build_track(3, "Silent Utility", &[], TrackFreezeState::Unfrozen);

    project.tracks.insert(t1.id, t1);
    project.tracks.insert(t2.id, t2);
    project.tracks.insert(t3.id, t3);
    project.id_allocator.ensure_above(2000).unwrap();

    let mut stems = BTreeMap::new();
    stems.insert(
        TrackId::new(1),
        (vec![0.25_f32; 4096], vec![0.25_f32; 4096]),
    );
    stems.insert(
        TrackId::new(2),
        (vec![0.125_f32; 4096], vec![0.125_f32; 4096]),
    );

    let batch_a = analyze_project_stems(&project, &stems, sr);
    let batch_b = analyze_project_stems(&project, &stems, sr);
    assert_eq!(batch_a.len(), 3);
    assert_eq!(batch_a[0].track_id, TrackId::new(1));
    assert_eq!(batch_a[1].track_id, TrackId::new(2));
    assert_eq!(batch_a[2].track_id, TrackId::new(3));
    assert!(batch_a[0].freeze_recommended);
    assert!(!batch_a[1].freeze_recommended);
    assert_eq!(batch_a[1].estimated_cpu_saving_ratio, 0.0);
    assert_eq!(batch_a[2].rms_dbfs, SILENCE_DBFS as f32);

    for (a, b) in batch_a.iter().zip(batch_b.iter()) {
        assert_reports_bit_identical(a, b);
    }

    let mut ranked = batch_a.clone();
    sort_stem_freeze_recommendations(&mut ranked);
    assert_eq!(ranked[0].track_id, TrackId::new(1));

    let project_arc = Arc::new(project);
    let seed = RenderSeed::new(42);
    let start = SampleFrame::new(0);
    let end = SampleFrame::new(24_000);

    let rendered_a =
        render_and_analyze_project_stems(&project_arc, sr, seed, start, end, &registry, &assets)
            .unwrap();
    let rendered_b =
        render_and_analyze_project_stems(&project_arc, sr, seed, start, end, &registry, &assets)
            .unwrap();
    assert_eq!(rendered_a.len(), 3);
    assert!(rendered_a[0].rms_dbfs > SILENCE_DBFS as f32);
    assert!(rendered_a[0].true_peak_dbtp > SILENCE_DBFS as f32);
    assert!(rendered_a[0].freeze_recommended);
    assert_eq!(rendered_a[1].active_dsp_nodes, 0);
    assert_eq!(rendered_a[1].estimated_cpu_saving_ratio, 0.0);
    assert!(!rendered_a[1].freeze_recommended);
    assert_eq!(rendered_a[2].rms_dbfs, SILENCE_DBFS as f32);

    for (a, b) in rendered_a.iter().zip(rendered_b.iter()) {
        assert_reports_bit_identical(a, b);
    }

    let invalid = render_and_analyze_project_stems(
        &project_arc,
        sr,
        seed,
        SampleFrame::new(100),
        SampleFrame::new(100),
        &registry,
        &assets,
    );
    assert!(matches!(invalid, Err(DspError::InvalidRenderRange { .. })));
}
