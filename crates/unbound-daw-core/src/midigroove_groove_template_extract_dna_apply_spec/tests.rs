use super::*;

fn synth_percussive_loop(
    sample_rate: f64,
    bpm: f64,
    bars: usize,
    hit_positions_and_amps: &[(f64, f64)],
) -> Vec<f32> {
    let beats_per_bar = 4.0_f64;
    let total_seconds = (bars as f64 * beats_per_bar * 60.0) / bpm;
    let total_samples = (total_seconds * sample_rate).round() as usize + 2048;
    let mut buf = vec![0.0_f32; total_samples];
    for &(step_pos, amp) in hit_positions_and_amps {
        let hit_sec = (step_pos * 0.25 * 60.0) / bpm;
        let start = (hit_sec * sample_rate).round() as usize;
        let len = (0.065 * sample_rate).round() as usize;
        for i in 0..len {
            let idx = start + i;
            if idx >= buf.len() {
                break;
            }
            let t = i as f64 / sample_rate;
            let env = (-t * 68.0).exp();
            let body = (2.0 * core::f64::consts::PI * 140.0 * t).sin();
            let click = (2.0 * core::f64::consts::PI * 2200.0 * t).sin() * (-t * 280.0).exp();
            buf[idx] += ((body * 0.75 + click * 0.45) * env * amp) as f32;
        }
    }
    buf
}

fn make_straight_sixteenth_clip(
    clip_id: &str,
    ppq: u32,
    bars: u16,
    pitch: u8,
) -> MidiClipDescriptor {
    let step_ticks = u64::from(ppq) / 4;
    let total_steps = u64::from(bars) * 16;
    let mut notes = Vec::with_capacity(total_steps as usize);
    for i in 0..total_steps {
        let vel = if i % 4 == 0 { 100 } else { 80 };
        notes.push(MidiNoteEvent {
            note_id: i + 1,
            pitch,
            channel: 0,
            start_tick: i * step_ticks,
            duration_ticks: step_ticks,
            velocity: vel,
            release_velocity: 64,
            locked: false,
            muted: false,
        });
    }
    MidiClipDescriptor {
        clip_id: clip_id.to_string(),
        name: "直拍十六分音符片段".to_string(),
        start_tick: 0,
        length_ticks: total_steps * step_ticks,
        notes,
    }
}

#[test]
fn time_signature_and_grid_calculations() {
    let sig44 = TimeSignature::new(4, 4).ok();
    assert!(sig44.is_some());
    let s44 = sig44.unwrap_or_else(TimeSignature::four_four);
    assert!(!s44.is_compound());
    assert_eq!(s44.ticks_per_bar(480), Ok(1920));
    assert_eq!(SubdivisionGrid::Sixteenth.steps_per_bar(s44), Ok(16));
    assert_eq!(SubdivisionGrid::EighthTriplet.steps_per_bar(s44), Ok(12));
    assert_eq!(
        SubdivisionGrid::CustomStepsPerBar(24).steps_per_bar(s44),
        Ok(24)
    );
    assert_eq!(
        SubdivisionGrid::Sixteenth.ticks_per_step(s44, 480),
        Ok(120.0)
    );

    let sig68 = TimeSignature::new(6, 8);
    assert!(sig68.is_ok());
    if let Ok(s68) = sig68 {
        assert!(s68.is_compound());
        assert_eq!(s68.ticks_per_bar(480), Ok(1440));
        assert_eq!(SubdivisionGrid::Eighth.steps_per_bar(s68), Ok(6));
    }

    assert!(TimeSignature::new(0, 4).is_err());
    assert!(TimeSignature::new(4, 3).is_err());
    assert!(
        SubdivisionGrid::CustomStepsPerBar(0)
            .steps_per_bar(s44)
            .is_err()
    );
    assert!(s44.ticks_per_bar(0).is_err());

    let tempo = TempoSpan::new(120.0, 480, 48_000.0);
    assert!(tempo.is_ok());
    if let Ok(tp) = tempo {
        assert!((tp.ticks_per_second() - 960.0).abs() < 1.0e-9);
        assert!((tp.ticks_to_ms(480.0) - 500.0).abs() < 1.0e-9);
        assert!((tp.ms_to_ticks(250.0) - 240.0).abs() < 1.0e-9);
        assert!((tp.samples_to_ticks(24_000.0) - 480.0).abs() < 1.0e-9);
        assert!((tp.ticks_to_samples(480.0) - 24_000.0).abs() < 1.0e-6);
    }
    assert!(TempoSpan::new(10.0, 480, 48_000.0).is_err());
    assert!(TempoSpan::new(120.0, 480, 1000.0).is_err());
}

