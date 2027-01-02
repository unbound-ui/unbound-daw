use super::*;

fn sample_slot(id: &str, index: u32, kind: MacroSlotKind, steps: u32) -> MacroSlotSpec {
    MacroSlotSpec {
        id: id.to_owned(),
        index,
        label: format!("宏旋钮 {index}"),
        group: "主控".to_owned(),
        kind,
        unit: "%".to_owned(),
        display_min: 0.0,
        display_max: 100.0,
        default_normalized: 0.5,
        step_count: steps,
        curve_exponent: 1.0,
        required_binding: false,
        allow_automation: true,
        allow_midi_learn: true,
    }
}

#[test]
fn register_bind_and_evaluate_linear_and_inverted() -> Result<(), String> {
    let policy = standard_template_policy();
    let mut manifest = TemplateMacroManifest::new("tpl_electronic", "电子编曲模板", 1)
        .map_err(|e| e.to_string())?;

    let slot = sample_slot("macro_cutoff", 0, MacroSlotKind::Continuous, 0);
    manifest
        .register_slot(slot, &policy)
        .map_err(|e| e.to_string())?;

    let t1 =
        TargetParamRef::new("trk_lead", "synth_01", "filter_cutoff").map_err(|e| e.to_string())?;
    let t2 =
        TargetParamRef::new("trk_lead", "synth_01", "filter_res").map_err(|e| e.to_string())?;

    manifest
        .bind_target(
            MacroBindingSpec {
                binding_id: "b_cutoff".to_owned(),
                slot_id: "macro_cutoff".to_owned(),
                target: t1,
                output_min: 100.0,
                output_max: 10100.0,
                curve: MappingCurve::Linear,
                curve_tension: 1.0,
                polarity: Polarity::Normal,
                enabled: true,
            },
            &policy,
        )
        .map_err(|e| e.to_string())?;

    manifest
        .bind_target(
            MacroBindingSpec {
                binding_id: "b_res".to_owned(),
                slot_id: "macro_cutoff".to_owned(),
                target: t2,
                output_min: 0.0,
                output_max: 1.0,
                curve: MappingCurve::Linear,
                curve_tension: 1.0,
                polarity: Polarity::Inverted,
                enabled: true,
            },
            &policy,
        )
        .map_err(|e| e.to_string())?;

    manifest
        .set_slot_normalized("macro_cutoff", 0.25)
        .map_err(|e| e.to_string())?;
    let evals = manifest
        .evaluate_slot_targets("macro_cutoff")
        .map_err(|e| e.to_string())?;
    if evals.len() != 2 {
        return Err("绑定数量不正确".to_owned());
    }
    if (evals[0].output_value - 2600.0).abs() > 1e-6 {
        return Err(format!("正向映射值偏差：{}", evals[0].output_value));
    }
    if (evals[1].output_value - 0.75).abs() > 1e-6 {
        return Err(format!("反向映射值偏差：{}", evals[1].output_value));
    }
    Ok(())
}

#[test]
fn stepped_toggle_and_selector_quantization() -> Result<(), String> {
    let policy = standard_template_policy();
    let mut manifest =
        TemplateMacroManifest::new("tpl_drums", "鼓组模板", 1).map_err(|e| e.to_string())?;

    manifest
        .register_slot(
            sample_slot("macro_steps", 0, MacroSlotKind::Stepped, 5),
            &policy,
        )
        .map_err(|e| e.to_string())?;
    manifest
        .register_slot(
            sample_slot("macro_mute", 1, MacroSlotKind::Toggle, 2),
            &policy,
        )
        .map_err(|e| e.to_string())?;

    let q_step = manifest
        .set_slot_normalized("macro_steps", 0.61)
        .map_err(|e| e.to_string())?;
    if (q_step - 0.5).abs() > 1e-6 {
        return Err(format!("步进量化失败：{q_step}"));
    }

    let q_toggle_off = manifest
        .set_slot_normalized("macro_mute", 0.49)
        .map_err(|e| e.to_string())?;
    let q_toggle_on = manifest
        .set_slot_normalized("macro_mute", 0.50)
        .map_err(|e| e.to_string())?;
    if q_toggle_off != 0.0 || q_toggle_on != 1.0 {
        return Err("开关量化失败".to_owned());
    }
    Ok(())
}

