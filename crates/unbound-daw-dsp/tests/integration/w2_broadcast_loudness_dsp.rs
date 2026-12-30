use std::f32::consts::TAU;

use unbound_daw_core::broadcast_loudness_spec::{BroadcastLoudnessConfig, LoudnessStandardId};
use unbound_daw_core::patch::NodeKindId;
use unbound_daw_dsp::nodes::broadcast_loudness_qc::BroadcastLoudnessQcProcessor;
use unbound_daw_dsp::{
    BLOCK_FRAMES, DspNodeRegistry, NODE_KIND_FX_BROADCAST_LOUDNESS_QC, node_kind_cpu_weight,
};

const fn param_hash(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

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
fn registry_contains_broadcast_loudness_qc_descriptor() {
    let registry = DspNodeRegistry::new();
    let kind = NodeKindId::new(NODE_KIND_FX_BROADCAST_LOUDNESS_QC).expect("valid kind");
    let desc = registry
        .descriptor(&kind)
        .expect("broadcast loudness qc descriptor registered");
    assert_eq!(desc.ports.len(), 2);
    assert_eq!(desc.params.len(), 11);
    assert!(desc.param("standard").is_some());
    assert!(desc.param("ceiling_dbtp").is_some());
    assert!(desc.param("limiter_enabled").is_some());
    assert!(desc.param("norm_audition_enabled").is_some());
    assert!(node_kind_cpu_weight(NODE_KIND_FX_BROADCAST_LOUDNESS_QC) > 0.1);
}

#[test]
fn rt_128_vs_offline_render_parity_within_1e_6() {
    let frames = BLOCK_FRAMES * 40;
    let (in_l, in_r) = make_stereo_program(frames, 48_000.0, 0.72);
    let cfg = BroadcastLoudnessConfig {
        primary_standard: LoudnessStandardId::Spotify,
        limiter_ceiling_dbtp: -1.0,
        ..BroadcastLoudnessConfig::default()
    };

    let mut rt_proc = BroadcastLoudnessQcProcessor::from_core_config(48_000.0, &cfg);
    let mut off_proc = BroadcastLoudnessQcProcessor::from_core_config(48_000.0, &cfg);
    assert!(rt_proc.latency_samples() > 0);
    assert_eq!(rt_proc.latency_samples(), off_proc.latency_samples());

    let mut rt_l = vec![0.0_f32; frames];
    let mut rt_r = vec![0.0_f32; frames];
    for block in 0..(frames / BLOCK_FRAMES) {
        let start = block * BLOCK_FRAMES;
        let end = start + BLOCK_FRAMES;
        rt_proc.process_range_f32(&in_l, &in_r, &mut rt_l, &mut rt_r, start, end);
    }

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
fn true_peak_limiter_enforces_ceiling_and_nan_inf_denormal_immunity() {
    let mut proc = BroadcastLoudnessQcProcessor::new(48_000.0);
    assert!(proc.set_float_param_by_hash(param_hash("ceiling_dbtp"), -1.0));
    assert!(proc.set_float_param_by_hash(param_hash("drive_db"), 6.0));
    assert!(proc.set_enum_index_by_hash(param_hash("standard"), 3));

    let frames = BLOCK_FRAMES * 60;
    let (in_l, in_r) = make_stereo_program(frames, 48_000.0, 1.4);
    let mut out_l = vec![0.0_f32; frames];
    let mut out_r = vec![0.0_f32; frames];
    proc.process_offline_stereo(&in_l, &in_r, &mut out_l, &mut out_r);

    let snap = proc.telemetry_snapshot();
    assert!(snap.limiter.output_true_peak_dbtp <= -0.95);
    assert!(snap.limiter.peak_gain_reduction_db > 0.5);
    assert!(snap.meter.momentary_lufs.is_finite());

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
