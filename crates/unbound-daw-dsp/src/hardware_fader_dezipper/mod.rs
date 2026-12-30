pub mod bank_kernel;
pub mod interpolator;
pub mod takeover;
pub mod types;

pub use bank_kernel::HardwareFaderDezipperBank;
pub use types::{
    DENORMAL_FLUSH_THRESHOLD, DezipperCurveMode, DezipperError, HardwareTakeoverMode,
    LaneDezipperConfig, LaneTelemetry, MAX_DEZIPPER_LANES, MAX_SAMPLE_RATE_HZ, MIN_SAMPLE_RATE_HZ,
    SETTLE_EPSILON, flush_denormal, sanitize_clamped,
};

#[cfg(test)]
mod tests {
    use super::*;

    fn default_cfg(curve_mode: DezipperCurveMode) -> LaneDezipperConfig {
        LaneDezipperConfig {
            curve_mode,
            takeover_mode: HardwareTakeoverMode::ImmediateJump,
            smoothing_time_ms: 20.0_f32,
            max_slew_per_second: 50.0_f32,
            pickup_window: 0.02_f32,
            min_value: 0.0_f32,
            max_value: 1.0_f32,
        }
    }

    #[test]
    fn new_rejects_invalid_sample_rates() {
        let cfg = LaneDezipperConfig::default();
        assert!(HardwareFaderDezipperBank::new(0.0, 8, cfg).is_err());
        assert!(HardwareFaderDezipperBank::new(-48_000.0, 8, cfg).is_err());
        assert!(HardwareFaderDezipperBank::new(f32::NAN, 8, cfg).is_err());
        assert!(HardwareFaderDezipperBank::new(f32::INFINITY, 8, cfg).is_err());
        assert!(HardwareFaderDezipperBank::new(2_000_000.0, 8, cfg).is_err());
    }

    #[test]
    fn new_rejects_invalid_lane_counts() {
        let cfg = LaneDezipperConfig::default();
        assert!(HardwareFaderDezipperBank::new(48_000.0, 0, cfg).is_err());
        assert!(HardwareFaderDezipperBank::new(48_000.0, MAX_DEZIPPER_LANES + 1, cfg).is_err());
        assert!(HardwareFaderDezipperBank::new(48_000.0, MAX_DEZIPPER_LANES, cfg).is_ok());
    }

    #[test]
    fn new_rejects_non_finite_or_inverted_config() {
        let mut cfg = LaneDezipperConfig::default();
        cfg.smoothing_time_ms = f32::NAN;
        assert_eq!(
            HardwareFaderDezipperBank::new(48_000.0, 4, cfg).err(),
            Some(DezipperError::NonFiniteConfigParameter)
        );

        let mut inverted = LaneDezipperConfig::default();
        inverted.min_value = 1.0;
        inverted.max_value = 0.0;
        assert_eq!(
            HardwareFaderDezipperBank::new(48_000.0, 4, inverted).err(),
            Some(DezipperError::NonFiniteConfigParameter)
        );
    }

    #[test]
    fn lane_bounds_errors_are_reported() {
        let mut bank =
            HardwareFaderDezipperBank::new(48_000.0, 4, LaneDezipperConfig::default()).unwrap();
        let mut block = [0.0_f32; 16];
        assert!(
            bank.configure_lane(4, LaneDezipperConfig::default())
                .is_err()
        );
        assert!(bank.reset_lane(4, 0.5).is_err());
        assert!(bank.push_hardware_target(4, 0.5, true).is_err());
        assert!(bank.push_host_automation_value(4, 0.5).is_err());
        assert!(bank.process_lane_block(4, &mut block).is_err());
        assert!(bank.lane_telemetry(4).is_err());
    }

    #[test]
    fn step_response_suppresses_zipper_and_settles_all_four_curves() {
        let modes = [
            DezipperCurveMode::OnePoleExponential,
            DezipperCurveMode::LinearRamp,
            DezipperCurveMode::SlewRateLimited,
            DezipperCurveMode::CubicHermite,
        ];
        for mode in modes {
            let mut bank = HardwareFaderDezipperBank::new(48_000.0, 1, default_cfg(mode)).unwrap();
            bank.reset_lane(0, 0.0).unwrap();
            bank.push_hardware_target(0, 1.0, true).unwrap();

            let mut block = [0.0_f32; 4800];
            bank.process_lane_block(0, &mut block).unwrap();

            let mut max_delta = 0.0_f32;
            let mut prev = 0.0_f32;
            for &sample in &block {
                assert!(sample.is_finite());
                assert!((0.0..=1.0).contains(&sample));
                let delta = (sample - prev).abs();
                if delta > max_delta {
                    max_delta = delta;
                }
                prev = sample;
            }

            assert!(
                max_delta <= 0.004_f32,
                "mode {:?} max_delta {} exceeded 0.004",
                mode,
                max_delta
            );
            let final_err = (block[4799] - 1.0_f32).abs();
            assert!(
                final_err < 1.0e-4_f32,
                "mode {:?} final_err {} exceeded 1e-4",
                mode,
                final_err
            );
            let telemetry = bank.lane_telemetry(0).unwrap();
            assert!(telemetry.is_settled);
            assert!(telemetry.max_step_delta_seen <= 0.004_f32);
        }
    }

