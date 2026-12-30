pub mod buffer_switch;
pub mod low_latency_policy;
pub mod monitor_bus;
pub mod subblock_scheduler;

pub use buffer_switch::{
    BUFFER_SWITCH_CROSSFADE_FRAMES, BufferStateSnapshot, BufferSwitchCrossfader, BufferSwitchError,
    BufferSwitchOutcome, BufferSwitchState, CrossfadeCurve, MAX_SWITCH_RENDER_FRAMES,
};
pub use low_latency_policy::{
    BufferTier, BypassDecision, BypassEvaluationReport, BypassReason,
    DEFAULT_SAFE_PLUGIN_LATENCY_MS, DYNAMIC_SWITCH_BUFFER_SIZES, LOW_LATENCY_BUFFER_SIZES,
    LowLatencyBudgetModel, LowLatencyPolicyError, PluginLatencyEntry, RecordingBypassTable,
    SUPPORTED_SAMPLE_RATES, should_bypass_plugin_rt,
};
pub use monitor_bus::{
    DEFAULT_MONITOR_SMOOTH_MS, DirectMonitorBus, DirectMonitorInputProducer, DirectMonitorMode,
    MAX_MONITOR_CHANNELS, MAX_MONITOR_GAIN, MIN_MONITOR_RING_FRAMES, MonitorBusError,
    MonitorMixStats, MonitorPushStats, MonitorTrackChannel, StereoSample,
    create_direct_monitor_pair,
};
pub use subblock_scheduler::{
    AUTOMATION_GRID_FRAMES, CALLBACK_HISTOGRAM_BUCKETS, DEFAULT_MAX_SUBBLOCK_FRAMES,
    MAX_SUBBLOCKS_PER_CALLBACK, ScheduleOutcome, SchedulerError, SubblockScheduler, SubblockSlice,
    SubblockTimingStats,
};

#[cfg(test)]
mod tests {
    use std::f64::consts::TAU;
    use std::time::Instant;

    use assert_no_alloc::assert_no_alloc;

    use super::*;

    fn linear_to_dbfs(value: f32) -> f64 {
        if value <= 0.0 {
            -160.0
        } else {
            20.0 * f64::from(value).log10()
        }
    }

    #[test]
    fn low_latency_policy_covers_all_tiers_and_32_sample_budget() {
        for &frames in &LOW_LATENCY_BUFFER_SIZES {
            let tier = BufferTier::from_frames(frames).unwrap_or(BufferTier::Frames128);
            assert_eq!(tier.frames(), frames);
            let model = LowLatencyBudgetModel::new(48_000, tier).unwrap_or(
                LowLatencyBudgetModel::from_raw(48_000, 128).unwrap_or_else(|_| unreachable!()),
            );
            assert!(model.callback_budget_us() > 0.0);
            assert!(model.safe_headroom_us() < model.critical_ceiling_us());
            assert!(model.critical_ceiling_us() < model.callback_budget_us());
        }

        let model_32 =
            LowLatencyBudgetModel::from_raw(48_000, 32).unwrap_or_else(|_| unreachable!());
        assert!((model_32.callback_budget_ms() - 0.666_666_666_7).abs() < 1.0e-4);
        assert_eq!(model_32.direct_monitor_max_loopback_frames(), 64);
        assert!(model_32.direct_monitor_max_loopback_ms() <= 1.334);
        assert!(BufferTier::Frames32.is_dynamic_switch_tier());
        assert!(BufferTier::Frames64.is_dynamic_switch_tier());
        assert!(BufferTier::Frames128.is_dynamic_switch_tier());
        assert!(BufferTier::Frames256.is_dynamic_switch_tier());
        assert!(!BufferTier::Frames512.is_dynamic_switch_tier());
        assert!(!BufferTier::Frames1024.is_dynamic_switch_tier());
    }