#[test]
fn audio_transient_extraction_detects_swung_hits_and_accents() {
    let bpm = 120.0;
    let sr = 48_000.0;
    let hits = [
        (0.05, 0.95),
        (1.22, 0.55),
        (2.02, 0.78),
        (3.24, 0.50),
        (4.04, 0.92),
        (5.23, 0.58),
        (6.02, 0.76),
        (7.21, 0.52),
    ];
    let audio = synth_percussive_loop(sr, bpm, 1, &hits);
    let mut cfg = match AudioTransientConfig::default_drum_groove(bpm) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "意外的配置错误：{}", e);
            return;
        }
    };
    cfg.sample_rate_hz = sr;
    cfg.method = OnsetDetectionMethod::DualBandPercussive;
    let report = match AudioTransientExtractor::detect_transients(&audio, &cfg) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "瞬态检测失败：{}", e);
            return;
        }
    };
    assert!(report.transients.len() >= 6);
    assert!(report.peak_amplitude > 0.3);

    let tpl = match AudioTransientExtractor::extract_template(
        "audio_swing_1",
        "音频摇摆模板",
        &audio,
        &cfg,
    ) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "模板提取失败：{}", e);
            return;
        }
    };
    assert_eq!(tpl.source_kind, GrooveDnaSourceKind::AudioTransient);
    assert!(tpl.metrics.swing_percent > 52.0);
    assert!(tpl.metrics.accent_contrast > 0.05);
    assert!(tpl.validate().is_ok());

    for method in [
        OnsetDetectionMethod::EnergyRise,
        OnsetDetectionMethod::HighFrequencyContent,
        OnsetDetectionMethod::EnvelopeSlope,
    ] {
        cfg.method = method;
        let res = AudioTransientExtractor::detect_transients(&audio, &cfg);
        assert!(res.is_ok());
    }

    let mut bad_audio = audio.clone();
    bad_audio[10] = f32::NAN;
    let err = AudioTransientExtractor::detect_transients(&bad_audio, &cfg);
    assert!(err.is_err());
    if let Err(e) = err {
        assert!(e.to_string().contains("音频信号数据无效"));
    }

    let silent = vec![0.0_f32; 4096];
    let silent_err = AudioTransientExtractor::extract_template("empty", "空音频", &silent, &cfg);
    assert!(silent_err.is_err());
}

#[test]
fn midi_extraction_supports_filtering_and_aggregation_modes() {
    let mut notes = Vec::new();
    notes.push(MidiNoteEvent::new(1, 36, 9, 0, 100, 120).ok());
    notes.push(MidiNoteEvent::new(2, 38, 9, 148, 80, 72).ok());
    notes.push(MidiNoteEvent::new(3, 38, 9, 152, 90, 96).ok());
    notes.push(MidiNoteEvent::new(4, 36, 9, 240, 110, 104).ok());
    notes.push(MidiNoteEvent::new(5, 42, 9, 390, 70, 60).ok());
    let mut muted = MidiNoteEvent::new(6, 42, 9, 480, 60, 127).ok();
    if let Some(ref mut m) = muted {
        m.muted = true;
    }
    notes.push(muted);

    let clip = MidiClipDescriptor {
        clip_id: "midi_src_1".to_string(),
        name: "源鼓组 MIDI".to_string(),
        start_tick: 0,
        length_ticks: 1920,
        notes: notes.into_iter().flatten().collect(),
    };
    let mut policy = match MidiExtractionPolicy::default_sixteenth(480, 120.0) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "策略初始化失败：{}", e);
            return;
        }
    };
    policy.channel_filter = Some(9);
    policy.ignore_muted = true;

    let tpl_avg = match MidiGrooveExtractor::extract_template("m_avg", "加权均值", &clip, &policy)
    {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "提取失败：{}", e);
            return;
        }
    };
    assert_eq!(tpl_avg.source_kind, GrooveDnaSourceKind::MidiClip);
    assert!(tpl_avg.slots.contains_key(&0));
    assert!(tpl_avg.slots.contains_key(&1));
    assert!(!tpl_avg.slots.contains_key(&4));
    let s1 = tpl_avg.slots.get(&1);
    assert!(s1.is_some());
    if let Some(slot1) = s1 {
        assert_eq!(slot1.hit_count, 2);
        assert!(slot1.timing_offset_ratio > 0.2);
    }

    for agg in [
        SlotAggregationMode::StrongestVelocity,
        SlotAggregationMode::Median,
        SlotAggregationMode::EarliestOnset,
    ] {
        policy.aggregation = agg;
        assert!(MidiGrooveExtractor::extract_template("m_agg", "聚合测试", &clip, &policy).is_ok());
    }
    for norm in [
        AccentNormalizationMode::MeanToHalf,
        AccentNormalizationMode::RmsNormalized,
        AccentNormalizationMode::RawUnit,
    ] {
        policy.accent_normalization = norm;
        assert!(
            MidiGrooveExtractor::extract_template("m_norm", "归一化测试", &clip, &policy).is_ok()
        );
    }

    policy.pitch_filter_min = 90;
    policy.pitch_filter_max = 100;
    let empty_err = MidiGrooveExtractor::extract_template("m_empty", "无命中", &clip, &policy);
    assert!(empty_err.is_err());
    if let Err(e) = empty_err {
        assert!(e.to_string().contains("输入源为空"));
    }
}