    #[test]
    fn cross_sample_rate_time_constant_consistency_exponential() {
        let rates = [44_100.0_f32, 48_000.0_f32, 96_000.0_f32, 192_000.0_f32];
        let mut values_at_10ms = [0.0_f32; 4];

        for (idx, &rate) in rates.iter().enumerate() {
            let mut bank = HardwareFaderDezipperBank::new(
                rate,
                1,
                default_cfg(DezipperCurveMode::OnePoleExponential),
            )
            .unwrap();
            bank.reset_lane(0, 0.0).unwrap();
            bank.push_hardware_target(0, 1.0, true).unwrap();
            let frames = (rate * 0.010_f32).round() as usize;
            let mut block = vec![0.0_f32; frames];
            bank.process_lane_block(0, &mut block).unwrap();
            values_at_10ms[idx] = block[frames - 1];
        }

        let reference = values_at_10ms[1];
        for (idx, &val) in values_at_10ms.iter().enumerate() {
            let diff = (val - reference).abs();
            assert!(
                diff < 0.015_f32,
                "rate {} diverged: val={} ref={} diff={}",
                rates[idx],
                val,
                reference,
                diff
            );
        }
    }

    #[test]
    fn cross_sample_rate_time_constant_consistency_linear_and_hermite() {
        let modes = [
            DezipperCurveMode::LinearRamp,
            DezipperCurveMode::CubicHermite,
        ];
        let rates = [44_100.0_f32, 48_000.0_f32, 96_000.0_f32, 192_000.0_f32];
        for mode in modes {
            let mut values = [0.0_f32; 4];
            for (idx, &rate) in rates.iter().enumerate() {
                let mut bank = HardwareFaderDezipperBank::new(rate, 1, default_cfg(mode)).unwrap();
                bank.reset_lane(0, 0.0).unwrap();
                bank.push_hardware_target(0, 1.0, true).unwrap();
                let frames = (rate * 0.010_f32).round() as usize;
                let mut block = vec![0.0_f32; frames];
                bank.process_lane_block(0, &mut block).unwrap();
                values[idx] = block[frames - 1];
            }
            let reference = values[1];
            for &val in &values {
                assert!((val - reference).abs() < 0.015_f32);
            }
        }
    }

    #[test]
    fn pickup_latch_blocks_until_crossing_window() {
        let cfg = LaneDezipperConfig {
            curve_mode: DezipperCurveMode::LinearRamp,
            takeover_mode: HardwareTakeoverMode::PickupLatch,
            smoothing_time_ms: 0.0_f32,
            max_slew_per_second: 100.0_f32,
            pickup_window: 0.03_f32,
            min_value: 0.0_f32,
            max_value: 1.0_f32,
        };
        let mut bank = HardwareFaderDezipperBank::new(48_000.0, 1, cfg).unwrap();
        bank.push_host_automation_value(0, 0.6_f32).unwrap();
        assert!(!bank.lane_telemetry(0).unwrap().is_latched);

        bank.push_hardware_target(0, 0.1_f32, true).unwrap();
        bank.push_hardware_target(0, 0.4_f32, true).unwrap();
        let t_before = bank.lane_telemetry(0).unwrap();
        assert!(!t_before.is_latched);
        assert!((t_before.target_value - 0.6_f32).abs() < 1.0e-5_f32);

        bank.push_hardware_target(0, 0.59_f32, true).unwrap();
        let t_after = bank.lane_telemetry(0).unwrap();
        assert!(t_after.is_latched);
        assert!((t_after.target_value - 0.59_f32).abs() < 1.0e-5_f32);
    }

