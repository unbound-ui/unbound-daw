use super::*;

#[test]
fn test_default_spec_validation_and_accessors() {
    assert_eq!(standard_ppq(), 960, "标准四分音符刻度必须等于 960");
    assert_eq!(midi_cc_sustain(), 64, "延音踏板控制器编号必须为 CC64");
    assert_eq!(midi_cc_sostenuto(), 66, "选择性延音控制器编号必须为 CC66");
    assert_eq!(midi_cc_soft(), 67, "弱音踏板控制器编号必须为 CC67");
    assert_eq!(
        default_undamped_register_start_note(),
        89,
        "高音无止音器默认起始音高应为 89"
    );
    assert!(
        silence_energy_floor() > 0.0 && silence_energy_floor() < 0.01,
        "静默能量门限应处于合理微弱范围"
    );

    let default_spec = SustainPedalEngineSpec::default();
    assert!(
        default_spec.validate().is_ok(),
        "默认踏板引擎规范必须校验通过"
    );

    for curve in [
        HalfPedalCurve::Linear,
        HalfPedalCurve::Quadratic,
        HalfPedalCurve::SCurve,
        HalfPedalCurve::Logarithmic,
    ] {
        assert!(!curve.label_zh().is_empty(), "半踏曲线中文标签不可为空");
        assert!(
            (curve.evaluate(0.0) - 0.0).abs() < 1e-9,
            "曲线起点必须为 0.0"
        );
        assert!(
            (curve.evaluate(1.0) - 1.0).abs() < 1e-9,
            "曲线终点必须为 1.0"
        );
        let mut prev = -1.0;
        for step in 0..=20 {
            let t = f64::from(step) / 20.0;
            let y = curve.evaluate(t);
            assert!(y >= prev - 1e-12, "半踏曲线必须单调非递减");
            assert!((0.0..=1.0).contains(&y), "半踏曲线输出必须位于 [0.0, 1.0]");
            prev = y;
        }
    }

    let mut bad_thresholds = SustainPedalEngineSpec::default();
    bad_thresholds.half_pedal.half_pedal_lower = 0.80;
    bad_thresholds.half_pedal.half_pedal_upper = 0.50;
    assert!(
        matches!(
            bad_thresholds.validate(),
            Err(PedalSpecError::InvalidHalfPedalThresholds { .. })
        ),
        "半踏下限大于上限必须被拦截"
    );

    let mut bad_hysteresis = SustainPedalEngineSpec::default();
    bad_hysteresis.half_pedal.hysteresis_margin = 0.40;
    assert!(
        matches!(
            bad_hysteresis.validate(),
            Err(PedalSpecError::InvalidHysteresisMargin { .. })
        ),
        "过大迟滞回差必须被拦截"
    );

    let mut bad_decay = SustainPedalEngineSpec::default();
    bad_decay.half_pedal.full_sustain_decay_ms = 20.0;
    assert!(
        matches!(
            bad_decay.validate(),
            Err(PedalSpecError::InvalidDecayTimeMs { .. })
        ),
        "完全延音衰减时间短于完全阻尼必须被拦截"
    );

    let mut bad_ratio = SustainPedalEngineSpec::default();
    bad_ratio.repedal.catch_damping_loss = 1.5;
    assert!(
        matches!(
            bad_ratio.validate(),
            Err(PedalSpecError::InvalidRatioRange { .. })
        ),
        "超界比例参数必须被拦截"
    );

    let mut bad_window = SustainPedalEngineSpec::default();
    bad_window.repedal.max_catch_window_ms = 0.0;
    assert!(
        matches!(
            bad_window.validate(),
            Err(PedalSpecError::InvalidCatchWindowMs { .. })
        ),
        "非正重踏捕捉时间窗必须被拦截"
    );

    let mut bad_binary = SustainPedalEngineSpec::default();
    bad_binary.half_pedal.mode = PedalMode::BinarySwitch { threshold: 0 };
    assert!(
        matches!(
            bad_binary.validate(),
            Err(PedalSpecError::InvalidBinaryThreshold { threshold: 0 })
        ),
        "二值踏板阈值为 0 必须被拦截"
    );

    let mut bad_sost = SustainPedalEngineSpec::default();
    bad_sost.sostenuto.release_threshold = 90;
    bad_sost.sostenuto.engage_threshold = 64;
    assert!(
        matches!(
            bad_sost.validate(),
            Err(PedalSpecError::InvalidSostenutoThresholds { .. })
        ),
        "选择性延音释放阈值大于触发阈值必须被拦截"
    );

    let mut bad_undamped = SustainPedalEngineSpec::default();
    bad_undamped.half_pedal.undamped_register_start_note = 128;
    assert!(
        matches!(
            bad_undamped.validate(),
            Err(PedalSpecError::InvalidUndampedRegisterNote { note: 128 })
        ),
        "高音无止音器音高越界必须被拦截"
    );

    let mut bad_voices = SustainPedalEngineSpec::default();
    bad_voices.max_voices = 0;
    assert!(
        matches!(
            bad_voices.validate(),
            Err(PedalSpecError::InvalidMaxVoices { max_voices: 0 })
        ),
        "最大复音数为 0 必须被拦截"
    );
}

