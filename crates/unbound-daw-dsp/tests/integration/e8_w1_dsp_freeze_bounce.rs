use std::collections::BTreeMap;
use std::io::Cursor;
use std::sync::Arc;

use hound::{SampleFormat, WavReader};
use unbound_daw_core::freeze::{BounceInPlaceOptions, BounceTargetMode};
use unbound_daw_core::id::{AudioAssetId, PatchNodeId, TrackId};
use unbound_daw_core::model::{
    BusTarget, GainDb, MidiClip, MidiNote, MidiPitch, MidiVelocity, Pan, Project, Track,
};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, ParamKey, ParamValue, PatchEdge, PatchGraph, PatchNode, PortName,
    PortRef,
};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, RoundingMode, SampleRate, Tick, TickDuration, TimeSignature, Timebase,
};
use unbound_daw_core::{NonEmptyString, TrackRecordArm};
use unbound_daw_dsp::{
    AudioAssetStore, BounceRenderConfig, DEFAULT_FREEZE_RENDER_SEED, DspNodeRegistry,
    FREEZE_DEFAULT_SAMPLE_RATE_HZ, FREEZE_STEREO_CHANNELS, FreezeRenderConfig, FreezeRenderError,
    GateVerdictStatus, NODE_KIND_FX_REVERB, NODE_KIND_OUTPUT, NODE_KIND_SYNTH_LEAD, PORT_AUDIO_IN,
    PORT_AUDIO_OUT, TrackFreezeRenderer, build_demo_project, compute_wav_sha256_hex,
    default_freeze_sample_rate, render_bounce_in_place, render_track_freeze,
};

fn ne(value: &str) -> NonEmptyString {
    NonEmptyString::new(value).unwrap()
}

fn pkey(value: &str) -> ParamKey {
    ParamKey::new(value).unwrap()
}

fn pfloat(value: f64) -> ParamValue {
    ParamValue::Float(FiniteF64::new(value).unwrap())
}

fn port_ref(node_id: PatchNodeId, port: &str) -> PortRef {
    PortRef {
        node_id,
        port: PortName::new(port).unwrap(),
    }
}

fn build_reverb_lead_project(with_note: bool, with_reverb: bool) -> (Arc<Project>, TrackId) {
    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let mut project = Project::new(ne("FreezeBounceTest"), timebase);
    let track_id = project.id_allocator.allocate_track().unwrap();

    let synth_id = project.id_allocator.allocate_patch_node().unwrap();
    let out_id = project.id_allocator.allocate_patch_node().unwrap();
    let mut nodes = BTreeMap::new();
    let mut synth_params = BTreeMap::new();
    synth_params.insert(pkey("release_ms"), pfloat(60.0));
    nodes.insert(
        synth_id,
        PatchNode {
            id: synth_id,
            kind: NodeKindId::new(NODE_KIND_SYNTH_LEAD).unwrap(),
            params: synth_params,
            bypass: false,
            extra_fields: BTreeMap::new(),
        },
    );
    let mut out_params = BTreeMap::new();
    out_params.insert(pkey("gain_db"), pfloat(-6.0));
    nodes.insert(
        out_id,
        PatchNode {
            id: out_id,
            kind: NodeKindId::new(NODE_KIND_OUTPUT).unwrap(),
            params: out_params,
            bypass: false,
            extra_fields: BTreeMap::new(),
        },
    );

    let mut edges = BTreeMap::new();
    if with_reverb {
        let rev_id = project.id_allocator.allocate_patch_node().unwrap();
        let edge_1 = project.id_allocator.allocate_patch_edge().unwrap();
        let edge_2 = project.id_allocator.allocate_patch_edge().unwrap();
        let mut rev_params = BTreeMap::new();
        rev_params.insert(pkey("room_size"), pfloat(0.88));
        rev_params.insert(pkey("damping"), pfloat(0.35));
        nodes.insert(
            rev_id,
            PatchNode {
                id: rev_id,
                kind: NodeKindId::new(NODE_KIND_FX_REVERB).unwrap(),
                params: rev_params,
                bypass: false,
                extra_fields: BTreeMap::new(),
            },
        );
        edges.insert(
            edge_1,
            PatchEdge {
                id: edge_1,
                from: port_ref(synth_id, PORT_AUDIO_OUT),
                to: port_ref(rev_id, PORT_AUDIO_IN),
                extra_fields: BTreeMap::new(),
            },
        );
        edges.insert(
            edge_2,
            PatchEdge {
                id: edge_2,
                from: port_ref(rev_id, PORT_AUDIO_OUT),
                to: port_ref(out_id, PORT_AUDIO_IN),
                extra_fields: BTreeMap::new(),
            },
        );
    } else {
        let edge_1 = project.id_allocator.allocate_patch_edge().unwrap();
        edges.insert(
            edge_1,
            PatchEdge {
                id: edge_1,
                from: port_ref(synth_id, PORT_AUDIO_OUT),
                to: port_ref(out_id, PORT_AUDIO_IN),
                extra_fields: BTreeMap::new(),
            },
        );
    }

    let mut clips = BTreeMap::new();
    if with_note {
        let note_id = project.id_allocator.allocate_note().unwrap();
        let clip_id = project.id_allocator.allocate_clip().unwrap();
        let mut notes = BTreeMap::new();
        notes.insert(
            note_id,
            MidiNote {
                id: note_id,
                start_offset: Tick::new(0),
                duration: TickDuration::new(960).unwrap(),
                pitch: MidiPitch::new(60).unwrap(),
                velocity: MidiVelocity::new(100).unwrap(),
                extra_fields: BTreeMap::new(),
            },
        );
        clips.insert(
            clip_id,
            MidiClip {
                id: clip_id,
                name: ne("LeadClip"),
                start: Tick::new(0),
                duration: TickDuration::new(960).unwrap(),
                notes,
                extra_fields: BTreeMap::new(),
            },
        );
    }

    let track = Track {
        id: track_id,
        name: ne("Lead"),
        mute: false,
        solo: false,
        gain_db: GainDb::new(-6.0).unwrap(),
        pan: Pan::new(0.25).unwrap(),
        color_index: 1,
        output_target: BusTarget::Master,
        sends: BTreeMap::new(),
        record_arm: TrackRecordArm::default(),
        freeze_state: Default::default(),
        patch: PatchGraph {
            nodes,
            edges,
            output_node: out_id,
            extra_fields: BTreeMap::new(),
        },
        clips,
        audio_clips: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    };
    project.tracks.insert(track_id, track);
    (Arc::new(project), track_id)
}