    #[test]
    fn pickup_latch_handles_rapid_crossing_skip() {
        let cfg = LaneDezipperConfig {
            curve_mode: DezipperCurveMode::OnePoleExponential,
            takeover_mode: HardwareTakeoverMode::PickupLatch,
            smoothing_time_ms: 10.0_f32,
            max_slew_per_second: 50.0_f32,
            pickup_window: 0.01_f32,
            min_value: 0.0_f32,
            max_value: 1.0_f32,
        };
        let mut bank = HardwareFaderDezipperBank::new(48_000.0, 1, cfg).unwrap();
        bank.push_host_automation_value(0, 0.5_f32).unwrap();
        bank.push_hardware_target(0, 0.2_f32, true).unwrap();
        assert!(!bank.lane_telemetry(0).unwrap().is_latched);

        bank.push_hardware_target(0, 0.8_f32, true).unwrap();
        assert!(bank.lane_telemetry(0).unwrap().is_latched);
        assert!((bank.lane_telemetry(0).unwrap().target_value - 0.8_f32).abs() < 1.0e-5_f32);
    }

    #[test]
    fn value_scaling_moves_proportionally_then_latches() {
        let cfg = LaneDezipperConfig {
            curve_mode: DezipperCurveMode::LinearRamp,
            takeover_mode: HardwareTakeoverMode::ValueScaling,
            smoothing_time_ms: 0.0_f32,
            max_slew_per_second: 100.0_f32,
            pickup_window: 0.02_f32,
            min_value: 0.0_f32,
            max_value: 1.0_f32,
        };
        let mut bank = HardwareFaderDezipperBank::new(48_000.0, 1, cfg).unwrap();
        bank.push_host_automation_value(0, 0.8_f32).unwrap();
        bank.push_hardware_target(0, 0.0_f32, true).unwrap();
        assert!(!bank.lane_telemetry(0).unwrap().is_latched);

        bank.push_hardware_target(0, 0.5_f32, true).unwrap();
        let mid = bank.lane_telemetry(0).unwrap();
        assert!(!mid.is_latched);
        assert!((mid.target_value - 0.9_f32).abs() < 1.0e-4_f32);

        bank.push_hardware_target(0, 1.0_f32, true).unwrap();
        let top = bank.lane_telemetry(0).unwrap();
        assert!(top.is_latched);
        assert!((top.target_value - 1.0_f32).abs() < 1.0e-5_f32);
    }

    #[test]
    fn immediate_jump_always_latches_and_tracks_hardware() {
        let cfg = default_cfg(DezipperCurveMode::OnePoleExponential);
        let mut bank = HardwareFaderDezipperBank::new(48_000.0, 1, cfg).unwrap();
        bank.push_host_automation_value(0, 0.9_f32).unwrap();
        bank.push_hardware_target(0, 0.1_f32, true).unwrap();
        let t = bank.lane_telemetry(0).unwrap();
        assert!(t.is_latched);
        assert!((t.target_value - 0.1_f32).abs() < 1.0e-5_f32);
    }

    #[test]
    fn non_finite_and_denormal_inputs_are_immune() {
        let cfg = default_cfg(DezipperCurveMode::OnePoleExponential);
        let mut bank = HardwareFaderDezipperBank::new(48_000.0, 1, cfg).unwrap();
        bank.reset_lane(0, 0.4_f32).unwrap();

        bank.push_hardware_target(0, f32::NAN, true).unwrap();
        bank.push_hardware_target(0, f32::INFINITY, true).unwrap();
        bank.push_hardware_target(0, f32::NEG_INFINITY, true)
            .unwrap();
        let mut block = [0.0_f32; 64];
        bank.process_lane_block(0, &mut block).unwrap();
        for &s in &block {
            assert!(s.is_finite());
            assert!((0.0..=1.0).contains(&s));
        }

        bank.reset_lane(0, 1.0e-40_f32).unwrap();
        bank.push_hardware_target(0, 1.0e-40_f32, true).unwrap();
        bank.process_lane_block(0, &mut block).unwrap();
        for &s in &block {
            assert_eq!(s, 0.0_f32);
        }
    }

    #[test]
    fn interleaved_processing_matches_max_256_lanes() {
        let mut bank = HardwareFaderDezipperBank::new(
            48_000.0,
            MAX_DEZIPPER_LANES,
            default_cfg(DezipperCurveMode::OnePoleExponential),
        )
        .unwrap();
        for lane in 0..MAX_DEZIPPER_LANES {
            let target = (lane as f32) / ((MAX_DEZIPPER_LANES - 1) as f32);
            bank.push_hardware_target(lane, target, true).unwrap();
        }
        let frames = 128;
        let mut out = vec![0.0_f32; frames * MAX_DEZIPPER_LANES];
        bank.process_all_lanes_interleaved(frames, &mut out)
            .unwrap();

        for lane in 0..MAX_DEZIPPER_LANES {
            let first = out[lane];
            let last = out[(frames - 1) * MAX_DEZIPPER_LANES + lane];
            assert!(first.is_finite());
            assert!(last.is_finite());
            assert!(last >= first);
        }
    }

