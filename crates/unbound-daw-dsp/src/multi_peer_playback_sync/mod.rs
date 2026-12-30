pub mod lagrange_resampler;
pub mod pll_clock;
pub mod sync_kernel;
pub mod types;

pub use sync_kernel::MultiPeerPlaybackSyncKernel;
pub use types::{
    DENORMAL_FLUSH_THRESHOLD, MAX_SAMPLE_RATE_HZ, MIN_RING_FRAMES, MIN_SAMPLE_RATE_HZ,
    MultiPeerSyncConfig, MultiPeerSyncError, PeerClockSample, PeerSyncLockState,
    SyncTelemetrySnapshot,
};

#[cfg(test)]
mod tests {
    use super::*;
    use std::f64::consts::TAU;

    fn default_kernel() -> MultiPeerPlaybackSyncKernel {
        MultiPeerPlaybackSyncKernel::new(MultiPeerSyncConfig::default(), 4096).unwrap()
    }

    #[test]
    fn config_validation_rejects_bad_sample_rates() {
        let mut cfg = MultiPeerSyncConfig::default();
        cfg.sample_rate_hz = 0.0;
        assert_eq!(
            MultiPeerPlaybackSyncKernel::new(cfg, 256).err(),
            Some(MultiPeerSyncError::InvalidSampleRate(0.0))
        );
        cfg.sample_rate_hz = f32::NAN;
        assert!(MultiPeerPlaybackSyncKernel::new(cfg, 256).is_err());
        cfg.sample_rate_hz = 500_000.0;
        assert!(MultiPeerPlaybackSyncKernel::new(cfg, 256).is_err());
    }

    #[test]
    fn config_validation_rejects_invalid_thresholds_and_ring_size() {
        let mut cfg = MultiPeerSyncConfig::default();
        cfg.hard_resync_threshold_ms = cfg.lock_threshold_ms;
        assert_eq!(
            MultiPeerPlaybackSyncKernel::new(cfg, 256).err(),
            Some(MultiPeerSyncError::InvalidConfigParameter(
                "hard_resync_threshold_ms"
            ))
        );

        let cfg_ok = MultiPeerSyncConfig::default();
        assert_eq!(
            MultiPeerPlaybackSyncKernel::new(cfg_ok, 4).err(),
            Some(MultiPeerSyncError::InvalidConfigParameter(
                "max_ring_frames"
            ))
        );
    }

    #[test]
    fn error_display_and_std_error_trait_work() {
        let errs = [
            MultiPeerSyncError::InvalidSampleRate(123.0),
            MultiPeerSyncError::InvalidConfigParameter("max_drift_ppm"),
            MultiPeerSyncError::ChannelLengthMismatch,
            MultiPeerSyncError::NonMonotonicTimestamp,
        ];
        for e in errs {
            let msg = format!("{e}");
            assert!(!msg.is_empty());
            let _: &dyn std::error::Error = &e;
        }
    }

    #[test]
    fn ntp_four_timestamp_offset_and_rtt_accuracy() {
        let mut kernel = default_kernel();
        let sample = PeerClockSample {
            local_tx_us: 1_000_000,
            remote_rx_us: 1_010_500,
            remote_tx_us: 1_012_500,
            local_rx_us: 1_014_000,
            leader_playhead_frame: 48_000,
        };
        let tele = kernel.ingest_clock_sample(sample, 48_000).unwrap();
        assert!((tele.rtt_ms - 12.0).abs() < 0.05);
        assert!((tele.estimated_offset_ms - 4.5).abs() < 0.05);
    }

    #[test]
    fn ntp_rejects_non_monotonic_timestamps() {
        let mut kernel = default_kernel();
        let bad_local = PeerClockSample {
            local_tx_us: 2_000,
            remote_rx_us: 2_500,
            remote_tx_us: 2_600,
            local_rx_us: 1_500,
            leader_playhead_frame: 0,
        };
        assert_eq!(
            kernel.ingest_clock_sample(bad_local, 0),
            Err(MultiPeerSyncError::NonMonotonicTimestamp)
        );

        let bad_remote = PeerClockSample {
            local_tx_us: 2_000,
            remote_rx_us: 3_000,
            remote_tx_us: 2_900,
            local_rx_us: 5_000,
            leader_playhead_frame: 0,
        };
        assert_eq!(
            kernel.ingest_clock_sample(bad_remote, 0),
            Err(MultiPeerSyncError::NonMonotonicTimestamp)
        );

        let good = PeerClockSample {
            local_tx_us: 10_000,
            remote_rx_us: 11_000,
            remote_tx_us: 11_100,
            local_rx_us: 12_100,
            leader_playhead_frame: 100,
        };
        assert!(kernel.ingest_clock_sample(good, 100).is_ok());

        let backwards = PeerClockSample {
            local_tx_us: 9_000,
            remote_rx_us: 9_500,
            remote_tx_us: 9_600,
            local_rx_us: 10_500,
            leader_playhead_frame: 90,
        };
        assert_eq!(
            kernel.ingest_clock_sample(backwards, 90),
            Err(MultiPeerSyncError::NonMonotonicTimestamp)
        );
    }

