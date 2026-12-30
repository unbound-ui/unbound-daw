pub mod denormal_guard;
pub mod frame_anchored_clock;
pub mod nan_firewall;
pub mod parity_verifier;

pub use denormal_guard::{
    BlockSanitizer, DENORMAL_FLUSH_THRESHOLD_F32, DENORMAL_FLUSH_THRESHOLD_F64,
    DENORMAL_MAX_EXP_F32, DENORMAL_MAX_EXP_F64, DENORMAL_MIN_EXP_F32, DENORMAL_MIN_EXP_F64,
    DenormalStressReport, GuardedBiquad, GuardedDcBlocker, GuardedDenormalStressChain,
    GuardedEnvelopeFollower, SanitizerStats, count_non_finite_f64, count_subnormals_f32,
    count_subnormals_f64, is_subnormal_f32, is_subnormal_f64, run_denormal_tail_stress_test,
    sanitize_and_clamp_f32, sanitize_and_clamp_f64, sanitize_and_flush_f32, sanitize_and_flush_f64,
    sanitize_slice_f32_fast, sanitize_slice_f64_fast,
};
pub use frame_anchored_clock::{
    AUTO_SUBBLOCK_FRAMES, FrameAnchoredClock, FrameAnchoredSmoother, SubblockSlice,
};
pub use nan_firewall::{
    BlockFirewallOutcome, BusFirewall, DEFAULT_BUS_CEILING, FirewallMode, FirewallResettable,
    FirewallStats, MAX_BUS_FIREWALL_SLOTS, NodeFirewall,
};
pub use parity_verifier::{
    ChunkSchedule, DEFAULT_F32_PARITY_TOLERANCE, DEFAULT_F64_PARITY_TOLERANCE,
    DeterministicProcessor, FrameAnchoredReferencePipeline, ParityMetrics, ParitySuiteReport,
    STANDARD_RT_BLOCK_SIZES, compare_stereo_buffers, render_with_chunks, verify_processor_parity,
};

#[cfg(test)]
mod tests {
    use assert_no_alloc::assert_no_alloc;

    use super::{
        AUTO_SUBBLOCK_FRAMES, BlockSanitizer, BusFirewall, ChunkSchedule,
        DEFAULT_F32_PARITY_TOLERANCE, DEFAULT_F64_PARITY_TOLERANCE, DeterministicProcessor,
        FirewallMode, FirewallResettable, FrameAnchoredClock, FrameAnchoredReferencePipeline,
        GuardedDenormalStressChain, NodeFirewall, STANDARD_RT_BLOCK_SIZES, count_non_finite_f64,
        count_subnormals_f32, count_subnormals_f64, render_with_chunks,
        run_denormal_tail_stress_test, sanitize_and_flush_f32, sanitize_and_flush_f64,
        sanitize_slice_f32_fast, sanitize_slice_f64_fast, verify_processor_parity,
    };

    struct StatefulFeedbackNode {
        feedback: f64,
        state_l: f64,
        state_r: f64,
        erupt_at_counter: Option<usize>,
        counter: usize,
    }

    impl StatefulFeedbackNode {
        fn new(feedback: f64, erupt_at_counter: Option<usize>) -> Self {
            Self {
                feedback,
                state_l: 0.0,
                state_r: 0.0,
                erupt_at_counter,
                counter: 0,
            }
        }
    }

    impl FirewallResettable for StatefulFeedbackNode {
        fn reset_dsp_state(&mut self) {
            self.state_l = 0.0;
            self.state_r = 0.0;
        }

        fn process_stereo_sample(&mut self, in_l: f64, in_r: f64) -> (f64, f64) {
            let step = self.counter;
            self.counter += 1;
            if self.erupt_at_counter == Some(step) {
                self.state_l = f64::NAN;
                self.state_r = f64::INFINITY;
                return (f64::NAN, f64::NEG_INFINITY);
            }
            self.state_l = in_l + self.state_l * self.feedback;
            self.state_r = in_r + self.state_r * self.feedback;
            (self.state_l, self.state_r)
        }
    }

    #[test]
    fn branchless_sanitize_and_flush_covers_edge_values() {
        let subnormal_f64 = f64::from_bits(1);
        let subnormal_neg_f64 = f64::from_bits((1_u64 << 63) | 1);
        assert!(subnormal_f64.is_subnormal());
        assert_eq!(sanitize_and_flush_f64(subnormal_f64), 0.0);
        assert_eq!(sanitize_and_flush_f64(subnormal_neg_f64), 0.0);
        assert_eq!(sanitize_and_flush_f64(1e-25), 0.0);
        assert_eq!(sanitize_and_flush_f64(-1e-25), 0.0);
        assert_eq!(sanitize_and_flush_f64(f64::NAN), 0.0);
        assert_eq!(sanitize_and_flush_f64(f64::INFINITY), 0.0);
        assert_eq!(sanitize_and_flush_f64(f64::NEG_INFINITY), 0.0);
        assert_eq!(sanitize_and_flush_f64(-0.0).to_bits(), 0_u64);
        assert_eq!(sanitize_and_flush_f64(0.5), 0.5);
        assert_eq!(sanitize_and_flush_f64(-0.25), -0.25);

        let subnormal_f32 = f32::from_bits(1);
        assert!(subnormal_f32.is_subnormal());
        assert_eq!(sanitize_and_flush_f32(subnormal_f32), 0.0);
        assert_eq!(sanitize_and_flush_f32(1e-25_f32), 0.0);
        assert_eq!(sanitize_and_flush_f32(f32::NAN), 0.0);
        assert_eq!(sanitize_and_flush_f32(f32::INFINITY), 0.0);
        assert_eq!(sanitize_and_flush_f32(f32::NEG_INFINITY), 0.0);
        assert_eq!(sanitize_and_flush_f32(-0.0_f32).to_bits(), 0_u32);
        assert_eq!(sanitize_and_flush_f32(0.75_f32), 0.75_f32);
    }

