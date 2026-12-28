use std::collections::BTreeMap;
use std::f64::consts::TAU;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::id::{BusId, TrackId};
use unbound_daw_core::timebase::{SampleFrame, SampleRate};
use unbound_daw_dsp::{
    BLOCK_FRAMES, BlockOutput, CompiledGroupBusPlan, CompiledRenderPlan, DspNodeRegistry,
    GroupBusMixAdapter, GroupBusMixConfig, GroupBusMixEngine, GroupBusMixError, GroupBusNodeSpec,
    GroupBusTrackSpec, RenderKernel, RenderSeed, build_demo_project,
};

fn synth_sine_stereo(
    sample_rate_hz: u32,
    frames: usize,
    freq_hz: f64,
    amplitude: f32,
    phase: f64,
) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = (i as f64) / f64::from(sample_rate_hz);
        let sample = amplitude * (TAU * freq_hz * t + phase).sin() as f32;
        left.push(sample);
        right.push(sample);
    }
    (left, right)
}

fn synth_impulse_stereo(frames: usize, impulse_frame: usize, amp: f32) -> (Vec<f32>, Vec<f32>) {
    let mut left = vec![0.0_f32; frames];
    let mut right = vec![0.0_f32; frames];
    if impulse_frame < frames {
        left[impulse_frame] = amp;
        right[impulse_frame] = amp;
    }
    (left, right)
}

fn max_adjacent_delta(samples: &[f32]) -> f32 {
    samples
        .windows(2)
        .fold(0.0_f32, |acc, w| acc.max((w[1] - w[0]).abs()))
}

fn rms(samples: &[f32]) -> f64 {
    if samples.is_empty() {
        return 0.0;
    }
    let sum_sq: f64 = samples.iter().map(|&s| f64::from(s) * f64::from(s)).sum();
    (sum_sq / (samples.len() as f64)).sqrt()
}

fn argmax_abs(samples: &[f32]) -> (usize, f32) {
    let mut best_idx = 0usize;
    let mut best_val = 0.0_f32;
    for (idx, &v) in samples.iter().enumerate() {
        let a = v.abs();
        if a > best_val {
            best_val = a;
            best_idx = idx;
        }
    }
    (best_idx, best_val)
}