#[test]
fn test_half_pedal_zones_curves_and_hysteresis() {
    let mut engine = match SustainPedalEngine::new(SustainPedalEngineSpec::default()) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "创建默认踏板引擎失败：{}", err);
            return;
        }
    };

    assert_eq!(engine.spec().max_voices, 128, "默认最大复音数应为 128");
    assert!(
        (engine.current_ms() - 0.0).abs() < 1e-9,
        "初始时钟应为 0.0 毫秒"
    );
    assert_eq!(
        engine.damper_zone(),
        DamperZone::FullyDamped,
        "初始应处于完全阻尼区"
    );
    assert_eq!(
        engine.damper_zone().label_zh(),
        "完全阻尼区",
        "完全阻尼区中文标签不匹配"
    );

    let note_res = engine.note_on(0, 0, 60, 110);
    assert!(note_res.is_ok(), "触发中央 C 音符失败");

    assert!(
        engine.set_sustain_cc7(0, 34).is_ok(),
        "设置临界下沿 CC64 失败"
    );
    assert_eq!(
        engine.damper_zone(),
        DamperZone::FullyDamped,
        "迟滞回差内未跨过 lower+margin 不应抖动切入半踏区"
    );

    assert!(engine.set_sustain_cc7(0, 64).is_ok(), "踩入半踏中点失败");
    assert_eq!(
        engine.damper_zone(),
        DamperZone::HalfPedalPartial,
        "中段踩踏必须进入半踏部分阻尼区"
    );
    assert_eq!(
        engine.damper_zone().label_zh(),
        "半踏部分阻尼区",
        "半踏区中文标签不匹配"
    );

    assert!(engine.note_off(0, 60).is_ok(), "释放中央 C 失败");
    let voices = engine.voices_for_pitch(60);
    assert_eq!(voices.len(), 1, "释放按键后半踏音符应保持活跃");
    assert_eq!(
        voices[0].phase,
        VoicePhase::SustainedHalfPedal,
        "半踏状态下释放按键应转入半踏部分延音阶段"
    );
    assert_eq!(
        voices[0].phase.label_zh(),
        "半踏部分延音",
        "半踏阶段中文标签不匹配"
    );

    let energy_before = voices[0].energy;
    let bright_before = voices[0].brightness;
    assert!(engine.advance_time_ms(200.0).is_ok(), "推进时间 200ms 失败");
    let voices_after = engine.voices_for_pitch(60);
    assert_eq!(voices_after.len(), 1, "半踏 200ms 后音符不应完全消失");
    let energy_ratio = voices_after[0].energy / energy_before;
    let bright_ratio = voices_after[0].brightness / bright_before;
    assert!(
        bright_ratio < energy_ratio,
        "半踏部分阻尼时高频泛音亮度衰减必须快于基频能量衰减"
    );

    assert!(
        engine.set_sustain_cc7(0, 120).is_ok(),
        "踩到底进入全踏区失败"
    );
    assert_eq!(
        engine.damper_zone(),
        DamperZone::FullySustained,
        "深踩踏板必须进入完全抬起延音区"
    );
    assert_eq!(
        engine.voices_for_pitch(60)[0].phase,
        VoicePhase::SustainedFull,
        "深踩后音符应转入全踏延音阶段"
    );
    assert_eq!(
        engine.zone_transitions().len(),
        2,
        "应精确记录两次踏板区域迁移"
    );

    let mut inverted_spec = SustainPedalEngineSpec::default();
    inverted_spec.half_pedal.invert_polarity = true;
    let inverted_depth = match inverted_spec.half_pedal.normalize_cc7(0) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "反极性归一化失败：{}", err);
            return;
        }
    };
    assert!(
        (inverted_depth - 1.0).abs() < 1e-9,
        "开启极性反转时 CC64=0 必须映射为完全踩下 1.0"
    );
}