#[test]
fn track_freeze_is_byte_exact_repeatable_and_pre_fader_isolated() {
    let (project, track_id) = build_reverb_lead_project(true, true);
    let registry = DspNodeRegistry::new();
    let assets = AudioAssetStore::new();
    let config = FreezeRenderConfig::new(AudioAssetId::new(42));

    let out_a = TrackFreezeRenderer::render_freeze(&project, track_id, &config, &registry, &assets)
        .unwrap();
    let out_b = render_track_freeze(&project, track_id, &config, &registry, &assets).unwrap();

    assert_eq!(out_a.wav_bytes, out_b.wav_bytes);
    assert_eq!(out_a.asset_meta.sha256_hex, out_b.asset_meta.sha256_hex);
    assert_eq!(out_a.asset_meta.sha256_hex.len(), 64);
    assert!(
        out_a
            .asset_meta
            .sha256_hex
            .chars()
            .all(|c| c.is_ascii_digit() || ('a'..='f').contains(&c))
    );
    assert_eq!(
        out_a.asset_meta.sha256_hex,
        compute_wav_sha256_hex(&out_a.wav_bytes)
    );
    assert_eq!(out_a.asset_meta.sample_rate, FREEZE_DEFAULT_SAMPLE_RATE_HZ);
    assert_eq!(out_a.asset_meta.channels, FREEZE_STEREO_CHANNELS);
    assert_eq!(out_a.asset_meta.frame_count, out_a.left.len() as u64);
    assert!(out_a.asset_meta.tail_frames > 0);
    assert!(out_a.asset_meta.tail_frames <= out_a.asset_meta.frame_count);
    assert_eq!(out_a.acoustic_summary.nan_inf_count, 0);
    assert_eq!(out_a.acoustic_summary.clip_sample_count, 0);
    assert_eq!(out_a.acoustic_summary.gate_status, GateVerdictStatus::Pass);

    let mut reader = WavReader::new(Cursor::new(&out_a.wav_bytes)).unwrap();
    let spec = reader.spec();
    assert_eq!(spec.channels, 2);
    assert_eq!(spec.sample_rate, 48_000);
    assert_eq!(spec.bits_per_sample, 32);
    assert_eq!(spec.sample_format, SampleFormat::Float);
    let samples: Vec<f32> = reader.samples::<f32>().map(|s| s.unwrap()).collect();
    assert_eq!(samples.len(), out_a.left.len() * 2);

    let mut mutated = (*project).clone();
    let track = mutated.tracks.get_mut(&track_id).unwrap();
    track.gain_db = GainDb::new(-24.0).unwrap();
    track.pan = Pan::new(-0.9).unwrap();
    track.mute = true;
    let mutated_arc = Arc::new(mutated);

    let out_c = render_track_freeze(&mutated_arc, track_id, &config, &registry, &assets).unwrap();
    assert_eq!(out_a.asset_meta.sha256_hex, out_c.asset_meta.sha256_hex);
    assert_eq!(out_a.wav_bytes, out_c.wav_bytes);
}