#[test]
fn group_bus_mix_three_tier_nested_dag_summing_and_stem_telemetry() {
    let sr = SampleRate::new(48_000).unwrap();
    let mut cfg = GroupBusMixConfig::new(sr).unwrap();
    cfg.dc_block_enabled = false;
    cfg.safety_limiter_enabled = false;

    let bus_music = BusId::new(10);
    let bus_drums = BusId::new(20);
    let bus_shells = BusId::new(30);
    let bus_kick_sub = BusId::new(40);

    let buses = [
        GroupBusNodeSpec::new(bus_music, None, 0.0, 0.0, false, false, 0),
        GroupBusNodeSpec::new(bus_drums, Some(bus_music), 0.0, 0.0, false, false, 0),
        GroupBusNodeSpec::new(bus_shells, Some(bus_drums), 0.0, 0.0, false, false, 0),
        GroupBusNodeSpec::new(bus_kick_sub, Some(bus_shells), 0.0, 0.0, false, false, 0),
    ];

    let tracks = [
        GroupBusTrackSpec::new(
            TrackId::new(1),
            Some(bus_kick_sub),
            0.0,
            0.0,
            false,
            false,
            0,
        ),
        GroupBusTrackSpec::new(TrackId::new(2), Some(bus_shells), 0.0, 0.0, false, false, 0),
        GroupBusTrackSpec::new(TrackId::new(3), Some(bus_music), 0.0, 0.0, false, false, 0),
        GroupBusTrackSpec::new(TrackId::new(4), None, 0.0, 0.0, false, false, 0),
    ];

    let plan = CompiledGroupBusPlan::compile(&tracks, &buses, cfg).unwrap();
    assert_eq!(plan.bus_count(), 4);
    assert_eq!(plan.track_count(), 4);
    assert_eq!(plan.max_topo_level(), 3);
    assert_eq!(
        plan.topo_order_bus_ids(),
        vec![bus_kick_sub, bus_shells, bus_drums, bus_music]
    );
    assert_eq!(plan.bus_node(bus_kick_sub).unwrap().topo_level, 0);
    assert_eq!(plan.bus_node(bus_shells).unwrap().topo_level, 1);
    assert_eq!(plan.bus_node(bus_drums).unwrap().topo_level, 2);
    assert_eq!(plan.bus_node(bus_music).unwrap().topo_level, 3);

    let frames = 4_096usize;
    let (t1_l, t1_r) = synth_sine_stereo(48_000, frames, 110.0, 0.25, 0.0);
    let (t2_l, t2_r) = synth_sine_stereo(48_000, frames, 220.0, 0.20, 0.4);
    let (t3_l, t3_r) = synth_sine_stereo(48_000, frames, 440.0, 0.15, 0.8);
    let (t4_l, t4_r) = synth_sine_stereo(48_000, frames, 660.0, 0.10, 1.2);
    let inputs = [
        (t1_l.as_slice(), t1_r.as_slice()),
        (t2_l.as_slice(), t2_r.as_slice()),
        (t3_l.as_slice(), t3_r.as_slice()),
        (t4_l.as_slice(), t4_r.as_slice()),
    ];

    let mut engine = GroupBusMixEngine::new(plan);
    let out = engine.render_offline(&inputs, frames).unwrap();

    assert_eq!(out.master_left.len(), frames);
    assert_eq!(out.bus_telemetry.len(), 4);

    let pan_center = std::f64::consts::FRAC_1_SQRT_2;
    let g_track = pan_center;
    let g_kick_sub = g_track * pan_center;
    let g_shells_from_t1 = g_kick_sub * pan_center;
    let g_shells_from_t2 = g_track * pan_center;
    let g_music_from_t1 = g_shells_from_t1 * pan_center * pan_center;
    let g_music_from_t2 = g_shells_from_t2 * pan_center * pan_center;
    let g_music_from_t3 = g_track * pan_center;

    let mut max_err = 0.0_f64;
    for i in 0..frames {
        let expected = f64::from(t1_l[i]) * g_music_from_t1
            + f64::from(t2_l[i]) * g_music_from_t2
            + f64::from(t3_l[i]) * g_music_from_t3
            + f64::from(t4_l[i]) * g_track;
        max_err = max_err.max((f64::from(out.master_left[i]) - expected).abs());
    }
    assert!(
        max_err < 1e-5,
        "3-tier nested summing mismatch: max_err={max_err}"
    );

    for telemetry in &out.bus_telemetry {
        assert!(telemetry.rms_dbfs.is_finite() && telemetry.rms_dbfs > -60.0);
        assert!(telemetry.true_peak_dbtp.is_finite() && telemetry.true_peak_dbtp < 0.0);
        assert!(!telemetry.clipped);
        let compat = telemetry.to_stem_telemetry_report(TrackId::new(999), 2, 0.25, false);
        assert_eq!(compat.rms_dbfs, telemetry.rms_dbfs);
        assert_eq!(compat.lufs_integrated, telemetry.lufs_integrated);
        assert_eq!(compat.true_peak_dbtp, telemetry.true_peak_dbtp);
    }
}