#[test]
fn test_binary_switch_pedal_mode_and_14bit_resolution() {
    let mut bin_spec = SustainPedalEngineSpec::default();
    bin_spec.half_pedal.mode = PedalMode::BinarySwitch { threshold: 64 };
    let mut bin_engine = match SustainPedalEngine::new(bin_spec) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "创建二值踏板引擎失败：{}", err);
            return;
        }
    };

    assert!(
        bin_engine.set_sustain_cc7(0, 63).is_ok(),
        "设置 CC64=63 失败"
    );
    assert!(
        (bin_engine.sustain_depth() - 0.0).abs() < 1e-9,
        "二值模式下低于阈值 64 应输出 0.0"
    );
    assert_eq!(
        bin_engine.damper_zone(),
        DamperZone::FullyDamped,
        "应处于完全阻尼区"
    );

    assert!(
        bin_engine.set_sustain_cc7(0, 64).is_ok(),
        "设置 CC64=64 失败"
    );
    assert!(
        (bin_engine.sustain_depth() - 1.0).abs() < 1e-9,
        "二值模式下达到阈值 64 应输出 1.0"
    );
    assert_eq!(
        bin_engine.damper_zone(),
        DamperZone::FullySustained,
        "二值触发后应直接进入完全抬起延音区"
    );

    let mut hr_engine = match SustainPedalEngine::new(SustainPedalEngineSpec::default()) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "创建高精度踏板引擎失败：{}", err);
            return;
        }
    };
    assert!(
        hr_engine.set_sustain_cc14(0, 8_192).is_ok(),
        "设置 14 位延音中值失败"
    );
    assert!(
        (hr_engine.sustain_depth() - (8_192.0 / 16_383.0)).abs() < 1e-6,
        "14 位高精度延音归一化深度不准确"
    );
    assert_eq!(
        hr_engine.damper_zone(),
        DamperZone::HalfPedalPartial,
        "14 位中值应落入半踏部分阻尼区"
    );
}

#[test]
fn test_repedaling_catch_success_and_energy_loss() {
    let mut engine = match SustainPedalEngine::new(SustainPedalEngineSpec::default()) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "创建引擎失败：{}", err);
            return;
        }
    };

    assert!(engine.set_sustain_cc7(0, 127).is_ok(), "踩下全踏延音失败");
    assert!(engine.note_on(0, 0, 48, 120).is_ok(), "触发 C3 失败");
    assert!(engine.note_on(0, 0, 55, 115).is_ok(), "触发 G3 失败");
    assert!(engine.advance_time_ms(50.0).is_ok(), "推进 50ms 失败");
    assert!(
        engine.note_on(240, 0, 48, 0).is_ok(),
        "以零力度 NoteOn 释放 C3 失败"
    );
    assert!(engine.note_off(0, 55).is_ok(), "释放 G3 失败");

    assert!(engine.set_sustain_cc7(0, 0).is_ok(), "抬起延音踏板失败");
    assert_eq!(
        engine.voices_for_pitch(48)[0].phase,
        VoicePhase::DampingCatchable,
        "抬踏板后 C3 应进入可重踏捕捉阻尼态"
    );

    assert!(engine.advance_time_ms(30.0).is_ok(), "短暂阻尼 30ms 失败");
    let c3_before = engine.voices_for_pitch(48)[0].energy;
    let c3_bright_before = engine.voices_for_pitch(48)[0].brightness;
    assert!(c3_before > 0.25, "短暂阻尼 30ms 后 C3 应保有足够残余能量");

    assert!(engine.set_sustain_cc7(0, 127).is_ok(), "快速重踏捕捉失败");
    let c3_after = &engine.voices_for_pitch(48)[0];
    assert_eq!(
        c3_after.phase,
        VoicePhase::SustainedFull,
        "重踏捕捉成功后 C3 必须恢复全踏延音态"
    );
    assert_eq!(c3_after.repedal_catch_count, 1, "C3 重踏捕捉计数应为 1");
    assert!(
        c3_after.energy < c3_before && c3_after.energy > 0.10,
        "重踏捕捉必须保留残余振动但施加阻尼损耗"
    );
    assert!(
        c3_after.brightness < c3_bright_before,
        "重踏捕捉后高频泛音亮度应有所收敛"
    );

    let report = engine.audit_report();
    assert_eq!(
        report.total_repedal_catches_succeeded, 2,
        "C3 与 G3 两个音符均应重踏捕捉成功"
    );
    assert_eq!(
        report.total_repedal_catches_missed, 0,
        "不应出现捕捉失败记录"
    );
    assert_eq!(engine.catch_records().len(), 2, "应记录 2 条捕捉明细");
    assert_eq!(
        engine.catch_records()[0].outcome,
        CatchOutcome::Caught,
        "首条捕捉结果应为成功"
    );
    assert_eq!(
        engine.catch_records()[0].outcome.label_zh(),
        "重踏捕捉成功",
        "捕捉成功中文标签不匹配"
    );
}

