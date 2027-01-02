use super::{
    BeatDivision, BeatSubdivisionModifier, DeterministicRandomSpec, FadeDurationUnit, FadeInCurve,
    FadeInSpec, HostTempoContext, LfoAutomationSpec, LfoEngine, LfoRateMode, LfoValidationError,
    OutputMappingSpec, OutputPolarity, PhaseSyncPolicy, RandomSmoothMode, WaveformMorphConfig,
};

fn default_host() -> HostTempoContext {
    HostTempoContext {
        bpm: 120.0,
        time_signature_numerator: 4,
        time_signature_denominator: 4,
        transport_beat_position: 0.0,
        transport_running: true,
    }
}

fn default_spec() -> LfoAutomationSpec {
    LfoAutomationSpec {
        rate_mode: LfoRateMode::TempoSync {
            division: BeatDivision::Quarter,
            modifier: BeatSubdivisionModifier::Straight,
        },
        phase_sync: PhaseSyncPolicy::HostBeatLocked,
        phase_offset_cycles: 0.0,
        morph: WaveformMorphConfig {
            morph_position: 0.0,
            symmetry_bias: 0.5,
            shape_tension: 0.0,
            invert_phase: false,
        },
        random: DeterministicRandomSpec {
            mode: RandomSmoothMode::Disabled,
            seed: 42,
            random_mix: 0.0,
            spline_tension: 0.5,
            steps_per_cycle: 1,
        },
        output: OutputMappingSpec {
            polarity: OutputPolarity::Bipolar,
            depth: 1.0,
            center_offset: 0.0,
            min_bound: -1.0,
            max_bound: 1.0,
        },
        fade_in: FadeInSpec {
            delay: FadeDurationUnit::Seconds(0.0),
            duration: FadeDurationUnit::Seconds(0.0),
            curve: FadeInCurve::Linear,
        },
    }
}

fn assert_approx(actual: f64, ref_val: f64, eps: f64) {
    assert!(
        (actual - ref_val).abs() <= eps,
        "实际值 {actual} 与目标值 {ref_val} 偏差超过阈值 {eps}"
    );
}

#[test]
fn tempo_sync_divisions_dotted_and_triplet_rates() {
    let bpm = 120.0;
    let divisions = [
        (BeatDivision::Bars8, 32.0),
        (BeatDivision::Bars4, 16.0),
        (BeatDivision::Bars2, 8.0),
        (BeatDivision::Whole, 4.0),
        (BeatDivision::Half, 2.0),
        (BeatDivision::Quarter, 1.0),
        (BeatDivision::Eighth, 0.5),
        (BeatDivision::Sixteenth, 0.25),
        (BeatDivision::ThirtySecond, 0.125),
        (BeatDivision::SixtyFourth, 0.0625),
        (
            BeatDivision::CustomRatio {
                numerator: 3,
                denominator: 8,
            },
            1.5,
        ),
    ];

    for (div, want_beats) in divisions {
        let mode = LfoRateMode::TempoSync {
            division: div,
            modifier: BeatSubdivisionModifier::Straight,
        };
        let beats = match mode.cycle_beats(bpm) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "节拍计算不应失败: {err}");
                0.0
            }
        };
        assert_approx(beats, want_beats, 1e-9);
        assert!(!div.label_zh().is_empty());
    }

    let dotted = LfoRateMode::TempoSync {
        division: BeatDivision::Quarter,
        modifier: BeatSubdivisionModifier::Dotted,
    };
    assert_approx(dotted.cycle_beats(bpm).ok().val_or_zero(), 1.5, 1e-9);
    assert_approx(dotted.effective_hz(bpm).ok().val_or_zero(), 2.0 / 1.5, 1e-9);

    let double_dotted = LfoRateMode::TempoSync {
        division: BeatDivision::Quarter,
        modifier: BeatSubdivisionModifier::DoubleDotted,
    };
    assert_approx(
        double_dotted.cycle_beats(bpm).ok().val_or_zero(),
        1.75,
        1e-9,
    );

    let triplet = LfoRateMode::TempoSync {
        division: BeatDivision::Quarter,
        modifier: BeatSubdivisionModifier::Triplet,
    };
    assert_approx(triplet.cycle_beats(bpm).ok().val_or_zero(), 2.0 / 3.0, 1e-9);
    assert_approx(triplet.effective_hz(bpm).ok().val_or_zero(), 3.0, 1e-9);

    let quintuplet = LfoRateMode::TempoSync {
        division: BeatDivision::Quarter,
        modifier: BeatSubdivisionModifier::Quintuplet,
    };
    assert_approx(quintuplet.cycle_beats(bpm).ok().val_or_zero(), 0.8, 1e-9);
}

