pub mod alloc_guard;
pub mod bounded_drain;
pub mod decimated_telemetry;
pub mod lockfree_slot;

pub use alloc_guard::{
    AllocTelemetrySnapshot, AllocViolation, RtAllocScopeGuard, RtZeroAllocVerifier,
    current_thread_alloc_snapshot, global_rt_violation_bytes, global_rt_violation_count,
    is_in_rt_scope, record_thread_alloc, record_thread_dealloc,
};
pub use bounded_drain::{
    BoundedBatchDrainer, BoundedDrainConfig, BoundedDrainConfigError, DrainReport,
    EqualPowerPlanCrossfader, XrunBurstCoalescer, XrunPublishDelta,
};
pub use decimated_telemetry::{
    DecimatedDbfsTelemetry, DecimatedTelemetryConfig, DecimatedTelemetryConsumer,
    FirewallBlockStats, LinearChannelAccumulator, LinearTelemetryFrame, OutputSafetyFirewall,
    RoundRobinTrackProfiler, RtLinearTelemetryCollector, TelemetryConfigError,
    create_decimated_telemetry_channel,
};
pub use lockfree_slot::{
    LockfreeHandoffError, LockfreeReclaimable, LockfreeSlotConsumer, LockfreeSlotProducer,
    LockfreeSlotSnapshot, LockfreeSwapHost, LockfreeSwapRt, create_lockfree_handoff_slot,
    create_lockfree_swap_channel,
};

#[cfg(test)]
#[global_allocator]
static RT_SAFETY_TEST_ALLOC: assert_no_alloc::AllocDisabler = assert_no_alloc::AllocDisabler;

#[cfg(test)]
mod tests {
    use std::time::Instant;

    use rtrb::RingBuffer;
    use unbound_daw_dsp::SILENCE_DBFS;

    use super::{
        BoundedBatchDrainer, BoundedDrainConfig, DecimatedTelemetryConfig,
        EqualPowerPlanCrossfader, LockfreeReclaimable, OutputSafetyFirewall,
        RoundRobinTrackProfiler, RtZeroAllocVerifier, XrunBurstCoalescer,
        create_decimated_telemetry_channel, create_lockfree_handoff_slot,
        create_lockfree_swap_channel,
    };

    #[test]
    fn rt_safety_end_to_end_zero_alloc_stress() {
        let (slot_tx, mut slot_rx) = create_lockfree_handoff_slot::<u64>();
        let reclaimable = LockfreeReclaimable::new(99_u64, slot_tx);

        let Ok((mut swap_host, mut swap_rt)) = create_lockfree_swap_channel::<u64>(16) else {
            return;
        };
        for v in 1_u64..=8 {
            assert!(swap_host.try_publish(v).is_ok());
        }

        let (mut patch_tx, mut patch_rx) = RingBuffer::<u64>::new(4096);
        let (mut retire_tx, _retire_rx) = RingBuffer::<u64>::new(4096);
        for i in 0_u64..4096 {
            assert!(patch_tx.push(i).is_ok());
        }

        let Ok(drain_cfg) = BoundedDrainConfig::new(16) else {
            return;
        };
        let drainer = BoundedBatchDrainer::new(drain_cfg);
        let Ok(mut xruns) = XrunBurstCoalescer::new(4) else {
            return;
        };
        let Ok(mut fader) = EqualPowerPlanCrossfader::new(64) else {
            return;
        };
        let Ok(mut firewall) = OutputSafetyFirewall::new(1.0) else {
            return;
        };
        let Ok(tele_cfg) = DecimatedTelemetryConfig::new(4, SILENCE_DBFS as f32) else {
            return;
        };
        let (mut telemetry_tx, mut telemetry_rx) = create_decimated_telemetry_channel(tele_cfg);
        let Ok(mut profiler) = RoundRobinTrackProfiler::new(1) else {
            return;
        };

        let old_l = [0.6_f32; 64];
        let old_r = [0.4_f32; 64];
        let mut out_l = [0.5_f32; 64];
        let mut out_r = [0.5_f32; 64];
        out_l[0] = f32::NAN;
        out_l[1] = f32::INFINITY;
        out_l[2] = f32::NEG_INFINITY;
        out_l[3] = 4.0;
        out_l[4] = -4.0;

        let mut active_plan = 0_u64;
        let mut active_patch = 0_u64;

        let stress_res = RtZeroAllocVerifier::run(|| {
            fader.trigger();
            let drain_rounds: u128 = 32;
            let mut drain_report = super::DrainReport::default();
            let start_drain = Instant::now();
            for round in 0..drain_rounds {
                if round == 0 {
                    xruns.record_burst(10_000);
                }
                drain_report =
                    drainer.drain_rtrb_with_retire(&mut patch_rx, &mut retire_tx, |patch| {
                        let prev = active_patch;
                        active_patch = patch;
                        Some(prev)
                    });
            }
            let drain_avg_ns = start_drain.elapsed().as_nanos() / drain_rounds;

            for _block in 0..8 {
                if swap_rt.can_retire()
                    && let Some(next_plan) = swap_rt.try_receive_next()
                {
                    let prev = active_plan;
                    active_plan = next_plan;
                    let _ = swap_rt.try_retire(prev);
                }

                let _ = fader.mix_block_f32_in_place(&old_l, &old_r, &mut out_l, &mut out_r);
                let _ = firewall.sanitize_stereo_in_place(&mut out_l, &mut out_r);
                telemetry_tx.accumulate_master_stereo(&out_l, &out_r);
                if let Some(track_slot) = profiler.select_track_for_block(4) {
                    profiler.record_track_ns(track_slot, 8_000);
                    telemetry_tx.record_sampled_track_timing(track_slot as u16, 8_000);
                }
                let _ = xruns.poll_publish();
                let _ = telemetry_tx.finish_block();
            }

            drop(reclaimable);
            let reclaimed = slot_rx.try_take();
            (drain_report, drain_avg_ns, reclaimed)
        });

        assert!(stress_res.is_ok());
        if let Ok(((drain_report, drain_avg_ns, reclaimed), snap)) = stress_res {
            assert_eq!(snap.alloc_calls, 0);
            assert_eq!(snap.alloc_bytes, 0);
            assert_eq!(drain_report.drained, 16);
            assert!(drain_avg_ns < 5_000);
            assert_eq!(reclaimed, Some(99));
        }

        for i in 0..64 {
            assert!(out_l[i].is_finite() && (-1.0..=1.0).contains(&out_l[i]));
            assert!(out_r[i].is_finite() && (-1.0..=1.0).contains(&out_r[i]));
        }

        let dbfs = telemetry_rx.read_latest_dbfs();
        assert_eq!(dbfs.sequence, 2);
        assert!(dbfs.master_peak_dbfs_l.is_finite());
        assert!(dbfs.master_rms_dbfs_l.is_finite());
    }
}
