use super::{
    FadeCurve, FadeInEnvelope, LfoModulator, LfoRateMode, ModSpecError, ModulatorBank, Polarity,
    StepSequenceConfig, SyncModifier, SyncSubdivision, TransportPosition, Waveform,
};

fn base_transport(song_beat: f64, sample_index: u64) -> TransportPosition {
    TransportPosition {
        sample_index,
        song_beat,
        bpm: 120.0,
        beats_per_bar: 4.0,
        sample_rate_hz: 48_000.0,
    }
}

fn assert_approx(actual: f64, expected: f64, tol: f64, msg: &str) {
    assert!(
        (actual - expected).abs() <= tol,
        "{msg}：实际值={actual}，期望值={expected}，容差={tol}"
    );
}

#[test]
fn test_beat_sync_jump_phase_consistency() {
    let fade = match FadeInEnvelope::new(0.0, FadeCurve::Linear) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("零秒淡入包络创建失败：{err}")),
    };

    let mut lfo = match LfoModulator::new(
        LfoRateMode::BeatSync {
            subdivision: SyncSubdivision::Quarter,
            modifier: SyncModifier::Straight,
        },
        Waveform::Sine,
        Polarity::Bipolar,
        0.25,
        1.0,
        0.0,
        fade,
    ) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("创建 LFO 失败：{err}")),
    };

    let target_beats = [0.0, 1.25, 16.5, 127.75, 0.5];
    for beat in target_beats {
        let pos = base_transport(beat, 0);
        let direct = match lfo.compute_phase_at(&pos) {
            Ok(v) => v,
            Err(err) => fail_test(&format!("计算相位失败：{err}")),
        };
        let locked = match lfo.lock_to_position(&pos) {
            Ok(v) => v,
            Err(err) => fail_test(&format!("锁定相位失败：{err}")),
        };
        assert_eq!(locked, direct, "跳转锁定相位与直接计算结果不一致");
        assert_eq!(lfo.phase_state(), locked, "内部相位状态未与锁定结果同步");

        let from_lock = match lfo.evaluate_current(1.0) {
            Ok(v) => v,
            Err(err) => fail_test(&format!("锁定值求值失败：{err}")),
        };
        let from_pos = match lfo.evaluate_at_position(&pos, 1.0) {
            Ok(v) => v,
            Err(err) => fail_test(&format!("定位值求值失败：{err}")),
        };
        assert_approx(from_lock, from_pos, 1e-12, "节拍同步跳转输出出现漂移");
    }

    let jumped = base_transport(3.25, 0);
    let state = match lfo.lock_to_position(&jumped) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("锁定 3.25 拍失败：{err}")),
    };
    assert_approx(
        state.phase,
        0.5,
        1e-12,
        "含 0.25 相位偏移时 3.25 拍相位应为 0.5",
    );
    assert_eq!(
        state.cycle_index, 3,
        "含 0.25 相位偏移时 3.25 拍周期索引应为 3"
    );
}

