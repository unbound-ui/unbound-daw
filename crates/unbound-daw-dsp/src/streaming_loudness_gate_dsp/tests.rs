use std::f32::consts::TAU;

use crate::streaming_loudness_gate_dsp::{
    ALL_STREAMING_PLATFORM_TARGETS, DENORMAL_FLUSH_THRESHOLD, GateVerdict, MAX_PREFLIGHT_CHANNELS,
    PreflightDspError, StreamingLoudnessPreflightKernel, StreamingPlatformTarget,
    platform_label_zh, platform_spec,
};

fn generate_sine_stereo(
    sample_rate_hz: f32,
    freq_hz: f32,
    amplitude: f32,
    frames: usize,
) -> Vec<f32> {
    let mut out = Vec::with_capacity(frames * 2);
    for i in 0..frames {
        let phase = TAU * freq_hz * (i as f32) / sample_rate_hz;
        let sample = amplitude * phase.sin();
        out.push(sample);
        out.push(sample);
    }
    out
}

#[test]
fn validates_constructor_and_buffer_errors() {
    assert_eq!(
        StreamingLoudnessPreflightKernel::new(0.0, 2).err(),
        Some(PreflightDspError::InvalidSampleRate(0.0))
    );
    assert!(matches!(
        StreamingLoudnessPreflightKernel::new(f32::NAN, 2).err(),
        Some(PreflightDspError::InvalidSampleRate(rate)) if rate.is_nan()
    ));
    assert_eq!(
        StreamingLoudnessPreflightKernel::new(48_000.0, 0).err(),
        Some(PreflightDspError::ChannelCountOutOfRange(0))
    );
    assert_eq!(
        StreamingLoudnessPreflightKernel::new(48_000.0, MAX_PREFLIGHT_CHANNELS + 1).err(),
        Some(PreflightDspError::ChannelCountOutOfRange(
            MAX_PREFLIGHT_CHANNELS + 1
        ))
    );
    let mut kernel = match StreamingLoudnessPreflightKernel::new(48_000.0, 2) {
        Ok(k) => k,
        Err(err) => {
            assert_eq!(err, PreflightDspError::BufferLengthMismatch);
            return;
        }
    };
    assert_eq!(
        kernel.process_block_rt(&[0.1, 0.2, 0.3]).err(),
        Some(PreflightDspError::BufferLengthMismatch)
    );
}

#[test]
fn platform_specs_cover_all_eight_targets_with_zh_labels() {
    assert_eq!(ALL_STREAMING_PLATFORM_TARGETS.len(), 8);
    for target in ALL_STREAMING_PLATFORM_TARGETS {
        let spec = platform_spec(target);
        assert_eq!(spec.target, target);
        assert!(spec.target_lufs <= -10.0 && spec.target_lufs >= -25.0);
        assert!(spec.max_true_peak_dbtp <= -0.5);
        assert!(spec.max_lra_lu > 0.0);
        assert!(!platform_label_zh(target).is_empty());
    }
}

#[test]
fn sanitizes_non_finite_and_flushes_denormals() {
    let Ok(mut kernel) = StreamingLoudnessPreflightKernel::new(48_000.0, 2) else {
        assert!(false);
        return;
    };
    let block = [
        f32::NAN,
        f32::INFINITY,
        f32::NEG_INFINITY,
        DENORMAL_FLUSH_THRESHOLD * 0.1,
        -DENORMAL_FLUSH_THRESHOLD * 0.5,
        0.25,
    ];
    assert!(kernel.process_block_rt(&block).is_ok());
    let snap = kernel.evaluate_platforms();
    assert_eq!(snap.sanitized_non_finite_count, 3);
    assert!(snap.integrated_lufs.is_finite());
    assert!(snap.true_peak_dbtp.is_finite());
    assert!(snap.dc_offset_max_abs.is_finite());
    assert_eq!(kernel.last_samples(), &[0.0, 0.25]);
    assert_eq!(
        kernel
            .evaluate_gate(StreamingPlatformTarget::SpotifyStandard)
            .verdict,
        GateVerdict::Reject
    );
}

