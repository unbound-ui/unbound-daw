use std::f32::consts::TAU;

use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::control_room::{
    ChannelCheckMode, CrossfeedPreset, MonitorControllerState, MonitorSlotId, SpeakerSimProfile,
};
use unbound_daw_core::patch::NodeKindId;
use unbound_daw_dsp::nodes::control_room_monitor::ControlRoomMonitorProcessor;
use unbound_daw_dsp::{
    BLOCK_FRAMES, DspNodeRegistry, NODE_KIND_FX_CONTROL_ROOM_MONITOR, node_kind_cpu_weight,
};

fn make_stereo_program(frames: usize, sample_rate: f32, amp: f32) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = i as f32 / sample_rate;
        let l = ((TAU * 440.0 * t).sin() * 0.65 + (TAU * 997.0 * t).sin() * 0.35) * amp;
        let r = ((TAU * 440.0 * t + 0.15).sin() * 0.65 + (TAU * 1_320.0 * t).sin() * 0.35) * amp;
        left.push(l);
        right.push(r);
    }
    (left, right)
}

#[test]
fn registry_contains_control_room_monitor_descriptor() {
    let registry = DspNodeRegistry::new();
    let kind = NodeKindId::new(NODE_KIND_FX_CONTROL_ROOM_MONITOR).expect("valid kind");
    let desc = registry
        .descriptor(&kind)
        .expect("control room monitor descriptor registered");
    assert_eq!(desc.ports.len(), 2);
    assert_eq!(desc.params.len(), 13);
    assert!(desc.param("active_slot").is_some());
    assert!(desc.param("master_level_db").is_some());
    assert!(desc.param("offline_bypass").is_some());
    assert!(node_kind_cpu_weight(NODE_KIND_FX_CONTROL_ROOM_MONITOR) > 0.1);
}

#[test]
fn rt_128_vs_offline_render_parity_within_1e_6_and_zero_alloc() {
    let frames = BLOCK_FRAMES * 24;
    let (in_l, in_r) = make_stereo_program(frames, 48_000.0, 0.72);
    let mut state = MonitorControllerState {
        active_slot: MonitorSlotId::Headphones,
        master_level_db: -3.0,
        ..MonitorControllerState::default()
    };
    state
        .headphone_suite
        .apply_preset(CrossfeedPreset::StandardStudio);
    state.headphone_suite.speaker_sim = SpeakerSimProfile::NearfieldStudio;

    let mut rt_proc = ControlRoomMonitorProcessor::from_core_state(48_000.0, &state);
    let mut off_proc = ControlRoomMonitorProcessor::from_core_state(48_000.0, &state);

    let mut rt_l = vec![0.0_f32; frames];
    let mut rt_r = vec![0.0_f32; frames];
    assert_no_alloc(|| {
        for block in 0..(frames / BLOCK_FRAMES) {
            let start = block * BLOCK_FRAMES;
            let end = start + BLOCK_FRAMES;
            rt_proc.process_range_f32(&in_l, &in_r, &mut rt_l, &mut rt_r, start, end);
        }
    });

    let mut off_l = vec![0.0_f32; frames];
    let mut off_r = vec![0.0_f32; frames];
    off_proc.process_offline_stereo(&in_l, &in_r, &mut off_l, &mut off_r);

    let mut max_abs_diff = 0.0_f32;
    for i in 0..frames {
        let dl = (rt_l[i] - off_l[i]).abs();
        let dr = (rt_r[i] - off_r[i]).abs();
        max_abs_diff = max_abs_diff.max(dl).max(dr);
    }
    assert!(
        max_abs_diff <= 1e-6,
        "RT vs offline max_abs_diff {max_abs_diff} exceeded 1e-6"
    );
}

#[test]
fn offline_export_bypass_is_bit_exact_and_nan_inf_denormal_immune() {
    let frames = BLOCK_FRAMES * 8;
    let (in_l, in_r) = make_stereo_program(frames, 48_000.0, 0.85);
    let mut state = MonitorControllerState {
        active_slot: MonitorSlotId::Headphones,
        mute_active: true,
        dim_active: true,
        dim_amount_db: -20.0,
        channel_check: ChannelCheckMode::MonoSum,
        ..MonitorControllerState::default()
    };
    state.headphone_suite.speaker_sim = SpeakerSimProfile::Smartphone;

    let mut proc = ControlRoomMonitorProcessor::from_core_state(48_000.0, &state);
    proc.set_offline_bypass(true);
    let mut out_l = vec![0.0_f32; frames];
    let mut out_r = vec![0.0_f32; frames];
    proc.process_offline_stereo(&in_l, &in_r, &mut out_l, &mut out_r);
    for i in 0..frames {
        assert_eq!(out_l[i], in_l[i]);
        assert_eq!(out_r[i], in_r[i]);
    }

    proc.set_offline_bypass(false);
    let mut bad_l = vec![0.0_f64; BLOCK_FRAMES];
    let mut bad_r = vec![0.0_f64; BLOCK_FRAMES];
    bad_l[0] = f64::NAN;
    bad_l[1] = f64::INFINITY;
    bad_l[2] = f64::NEG_INFINITY;
    bad_l[3] = 1e-315;
    bad_r[0] = f64::NEG_INFINITY;
    bad_r[1] = f64::NAN;
    bad_r[2] = 1e-315;
    let mut clean_l = vec![0.0_f64; BLOCK_FRAMES];
    let mut clean_r = vec![0.0_f64; BLOCK_FRAMES];
    proc.process_range(&bad_l, &bad_r, &mut clean_l, &mut clean_r, 0, BLOCK_FRAMES);
    assert!(clean_l.iter().all(|v| v.is_finite()));
    assert!(clean_r.iter().all(|v| v.is_finite()));
}