#[test]
fn test_dotted_and_triplet_sync_periods() {
    let pos = base_transport(0.0, 0);
    let cases = [
        (SyncSubdivision::Bar8, SyncModifier::Straight, 32.0),
        (SyncSubdivision::Bar4, SyncModifier::Straight, 16.0),
        (SyncSubdivision::Bar2, SyncModifier::Straight, 8.0),
        (SyncSubdivision::Bar1, SyncModifier::Straight, 4.0),
        (SyncSubdivision::Half, SyncModifier::Straight, 2.0),
        (SyncSubdivision::Quarter, SyncModifier::Dotted, 1.5),
        (SyncSubdivision::Quarter, SyncModifier::Triplet, 2.0 / 3.0),
        (SyncSubdivision::Eighth, SyncModifier::Dotted, 0.75),
        (
            SyncSubdivision::Sixteenth,
            SyncModifier::Triplet,
            0.25 * (2.0 / 3.0),
        ),
        (SyncSubdivision::ThirtySecond, SyncModifier::Straight, 0.125),
        (SyncSubdivision::SixtyFourth, SyncModifier::Straight, 0.0625),
    ];

    for (sub, modifier, expected_beats) in cases {
        let rate = LfoRateMode::BeatSync {
            subdivision: sub,
            modifier,
        };
        let period = match rate.period_beats(&pos) {
            Ok(v) => v,
            Err(err) => fail_test(&format!("周期计算失败：{err}")),
        };
        assert_approx(period, expected_beats, 1e-12, "同步节拍周期计算错误");
    }

    let free_rate = LfoRateMode::FreeHz { hz: 2.0 };
    let free_period = match free_rate.period_beats(&pos) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("自由频率拍周期计算失败：{err}")),
    };
    assert_approx(free_period, 1.0, 1e-12, "120 BPM 下 2 Hz 周期应等于 1 拍");
}

#[test]
fn test_free_hz_phase_and_waveform_shapes() {
    let fade = match FadeInEnvelope::new(0.0, FadeCurve::Linear) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("淡入包络创建失败：{err}")),
    };
    let pos_quarter = base_transport(0.0, 12_000);
    let pos_half = base_transport(0.0, 24_000);
    let pos_three_quarter = base_transport(0.0, 36_000);

    let wave_expectations = [
        (Waveform::Sine, 1.0, 0.0, -1.0),
        (Waveform::Triangle, 1.0, 0.0, -1.0),
        (Waveform::SawUp, -0.5, 0.0, 0.5),
        (Waveform::SawDown, 0.5, 0.0, -0.5),
        (Waveform::Square { pulse_width: 0.5 }, 1.0, -1.0, -1.0),
    ];

    for (wave, e_q, e_h, e_tq) in wave_expectations {
        let lfo = match LfoModulator::new(
            LfoRateMode::FreeHz { hz: 1.0 },
            wave,
            Polarity::Bipolar,
            0.0,
            1.0,
            0.0,
            fade,
        ) {
            Ok(v) => v,
            Err(err) => fail_test(&format!("自由频率 LFO 创建失败：{err}")),
        };
        let vq = match lfo.evaluate_at_position(&pos_quarter, 1.0) {
            Ok(v) => v,
            Err(err) => fail_test(&format!("四分之一周期求值失败：{err}")),
        };
        let vh = match lfo.evaluate_at_position(&pos_half, 1.0) {
            Ok(v) => v,
            Err(err) => fail_test(&format!("二分之一周期求值失败：{err}")),
        };
        let vtq = match lfo.evaluate_at_position(&pos_three_quarter, 1.0) {
            Ok(v) => v,
            Err(err) => fail_test(&format!("四分之三周期求值失败：{err}")),
        };
        assert_approx(vq, e_q, 1e-12, "四分之一周期波形值错误");
        assert_approx(vh, e_h, 1e-12, "二分之一周期波形值错误");
        assert_approx(vtq, e_tq, 1e-12, "四分之三周期波形值错误");
    }
}

#[test]
fn test_deterministic_sample_and_hold_reproducibility() {
    let wave_a = Waveform::DeterministicSampleAndHold { seed: 42 };
    let wave_b = Waveform::DeterministicSampleAndHold { seed: 99 };

    let sample_a1 = wave_a.evaluate(0.1, 7);
    let sample_a2 = wave_a.evaluate(0.9, 7);
    let sample_a_next = wave_a.evaluate(0.1, 8);
    let sample_b = wave_b.evaluate(0.1, 7);

    assert_approx(
        sample_a1,
        sample_a2,
        0.0,
        "同一周期内 S&H 输出必须完全保持不变",
    );
    assert!(
        (sample_a1 - sample_a_next).abs() > 1e-6,
        "不同周期的 S&H 输出应产生变化"
    );
    assert!(
        (sample_a1 - sample_b).abs() > 1e-6,
        "不同种子的 S&H 输出应可区分"
    );
    for cycle in -16..=16 {
        let v = wave_a.evaluate(0.35, cycle);
        assert!(
            (-1.0..=1.0).contains(&v),
            "S&H 输出越界：{v}（周期={cycle}）"
        );
    }
}