#[test]
fn group_bus_mix_pdc_alignment_across_nested_branches_with_different_latencies() {
    let sr = SampleRate::new(48_000).unwrap();
    let mut cfg = GroupBusMixConfig::new(sr).unwrap();
    cfg.dc_block_enabled = false;
    cfg.safety_limiter_enabled = false;

    let bus_a = BusId::new(100);
    let bus_b = BusId::new(101);
    let bus_root = BusId::new(102);

    let buses = [
        GroupBusNodeSpec::new(bus_a, Some(bus_root), 0.0, 0.0, false, false, 45),
        GroupBusNodeSpec::new(bus_b, Some(bus_root), 0.0, 0.0, false, false, 10),
        GroupBusNodeSpec::new(bus_root, None, 0.0, 0.0, false, false, 15),
    ];

    let tracks = [
        GroupBusTrackSpec::new(TrackId::new(1), Some(bus_a), 0.0, 0.0, false, false, 20),
        GroupBusTrackSpec::new(TrackId::new(2), Some(bus_b), 0.0, 0.0, false, false, 5),
        GroupBusTrackSpec::new(TrackId::new(3), None, 0.0, 0.0, false, false, 12),
    ];

    let plan = CompiledGroupBusPlan::compile(&tracks, &buses, cfg).unwrap();
    assert_eq!(plan.bus_node(bus_a).unwrap().cumulative_latency_samples, 65);
    assert_eq!(plan.bus_node(bus_b).unwrap().cumulative_latency_samples, 15);
    assert_eq!(plan.bus_node(bus_b).unwrap().compensation_delay_samples, 50);
    assert_eq!(
        plan.bus_node(bus_root).unwrap().cumulative_latency_samples,
        80
    );
    assert_eq!(plan.total_master_latency_samples(), 80);
    assert_eq!(
        plan.track_node(TrackId::new(3))
            .unwrap()
            .compensation_delay_samples,
        68
    );

    let frames = 1_024usize;
    let base_impulse = 100usize;
    let (t1_l, t1_r) = synth_impulse_stereo(frames, base_impulse + 20, 0.5);
    let (t2_l, t2_r) = synth_impulse_stereo(frames, base_impulse + 5, 0.5);
    let (t3_l, t3_r) = synth_impulse_stereo(frames, base_impulse + 12, 0.5);

    struct FixedDelayFx {
        buf_l: Vec<f64>,
        buf_r: Vec<f64>,
        pos: usize,
    }
    impl FixedDelayFx {
        fn new(delay: usize) -> Self {
            Self {
                buf_l: vec![0.0; delay],
                buf_r: vec![0.0; delay],
                pos: 0,
            }
        }
        fn process(&mut self, l: &mut [f64; BLOCK_FRAMES], r: &mut [f64; BLOCK_FRAMES]) {
            let n = self.buf_l.len();
            if n == 0 {
                return;
            }
            for i in 0..BLOCK_FRAMES {
                let out_l = self.buf_l[self.pos];
                let out_r = self.buf_r[self.pos];
                self.buf_l[self.pos] = l[i];
                self.buf_r[self.pos] = r[i];
                l[i] = out_l;
                r[i] = out_r;
                self.pos = (self.pos + 1) % n;
            }
        }
    }

    let mut fx_a = FixedDelayFx::new(45);
    let mut fx_b = FixedDelayFx::new(10);
    let mut fx_root = FixedDelayFx::new(15);

    let mut engine = GroupBusMixEngine::new(plan);
    let inputs = [
        (t1_l.as_slice(), t1_r.as_slice()),
        (t2_l.as_slice(), t2_r.as_slice()),
        (t3_l.as_slice(), t3_r.as_slice()),
    ];
    let out = engine
        .render_offline_with_bus_fx(&inputs, frames, |bus_id, l, r| {
            if bus_id == bus_a {
                fx_a.process(l, r);
            } else if bus_id == bus_b {
                fx_b.process(l, r);
            } else if bus_id == bus_root {
                fx_root.process(l, r);
            }
        })
        .unwrap();

    let expected_frame = base_impulse + 80;
    let (peak_frame, peak_val) = argmax_abs(&out.master_left);
    assert_eq!(peak_frame, expected_frame);
    let pan_c = std::f64::consts::FRAC_1_SQRT_2;
    let expected_sum = 0.5 * (pan_c.powi(3) + pan_c.powi(3) + pan_c);
    assert!(
        (f64::from(peak_val) - expected_sum).abs() < 1e-5,
        "impulses did not align coherently: peak={peak_val}, expected={expected_sum}"
    );
    for (idx, &sample) in out.master_left.iter().enumerate() {
        if idx != expected_frame {
            assert!(
                sample.abs() < 1e-6,
                "unexpected ghost impulse at frame {idx}: {sample}"
            );
        }
    }
}