trait OptionZeroFallback {
    fn val_or_zero(self) -> f64;
}

impl OptionZeroFallback for Option<f64> {
    fn val_or_zero(self) -> f64 {
        match self {
            Some(v) => v,
            None => 0.0,
        }
    }
}

#[test]
fn host_beat_lock_and_free_mode_switch_continuity() {
    let mut spec = default_spec();
    spec.phase_sync = PhaseSyncPolicy::FreeRunning;
    spec.rate_mode = LfoRateMode::FreeHz { frequency_hz: 2.0 };
    let mut engine = match LfoEngine::new(spec) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "初始化引擎失败: {err}");
            return;
        }
    };

    let host = default_host();
    let sample_before = match engine.advance_seconds(0.125, host) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "推进相位失败: {err}");
            return;
        }
    };
    assert_approx(sample_before.phase_unit, 0.25, 1e-9);

    let report = match engine.switch_rate_mode(
        LfoRateMode::TempoSync {
            division: BeatDivision::Eighth,
            modifier: BeatSubdivisionModifier::Straight,
        },
        host,
    ) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "切换速率模式失败: {err}");
            return;
        }
    };
    assert_approx(report.phase_jump_abs, 0.0, 1e-9);
    assert!(report.summary_zh.contains("已将速率模式"));

    let mut locked_spec = default_spec();
    locked_spec.phase_sync = PhaseSyncPolicy::HostBeatLocked;
    locked_spec.phase_offset_cycles = 0.25;
    let locked_engine = match LfoEngine::new(locked_spec) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "锁相引擎初始化失败: {err}");
            return;
        }
    };

    let mut host_jump = default_host();
    host_jump.transport_beat_position = 5.5;
    let locked_sample = match locked_engine.evaluate_at_host(host_jump) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "锁相求值失败: {err}");
            return;
        }
    };
    assert_approx(locked_sample.phase_unit, 0.75, 1e-9);
    assert_approx(locked_sample.periodic_bipolar, -1.0, 1e-6);
}

