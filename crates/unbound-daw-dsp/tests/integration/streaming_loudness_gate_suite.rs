#[path = "../../src/streaming_loudness_gate_dsp/mod.rs"]
mod streaming_loudness_gate_dsp;

use std::f32::consts::TAU;

use streaming_loudness_gate_dsp::analyzer::Bs1770LoudnessAnalyzer;
use streaming_loudness_gate_dsp::isp_detector::{TruePeakIspDetector, linear_to_db};
use streaming_loudness_gate_dsp::{
    ALL_STREAMING_PLATFORM_TARGETS, DENORMAL_FLUSH_THRESHOLD, GateVerdict, MAX_PREFLIGHT_CHANNELS,
    MAX_SAMPLE_RATE_HZ, MIN_SAMPLE_RATE_HZ, PlatformGateStatus, PlatformLoudnessSpec,
    PlatformNormalizationOutcome, PreflightDspError, PreflightMeasurementSnapshot,
    StreamingLoudnessPreflightKernel, StreamingPlatformTarget, evaluate_platform_outcome,
    platform_label_zh, platform_spec,
};

fn build_sine(
    sample_rate_hz: f32,
    freq_hz: f32,
    amplitude: f32,
    frames: usize,
    channels: usize,
) -> Vec<f32> {
    let mut out = Vec::with_capacity(frames * channels);
    for frame in 0..frames {
        let phase = TAU * freq_hz * (frame as f32) / sample_rate_hz;
        let sample = amplitude * phase.sin();
        for _ in 0..channels {
            out.push(sample);
        }
    }
    out
}

fn build_single_channel_sine(
    sample_rate_hz: f32,
    freq_hz: f32,
    amplitude: f32,
    frames: usize,
    channels: usize,
    active_channel: usize,
) -> Vec<f32> {
    let mut out = vec![0.0_f32; frames * channels];
    for frame in 0..frames {
        let phase = TAU * freq_hz * (frame as f32) / sample_rate_hz;
        out[frame * channels + active_channel] = amplitude * phase.sin();
    }
    out
}

#[test]
fn constructor_enforces_exact_sample_rate_and_channel_boundaries() {
    let invalid_rates = [
        0.0_f32,
        -1.0,
        -48_000.0,
        MIN_SAMPLE_RATE_HZ - 0.1,
        MAX_SAMPLE_RATE_HZ + 0.1,
        f32::INFINITY,
        f32::NEG_INFINITY,
    ];
    for rate in invalid_rates {
        assert_eq!(
            StreamingLoudnessPreflightKernel::new(rate, 2).err(),
            Some(PreflightDspError::InvalidSampleRate(rate))
        );
    }
    assert!(matches!(
        StreamingLoudnessPreflightKernel::new(f32::NAN, 2).err(),
        Some(PreflightDspError::InvalidSampleRate(rate)) if rate.is_nan()
    ));

    let invalid_channels = [0_usize, MAX_PREFLIGHT_CHANNELS + 1, 64, usize::MAX];
    for channels in invalid_channels {
        assert_eq!(
            StreamingLoudnessPreflightKernel::new(48_000.0, channels).err(),
            Some(PreflightDspError::ChannelCountOutOfRange(channels))
        );
    }

    let valid_rates = [
        MIN_SAMPLE_RATE_HZ,
        44_100.0,
        48_000.0,
        96_000.0,
        192_000.0,
        MAX_SAMPLE_RATE_HZ,
    ];
    for rate in valid_rates {
        for channels in 1..=MAX_PREFLIGHT_CHANNELS {
            let kernel = StreamingLoudnessPreflightKernel::new(rate, channels);
            assert!(kernel.is_ok());
        }
    }
}

