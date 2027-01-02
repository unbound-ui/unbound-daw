use std::collections::BTreeMap;

use super::{
    CompiledTuningTable, DriftCompensationConfig, DriftCompensationPolicy, DriftCompensator,
    KbmMapping, KbmSlot, MidiKeyMappingState, SclParseOptions, SclPitchValue, SclScale,
    TuningSpecError, cents_to_frequency_ratio, decode_mts_three_byte, encode_mpe_pitch_bend,
    encode_mts_three_byte, frequency_to_12tet_cents,
};

fn assert_approx(actual: f64, expected: f64, tolerance: f64, label: &str) {
    let diff = (actual - expected).abs();
    assert!(
        diff <= tolerance,
        "{}：实际值 {:.6}，期望值 {:.6}，偏差 {:.6} 超出容差 {:.6}",
        label,
        actual,
        expected,
        diff,
        tolerance
    );
}

#[test]
fn test_parse_scl_cents_and_ratios_with_comments_and_roundtrip() {
    let scl_text = "\
! five_limit_mixed.scl
! 混合音分与纯律比值音阶测试样本
五极限混合纯律示例
5
!
203.910002   大二度音分
5/4          大三度纯律
4/3          纯四度
6/4          纯五度未约分
2            八度整倍比
";

    let parsed = SclScale::parse_with_options(
        scl_text,
        SclParseOptions {
            require_strictly_ascending: true,
            allow_extra_trailing_lines: false,
        },
    );
    assert!(parsed.is_ok(), "合法混合 Scala 音阶应当解析成功");
    let Ok(scale) = parsed else {
        return;
    };

    assert_eq!(scale.description, "五极限混合纯律示例");
    assert_eq!(scale.note_count(), 5);
    assert!(scale.is_strictly_ascending());
    assert_eq!(
        scale.entries[3],
        SclPitchValue::Ratio {
            numerator: 3,
            denominator: 2
        }
    );
    assert_eq!(
        scale.entries[4],
        SclPitchValue::Ratio {
            numerator: 2,
            denominator: 1
        }
    );
    assert_approx(scale.period_cents(), 1200.0, 1e-9, "八度周期音分");
    if let Some(fifth_cents) = scale.degree_cents(4) {
        assert_approx(fifth_cents, 701.955_000_865, 1e-6, "纯五度音分");
    } else {
        assert!(false, "第 4 音级应存在");
    }

    let serialized = scale.to_scl_text();
    let reparsed = SclScale::parse(&serialized);
    assert!(reparsed.is_ok(), "序列化后的 Scala 音阶应可无损回读");
    if let Ok(scale_again) = reparsed {
        assert_eq!(scale_again.note_count(), scale.note_count());
        assert_approx(
            scale_again.period_cents(),
            scale.period_cents(),
            1e-5,
            "往返序列化周期音分",
        );
    }
}

#[test]
fn test_parse_scl_rejects_malformed_inputs_with_zh_diagnostics() {
    let empty_err = SclScale::parse("! 仅注释行\n! 无有效内容");
    assert_eq!(empty_err, Err(TuningSpecError::EmptySclInput));
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("音阶文本为空"));
    }

    let mismatch_err = SclScale::parse("缺项音阶\n3\n100.0\n200.0\n");
    assert_eq!(
        mismatch_err,
        Err(TuningSpecError::PitchCountMismatch {
            declared: 3,
            actual: 2
        })
    );

    let zero_den_err = SclScale::parse("零分母音阶\n1\n3/0\n");
    assert!(matches!(
        zero_den_err,
        Err(TuningSpecError::ZeroRatioDenominator { .. })
    ));
    if let Err(err) = zero_den_err {
        assert!(err.to_string().contains("分母为零"));
    }

    let non_mono_err = SclScale::parse_with_options(
        "非递增音阶\n2\n500.0\n400.0\n",
        SclParseOptions {
            require_strictly_ascending: true,
            allow_extra_trailing_lines: false,
        },
    );
    assert!(matches!(
        non_mono_err,
        Err(TuningSpecError::NonMonotonicScale {
            degree_index: 2,
            ..
        })
    ));
    if let Err(err) = non_mono_err {
        assert!(err.to_string().contains("严格递增模式"));
    }
}

