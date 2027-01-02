use super::*;

#[test]
fn dry_delay_line_exact_sample_alignment() {
    let mut line = DryDelayLine::new(4, 16);
    let inputs = [1.0_f32, 2.0, 3.0, 4.0, 5.0, 6.0, 7.0];
    let mut outputs = Vec::new();
    for &x in &inputs {
        outputs.push(line.process_sample(x));
    }
    assert_eq!(outputs, vec![0.0, 0.0, 0.0, 0.0, 1.0, 2.0, 3.0]);

    let mut zero_line = DryDelayLine::new(0, 16);
    let mut zero_out = Vec::new();
    for &x in &inputs {
        zero_out.push(zero_line.process_sample(x));
    }
    assert_eq!(zero_out, inputs.to_vec());
}

#[test]
fn crossfade_curves_endpoints_and_equal_power() {
    let curves = [
        CrossfadeCurve::Linear,
        CrossfadeCurve::EqualPower,
        CrossfadeCurve::RaisedCosine,
        CrossfadeCurve::SCurve,
    ];
    for curve in curves {
        let (d0, w0) = compute_gains(0.0, curve);
        let (d1, w1) = compute_gains(1.0, curve);
        assert!(d0.abs() < 1e-6);
        assert!((w0 - 1.0).abs() < 1e-6);
        assert!((d1 - 1.0).abs() < 1e-6);
        assert!(w1.abs() < 1e-6);
    }

    for step in 0..=10 {
        let t = step as f32 / 10.0;
        let (d, w) = compute_gains(t, CrossfadeCurve::EqualPower);
        let energy = d * d + w * w;
        assert!((energy - 1.0).abs() < 1e-5);
    }
}

#[test]
fn active_slot_primes_dry_delay_line_continuously() {
    let policy = BypassPolicy {
        fade_samples: 1,
        curve: CrossfadeCurve::Linear,
        keep_dry_delay_locked: true,
        silence_wet_when_bypassed: false,
        max_latency_samples: 64,
    };
    let slot_res = SoftBypassSlot::new(NodeId(1), 1, 3, policy);
    assert!(slot_res.is_ok());
    let mut slot = match slot_res {
        Ok(s) => s,
        Err(_) => return,
    };

    let dry_a = [10.0_f32, 20.0, 30.0, 40.0];
    let wet_a = [1.0_f32, 1.0, 1.0, 1.0];
    let mut out_a = [0.0_f32; 4];
    let rep_a = slot.process_block(&[&dry_a], &[&wet_a], &mut [&mut out_a]);
    assert!(rep_a.is_ok());
    assert_eq!(out_a, wet_a);

    slot.request_bypass(true);
    let dry_b = [50.0_f32, 60.0, 70.0];
    let wet_b = [1.0_f32, 1.0, 1.0];
    let mut out_b = [0.0_f32; 3];
    let rep_b = slot.process_block(&[&dry_b], &[&wet_b], &mut [&mut out_b]);
    assert!(rep_b.is_ok());
    assert_eq!(out_b, [20.0, 30.0, 40.0]);
    if let Ok(r) = rep_b {
        assert_eq!(r.final_state, BypassState::Bypassed);
        assert_eq!(r.effective_latency_samples, 3);
    }
}

#[test]
fn soft_bypass_fade_is_click_free_across_curves() {
    let curves = [
        CrossfadeCurve::Linear,
        CrossfadeCurve::EqualPower,
        CrossfadeCurve::RaisedCosine,
        CrossfadeCurve::SCurve,
    ];
    for curve in curves {
        let policy = BypassPolicy {
            fade_samples: 64,
            curve,
            keep_dry_delay_locked: true,
            silence_wet_when_bypassed: false,
            max_latency_samples: 128,
        };
        let slot_res = SoftBypassSlot::new(NodeId(2), 1, 0, policy);
        assert!(slot_res.is_ok());
        let mut slot = match slot_res {
            Ok(s) => s,
            Err(_) => return,
        };

        let dry = vec![1.0_f32; 64];
        let wet = vec![0.5_f32; 64];
        let mut out = vec![0.0_f32; 64];
        let init_rep = slot.process_block(&[&dry], &[&wet], &mut [&mut out]);
        assert!(init_rep.is_ok());

        slot.request_bypass(true);
        let mut fade_out = vec![0.0_f32; 64];
        let fade_rep = slot.process_block(&[&dry], &[&wet], &mut [&mut fade_out]);
        assert!(fade_rep.is_ok());
        if let Ok(r) = fade_rep {
            assert_eq!(r.final_state, BypassState::Bypassed);
            assert!(r.max_step_delta < 0.05);
        }
    }
}