    #[test]
    fn interleaved_rejects_short_output_buffer() {
        let mut bank =
            HardwareFaderDezipperBank::new(48_000.0, 4, LaneDezipperConfig::default()).unwrap();
        let mut short = [0.0_f32; 15];
        assert!(bank.process_all_lanes_interleaved(4, &mut short).is_err());
    }

    #[test]
    fn set_sample_rate_recomputes_coefficients_preserving_state() {
        let mut bank =
            HardwareFaderDezipperBank::new(48_000.0, 1, default_cfg(DezipperCurveMode::LinearRamp))
                .unwrap();
        bank.reset_lane(0, 0.0).unwrap();
        bank.push_hardware_target(0, 1.0, true).unwrap();
        let mut half = [0.0_f32; 480];
        bank.process_lane_block(0, &mut half).unwrap();
        assert!((half[479] - 0.5_f32).abs() < 0.01_f32);

        bank.set_sample_rate(96_000.0).unwrap();
        let mut rest = [0.0_f32; 960];
        bank.process_lane_block(0, &mut rest).unwrap();
        assert!((rest[959] - 1.0_f32).abs() < 1.0e-4_f32);
    }

    #[test]
    fn custom_bipolar_range_is_clamped_properly() {
        let cfg = LaneDezipperConfig {
            curve_mode: DezipperCurveMode::SlewRateLimited,
            takeover_mode: HardwareTakeoverMode::ImmediateJump,
            smoothing_time_ms: 10.0_f32,
            max_slew_per_second: 200.0_f32,
            pickup_window: 0.05_f32,
            min_value: -1.0_f32,
            max_value: 1.0_f32,
        };
        let mut bank = HardwareFaderDezipperBank::new(48_000.0, 1, cfg).unwrap();
        bank.reset_lane(0, -1.5_f32).unwrap();
        assert_eq!(bank.lane_telemetry(0).unwrap().current_value, -1.0_f32);

        bank.push_hardware_target(0, 2.5_f32, true).unwrap();
        let mut block = [0.0_f32; 1024];
        bank.process_lane_block(0, &mut block).unwrap();
        assert_eq!(block[1023], 1.0_f32);
    }

    #[test]
    fn slew_rate_limiter_respects_configured_slope() {
        let cfg = LaneDezipperConfig {
            curve_mode: DezipperCurveMode::SlewRateLimited,
            takeover_mode: HardwareTakeoverMode::ImmediateJump,
            smoothing_time_ms: 0.0_f32,
            max_slew_per_second: 10.0_f32,
            pickup_window: 0.02_f32,
            min_value: 0.0_f32,
            max_value: 1.0_f32,
        };
        let mut bank = HardwareFaderDezipperBank::new(1000.0, 1, cfg).unwrap();
        bank.reset_lane(0, 0.0).unwrap();
        bank.push_hardware_target(0, 1.0, true).unwrap();

        let mut block = [0.0_f32; 50];
        bank.process_lane_block(0, &mut block).unwrap();
        assert!((block[49] - 0.5_f32).abs() < 1.0e-4_f32);
        assert!(
            (bank.lane_telemetry(0).unwrap().max_step_delta_seen - 0.01_f32).abs() < 1.0e-5_f32
        );
    }

    #[test]
    fn hot_path_runs_ten_thousand_frames_deterministically() {
        let mut bank = HardwareFaderDezipperBank::new(
            48_000.0,
            8,
            default_cfg(DezipperCurveMode::CubicHermite),
        )
        .unwrap();
        let mut scratch = [0.0_f32; 8 * 128];
        for block_idx in 0..80 {
            let target = ((block_idx % 10) as f32) * 0.1_f32;
            for lane in 0..8 {
                bank.push_hardware_target(lane, target, true).unwrap();
            }
            bank.process_all_lanes_interleaved(128, &mut scratch)
                .unwrap();
            for &sample in &scratch {
                assert!(sample.is_finite());
                assert!((0.0..=1.0).contains(&sample));
            }
        }
        assert!(bank.lane_telemetry(0).unwrap().current_value.is_finite());
    }
}