#[test]
fn continuous_waveform_morph_and_symmetry_bias() {
    let sine_cfg = WaveformMorphConfig {
        morph_position: 0.0,
        symmetry_bias: 0.5,
        shape_tension: 0.0,
        invert_phase: false,
    };
    assert_approx(sine_cfg.evaluate_bipolar(0.0), 0.0, 1e-9);
    assert_approx(sine_cfg.evaluate_bipolar(0.25), 1.0, 1e-9);
    assert_approx(sine_cfg.evaluate_bipolar(0.75), -1.0, 1e-9);

    let tri_cfg = WaveformMorphConfig {
        morph_position: 1.0,
        symmetry_bias: 0.5,
        shape_tension: 0.0,
        invert_phase: false,
    };
    assert_approx(tri_cfg.evaluate_bipolar(0.125), 0.5, 1e-9);
    assert_approx(tri_cfg.evaluate_bipolar(0.25), 1.0, 1e-9);
    assert_approx(tri_cfg.evaluate_bipolar(0.5), 0.0, 1e-9);
    assert_approx(tri_cfg.evaluate_bipolar(0.75), -1.0, 1e-9);

    let saw_cfg = WaveformMorphConfig {
        morph_position: 2.0,
        symmetry_bias: 0.5,
        shape_tension: 0.0,
        invert_phase: false,
    };
    assert_approx(saw_cfg.evaluate_bipolar(0.0), -1.0, 1e-9);
    assert_approx(saw_cfg.evaluate_bipolar(0.5), 0.0, 1e-9);
    assert_approx(saw_cfg.evaluate_bipolar(0.9999), 0.9998, 1e-3);

    let sq_cfg = WaveformMorphConfig {
        morph_position: 3.0,
        symmetry_bias: 0.25,
        shape_tension: 0.0,
        invert_phase: false,
    };
    assert_approx(sq_cfg.evaluate_bipolar(0.20), 1.0, 1e-9);
    assert_approx(sq_cfg.evaluate_bipolar(0.30), -1.0, 1e-9);

    let mid_morph = match WaveformMorphConfig::from_normalized_morph(0.5, 0.5, 0.5, true) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "归一化变形配置失败: {err}");
            return;
        }
    };
    assert_approx(mid_morph.morph_position, 1.5, 1e-9);
    let val = mid_morph.evaluate_bipolar(0.25);
    assert!((-1.0..=1.0).contains(&val));
}

#[test]
fn deterministic_sample_and_hold_and_cubic_glide() {
    let sh = DeterministicRandomSpec {
        mode: RandomSmoothMode::SampleAndHold,
        seed: 20270101,
        random_mix: 1.0,
        spline_tension: 0.5,
        steps_per_cycle: 4,
    };
    let a1 = sh.evaluate_bipolar(0.05);
    let a2 = sh.evaluate_bipolar(0.24);
    let b1 = sh.evaluate_bipolar(0.26);
    assert_approx(a1, a2, 1e-12);
    assert!((a1 - b1).abs() > 1e-6);
    assert_approx(sh.evaluate_bipolar(10.1), sh.evaluate_bipolar(10.1), 1e-12);

    let sg = DeterministicRandomSpec {
        mode: RandomSmoothMode::SampleAndGlideCubic,
        seed: 20270101,
        random_mix: 1.0,
        spline_tension: 0.5,
        steps_per_cycle: 2,
    };
    let mut prev = sg.evaluate_bipolar(0.0);
    let mut max_step_jump = 0.0_f64;
    for i in 1..=200 {
        let cyc = f64::from(i) * 0.01;
        let cur = sg.evaluate_bipolar(cyc);
        assert!((-1.0..=1.0).contains(&cur));
        let jump = (cur - prev).abs();
        if jump > max_step_jump {
            max_step_jump = jump;
        }
        prev = cur;
    }
    assert!(
        max_step_jump < 0.15,
        "三次样条平滑随机出现异常跳变: {max_step_jump}"
    );
}