#[test]
fn test_repedaling_catch_missed_decayed_and_window_expired() {
    let mut spec_window = SustainPedalEngineSpec::default();
    spec_window.repedal.max_catch_window_ms = 20.0;
    spec_window.repedal.min_catch_energy = 0.01;
    let mut engine_win = match SustainPedalEngine::new(spec_window) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "创建窗口测试引擎失败：{}", err);
            return;
        }
    };
    assert!(engine_win.set_sustain_cc7(0, 127).is_ok(), "踩下延音失败");
    assert!(engine_win.note_on(0, 0, 60, 120).is_ok(), "触发音符失败");
    assert!(engine_win.note_off(0, 60).is_ok(), "释放音符失败");
    assert!(engine_win.set_sustain_cc7(0, 0).is_ok(), "抬起延音失败");
    assert!(
        engine_win.advance_time_ms(35.0).is_ok(),
        "推进超窗 35ms 失败"
    );
    assert!(engine_win.set_sustain_cc7(0, 127).is_ok(), "超窗重踏失败");
    assert_eq!(
        engine_win.catch_records()[0].outcome,
        CatchOutcome::MissedWindowExpired,
        "超过最大捕捉时间窗必须记录为超时未捕捉"
    );
    assert_eq!(
        engine_win.catch_records()[0].outcome.label_zh(),
        "超出捕捉时间窗未捕捉",
        "超时未捕捉中文标签不匹配"
    );

    let mut spec_decayed = SustainPedalEngineSpec::default();
    spec_decayed.repedal.max_catch_window_ms = 1_000.0;
    spec_decayed.repedal.min_catch_energy = 0.50;
    let mut engine_dec = match SustainPedalEngine::new(spec_decayed) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "创建能量测试引擎失败：{}", err);
            return;
        }
    };
    assert!(engine_dec.set_sustain_cc7(0, 127).is_ok(), "踩下延音失败");
    assert!(engine_dec.note_on(0, 0, 60, 100).is_ok(), "触发音符失败");
    assert!(engine_dec.note_off(0, 60).is_ok(), "释放音符失败");
    assert!(engine_dec.set_sustain_cc7(0, 0).is_ok(), "抬起延音失败");
    assert!(engine_dec.advance_time_ms(60.0).is_ok(), "推进 60ms 失败");
    assert!(
        engine_dec.set_sustain_cc7(0, 127).is_ok(),
        "残余能量不足重踏失败"
    );
    assert_eq!(
        engine_dec.catch_records()[0].outcome,
        CatchOutcome::MissedDecayed,
        "能量低于最低门限必须记录为残余能量不足未捕捉"
    );

    let mut spec_disabled = SustainPedalEngineSpec::default();
    spec_disabled.repedal.repedal_enabled = false;
    let mut engine_dis = match SustainPedalEngine::new(spec_disabled) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "创建禁用捕捉引擎失败：{}", err);
            return;
        }
    };
    assert!(engine_dis.set_sustain_cc7(0, 127).is_ok(), "踩下延音失败");
    assert!(engine_dis.note_on(0, 0, 60, 120).is_ok(), "触发音符失败");
    assert!(engine_dis.note_off(0, 60).is_ok(), "释放音符失败");
    assert!(engine_dis.set_sustain_cc7(0, 0).is_ok(), "抬起延音失败");
    assert!(engine_dis.advance_time_ms(10.0).is_ok(), "推进 10ms 失败");
    assert!(
        engine_dis.set_sustain_cc7(0, 127).is_ok(),
        "禁用策略下重踏失败"
    );
    assert_eq!(
        engine_dis.catch_records()[0].outcome,
        CatchOutcome::DisabledByPolicy,
        "关闭重踏开关时必须返回策略已禁用"
    );
}

