use super::*;

fn build_sample_specs() -> BTreeMap<String, ParamSpec> {
    let mut specs = BTreeMap::new();
    specs.insert(
        "gain".to_string(),
        ParamSpec {
            param_id: "gain".to_string(),
            display_name: "输入增益".to_string(),
            default_value: ParamValue::Normalized(0.5),
            min_integer: None,
            max_integer: None,
            allowed_choices: BTreeSet::new(),
            locked_in_factory: false,
        },
    );
    specs.insert(
        "oversample".to_string(),
        ParamSpec {
            param_id: "oversample".to_string(),
            display_name: "过采样倍率".to_string(),
            default_value: ParamValue::Integer(2),
            min_integer: Some(1),
            max_integer: Some(8),
            allowed_choices: BTreeSet::new(),
            locked_in_factory: false,
        },
    );
    specs.insert(
        "bypass".to_string(),
        ParamSpec {
            param_id: "bypass".to_string(),
            display_name: "旁通开关".to_string(),
            default_value: ParamValue::Toggle(false),
            min_integer: None,
            max_integer: None,
            allowed_choices: BTreeSet::new(),
            locked_in_factory: false,
        },
    );
    let mut modes = BTreeSet::new();
    modes.insert("warm".to_string());
    modes.insert("clean".to_string());
    modes.insert("vintage".to_string());
    specs.insert(
        "mode".to_string(),
        ParamSpec {
            param_id: "mode".to_string(),
            display_name: "音色模式".to_string(),
            default_value: ParamValue::Choice("clean".to_string()),
            min_integer: None,
            max_integer: None,
            allowed_choices: modes,
            locked_in_factory: false,
        },
    );
    specs.insert(
        "engine_arch".to_string(),
        ParamSpec {
            param_id: "engine_arch".to_string(),
            display_name: "引擎内核标识".to_string(),
            default_value: ParamValue::Choice("v2".to_string()),
            min_integer: None,
            max_integer: None,
            allowed_choices: BTreeSet::new(),
            locked_in_factory: true,
        },
    );
    specs
}

fn build_factory_v1() -> Result<FactoryPreset, OverlayError> {
    let mut tags = BTreeSet::new();
    tags.insert("vocal".to_string());
    tags.insert("factory".to_string());
    FactoryPreset::seal(
        "preset.eq.vocal_air".to_string(),
        "plugin.unbound.eq".to_string(),
        "人声空气感均衡".to_string(),
        "人声".to_string(),
        tags,
        1,
        1,
        build_sample_specs(),
        BTreeMap::new(),
    )
}

#[test]
fn factory_layer_is_sealed_and_rejects_direct_mutation() -> Result<(), OverlayError> {
    let factory = build_factory_v1()?;
    assert!(factory.is_sealed());
    assert!(factory.verify_seal());
    let mut registry = FactoryPresetRegistry::new();
    registry.register_factory_preset(factory.clone())?;
    let err = registry.try_mutate_factory_param(
        "preset.eq.vocal_air",
        "gain",
        ParamValue::Normalized(0.9),
    );
    assert!(matches!(
        err,
        Err(OverlayError::FactoryLayerImmutable { .. })
    ));
    let dup = registry.register_factory_preset(factory);
    assert!(matches!(
        dup,
        Err(OverlayError::DuplicateFactoryPreset { .. })
    ));
    Ok(())
}

#[test]
fn save_diff_overlay_and_resolve_with_session_layer() -> Result<(), OverlayError> {
    let factory = build_factory_v1()?;
    let mut registry = FactoryPresetRegistry::new();
    registry.register_factory_preset(factory.clone())?;

    let mut eff_params = factory.params.clone();
    eff_params.insert("gain".to_string(), ParamValue::Normalized(0.75));
    eff_params.insert("mode".to_string(), ParamValue::Choice("warm".to_string()));
    let mut eff_tags = factory.tags.clone();
    eff_tags.insert("favorite".to_string());
    eff_tags.remove("factory");

    let patch = registry.save_overlay_from_effective(
        "ovl.vocal_air.user1".to_string(),
        "preset.eq.vocal_air",
        &eff_params,
        &eff_tags,
        "调音师甲".to_string(),
        "暖声人声微调".to_string(),
        "提升空气感并切换暖声模式".to_string(),
    )?;
    assert_eq!(patch.ops.len(), 2);
    assert!(patch.verify_checksum().is_ok());
    assert_eq!(patch.added_tags.len(), 1);
    assert_eq!(patch.removed_tags.len(), 1);

    let view = registry.resolve_effective("preset.eq.vocal_air", None)?;
    assert_eq!(view.overlay_id.as_deref(), Some("ovl.vocal_air.user1"));
    assert_eq!(view.overridden_params.len(), 2);
    assert!(!view.is_dirty);
    assert!(view.tags.contains("favorite"));
    assert!(!view.tags.contains("factory"));

    let mut session = BTreeMap::new();
    session.insert("oversample".to_string(), ParamValue::Integer(4));
    let view_sess = registry.resolve_effective("preset.eq.vocal_air", Some(&session))?;
    assert!(view_sess.is_dirty);
    assert_eq!(view_sess.session_dirty_params.len(), 1);
    assert_eq!(
        view_sess.params.get("oversample"),
        Some(&ParamValue::Integer(4))
    );
    Ok(())
}