#[test]
fn tail_capture_exact_cap_early_truncation_and_zero_tail_behave_precisely() {
    let (project_rev, track_id) = build_reverb_lead_project(true, true);
    let registry = DspNodeRegistry::new();
    let assets = AudioAssetStore::new();

    let mut cfg_zero = FreezeRenderConfig::new(AudioAssetId::new(1));
    cfg_zero.tail_seconds = 0.0;
    let out_zero =
        render_track_freeze(&project_rev, track_id, &cfg_zero, &registry, &assets).unwrap();
    assert_eq!(out_zero.asset_meta.tail_frames, 0);
    let content_frames = out_zero.asset_meta.frame_count;

    let mut cfg_short = FreezeRenderConfig::new(AudioAssetId::new(2));
    cfg_short.tail_seconds = 0.25;
    let out_short =
        render_track_freeze(&project_rev, track_id, &cfg_short, &registry, &assets).unwrap();
    let expected_short_tail = (0.25_f64 * 48_000.0).ceil() as u64;
    assert_eq!(out_short.asset_meta.tail_frames, expected_short_tail);
    assert_eq!(
        out_short.asset_meta.frame_count,
        content_frames + expected_short_tail
    );
    assert_eq!(*out_short.left.last().unwrap(), 0.0);
    assert_eq!(*out_short.right.last().unwrap(), 0.0);

    let (project_dry, dry_track_id) = build_reverb_lead_project(true, false);
    let mut cfg_long = FreezeRenderConfig::new(AudioAssetId::new(3));
    cfg_long.tail_seconds = 4.0;
    let out_dry =
        render_track_freeze(&project_dry, dry_track_id, &cfg_long, &registry, &assets).unwrap();
    let max_long_tail = (4.0_f64 * 48_000.0).ceil() as u64;
    assert!(out_dry.asset_meta.tail_frames < max_long_tail);
    assert_eq!(*out_dry.left.last().unwrap(), 0.0);
    assert_eq!(*out_dry.right.last().unwrap(), 0.0);
}

#[test]
fn bounce_in_place_range_normalization_and_repeatability() {
    let project = build_demo_project().unwrap();
    let registry = DspNodeRegistry::new();
    let assets = AudioAssetStore::new();
    let track_id = *project.tracks.keys().next().unwrap();

    let options = BounceInPlaceOptions {
        track_id,
        range_ticks: Some((0, 1_920)),
        tail_seconds: 0.2,
        target_mode: BounceTargetMode::NewAudioTrackMuteSource,
        normalize_peak_dbfs: Some(-3.0),
    };
    let config = BounceRenderConfig {
        sample_rate: default_freeze_sample_rate(),
        seed: DEFAULT_FREEZE_RENDER_SEED,
        asset_id: AudioAssetId::new(77),
        ..BounceRenderConfig::new(AudioAssetId::new(77))
    };

    let res_a = TrackFreezeRenderer::render_bounce(&project, &options, &config, &registry, &assets)
        .unwrap();
    let res_b = render_bounce_in_place(&project, &options, &config, &registry, &assets).unwrap();

    assert_eq!(res_a.wav_bytes, res_b.wav_bytes);
    assert_eq!(res_a.asset_meta.sha256_hex, res_b.asset_meta.sha256_hex);
    assert_eq!(res_a.start_frame, 0);

    let expected_content = project
        .timebase
        .tick_to_sample(
            Tick::new(1_920),
            SampleRate::new(48_000).unwrap(),
            RoundingMode::Ceil,
        )
        .unwrap()
        .get();
    assert_eq!(res_a.content_frames, expected_content);
    assert_eq!(
        res_a.asset_meta.frame_count,
        res_a.content_frames + res_a.tail_frames
    );
    assert!((res_a.acoustic_summary.sample_peak_dbfs - (-3.0)).abs() < 0.05);
    assert!(res_a.applied_gain_linear > 0.0);
    assert_eq!(res_a.acoustic_summary.nan_inf_count, 0);
    assert_eq!(res_a.acoustic_summary.clip_sample_count, 0);
    assert_eq!(res_a.acoustic_summary.gate_status, GateVerdictStatus::Pass);
}