#[test]
fn test_step_sequencer_bounds_and_glide_interpolation() {
    let stepped = match StepSequenceConfig::new(vec![-1.0, 0.0, 1.0, -0.5], 0.0) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("创建无滑音步进器失败：{err}")),
    };
    assert_eq!(stepped.steps().len(), 4, "步进长度应为 4");
    assert_approx(stepped.glide(), 0.0, 1e-12, "滑音系数应为 0.0");
    assert_eq!(
        stepped.active_step_indices().len(),
        3,
        "非零活跃步进数量应为 3"
    );
    assert_approx(stepped.evaluate(0.10), -1.0, 1e-12, "第 0 步值错误");
    assert_approx(stepped.evaluate(0.30), 0.0, 1e-12, "第 1 步值错误");
    assert_approx(stepped.evaluate(0.60), 1.0, 1e-12, "第 2 步值错误");
    assert_approx(stepped.evaluate(0.90), -0.5, 1e-12, "第 3 步值错误");

    let glided = match StepSequenceConfig::new(vec![-1.0, 1.0], 0.5) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("创建平滑滑音步进器失败：{err}")),
    };
    let mid_transition = glided.evaluate(0.625);
    assert_approx(mid_transition, 0.0, 1e-12, "平滑滑音中点应插值至 0.0");
    let settled = glided.evaluate(0.85);
    assert_approx(settled, 1.0, 1e-12, "滑音完成后应稳定在目标步进值 1.0");

    assert_eq!(
        StepSequenceConfig::new(vec![], 0.0),
        Err(ModSpecError::InvalidStepCount(0)),
        "空步进列表应被拦截"
    );
    assert_eq!(
        StepSequenceConfig::new(vec![0.0; 33], 0.0),
        Err(ModSpecError::InvalidStepCount(33)),
        "超过 32 步应被拦截"
    );
    assert_eq!(
        StepSequenceConfig::new(vec![0.0, 1.5], 0.0),
        Err(ModSpecError::InvalidStepValue {
            index: 1,
            value: 1.5
        }),
        "越界步进值应被拦截"
    );
    assert_eq!(
        StepSequenceConfig::new(vec![0.0, 0.5], 1.2),
        Err(ModSpecError::InvalidGlide(1.2)),
        "越界滑音系数应被拦截"
    );
}

#[test]
fn test_polarity_scaling_and_depth_bias() {
    let fade = match FadeInEnvelope::new(0.0, FadeCurve::Linear) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("淡入包络创建失败：{err}")),
    };
    let pos_peak = base_transport(0.25, 0);
    let pos_trough = base_transport(0.75, 0);

    let bipolar = match LfoModulator::new(
        LfoRateMode::BeatSync {
            subdivision: SyncSubdivision::Quarter,
            modifier: SyncModifier::Straight,
        },
        Waveform::Sine,
        Polarity::Bipolar,
        0.0,
        0.5,
        0.1,
        fade,
    ) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("双极 LFO 创建失败：{err}")),
    };
    let unipolar = match LfoModulator::new(
        LfoRateMode::BeatSync {
            subdivision: SyncSubdivision::Quarter,
            modifier: SyncModifier::Straight,
        },
        Waveform::Sine,
        Polarity::Unipolar,
        0.0,
        0.5,
        0.1,
        fade,
    ) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("单极 LFO 创建失败：{err}")),
    };

    let bp_hi = match bipolar.evaluate_at_position(&pos_peak, 0.0) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("双极峰值求值失败：{err}")),
    };
    let bp_lo = match bipolar.evaluate_at_position(&pos_trough, 0.0) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("双极谷值求值失败：{err}")),
    };
    assert_approx(bp_hi, 0.6, 1e-12, "双极峰值缩放计算错误");
    assert_approx(bp_lo, -0.4, 1e-12, "双极谷值缩放计算错误");

    let up_hi = match unipolar.evaluate_at_position(&pos_peak, 0.0) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("单极峰值求值失败：{err}")),
    };
    let up_lo = match unipolar.evaluate_at_position(&pos_trough, 0.0) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("单极谷值求值失败：{err}")),
    };
    assert_approx(up_hi, 0.6, 1e-12, "单极峰值缩放计算错误");
    assert_approx(up_lo, 0.1, 1e-12, "单极谷值缩放计算错误");
}