#[test]
fn mid_fade_reversal_preserves_continuity() {
    let policy = BypassPolicy {
        fade_samples: 10,
        curve: CrossfadeCurve::Linear,
        keep_dry_delay_locked: true,
        silence_wet_when_bypassed: false,
        max_latency_samples: 16,
    };
    let slot_res = SoftBypassSlot::new(NodeId(3), 1, 0, policy);
    assert!(slot_res.is_ok());
    let mut slot = match slot_res {
        Ok(s) => s,
        Err(_) => return,
    };

    let dry = [1.0_f32; 4];
    let wet = [1.0_f32; 4];
    let mut out = [0.0_f32; 4];
    slot.request_bypass(true);
    let r1 = slot.process_block(&[&dry], &[&wet], &mut [&mut out]);
    assert!(r1.is_ok());
    assert_eq!(slot.state(), BypassState::Bypassing);
    assert_eq!(slot.fade_position(), 4);

    slot.request_bypass(false);
    assert_eq!(slot.state(), BypassState::Engaging);
    assert_eq!(slot.fade_position(), 4);

    let r2 = slot.process_block(&[&dry], &[&wet], &mut [&mut out]);
    assert!(r2.is_ok());
    assert_eq!(slot.state(), BypassState::Active);
    assert_eq!(slot.fade_position(), 0);
}

#[test]
fn graph_pdc_parallel_branch_alignment_and_invariance() {
    let mut graph = AudioGraphBypassPdcSpec::new();
    let policy = BypassPolicy::default();

    let s1 = SoftBypassSlot::new(NodeId(1), 2, 128, policy);
    let s2 = SoftBypassSlot::new(NodeId(2), 2, 512, policy);
    let s3 = SoftBypassSlot::new(NodeId(3), 2, 64, policy);
    let s4 = SoftBypassSlot::new(NodeId(4), 2, 32, policy);
    assert!(s1.is_ok() && s2.is_ok() && s3.is_ok() && s4.is_ok());

    if let (Ok(n1), Ok(n2), Ok(n3), Ok(n4)) = (s1, s2, s3, s4) {
        assert!(graph.register_node(n1).is_ok());
        assert!(graph.register_node(n2).is_ok());
        assert!(graph.register_node(n3).is_ok());
        assert!(graph.register_node(n4).is_ok());
    }

    assert!(graph.connect_edge(NodeId(1), NodeId(2)).is_ok());
    assert!(graph.connect_edge(NodeId(1), NodeId(3)).is_ok());
    assert!(graph.connect_edge(NodeId(2), NodeId(4)).is_ok());
    assert!(graph.connect_edge(NodeId(3), NodeId(4)).is_ok());

    let summary_res = graph.compute_path_pdc_summary();
    assert!(summary_res.is_ok());
    if let Ok(summary) = summary_res {
        assert_eq!(summary.max_graph_latency_samples, 672);
        assert_eq!(
            summary.branch_comp_delays.get(&(NodeId(2), NodeId(4))),
            Some(&0)
        );
        assert_eq!(
            summary.branch_comp_delays.get(&(NodeId(3), NodeId(4))),
            Some(&448)
        );
    }

    let inv = graph.verify_bypass_invariance(NodeId(2));
    assert!(inv.is_ok());
    if let Ok(rep) = inv {
        assert!(rep.is_invariant);
        assert_eq!(rep.active_path_latency, 512);
        assert_eq!(rep.bypassed_path_latency, 512);
    }

    assert!(graph.set_node_bypass(NodeId(2), true).is_ok());
    let snap = graph.snapshot_metrics();
    assert_eq!(snap.total_nodes, 4);
    assert_eq!(snap.total_edges, 4);
    assert_eq!(snap.bypassing_nodes, 1);
    assert_eq!(snap.active_nodes, 3);
    assert_eq!(snap.locked_delay_nodes, 4);
    assert_eq!(snap.total_declared_latency_samples, 736);
}

#[test]
fn graph_rejects_cycles_and_invalid_inputs_in_chinese() {
    let mut graph = AudioGraphBypassPdcSpec::new();
    let policy = BypassPolicy {
        max_latency_samples: 100,
        ..BypassPolicy::default()
    };

    let bad_fade = BypassPolicy {
        fade_samples: 0,
        ..BypassPolicy::default()
    };
    let err_fade = SoftBypassSlot::new(NodeId(10), 2, 0, bad_fade);
    assert!(err_fade.is_err());
    if let Err(e) = err_fade {
        assert!(e.to_string().contains("交叉淡化采样数无效"));
    }

    let err_lat = SoftBypassSlot::new(NodeId(11), 2, 200, policy);
    assert!(err_lat.is_err());
    if let Err(e) = err_lat {
        assert!(e.to_string().contains("超出上限"));
    }

    if let (Ok(a), Ok(b)) = (
        SoftBypassSlot::new(NodeId(1), 2, 10, policy),
        SoftBypassSlot::new(NodeId(2), 2, 20, policy),
    ) {
        assert!(graph.register_node(a).is_ok());
        assert!(graph.register_node(b).is_ok());
    }
    assert!(graph.connect_edge(NodeId(1), NodeId(2)).is_ok());
    let cycle_res = graph.connect_edge(NodeId(2), NodeId(1));
    assert!(cycle_res.is_err());
    if let Err(e) = cycle_res {
        assert!(e.to_string().contains("环路"));
    }
}
