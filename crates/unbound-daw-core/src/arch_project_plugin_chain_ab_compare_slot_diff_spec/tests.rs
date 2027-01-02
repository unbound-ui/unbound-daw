use super::*;
use core::f64::consts::PI;

fn sample_eq_node(id: &str, gain_db: f64, latency: u32) -> PluginNodeSnapshot {
    let mut node = PluginNodeSnapshot::new(id, "eq.parametric", "参数均衡器")
        .with_param(
            "low_shelf_db",
            PluginParamSnapshot::new(gain_db, -18.0, 18.0, "dB"),
        )
        .with_param(
            "high_cut_hz",
            PluginParamSnapshot::new(14_000.0, 1_000.0, 22_000.0, "Hz"),
        );
    node.latency_samples = latency;
    node.preset_hash = 0x1001;
    node
}

fn sample_comp_node(id: &str, threshold_db: f64, latency: u32) -> PluginNodeSnapshot {
    let mut node = PluginNodeSnapshot::new(id, "dyn.compressor", "总线压缩器")
        .with_param(
            "threshold_db",
            PluginParamSnapshot::new(threshold_db, -48.0, 0.0, "dB"),
        )
        .with_param("ratio", PluginParamSnapshot::new(4.0, 1.0, 20.0, ":1"));
    node.latency_samples = latency;
    node.preset_hash = 0x2002;
    node
}

#[test]
fn slot_enum_helpers_and_display() {
    let all = CompareSlot::all();
    assert_eq!(all.len(), 4);
    assert_eq!(CompareSlot::A.index(), 0);
    assert_eq!(CompareSlot::B.index(), 1);
    assert_eq!(CompareSlot::C.index(), 2);
    assert_eq!(CompareSlot::D.index(), 3);
    assert_eq!(CompareSlot::A.next_cycle(), CompareSlot::B);
    assert_eq!(CompareSlot::B.next_cycle(), CompareSlot::C);
    assert_eq!(CompareSlot::C.next_cycle(), CompareSlot::D);
    assert_eq!(CompareSlot::D.next_cycle(), CompareSlot::A);
    assert_eq!(format!("{}", CompareSlot::C), "C");
}

#[test]
fn abcd_slot_copy_broadcast_swap_lock_and_clear() {
    let mut bank = PluginChainCompareBank::new(CompareSlot::A);
    assert_eq!(bank.active_slot(), CompareSlot::A);
    assert!(bank.active_snapshot().is_none());

    let mut snap_a = PluginChainSnapshot::new(
        "母带方案 A",
        vec![
            sample_eq_node("eq1", 2.0, 64),
            sample_comp_node("comp1", -12.0, 128),
        ],
    );
    snap_a.loudness = Some(SlotLoudnessProfile::new(-14.0, -13.5, -1.2));
    snap_a.tags.insert("master".to_owned());

    let rev_a = match bank.save_snapshot(CompareSlot::A, snap_a) {
        Ok(rev) => rev,
        Err(err) => {
            assert!(false, "保存槽位 A 失败：{}", err);
            return;
        }
    };
    assert_eq!(rev_a, 1);
    assert_eq!(bank.populated_slots().len(), 1);
    if let Some(active) = bank.active_snapshot() {
        assert_eq!(active.active_plugin_count(), 2);
    } else {
        assert!(false, "槽位 A 应存在");
    }

    let rev_b = match bank.copy_slot(
        CompareSlot::A,
        CompareSlot::B,
        Some("母带方案 B".to_owned()),
    ) {
        Ok(rev) => rev,
        Err(err) => {
            assert!(false, "复制槽位 A 到 B 失败：{}", err);
            return;
        }
    };
    assert_eq!(rev_b, 2);
    if let Some(sb) = bank.snapshot(CompareSlot::B) {
        assert_eq!(sb.snapshot_name, "母带方案 B");
        assert_eq!(sb.revision, 2);
    } else {
        assert!(false, "槽位 B 应存在");
    }

    bank.set_locked(CompareSlot::B, true);
    assert!(bank.is_locked(CompareSlot::B));
    let locked_err = bank.clear_slot(CompareSlot::B);
    assert!(matches!(
        locked_err,
        Err(SlotCompareError::LockedSlot(CompareSlot::B))
    ));

    let copied_slots = match bank.copy_active_to_all_unlocked() {
        Ok(set) => set,
        Err(err) => {
            assert!(false, "广播复制失败：{}", err);
            return;
        }
    };
    assert!(copied_slots.contains(&CompareSlot::C));
    assert!(copied_slots.contains(&CompareSlot::D));
    assert!(!copied_slots.contains(&CompareSlot::B));

    bank.set_locked(CompareSlot::B, false);
    assert!(bank.swap_slots(CompareSlot::B, CompareSlot::C).is_ok());
    if let Some(sc) = bank.snapshot(CompareSlot::C) {
        assert_eq!(sc.snapshot_name, "母带方案 B");
    } else {
        assert!(false, "交换后槽位 C 应存在");
    }

    let removed = match bank.clear_slot(CompareSlot::D) {
        Ok(flag) => flag,
        Err(err) => {
            assert!(false, "清空槽位 D 失败：{}", err);
            return;
        }
    };
    assert!(removed);
    assert!(bank.snapshot(CompareSlot::D).is_none());
}

