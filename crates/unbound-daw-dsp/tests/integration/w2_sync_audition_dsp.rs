use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::NodeKindId;
use unbound_daw_dsp::nodes::sync_audition::SyncAuditionProcessor;
use unbound_daw_dsp::sync_audition_dsp::{LaunchQuantizeMode, SyncAuditionParams};
use unbound_daw_dsp::{
    BLOCK_FRAMES, DspNodeRegistry, NODE_KIND_FX_SYNC_AUDITION, node_kind_cpu_weight,
};

fn make_stereo_test_sample(frames: usize, sample_rate_hz: f32) -> (Vec<f32>, Vec<f32>) {
    let mut left = Vec::with_capacity(frames);
    let mut right = Vec::with_capacity(frames);
    for i in 0..frames {
        let t = i as f32 / sample_rate_hz;
        let env = 0.75 + 0.25 * (std::f32::consts::TAU * 2.0 * t).sin();
        let l = (std::f32::consts::TAU * 220.0 * t).sin() * 0.65 * env;
        let r = (std::f32::consts::TAU * 330.0 * t).sin() * 0.60 * env;
        left.push(l);
        right.push(r);
    }
    (left, right)
}

#[test]
fn registry_descriptor_and_cpu_weight_present() {
    let registry = DspNodeRegistry::new();
    let kind = NodeKindId::new(NODE_KIND_FX_SYNC_AUDITION).expect("valid kind");
    let desc = registry
        .descriptor(&kind)
        .expect("sync audition descriptor registered");
    assert_eq!(desc.kind.as_str(), NODE_KIND_FX_SYNC_AUDITION);
    assert!(desc.params.len() >= 14);
    assert!(desc.param("sync_bpm_enabled").is_some());
    assert!(desc.param("quantize_mode").is_some());
    assert!(desc.param("audition_mix").is_some());
    assert!(node_kind_cpu_weight(NODE_KIND_FX_SYNC_AUDITION) > 0.0);
}

#[test]
fn rt_128_frames_matches_offline_within_1e6_and_zero_alloc() {
    let sr = 48_000.0_f64;
    let total_frames = BLOCK_FRAMES * 16;
    let (src_l, src_r) = make_stereo_test_sample(8_192, sr as f32);

    let params = SyncAuditionParams {
        sync_bpm_enabled: true,
        sync_key_enabled: true,
        source_bpm: 120.0,
        project_bpm: 128.0,
        source_key_pc: 9,
        project_key_pc: 0,
        source_lufs: -12.0,
        target_lufs: -14.0,
        gain_trim_db: -1.5,
        loudness_match_enabled: true,
        loop_enabled: true,
        fade_ms: 8.0,
        quantize_mode: LaunchQuantizeMode::Immediate,
    };

    let mut rt_proc = SyncAuditionProcessor::new_with_capacity(sr, 16_384);
    rt_proc
        .load_stereo_slice(&src_l, &src_r)
        .expect("load rt sample");
    rt_proc.set_params(params);
    rt_proc.trigger(0.0, 4.0);

    let mut off_proc = SyncAuditionProcessor::new_with_capacity(sr, 16_384);
    off_proc
        .load_stereo_slice(&src_l, &src_r)
        .expect("load offline sample");
    off_proc.set_params(params);
    off_proc.trigger(0.0, 4.0);

    let dry_in_l = vec![0.0_f32; total_frames];
    let dry_in_r = vec![0.0_f32; total_frames];
    let mut rt_out_l = vec![0.0_f32; total_frames];
    let mut rt_out_r = vec![0.0_f32; total_frames];
    let mut off_out_l = vec![0.0_f32; total_frames];
    let mut off_out_r = vec![0.0_f32; total_frames];

    assert_no_alloc(|| {
        for blk in 0..16 {
            let start = blk * BLOCK_FRAMES;
            let end = start + BLOCK_FRAMES;
            rt_proc.process_range_f32(
                &dry_in_l,
                &dry_in_r,
                &mut rt_out_l,
                &mut rt_out_r,
                start,
                end,
            );
        }
    });

    off_proc.process_offline_stereo(&dry_in_l, &dry_in_r, &mut off_out_l, &mut off_out_r);

    let mut max_abs_diff = 0.0_f32;
    let mut max_peak = 0.0_f32;
    for i in 0..total_frames {
        let dl = (rt_out_l[i] - off_out_l[i]).abs();
        let dr = (rt_out_r[i] - off_out_r[i]).abs();
        max_abs_diff = max_abs_diff.max(dl).max(dr);
        max_peak = max_peak.max(rt_out_l[i].abs()).max(rt_out_r[i].abs());
    }
    assert!(
        max_abs_diff <= 1e-6,
        "RT vs offline max_abs_diff exceeded 1e-6: {max_abs_diff}"
    );
    assert!(max_peak > 0.01, "audition output should be audible");
    assert!(
        max_peak <= rt_proc.limiter_ceiling_linear() + 1e-3,
        "output peak {max_peak} exceeded limiter ceiling"
    );

    let snap = rt_proc.telemetry_snapshot();
    assert!(snap.is_playing);
    assert!(snap.playhead_norm.is_finite());
    assert!(snap.applied_tempo_ratio > 1.0);
}

#[test]
fn nan_inf_denormal_immunity_and_host_tempo_sync() {
    let mut proc = SyncAuditionProcessor::new_with_capacity(48_000.0, 4_096);
    proc.set_audition_mix(0.5);
    proc.set_tempo_bpm(132.0);
    assert!((proc.params().project_bpm - 132.0).abs() < 1e-4);

    let mut in_l = [0.0_f64; BLOCK_FRAMES];
    let mut in_r = [0.0_f64; BLOCK_FRAMES];
    in_l[0] = f64::NAN;
    in_r[1] = f64::INFINITY;
    in_l[2] = f64::NEG_INFINITY;
    in_r[3] = 1e-30;
    in_l[4] = -1e-30;

    let mut out_l = [0.0_f64; BLOCK_FRAMES];
    let mut out_r = [0.0_f64; BLOCK_FRAMES];
    assert_no_alloc(|| {
        proc.process_range(&in_l, &in_r, &mut out_l, &mut out_r, 0, BLOCK_FRAMES);
    });
    for i in 0..BLOCK_FRAMES {
        assert!(out_l[i].is_finite(), "non-finite out_l[{i}]");
        assert!(out_r[i].is_finite(), "non-finite out_r[{i}]");
    }
}