#[test]
fn test_half_pedal_flutter_partial_trimming() {
    let mut engine = match SustainPedalEngine::new(SustainPedalEngineSpec::default()) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "创建抖踏板测试引擎失败：{}", err);
            return;
        }
    };

    assert!(engine.set_sustain_cc7(0, 127).is_ok(), "全踩延音失败");
    assert!(engine.note_on(0, 0, 52, 120).is_ok(), "触发 E3 失败");
    assert!(engine.note_off(0, 52).is_ok(), "释放 E3 失败");
    let e_full = engine.voices_for_pitch(52)[0].energy;

    assert!(engine.set_sustain_cc7(0, 55).is_ok(), "浅抬至半踏区失败");
    assert_eq!(
        engine.damper_zone(),
        DamperZone::HalfPedalPartial,
        "应进入半踏区"
    );
    assert_eq!(
        engine.voices_for_pitch(52)[0].phase,
        VoicePhase::SustainedHalfPedal,
        "音符应切入半踏部分延音"
    );

    assert!(engine.advance_time_ms(120.0).is_ok(), "半踏修剪 120ms 失败");
    let e_trimmed = engine.voices_for_pitch(52)[0].energy;
    assert!(
        e_trimmed < e_full && e_trimmed > 0.20,
        "抖踏板半踏修剪应适度削减余振且不扼杀音符"
    );

    assert!(engine.set_sustain_cc7(0, 127).is_ok(), "重新踩到底失败");
    assert_eq!(
        engine.voices_for_pitch(52)[0].phase,
        VoicePhase::SustainedFull,
        "重新深踩后应平滑恢复全踏延音"
    );
    assert_eq!(
        engine.audit_report().total_half_pedal_entries,
        1,
        "进入半踏区次数应精确记录为 1"
    );
}

#[test]
fn test_sostenuto_selective_latch_and_isolation() {
    let mut engine = match SustainPedalEngine::new(SustainPedalEngineSpec::default()) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "创建选择性延音引擎失败：{}", err);
            return;
        }
    };

    assert!(engine.set_sustain_cc7(0, 127).is_ok(), "踩下延音踏板失败");
    assert!(engine.note_on(0, 0, 52, 110).is_ok(), "触发 E3 失败");
    assert!(
        engine.note_off(0, 52).is_ok(),
        "释放 E3 使其仅由 CC64 保持失败"
    );

    assert!(
        engine.note_on(120, 0, 48, 115).is_ok(),
        "按下并保持 C3 失败"
    );
    assert!(
        engine.set_sostenuto_cc7(0, 127).is_ok(),
        "踩下选择性延音踏板失败"
    );
    assert!(engine.sostenuto_down(), "选择性延音踏板状态应为已踩下");

    assert!(
        engine.note_on(240, 0, 55, 110).is_ok(),
        "踩下中踏板后触发 G3 失败"
    );
    assert!(engine.note_off(0, 48).is_ok(), "释放 C3 按键失败");
    assert!(engine.note_off(0, 55).is_ok(), "释放 G3 按键失败");
    assert!(engine.set_sustain_cc7(0, 0).is_ok(), "抬起右延音踏板失败");

    let c3 = &engine.voices_for_pitch(48)[0];
    let e3 = &engine.voices_for_pitch(52)[0];
    let g3 = &engine.voices_for_pitch(55)[0];

    assert!(
        c3.sostenuto_latched,
        "按下中踏板时仍按住的 C3 必须被选择性延音锁定"
    );
    assert_eq!(
        c3.phase,
        VoicePhase::SostenutoHeld,
        "抬起右踏板后 C3 必须维持选择性延音锁定态"
    );
    assert!(
        !e3.sostenuto_latched,
        "仅由右踏板维持的 E3 不得被选择性延音捕获"
    );
    assert_eq!(
        e3.phase,
        VoicePhase::DampingCatchable,
        "抬起右踏板后 E3 必须进入阻尼衰减"
    );
    assert!(
        !g3.sostenuto_latched,
        "踩下中踏板之后触发的 G3 不得被选择性延音捕获"
    );
    assert_eq!(
        g3.phase,
        VoicePhase::DampingCatchable,
        "抬起右踏板后 G3 必须进入阻尼衰减"
    );

    assert!(engine.advance_time_ms(500.0).is_ok(), "推进 500ms 失败");
    assert_eq!(
        engine.voices_for_pitch(48).len(),
        1,
        "500ms 后 C3 应仍清晰鸣响"
    );
    assert!(
        engine.voices_for_pitch(52).is_empty(),
        "500ms 后 E3 应已完全静默回收"
    );
    assert!(
        engine.voices_for_pitch(55).is_empty(),
        "500ms 后 G3 应已完全静默回收"
    );

    assert!(
        engine.set_sostenuto_cc7(0, 0).is_ok(),
        "抬起选择性延音踏板失败"
    );
    assert!(!engine.sostenuto_down(), "选择性延音踏板状态应恢复抬起");
    assert_eq!(
        engine.voices_for_pitch(48)[0].phase,
        VoicePhase::DampingCatchable,
        "释放中踏板且右踏板未踩时 C3 应转入阻尼衰减"
    );
}