#[test]
fn structured_per_parameter_and_chain_diff() {
    let mut bank = PluginChainCompareBank::new(CompareSlot::A);

    let mut snap_a = PluginChainSnapshot::new(
        "方案 A",
        vec![
            sample_eq_node("eq1", 1.5, 64),
            sample_comp_node("comp1", -14.0, 128),
            PluginNodeSnapshot::new("lim1", "dyn.limiter", "砖墙限制器"),
        ],
    );
    snap_a.loudness = Some(SlotLoudnessProfile::new(-14.0, -13.0, -1.0));

    let mut comp_b = sample_comp_node("comp1", -10.0, 128);
    comp_b.bypassed = true;
    comp_b.wet_dry_mix = 0.75;
    comp_b.preset_hash = 0x9999;
    comp_b.params.remove("ratio");
    comp_b.params.insert(
        "knee_db".to_owned(),
        PluginParamSnapshot::new(6.0, 0.0, 24.0, "dB"),
    );

    let eq_b = sample_eq_node("eq1", 1.5, 64);
    let mut sat_b = PluginNodeSnapshot::new("sat1", "fx.saturator", "磁带饱和")
        .with_param("drive", PluginParamSnapshot::new(0.45, 0.0, 1.0, ""));
    sat_b.latency_samples = 32;

    let mut snap_b = PluginChainSnapshot::new("方案 B", vec![comp_b, eq_b, sat_b]);
    snap_b.loudness = Some(SlotLoudnessProfile::new(-11.5, -11.0, -0.4));

    assert!(bank.save_snapshot(CompareSlot::A, snap_a).is_ok());
    assert!(bank.save_snapshot(CompareSlot::B, snap_b).is_ok());

    let diff_cfg = DiffConfig {
        include_unchanged_plugins: true,
        ..DiffConfig::default()
    };
    let diff = match bank.diff_slots(CompareSlot::A, CompareSlot::B, &diff_cfg) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "比对失败：{}", err);
            return;
        }
    };

    assert!(!diff.summary.is_identical());
    assert_eq!(diff.summary.total_plugins_compared, 4);
    assert_eq!(diff.summary.added_plugins, 1);
    assert_eq!(diff.summary.removed_plugins, 1);
    assert_eq!(diff.summary.modified_plugins, 2);
    assert_eq!(diff.summary.reordered_plugins, 2);
    assert_eq!(diff.summary.bypass_toggled_plugins, 1);
    assert_eq!(diff.summary.added_params, 2);
    assert_eq!(diff.summary.removed_params, 1);
    assert_eq!(diff.summary.modified_params, 1);
    assert!((diff.summary.max_abs_param_delta - 4.0).abs() < 1e-9);
    assert_eq!(diff.summary.baseline_latency_samples, 192);
    assert_eq!(diff.summary.candidate_latency_samples, 96);
    assert_eq!(diff.summary.latency_delta_samples, -96);
    assert_eq!(diff.summary.loudness_delta_lufs, Some(2.5));

    let changed_ids = diff.changed_plugin_ids();
    assert!(changed_ids.contains("comp1"));
    assert!(changed_ids.contains("eq1"));
    assert!(changed_ids.contains("lim1"));
    assert!(changed_ids.contains("sat1"));

    let changed_params = diff.changed_param_keys();
    assert!(changed_params.contains(&("comp1".to_owned(), "threshold_db".to_owned())));
    assert!(changed_params.contains(&("comp1".to_owned(), "knee_db".to_owned())));
    assert!(changed_params.contains(&("comp1".to_owned(), "ratio".to_owned())));
    assert!(changed_params.contains(&("sat1".to_owned(), "drive".to_owned())));

    let diff_same = match bank.diff_slots(CompareSlot::A, CompareSlot::A, &DiffConfig::default()) {
        Ok(d) => d,
        Err(err) => {
            assert!(false, "自比对失败：{}", err);
            return;
        }
    };
    assert!(diff_same.summary.is_identical());
    assert!(diff_same.plugin_diffs.is_empty());
}