    #[test]
    fn block_sanitizer_and_fast_slices_are_zero_alloc() {
        let mut sanitizer = BlockSanitizer::new();
        let mut buf_l = [0.25_f64; 128];
        let mut buf_r = [-0.25_f64; 128];
        buf_l[3] = f64::from_bits(1);
        buf_l[17] = f64::NAN;
        buf_r[29] = f64::INFINITY;
        buf_r[63] = f64::NEG_INFINITY;

        let mut fast_f64 = [f64::from_bits(7); 37];
        fast_f64[5] = 0.5;
        let mut fast_f32 = [f32::from_bits(7); 37];
        fast_f32[5] = 0.5_f32;

        let modified = assert_no_alloc(|| {
            let m = sanitizer.sanitize_stereo_f64(&mut buf_l, &mut buf_r);
            sanitize_slice_f64_fast(&mut fast_f64);
            sanitize_slice_f32_fast(&mut fast_f32);
            m
        });

        assert_eq!(modified, 4);
        assert_eq!(sanitizer.stats().sanitized_non_finite, 3);
        assert_eq!(sanitizer.stats().flushed_tiny_or_subnormal, 1);
        assert_eq!(count_subnormals_f64(&buf_l), 0);
        assert_eq!(count_subnormals_f64(&buf_r), 0);
        assert_eq!(count_non_finite_f64(&buf_l), 0);
        assert_eq!(count_non_finite_f64(&buf_r), 0);
        assert_eq!(count_subnormals_f64(&fast_f64), 0);
        assert_eq!(fast_f64[5], 0.5);
        assert_eq!(count_subnormals_f32(&fast_f32), 0);
        assert_eq!(fast_f32[5], 0.5_f32);
    }

    #[test]
    fn denormal_impulse_plus_10s_silence_tail_zero_subnormals_and_zero_alloc() {
        let report = run_denormal_tail_stress_test(48_000.0, 10.0, 128);
        assert_eq!(report.max_subnormal_state_count, 0);
        assert_eq!(report.final_subnormal_state_count, 0);
        assert_eq!(report.output_non_finite_count, 0);
        assert_eq!(report.output_subnormal_count, 0);
        assert!(report.silence_frames >= 480_000);
        assert!(
            report.cpu_overhead_ratio < 0.25,
            "unexpected silence tail overhead ratio: {:.4} (active={}ns, silence={}ns)",
            report.cpu_overhead_ratio,
            report.active_median_block_ns,
            report.silence_median_block_ns,
        );

        let mut rt_chain = GuardedDenormalStressChain::new(48_000.0);
        let mut l = [0.0_f64; 128];
        let mut r = [0.0_f64; 128];
        l[0] = 1.0;
        r[0] = -1.0;
        assert_no_alloc(|| {
            rt_chain.process_block_in_place(&mut l, &mut r);
            for _ in 0..64 {
                l.fill(0.0);
                r.fill(0.0);
                rt_chain.process_block_in_place(&mut l, &mut r);
            }
        });
        assert_eq!(rt_chain.total_subnormal_state_count(), 0);
    }