#[test]
fn group_bus_mix_mute_solo_smooth_transitions_without_clicks() {
    let sr = SampleRate::new(48_000).unwrap();
    let mut cfg = GroupBusMixConfig::new(sr).unwrap();
    cfg.smoothing_tau_ms = 6.0;
    cfg.dc_block_enabled = false;
    cfg.safety_limiter_enabled = false;

    let bus_parent = BusId::new(1);
    let bus_child_a = BusId::new(2);
    let bus_child_b = BusId::new(3);

    let buses = [
        GroupBusNodeSpec::new(bus_parent, None, 0.0, 0.0, false, false, 0),
        GroupBusNodeSpec::new(bus_child_a, Some(bus_parent), 0.0, 0.0, false, false, 0),
        GroupBusNodeSpec::new(bus_child_b, Some(bus_parent), 0.0, 0.0, false, false, 0),
    ];
    let tracks = [
        GroupBusTrackSpec::new(
            TrackId::new(1),
            Some(bus_child_a),
            0.0,
            0.0,
            false,
            false,
            0,
        ),
        GroupBusTrackSpec::new(
            TrackId::new(2),
            Some(bus_child_b),
            0.0,
            0.0,
            false,
            false,
            0,
        ),
    ];

    let plan = CompiledGroupBusPlan::compile(&tracks, &buses, cfg).unwrap();
    let mut engine = GroupBusMixEngine::new(plan);

    let total_blocks = 64usize;
    let total_frames = total_blocks * BLOCK_FRAMES;
    let (t1_l, t1_r) = synth_sine_stereo(48_000, total_frames, 220.0, 0.4, 0.0);
    let (t2_l, t2_r) = synth_sine_stereo(48_000, total_frames, 550.0, 0.4, 0.5);

    let mut out_l = Vec::with_capacity(total_frames);
    let mut block = BlockOutput::zeroed();

    for b in 0..total_blocks {
        if b == 12 {
            engine.set_bus_mute(bus_child_a, true).unwrap();
        } else if b == 28 {
            engine.set_bus_mute(bus_child_a, false).unwrap();
            engine.set_bus_solo(bus_child_a, true).unwrap();
            assert_eq!(engine.track_audible(TrackId::new(1)), Some(true));
            assert_eq!(engine.bus_audible(bus_child_a), Some(true));
            assert_eq!(engine.bus_audible(bus_parent), Some(true));
            assert_eq!(engine.bus_audible(bus_child_b), Some(false));
            assert_eq!(engine.track_audible(TrackId::new(2)), Some(false));
        } else if b == 44 {
            engine.set_bus_mute(bus_parent, true).unwrap();
        }

        let start = b * BLOCK_FRAMES;
        let end = start + BLOCK_FRAMES;
        engine
            .process_block(
                &[
                    (&t1_l[start..end], &t1_r[start..end]),
                    (&t2_l[start..end], &t2_r[start..end]),
                ],
                &mut block,
            )
            .unwrap();
        out_l.extend_from_slice(&block.left);
    }

    let max_step = max_adjacent_delta(&out_l);
    assert!(
        max_step < 0.08,
        "mute/solo toggle produced click or step discontinuity: max_step={max_step}"
    );
    let tail_rms = rms(&out_l[total_frames - 512..]);
    assert!(
        tail_rms < 1e-3,
        "muting parent bus did not silence output: tail_rms={tail_rms}"
    );
}

