use std::collections::BTreeMap;
use std::f64::consts::{FRAC_PI_2, TAU};
use std::io::Cursor;
use std::sync::Arc;

use hound::{SampleFormat, WavSpec, WavWriter};
use unbound_daw_core::audio_clip::{
    AudioAssetRef, AudioClip, AudioFadeCurve, WAVEFORM_PYRAMID_BUCKET_SIZES,
};
use unbound_daw_core::id::AudioAssetId;
use unbound_daw_core::model::{BusTarget, GainDb, Pan, Project, Track};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, SampleFrame, SampleRate, Tick, TickDuration, TimeSignature, Timebase,
};
use unbound_daw_dsp::{
    AudioAssetStore, AudioClipLoadError, BLOCK_FRAMES, BlockOutput, CompiledRenderPlan,
    DspNodeRegistry, NODE_KIND_OUTPUT, OfflineRenderConfig, OfflineRenderer, RenderKernel,
    RenderSeed, WavFormat, build_waveform_peaks, decode_audio_asset_wav_bytes, evaluate_fade_gain,
    query_waveform_envelope, resample_stereo_sinc,
};

fn build_wav_bytes_f32(sample_rate: u32, channels: u16, interleaved: &[f32]) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::new());
    let spec = WavSpec {
        channels,
        sample_rate,
        bits_per_sample: 32,
        sample_format: SampleFormat::Float,
    };
    let mut writer = WavWriter::new(&mut cursor, spec).unwrap();
    for &sample in interleaved {
        writer.write_sample(sample).unwrap();
    }
    writer.finalize().unwrap();
    cursor.into_inner()
}

fn build_wav_bytes_i16(sample_rate: u32, channels: u16, interleaved: &[i16]) -> Vec<u8> {
    let mut cursor = Cursor::new(Vec::new());
    let spec = WavSpec {
        channels,
        sample_rate,
        bits_per_sample: 16,
        sample_format: SampleFormat::Int,
    };
    let mut writer = WavWriter::new(&mut cursor, spec).unwrap();
    for &sample in interleaved {
        writer.write_sample(sample).unwrap();
    }
    writer.finalize().unwrap();
    cursor.into_inner()
}

#[test]
fn waveform_peak_pyramid_invariants_and_viewport_queries() {
    let total_frames = 10_000usize;
    let mut left = Vec::with_capacity(total_frames);
    let mut right = Vec::with_capacity(total_frames);
    for i in 0..total_frames {
        let phase = (i as f64) * 0.037;
        left.push((phase.sin() * 0.85) as f32);
        right.push(((phase * 1.3).cos() * 0.65) as f32);
    }

    let peaks = build_waveform_peaks(&left, &right, 48_000, 2);
    assert_eq!(peaks.source_frame_count, total_frames as u64);
    assert_eq!(peaks.levels.len(), WAVEFORM_PYRAMID_BUCKET_SIZES.len());
    for (idx, &size) in WAVEFORM_PYRAMID_BUCKET_SIZES.iter().enumerate() {
        assert_eq!(peaks.levels[idx].frames_per_bucket, size);
    }

    for level_idx in 1..peaks.levels.len() {
        let prev = &peaks.levels[level_idx - 1].buckets;
        let curr = &peaks.levels[level_idx].buckets;
        for (parent_idx, parent) in curr.iter().enumerate() {
            let child_start = parent_idx * 4;
            let child_end = (child_start + 4).min(prev.len());
            for child in &prev[child_start..child_end] {
                assert!(parent.min_l <= child.min_l);
                assert!(parent.max_l >= child.max_l);
                assert!(parent.min_r <= child.min_r);
                assert!(parent.max_r >= child.max_r);
            }
        }
    }

    for &cols in &[1usize, 16, 128, 512, 1000] {
        let env = query_waveform_envelope(&peaks, 0, total_frames as u64, cols);
        assert_eq!(env.len(), cols);
        let zoomed = query_waveform_envelope(&peaks, 2048, 256, cols);
        assert_eq!(zoomed.len(), cols);
    }
}