#[test]
fn polarity_mapping_fade_in_retrigger_and_block_render() {
    let mut spec = default_spec();
    spec.phase_sync = PhaseSyncPolicy::RetriggerOnNote;
    spec.rate_mode = LfoRateMode::FreeHz { frequency_hz: 1.0 };
    spec.output = OutputMappingSpec {
        polarity: OutputPolarity::UnipolarPositive,
        depth: 0.8,
        center_offset: 0.1,
        min_bound: 0.0,
        max_bound: 1.0,
    };
    spec.fade_in = FadeInSpec {
        delay: FadeDurationUnit::Beats(0.5),
        duration: FadeDurationUnit::Beats(1.5),
        curve: FadeInCurve::SCurve,
    };

    let mut engine = match LfoEngine::new(spec) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "创建引擎失败: {err}");
            return;
        }
    };

    let host = default_host();
    let s0 = match engine.evaluate_at_host(host) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "初始采样失败: {err}");
            return;
        }
    };
    assert_approx(s0.fade_gain, 0.0, 1e-9);
    assert_approx(s0.output_value, 0.1, 1e-9);

    let block = match engine.render_block_seconds(11, 10.0, host) {
        Ok(b) => b,
        Err(err) => {
            assert!(false, "渲染块失败: {err}");
            return;
        }
    };
    assert_eq!(block.len(), 11);
    assert_approx(block[10].fade_gain, 1.0, 1e-6);

    engine.retrigger();
    assert_eq!(engine.retrigger_count(), 1);
    let after_retrig = match engine.evaluate_at_host(host) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "重触发求值失败: {err}");
            return;
        }
    };
    assert_approx(after_retrig.fade_gain, 0.0, 1e-9);

    let neg_out = OutputMappingSpec {
        polarity: OutputPolarity::UnipolarNegative,
        depth: 0.5,
        center_offset: 0.0,
        min_bound: -1.0,
        max_bound: 0.0,
    };
    assert_approx(neg_out.map_sample(1.0, 1.0), -0.5, 1e-9);

    let exp_curve = FadeInCurve::Exponential { power: 2.0 };
    assert_approx(exp_curve.evaluate(0.5), 0.25, 1e-9);
    assert!(exp_curve.label_zh().contains("指数淡入"));
}

#[test]
fn diagnostic_report_and_chinese_validation_errors() {
    let mut spec = default_spec();
    spec.morph.morph_position = 1.25;
    spec.morph.symmetry_bias = 0.7;
    spec.random.mode = RandomSmoothMode::SampleAndGlideCubic;
    spec.random.random_mix = 0.4;
    spec.fade_in.duration = FadeDurationUnit::Seconds(0.5);

    let engine = match LfoEngine::new(spec.clone()) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "构建诊断引擎失败: {err}");
            return;
        }
    };
    let host = default_host();
    let diag = match engine.diagnostic_report(host) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "生成诊断报告失败: {err}");
            return;
        }
    };
    assert!(diag.summary_zh.contains("自动化LFO规格诊断"));
    assert!(diag.parameters.contains_key("等效频率Hz"));
    assert!(diag.capabilities.contains("连续波形变形"));
    assert!(diag.capabilities.contains("三次样条平滑随机(S&G)"));
    assert_eq!(engine.spec().morph.symmetry_bias, 0.7);

    let errors = [
        LfoValidationError::InvalidFrequencyHz { value: 0.0 },
        LfoValidationError::InvalidBpm { bpm: -10.0 },
        LfoValidationError::InvalidBeatRatio {
            numerator: 0,
            denominator: 4,
        },
        LfoValidationError::InvalidTimeSignature {
            numerator: 4,
            denominator: 3,
        },
        LfoValidationError::InvalidTransportBeat { beat: -1.0 },
        LfoValidationError::InvalidPhaseOffset { value: f64::NAN },
        LfoValidationError::InvalidMorphPosition { value: 3.5 },
        LfoValidationError::InvalidSymmetryBias { value: 0.99 },
        LfoValidationError::InvalidShapeTension { value: 2.0 },
        LfoValidationError::InvalidRandomMix { value: -0.2 },
        LfoValidationError::InvalidSplineTension { value: 1.5 },
        LfoValidationError::InvalidStepsPerCycle { steps: 0 },
        LfoValidationError::InvalidOutputDepth { value: 1.5 },
        LfoValidationError::InvalidCenterOffset { value: -1.5 },
        LfoValidationError::InvalidOutputBounds {
            min_bound: 1.0,
            max_bound: 0.5,
        },
        LfoValidationError::InvalidFadeDuration { value: -0.1 },
        LfoValidationError::InvalidFadeCurvePower { power: 0.0 },
        LfoValidationError::InvalidTimeDelta { delta: -0.5 },
        LfoValidationError::InvalidSampleRate {
            sample_rate_hz: 0.0,
        },
    ];
    for err in errors {
        let msg = err.to_string();
        assert!(msg.contains("非法"), "错误信息应为简体中文: {msg}");
    }
}