#[test]
fn empty_and_unaligned_buffers_preserve_kernel_state() {
    let Ok(mut kernel) = StreamingLoudnessPreflightKernel::new(48_000.0, 3) else {
        assert_eq!(0, 1);
        return;
    };
    assert!(kernel.process_block_rt(&[]).is_ok());
    assert_eq!(kernel.frames_processed(), 0);
    assert_eq!(kernel.last_samples(), &[0.0, 0.0, 0.0]);

    assert!(kernel.process_block_rt(&[0.1, 0.2, 0.3]).is_ok());
    let before: PreflightMeasurementSnapshot = kernel.evaluate_platforms();
    assert!(kernel.true_peak_linear() >= 0.3);

    for bad_len in [1_usize, 2, 4, 5] {
        let bad = vec![1.5_f32; bad_len];
        assert_eq!(
            kernel.process_block_rt(&bad).err(),
            Some(PreflightDspError::BufferLengthMismatch)
        );
    }

    let after = kernel.evaluate_platforms();
    assert_eq!(before, after);
    assert_eq!(kernel.last_samples(), &[0.1, 0.2, 0.3]);
}

#[test]
fn denormal_threshold_and_negative_zero_boundaries() {
    let Ok(mut kernel) = StreamingLoudnessPreflightKernel::new(48_000.0, 4) else {
        assert_eq!(0, 1);
        return;
    };
    let below = DENORMAL_FLUSH_THRESHOLD * 0.99;
    let exact = DENORMAL_FLUSH_THRESHOLD;
    let frame = [below, -below, exact, -exact];
    assert!(kernel.process_block_rt(&frame).is_ok());
    let last = kernel.last_samples();
    assert_eq!(last[0], 0.0);
    assert_eq!(last[1], 0.0);
    assert_eq!(last[2], exact);
    assert_eq!(last[3], -exact);

    let non_finite_frame = [f32::NAN, f32::INFINITY, f32::NEG_INFINITY, -0.0];
    assert!(kernel.process_block_rt(&non_finite_frame).is_ok());
    let snap = kernel.evaluate_platforms();
    assert_eq!(snap.sanitized_non_finite_count, 3);
    assert_eq!(kernel.last_samples(), &[0.0, 0.0, 0.0, 0.0]);
    assert_eq!(snap.clipped_samples, 0);
}

#[test]
fn clipping_boundary_and_reject_precedence_over_warning() {
    let Ok(mut kernel) = StreamingLoudnessPreflightKernel::new(48_000.0, 2) else {
        assert_eq!(0, 1);
        return;
    };
    assert!(kernel.process_block_rt(&[0.9999, -0.9999]).is_ok());
    assert_eq!(kernel.evaluate_platforms().clipped_samples, 0);

    assert!(kernel.process_block_rt(&[1.0, -1.0]).is_ok());
    let snap = kernel.evaluate_platforms();
    assert_eq!(snap.clipped_samples, 2);
    assert!(snap.dc_offset_max_abs.is_finite());

    for target in ALL_STREAMING_PLATFORM_TARGETS {
        assert_eq!(kernel.evaluate_gate(target).verdict, GateVerdict::Reject);
    }

    let Ok(mut extreme_kernel) = StreamingLoudnessPreflightKernel::new(48_000.0, 2) else {
        assert_eq!(0, 1);
        return;
    };
    assert!(extreme_kernel.process_block_rt(&[1.0e6, -1.0e6]).is_ok());
    let extreme_snap = extreme_kernel.evaluate_platforms();
    assert_eq!(extreme_snap.clipped_samples, 2);
    assert!(extreme_snap.true_peak_dbtp.is_finite());
    assert!(extreme_snap.integrated_lufs.is_finite());
    assert!(extreme_snap.dc_offset_max_abs.is_finite());
}