    #[test]
    fn recording_bypass_table_bypasses_only_non_essential_high_latency_armed_plugins() {
        let budget = LowLatencyBudgetModel::from_raw(48_000, 32).unwrap_or_else(|_| unreachable!());
        let mut table = RecordingBypassTable::with_default_threshold(budget);
        table.set_track_armed(1, true);
        table.set_track_armed(2, false);

        table.register_plugin(PluginLatencyEntry {
            plugin_id: 101,
            track_id: 1,
            latency_frames: 512,
            is_essential_for_monitoring: false,
        });
        table.register_plugin(PluginLatencyEntry {
            plugin_id: 102,
            track_id: 1,
            latency_frames: 32,
            is_essential_for_monitoring: false,
        });
        table.register_plugin(PluginLatencyEntry {
            plugin_id: 103,
            track_id: 1,
            latency_frames: 256,
            is_essential_for_monitoring: true,
        });
        table.register_plugin(PluginLatencyEntry {
            plugin_id: 201,
            track_id: 2,
            latency_frames: 1024,
            is_essential_for_monitoring: false,
        });

        let report = table.evaluate_all();
        assert_eq!(report.bypassed_count, 1);
        assert_eq!(report.saved_latency_frames, 512);
        assert!(report.decisions.get(&101).is_some_and(|d| d.should_bypass));
        assert!(
            report
                .decisions
                .get(&102)
                .is_some_and(|d| !d.should_bypass && d.reason == BypassReason::WithinLatencyBudget)
        );
        assert!(report.decisions.get(&103).is_some_and(|d| {
            !d.should_bypass && d.reason == BypassReason::EssentialMonitoringPlugin
        }));
        assert!(
            report
                .decisions
                .get(&201)
                .is_some_and(|d| !d.should_bypass && d.reason == BypassReason::TrackNotArmed)
        );

        let rt_bypass = assert_no_alloc(|| should_bypass_plugin_rt(true, 512, false, 96));
        assert!(rt_bypass);
    }

    #[test]
    fn ac1_subblock_scheduler_32_sample_48khz_10000_callbacks_stable_and_zero_alloc() {
        let mut scheduler = SubblockScheduler::standard();
        let mut stats = SubblockTimingStats::new(0.25);
        let mut total_rendered_frames = 0u64;
        let mut work_min_frames = usize::MAX;
        let mut work_max_frames = 0usize;
        let mut acc = 0.0_f64;

        let mut legacy_cursor = 128usize;
        let mut legacy_max_work = 0usize;
        let mut legacy_min_work = usize::MAX;

        assert_no_alloc(|| {
            for _ in 0..10_000usize {
                let mut legacy_work = 0usize;
                let mut rem = 32usize;
                while rem > 0 {
                    if legacy_cursor >= 128 {
                        legacy_cursor = 0;
                        legacy_work += 128;
                    }
                    let take = rem.min(128 - legacy_cursor);
                    legacy_cursor += take;
                    rem -= take;
                }
                legacy_max_work = legacy_max_work.max(legacy_work);
                legacy_min_work = legacy_min_work.min(legacy_work);

                let t0 = Instant::now();
                let mut callback_work = 0usize;
                let outcome = scheduler.process_callback(32, |slice| {
                    callback_work += slice.len;
                    for i in 0..slice.len {
                        let phase = ((slice.abs_start_frame + i as u64) as f64) * 0.01;
                        acc += phase.sin() * 1.0e-6;
                    }
                });
                let elapsed_us = t0.elapsed().as_secs_f64() * 1_000_000.0;
                stats.record_us(elapsed_us);

                assert_eq!(outcome.callback_frames, 32);
                assert_eq!(callback_work, 32);
                work_min_frames = work_min_frames.min(callback_work);
                work_max_frames = work_max_frames.max(callback_work);
                total_rendered_frames += outcome.callback_frames as u64;
            }
        });

        assert!(acc.is_finite());
        assert_eq!(total_rendered_frames, 320_000);
        assert_eq!(scheduler.total_callbacks(), 10_000);
        assert_eq!(work_min_frames, 32);
        assert_eq!(work_max_frames, 32);
        assert_eq!(legacy_min_work, 0);
        assert_eq!(legacy_max_work, 128);
        assert_eq!(stats.total_samples(), 10_000);
        assert!(stats.p99_us() < 666.667);
    }