    #[test]
    fn ntp_rejects_negative_rtt() {
        let mut kernel = default_kernel();
        let bad_rtt = PeerClockSample {
            local_tx_us: 1_000,
            remote_rx_us: 1_000,
            remote_tx_us: 5_000,
            local_rx_us: 2_000,
            leader_playhead_frame: 0,
        };
        assert_eq!(
            kernel.ingest_clock_sample(bad_rtt, 0),
            Err(MultiPeerSyncError::NonMonotonicTimestamp)
        );
    }

    #[test]
    fn pi_pll_converges_to_plus_150_ppm_closed_loop() {
        let cfg = MultiPeerSyncConfig {
            sample_rate_hz: 48_000.0,
            lock_threshold_ms: 2.0,
            hard_resync_threshold_ms: 50.0,
            max_drift_ppm: 500.0,
            proportional_gain: 18.0,
            integral_gain: 1.5,
            catchup_crossfade_frames: 256,
        };
        let mut kernel = MultiPeerPlaybackSyncKernel::new(cfg, 4096).unwrap();

        let dt_us = 200_000_u64;
        let rtt_half_us = 3_000_u64;
        let mut offset_us = 0.0_f64;
        let mut last_tele = kernel.telemetry();

        for k in 0..60_u64 {
            let t1 = 1_000_000 + k * dt_us;
            let t2 = (t1 as f64 + rtt_half_us as f64 + offset_us).round() as u64;
            let t3 = t2 + 500;
            let t4 = t1 + 2 * rtt_half_us + 500;
            let sample = PeerClockSample {
                local_tx_us: t1,
                remote_rx_us: t2,
                remote_tx_us: t3,
                local_rx_us: t4,
                leader_playhead_frame: k * 9_600,
            };
            last_tele = kernel.ingest_clock_sample(sample, k * 9_600).unwrap();
            let net_ppm = 150.0 - last_tele.drift_correction_ppm as f64;
            offset_us += net_ppm * 1.0e-6 * dt_us as f64;
        }

        assert!(
            (last_tele.drift_correction_ppm - 150.0).abs() <= 5.0,
            "expected ~150 ppm, got {}",
            last_tele.drift_correction_ppm
        );
        assert_eq!(last_tele.lock_state, PeerSyncLockState::Locked);
    }

    #[test]
    fn pi_pll_converges_to_plus_150_ppm_open_loop_drift() {
        let mut kernel =
            MultiPeerPlaybackSyncKernel::new(MultiPeerSyncConfig::default(), 4096).unwrap();
        let dt_us = 100_000_u64;
        let mut offset_us = 0.0_f64;
        let mut tele = kernel.telemetry();

        for k in 0..60_u64 {
            let t1 = 1_000_000 + k * dt_us;
            let t2 = (t1 as f64 + 4_000.0 + offset_us).round() as u64;
            let t3 = t2 + 200;
            let t4 = t1 + 8_200;
            let sample = PeerClockSample {
                local_tx_us: t1,
                remote_rx_us: t2,
                remote_tx_us: t3,
                local_rx_us: t4,
                leader_playhead_frame: k * 4_800,
            };
            tele = kernel.ingest_clock_sample(sample, k * 4_800).unwrap();
            offset_us += 150.0 * 1.0e-6 * dt_us as f64;
        }

        assert!(
            tele.drift_correction_ppm > 100.0 && tele.drift_correction_ppm <= 500.0,
            "unexpected drift {}",
            tele.drift_correction_ppm
        );
    }

    #[test]
    fn pi_pll_clamps_to_max_drift_ppm() {
        let cfg = MultiPeerSyncConfig {
            max_drift_ppm: 250.0,
            hard_resync_threshold_ms: 500.0,
            proportional_gain: 50.0,
            integral_gain: 10.0,
            ..MultiPeerSyncConfig::default()
        };
        let mut kernel = MultiPeerPlaybackSyncKernel::new(cfg, 4096).unwrap();
        let sample = PeerClockSample {
            local_tx_us: 1_000_000,
            remote_rx_us: 1_105_000,
            remote_tx_us: 1_105_500,
            local_rx_us: 1_010_500,
            leader_playhead_frame: 10_000,
        };
        let tele = kernel.ingest_clock_sample(sample, 10_000).unwrap();
        assert!((tele.drift_correction_ppm - 250.0).abs() < 1.0e-4);
        assert!((tele.resample_ratio - 1.00025).abs() < 1.0e-9);
    }