#[test]
fn test_parse_kbm_custom_mapping_with_unmapped_slots_and_reference_anchor() {
    let scale_res = SclScale::five_limit_just_intonation();
    assert!(scale_res.is_ok(), "内置五极限纯律音阶应构建成功");
    let Ok(scale) = scale_res else {
        return;
    };

    let kbm_text = "\
! 七声白键映射与 A4=432Hz 锚点
12
24
108
60
69
432.0
12
0
x
2
x
4
5
x
7
x
9
x
11
";
    let kbm_res = KbmMapping::parse(kbm_text);
    assert!(kbm_res.is_ok(), "合法 .kbm 文本应当解析成功");
    let Ok(kbm) = kbm_res else {
        return;
    };

    assert_eq!(kbm.map_size, 12);
    assert_eq!(kbm.slots[1], KbmSlot::Unmapped);
    assert_eq!(kbm.slots[9], KbmSlot::Mapped(9));

    let table_res = CompiledTuningTable::compile(&scale, &kbm);
    assert!(table_res.is_ok(), "音阶与键盘映射表应成功编译");
    let Ok(table) = table_res else {
        return;
    };

    let ref_freq = table.frequency_hz(69);
    assert!(
        matches!(ref_freq, Ok(Some(_))),
        "参考基准键 MIDI 69 应已映射"
    );
    if let Ok(Some(hz)) = ref_freq {
        assert_approx(hz, 432.0, 1e-9, "A4 参考锚点频率");
    }

    let c_sharp = table.frequency_hz(61);
    assert_eq!(c_sharp, Ok(None), "黑键槽位 x 应为未映射静默键");

    let out_of_range = table.frequency_hz(20);
    assert_eq!(out_of_range, Ok(None), "低于起始键 24 的键位应为未映射");

    let c4_freq = table.frequency_hz(60);
    let g4_freq = table.frequency_hz(67);
    if let (Ok(Some(c4)), Ok(Some(g4))) = (c4_freq, g4_freq) {
        assert_approx(g4 / c4, 1.5, 1e-9, "C4 至 G4 五极限纯五度比值");
    } else {
        assert!(false, "C4 与 G4 均应已映射");
    }

    let serialized_kbm = kbm.to_kbm_text();
    assert!(
        KbmMapping::parse(&serialized_kbm).is_ok(),
        "KBM 序列化回读应通过"
    );
}

#[test]
fn test_compile_bohlen_pierce_non_octave_equave_and_linear_kbm() {
    let bp_res = SclScale::equal_temperament(
        13,
        1200.0 * 3.0_f64.log2(),
        "Bohlen-Pierce 十三平均律（3/1 等价周期）",
    );
    assert!(bp_res.is_ok(), "Bohlen-Pierce 音阶应构建成功");
    let Ok(bp_scale) = bp_res else {
        return;
    };

    let kbm_res = KbmMapping::default_linear(60, 60, 261.625_565_3);
    assert!(kbm_res.is_ok(), "默认线性键盘映射表应构建成功");
    let Ok(kbm) = kbm_res else {
        return;
    };

    let table_res = CompiledTuningTable::compile(&bp_scale, &kbm);
    assert!(table_res.is_ok(), "非八度等价周期音阶应编译成功");
    let Ok(table) = table_res else {
        return;
    };

    assert_eq!(table.mapped_key_count(), 128);
    let f60 = table.frequency_hz(60);
    let f73 = table.frequency_hz(73);
    let f47 = table.frequency_hz(47);
    if let (Ok(Some(base)), Ok(Some(up)), Ok(Some(down))) = (f60, f73, f47) {
        assert_approx(up / base, 3.0, 1e-9, "上行一个 Bohlen-Pierce 周期应为 3/1");
        assert_approx(
            base / down,
            3.0,
            1e-9,
            "下行一个 Bohlen-Pierce 周期应为 1/3",
        );
    } else {
        assert!(false, "线性映射下 47/60/73 均应已映射");
    }
}