#[test]
fn template_normalization_resampling_blending_and_similarity() {
    let sig = TimeSignature::four_four();
    let swing62 = match GrooveDnaTemplate::swing_preset(
        "sw62",
        "摇摆62",
        sig,
        SubdivisionGrid::Sixteenth,
        62.0,
        0.5,
        0.9,
    ) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "预设构建失败：{}", e);
            return;
        }
    };
    let straight = match GrooveDnaTemplate::swing_preset(
        "str50",
        "直拍50",
        sig,
        SubdivisionGrid::Sixteenth,
        50.0,
        0.0,
        1.0,
    ) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "直拍预设失败：{}", e);
            return;
        }
    };
    assert!((swing62.metrics.swing_percent - 62.0).abs() < 0.01);
    assert!((straight.metrics.swing_percent - 50.0).abs() < 0.01);

    let tiled = match swing62.normalize_to_cycle_bars(2, "sw62_2b", "两小节摇摆") {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "扩展小节失败：{}", e);
            return;
        }
    };
    assert_eq!(tiled.bars, 2);
    assert_eq!(tiled.total_steps, 32);

    let folded = match tiled.normalize_to_cycle_bars(1, "sw62_1b", "折叠一小节") {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "折叠小节失败：{}", e);
            return;
        }
    };
    assert_eq!(folded.total_steps, 16);
    assert!((folded.metrics.swing_percent - 62.0).abs() < 0.01);

    let resampled = match swing62.resample_grid(SubdivisionGrid::Eighth, "sw62_8th", "八分重采样")
    {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "重采样失败：{}", e);
            return;
        }
    };
    assert_eq!(resampled.steps_per_bar, 8);

    let blended = match straight.blend_with(&swing62, 0.5, "sw56", "半混合") {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "模板混合失败：{}", e);
            return;
        }
    };
    assert_eq!(blended.source_kind, GrooveDnaSourceKind::HybridMerged);
    assert!((blended.metrics.swing_percent - 56.0).abs() < 0.1);

    let inverted = match swing62.invert_timing("sw_inv", "反向推拉") {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "反转失败：{}", e);
            return;
        }
    };
    assert!((inverted.metrics.swing_percent - 38.0).abs() < 0.1);

    let sim_self = swing62.compute_similarity(&swing62);
    assert!(sim_self.is_ok());
    if let Ok(rep) = sim_self {
        assert!((rep.combined_similarity - 1.0).abs() < 1.0e-9);
        assert!((rep.slot_overlap_ratio - 1.0).abs() < 1.0e-9);
    }
    let sim_diff = swing62.compute_similarity(&inverted);
    assert!(sim_diff.is_ok());
    if let Ok(rep) = sim_diff {
        assert!(rep.timing_similarity < 0.6);
    }
}