#[test]
fn test_sostenuto_grace_window_and_retrigger_policies() {
    let mut grace_spec = SustainPedalEngineSpec::default();
    grace_spec.sostenuto.latch_policy = SostenutoLatchPolicy::KeyDownOrGraceWindowMs(40);
    grace_spec.sostenuto.retrigger_policy = SostenutoRetriggerPolicy::ReleaseLatchOnRetrigger;
    let mut engine = match SustainPedalEngine::new(grace_spec) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "创建宽限窗引擎失败：{}", err);
            return;
        }
    };

    assert!(engine.note_on(0, 0, 50, 110).is_ok(), "触发 D3 失败");
    assert!(engine.note_off(0, 50).is_ok(), "释放 D3 失败");
    assert!(
        engine.advance_time_ms(25.0).is_ok(),
        "推进 25ms 处于 40ms 宽限窗内"
    );
    assert!(engine.set_sostenuto_cc7(0, 127).is_ok(), "踩下中踏板失败");

    let latched_d3 = &engine.voices_for_pitch(50)[0];
    assert!(
        latched_d3.sostenuto_latched,
        "宽限窗内刚释放的 D3 应被选择性延音捕获"
    );
    assert_eq!(
        latched_d3.phase,
        VoicePhase::SostenutoHeld,
        "被宽限窗捕获的 D3 应处于选择性延音锁定态"
    );

    assert!(engine.note_on(480, 0, 50, 100).is_ok(), "同音重击 D3 失败");
    let voices = engine.voices_for_pitch(50);
    assert_eq!(voices.len(), 2, "分层模式下应存在新旧两个 D3 复音");
    assert!(
        !voices[0].sostenuto_latched,
        "ReleaseLatchOnRetrigger 策略下重击后旧锁定标记应解除"
    );
}

#[test]
fn test_undamped_high_register_and_pitch_decay_scaling() {
    let mut engine = match SustainPedalEngine::new(SustainPedalEngineSpec::default()) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "创建高音区测试引擎失败：{}", err);
            return;
        }
    };

    assert!(engine.note_on(0, 0, 96, 110).is_ok(), "触发高音 C7 失败");
    assert!(engine.note_off(0, 96).is_ok(), "释放高音 C7 失败");
    let high_voice = &engine.voices_for_pitch(96)[0];
    assert_eq!(
        high_voice.phase,
        VoicePhase::UndampedRingOut,
        "高音无止音器区音符即使未踩踏板也应进入自然余振态"
    );
    assert_eq!(
        high_voice.phase.label_zh(),
        "高音无止音自然余振",
        "高音余振中文标签不匹配"
    );

    assert!(engine.set_sustain_cc7(0, 127).is_ok(), "踩下全踏延音失败");
    assert!(engine.note_on(0, 0, 33, 110).is_ok(), "触发低音 A1 失败");
    assert!(engine.note_on(0, 0, 84, 110).is_ok(), "触发高音 C6 失败");
    assert!(engine.note_off(0, 33).is_ok(), "释放 A1 失败");
    assert!(engine.note_off(0, 84).is_ok(), "释放 C6 失败");
    assert!(engine.advance_time_ms(1_500.0).is_ok(), "推进 1500ms 失败");

    let bass_energy = engine.voices_for_pitch(33)[0].energy;
    let treble_energy = engine.voices_for_pitch(84)[0].energy;
    assert!(
        bass_energy > treble_energy,
        "相同全踏延音下低音弦余振能量必须高于高音弦"
    );
}