#[test]
fn test_fade_in_envelope_curves() {
    let lin = match FadeInEnvelope::new(2.0, FadeCurve::Linear) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("线性淡入包络创建失败：{err}")),
    };
    let smooth = match FadeInEnvelope::new(2.0, FadeCurve::SmoothStep) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("平滑淡入包络创建失败：{err}")),
    };
    let exp = match FadeInEnvelope::new(2.0, FadeCurve::Exponential) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("指数淡入包络创建失败：{err}")),
    };

    let lin_mid = match lin.gain(1.0) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("线性中点求值失败：{err}")),
    };
    let smooth_quarter = match smooth.gain(0.5) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("平滑四分之一点求值失败：{err}")),
    };
    let exp_mid = match exp.gain(1.0) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("指数中点求值失败：{err}")),
    };
    let clamped = match lin.gain(5.0) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("超时钳位求值失败：{err}")),
    };

    assert_approx(lin_mid, 0.5, 1e-12, "线性淡入中点增益应为 0.5");
    assert_approx(smooth_quarter, 0.15625, 1e-12, "平滑淡入 25% 处增益错误");
    assert_approx(exp_mid, 0.125, 1e-12, "指数淡入中点增益应为 0.125");
    assert_approx(clamped, 1.0, 1e-12, "超过淡入时长后增益应钳位至 1.0");
    assert_eq!(
        lin.gain(-0.1),
        Err(ModSpecError::InvalidElapsedTime(-0.1)),
        "负已流逝时间应被拦截"
    );
}

#[test]
fn test_invalid_rates_and_parameters_rejected() {
    let ok_fade = match FadeInEnvelope::new(0.0, FadeCurve::Linear) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("默认淡入包络创建失败：{err}")),
    };

    assert_eq!(
        LfoModulator::new(
            LfoRateMode::FreeHz { hz: 0.0 },
            Waveform::Sine,
            Polarity::Bipolar,
            0.0,
            1.0,
            0.0,
            ok_fade,
        ),
        Err(ModSpecError::InvalidFrequencyHz(0.0)),
        "0 Hz 自由频率应被拦截"
    );
    assert_eq!(
        LfoModulator::new(
            LfoRateMode::FreeHz { hz: 1500.0 },
            Waveform::Sine,
            Polarity::Bipolar,
            0.0,
            1.0,
            0.0,
            ok_fade,
        ),
        Err(ModSpecError::InvalidFrequencyHz(1500.0)),
        "超上限自由频率应被拦截"
    );
    assert_eq!(
        LfoModulator::new(
            LfoRateMode::FreeHz { hz: 1.0 },
            Waveform::Square { pulse_width: 0.0 },
            Polarity::Bipolar,
            0.0,
            1.0,
            0.0,
            ok_fade,
        ),
        Err(ModSpecError::InvalidPulseWidth(0.0)),
        "非法脉宽应被拦截"
    );
    assert_eq!(
        LfoModulator::new(
            LfoRateMode::FreeHz { hz: 1.0 },
            Waveform::Sine,
            Polarity::Bipolar,
            0.0,
            1.5,
            0.0,
            ok_fade,
        ),
        Err(ModSpecError::InvalidDepth(1.5)),
        "非法调制深度应被拦截"
    );
    assert_eq!(
        LfoModulator::new(
            LfoRateMode::FreeHz { hz: 1.0 },
            Waveform::Sine,
            Polarity::Bipolar,
            0.0,
            1.0,
            -1.2,
            ok_fade,
        ),
        Err(ModSpecError::InvalidOutputBias(-1.2)),
        "非法输出偏置应被拦截"
    );
    assert_eq!(
        FadeInEnvelope::new(-0.5, FadeCurve::Linear),
        Err(ModSpecError::InvalidFadeDuration(-0.5)),
        "负淡入时长应被拦截"
    );

    let bad_bpm = TransportPosition {
        sample_index: 0,
        song_beat: 0.0,
        bpm: 0.0,
        beats_per_bar: 4.0,
        sample_rate_hz: 48_000.0,
    };
    assert_eq!(
        bad_bpm.validate(),
        Err(ModSpecError::InvalidBpm(0.0)),
        "非法 BPM 应被拦截"
    );
    let err_text = format!("{}", ModSpecError::InvalidBpm(0.0));
    assert!(
        err_text.contains("宿主速度非法"),
        "错误文案必须为简体中文：{err_text}"
    );
}