#[test]
fn loudness_compensation_bounds_and_true_peak_guard() {
    let source = SlotLoudnessProfile::new(-14.0, -13.0, -1.5);
    let quieter_target = SlotLoudnessProfile::new(-20.0, -19.5, -5.0);

    let cfg = LoudnessMatchConfig::default();
    let comp = match compute_loudness_compensation(Some(&source), Some(&quieter_target), &cfg) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "响度补偿计算失败：{}", err);
            return;
        }
    };
    assert!((comp.raw_gain_db - 6.0).abs() < 1e-9);
    assert!((comp.applied_gain_db - 4.0).abs() < 1e-9);
    assert!(comp.limited_by_true_peak);
    assert!(!comp.clamped_by_bounds);
    assert_eq!(comp.projected_true_peak_dbtp, Some(-1.0));
    assert!((comp.linear_gain - db_to_linear(4.0)).abs() < 1e-9);

    let ref_cfg = LoudnessMatchConfig {
        mode: LoudnessMatchMode::MatchReferenceLufs(-9.0),
        max_boost_db: 8.0,
        max_cut_db: -12.0,
        true_peak_ceiling_dbtp: 0.0,
        use_short_term_lufs: true,
    };
    let clamped = match compute_loudness_compensation(None, Some(&quieter_target), &ref_cfg) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "参考响度补偿失败：{}", err);
            return;
        }
    };
    assert!((clamped.raw_gain_db - 10.5).abs() < 1e-9);
    assert!(clamped.clamped_by_bounds);
    assert!(clamped.limited_by_true_peak);
    assert!((clamped.applied_gain_db - 5.0).abs() < 1e-9);

    let disabled = LoudnessMatchConfig {
        mode: LoudnessMatchMode::Disabled,
        ..LoudnessMatchConfig::default()
    };
    let off = match compute_loudness_compensation(Some(&source), Some(&quieter_target), &disabled) {
        Ok(c) => c,
        Err(err) => {
            assert!(false, "关闭响度匹配失败：{}", err);
            return;
        }
    };
    assert!((off.applied_gain_db - 0.0).abs() < 1e-9);
    assert!((off.linear_gain - 1.0).abs() < 1e-9);
}