#[test]
fn test_kbm_cross_validation_rejects_unmapped_reference_and_oob_degree() {
    let scale_res = SclScale::equal_temperament(5, 1200.0, "五声音阶平均律");
    assert!(scale_res.is_ok(), "五声音阶应构建成功");
    let Ok(scale) = scale_res else {
        return;
    };

    let bad_degree_kbm = "\
3
0
127
60
60
440.0
5
0
2
9
";
    let parsed_bad = KbmMapping::parse(bad_degree_kbm);
    assert!(parsed_bad.is_ok(), "语法本身合法，交由交叉校验拦截越界音级");
    if let Ok(kbm) = parsed_bad {
        let compile_err = CompiledTuningTable::compile(&scale, &kbm);
        assert!(matches!(
            compile_err,
            Err(TuningSpecError::MappedDegreeOutOfRange {
                kbm_slot: 2,
                degree: 9,
                scale_size: 5
            })
        ));
        if let Err(err) = compile_err {
            assert!(err.to_string().contains("越界"));
        }
    }

    let unmapped_ref_kbm = "\
2
0
127
60
61
440.0
5
0
x
";
    let parsed_unmapped_ref = KbmMapping::parse(unmapped_ref_kbm);
    assert!(parsed_unmapped_ref.is_ok(), "映射表语法应合法");
    if let Ok(kbm) = parsed_unmapped_ref {
        let compile_err = CompiledTuningTable::compile(&scale, &kbm);
        assert_eq!(
            compile_err,
            Err(TuningSpecError::ReferenceNoteUnmapped { reference_note: 61 })
        );
        if let Err(err) = compile_err {
            assert!(err.to_string().contains("未映射"));
        }
    }
}

#[test]
fn test_adaptive_anchor_pull_comma_drift_compensation_convergence() {
    let scale_res = SclScale::five_limit_just_intonation();
    let kbm_res = KbmMapping::default_linear(60, 69, 440.0);
    let (Ok(scale), Ok(kbm)) = (scale_res, kbm_res) else {
        assert!(false, "音阶与映射表构建不应失败");
        return;
    };
    let Ok(table) = CompiledTuningTable::compile(&scale, &kbm) else {
        assert!(false, "音律表编译不应失败");
        return;
    };

    let config = DriftCompensationConfig {
        policy: DriftCompensationPolicy::AdaptiveAnchorPull {
            pull_rate_per_event: 0.4,
            max_step_cents: 5.0,
            deadband_cents: 0.5,
        },
        master_detune_cents: 0.0,
        octave_stretch_cents_per_octave: 0.0,
        thermal_drift_cents_per_minute: 0.0,
        per_key_calibration_cents: BTreeMap::new(),
        mpe_bend_range_semitones: 48.0,
    };
    let Ok(mut compensator) = DriftCompensator::new(config) else {
        assert!(false, "合法自适应回拉配置应初始化成功");
        return;
    };

    let syntonic = DriftCompensator::syntonic_comma_cents();
    assert_approx(syntonic, 21.506_290, 1e-4, "合音差（Syntonic Comma）基准值");
    assert_approx(
        DriftCompensator::pythagorean_comma_cents(),
        23.460_010,
        1e-4,
        "毕达哥拉斯音差基准值",
    );

    let injected = compensator.inject_comma_drift(syntonic);
    assert!(injected.is_ok(), "注入合音差漂移应成功");

    let mut prev_abs_drift = compensator.current_raw_drift_cents().abs();
    for _ in 0..16 {
        let eval = compensator.evaluate_key(&table, 69);
        assert!(matches!(eval, Ok(Some(_))), "A4 音符补偿求值应成功");
        let cur_abs = compensator.current_raw_drift_cents().abs();
        assert!(
            cur_abs <= prev_abs_drift + 1e-12,
            "自适应回拉应单调收敛：前值 {:.4}，当前 {:.4}",
            prev_abs_drift,
            cur_abs
        );
        prev_abs_drift = cur_abs;
    }

    assert!(
        compensator.current_raw_drift_cents().abs() <= 0.6,
        "16 次事件后剩余漂移应收敛至死区附近，当前 {:.4} 音分",
        compensator.current_raw_drift_cents()
    );
    assert_eq!(compensator.compensated_event_count(), 16);
    assert!(compensator.total_pull_applied_cents() > 20.0);
    assert_approx(
        compensator.max_observed_raw_drift_cents(),
        syntonic,
        1e-6,
        "历史最大观测漂移峰值",
    );
}