    #[test]
    fn ac2_direct_monitor_loopback_latency_within_two_buffers_and_zero_alloc() {
        let (mut input, mut bus) = create_direct_monitor_pair(48_000, BufferTier::Frames32, 512)
            .unwrap_or_else(|_| unreachable!());
        bus.set_global_mode(DirectMonitorMode::DirectZeroLatency);
        if let Ok(ch) = bus.channel_mut(0) {
            ch.set_armed(true);
            ch.set_mode(DirectMonitorMode::DirectZeroLatency);
            ch.set_target_gain(1.0);
            ch.set_target_pan(0.0);
            ch.snap_parameters();
        }

        let mut in_l = [0.0_f32; 32];
        let mut in_r = [0.0_f32; 32];
        let mut out_l = [0.0_f32; 32];
        let mut out_r = [0.0_f32; 32];

        let mut detected_latency_frames = None;
        let impulse_send_frame = 32usize;

        assert_no_alloc(|| {
            for block in 0..4usize {
                in_l.fill(0.0);
                in_r.fill(0.0);
                if block == 1 {
                    in_l[0] = 1.0;
                    in_r[0] = 1.0;
                }
                let push_stats = input.push_planar_stereo(&in_l, &in_r);
                assert_eq!(push_stats.frames_pushed, 32);
                assert_eq!(push_stats.frames_dropped, 0);

                out_l.fill(0.0);
                out_r.fill(0.0);
                let mix_stats = bus.mix_into_output(&mut out_l, &mut out_r, 32);
                assert_eq!(mix_stats.frames_mixed, 32);
                assert!(mix_stats.measured_loopback_frames <= 64);

                for (i, &sample) in out_l.iter().enumerate() {
                    let abs_idx = block * 32 + i;
                    if detected_latency_frames.is_none() && sample > 0.5 {
                        detected_latency_frames = Some(abs_idx.saturating_sub(impulse_send_frame));
                    }
                }
            }
        });

        let measured_frames = detected_latency_frames.unwrap_or(usize::MAX);
        let measured_ms = (measured_frames as f64 / 48_000.0) * 1_000.0;
        assert!(measured_frames <= 64);
        assert!(measured_ms <= 1.333_4);

        let mut burst_l = [0.25_f32; 32];
        let mut burst_r = [0.25_f32; 32];
        assert_no_alloc(|| {
            for _ in 0..6 {
                let _ = input.push_planar_stereo(&burst_l, &burst_r);
            }
            out_l.fill(0.0);
            out_r.fill(0.0);
            let clamped_stats = bus.mix_into_output(&mut out_l, &mut out_r, 32);
            assert!(clamped_stats.ring_dropped_excess > 0);
            assert!(clamped_stats.measured_loopback_frames <= 64);
            burst_l[0] = f32::NAN;
            burst_r[0] = f32::INFINITY;
            let _ = input.push_planar_stereo(&burst_l, &burst_r);
            let _ = bus.mix_into_output(&mut out_l, &mut out_r, 32);
        });
        assert!(out_l.iter().all(|s| s.is_finite()));
        assert!(out_r.iter().all(|s| s.is_finite()));
    }

    #[test]
    fn monitor_bus_modes_and_zipper_free_gain_pan_smoothing() {
        let (mut input, mut bus) = create_direct_monitor_pair(48_000, BufferTier::Frames64, 512)
            .unwrap_or_else(|_| unreachable!());
        if let Ok(ch) = bus.channel_mut(0) {
            ch.set_armed(true);
            ch.set_mode(DirectMonitorMode::LowLatencySafe);
            ch.set_safe_wet_trim(0.75);
            ch.set_target_gain(0.0);
            ch.set_target_pan(-1.0);
            ch.snap_parameters();
            ch.set_target_gain(1.0);
            ch.set_target_pan(1.0);
        }

        let in_l = [0.5_f32; 64];
        let in_r = [0.5_f32; 64];
        let mut out_l = [0.0_f32; 64];
        let mut out_r = [0.0_f32; 64];
        let mut max_delta = 0.0_f32;

        assert_no_alloc(|| {
            for _ in 0..16 {
                let _ = input.push_planar_stereo(&in_l, &in_r);
                out_l.fill(0.0);
                out_r.fill(0.0);
                let stats = bus.mix_into_output(&mut out_l, &mut out_r, 64);
                max_delta = max_delta.max(stats.max_sample_delta);
            }
        });

        assert!(max_delta < 0.01);
        assert!(out_r[63] > out_l[63]);

        bus.set_global_mode(DirectMonitorMode::Off);
        assert_no_alloc(|| {
            for _ in 0..40 {
                let _ = input.push_planar_stereo(&in_l, &in_r);
                out_l.fill(0.0);
                out_r.fill(0.0);
                let _ = bus.mix_into_output(&mut out_l, &mut out_r, 64);
            }
        });
        assert!(out_l[63].abs() < 1.0e-3);
        assert!(out_r[63].abs() < 1.0e-3);
    }