#[test]
fn test_same_pitch_retrigger_and_polyphony_budget() {
    let mut damp_spec = SustainPedalEngineSpec::default();
    damp_spec.same_pitch_policy = SamePitchPolicy::DampPrevious;
    let mut damp_engine = match SustainPedalEngine::new(damp_spec) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "创建同音阻尼引擎失败：{}", err);
            return;
        }
    };
    assert!(damp_engine.set_sustain_cc7(0, 127).is_ok(), "踩下延音失败");
    assert!(
        damp_engine.note_on(0, 0, 60, 100).is_ok(),
        "首次触发 C4 失败"
    );
    assert!(
        damp_engine.note_on(120, 0, 60, 110).is_ok(),
        "二次触发 C4 失败"
    );
    let c4_voices = damp_engine.voices_for_pitch(60);
    assert_eq!(c4_voices.len(), 2, "同音重击后应同时存在旧阻尼音与新起音");
    assert_eq!(
        c4_voices[0].phase,
        VoicePhase::DampingCatchable,
        "DampPrevious 策略下旧同音应转入阻尼衰减"
    );
    assert_eq!(
        c4_voices[1].phase,
        VoicePhase::KeyHeld,
        "新同音应处于按键保持态"
    );

    let mut steal_spec = SustainPedalEngineSpec::default();
    steal_spec.same_pitch_policy = SamePitchPolicy::StealLowestEnergy;
    steal_spec.max_voices = 3;
    let mut steal_engine = match SustainPedalEngine::new(steal_spec) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "创建复音预算引擎失败：{}", err);
            return;
        }
    };
    assert!(
        steal_engine.note_on(0, 0, 60, 50).is_ok(),
        "触发弱音 C4 失败"
    );
    assert!(
        steal_engine.note_on(10, 0, 60, 110).is_ok(),
        "同音抢占触发强音 C4 失败"
    );
    assert_eq!(
        steal_engine.voices_for_pitch(60).len(),
        1,
        "StealLowestEnergy 同音重击应替换最低能量旧复音"
    );

    assert!(steal_engine.note_on(20, 0, 64, 90).is_ok(), "触发 E4 失败");
    assert!(steal_engine.note_on(30, 0, 67, 90).is_ok(), "触发 G4 失败");
    assert!(
        steal_engine.note_off(0, 64).is_ok(),
        "释放 E4 使其进入阻尼态失败"
    );
    assert!(
        steal_engine.note_on(40, 0, 72, 100).is_ok(),
        "超出复音上限触发 C5 失败"
    );

    assert_eq!(
        steal_engine.active_voices().len(),
        3,
        "活跃复音总数不得超过 max_voices 上限"
    );
    assert!(
        steal_engine.voices_for_pitch(64).is_empty(),
        "超出上限时应优先抢占处于阻尼衰减态的 E4"
    );
    assert!(
        steal_engine.audit_report().total_voices_stolen >= 2,
        "复音抢占计数应正确累计"
    );
}

#[test]
fn test_midi_timeline_batch_simulation_and_determinism() {
    let timeline = vec![
        PedalMidiEvent::SoftCc7 {
            timestamp_ms: 0.0,
            channel: 0,
            value: 64,
        },
        PedalMidiEvent::NoteOn {
            timestamp_ms: 0.0,
            tick: 0,
            channel: 0,
            pitch: 48,
            velocity: 108,
        },
        PedalMidiEvent::SostenutoCc7 {
            timestamp_ms: 20.0,
            channel: 0,
            value: 127,
        },
        PedalMidiEvent::SustainCc7 {
            timestamp_ms: 40.0,
            channel: 0,
            value: 127,
        },
        PedalMidiEvent::NoteOn {
            timestamp_ms: 50.0,
            tick: 240,
            channel: 0,
            pitch: 64,
            velocity: 100,
        },
        PedalMidiEvent::NoteOff {
            timestamp_ms: 100.0,
            tick: 480,
            channel: 0,
            pitch: 48,
        },
        PedalMidiEvent::NoteOff {
            timestamp_ms: 100.0,
            tick: 480,
            channel: 0,
            pitch: 64,
        },
        PedalMidiEvent::SustainCc7 {
            timestamp_ms: 120.0,
            channel: 0,
            value: 0,
        },
        PedalMidiEvent::SustainCc14 {
            timestamp_ms: 145.0,
            channel: 0,
            value: 9_600,
        },
        PedalMidiEvent::ControlChange {
            timestamp_ms: 200.0,
            channel: 0,
            controller: 123,
            value: 0,
        },
    ];

    let mut run_a = match SustainPedalEngine::new(SustainPedalEngineSpec::default()) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "创建确定性引擎 A 失败：{}", err);
            return;
        }
    };
    let mut run_b = match SustainPedalEngine::new(SustainPedalEngineSpec::default()) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "创建确定性引擎 B 失败：{}", err);
            return;
        }
    };

    let report_a = match run_a.process_timeline(&timeline) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "引擎 A 批处理事件流失败：{}", err);
            return;
        }
    };
    let report_b = match run_b.process_timeline(&timeline) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "引擎 B 批处理事件流失败：{}", err);
            return;
        }
    };

    assert_eq!(
        report_a, report_b,
        "两次独立回放同一事件流必须产生完全一致的审计结果"
    );
    assert_eq!(
        run_a.active_voices(),
        run_b.active_voices(),
        "两次独立回放后全部复音状态必须比特级一致"
    );
    assert_eq!(
        report_a.total_sostenuto_latches, 1,
        "应锁定 1 个选择性延音音符"
    );
    assert_eq!(
        report_a.total_repedal_catches_succeeded, 1,
        "E4 应在半踏重踏时捕捉成功"
    );
    assert!(
        (run_a.soft_depth() - (64.0 / 127.0)).abs() < 1e-6,
        "弱音踏板深度应准确保持"
    );

    let summary = report_a.format_diagnostic_summary();
    assert!(
        summary.contains("钢琴踏板状态诊断"),
        "诊断摘要必须包含简体中文标题"
    );
    assert!(
        summary.contains("选择性延音已踩下"),
        "诊断摘要必须正确反映选择性延音状态"
    );

    assert!(
        run_a.process_control_change(0, 121, 0).is_ok(),
        "CC121 重置控制器失败"
    );
    assert!(!run_a.sostenuto_down(), "重置全部控制器后选择性延音应释放");
    assert!(
        (run_a.sustain_depth() - 0.0).abs() < 1e-9,
        "重置全部控制器后延音深度应归零"
    );
    assert!(
        run_a.process_control_change(0, 120, 0).is_ok(),
        "CC120 全部声音关闭失败"
    );
    assert!(
        run_a.active_voices().is_empty(),
        "CC120 全部声音关闭后活跃复音必须清空"
    );
}