#[test]
fn three_axis_independent_blend_weights_and_skip_rules() {
    let tpl = match GrooveDnaTemplate::swing_preset(
        "sw66",
        "强摇摆",
        TimeSignature::four_four(),
        SubdivisionGrid::Sixteenth,
        66.0,
        0.7,
        0.65,
    ) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "预设构建失败：{}", e);
            return;
        }
    };
    let mut clip = make_straight_sixteenth_clip("c1", 480, 1, 60);
    clip.notes[1].locked = true;
    clip.notes[2].muted = true;
    clip.notes[4].pitch = 20;

    let mut w_time = GrooveBlendWeights::timing_only(1.0);
    w_time.pitch_range_min = 36;
    w_time.pitch_range_max = 96;
    let p_time = match GrooveApplier::apply_preview(&clip, &tpl, &w_time, 480) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "仅时序应用失败：{}", e);
            return;
        }
    };
    assert_eq!(p_time.skipped_count, 3);
    assert_eq!(
        p_time.deltas[1].skipped_reason,
        Some(NoteSkipReason::Locked)
    );
    assert_eq!(p_time.deltas[2].skipped_reason, Some(NoteSkipReason::Muted));
    assert_eq!(
        p_time.deltas[4].skipped_reason,
        Some(NoteSkipReason::OutOfPitchRange)
    );
    assert!(p_time.deltas[3].timing_delta_ticks > 0);
    assert_eq!(p_time.deltas[3].velocity_delta, 0);
    assert_eq!(p_time.deltas[3].duration_delta_ticks, 0);

    let mut w_vel = GrooveBlendWeights::velocity_only(1.0);
    w_vel.velocity_mode = VelocityBlendMode::LerpToAccent;
    let p_vel = match GrooveApplier::apply_preview(&clip, &tpl, &w_vel, 480) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "仅力度应用失败：{}", e);
            return;
        }
    };
    assert_eq!(p_vel.deltas[3].timing_delta_ticks, 0);
    assert!(p_vel.deltas[3].velocity_delta != 0);
    assert_eq!(p_vel.deltas[3].duration_delta_ticks, 0);

    let mut w_dur = GrooveBlendWeights::duration_only(1.0);
    w_dur.duration_mode = DurationBlendMode::ScaleExisting;
    let p_dur = match GrooveApplier::apply_preview(&clip, &tpl, &w_dur, 480) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "仅时值应用失败：{}", e);
            return;
        }
    };
    assert_eq!(p_dur.deltas[3].timing_delta_ticks, 0);
    assert_eq!(p_dur.deltas[3].velocity_delta, 0);
    assert!(p_dur.deltas[3].duration_delta_ticks < 0);

    let mut w_early = GrooveBlendWeights::timing_only(1.0);
    w_early.timing_direction = TimingDirectionMode::EarlyOnly;
    let p_early = match GrooveApplier::apply_preview(&clip, &tpl, &w_early, 480) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "仅提前模式失败：{}", e);
            return;
        }
    };
    assert_eq!(p_early.deltas[3].timing_delta_ticks, 0);

    let mut w_bad = GrooveBlendWeights::balanced();
    w_bad.timing_weight = 1.5;
    assert!(w_bad.validate().is_err());
    if let Err(e) = w_bad.validate() {
        assert!(e.to_string().contains("三轴混合权重无效"));
    }
}

#[test]
fn non_destructive_engine_commit_undo_redo_revert_and_guards() {
    let mut engine = match GrooveDnaEngine::new(8) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "引擎初始化失败：{}", err);
            return;
        }
    };
    let clip = make_straight_sixteenth_clip("drum_loop", 480, 1, 36);
    let base_fp = match engine.load_clip(clip) {
        Ok(fp) => fp,
        Err(e) => {
            assert!(false, "加载片段失败：{}", e);
            return;
        }
    };

    let tpl = match GrooveDnaTemplate::swing_preset(
        "mpc60",
        "MPC 60%",
        TimeSignature::four_four(),
        SubdivisionGrid::Sixteenth,
        60.0,
        0.4,
        0.85,
    ) {
        Ok(t) => t,
        Err(e) => {
            assert!(false, "模板构建失败：{}", e);
            return;
        }
    };
    assert!(engine.register_template(tpl).is_ok());

    let mut noop = GrooveBlendWeights::balanced();
    noop.timing_weight = 0.0;
    noop.velocity_weight = 0.0;
    noop.duration_weight = 0.0;
    noop.quantize_strength = 0.0;
    let noop_err = engine.commit_apply("drum_loop", "mpc60", &noop, 480, 0, true, "空提交");
    assert!(noop_err.is_err());

    let mut weights = GrooveBlendWeights::balanced();
    weights.micro_humanize_ratio = 0.05;
    weights.velocity_mode = VelocityBlendMode::MultiplyAccent;
    weights.duration_mode = DurationBlendMode::PreserveOrClampLegato;

    let preview = match engine.preview_apply("drum_loop", "mpc60", &weights, 480, true) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "预览失败：{}", e);
            return;
        }
    };
    assert_ne!(preview.preview_fingerprint, base_fp);
    if let Ok(work) = engine.get_working_snapshot("drum_loop") {
        assert_eq!(work.fingerprint_fnv64, base_fp);
    }

    let wrong_rev = engine.commit_apply("drum_loop", "mpc60", &weights, 480, 99, true, "错版本");
    assert!(wrong_rev.is_err());

    let rec = match engine.commit_apply("drum_loop", "mpc60", &weights, 480, 0, true, "应用 MPC60")
    {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "提交失败：{}", e);
            return;
        }
    };
    assert_eq!(rec.base_revision, 0);
    assert_eq!(rec.new_revision, 1);
    assert_eq!(rec.before_fingerprint, base_fp);
    assert_eq!(rec.after_fingerprint, preview.preview_fingerprint);
    assert_eq!(engine.commit_history().len(), 1);

    let diag = engine.diagnostics();
    assert_eq!(diag.template_count, 1);
    assert_eq!(diag.loaded_clip_count, 1);
    assert_eq!(diag.modified_clip_ids, vec!["drum_loop".to_string()]);
    assert!(engine.verify_engine_invariants().is_ok());

    assert_eq!(engine.undo_last_commit("drum_loop"), Ok(0));
    if let Ok(work) = engine.get_working_snapshot("drum_loop") {
        assert_eq!(work.fingerprint_fnv64, base_fp);
    }

    assert_eq!(engine.redo_last_commit("drum_loop"), Ok(1));
    if let Ok(work) = engine.get_working_snapshot("drum_loop") {
        assert_eq!(work.fingerprint_fnv64, preview.preview_fingerprint);
    }

    let rev_back = engine.revert_clip_to_baseline("drum_loop");
    assert_eq!(rev_back, Ok(2));
    if let Ok(work) = engine.get_working_snapshot("drum_loop") {
        assert_eq!(work.fingerprint_fnv64, base_fp);
    }
    assert!(engine.verify_engine_invariants().is_ok());
}