#[test]
fn latency_aligned_zero_pop_crossfade_rendering() {
    let mut bank = PluginChainCompareBank::new(CompareSlot::A);

    let mut snap_a = PluginChainSnapshot::new("低延迟链 A", vec![sample_eq_node("eq1", 0.0, 4)]);
    snap_a.loudness = Some(SlotLoudnessProfile::new(-14.0, -14.0, -2.0));

    let mut snap_b = PluginChainSnapshot::new(
        "高延迟链 B",
        vec![
            sample_eq_node("eq1", 0.0, 4),
            sample_comp_node("comp1", -12.0, 12),
        ],
    );
    snap_b.loudness = Some(SlotLoudnessProfile::new(-20.0, -20.0, -8.0));

    assert!(bank.save_snapshot(CompareSlot::A, snap_a).is_ok());
    assert!(bank.save_snapshot(CompareSlot::B, snap_b).is_ok());

    let switch_cfg = SwitchTransitionConfig {
        sample_rate_hz: 48_000,
        crossfade_duration_ms: 10.0,
        curve: CrossfadeCurve::RaisedCosine,
        latency_policy: BypassLatencyPolicy::PreservePdcWhenBypassed,
        loudness_match: LoudnessMatchConfig {
            mode: LoudnessMatchMode::MatchSourceSlot,
            max_boost_db: 12.0,
            max_cut_db: -18.0,
            true_peak_ceiling_dbtp: -0.5,
            use_short_term_lufs: false,
        },
    };

    let plan = match bank.switch_to_slot(CompareSlot::B, &switch_cfg) {
        Ok(p) => p,
        Err(err) => {
            assert!(false, "切换规划失败：{}", err);
            return;
        }
    };
    assert_eq!(bank.active_slot(), CompareSlot::B);
    assert_eq!(plan.source_latency_samples, 4);
    assert_eq!(plan.target_latency_samples, 16);
    assert_eq!(plan.latency_delta_samples, 12);
    assert_eq!(plan.source_alignment_delay_samples, 12);
    assert_eq!(plan.target_alignment_delay_samples, 0);
    assert_eq!(plan.aligned_total_latency_samples, 16);
    assert_eq!(plan.crossfade_samples, 480);
    assert!((plan.target_compensation.applied_gain_db - 6.0).abs() < 1e-9);

    let total_len = 640usize;
    let freq_hz = 440.0;
    let sr = 48_000.0;
    let mut source_in = Vec::with_capacity(total_len);
    let mut target_in = Vec::with_capacity(total_len);
    let target_attenuation = 1.0 / plan.target_compensation.linear_gain;

    for n in 0..total_len {
        let phase_src = 2.0 * PI * freq_hz * (n as f64) / sr;
        source_in.push(0.5 * phase_src.sin());

        let delayed_idx = n.saturating_sub(12);
        let val_tgt = if n < 12 {
            0.0
        } else {
            let phase_tgt = 2.0 * PI * freq_hz * (delayed_idx as f64) / sr;
            0.5 * target_attenuation * phase_tgt.sin()
        };
        target_in.push(val_tgt);
    }

    let mut renderer = ZeroPopSwitchRenderer::new(plan);
    assert!(!renderer.is_complete());
    assert_eq!(renderer.plan().to_slot, CompareSlot::B);

    let out_first = match renderer.process_mono_block(&source_in[..320], &target_in[..320]) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "渲染前半块失败：{}", err);
            return;
        }
    };
    assert!(!renderer.is_complete());
    assert!(renderer.progress_ratio() > 0.5 && renderer.progress_ratio() < 1.0);

    let out_second = match renderer.process_mono_block(&source_in[320..], &target_in[320..]) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "渲染后半块失败：{}", err);
            return;
        }
    };
    assert!(renderer.is_complete());
    assert!((renderer.progress_ratio() - 1.0).abs() < 1e-9);

    let mut full_out = out_first;
    full_out.extend_from_slice(&out_second);

    let max_step = max_adjacent_sample_delta(&full_out[16..]);
    let sine_step_bound = 0.5 * (2.0 * PI * freq_hz / sr) + 1e-3;
    assert!(
        max_step <= sine_step_bound,
        "检测到潜在爆音跳变：max_step={} > {}",
        max_step,
        sine_step_bound
    );
}

