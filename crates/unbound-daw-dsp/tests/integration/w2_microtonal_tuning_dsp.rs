use assert_no_alloc::assert_no_alloc;
use unbound_daw_core::patch::NodeKindId;
use unbound_daw_core::tuning_studio_bridge::showcase_tuning_system_state;
use unbound_daw_dsp::microtonal_synth_dsp::{AdaptiveJustConfig, AdaptiveJustMode, AuditionTimbre};
use unbound_daw_dsp::nodes::MicrotonalTuningStudioProcessor;
use unbound_daw_dsp::registry::{DspNodeRegistry, NodeCategory};
use unbound_daw_dsp::smoother::param_key_hash;
use unbound_daw_dsp::telemetry::node_kind_cpu_weight;
use unbound_daw_dsp::{BLOCK_FRAMES, NODE_KIND_SYNTH_MICROTONAL_TUNING_STUDIO};

#[test]
fn microtonal_tuning_node_registered_with_metadata_and_cpu_weight() {
    let registry = DspNodeRegistry::new();
    let kind = NodeKindId::new(NODE_KIND_SYNTH_MICROTONAL_TUNING_STUDIO).expect("valid kind");
    let desc = registry
        .descriptor(&kind)
        .expect("microtonal tuning studio descriptor registered");
    assert_eq!(desc.category, NodeCategory::Instrument);
    assert_eq!(desc.params.len(), 8);
    assert!(node_kind_cpu_weight(NODE_KIND_SYNTH_MICROTONAL_TUNING_STUDIO) > 0.0);
}

#[test]
fn microtonal_tuning_rt_zero_alloc_and_offline_parity() {
    for sr in [44_100.0_f64, 48_000.0_f64] {
        let state = showcase_tuning_system_state();
        let mut rt_proc = MicrotonalTuningStudioProcessor::new(sr);
        rt_proc.apply_core_state(&state).unwrap();
        rt_proc.set_timbre(AuditionTimbre::HarmonicOrgan);
        rt_proc.set_adaptive_config(AdaptiveJustConfig {
            mode: AdaptiveJustMode::ClassicTriads,
            depth: 1.0,
            smooth_ms: 20.0,
            anchor_root_hz_drift_limit_cents: 20.0,
        });

        let mut off_proc = MicrotonalTuningStudioProcessor::new(sr);
        off_proc.apply_core_state(&state).unwrap();
        off_proc.set_timbre(AuditionTimbre::HarmonicOrgan);
        off_proc.set_adaptive_config(AdaptiveJustConfig {
            mode: AdaptiveJustMode::ClassicTriads,
            depth: 1.0,
            smooth_ms: 20.0,
            anchor_root_hz_drift_limit_cents: 20.0,
        });

        let total_blocks = 32;
        let total_frames = total_blocks * BLOCK_FRAMES;
        let events = [
            (0_usize, true, 60_u8, 100_u8),
            (0, true, 64, 96),
            (0, true, 67, 96),
            (BLOCK_FRAMES * 24, false, 60, 0),
        ];

        let (off_l, off_r) = off_proc.process_offline_stereo(&events, total_frames);

        let mut rt_l = vec![0.0_f32; total_frames];
        let mut rt_r = vec![0.0_f32; total_frames];
        assert_no_alloc(|| {
            rt_proc.note_on(60, 100);
            rt_proc.note_on(64, 96);
            rt_proc.note_on(67, 96);
            for blk in 0..total_blocks {
                let start = blk * BLOCK_FRAMES;
                if start == BLOCK_FRAMES * 24 {
                    rt_proc.note_off(60);
                }
                rt_proc.process_range_f32(&mut rt_l, &mut rt_r, start..start + BLOCK_FRAMES);
            }
        });

        let mut max_abs_diff = 0.0_f32;
        for i in 0..total_frames {
            assert!(rt_l[i].is_finite() && rt_r[i].is_finite());
            assert!(off_l[i].is_finite() && off_r[i].is_finite());
            max_abs_diff = max_abs_diff
                .max((rt_l[i] - off_l[i]).abs())
                .max((rt_r[i] - off_r[i]).abs());
        }
        assert!(
            max_abs_diff <= 1e-6,
            "RT vs offline max_abs_diff {max_abs_diff} at sr={sr}"
        );
    }
}

#[test]
fn microtonal_tuning_nan_inf_denormal_immunity_and_hermode_telemetry() {
    let mut proc = MicrotonalTuningStudioProcessor::new(48_000.0);
    proc.set_float_param_by_hash(param_key_hash("adaptive_depth"), f64::NAN);
    proc.set_float_param_by_hash(param_key_hash("reference_a4_hz"), f64::INFINITY);
    proc.set_float_param_by_hash(param_key_hash("master_gain"), f64::NEG_INFINITY);
    let mut bad_table = [440.0_f64; 128];
    bad_table[60] = f64::NAN;
    bad_table[64] = f64::INFINITY;
    bad_table[67] = -10.0;
    proc.set_tuning_table_hz(&bad_table);

    proc.note_on(60, 110);
    proc.note_on(64, 100);
    proc.note_on(67, 100);

    let mut out_l = [0.0_f64; BLOCK_FRAMES * 8];
    let mut out_r = [0.0_f64; BLOCK_FRAMES * 8];
    proc.process_range(&mut out_l, &mut out_r, 0..BLOCK_FRAMES * 8);

    for i in 0..out_l.len() {
        assert!(out_l[i].is_finite() && out_r[i].is_finite());
        assert!(out_l[i] == 0.0 || out_l[i].abs() >= 1.0e-20);
        assert!(out_r[i] == 0.0 || out_r[i].abs() >= 1.0e-20);
    }

    let snap = proc.telemetry_snapshot();
    assert_eq!(snap.active_voice_count, 3);
    assert!(snap.mean_purity_score.is_finite());
    assert!(snap.max_beat_freq_hz.is_finite());
}