#[test]
fn test_bounded_window_reference_lock_and_thermal_octave_stretch() {
    let Ok(scale) = SclScale::equal_temperament(12, 1200.0, "十二平均律") else {
        assert!(false, "十二平均律构建失败");
        return;
    };
    let Ok(kbm) = KbmMapping::default_linear(60, 69, 440.0) else {
        assert!(false, "线性映射表构建失败");
        return;
    };
    let Ok(table) = CompiledTuningTable::compile(&scale, &kbm) else {
        assert!(false, "音律表编译失败");
        return;
    };

    let mut per_key = BTreeMap::new();
    per_key.insert(81, 1.5);

    let bounded_cfg = DriftCompensationConfig {
        policy: DriftCompensationPolicy::BoundedWindow {
            max_abs_drift_cents: 10.0,
        },
        master_detune_cents: -31.766_653_6,
        octave_stretch_cents_per_octave: 2.0,
        thermal_drift_cents_per_minute: 3.0,
        per_key_calibration_cents: per_key,
        mpe_bend_range_semitones: 48.0,
    };

    let Ok(mut bounded) = DriftCompensator::new(bounded_cfg) else {
        assert!(false, "限幅窗口补偿器初始化失败");
        return;
    };
    assert!(
        bounded.advance_thermal_clock(5.0).is_ok(),
        "推进温漂时钟 5 分钟"
    );
    assert_approx(
        bounded.current_raw_drift_cents(),
        15.0,
        1e-9,
        "5 分钟累计温漂",
    );

    let eval_a5 = bounded.evaluate_key_readonly(&table, 81);
    if let Ok(Some(pitch)) = eval_a5 {
        let expected_comp = -31.766_653_6 + 2.0 + 1.5 + 10.0;
        assert_approx(
            pitch.applied_compensation_cents,
            expected_comp,
            1e-6,
            "A5 综合补偿（主微调 + 八度拉伸 + 单键微调 + 窗口限幅）",
        );
        assert_approx(
            pitch.compensated_frequency_hz,
            880.0 * cents_to_frequency_ratio(expected_comp),
            1e-6,
            "A5 补偿后频率",
        );
    } else {
        assert!(false, "A5 求值应成功");
    }

    let lock_cfg = DriftCompensationConfig {
        policy: DriftCompensationPolicy::ReferenceAnchorLock,
        master_detune_cents: 0.0,
        octave_stretch_cents_per_octave: 0.0,
        thermal_drift_cents_per_minute: 0.0,
        per_key_calibration_cents: BTreeMap::new(),
        mpe_bend_range_semitones: 48.0,
    };
    let Ok(mut locker) = DriftCompensator::new(lock_cfg) else {
        assert!(false, "锚点锁定补偿器初始化失败");
        return;
    };
    assert!(locker.inject_comma_drift(-18.0).is_ok());
    if let Ok(Some(locked_a4)) = locker.evaluate_key(&table, 69) {
        assert_approx(
            locked_a4.compensated_frequency_hz,
            440.0,
            1e-9,
            "锚点硬锁 A4",
        );
        assert_approx(
            locker.current_raw_drift_cents(),
            0.0,
            1e-9,
            "锚点硬锁后残余漂移归零",
        );
    } else {
        assert!(false, "锚点硬锁求值应成功");
    }
}

#[test]
fn test_mpe_14bit_pitch_bend_encoding_quantization_and_clipping() {
    let encoded_48 = encode_mpe_pitch_bend(50.0, 60, 48.0);
    assert!(encoded_48.is_ok(), "±48 半音 MPE 弯音编码应成功");
    if let Ok((base_note, bend_val, quant_err, clipped)) = encoded_48 {
        assert_eq!(base_note, 60);
        assert!(!clipped, "+50 音分不应在 ±48 半音范围下削波");
        assert!(bend_val > 8192);
        assert!(
            quant_err.abs() <= 0.6,
            "14-bit MPE 在 ±48 半音下量化误差应不超过 0.6 音分，当前 {:.4}",
            quant_err
        );
    }

    let encoded_clip = encode_mpe_pitch_bend(350.0, 60, 2.0);
    assert!(encoded_clip.is_ok(), "超范围弯音应返回削波标志而非崩溃");
    if let Ok((_, bend_val, _, clipped)) = encoded_clip {
        assert!(clipped, "+350 音分在 ±2 半音范围下应触发削波标记");
        assert_eq!(bend_val, 16383);
    }

    let invalid_range = encode_mpe_pitch_bend(0.0, 60, 0.0);
    assert!(matches!(
        invalid_range,
        Err(TuningSpecError::InvalidBendRange { .. })
    ));
}