#[test]
fn engine_extract_register_overlap_trim_and_error_coverage() {
    let mut engine = match GrooveDnaEngine::new(4) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "引擎初始化失败：{}", err);
            return;
        }
    };
    let hits = [(0.0, 0.9), (1.18, 0.6), (2.0, 0.8), (3.2, 0.55)];
    let audio = synth_percussive_loop(48_000.0, 120.0, 1, &hits);
    let cfg = match AudioTransientConfig::default_drum_groove(120.0) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "配置失败：{}", e);
            return;
        }
    };
    assert!(
        engine
            .extract_and_register_from_audio("aud1", "音频模板", &audio, &cfg)
            .is_ok()
    );

    let clip = MidiClipDescriptor {
        clip_id: "overlap_clip".to_string(),
        name: "重叠音符片段".to_string(),
        start_tick: 0,
        length_ticks: 1920,
        notes: vec![
            MidiNoteEvent {
                note_id: 1,
                pitch: 60,
                channel: 0,
                start_tick: 0,
                duration_ticks: 240,
                velocity: 100,
                release_velocity: 64,
                locked: false,
                muted: false,
            },
            MidiNoteEvent {
                note_id: 2,
                pitch: 60,
                channel: 0,
                start_tick: 120,
                duration_ticks: 180,
                velocity: 85,
                release_velocity: 64,
                locked: false,
                muted: false,
            },
        ],
    };
    assert!(engine.load_clip(clip).is_ok());
    let policy = match MidiExtractionPolicy::default_sixteenth(480, 120.0) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "策略失败：{}", e);
            return;
        }
    };
    assert!(
        engine
            .extract_and_register_from_midi("mid1", "MIDI 模板", "overlap_clip", &policy)
            .is_ok()
    );
    assert_eq!(engine.list_template_ids().len(), 2);

    let mut w = GrooveBlendWeights::balanced();
    w.timing_weight = 0.0;
    w.velocity_weight = 0.0;
    w.duration_weight = 0.0;
    w.quantize_strength = 0.0;
    w.prevent_same_pitch_overlap = true;
    let prev = match engine.preview_apply("overlap_clip", "mid1", &w, 480, true) {
        Ok(p) => p,
        Err(e) => {
            assert!(false, "重叠裁剪预览失败：{}", e);
            return;
        }
    };
    assert_eq!(prev.overlap_trimmed_count, 1);
    assert_eq!(prev.notes[0].duration_ticks, 120);

    assert!(engine.remove_template("aud1").is_ok());
    assert!(engine.get_template("aud1").is_err());
    assert!(engine.get_working_snapshot("missing").is_err());
    assert!(engine.undo_last_commit("overlap_clip").is_err());
    assert!(engine.redo_last_commit("overlap_clip").is_err());
}