#[test]
fn crossfade_curves_endpoints_and_energy() {
    let base_plan = ZeroPopSwitchPlan {
        from_slot: CompareSlot::A,
        to_slot: CompareSlot::B,
        sample_rate_hz: 48_000,
        source_latency_samples: 0,
        target_latency_samples: 0,
        latency_delta_samples: 0,
        source_alignment_delay_samples: 0,
        target_alignment_delay_samples: 0,
        aligned_total_latency_samples: 0,
        crossfade_samples: 101,
        curve: CrossfadeCurve::EqualPower,
        source_gain_linear: 1.0,
        target_compensation: LoudnessCompensation {
            raw_gain_db: 0.0,
            applied_gain_db: 0.0,
            linear_gain: 1.0,
            clamped_by_bounds: false,
            limited_by_true_peak: false,
            projected_true_peak_dbtp: None,
        },
    };

    for curve in [
        CrossfadeCurve::EqualPower,
        CrossfadeCurve::Linear,
        CrossfadeCurve::RaisedCosine,
    ] {
        let mut p = base_plan;
        p.curve = curve;
        let (s0, t0) = p.evaluate_weights(0);
        let (s_end, t_end) = p.evaluate_weights(100);
        assert!((s0 - 1.0).abs() < 1e-12);
        assert!(t0.abs() < 1e-12);
        assert!(s_end.abs() < 1e-12);
        assert!((t_end - 1.0).abs() < 1e-12);

        let (sm, tm) = p.evaluate_weights(50);
        if curve == CrossfadeCurve::EqualPower {
            assert!(((sm * sm) + (tm * tm) - 1.0).abs() < 1e-12);
        } else {
            assert!((sm + tm - 1.0).abs() < 1e-12);
        }
    }
}