#[test]
fn dc_offset_gate_warning_threshold_and_multichannel_max() {
    let Ok(mut below_kernel) = StreamingLoudnessPreflightKernel::new(48_000.0, 2) else {
        assert_eq!(0, 1);
        return;
    };
    let below_dc = vec![0.009_f32; 4_800 * 2];
    assert!(below_kernel.process_block_rt(&below_dc).is_ok());
    let below_status: PlatformGateStatus =
        below_kernel.evaluate_gate(StreamingPlatformTarget::SpotifyStandard);
    assert_eq!(below_status.verdict, GateVerdict::Pass);

    let Ok(mut above_kernel) = StreamingLoudnessPreflightKernel::new(48_000.0, 2) else {
        assert_eq!(0, 1);
        return;
    };
    let above_dc = vec![0.011_f32; 4_800 * 2];
    assert!(above_kernel.process_block_rt(&above_dc).is_ok());
    let above_status = above_kernel.evaluate_gate(StreamingPlatformTarget::SpotifyStandard);
    assert_eq!(above_status.verdict, GateVerdict::Warning);

    let Ok(mut mc_kernel) = StreamingLoudnessPreflightKernel::new(48_000.0, 8) else {
        assert_eq!(0, 1);
        return;
    };
    let mut mc = vec![0.0_f32; 1_000 * 8];
    for frame in 0..1_000 {
        mc[frame * 8 + 7] = -0.25;
    }
    assert!(mc_kernel.process_block_rt(&mc).is_ok());
    let mc_snap = mc_kernel.evaluate_platforms();
    assert!((mc_snap.dc_offset_max_abs - 0.25).abs() < 1.0e-5);
}

#[test]
fn isp_detector_handles_linear_to_db_extremes_and_hysteresis() {
    assert_eq!(linear_to_db(0.0), -120.0);
    assert_eq!(linear_to_db(-1.0), -120.0);
    assert_eq!(linear_to_db(1.0e-12), -120.0);
    assert!((linear_to_db(1.0) - 0.0).abs() < 1.0e-6);
    assert!((linear_to_db(2.0) - 6.020_6).abs() < 1.0e-3);

    let mut detector = TruePeakIspDetector::new();
    assert_eq!(detector.true_peak_linear(), 0.0);
    assert_eq!(detector.true_peak_dbtp(), -120.0);
    assert_eq!(detector.intersample_peak_events(), 0);

    detector.process_frame(&[0.5], MAX_PREFLIGHT_CHANNELS + 4);
    assert!(detector.true_peak_linear() >= 0.5);

    detector.reset();
    assert_eq!(detector.true_peak_linear(), 0.0);
    assert_eq!(detector.intersample_peak_events(), 0);

    let burst = [0.99_f32, 0.99, -0.99, -0.99];
    for _ in 0..16 {
        for &s in &burst {
            detector.process_frame(&[s], 1);
        }
    }
    let first_events = detector.intersample_peak_events();
    assert!(first_events >= 1);
    assert!(detector.true_peak_dbtp() > 0.0);

    for _ in 0..32 {
        detector.process_frame(&[0.0], 1);
    }
    for _ in 0..16 {
        for &s in &burst {
            detector.process_frame(&[s], 1);
        }
    }
    assert!(detector.intersample_peak_events() > first_events);
}

#[test]
fn platform_normalization_enforces_headroom_no_boost_and_non_finite_safety() {
    let mut prev = None;
    for target in ALL_STREAMING_PLATFORM_TARGETS {
        if let Some(p) = prev {
            assert!(p < target);
        }
        prev = Some(target);
        assert!(!platform_label_zh(target).is_empty());
    }

    let spotify: PlatformLoudnessSpec = platform_spec(StreamingPlatformTarget::SpotifyStandard);
    let nan_out: PlatformNormalizationOutcome =
        evaluate_platform_outcome(spotify, f32::NAN, -3.0, 6.0);
    assert_eq!(nan_out.gain_adjustment_db, 0.0);
    assert!(!nan_out.dynamic_penalty_applied);

    let over_out = evaluate_platform_outcome(spotify, -8.0, -0.2, 6.0);
    assert!((over_out.gain_adjustment_db - (-6.0)).abs() < 1.0e-5);
    assert!((over_out.projected_lufs - (-14.0)).abs() < 1.0e-5);
    assert!(over_out.dynamic_penalty_applied);
    assert!(over_out.passes_true_peak);

    let headroom_limited = evaluate_platform_outcome(spotify, -24.0, -2.5, 6.0);
    assert!((headroom_limited.gain_adjustment_db - 1.5).abs() < 1.0e-5);
    assert!((headroom_limited.projected_true_peak_dbtp - (-1.0)).abs() < 1.0e-5);
    assert!(headroom_limited.passes_true_peak);

    let already_hot = evaluate_platform_outcome(spotify, -24.0, -0.2, 6.0);
    assert_eq!(already_hot.gain_adjustment_db, 0.0);
    assert!(!already_hot.passes_true_peak);

    let no_boost_targets = [
        StreamingPlatformTarget::AppleMusicSoundCheck,
        StreamingPlatformTarget::YouTubeMusic,
        StreamingPlatformTarget::TidalHifi,
        StreamingPlatformTarget::AmazonMusic,
    ];
    for target in no_boost_targets {
        let spec = platform_spec(target);
        let quiet = evaluate_platform_outcome(spec, -26.0, -10.0, 4.0);
        assert_eq!(quiet.gain_adjustment_db, 0.0);
        assert!(!quiet.dynamic_penalty_applied);
    }

    let tol_penalty_off = evaluate_platform_outcome(spotify, -13.96, -5.0, 14.04);
    assert!(!tol_penalty_off.dynamic_penalty_applied);
    assert!(tol_penalty_off.passes_lra);

    let tol_penalty_on = evaluate_platform_outcome(spotify, -13.94, -5.0, 14.06);
    assert!(tol_penalty_on.dynamic_penalty_applied);
    assert!(!tol_penalty_on.passes_lra);

    let tp_ok = evaluate_platform_outcome(spotify, -14.0, -0.96, 6.0);
    assert!(tp_ok.passes_true_peak);
    let tp_fail = evaluate_platform_outcome(spotify, -14.0, -0.94, 6.0);
    assert!(!tp_fail.passes_true_peak);
}