#[test]
fn reject_shared_target_in_standard_and_allow_in_live() -> Result<(), String> {
    let std_policy = standard_template_policy();
    let mut std_manifest =
        TemplateMacroManifest::new("tpl_std", "标准模板", 1).map_err(|e| e.to_string())?;
    std_manifest
        .register_slot(
            sample_slot("m0", 0, MacroSlotKind::Continuous, 0),
            &std_policy,
        )
        .map_err(|e| e.to_string())?;
    std_manifest
        .register_slot(
            sample_slot("m1", 1, MacroSlotKind::Continuous, 0),
            &std_policy,
        )
        .map_err(|e| e.to_string())?;

    let shared_target =
        TargetParamRef::new("trk_bus", "reverb_01", "mix").map_err(|e| e.to_string())?;
    std_manifest
        .bind_target(
            MacroBindingSpec {
                binding_id: "b0".to_owned(),
                slot_id: "m0".to_owned(),
                target: shared_target.clone(),
                output_min: 0.0,
                output_max: 1.0,
                curve: MappingCurve::Linear,
                curve_tension: 1.0,
                polarity: Polarity::Normal,
                enabled: true,
            },
            &std_policy,
        )
        .map_err(|e| e.to_string())?;

    let conflict = std_manifest.bind_target(
        MacroBindingSpec {
            binding_id: "b1".to_owned(),
            slot_id: "m1".to_owned(),
            target: shared_target.clone(),
            output_min: 0.0,
            output_max: 1.0,
            curve: MappingCurve::Linear,
            curve_tension: 1.0,
            polarity: Polarity::Normal,
            enabled: true,
        },
        &std_policy,
    );
    match conflict {
        Err(MacroBindError::TargetAlreadyBound { .. }) => {}
        other => return Err(format!("预期共享目标冲突错误，实际：{other:?}")),
    }

    let live_policy = live_performance_policy();
    std_manifest
        .bind_target(
            MacroBindingSpec {
                binding_id: "b1".to_owned(),
                slot_id: "m1".to_owned(),
                target: shared_target,
                output_min: 0.0,
                output_max: 0.5,
                curve: MappingCurve::SCurve,
                curve_tension: 1.0,
                polarity: Polarity::Normal,
                enabled: true,
            },
            &live_policy,
        )
        .map_err(|e| e.to_string())?;

    let report = std_manifest.validate_manifest(&live_policy);
    if !report.passed || report.shared_target_count != 1 {
        return Err("现场策略下共享目标审计结果异常".to_owned());
    }
    Ok(())
}

#[test]
fn strict_mastering_audit_checks_indices_and_required_bindings() -> Result<(), String> {
    let policy = strict_mastering_policy();
    let mut manifest =
        TemplateMacroManifest::new("tpl_master", "母带模板", 2).map_err(|e| e.to_string())?;
    manifest
        .register_slot(
            sample_slot("m_gain", 0, MacroSlotKind::Continuous, 0),
            &policy,
        )
        .map_err(|e| e.to_string())?;
    manifest
        .register_slot(
            sample_slot("m_width", 2, MacroSlotKind::Bipolar, 0),
            &policy,
        )
        .map_err(|e| e.to_string())?;

    let report = manifest.validate_manifest(&policy);
    if report.passed {
        return Err("预期严格母带审计失败".to_owned());
    }
    if report.unbound_slot_count != 2 || report.error_count < 3 {
        return Err("审计错误计数不符合预期".to_owned());
    }
    Ok(())
}

#[test]
fn curves_are_bounded_and_monotonic_at_endpoints() -> Result<(), String> {
    let curves = [
        MappingCurve::Linear,
        MappingCurve::Logarithmic,
        MappingCurve::Exponential,
        MappingCurve::SCurve,
        MappingCurve::StepQuantized,
    ];
    for curve in curves {
        let low = apply_mapping_curve(0.0, curve, 2.0);
        let mid = apply_mapping_curve(0.5, curve, 2.0);
        let high = apply_mapping_curve(1.0, curve, 2.0);
        if low.abs() > 1e-6 || (high - 1.0).abs() > 1e-6 || !mid.is_finite() {
            return Err(format!("曲线 {curve:?} 端点异常：{low}, {mid}, {high}"));
        }
    }
    Ok(())
}

#[test]
fn fingerprint_and_diff_detect_changes_deterministically() -> Result<(), String> {
    let policy = standard_template_policy();
    let mut m1 =
        TemplateMacroManifest::new("tpl_diff", "差异对比模板", 1).map_err(|e| e.to_string())?;
    m1.register_slot(sample_slot("m0", 0, MacroSlotKind::Continuous, 0), &policy)
        .map_err(|e| e.to_string())?;
    let fp1 = m1.compute_fingerprint();
    let mut m2 = m1.clone();
    if !m2.verify_fingerprint(fp1) {
        return Err("克隆清单指纹不一致".to_owned());
    }
    m2.set_slot_normalized("m0", 0.8)
        .map_err(|e| e.to_string())?;
    m2.register_slot(sample_slot("m1", 1, MacroSlotKind::Toggle, 2), &policy)
        .map_err(|e| e.to_string())?;
    if m2.verify_fingerprint(fp1) {
        return Err("变更后指纹未更新".to_owned());
    }
    let diff = m1.diff_manifests(&m2);
    if diff.added_slots != vec!["m1".to_owned()] || diff.changed_values != vec!["m0".to_owned()] {
        return Err("差异报告内容不符合预期".to_owned());
    }
    let removed = m2.remove_slot("m0").map_err(|e| e.to_string())?;
    if !removed.is_empty() || m2.slot_count() != 1 {
        return Err("移除槽位结果异常".to_owned());
    }
    Ok(())
}

#[test]
fn chinese_error_messages_are_non_empty_and_localized() -> Result<(), String> {
    let err = TemplateMacroManifest::new("非法 ID", "模板", 1);
    match err {
        Err(e) => {
            let msg = e.to_string();
            if !msg.contains("工程模板标识无效") {
                return Err(format!("错误信息未中文化：{msg}"));
            }
        }
        Ok(_) => return Err("预期无效模板 ID 被拒绝".to_owned()),
    }
    let bad_target = TargetParamRef::new("", "plug", "param");
    match bad_target {
        Err(e) => {
            let msg = e.to_string();
            if !msg.contains("轨道标签") {
                return Err(format!("目标端点错误信息未中文化：{msg}"));
            }
        }
        Ok(_) => return Err("预期空轨道标签被拒绝".to_owned()),
    }
    Ok(())
}