#[test]
fn measures_silence_with_zero_clips_and_full_head_tail() {
    let Ok(mut kernel) = StreamingLoudnessPreflightKernel::new(48_000.0, 2) else {
        assert!(false);
        return;
    };
    let silence = vec![0.0_f32; 48_000 * 2];
    assert!(kernel.process_block_rt(&silence).is_ok());
    let snap = kernel.evaluate_platforms();
    assert_eq!(snap.frames_processed, 48_000);
    assert_eq!(snap.clipped_samples, 0);
    assert_eq!(snap.intersample_peak_events, 0);
    assert_eq!(snap.dc_offset_max_abs, 0.0);
    assert_eq!(snap.head_silence_ms, 1000);
    assert_eq!(snap.tail_silence_ms, 1000);
    assert!(snap.integrated_lufs <= -100.0);
    assert!(snap.true_peak_dbtp <= -100.0);
}

#[test]
fn detects_dc_offset_accurately() {
    let Ok(mut kernel) = StreamingLoudnessPreflightKernel::new(48_000.0, 2) else {
        assert!(false);
        return;
    };
    let mut block = Vec::with_capacity(4_800 * 2);
    for _ in 0..4_800 {
        block.push(0.125);
        block.push(-0.025);
    }
    assert!(kernel.process_block_rt(&block).is_ok());
    let snap = kernel.evaluate_platforms();
    assert!((snap.dc_offset_max_abs - 0.125).abs() < 1.0e-5);
    assert_eq!(
        kernel
            .evaluate_gate(StreamingPlatformTarget::SpotifyStandard)
            .verdict,
        GateVerdict::Warning
    );
}

#[test]
fn detects_sample_clipping_and_rejects_gate() {
    let Ok(mut kernel) = StreamingLoudnessPreflightKernel::new(48_000.0, 2) else {
        assert!(false);
        return;
    };
    let block = [0.5, 0.5, 1.0, -1.05, 0.2, -0.2];
    assert!(kernel.process_block_rt(&block).is_ok());
    let snap = kernel.evaluate_platforms();
    assert_eq!(snap.clipped_samples, 2);
    assert_eq!(
        kernel
            .evaluate_gate(StreamingPlatformTarget::AppleMusicSoundCheck)
            .verdict,
        GateVerdict::Reject
    );
}

#[test]
fn detects_intersample_peak_exceeding_zero_dbtp() {
    let Ok(mut kernel) = StreamingLoudnessPreflightKernel::new(48_000.0, 1) else {
        assert!(false);
        return;
    };
    let mono: Vec<f32> = (0..256)
        .map(|idx| match idx % 4 {
            0 | 1 => 0.99,
            _ => -0.99,
        })
        .collect();
    assert!(kernel.process_block_rt(&mono).is_ok());
    let snap = kernel.evaluate_platforms();
    assert!(snap.true_peak_dbtp > 0.0);
    assert!(snap.intersample_peak_events >= 1);
    assert_eq!(snap.clipped_samples, 0);
}

#[test]
fn measures_head_and_tail_silence_windows() {
    let Ok(mut kernel) = StreamingLoudnessPreflightKernel::new(48_000.0, 2) else {
        assert!(false);
        return;
    };
    let head = vec![0.0_f32; 4_800 * 2];
    let body = generate_sine_stereo(48_000.0, 1_000.0, 0.2, 24_000);
    let tail = vec![0.0_f32; 9_600 * 2];
    assert!(kernel.process_block_rt(&head).is_ok());
    assert!(kernel.process_block_rt(&body).is_ok());
    assert!(kernel.process_block_rt(&tail).is_ok());
    let snap = kernel.evaluate_platforms();
    assert_eq!(snap.head_silence_ms, 100);
    assert_eq!(snap.tail_silence_ms, 200);
}