    #[test]
    fn ac3_dynamic_buffer_switch_32_64_128_256_32_clickless_below_neg_72_dbfs_and_zero_alloc() {
        let mut crossfader = BufferSwitchCrossfader::new(
            48_000,
            BufferTier::Frames32,
            CrossfadeCurve::CoherentCosineSquared,
        )
        .unwrap_or_else(|_| unreachable!());

        let sequence = [
            BufferTier::Frames64,
            BufferTier::Frames128,
            BufferTier::Frames256,
            BufferTier::Frames32,
        ];

        let mut out_l = [0.0_f32; MAX_SWITCH_RENDER_FRAMES];
        let mut out_r = [0.0_f32; MAX_SWITCH_RENDER_FRAMES];
        let mut max_dc_adjacent_delta = 0.0_f32;

        assert_no_alloc(|| {
            for &target in &sequence {
                let requested = crossfader.request_switch(target);
                assert!(matches!(requested, Ok(true)));
                let block_frames = target.frames_usize();
                let blocks_needed = (BUFFER_SWITCH_CROSSFADE_FRAMES / block_frames).max(1) + 1;
                for _ in 0..blocks_needed {
                    let outcome = crossfader.process_block(
                        &mut out_l[..block_frames],
                        &mut out_r[..block_frames],
                        block_frames,
                        |_tier, _abs_frame, l, r| {
                            l.fill(0.5);
                            r.fill(-0.5);
                        },
                        |_tier, _abs_frame, l, r| {
                            l.fill(0.5);
                            r.fill(-0.5);
                        },
                    );
                    if let Ok(res) = outcome {
                        max_dc_adjacent_delta = max_dc_adjacent_delta.max(res.max_adjacent_delta);
                    }
                }
                assert_eq!(crossfader.active_tier(), target);
                assert!(!crossfader.is_crossfading());
            }
        });

        assert_eq!(crossfader.completed_switches(), 4);
        assert!(linear_to_dbfs(max_dc_adjacent_delta) < -72.0);

        let mut sine_crossfader = BufferSwitchCrossfader::new(
            48_000,
            BufferTier::Frames32,
            CrossfadeCurve::CoherentCosineSquared,
        )
        .unwrap_or_else(|_| unreachable!());

        let freq_hz = 440.0_f64;
        let sr = 48_000.0_f64;
        let mut max_residual_delta = 0.0_f32;
        let mut prev_residual_l = 0.0_f32;
        let mut prev_residual_r = 0.0_f32;
        let mut has_prev_residual = false;

        assert_no_alloc(|| {
            for &target in &sequence {
                let _ = sine_crossfader.request_switch(target);
                let block_frames = target.frames_usize();
                let blocks_needed = (BUFFER_SWITCH_CROSSFADE_FRAMES / block_frames).max(1) + 1;
                for _ in 0..blocks_needed {
                    let block_start = sine_crossfader.snapshot().absolute_frame;
                    let outcome = sine_crossfader.process_block(
                        &mut out_l[..block_frames],
                        &mut out_r[..block_frames],
                        block_frames,
                        |_tier, abs_frame, l, r| {
                            for i in 0..l.len() {
                                let t = (abs_frame + i as u64) as f64 / sr;
                                let s = (TAU * freq_hz * t).sin() as f32 * 0.7;
                                l[i] = s;
                                r[i] = -s;
                            }
                        },
                        |_tier, abs_frame, l, r| {
                            for i in 0..l.len() {
                                let t = (abs_frame + i as u64) as f64 / sr;
                                let s = (TAU * freq_hz * t).sin() as f32 * 0.7;
                                l[i] = s;
                                r[i] = -s;
                            }
                        },
                    );
                    assert!(outcome.is_ok());
                    for i in 0..block_frames {
                        let t = (block_start + i as u64) as f64 / sr;
                        let ideal_l = (TAU * freq_hz * t).sin() as f32 * 0.7;
                        let ideal_r = -ideal_l;
                        let res_l = out_l[i] - ideal_l;
                        let res_r = out_r[i] - ideal_r;
                        if has_prev_residual {
                            let dl = (res_l - prev_residual_l).abs();
                            let dr = (res_r - prev_residual_r).abs();
                            max_residual_delta = max_residual_delta.max(dl).max(dr);
                        }
                        has_prev_residual = true;
                        prev_residual_l = res_l;
                        prev_residual_r = res_r;
                    }
                }
            }
        });

        assert_eq!(sine_crossfader.completed_switches(), 4);
        assert!(linear_to_dbfs(max_residual_delta) < -72.0);

        let ep = BufferSwitchCrossfader::new(
            48_000,
            BufferTier::Frames32,
            CrossfadeCurve::EqualPowerCosine,
        )
        .unwrap_or_else(|_| unreachable!());
        for i in 0..BUFFER_SWITCH_CROSSFADE_FRAMES {
            let wo = ep.fade_out_lut()[i];
            let wi = ep.fade_in_lut()[i];
            let power = wo * wo + wi * wi;
            assert!((power - 1.0).abs() < 1.0e-5);
        }
    }
}