#[test]
fn group_bus_mix_rejects_cycles_dangling_refs_and_invalid_params_at_compile_time() {
    let sr = SampleRate::new(48_000).unwrap();
    let cfg = GroupBusMixConfig::new(sr).unwrap();

    let self_cycle = [GroupBusNodeSpec::new(
        BusId::new(1),
        Some(BusId::new(1)),
        0.0,
        0.0,
        false,
        false,
        0,
    )];
    assert!(matches!(
        CompiledGroupBusPlan::compile(&[], &self_cycle, cfg),
        Err(GroupBusMixError::SelfParentCycle { bus_id }) if bus_id == BusId::new(1)
    ));

    let three_cycle = [
        GroupBusNodeSpec::new(
            BusId::new(1),
            Some(BusId::new(2)),
            0.0,
            0.0,
            false,
            false,
            0,
        ),
        GroupBusNodeSpec::new(
            BusId::new(2),
            Some(BusId::new(3)),
            0.0,
            0.0,
            false,
            false,
            0,
        ),
        GroupBusNodeSpec::new(
            BusId::new(3),
            Some(BusId::new(1)),
            0.0,
            0.0,
            false,
            false,
            0,
        ),
    ];
    assert!(matches!(
        CompiledGroupBusPlan::compile(&[], &three_cycle, cfg),
        Err(GroupBusMixError::BusRoutingCycle { involved }) if involved.len() == 3
    ));

    let dangling_parent = [GroupBusNodeSpec::new(
        BusId::new(1),
        Some(BusId::new(99)),
        0.0,
        0.0,
        false,
        false,
        0,
    )];
    assert!(matches!(
        CompiledGroupBusPlan::compile(&[], &dangling_parent, cfg),
        Err(GroupBusMixError::DanglingParentBus { bus_id, parent_bus_id })
            if bus_id == BusId::new(1) && parent_bus_id == BusId::new(99)
    ));

    let dangling_track = [GroupBusTrackSpec::new(
        TrackId::new(7),
        Some(BusId::new(88)),
        0.0,
        0.0,
        false,
        false,
        0,
    )];
    assert!(matches!(
        CompiledGroupBusPlan::compile(&dangling_track, &[], cfg),
        Err(GroupBusMixError::DanglingTrackTargetBus { track_id, target_bus_id })
            if track_id == TrackId::new(7) && target_bus_id == BusId::new(88)
    ));

    let bad_pan = [GroupBusNodeSpec::new(
        BusId::new(1),
        None,
        0.0,
        1.5,
        false,
        false,
        0,
    )];
    assert!(matches!(
        CompiledGroupBusPlan::compile(&[], &bad_pan, cfg),
        Err(GroupBusMixError::InvalidPan { .. })
    ));

    let mut tight_cfg = cfg;
    tight_cfg.max_pdc_latency_samples = 64;
    let excessive_latency = [GroupBusNodeSpec::new(
        BusId::new(1),
        None,
        0.0,
        0.0,
        false,
        false,
        128,
    )];
    assert!(matches!(
        CompiledGroupBusPlan::compile(&[], &excessive_latency, tight_cfg),
        Err(GroupBusMixError::MaxLatencyExceeded { .. })
    ));
}

#[test]
fn group_bus_mix_realtime_offline_parity_and_assert_no_alloc_gate() {
    let sr = SampleRate::new(48_000).unwrap();
    let cfg = GroupBusMixConfig::new(sr).unwrap();

    let b1 = BusId::new(1);
    let b2 = BusId::new(2);
    let b3 = BusId::new(3);
    let buses = [
        GroupBusNodeSpec::new(b1, None, -1.5, 0.0, false, false, 16),
        GroupBusNodeSpec::new(b2, Some(b1), 0.5, -0.25, false, false, 24),
        GroupBusNodeSpec::new(b3, Some(b2), -2.0, 0.35, false, false, 8),
    ];
    let tracks = [
        GroupBusTrackSpec::new(TrackId::new(1), Some(b3), -3.0, -0.2, false, false, 12),
        GroupBusTrackSpec::new(TrackId::new(2), Some(b2), -2.0, 0.2, false, false, 4),
        GroupBusTrackSpec::new(TrackId::new(3), None, -4.0, 0.0, false, false, 0),
    ];

    let plan = CompiledGroupBusPlan::compile(&tracks, &buses, cfg).unwrap();
    let frames = BLOCK_FRAMES * 40;
    let (t1_l, t1_r) = synth_sine_stereo(48_000, frames, 180.0, 0.45, 0.0);
    let (t2_l, t2_r) = synth_sine_stereo(48_000, frames, 360.0, 0.35, 0.7);
    let (t3_l, t3_r) = synth_sine_stereo(48_000, frames, 720.0, 0.25, 1.4);

    let mut offline_engine = GroupBusMixEngine::new(plan.clone());
    let offline = offline_engine
        .render_offline(
            &[
                (t1_l.as_slice(), t1_r.as_slice()),
                (t2_l.as_slice(), t2_r.as_slice()),
                (t3_l.as_slice(), t3_r.as_slice()),
            ],
            frames,
        )
        .unwrap();

    let mut rt_engine = GroupBusMixEngine::new(plan);
    let mut rt_l = vec![0.0_f32; frames];
    let mut rt_r = vec![0.0_f32; frames];
    let mut blk = BlockOutput::zeroed();

    assert_no_alloc(|| {
        for block_idx in 0..40usize {
            let start = block_idx * BLOCK_FRAMES;
            let end = start + BLOCK_FRAMES;
            let slices = [
                (&t1_l[start..end], &t1_r[start..end]),
                (&t2_l[start..end], &t2_r[start..end]),
                (&t3_l[start..end], &t3_r[start..end]),
            ];
            let res = rt_engine.process_block(&slices, &mut blk);
            debug_assert!(res.is_ok());
            rt_l[start..end].copy_from_slice(&blk.left);
            rt_r[start..end].copy_from_slice(&blk.right);
        }
    });

    let mut max_abs_diff = 0.0_f32;
    for i in 0..frames {
        max_abs_diff = max_abs_diff
            .max((offline.master_left[i] - rt_l[i]).abs())
            .max((offline.master_right[i] - rt_r[i]).abs());
    }
    assert!(
        max_abs_diff <= 1e-6,
        "realtime vs offline mismatch: max_abs_diff={max_abs_diff}"
    );

    assert_no_alloc(|| {
        let _ = rt_engine.set_bus_gain_pan(b2, -3.0, 0.1);
        let _ = rt_engine.set_bus_mute(b3, true);
        let _ = rt_engine.set_bus_solo(b1, true);
        let _ = rt_engine.set_bus_solo(b1, false);
        let _ = rt_engine.set_bus_mute(b3, false);
        let slices = [
            (&t1_l[..BLOCK_FRAMES], &t1_r[..BLOCK_FRAMES]),
            (&t2_l[..BLOCK_FRAMES], &t2_r[..BLOCK_FRAMES]),
            (&t3_l[..BLOCK_FRAMES], &t3_r[..BLOCK_FRAMES]),
        ];
        let _ = rt_engine.process_block(&slices, &mut blk);
    });
}