    #[test]
    fn nan_firewall_self_heals_within_one_frame_with_zero_downstream_contagion() {
        let mut node = StatefulFeedbackNode::new(0.75, Some(20));
        let mut node_fw =
            NodeFirewall::new(42, FirewallMode::SanitizeAndClamp { ceiling: 1.0 }, true);
        let mut bus_fw = BusFirewall::new(1, 1.0);
        let mut downstream = StatefulFeedbackNode::new(0.5, None);

        let mut left = [0.2_f64; 64];
        let mut right = [-0.2_f64; 64];
        left[5] = f64::NAN;
        right[5] = f64::INFINITY;
        left[6] = f64::NEG_INFINITY;
        right[6] = f64::NAN;
        left[7] = f64::INFINITY;
        right[7] = f64::NEG_INFINITY;

        let (node_outcome, bus_outcome) = assert_no_alloc(|| {
            let no = node_fw.process_and_guard_stereo(&mut node, 0, &mut left, &mut right);
            bus_fw.record_node_outcome(node_fw.node_id(), 0, no);
            for i in 0..left.len() {
                let (dl, dr) = downstream.process_stereo_sample(left[i], right[i]);
                left[i] = dl;
                right[i] = dr;
            }
            let bo = bus_fw.guard_bus_output_in_place(0, &mut left, &mut right);
            (no, bo)
        });

        assert!(node_outcome.had_anomaly);
        assert!(node_outcome.state_reset_triggered);
        assert_eq!(node_outcome.nan_count, 3);
        assert_eq!(node_outcome.pos_inf_count, 2);
        assert_eq!(node_outcome.neg_inf_count, 3);
        assert_eq!(bus_outcome.total_non_finite(), 0);
        assert_eq!(count_non_finite_f64(&left), 0);
        assert_eq!(count_non_finite_f64(&right), 0);
        assert_eq!(count_subnormals_f64(&left), 0);
        assert_eq!(count_subnormals_f64(&right), 0);

        assert!(left[8].is_finite() && left[8].abs() > 0.01);
        assert!(right[8].is_finite() && right[8].abs() > 0.01);
        assert!(left[21].is_finite() && left[21].abs() > 0.01);
        assert!(right[21].is_finite() && right[21].abs() > 0.01);

        for (&sl, &sr) in left.iter().zip(right.iter()) {
            assert!(sl.is_finite() && sl.abs() <= 1.0);
            assert!(sr.is_finite() && sr.abs() <= 1.0);
        }

        let snapshot = bus_fw.snapshot_node_stats();
        let recorded = snapshot.get(&42);
        assert!(recorded.is_some());
        if let Some(stats) = recorded {
            assert_eq!(stats.total_non_finite(), 8);
            assert_eq!(stats.triggered_resets, 1);
        }
    }

    #[test]
    fn frame_anchored_clock_triggers_identical_anchors_across_arbitrary_block_sizes() {
        let total = 512_usize;
        let collect_anchors = |chunks: &[usize]| -> Vec<(u64, u64)> {
            let mut clock = FrameAnchoredClock::default_automation(0);
            let mut triggers = Vec::new();
            for &chunk in chunks {
                clock.plan_block(chunk, |slice| {
                    if slice.triggers_update {
                        triggers.push((slice.abs_frame, slice.anchor_frame));
                    }
                });
            }
            assert_eq!(clock.current_frame(), total as u64);
            triggers
        };

        let ref_chunks = ChunkSchedule::Fixed(128).materialize(total);
        let ref_triggers = collect_anchors(&ref_chunks);
        assert_eq!(ref_triggers.len(), total / AUTO_SUBBLOCK_FRAMES);

        for block_size in STANDARD_RT_BLOCK_SIZES {
            let chunks = ChunkSchedule::Fixed(block_size).materialize(total);
            assert_eq!(collect_anchors(&chunks), ref_triggers);
        }

        let random_chunks = ChunkSchedule::RandomMixed {
            min_frames: 1,
            max_frames: 73,
            seed: 0x2026_0472,
        }
        .materialize(total);
        assert_eq!(collect_anchors(&random_chunks), ref_triggers);
    }

    #[test]
    fn rt_vs_offline_determinism_f64_and_f32_across_all_block_sizes_and_random_mixed() {
        let total_frames = 4_096_usize;
        let schedules = vec![
            ChunkSchedule::Fixed(32),
            ChunkSchedule::Fixed(64),
            ChunkSchedule::Fixed(128),
            ChunkSchedule::Fixed(256),
            ChunkSchedule::RandomMixed {
                min_frames: 1,
                max_frames: 256,
                seed: 0x472A_9901,
            },
            ChunkSchedule::RandomMixed {
                min_frames: 3,
                max_frames: 37,
                seed: 0x472B_1107,
            },
        ];

        let report_f64 = verify_processor_parity(
            || FrameAnchoredReferencePipeline::new(48_000.0, false),
            total_frames,
            128,
            &schedules,
            DEFAULT_F64_PARITY_TOLERANCE,
        );
        assert!(report_f64.all_passed());
        assert!(report_f64.worst_max_abs_diff() <= DEFAULT_F64_PARITY_TOLERANCE);

        let report_f32 = verify_processor_parity(
            || FrameAnchoredReferencePipeline::new(48_000.0, true),
            total_frames,
            128,
            &schedules,
            DEFAULT_F32_PARITY_TOLERANCE,
        );
        assert!(report_f32.all_passed());
        assert!(report_f32.worst_max_abs_diff() <= DEFAULT_F32_PARITY_TOLERANCE);

        let chunks = ChunkSchedule::RandomMixed {
            min_frames: 7,
            max_frames: 91,
            seed: 0x472C_3319,
        }
        .materialize(512);
        let mut rt_proc = FrameAnchoredReferencePipeline::new(48_000.0, false);
        rt_proc.reset();
        let mut out_l = [0.0_f64; 512];
        let mut out_r = [0.0_f64; 512];
        assert_no_alloc(|| {
            render_with_chunks(&mut rt_proc, &chunks, &mut out_l, &mut out_r);
        });
        assert_eq!(count_non_finite_f64(&out_l), 0);
        assert_eq!(count_non_finite_f64(&out_r), 0);
        assert_eq!(count_subnormals_f64(&out_l), 0);
        assert_eq!(count_subnormals_f64(&out_r), 0);
    }
}