#[test]
fn analyzer_window_durations_and_silence_threshold_edges() {
    let mut short_analyzer = Bs1770LoudnessAnalyzer::new(48_000.0, 2);
    let short_frames = 4_800 * 2;
    for i in 0..short_frames {
        short_analyzer.process_frame(&[0.2, 0.2], i as u64);
    }
    assert_eq!(short_analyzer.integrated_lufs(), -120.0);
    assert_eq!(short_analyzer.momentary_max_lufs(), -120.0);
    assert_eq!(short_analyzer.short_term_max_lufs(), -120.0);
    assert_eq!(short_analyzer.lra_lu(), 0.0);

    let mut mid_analyzer = Bs1770LoudnessAnalyzer::new(48_000.0, 2);
    let mid_frames = 48_000;
    for i in 0..mid_frames {
        mid_analyzer.process_frame(&[0.2, 0.2], i as u64);
    }
    assert!(mid_analyzer.integrated_lufs() > -120.0);
    assert!(mid_analyzer.momentary_max_lufs() > -120.0);
    assert_eq!(mid_analyzer.short_term_max_lufs(), -120.0);
    assert_eq!(mid_analyzer.lra_lu(), 0.0);

    let mut silence_edge = Bs1770LoudnessAnalyzer::new(48_000.0, 1);
    for i in 0..48_000_u64 {
        silence_edge.process_frame(&[0.000_9], i);
    }
    assert_eq!(silence_edge.head_silence_ms(48_000), 1000);
    assert_eq!(silence_edge.tail_silence_ms(48_000), 1000);

    silence_edge.reset();
    for i in 0..48_000_u64 {
        let s = if i == 0 { 0.001 } else { 0.0 };
        silence_edge.process_frame(&[s], i);
    }
    assert_eq!(silence_edge.head_silence_ms(48_000), 0);
    assert_eq!(silence_edge.tail_silence_ms(48_000), 1000);

    silence_edge.reset();
    for i in 0..48_000_u64 {
        let s = if i == 47_999 { 0.001 } else { 0.0 };
        silence_edge.process_frame(&[s], i);
    }
    assert_eq!(silence_edge.head_silence_ms(48_000), 1000);
    assert_eq!(silence_edge.tail_silence_ms(48_000), 0);
}