#[test]
fn test_modulator_bank_ordered_snapshot() {
    let fade = match FadeInEnvelope::new(0.0, FadeCurve::Linear) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("淡入包络创建失败：{err}")),
    };
    let seq = match StepSequenceConfig::new(vec![0.0, 0.5, 1.0, -0.5], 0.25) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("步进器创建失败：{err}")),
    };
    let lfo_a = match LfoModulator::new(
        LfoRateMode::BeatSync {
            subdivision: SyncSubdivision::Quarter,
            modifier: SyncModifier::Straight,
        },
        Waveform::Sine,
        Polarity::Bipolar,
        0.0,
        1.0,
        0.0,
        fade,
    ) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("创建滤波器 LFO 失败：{err}")),
    };
    let lfo_b = match LfoModulator::new(
        LfoRateMode::BeatSync {
            subdivision: SyncSubdivision::Bar1,
            modifier: SyncModifier::Straight,
        },
        Waveform::StepSequencer(seq),
        Polarity::Unipolar,
        0.0,
        1.0,
        0.0,
        fade,
    ) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("创建声像步进器失败：{err}")),
    };

    let mut bank = ModulatorBank::new();
    bank.register("声像步进", lfo_b);
    bank.register("滤波器正弦", lfo_a);

    let pos = base_transport(2.25, 0);
    let locked = match bank.lock_all(&pos) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("批量锁定失败：{err}")),
    };
    assert_eq!(locked.len(), 2, "批量锁定数量应为 2");

    let one = match bank.evaluate_one("滤波器正弦", &pos, 0.0) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("单个求值失败：{err}")),
    };
    assert_approx(one, 1.0, 1e-12, "2.25 拍处正弦波峰值应为 1.0");

    let snapshot = match bank.snapshot_diagnostics(&pos, 0.0) {
        Ok(v) => v,
        Err(err) => fail_test(&format!("诊断快照失败：{err}")),
    };
    assert_eq!(snapshot.len(), 2, "诊断快照键数量应为 2");
    assert!(
        snapshot.contains_key("滤波器正弦:输出值"),
        "诊断快照缺少滤波器中文键名"
    );
    assert!(
        snapshot.contains_key("声像步进:输出值"),
        "诊断快照缺少声像步进中文键名"
    );
    assert_eq!(
        bank.evaluate_one("不存在", &pos, 0.0),
        Err(ModSpecError::ModulatorNotFound("不存在".to_owned())),
        "未注册调制器应返回中文错误"
    );
}

fn fail_test(msg: &str) -> ! {
    eprintln!("{msg}");
    std::process::exit(1);
}