    #[test]
    fn lagrange4_exact_at_integer_and_cubic_points() {
        let f = |x: f64| 0.25 * x * x * x - 0.5 * x * x + 1.2 * x - 0.3;
        let xm1 = f(-1.0) as f32;
        let x0 = f(0.0) as f32;
        let x1 = f(1.0) as f32;
        let x2 = f(2.0) as f32;
        assert!(
            (lagrange_resampler::lagrange4_interpolate(xm1, x0, x1, x2, 0.0) - x0).abs() < 1e-6
        );
        assert!(
            (lagrange_resampler::lagrange4_interpolate(xm1, x0, x1, x2, 1.0) - x1).abs() < 1e-6
        );
        for step in 1..10 {
            let t = step as f64 / 10.0;
            let got = lagrange_resampler::lagrange4_interpolate(xm1, x0, x1, x2, t) as f64;
            let exp = f(t);
            assert!((got - exp).abs() < 1e-5, "t={t}: got={got}, exp={exp}");
        }
    }

    #[test]
    fn lagrange4_sine_fidelity_at_plus_200_ppm() {
        let cfg = MultiPeerSyncConfig {
            sample_rate_hz: 48_000.0,
            max_drift_ppm: 500.0,
            proportional_gain: 20.0,
            integral_gain: 0.0,
            hard_resync_threshold_ms: 100.0,
            ..MultiPeerSyncConfig::default()
        };
        let mut kernel = MultiPeerPlaybackSyncKernel::new(cfg, 8192).unwrap();
        let sample = PeerClockSample {
            local_tx_us: 1_000_000,
            remote_rx_us: 1_012_000,
            remote_tx_us: 1_012_500,
            local_rx_us: 1_004_500,
            leader_playhead_frame: 0,
        };
        let tele = kernel.ingest_clock_sample(sample, 0).unwrap();
        assert!((tele.resample_ratio - 1.0002).abs() < 1.0e-6);

        let frames = 4800_usize;
        let freq = 1000.0_f64;
        let sr = 48_000.0_f64;
        let in_l: Vec<f32> = (0..frames)
            .map(|n| (TAU * freq * n as f64 / sr).sin() as f32)
            .collect();
        let in_r = in_l.clone();
        let mut out_l = vec![0.0_f32; frames];
        let mut out_r = vec![0.0_f32; frames];

        kernel
            .process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)
            .unwrap();