#[test]
fn surround_channel_weighting_and_lfe_exclusion_in_8ch() {
    let frames = 48_000;
    let Ok(mut front_kernel) = StreamingLoudnessPreflightKernel::new(48_000.0, 8) else {
        assert_eq!(0, 1);
        return;
    };
    let front_sig = build_single_channel_sine(48_000.0, 1_000.0, 0.2, frames, 8, 0);
    assert!(front_kernel.process_block_rt(&front_sig).is_ok());
    let front_lufs = front_kernel.evaluate_platforms().integrated_lufs;

    let Ok(mut surround_kernel) = StreamingLoudnessPreflightKernel::new(48_000.0, 8) else {
        assert_eq!(0, 1);
        return;
    };
    let surround_sig = build_single_channel_sine(48_000.0, 1_000.0, 0.2, frames, 8, 4);
    assert!(surround_kernel.process_block_rt(&surround_sig).is_ok());
    let surround_lufs = surround_kernel.evaluate_platforms().integrated_lufs;

    let delta_lu = surround_lufs - front_lufs;
    assert!(delta_lu > 1.3 && delta_lu < 1.7);

    let Ok(mut lfe_kernel) = StreamingLoudnessPreflightKernel::new(48_000.0, 8) else {
        assert_eq!(0, 1);
        return;
    };
    let lfe_sig = build_single_channel_sine(48_000.0, 80.0, 0.5, frames, 8, 3);
    assert!(lfe_kernel.process_block_rt(&lfe_sig).is_ok());
    assert!(lfe_kernel.evaluate_platforms().integrated_lufs <= -100.0);
}

#[test]
fn chunk_size_invariance_and_reset_determinism() {
    let signal = build_sine(48_000.0, 1_000.0, 0.2, 48_000 * 3, 2);

    let Ok(mut full_kernel) = StreamingLoudnessPreflightKernel::new(48_000.0, 2) else {
        assert_eq!(0, 1);
        return;
    };
    assert!(full_kernel.process_block_rt(&signal).is_ok());
    let full_snap = full_kernel.evaluate_platforms();

    for chunk_frames in [1_usize, 64, 513] {
        let Ok(mut chunked_kernel) = StreamingLoudnessPreflightKernel::new(48_000.0, 2) else {
            assert_eq!(0, 1);
            return;
        };
        for chunk in signal.chunks(chunk_frames * 2) {
            assert!(chunked_kernel.process_block_rt(chunk).is_ok());
        }
        let chunked_snap = chunked_kernel.evaluate_platforms();
        assert_eq!(full_snap, chunked_snap);
    }

    full_kernel.reset();
    full_kernel.reset();
    assert_eq!(full_kernel.frames_processed(), 0);
    assert!(full_kernel.process_block_rt(&signal).is_ok());
    assert_eq!(full_kernel.evaluate_platforms(), full_snap);
}

#[test]
fn multi_sample_rate_and_histogram_saturation_stability() {
    let rates = [8_000.0_f32, 48_000.0, 96_000.0, 384_000.0];
    for rate in rates {
        let Ok(mut kernel) = StreamingLoudnessPreflightKernel::new(rate, 2) else {
            assert_eq!(0, 1);
            return;
        };
        let frames = (rate as usize) / 2;
        let tone = build_sine(rate, 500.0, 0.2, frames, 2);
        assert!(kernel.process_block_rt(&tone).is_ok());
        let snap = kernel.evaluate_platforms();
        assert!(snap.integrated_lufs.is_finite());
        assert!(snap.true_peak_dbtp.is_finite());
        assert!(snap.integrated_lufs > -20.0 && snap.integrated_lufs < -6.0);
    }

    let mut loud_analyzer = Bs1770LoudnessAnalyzer::new(48_000.0, 2);
    for i in 0..48_000_u64 {
        let phase = TAU * 1_000.0 * (i as f32) / 48_000.0;
        let sample = 100.0 * phase.sin();
        loud_analyzer.process_frame(&[sample, sample], i);
    }
    assert!(loud_analyzer.integrated_lufs().is_finite());
    assert!(loud_analyzer.integrated_lufs() > 20.0);

    let mut quiet_analyzer = Bs1770LoudnessAnalyzer::new(48_000.0, 2);
    for i in 0..48_000_u64 {
        quiet_analyzer.process_frame(&[1.0e-5, -1.0e-5], i);
    }
    assert!(quiet_analyzer.integrated_lufs() <= -70.0);
}