#[test]
fn empty_patch_and_locked_param_are_rejected() -> Result<(), OverlayError> {
    let factory = build_factory_v1()?;
    let empty = UserOverlayPatch::diff_from_effective(
        "ovl.empty".to_string(),
        &factory,
        &factory.params,
        &factory.tags,
        "调音师甲".to_string(),
        "无变化补丁".to_string(),
        String::new(),
    );
    assert!(matches!(empty, Err(OverlayError::EmptyPatch { .. })));

    let mut locked_edit = factory.params.clone();
    locked_edit.insert(
        "engine_arch".to_string(),
        ParamValue::Choice("v3".to_string()),
    );
    let locked_err = UserOverlayPatch::diff_from_effective(
        "ovl.locked".to_string(),
        &factory,
        &locked_edit,
        &factory.tags,
        "调音师甲".to_string(),
        "非法修改内核参数".to_string(),
        String::new(),
    );
    assert!(matches!(
        locked_err,
        Err(OverlayError::OverlayConflict { .. })
    ));
    Ok(())
}

#[test]
fn checksum_tamper_and_invalid_values_fail_validation() -> Result<(), OverlayError> {
    let factory = build_factory_v1()?;
    let mut eff = factory.params.clone();
    eff.insert("gain".to_string(), ParamValue::Normalized(0.8));
    let mut patch = UserOverlayPatch::diff_from_effective(
        "ovl.tamper".to_string(),
        &factory,
        &eff,
        &factory.tags,
        "调音师甲".to_string(),
        "测试篡改".to_string(),
        String::new(),
    )?;
    patch.checksum ^= 0x55;
    assert!(matches!(
        patch.validate_against(&factory),
        Err(OverlayError::ChecksumMismatch { .. })
    ));

    let mut bad_eff = factory.params.clone();
    bad_eff.insert("gain".to_string(), ParamValue::Normalized(1.5));
    let bad_err = UserOverlayPatch::diff_from_effective(
        "ovl.range".to_string(),
        &factory,
        &bad_eff,
        &factory.tags,
        "调音师甲".to_string(),
        "越界值".to_string(),
        String::new(),
    );
    assert!(matches!(
        bad_err,
        Err(OverlayError::InvalidParamValue { .. })
    ));

    let mut bad_int = factory.params.clone();
    bad_int.insert("oversample".to_string(), ParamValue::Integer(16));
    let bad_int_err = UserOverlayPatch::diff_from_effective(
        "ovl.int".to_string(),
        &factory,
        &bad_int,
        &factory.tags,
        "调音师甲".to_string(),
        "整数越界".to_string(),
        String::new(),
    );
    assert!(matches!(
        bad_int_err,
        Err(OverlayError::InvalidParamValue { .. })
    ));
    Ok(())
}

#[test]
fn revert_param_reset_and_rollback_history() -> Result<(), OverlayError> {
    let factory = build_factory_v1()?;
    let mut registry = FactoryPresetRegistry::new();
    registry.register_factory_preset(factory.clone())?;

    let mut eff1 = factory.params.clone();
    eff1.insert("gain".to_string(), ParamValue::Normalized(0.7));
    registry.save_overlay_from_effective(
        "ovl.hist".to_string(),
        "preset.eq.vocal_air",
        &eff1,
        &factory.tags,
        "调音师甲".to_string(),
        "第一次调整".to_string(),
        String::new(),
    )?;

    let mut eff2 = factory.params.clone();
    eff2.insert("gain".to_string(), ParamValue::Normalized(0.9));
    eff2.insert("bypass".to_string(), ParamValue::Toggle(true));
    registry.save_overlay_from_effective(
        "ovl.hist".to_string(),
        "preset.eq.vocal_air",
        &eff2,
        &factory.tags,
        "调音师甲".to_string(),
        "第二次调整".to_string(),
        String::new(),
    )?;

    assert_eq!(registry.history_of("ovl.hist").len(), 2);
    let reverted = registry.revert_param_to_factory("preset.eq.vocal_air", "bypass")?;
    assert!(reverted);
    let after_revert = registry.resolve_effective("preset.eq.vocal_air", None)?;
    assert_eq!(
        after_revert.params.get("bypass"),
        Some(&ParamValue::Toggle(false))
    );

    let restored = registry.rollback_overlay("ovl.hist", 0)?;
    assert_eq!(restored.label, "第一次调整");
    let after_rollback = registry.resolve_effective("preset.eq.vocal_air", None)?;
    assert_eq!(
        after_rollback.params.get("gain"),
        Some(&ParamValue::Normalized(0.7))
    );

    let oob = registry.rollback_overlay("ovl.hist", 99);
    assert!(matches!(oob, Err(OverlayError::RollbackOutOfBounds { .. })));

    assert!(registry.reset_preset_to_factory("preset.eq.vocal_air")?);
    let after_reset = registry.resolve_effective("preset.eq.vocal_air", None)?;
    assert_eq!(after_reset.overlay_id, None);
    assert_eq!(
        after_reset.params.get("gain"),
        Some(&ParamValue::Normalized(0.5))
    );
    Ok(())
}

