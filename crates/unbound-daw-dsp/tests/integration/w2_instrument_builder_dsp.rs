use unbound_daw_core::instrument_builder::AutoSamplerScanPlan;
use unbound_daw_core::patch::NodeKindId;
use unbound_daw_dsp::loop_seam_dsp::EqualPowerLoopReader;
use unbound_daw_dsp::nodes::multisample_builder::{
    MultisampleBuilderProcessor, run_offline_autosampler_pipeline,
    synthesize_autosampler_capture_mono,
};
use unbound_daw_dsp::smoother::param_key_hash;
use unbound_daw_dsp::{
    BLOCK_FRAMES, DspNodeRegistry, NODE_KIND_INST_MULTISAMPLE_BUILDER, NodeCategory, RenderSeed,
};

#[test]
fn multisample_builder_node_registered_and_rt_matches_offline_within_1e6() {
    let registry = DspNodeRegistry::new();
    let kind_id = NodeKindId::new(NODE_KIND_INST_MULTISAMPLE_BUILDER).expect("valid kind id");
    let desc = registry
        .descriptor(&kind_id)
        .expect("multisample builder descriptor registered");
    assert_eq!(desc.category, NodeCategory::Instrument);
    assert!(desc.params.len() >= 14);

    let seed = RenderSeed::new(42);
    let mut rt_proc = MultisampleBuilderProcessor::new(48_000.0, seed);
    let mut off_proc = MultisampleBuilderProcessor::new(48_000.0, seed);

    for key in [48u8, 55, 60, 64, 67, 72] {
        rt_proc.note_on(key, 108);
        off_proc.note_on(key, 108);
    }

    let total_frames = BLOCK_FRAMES * 16;
    let mut rt_l = vec![0.0_f64; total_frames];
    let mut rt_r = vec![0.0_f64; total_frames];
    let mut off_l = vec![0.0_f64; total_frames];
    let mut off_r = vec![0.0_f64; total_frames];

    for chunk_idx in 0..16 {
        let start = chunk_idx * BLOCK_FRAMES;
        let end = start + BLOCK_FRAMES;
        rt_proc.process_range(&mut rt_l, &mut rt_r, start..end);
    }
    off_proc.process_range(&mut off_l, &mut off_r, 0..total_frames);

    let mut max_abs_diff = 0.0_f64;
    let mut peak = 0.0_f64;
    for idx in 0..total_frames {
        assert!(rt_l[idx].is_finite());
        assert!(rt_r[idx].is_finite());
        assert!(off_l[idx].is_finite());
        assert!(off_r[idx].is_finite());
        max_abs_diff = max_abs_diff
            .max((rt_l[idx] - off_l[idx]).abs())
            .max((rt_r[idx] - off_r[idx]).abs());
        peak = peak.max(rt_l[idx].abs()).max(rt_r[idx].abs());
    }
    assert!(peak > 0.01, "expected audible multisample output");
    assert!(
        max_abs_diff <= 1.0e-6,
        "RT vs offline max_abs_diff {max_abs_diff} exceeded 1e-6"
    );
}

#[test]
fn multisample_builder_nan_inf_denormal_param_immunity() {
    let mut proc = MultisampleBuilderProcessor::new(48_000.0, RenderSeed::new(7));
    assert!(!proc.set_float_param_by_hash(param_key_hash("filter_cutoff_hz"), f64::NAN));
    assert!(!proc.set_float_param_by_hash(param_key_hash("master_gain_db"), f64::INFINITY));
    assert!(!proc.set_float_param_by_hash(param_key_hash("glide_time_ms"), f64::NEG_INFINITY));
    proc.set_pitch_bend(f32::NAN);
    proc.set_mod_wheel(f32::INFINITY);
    proc.set_aftertouch(f32::NEG_INFINITY);

    proc.note_on(60, 100);
    let mut out_l = [0.0_f32; BLOCK_FRAMES];
    let mut out_r = [0.0_f32; BLOCK_FRAMES];
    proc.process_range_f32(&mut out_l, &mut out_r, 0, BLOCK_FRAMES);
    for idx in 0..BLOCK_FRAMES {
        assert!(out_l[idx].is_finite());
        assert!(out_r[idx].is_finite());
        assert!(out_l[idx] == 0.0 || out_l[idx].abs() >= 1.0e-24);
        assert!(out_r[idx] == 0.0 || out_r[idx].abs() >= 1.0e-24);
    }
}

#[test]
fn offline_autosampler_pipeline_trims_tunes_loops_and_matches_rt_reader() {
    let plan = AutoSamplerScanPlan {
        instrument_name_zh: String::from("离线自动采样电钢"),
        low_midi_key: 48,
        high_midi_key: 60,
        pitch_step_semitones: 6,
        velocity_layers: vec![64, 127],
        round_robin_takes: 1,
        capture_release_triggers: false,
        sustain_duration_ms: 400,
        release_tail_ms: 100,
        pre_roll_ms: 12,
        auto_trim_silence_db: -60.0,
        auto_detect_loop: true,
        auto_yin_tune: true,
    };

    let batch = run_offline_autosampler_pipeline(&plan, 48_000.0, 15.0)
        .expect("run offline autosampler pipeline");
    assert_eq!(batch.reports.len(), 6);
    assert_eq!(batch.document.zones.len(), 6);
    for report in &batch.reports {
        assert!(report.yin_pitch.voiced);
        assert_eq!(report.yin_pitch.nearest_midi_key, report.midi_key);
        assert!(
            (report.yin_pitch.fine_tune_cents + 15).abs() <= 2,
            "unexpected fine tune: {}",
            report.yin_pitch.fine_tune_cents
        );
        assert!(report.best_loop.seam_correlation >= 0.95);
    }

    let first = &batch.reports[0];
    let src = synthesize_autosampler_capture_mono(
        first.midi_key,
        first.velocity,
        48_000.0,
        576,
        12_000,
        1920,
        15.0,
    );
    let trimmed = &src[first.trim_bounds.start_frame..first.trim_bounds.end_frame];
    let mut rt_reader = EqualPowerLoopReader::new(
        first.best_loop.loop_start_frame,
        first.best_loop.loop_end_frame,
        first.best_loop.crossfade_frames,
    )
    .expect("rt loop reader");
    let mut off_reader = EqualPowerLoopReader::new(
        first.best_loop.loop_start_frame,
        first.best_loop.loop_end_frame,
        first.best_loop.crossfade_frames,
    )
    .expect("offline loop reader");

    let total = BLOCK_FRAMES * 24;
    let mut rt_out = vec![0.0_f32; total];
    let mut off_out = vec![0.0_f32; total];
    for blk in 0..24 {
        let s = blk * BLOCK_FRAMES;
        rt_reader
            .process_block(trimmed, &mut rt_out[s..s + BLOCK_FRAMES])
            .expect("rt block");
    }
    off_reader
        .render_offline(trimmed, total, &mut off_out)
        .expect("offline render");
    let max_diff = rt_out
        .iter()
        .zip(off_out.iter())
        .map(|(a, b)| (a - b).abs())
        .fold(0.0_f32, f32::max);
    assert!(max_diff <= 1.0e-6, "loop reader max_diff {max_diff} > 1e-6");
}