#[test]
fn wav_decoding_safety_guards_and_fade_curve_boundaries() {
    let bad_bytes = build_wav_bytes_f32(48_000, 2, &[0.1, f32::NAN, 0.2, 0.3]);
    let err = decode_audio_asset_wav_bytes(AudioAssetId::new(1), &bad_bytes).unwrap_err();
    assert!(matches!(
        err,
        AudioClipLoadError::NonFiniteSample {
            frame: 0,
            channel: 1
        }
    ));

    let pcm16_bytes = build_wav_bytes_i16(44_100, 1, &[0, 16_384, -16_384, 8_192]);
    let decoded = decode_audio_asset_wav_bytes(AudioAssetId::new(2), &pcm16_bytes).unwrap();
    assert_eq!(decoded.sample_rate_hz, 44_100);
    assert_eq!(decoded.original_channels, 1);
    assert_eq!(decoded.left, decoded.right);
    assert_eq!(decoded.frame_count(), 4);

    for curve in [
        AudioFadeCurve::Linear,
        AudioFadeCurve::EqualPower,
        AudioFadeCurve::Exponential,
    ] {
        assert!((evaluate_fade_gain(0, 100, 20, 20, curve) - 0.0).abs() < 1e-12);
        assert!((evaluate_fade_gain(19, 100, 20, 20, curve) - 1.0).abs() < 1e-12);
        assert!((evaluate_fade_gain(50, 100, 20, 20, curve) - 1.0).abs() < 1e-12);
        assert!((evaluate_fade_gain(80, 100, 20, 20, curve) - 1.0).abs() < 1e-12);
        assert!((evaluate_fade_gain(99, 100, 20, 20, curve) - 0.0).abs() < 1e-12);
    }
    let eq_mid = evaluate_fade_gain(10, 100, 21, 0, AudioFadeCurve::EqualPower);
    assert!((eq_mid - (FRAC_PI_2 * 0.5).sin()).abs() < 1e-12);
    let exp_mid = evaluate_fade_gain(10, 100, 21, 0, AudioFadeCurve::Exponential);
    assert!((exp_mid - 0.25).abs() < 1e-12);
}