#[test]
fn group_bus_mix_acoustic_safety_no_nan_inf_clipping_and_render_kernel_adapter() {
    let sr = SampleRate::new(48_000).unwrap();
    let cfg = GroupBusMixConfig::new(sr).unwrap();

    let bus_a = BusId::new(1);
    let buses = [GroupBusNodeSpec::new(
        bus_a, None, 6.0, 0.0, false, false, 0,
    )];
    let tracks = [
        GroupBusTrackSpec::new(TrackId::new(1), Some(bus_a), 6.0, 0.0, false, false, 0),
        GroupBusTrackSpec::new(TrackId::new(2), Some(bus_a), 6.0, 0.0, false, false, 0),
    ];

    let plan = CompiledGroupBusPlan::compile(&tracks, &buses, cfg).unwrap();
    let mut engine = GroupBusMixEngine::new(plan);

    let frames = BLOCK_FRAMES * 16;
    let (mut t1_l, t1_r) = synth_sine_stereo(48_000, frames, 200.0, 0.95, 0.0);
    let (mut t2_l, t2_r) = synth_sine_stereo(48_000, frames, 300.0, 0.95, 0.2);
    t1_l[10] = f32::NAN;
    t2_l[25] = f32::INFINITY;

    let out = engine
        .render_offline(
            &[
                (t1_l.as_slice(), t1_r.as_slice()),
                (t2_l.as_slice(), t2_r.as_slice()),
            ],
            frames,
        )
        .unwrap();

    for i in 0..frames {
        assert!(out.master_left[i].is_finite() && out.master_right[i].is_finite());
        assert!(out.master_left[i].abs() <= 1.0 && out.master_right[i].abs() <= 1.0);
    }

    let project = build_demo_project().unwrap();
    let registry = DspNodeRegistry::new();
    let mut render_plan =
        CompiledRenderPlan::compile(&project, sr, RenderSeed::new(42), &registry).unwrap();
    let mut kernel = RenderKernel::new(SampleFrame::new(0));
    let mut adapter =
        GroupBusMixAdapter::from_project(&project, sr, &BTreeMap::new(), &BTreeMap::new()).unwrap();
    let mut block_out = BlockOutput::zeroed();

    assert_no_alloc(|| {
        for _ in 0..16 {
            let res = adapter.render_kernel_block_through_group_buses(
                &mut kernel,
                &mut render_plan,
                true,
                &[],
                &mut block_out,
            );
            debug_assert!(res.is_ok());
        }
    });

    let energy: f64 = block_out
        .left
        .iter()
        .chain(block_out.right.iter())
        .map(|&s| {
            assert!(s.is_finite() && s.abs() <= 1.0);
            f64::from(s) * f64::from(s)
        })
        .sum();
    assert!(
        energy > 0.0,
        "adapter produced silent output on demo project"
    );
}