#[test]
fn tracks_integrated_momentary_short_term_lufs_and_normalization() {
    let Ok(mut kernel) = StreamingLoudnessPreflightKernel::new(48_000.0, 2) else {
        assert!(false);
        return;
    };
    let tone = generate_sine_stereo(48_000.0, 1_000.0, 0.25, 48_000 * 4);
    for chunk in tone.chunks(512 * 2) {
        assert!(kernel.process_block_rt(chunk).is_ok());
    }
    let snap = kernel.evaluate_platforms();
    assert!(snap.integrated_lufs > -16.0 && snap.integrated_lufs < -8.0);
    assert!(snap.momentary_max_lufs >= snap.integrated_lufs - 0.5);
    assert!(snap.short_term_max_lufs >= snap.integrated_lufs - 0.5);
    assert_eq!(snap.platform_outcomes.len(), 8);

    if let Some(spotify) = snap
        .platform_outcomes
        .get(&StreamingPlatformTarget::SpotifyStandard)
    {
        assert!(spotify.dynamic_penalty_applied);
        assert!(spotify.gain_adjustment_db < 0.0);
        assert!((spotify.projected_lufs - (-14.0)).abs() < 0.1);
    } else {
        assert!(false);
    }

    if let Some(ebu) = snap
        .platform_outcomes
        .get(&StreamingPlatformTarget::EbuR128Broadcast)
    {
        assert!(ebu.gain_adjustment_db < -5.0);
        assert!(ebu.passes_true_peak);
    } else {
        assert!(false);
    }
}

#[test]
fn measures_loudness_range_for_dynamic_program_material() {
    let Ok(mut kernel) = StreamingLoudnessPreflightKernel::new(48_000.0, 2) else {
        assert!(false);
        return;
    };
    let quiet = generate_sine_stereo(48_000.0, 1_000.0, 0.05, 48_000 * 4);
    let loud = generate_sine_stereo(48_000.0, 1_000.0, 0.4, 48_000 * 4);
    assert!(kernel.process_block_rt(&quiet).is_ok());
    assert!(kernel.process_block_rt(&loud).is_ok());
    let snap = kernel.evaluate_platforms();
    assert!(snap.lra_lu > 5.0);
}

#[test]
fn supports_multichannel_lfe_excluded_up_to_eight_channels() {
    let Ok(mut kernel) = StreamingLoudnessPreflightKernel::new(48_000.0, 6) else {
        assert!(false);
        return;
    };
    let frames = 48_000;
    let mut lfe_only = vec![0.0_f32; frames * 6];
    for f in 0..frames {
        let phase = TAU * 60.0 * (f as f32) / 48_000.0;
        lfe_only[f * 6 + 3] = 0.5 * phase.sin();
    }
    assert!(kernel.process_block_rt(&lfe_only).is_ok());
    let snap = kernel.evaluate_platforms();
    assert_eq!(snap.channels, 6);
    assert!(snap.integrated_lufs <= -100.0);
}

#[test]
fn reset_clears_all_accumulators_and_states() {
    let Ok(mut kernel) = StreamingLoudnessPreflightKernel::new(48_000.0, 2) else {
        assert!(false);
        return;
    };
    let block = [1.5, f32::NAN, -1.2, 0.8];
    assert!(kernel.process_block_rt(&block).is_ok());
    kernel.reset();
    let snap = kernel.evaluate_platforms();
    assert_eq!(snap.frames_processed, 0);
    assert_eq!(snap.clipped_samples, 0);
    assert_eq!(snap.intersample_peak_events, 0);
    assert_eq!(snap.sanitized_non_finite_count, 0);
    assert_eq!(snap.dc_offset_max_abs, 0.0);
    assert_eq!(kernel.last_samples(), &[0.0, 0.0]);
}

#[test]
fn sustained_rt_processing_over_ten_thousand_frames() {
    let Ok(mut kernel) = StreamingLoudnessPreflightKernel::new(48_000.0, 2) else {
        assert!(false);
        return;
    };
    let chunk = generate_sine_stereo(48_000.0, 440.0, 0.15, 256);
    for _ in 0..50 {
        assert!(kernel.process_block_rt(&chunk).is_ok());
    }
    let snap = kernel.evaluate_platforms();
    assert_eq!(snap.frames_processed, 12_800);
    assert!(snap.integrated_lufs.is_finite());
    assert!(snap.true_peak_dbtp.is_finite());
}

#[test]
fn gate_passes_clean_compliant_signal() {
    let Ok(mut kernel) = StreamingLoudnessPreflightKernel::new(48_000.0, 2) else {
        assert!(false);
        return;
    };
    let tone = generate_sine_stereo(48_000.0, 1_000.0, 0.1, 48_000 * 2);
    assert!(kernel.process_block_rt(&tone).is_ok());
    let status = kernel.evaluate_gate(StreamingPlatformTarget::SpotifyStandard);
    assert_eq!(status.verdict, GateVerdict::Pass);
    assert!(status.outcome.passes_true_peak);
    assert!(status.outcome.passes_lra);
}
