use std::collections::BTreeMap;
use std::f64::consts::TAU;
use std::sync::Arc;

use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::id::{AudioAssetId, AudioClipId, TrackId};
use unbound_daw_core::model::{BusTarget, GainDb, Pan, Project, Track};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, PatchGraph, PatchNode};
use unbound_daw_core::tempo_map::{AudioStretchMode, StretchRatioMilli};
use unbound_daw_core::timebase::{
    BeatUnit, BpmMilli, PPQ, SampleFrame, SampleRate, Tick, TickDuration, TimeSignature, Timebase,
};
use unbound_daw_dsp::{
    AudioAssetStore, BLOCK_FRAMES, BlockOutput, CompiledRenderPlan, DecodedAudioAsset,
    DspNodeRegistry, NODE_KIND_OUTPUT, OfflineRenderer, PhaseVocoderConfig, PhaseVocoderStretcher,
    RenderKernel, RenderSeed, stretch_stereo_phase_vocoder, stretch_stereo_with_mode,
};

fn build_pv_project(
    sample_rate: SampleRate,
    stretch_ratio_milli: u32,
    stereo: (Vec<f32>, Vec<f32>),
) -> (Arc<Project>, AudioAssetStore) {
    let (src_left, src_right) = stereo;
    let timebase = Timebase::new(
        BpmMilli::new(120_000).unwrap(),
        TimeSignature::new(4, BeatUnit::Quarter).unwrap(),
    );
    let mut project = Project::new(NonEmptyString::new("PV Test").unwrap(), timebase);
    let asset_id = AudioAssetId::new(1);
    let frame_count = src_left.len().min(src_right.len()) as u64;
    let decoded = Arc::new(DecodedAudioAsset::from_stereo_samples(
        asset_id,
        sample_rate.get(),
        2,
        src_left,
        src_right,
        0xBEEF_1234,
    ));
    let mut assets = AudioAssetStore::new();
    assets.insert(decoded);
    project.audio_assets.insert(
        asset_id,
        AudioAssetRef {
            id: asset_id,
            name: NonEmptyString::new("pv_loop.wav").unwrap(),
            relative_path: "assets/pv_loop.wav".to_string(),
            sample_rate_hz: sample_rate.get(),
            channels: 2,
            frame_count,
            content_fnv1a_64: 0xBEEF_1234,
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
            name: NonEmptyString::new("PV Clip").unwrap(),
            start: Tick::ZERO,
            duration: TickDuration::new(PPQ * 4).unwrap(),
            source_offset_frames: 0,
            gain_db: GainDb::new(0.0).unwrap(),
            fade_in_ticks: 0,
            fade_out_ticks: 0,
            fade_curve: AudioFadeCurve::Linear,
            muted: false,
            stretch_mode: AudioStretchMode::TransientPhaseVocoder,
            stretch_ratio_milli: StretchRatioMilli::new(stretch_ratio_milli).unwrap(),
            source_bpm_milli: None,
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

fn synth_harmonic_chord(sr_hz: u32, len: usize) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::with_capacity(len);
    let mut right = Vec::with_capacity(len);
    for i in 0..len {
        let t = (i as f64) / f64::from(sr_hz);
        let l = 0.35 * (TAU * 220.0 * t).sin()
            + 0.20 * (TAU * 330.0 * t + 0.4).sin()
            + 0.12 * (TAU * 440.0 * t + 0.8).sin();
        let r = 0.35 * (TAU * 220.0 * t + 0.2).sin()
            + 0.20 * (TAU * 330.0 * t + 0.7).sin()
            + 0.12 * (TAU * 660.0 * t + 0.1).sin();
        left.push(l as f32);
        right.push(r as f32);
    }
    (left, right)
}

fn synth_drum_transients(sr_hz: u32, len: usize) -> (Vec<f32>, Vec<f32>) {
    let mut left = vec![0.0_f32; len];
    let mut right = vec![0.0_f32; len];
    let hit_positions = [4_800usize, 14_400usize];
    for &hit in &hit_positions {
        for k in 0..1_200usize {
            if hit + k >= len {
                break;
            }
            let t = (k as f64) / f64::from(sr_hz);
            let env = (-t * 140.0).exp();
            let click = (TAU * 1_600.0 * t).sin() * (-t * 420.0).exp();
            let body = (TAU * 110.0 * t).sin() * env;
            let sample = (0.55 * click + 0.45 * body) as f32;
            left[hit + k] += sample;
            right[hit + k] += sample * 0.95;
        }
    }
    (left, right)
}

fn rms(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sq: f64 = samples.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    (sq / (samples.len() as f64)).sqrt()
}

#[test]
fn phase_vocoder_config_unity_cola_and_streaming_determinism() {
    let cfg_48 = PhaseVocoderConfig::new(48_000, 1.25);
    assert_eq!(cfg_48.fft_size, 1024);
    assert_eq!(cfg_48.synthesis_hop, 256);
    assert!((cfg_48.stretch_ratio - 1.25).abs() < 1e-12);

    let cfg_96 = PhaseVocoderConfig::new(96_000, 5.0);
    assert_eq!(cfg_96.fft_size, 2048);
    assert_eq!(cfg_96.synthesis_hop, 512);
    assert!((cfg_96.stretch_ratio - 2.0).abs() < 1e-12);

    let cfg_low = PhaseVocoderConfig::new(44_100, 0.1);
    assert_eq!(cfg_low.fft_size, 1024);
    assert!((cfg_low.stretch_ratio - 0.5).abs() < 1e-12);

    let cfg_nan = PhaseVocoderConfig::new(48_000, f64::NAN);
    assert!((cfg_nan.stretch_ratio - 1.0).abs() < 1e-12);

    let sr_hz = 48_000_u32;
    let src_len = 24_000usize;
    let (chord_l, chord_r) = synth_harmonic_chord(sr_hz, src_len);

    let (unity_l, unity_r) = stretch_stereo_phase_vocoder(&chord_l, &chord_r, sr_hz, 1.0);
    assert_eq!(unity_l.len(), src_len);
    assert_eq!(unity_r.len(), src_len);
    let mut max_unity_err = 0.0_f32;
    for i in 1024..(src_len - 1024) {
        max_unity_err = max_unity_err
            .max((unity_l[i] - chord_l[i]).abs())
            .max((unity_r[i] - chord_r[i]).abs());
    }
    assert!(max_unity_err < 1e-4, "unity COLA max err {max_unity_err}");

    let (batch_l, batch_r) = stretch_stereo_phase_vocoder(&chord_l, &chord_r, sr_hz, 1.25);
    let mut streamer = PhaseVocoderStretcher::new(sr_hz, 1.25);
    let mut stream_l = vec![0.0_f32; batch_l.len()];
    let mut stream_r = vec![0.0_f32; batch_r.len()];
    let mut offset = 0usize;
    while offset < batch_l.len() {
        let end = (offset + BLOCK_FRAMES).min(batch_l.len());
        let written = streamer.render_block(
            &chord_l,
            &chord_r,
            &mut stream_l[offset..end],
            &mut stream_r[offset..end],
        );
        assert_eq!(written, end - offset);
        offset = end;
    }
    for i in 0..batch_l.len() {
        assert_eq!(batch_l[i].to_bits(), stream_l[i].to_bits());
        assert_eq!(batch_r[i].to_bits(), stream_r[i].to_bits());
    }

    streamer.reset();
    let mut reset_l = vec![0.0_f32; batch_l.len()];
    let mut reset_r = vec![0.0_f32; batch_r.len()];
    streamer.render_block(&chord_l, &chord_r, &mut reset_l, &mut reset_r);
    for i in 0..batch_l.len() {
        assert_eq!(batch_l[i].to_bits(), reset_l[i].to_bits());
        assert_eq!(batch_r[i].to_bits(), reset_r[i].to_bits());
    }
}

#[test]
fn phase_vocoder_ratios_phase_locking_and_rt_offline_parity() {
    let registry = DspNodeRegistry::new();
    let sr = SampleRate::new(48_000).unwrap();
    let sr_hz = sr.get();
    let src_len = 24_000usize;
    let (chord_l, chord_r) = synth_harmonic_chord(sr_hz, src_len);
    let src_rms = rms(&chord_l[2048..(src_len - 2048)]);

    for ratio_milli in [500_u32, 750, 1_000, 1_250, 2_000] {
        let ratio = f64::from(ratio_milli) / 1_000.0;
        let (a_l, a_r) = stretch_stereo_with_mode(
            AudioStretchMode::TransientPhaseVocoder,
            &chord_l,
            &chord_r,
            sr_hz,
            ratio,
        );
        let (b_l, b_r) = stretch_stereo_phase_vocoder(&chord_l, &chord_r, sr_hz, ratio);
        let expected_len = ((src_len as f64) * ratio).round() as usize;
        assert_eq!(a_l.len(), expected_len);
        assert_eq!(a_r.len(), expected_len);

        let mut max_abs_diff = 0.0_f32;
        for i in 0..a_l.len() {
            assert!(a_l[i].is_finite() && a_r[i].is_finite());
            assert_eq!(a_l[i].to_bits(), b_l[i].to_bits());
            assert_eq!(a_r[i].to_bits(), b_r[i].to_bits());
            max_abs_diff = max_abs_diff
                .max((a_l[i] - b_l[i]).abs())
                .max((a_r[i] - b_r[i]).abs());
        }
        assert_eq!(max_abs_diff, 0.0);

        let mid_start = a_l.len() / 4;
        let mid_end = (a_l.len() * 3) / 4;
        let out_rms = rms(&a_l[mid_start..mid_end]);
        let rms_ratio = out_rms / src_rms;
        assert!(
            (0.65..=1.35).contains(&rms_ratio),
            "ratio {ratio} rms_ratio {rms_ratio} indicates phase cancellation or gain drift"
        );

        let (project, assets) =
            build_pv_project(sr, ratio_milli, (chord_l.clone(), chord_r.clone()));
        let frames = BLOCK_FRAMES * 64;
        let offline = OfflineRenderer::render_buffer_with_assets(
            &project,
            sr,
            RenderSeed::new(41),
            SampleFrame::new(0),
            SampleFrame::new(frames as u64),
            &registry,
            &assets,
        )
        .unwrap();

        let mut plan = CompiledRenderPlan::compile_with_assets(
            &project,
            sr,
            RenderSeed::new(41),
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
        let mut rt_offline_diff = 0.0_f32;
        for i in 0..frames {
            rt_offline_diff = rt_offline_diff
                .max((offline.left[i] - rt_l[i]).abs())
                .max((offline.right[i] - rt_r[i]).abs());
        }
        assert_eq!(rt_offline_diff, 0.0);
    }
}

#[test]
fn phase_vocoder_preserves_transient_onset_and_runs_1024_blocks() {
    let sr_hz = 48_000_u32;
    let src_len = 24_000usize;
    let (drum_l, drum_r) = synth_drum_transients(sr_hz, src_len);

    let ratio = 1.5_f64;
    let out_len = ((src_len as f64) * ratio).round() as usize;
    let mut stretcher = PhaseVocoderStretcher::new(sr_hz, ratio);
    let mut out_l = vec![0.0_f32; out_len];
    let mut out_r = vec![0.0_f32; out_len];
    stretcher.render_block(&drum_l, &drum_r, &mut out_l, &mut out_r);

    assert!(
        stretcher.detected_transients() >= 2,
        "expected >= 2 detected transients, got {}",
        stretcher.detected_transients()
    );

    let expected_hit1 = (4_800.0 * ratio).round() as usize;
    let pre_echo_rms = rms(&out_l[(expected_hit1 - 1_536)..(expected_hit1 - 512)]);
    let attack_peak = out_l[(expected_hit1 - 256)..(expected_hit1 + 768)]
        .iter()
        .fold(0.0_f32, |acc, &s| acc.max(s.abs()));
    assert!(attack_peak > 0.25, "attack peak too weak: {attack_peak}");
    assert!(
        pre_echo_rms < 0.02,
        "excessive pre-echo before transient: {pre_echo_rms}"
    );

    let mut stress = PhaseVocoderStretcher::new(sr_hz, 1.25);
    let mut blk_l = [0.0_f32; BLOCK_FRAMES];
    let mut blk_r = [0.0_f32; BLOCK_FRAMES];
    for _ in 0..1024 {
        let n = stress.render_block(&drum_l, &drum_r, &mut blk_l, &mut blk_r);
        assert_eq!(n, BLOCK_FRAMES);
        for i in 0..BLOCK_FRAMES {
            assert!(blk_l[i].is_finite() && blk_r[i].is_finite());
        }
    }
}