#[test]
fn audio_clip_resampling_offline_realtime_parity_and_wav_determinism() {
    let registry = DspNodeRegistry::new();
    let target_sr = SampleRate::new(48_000).unwrap();
    let seed = RenderSeed::new(0xE500_0001);

    let mut samples_44k = Vec::with_capacity(22_050 * 2);
    for i in 0..22_050 {
        let t = (i as f64) / 44_100.0;
        let l = ((TAU * 440.0 * t).sin() * 0.45) as f32;
        let r = ((TAU * 660.0 * t).sin() * 0.40) as f32;
        samples_44k.push(l);
        samples_44k.push(r);
    }
    let mut project = Project::new(
        NonEmptyString::new("Audio Clip Parity").unwrap(),
        Timebase::new(
            BpmMilli::new(120_000).unwrap(),
            TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
        ),
    );
    let wav_44k = build_wav_bytes_f32(44_100, 2, &samples_44k);
    let asset_id = project.id_allocator.allocate_audio_asset().unwrap();
    let decoded = Arc::new(decode_audio_asset_wav_bytes(asset_id, &wav_44k).unwrap());
    let (res_l, res_r) = resample_stereo_sinc(&decoded.left, &decoded.right, 44_100, 96_000);
    assert_eq!(res_l.len(), res_r.len());
    assert!(res_l.iter().all(|s| s.is_finite()));

    let mut store = AudioAssetStore::new();
    store.insert(Arc::clone(&decoded));

    project.audio_assets.insert(
        asset_id,
        AudioAssetRef {
            id: asset_id,
            name: NonEmptyString::new("Tone 44.1k").unwrap(),
            relative_path: "audio/tone.wav".to_owned(),
            sample_rate_hz: decoded.sample_rate_hz,
            channels: decoded.original_channels,
            frame_count: decoded.frame_count(),
            content_fnv1a_64: decoded.content_fnv1a_64,
            extra_fields: BTreeMap::new(),
        },
    );
    let track_id = project.id_allocator.allocate_track().unwrap();
    let out_node_id = project.id_allocator.allocate_patch_node().unwrap();
    let clip_id = project.id_allocator.allocate_audio_clip().unwrap();
    let mut audio_clips = BTreeMap::new();
    audio_clips.insert(
        clip_id,
        AudioClip {
            id: clip_id,
            asset_id,
            name: NonEmptyString::new("Tone Clip").unwrap(),
            start: Tick::new(0),
            duration: TickDuration::new(PPQ).unwrap(),
            source_offset_frames: 0,
            gain_db: GainDb::new(-1.0).unwrap(),
            fade_in_ticks: 120,
            fade_out_ticks: 120,
            fade_curve: AudioFadeCurve::EqualPower,
            muted: false,
            stretch_mode: Default::default(),
            stretch_ratio_milli: Default::default(),
            source_bpm_milli: None,
            extra_fields: BTreeMap::new(),
        },
    );
    project.tracks.insert(
        track_id,
        Track {
            id: track_id,
            name: NonEmptyString::new("Audio Track").unwrap(),
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).unwrap(),
            pan: Pan::new(0.0).unwrap(),
            color_index: 1,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: Default::default(),
            patch: PatchGraph::new(PatchNode {
                id: out_node_id,
                kind: NodeKindId::new(NODE_KIND_OUTPUT).unwrap(),
                bypass: false,
                params: BTreeMap::new(),
                extra_fields: BTreeMap::new(),
            }),
            clips: BTreeMap::new(),
            audio_clips,
            freeze_state: Default::default(),
            extra_fields: BTreeMap::new(),
        },
    );

    let project_arc = Arc::new(project);
    let total_frames = 24_000_u64;
    let offline = OfflineRenderer::render_buffer_with_assets(
        &project_arc,
        target_sr,
        seed,
        SampleFrame::ZERO,
        SampleFrame::new(total_frames),
        &registry,
        &store,
    )
    .unwrap();
    assert_eq!(offline.report.nan_inf_count, 0);
    assert_eq!(offline.report.clip_sample_count, 0);
    assert!(offline.report.peak_dbfs > -20.0);

    let mut plan =
        CompiledRenderPlan::compile_with_assets(&project_arc, target_sr, seed, &registry, &store)
            .unwrap();
    let mut kernel = RenderKernel::new(SampleFrame::ZERO);
    let mut block = BlockOutput::zeroed();
    let mut rt_l = Vec::with_capacity(total_frames as usize);
    let mut rt_r = Vec::with_capacity(total_frames as usize);
    while (rt_l.len() as u64) < total_frames {
        kernel.process_block(&mut plan, true, &[], &mut block);
        let take = ((total_frames as usize) - rt_l.len()).min(BLOCK_FRAMES);
        rt_l.extend_from_slice(&block.left[..take]);
        rt_r.extend_from_slice(&block.right[..take]);
    }

    let mut max_abs_diff = 0.0_f32;
    for i in 0..offline.left.len() {
        max_abs_diff = max_abs_diff.max((offline.left[i] - rt_l[i]).abs());
        max_abs_diff = max_abs_diff.max((offline.right[i] - rt_r[i]).abs());
    }
    assert_eq!(max_abs_diff, 0.0);

    let tmp_dir = std::env::temp_dir().join("unbound_daw_e5_wav_det");
    let wav_a = tmp_dir.join("a.wav");
    let wav_b = tmp_dir.join("b.wav");
    let cfg = OfflineRenderConfig {
        sample_rate: target_sr,
        seed,
        start: SampleFrame::ZERO,
        end: SampleFrame::new(total_frames),
        format: WavFormat::Pcm24,
    };
    OfflineRenderer::render_to_wav_with_assets(&project_arc, cfg, &wav_a, &registry, &store)
        .unwrap();
    OfflineRenderer::render_to_wav_with_assets(&project_arc, cfg, &wav_b, &registry, &store)
        .unwrap();
    assert_eq!(
        std::fs::read(&wav_a).unwrap(),
        std::fs::read(&wav_b).unwrap()
    );
    let _ = std::fs::remove_dir_all(&tmp_dir);
}
