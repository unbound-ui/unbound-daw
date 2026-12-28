use std::collections::BTreeMap;
use std::f64::consts::TAU;
use std::sync::Arc;

use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::id::{AudioAssetId, AudioClipId, TrackId};
use unbound_daw_core::model::{BusTarget, GainDb, Pan, Project, Track};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::tempo_map::{AudioStretchMode, StretchRatioMilli, TempoMap};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, SampleFrame, SampleRate, Tick, TickDuration, TimeSignature, Timebase,
};
use unbound_daw_dsp::{
    AudioAssetStore, BLOCK_FRAMES, BlockOutput, CompiledRenderPlan, DecodedAudioAsset,
    DspNodeRegistry, NODE_KIND_OUTPUT, OfflineRenderer, RenderKernel, RenderSeed, WsolaStretcher,
    resolve_clip_stretch_ratio, stretch_stereo_wsola,
};

fn ts(num: u8, unit: BeatUnit) -> TimeSignature {
    TimeSignature::new(num, unit).unwrap()
}

fn bpm(milli: u32) -> BpmMilli {
    BpmMilli::new(milli).unwrap()
}

fn build_audio_clip_project(
    sample_rate: SampleRate,
    clip_duration_ticks: u64,
    stretch_mode: AudioStretchMode,
    stretch_ratio_milli: u32,
    source_bpm_milli: Option<u32>,
    tempo_map: Option<TempoMap>,
    stereo: (Vec<f32>, Vec<f32>),
) -> (Arc<Project>, AudioAssetStore) {
    let (src_left, src_right) = stereo;
    let timebase = Timebase::new(bpm(120_000), ts(4, BeatUnit::Quarter));
    let mut project = Project::new(NonEmptyString::new("WSOLA Test").unwrap(), timebase);
    project.tempo_map = tempo_map;

    let asset_id = AudioAssetId::new(1);
    let frame_count = src_left.len().min(src_right.len()) as u64;
    let decoded = Arc::new(DecodedAudioAsset::from_stereo_samples(
        asset_id,
        sample_rate.get(),
        2,
        src_left,
        src_right,
        0xCAFE_BABE,
    ));
    let mut assets = AudioAssetStore::new();
    assets.insert(decoded);

    project.audio_assets.insert(
        asset_id,
        AudioAssetRef {
            id: asset_id,
            name: NonEmptyString::new("test_loop.wav").unwrap(),
            relative_path: "assets/test_loop.wav".to_string(),
            sample_rate_hz: sample_rate.get(),
            channels: 2,
            frame_count,
            content_fnv1a_64: 0xCAFE_BABE,
            extra_fields: BTreeMap::new(),
        },
    );

    let out_node_id = project.id_allocator.allocate_patch_node().unwrap();
    let mut nodes = BTreeMap::new();
    nodes.insert(
        out_node_id,
        PatchNode {
            id: out_node_id,
            kind: NodeKindId::new(NODE_KIND_OUTPUT).unwrap(),
            params: BTreeMap::new(),
            bypass: false,
            extra_fields: BTreeMap::new(),
        },
    );
    let track_id = TrackId::new(1);
    let clip_id = AudioClipId::new(1);
    let mut audio_clips = BTreeMap::new();
    audio_clips.insert(
        clip_id,
        AudioClip {
            id: clip_id,
            asset_id,
            name: NonEmptyString::new("Clip 1").unwrap(),
            start: Tick::ZERO,
            duration: TickDuration::new(clip_duration_ticks).unwrap(),
            source_offset_frames: 0,
            gain_db: GainDb::new(0.0).unwrap(),
            fade_in_ticks: 0,
            fade_out_ticks: 0,
            fade_curve: AudioFadeCurve::Linear,
            muted: false,
            stretch_mode,
            stretch_ratio_milli: StretchRatioMilli::new(stretch_ratio_milli).unwrap(),
            source_bpm_milli: source_bpm_milli.map(bpm),
            extra_fields: BTreeMap::new(),
        },
    );

    project.tracks.insert(
        track_id,
        Track {
            freeze_state: Default::default(),
            id: track_id,
            name: NonEmptyString::new("Audio 1").unwrap(),
            color_index: 0,
            gain_db: GainDb::new(0.0).unwrap(),
            pan: Pan::new(0.0).unwrap(),
            mute: false,
            solo: false,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            patch: PatchGraph {
                nodes,
                edges: BTreeMap::new(),
                output_node: out_node_id,
                extra_fields: BTreeMap::new(),
            },
            clips: BTreeMap::new(),
            audio_clips,
            record_arm: Default::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    (Arc::new(project), assets)
}

#[test]
fn wsola_ratios_determinism_fidelity_parity_and_1024_blocks() {
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let sr_hz = sr.get();
    let src_len = 24_000usize;

    let mut sine_l = Vec::with_capacity(src_len);
    let mut sine_r = Vec::with_capacity(src_len);
    for i in 0..src_len {
        let t = (i as f64) / f64::from(sr_hz);
        let l = 0.45 * (TAU * 220.0 * t).sin() + 0.15 * (TAU * 440.0 * t).sin();
        let r = 0.45 * (TAU * 220.0 * t + 0.3).sin() + 0.15 * (TAU * 660.0 * t).sin();
        sine_l.push(l as f32);
        sine_r.push(r as f32);
    }

    let (unity_l, unity_r) = stretch_stereo_wsola(&sine_l, &sine_r, sr_hz, 1.0);
    assert_eq!(unity_l.len(), src_len);
    assert_eq!(unity_r.len(), src_len);
    let mut max_unity_err = 0.0_f32;
    for i in 0..(src_len - 2048) {
        max_unity_err = max_unity_err
            .max((unity_l[i] - sine_l[i]).abs())
            .max((unity_r[i] - sine_r[i]).abs());
    }
    assert!(max_unity_err < 1e-5, "unity max err {max_unity_err}");

    for ratio_milli in [500_u32, 750, 1_000, 1_250, 2_000] {
        let ratio = f64::from(ratio_milli) / 1_000.0;
        let (a_l, a_r) = stretch_stereo_wsola(&sine_l, &sine_r, sr_hz, ratio);
        let (b_l, b_r) = stretch_stereo_wsola(&sine_l, &sine_r, sr_hz, ratio);
        let expected_len = ((src_len as f64) * ratio).round() as usize;
        assert_eq!(a_l.len(), expected_len);
        assert_eq!(a_l.len(), b_l.len());

        let mut max_step = 0.0_f32;
        for i in 0..a_l.len() {
            assert!(a_l[i].is_finite() && a_r[i].is_finite());
            assert_eq!(a_l[i].to_bits(), b_l[i].to_bits());
            assert_eq!(a_r[i].to_bits(), b_r[i].to_bits());
            if i > 0 {
                max_step = max_step
                    .max((a_l[i] - a_l[i - 1]).abs())
                    .max((a_r[i] - a_r[i - 1]).abs());
            }
        }
        assert!(max_step < 0.35, "ratio {ratio} max step {max_step}");

        let (project, assets) = build_audio_clip_project(
            sr,
            PPQ * 4,
            AudioStretchMode::Wsola,
            ratio_milli,
            None,
            None,
            (sine_l.clone(), sine_r.clone()),
        );
        let frames = BLOCK_FRAMES * 64;
        let offline = OfflineRenderer::render_buffer_with_assets(
            &project,
            sr,
            RenderSeed::new(17),
            SampleFrame::new(0),
            SampleFrame::new(frames as u64),
            &registry,
            &assets,
        )
        .unwrap();

        let mut plan = CompiledRenderPlan::compile_with_assets(
            &project,
            sr,
            RenderSeed::new(17),
            &registry,
            &assets,
        )
        .unwrap();
        let mut kernel = RenderKernel::new(SampleFrame::new(0));
        let mut block = BlockOutput::zeroed();
        let mut rt_l = Vec::with_capacity(frames);
        let mut rt_r = Vec::with_capacity(frames);
        for _ in 0..64 {
            kernel.process_block(&mut plan, true, &[], &mut block);
            rt_l.extend_from_slice(&block.left);
            rt_r.extend_from_slice(&block.right);
        }
        for i in 0..frames {
            assert_eq!((offline.left[i] - rt_l[i]).abs(), 0.0);
            assert_eq!((offline.right[i] - rt_r[i]).abs(), 0.0);
        }
    }

    let (bpm_project, bpm_assets) = build_audio_clip_project(
        sr,
        PPQ * 4,
        AudioStretchMode::Wsola,
        1_000,
        Some(150_000),
        None,
        (sine_l.clone(), sine_r.clone()),
    );
    let clip = bpm_project
        .tracks
        .values()
        .next()
        .unwrap()
        .audio_clips
        .values()
        .next()
        .unwrap();
    assert!((resolve_clip_stretch_ratio(clip, 120.0) - 1.25).abs() < 1e-9);
    assert!((resolve_clip_stretch_ratio(clip, 30.0) - 2.0).abs() < 1e-9);

    let mut plan = CompiledRenderPlan::compile_with_assets(
        &bpm_project,
        sr,
        RenderSeed::new(33),
        &registry,
        &bpm_assets,
    )
    .unwrap();
    let mut kernel = RenderKernel::new(SampleFrame::new(0));
    let mut block = BlockOutput::zeroed();
    let mut stretcher = WsolaStretcher::new(sr_hz, 1.25);
    let mut stream_l = [0.0_f32; BLOCK_FRAMES];
    let mut stream_r = [0.0_f32; BLOCK_FRAMES];

    for _ in 0..1024 {
        kernel.process_block(&mut plan, true, &[], &mut block);
        let _ = stretcher.render_block(&sine_l, &sine_r, &mut stream_l, &mut stream_r);
    }
}