#[test]
fn empty_and_silent_track_boundary_and_validation_errors() {
    let (empty_project, empty_track_id) = build_reverb_lead_project(false, false);
    let registry = DspNodeRegistry::new();
    let assets = AudioAssetStore::new();

    let freeze_cfg = FreezeRenderConfig::new(AudioAssetId::new(90));
    let frozen_a = render_track_freeze(
        &empty_project,
        empty_track_id,
        &freeze_cfg,
        &registry,
        &assets,
    )
    .unwrap();
    let frozen_b = render_track_freeze(
        &empty_project,
        empty_track_id,
        &freeze_cfg,
        &registry,
        &assets,
    )
    .unwrap();

    assert!(frozen_a.asset_meta.frame_count > 0);
    assert_eq!(frozen_a.asset_meta.tail_frames, 0);
    assert!(frozen_a.left.iter().all(|&s| s == 0.0));
    assert!(frozen_a.right.iter().all(|&s| s == 0.0));
    assert_eq!(
        frozen_a.asset_meta.sha256_hex,
        frozen_b.asset_meta.sha256_hex
    );
    assert_eq!(frozen_a.acoustic_summary.nan_inf_count, 0);
    assert_eq!(frozen_a.acoustic_summary.clip_sample_count, 0);
    assert_eq!(
        frozen_a.acoustic_summary.gate_status,
        GateVerdictStatus::Pass
    );

    let bounce_opts = BounceInPlaceOptions {
        track_id: empty_track_id,
        range_ticks: None,
        tail_seconds: 0.5,
        target_mode: BounceTargetMode::ReplaceClipsInPlace,
        normalize_peak_dbfs: Some(-3.0),
    };
    let bounce_cfg = BounceRenderConfig::new(AudioAssetId::new(91));
    let bounced = render_bounce_in_place(
        &empty_project,
        &bounce_opts,
        &bounce_cfg,
        &registry,
        &assets,
    )
    .unwrap();
    assert_eq!(bounced.applied_gain_linear, 1.0);
    assert!(bounced.left.iter().all(|&s| s == 0.0));
    assert!(bounced.right.iter().all(|&s| s == 0.0));

    let missing_err = render_track_freeze(
        &empty_project,
        TrackId::new(999),
        &freeze_cfg,
        &registry,
        &assets,
    );
    assert!(matches!(
        missing_err,
        Err(FreezeRenderError::TrackNotFound { .. })
    ));

    let bad_tail = BounceInPlaceOptions {
        tail_seconds: 35.0,
        ..bounce_opts.clone()
    };
    assert!(matches!(
        render_bounce_in_place(&empty_project, &bad_tail, &bounce_cfg, &registry, &assets),
        Err(FreezeRenderError::InvalidTailSeconds { .. })
    ));

    let bad_range = BounceInPlaceOptions {
        range_ticks: Some((960, 960)),
        ..bounce_opts.clone()
    };
    assert!(matches!(
        render_bounce_in_place(&empty_project, &bad_range, &bounce_cfg, &registry, &assets),
        Err(FreezeRenderError::InvalidRangeTicks { .. })
    ));

    let bad_norm = BounceInPlaceOptions {
        normalize_peak_dbfs: Some(1.0),
        ..bounce_opts
    };
    assert!(matches!(
        render_bounce_in_place(&empty_project, &bad_norm, &bounce_cfg, &registry, &assets),
        Err(FreezeRenderError::InvalidNormalizePeakDbfs { .. })
    ));

    let (loud_project, loud_track_id) = build_reverb_lead_project(true, false);
    let clipping_opts = BounceInPlaceOptions {
        track_id: loud_track_id,
        range_ticks: None,
        tail_seconds: 0.1,
        target_mode: BounceTargetMode::ReplaceClipsInPlace,
        normalize_peak_dbfs: Some(0.0),
    };
    assert!(matches!(
        render_bounce_in_place(
            &loud_project,
            &clipping_opts,
            &bounce_cfg,
            &registry,
            &assets
        ),
        Err(FreezeRenderError::AcousticGateRejected { .. })
    ));
}