#[test]
fn rebase_overlay_reports_kept_locked_unknown_and_redundant() -> Result<(), OverlayError> {
    let factory_v1 = build_factory_v1()?;
    let mut registry = FactoryPresetRegistry::new();
    registry.register_factory_preset(factory_v1.clone())?;

    let mut eff = factory_v1.params.clone();
    eff.insert("gain".to_string(), ParamValue::Normalized(0.8));
    eff.insert("oversample".to_string(), ParamValue::Integer(4));
    eff.insert("bypass".to_string(), ParamValue::Toggle(true));
    eff.insert(
        "mode".to_string(),
        ParamValue::Choice("vintage".to_string()),
    );
    registry.save_overlay_from_effective(
        "ovl.rebase".to_string(),
        "preset.eq.vocal_air",
        &eff,
        &factory_v1.tags,
        "调音师乙".to_string(),
        "待变基补丁".to_string(),
        String::new(),
    )?;

    let mut specs_v2 = BTreeMap::new();
    specs_v2.insert(
        "gain".to_string(),
        ParamSpec {
            param_id: "gain".to_string(),
            display_name: "输入增益".to_string(),
            default_value: ParamValue::Normalized(0.5),
            min_integer: None,
            max_integer: None,
            allowed_choices: BTreeSet::new(),
            locked_in_factory: false,
        },
    );
    specs_v2.insert(
        "oversample".to_string(),
        ParamSpec {
            param_id: "oversample".to_string(),
            display_name: "过采样倍率".to_string(),
            default_value: ParamValue::Integer(4),
            min_integer: Some(1),
            max_integer: Some(8),
            allowed_choices: BTreeSet::new(),
            locked_in_factory: false,
        },
    );
    specs_v2.insert(
        "bypass".to_string(),
        ParamSpec {
            param_id: "bypass".to_string(),
            display_name: "旁通开关".to_string(),
            default_value: ParamValue::Toggle(false),
            min_integer: None,
            max_integer: None,
            allowed_choices: BTreeSet::new(),
            locked_in_factory: true,
        },
    );
    let factory_v2 = FactoryPreset::seal(
        "preset.eq.vocal_air".to_string(),
        "plugin.unbound.eq".to_string(),
        "人声空气感均衡".to_string(),
        "人声".to_string(),
        factory_v1.tags.clone(),
        2,
        2,
        specs_v2,
        BTreeMap::new(),
    )?;
    registry.upgrade_factory_revision(factory_v2)?;

    let stale = registry.resolve_effective("preset.eq.vocal_air", None);
    assert!(matches!(
        stale,
        Err(OverlayError::BaseVersionMismatch { .. })
    ));

    let report = registry.rebase_overlay_to_latest_factory("ovl.rebase")?;
    assert_eq!(report.from_revision, 1);
    assert_eq!(report.to_revision, 2);
    assert!(report.kept_params.contains("gain"));
    assert!(report.dropped_redundant_params.contains("oversample"));
    assert!(report.dropped_locked_params.contains("bypass"));
    assert!(report.dropped_unknown_params.contains("mode"));

    let resolved = registry.resolve_effective("preset.eq.vocal_air", None)?;
    assert_eq!(resolved.base_revision, 2);
    assert_eq!(
        resolved.params.get("gain"),
        Some(&ParamValue::Normalized(0.8))
    );

    let audit = registry.audit_summary();
    assert_eq!(audit.factory_count, 1);
    assert_eq!(audit.overlay_count, 1);
    assert_eq!(audit.active_overlay_count, 1);
    assert_eq!(audit.total_overridden_params, 1);
    assert!(audit.sealed_integrity_ok);
    Ok(())
}