        let omega = TAU * freq * 1.0002 / sr;
        let max_theoretical_d2 = 2.0 * (1.0 - omega.cos()) as f32;
        let mut max_d2 = 0.0_f32;
        for i in 16..(frames - 1) {
            assert!(out_l[i].is_finite() && out_r[i].is_finite());
            let d2 = (out_l[i + 1] - 2.0 * out_l[i] + out_l[i - 1]).abs();
            if d2 > max_d2 {
                max_d2 = d2;
            }
        }
        assert!(
            max_d2 <= max_theoretical_d2 * 1.5,
            "max_d2={max_d2}, limit={}",
            max_theoretical_d2 * 1.5
        );
    }

    #[test]
    fn hard_catchup_fade_prevents_click_and_counts_resyncs() {
        let cfg = MultiPeerSyncConfig {
            hard_resync_threshold_ms: 50.0,
            catchup_crossfade_frames: 256,
            ..MultiPeerSyncConfig::default()
        };
        let mut kernel = MultiPeerPlaybackSyncKernel::new(cfg, 4096).unwrap();

        let warm_in = vec![0.9_f32; 512];
        let mut warm_out_l = vec![0.0_f32; 512];
        let mut warm_out_r = vec![0.0_f32; 512];
        kernel
            .process_stereo_block(&warm_in, &warm_in, &mut warm_out_l, &mut warm_out_r)
            .unwrap();

        let big_jump = PeerClockSample {
            local_tx_us: 1_000_000,
            remote_rx_us: 1_082_000,
            remote_tx_us: 1_082_500,
            local_rx_us: 1_004_500,
            leader_playhead_frame: 4_000,
        };
        let tele = kernel.ingest_clock_sample(big_jump, 512).unwrap();
        assert_eq!(tele.lock_state, PeerSyncLockState::HardCatchupFade);
        assert_eq!(tele.total_hard_resyncs, 1);

        let after_in = vec![-0.9_f32; 512];
        let mut after_out_l = vec![0.0_f32; 512];
        let mut after_out_r = vec![0.0_f32; 512];
        let post_tele = kernel
            .process_stereo_block(&after_in, &after_in, &mut after_out_l, &mut after_out_r)
            .unwrap();

        let prev_end = warm_out_l[511];
        let mut max_step = (after_out_l[0] - prev_end).abs();
        for i in 1..256 {
            let step = (after_out_l[i] - after_out_l[i - 1]).abs();
            if step > max_step {
                max_step = step;
            }
        }
        assert!(max_step < 0.15, "click detected: max_step={max_step}");
        assert_ne!(post_tele.lock_state, PeerSyncLockState::HardCatchupFade);
    }

    #[test]
    fn non_finite_and_denormal_inputs_are_flushed_to_zero() {
        let mut kernel = default_kernel();
        let in_l = [
            f32::NAN,
            f32::INFINITY,
            f32::NEG_INFINITY,
            1.0e-40_f32,
            -1.0e-30_f32,
            0.0,
            0.25,
            -0.25,
        ];
        let in_r = in_l;
        let mut out_l = [0.0_f32; 8];
        let mut out_r = [0.0_f32; 8];
        kernel
            .process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)
            .unwrap();

        for i in 0..8 {
            assert!(out_l[i].is_finite());
            assert!(out_r[i].is_finite());
            assert!(out_l[i] == 0.0 || out_l[i].abs() >= DENORMAL_FLUSH_THRESHOLD);
            assert!(out_r[i] == 0.0 || out_r[i].abs() >= DENORMAL_FLUSH_THRESHOLD);
        }
    }

    #[test]
    fn process_stereo_block_rejects_mismatched_buffer_lengths() {
        let mut kernel = default_kernel();
        let a = [0.0_f32; 16];
        let b = [0.0_f32; 15];
        let mut c = [0.0_f32; 16];
        let mut d = [0.0_f32; 16];
        assert_eq!(
            kernel.process_stereo_block(&a, &b, &mut c, &mut d),
            Err(MultiPeerSyncError::ChannelLengthMismatch)
        );
    }

    #[test]
    fn sustained_12000_frame_processing_stays_bounded_and_finite() {
        let mut kernel = default_kernel();
        let in_l: Vec<f32> = (0..128)
            .map(|n| (TAU * 440.0 * n as f64 / 48_000.0).sin() as f32)
            .collect();
        let in_r = in_l.clone();
        let mut out_l = vec![0.0_f32; 128];
        let mut out_r = vec![0.0_f32; 128];

        for _ in 0..100 {
            kernel
                .process_stereo_block(&in_l, &in_r, &mut out_l, &mut out_r)
                .unwrap();
            for &s in &out_l {
                assert!(s.is_finite());
                assert!(s.abs() < 1.2);
            }
        }
    }

    #[test]
    fn reset_restores_free_running_clean_state() {
        let mut kernel = default_kernel();
        let sample = PeerClockSample {
            local_tx_us: 1_000_000,
            remote_rx_us: 1_080_000,
            remote_tx_us: 1_080_500,
            local_rx_us: 1_004_500,
            leader_playhead_frame: 1000,
        };
        let _ = kernel.ingest_clock_sample(sample, 1000).unwrap();
        assert_eq!(kernel.telemetry().total_hard_resyncs, 1);

        kernel.reset();
        let tele = kernel.telemetry();
        assert_eq!(tele.lock_state, PeerSyncLockState::FreeRunning);
        assert_eq!(tele.estimated_offset_ms, 0.0);
        assert_eq!(tele.rtt_ms, 0.0);
        assert_eq!(tele.drift_correction_ppm, 0.0);
        assert_eq!(tele.resample_ratio, 1.0);
        assert_eq!(tele.total_hard_resyncs, 0);
    }

    #[test]
    fn negative_clock_offset_estimated_accurately() {
        let mut kernel = default_kernel();
        let sample = PeerClockSample {
            local_tx_us: 2_000_000,
            remote_rx_us: 1_998_500,
            remote_tx_us: 1_999_500,
            local_rx_us: 2_011_000,
            leader_playhead_frame: 5_000,
        };
        let tele = kernel.ingest_clock_sample(sample, 5_000).unwrap();
        assert!((tele.rtt_ms - 10.0).abs() < 0.05);
        assert!((tele.estimated_offset_ms + 6.5).abs() < 0.05);
    }
}