#[test]
fn validation_and_chinese_error_messages() {
    let mut bank = PluginChainCompareBank::new(CompareSlot::A);

    let err_empty = bank.copy_slot(CompareSlot::A, CompareSlot::B, None);
    assert!(matches!(
        err_empty,
        Err(SlotCompareError::EmptySlot(CompareSlot::A))
    ));
    if let Err(e) = err_empty {
        assert!(e.to_string().contains("尚未保存快照"));
    }

    let err_same = bank.copy_slot(CompareSlot::A, CompareSlot::A, None);
    assert!(matches!(
        err_same,
        Err(SlotCompareError::SameSlotOperation(CompareSlot::A))
    ));
    if let Err(e) = err_same {
        assert!(e.to_string().contains("无需执行该操作"));
    }

    let bad_id =
        PluginChainSnapshot::new("坏插件", vec![PluginNodeSnapshot::new("   ", "eq", "空")]);
    if let Err(e) = bank.save_snapshot(CompareSlot::A, bad_id) {
        assert!(matches!(e, SlotCompareError::InvalidPluginId));
        assert!(e.to_string().contains("不能为空白"));
    } else {
        assert!(false, "空白插件 ID 应报错");
    }

    let dup = PluginChainSnapshot::new(
        "重复插件",
        vec![sample_eq_node("dup", 0.0, 0), sample_eq_node("dup", 1.0, 0)],
    );
    if let Err(e) = bank.save_snapshot(CompareSlot::A, dup) {
        assert!(matches!(e, SlotCompareError::DuplicatePluginId(_)));
        assert!(e.to_string().contains("重复的插件实例标识"));
    } else {
        assert!(false, "重复插件 ID 应报错");
    }

    let bad_param_name = PluginChainSnapshot::new(
        "空参数名",
        vec![
            PluginNodeSnapshot::new("p1", "eq", "EQ")
                .with_param("  ", PluginParamSnapshot::new(0.0, 0.0, 1.0, "")),
        ],
    );
    if let Err(e) = bank.save_snapshot(CompareSlot::A, bad_param_name) {
        assert!(matches!(e, SlotCompareError::InvalidParamName(_)));
        assert!(e.to_string().contains("空白参数名称"));
    } else {
        assert!(false, "空白参数名应报错");
    }

    let bad_range = PluginChainSnapshot::new(
        "非法范围",
        vec![
            PluginNodeSnapshot::new("p1", "eq", "EQ")
                .with_param("gain", PluginParamSnapshot::new(0.0, 10.0, -10.0, "dB")),
        ],
    );
    if let Err(e) = bank.save_snapshot(CompareSlot::A, bad_range) {
        assert!(matches!(e, SlotCompareError::InvalidParamRange { .. }));
        assert!(e.to_string().contains("取值范围非法"));
    } else {
        assert!(false, "非法参数范围应报错");
    }

    let bad_nan = PluginChainSnapshot::new(
        "非有限值",
        vec![
            PluginNodeSnapshot::new("p1", "eq", "EQ")
                .with_param("gain", PluginParamSnapshot::new(f64::NAN, 0.0, 1.0, "dB")),
        ],
    );
    if let Err(e) = bank.save_snapshot(CompareSlot::A, bad_nan) {
        assert!(matches!(e, SlotCompareError::NonFiniteValue { .. }));
        assert!(e.to_string().contains("非有限数值"));
    } else {
        assert!(false, "NaN 应报错");
    }

    let mut bad_mix_node = PluginNodeSnapshot::new("p1", "eq", "EQ");
    bad_mix_node.wet_dry_mix = 1.5;
    let bad_mix = PluginChainSnapshot::new("干湿比越界", vec![bad_mix_node]);
    if let Err(e) = bank.save_snapshot(CompareSlot::A, bad_mix) {
        assert!(matches!(e, SlotCompareError::InvalidWetDryMix { .. }));
        assert!(e.to_string().contains("干湿比"));
    } else {
        assert!(false, "干湿比越界应报错");
    }

    let bad_sr = SwitchTransitionConfig {
        sample_rate_hz: 1_000,
        ..SwitchTransitionConfig::default()
    };
    if let Err(e) = bad_sr.validate() {
        assert!(matches!(e, SlotCompareError::InvalidSampleRate(1_000)));
        assert!(e.to_string().contains("采样率"));
    } else {
        assert!(false, "非法采样率应报错");
    }

    let bad_fade = SwitchTransitionConfig {
        crossfade_duration_ms: 0.2,
        ..SwitchTransitionConfig::default()
    };
    if let Err(e) = bad_fade.validate() {
        assert!(matches!(e, SlotCompareError::InvalidCrossfadeDurationMs(_)));
        assert!(e.to_string().contains("交叉淡化时长"));
    } else {
        assert!(false, "非法淡化时长应报错");
    }

    let bad_bounds = LoudnessMatchConfig {
        max_cut_db: 6.0,
        max_boost_db: 2.0,
        ..LoudnessMatchConfig::default()
    };
    if let Err(e) = bad_bounds.validate() {
        assert!(matches!(e, SlotCompareError::InvalidLoudnessBounds { .. }));
        assert!(e.to_string().contains("响度补偿增益范围非法"));
    } else {
        assert!(false, "非法增益范围应报错");
    }

    let bad_eps = DiffConfig {
        param_epsilon: -0.1,
        ..DiffConfig::default()
    };
    if let Err(e) = bad_eps.validate() {
        assert!(matches!(e, SlotCompareError::InvalidTolerance(_)));
        assert!(e.to_string().contains("容差"));
    } else {
        assert!(false, "负容差应报错");
    }

    let dummy_plan = ZeroPopSwitchPlan {
        from_slot: CompareSlot::A,
        to_slot: CompareSlot::B,
        sample_rate_hz: 48_000,
        source_latency_samples: 8,
        target_latency_samples: 4,
        latency_delta_samples: -4,
        source_alignment_delay_samples: 0,
        target_alignment_delay_samples: 4,
        aligned_total_latency_samples: 8,
        crossfade_samples: 16,
        curve: CrossfadeCurve::Linear,
        source_gain_linear: 1.0,
        target_compensation: LoudnessCompensation {
            raw_gain_db: 0.0,
            applied_gain_db: 0.0,
            linear_gain: 1.0,
            clamped_by_bounds: false,
            limited_by_true_peak: false,
            projected_true_peak_dbtp: None,
        },
    };
    let mut renderer = ZeroPopSwitchRenderer::new(dummy_plan);
    if let Err(e) = renderer.process_mono_block(&[0.1, 0.2], &[0.1]) {
        assert!(matches!(
            e,
            SlotCompareError::InvalidBlockLength {
                source_len: 2,
                target_len: 1
            }
        ));
        assert!(e.to_string().contains("长度不一致"));
    } else {
        assert!(false, "音频块长度不一致应报错");
    }

    if let Err(e) = renderer.process_mono_block(&[], &[]) {
        assert!(matches!(e, SlotCompareError::EmptyAudioBlock));
        assert!(e.to_string().contains("不能为空"));
    } else {
        assert!(false, "空音频块应报错");
    }
}