#[test]
fn test_error_handling_and_input_validation() {
    let mut engine = match SustainPedalEngine::new(SustainPedalEngineSpec::default()) {
        Ok(e) => e,
        Err(err) => {
            assert!(false, "创建错误校验引擎失败：{}", err);
            return;
        }
    };

    let cases: Vec<Result<(), PedalSpecError>> = vec![
        engine.note_on(0, 16, 60, 100).map(|_| ()),
        engine.note_on(0, 0, 128, 100).map(|_| ()),
        engine.note_on(0, 0, 60, 128).map(|_| ()),
        engine.set_sustain_cc7(0, 128),
        engine.set_sustain_cc14(0, 16_384),
        engine.advance_time_ms(-5.0),
    ];

    assert!(
        matches!(
            cases[0],
            Err(PedalSpecError::InvalidMidiChannel { channel: 16 })
        ),
        "非法通道错误变体不匹配"
    );
    assert!(
        matches!(
            cases[1],
            Err(PedalSpecError::InvalidMidiPitch { pitch: 128 })
        ),
        "非法音高错误变体不匹配"
    );
    assert!(
        matches!(
            cases[2],
            Err(PedalSpecError::InvalidMidiVelocity { velocity: 128 })
        ),
        "非法力度错误变体不匹配"
    );
    assert!(
        matches!(
            cases[3],
            Err(PedalSpecError::InvalidMidiCc7Value { cc: 64, value: 128 })
        ),
        "非法 7 位控制器错误变体不匹配"
    );
    assert!(
        matches!(
            cases[4],
            Err(PedalSpecError::InvalidMidiCc14Value {
                cc: 64,
                value: 16_384
            })
        ),
        "非法 14 位控制器错误变体不匹配"
    );
    assert!(
        matches!(cases[5], Err(PedalSpecError::InvalidTimeDeltaMs { .. })),
        "负时间步长错误变体不匹配"
    );

    for item in &cases {
        if let Err(err) = item {
            let msg = format!("{}", err);
            assert!(!msg.is_empty(), "错误消息不可为空");
            assert!(msg.contains("非法"), "所有非法参数错误文案均须为简体中文");
        } else {
            assert!(false, "非法输入不应返回成功结果");
        }
    }

    assert!(engine.advance_to_ms(100.0).is_ok(), "推进至 100ms 失败");
    let mono_err = engine.advance_to_ms(50.0);
    assert!(
        matches!(
            mono_err,
            Err(PedalSpecError::NonMonotonicTimestampMs { .. })
        ),
        "倒退时间戳必须触发 NonMonotonicTimestampMs 错误"
    );
    if let Err(err) = mono_err {
        let msg = format!("{}", err);
        assert!(msg.contains("时间戳逆序"), "逆序时间戳错误文案须为简体中文");
    }
}