#[test]
fn test_mts_three_byte_codec_roundtrip_sub_cent_precision_and_validation() {
    let probe_frequencies = [55.0, 261.625_565_3, 432.0, 440.0, 445.125, 1760.0, 4186.009];
    for hz in probe_frequencies {
        let encoded = encode_mts_three_byte(hz);
        assert!(encoded.is_ok(), "合法频率 {} Hz 应可编码为 MTS 三字节", hz);
        let Ok(bytes) = encoded else {
            continue;
        };
        assert!(bytes[0] <= 127 && bytes[1] <= 127 && bytes[2] <= 127);

        let decoded = decode_mts_three_byte(bytes);
        assert!(decoded.is_ok(), "MTS 三字节应可无损解码");
        if let Ok(reconstructed_hz) = decoded {
            let err_cents = 1200.0 * (reconstructed_hz / hz).log2();
            assert!(
                err_cents.abs() <= 0.01,
                "MTS 三字节往返误差应 <= 0.01 音分，频率 {} Hz 实际误差 {:.6} 音分",
                hz,
                err_cents
            );
        }
    }

    let invalid_mts = decode_mts_three_byte([69, 128, 0]);
    assert_eq!(
        invalid_mts,
        Err(TuningSpecError::InvalidMtsBytes {
            bytes: [69, 128, 0]
        })
    );
    if let Err(err) = invalid_mts {
        assert!(err.to_string().contains("高于 127"));
    }

    let a4_cents = frequency_to_12tet_cents(440.0);
    if let Ok(c) = a4_cents {
        assert_approx(c, 0.0, 1e-12, "A4=440Hz 相对自身 12-TET 音分");
    } else {
        assert!(false, "440Hz 转换音分应成功");
    }
}

#[test]
fn test_full_128_key_audit_report_determinism_and_nearest_frequency_lookup() {
    let Ok(scale) = SclScale::pythagorean_12_tone() else {
        assert!(false, "毕达哥拉斯十二音律构建失败");
        return;
    };
    let Ok(kbm) = KbmMapping::default_linear(60, 69, 440.0) else {
        assert!(false, "线性映射表构建失败");
        return;
    };
    let Ok(table) = CompiledTuningTable::compile(&scale, &kbm) else {
        assert!(false, "毕达哥拉斯音律表编译失败");
        return;
    };

    let Ok(compensator) = DriftCompensator::new(DriftCompensationConfig::default_mpe_48()) else {
        assert!(false, "默认 MPE 补偿器构建失败");
        return;
    };

    let report_a = compensator.audit_table(&table);
    let report_b = compensator.audit_table(&table);
    assert_eq!(
        report_a, report_b,
        "相同输入两次全键位审计报告应完全确定性一致"
    );
    assert_eq!(report_a.mapped_keys, 128);
    assert_eq!(report_a.unmapped_keys, 0);
    assert_eq!(report_a.clipped_mpe_keys, 0);
    assert!(report_a.max_abs_mts_quant_error_cents <= 6.0);
    for note in 1_u8..=127_u8 {
        if let Ok(Some(pitch)) = compensator.evaluate_key_readonly(&table, note) {
            assert!(
                pitch.mts_quantization_error_cents.abs() <= 0.01,
                "MIDI {} 键 MTS 三字节量化误差应 <= 0.01 音分，实际 {:.6}",
                note,
                pitch.mts_quantization_error_cents
            );
        } else {
            assert!(false, "MIDI {} 键应已映射", note);
        }
    }
    assert!(
        report_a
            .diagnostic_summary_zh
            .contains("毕达哥拉斯十二音律")
    );
    assert!(report_a.diagnostic_summary_zh.contains("已映射 128 键"));

    let nearest = table.nearest_midi_for_frequency(440.0);
    assert!(nearest.is_some(), "440Hz 应匹配到最近 MIDI 键");
    if let Some((note, err)) = nearest {
        assert_eq!(note, 69);
        assert_approx(err, 0.0, 1e-9, "440Hz 最近键误差");
    }

    if let Ok(key69) = table.key(69) {
        assert!(matches!(key69.state, MidiKeyMappingState::Mapped { .. }));
    } else {
        assert!(false, "查询 MIDI 69 键位不应失败");
    }
    assert!(table.unmapped_keys().is_empty());
}
