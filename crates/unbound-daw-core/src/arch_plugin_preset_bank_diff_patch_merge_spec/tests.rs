use super::{
    AbCompareBank, AbSlotId, ConflictResolutionPolicy, MigrationAction, MigrationChain,
    MigrationRule, PluginSemVer, PresetDiffOp, PresetPatchError, PresetSnapshot, PresetValue,
    apply_preset_patch, compute_preset_diff, three_way_merge,
};

fn build_base_synth_preset() -> PresetSnapshot {
    PresetSnapshot::new(
        "preset_lead_01",
        "清亮主音合成器",
        "com.unbound.synth.poly",
        PluginSemVer::new(1, 0, 0),
    )
    .with_tag("主音")
    .with_tag("模拟")
    .with_param("osc1.waveform", PresetValue::EnumIndex(1))
    .with_param("osc1.detune_cents", PresetValue::Float(4.5))
    .with_param("filter.cutoff_hz", PresetValue::Float(2400.0))
    .with_param("filter.resonance", PresetValue::Float(0.35))
    .with_param("env.attack_ms", PresetValue::Int(12))
    .with_param("fx.chorus_enabled", PresetValue::Bool(true))
    .with_param("meta.author", PresetValue::Text(String::from("林风")))
}

#[test]
fn test_diff_and_reverse_patch_round_trip() -> Result<(), String> {
    let base = build_base_synth_preset();
    let mut target = base.clone();
    target.tags.remove("模拟");
    target.tags.insert(String::from("现代"));
    target
        .params
        .insert(String::from("filter.cutoff_hz"), PresetValue::Float(4800.0));
    target.params.remove("fx.chorus_enabled");
    target
        .params
        .insert(String::from("fx.delay_mix"), PresetValue::Float(0.25));

    let patch =
        compute_preset_diff(&base, &target, 1e-6).map_err(|e| format!("生成增量补丁失败：{e}"))?;
    if patch.is_empty() {
        return Err(String::from("预期补丁非空，实际为空"));
    }

    let forward =
        apply_preset_patch(&base, &patch, 1e-6).map_err(|e| format!("正向应用补丁失败：{e}"))?;
    if forward != target {
        return Err(String::from("正向应用补丁后的快照与目标快照不一致"));
    }

    let reverse = patch.invert();
    let restored = apply_preset_patch(&forward, &reverse, 1e-6)
        .map_err(|e| format!("逆向回滚补丁失败：{e}"))?;
    if restored != base {
        return Err(String::from("逆向回滚补丁后的快照未能还原为基准快照"));
    }
    if restored.fingerprint() != base.fingerprint() {
        return Err(String::from("逆向回滚后快照指纹与基准指纹不一致"));
    }
    Ok(())
}

#[test]
fn test_illegal_patch_rejection() -> Result<(), String> {
    let base = build_base_synth_preset();
    let mut target = base.clone();
    target
        .params
        .insert(String::from("filter.cutoff_hz"), PresetValue::Float(3200.0));
    let valid_patch =
        compute_preset_diff(&base, &target, 1e-6).map_err(|e| format!("构造补丁失败：{e}"))?;

    let mut bad_fp = valid_patch.clone();
    bad_fp.base_fingerprint ^= 0x55aa;
    match apply_preset_patch(&base, &bad_fp, 1e-6) {
        Err(PresetPatchError::FingerprintMismatch { .. }) => {}
        other => {
            return Err(format!("预期触发基准指纹不匹配错误，实际结果：{other:?}"));
        }
    }

    let mut bad_plugin = valid_patch.clone();
    bad_plugin.plugin_id = String::from("com.unbound.other");
    match apply_preset_patch(&base, &bad_plugin, 1e-6) {
        Err(PresetPatchError::PluginMismatch { .. }) => {}
        other => {
            return Err(format!("预期触发插件标识不匹配错误，实际结果：{other:?}"));
        }
    }

    let mut dup_add = valid_patch.clone();
    dup_add.ops = vec![PresetDiffOp::AddParam {
        path: String::from("filter.cutoff_hz"),
        value: PresetValue::Float(1000.0),
    }];
    match apply_preset_patch(&base, &dup_add, 1e-6) {
        Err(PresetPatchError::IllegalPatchOp(msg)) if msg.contains("无法新增已存在的参数") =>
            {}
        other => {
            return Err(format!("预期拒绝重复新增已存在参数，实际结果：{other:?}"));
        }
    }

    let mut bad_before = valid_patch.clone();
    bad_before.ops = vec![PresetDiffOp::UpdateParam {
        path: String::from("filter.cutoff_hz"),
        before: PresetValue::Float(999.0),
        after: PresetValue::Float(3200.0),
    }];
    match apply_preset_patch(&base, &bad_before, 1e-6) {
        Err(PresetPatchError::IllegalPatchOp(msg)) if msg.contains("前置值不匹配") => {}
        other => {
            return Err(format!("预期拒绝前置值不匹配的更新，实际结果：{other:?}"));
        }
    }

    match apply_preset_patch(&base, &valid_patch, -0.1) {
        Err(PresetPatchError::InvalidTolerance(_)) => {}
        other => {
            return Err(format!("预期拒绝负容差参数，实际结果：{other:?}"));
        }
    }

    let err_text = format!(
        "{}",
        PresetPatchError::VersionMismatch {
            expected: PluginSemVer::new(1, 0, 0),
            actual: PluginSemVer::new(2, 0, 0),
        }
    );
    if !err_text.contains("插件版本不匹配") {
        return Err(format!("错误文案必须为简体中文，实际为：{err_text}"));
    }
    Ok(())
}

#[test]
fn test_three_way_merge_without_conflicts() -> Result<(), String> {
    let base = build_base_synth_preset();

    let mut ours = base.clone();
    ours.params
        .insert(String::from("filter.cutoff_hz"), PresetValue::Float(3600.0));
    ours.params
        .insert(String::from("env.attack_ms"), PresetValue::Int(20));
    ours.tags.insert(String::from("舞台"));

    let mut theirs = base.clone();
    theirs
        .params
        .insert(String::from("filter.resonance"), PresetValue::Float(0.65));
    theirs
        .params
        .insert(String::from("env.attack_ms"), PresetValue::Int(20));
    theirs.tags.remove("模拟");

    let report = three_way_merge(&base, &ours, &theirs, ConflictResolutionPolicy::Ours, 1e-6)
        .map_err(|e| format!("无冲突三路合并失败：{e}"))?;

    if !report.conflicts.is_empty() {
        return Err(format!(
            "预期无冲突，实际产生 {} 项冲突",
            report.conflicts.len()
        ));
    }
    if report.auto_merged_count != 5 {
        return Err(format!(
            "预期自动合并计数为 5，实际为 {}",
            report.auto_merged_count
        ));
    }
    if report.merged.params.get("filter.cutoff_hz") != Some(&PresetValue::Float(3600.0)) {
        return Err(String::from("未保留己方修改的截止频率"));
    }
    if report.merged.params.get("filter.resonance") != Some(&PresetValue::Float(0.65)) {
        return Err(String::from("未保留他方修改的共振参数"));
    }
    if report.merged.params.get("env.attack_ms") != Some(&PresetValue::Int(20)) {
        return Err(String::from("未保留双方一致修改的起音时间"));
    }
    if !report.merged.tags.contains("舞台") || report.merged.tags.contains("模拟") {
        return Err(String::from("三路合并后的标签集合不符合预期"));
    }
    Ok(())
}

#[test]
fn test_three_way_merge_conflict_policies() -> Result<(), String> {
    let base = build_base_synth_preset();

    let mut ours = base.clone();
    ours.params
        .insert(String::from("filter.cutoff_hz"), PresetValue::Float(3000.0));
    ours.params
        .insert(String::from("env.attack_ms"), PresetValue::Int(20));
    ours.params.insert(
        String::from("meta.author"),
        PresetValue::Text(String::from("甲")),
    );

    let mut theirs = base.clone();
    theirs
        .params
        .insert(String::from("filter.cutoff_hz"), PresetValue::Float(5000.0));
    theirs
        .params
        .insert(String::from("env.attack_ms"), PresetValue::Int(40));
    theirs.params.insert(
        String::from("meta.author"),
        PresetValue::Text(String::from("乙")),
    );

    let rep_base = three_way_merge(&base, &ours, &theirs, ConflictResolutionPolicy::Base, 1e-6)
        .map_err(|e| format!("基准策略合并失败：{e}"))?;
    if rep_base.merged.params.get("filter.cutoff_hz") != Some(&PresetValue::Float(2400.0)) {
        return Err(String::from("基准优先策略未恢复基准截止频率"));
    }

    let rep_ours = three_way_merge(&base, &ours, &theirs, ConflictResolutionPolicy::Ours, 1e-6)
        .map_err(|e| format!("己方策略合并失败：{e}"))?;
    if rep_ours.merged.params.get("filter.cutoff_hz") != Some(&PresetValue::Float(3000.0)) {
        return Err(String::from("己方优先策略未采用己方截止频率"));
    }

    let rep_theirs = three_way_merge(
        &base,
        &ours,
        &theirs,
        ConflictResolutionPolicy::Theirs,
        1e-6,
    )
    .map_err(|e| format!("他方策略合并失败：{e}"))?;
    if rep_theirs.merged.params.get("filter.cutoff_hz") != Some(&PresetValue::Float(5000.0)) {
        return Err(String::from("他方优先策略未采用他方截止频率"));
    }

    let rep_avg = three_way_merge(
        &base,
        &ours,
        &theirs,
        ConflictResolutionPolicy::Average,
        1e-6,
    )
    .map_err(|e| format!("均值策略合并失败：{e}"))?;

    if rep_avg.conflicts.len() != 3 {
        return Err(format!(
            "预期记录 3 项冲突，实际记录 {} 项",
            rep_avg.conflicts.len()
        ));
    }
    if rep_avg.merged.params.get("filter.cutoff_hz") != Some(&PresetValue::Float(4000.0)) {
        return Err(String::from("均值策略未正确计算浮点截止频率中点 4000.0"));
    }
    if rep_avg.merged.params.get("env.attack_ms") != Some(&PresetValue::Int(30)) {
        return Err(String::from("均值策略未正确计算整数起音时间中点 30"));
    }
    if rep_avg.merged.params.get("meta.author") != Some(&PresetValue::Text(String::from("甲"))) {
        return Err(String::from("均值策略对文本冲突应回退采用己方值"));
    }
    if rep_avg.diagnostics.len() != 3 {
        return Err(String::from("预期每项冲突均输出简体中文诊断信息"));
    }
    Ok(())
}

#[test]
fn test_semver_migration_chain_rename_and_scale() -> Result<(), String> {
    let base = build_base_synth_preset();
    let mut chain = MigrationChain::new("com.unbound.synth.poly");

    chain
        .add_rule(MigrationRule {
            from_version: PluginSemVer::new(1, 0, 0),
            to_version: PluginSemVer::new(1, 2, 0),
            description: String::from("重命名共振参数并补齐驱动增益默认值"),
            actions: vec![
                MigrationAction::RenameParam {
                    from: String::from("filter.resonance"),
                    to: String::from("filter.q_factor"),
                },
                MigrationAction::AddDefaultParam {
                    path: String::from("filter.drive_db"),
                    default_value: PresetValue::Float(0.0),
                },
            ],
        })
        .map_err(|e| format!("注册第一段迁移规则失败：{e}"))?;

    chain
        .add_rule(MigrationRule {
            from_version: PluginSemVer::new(1, 2, 0),
            to_version: PluginSemVer::new(2, 0, 0),
            description: String::from("将 Q 值缩放到 1.0..10.0 并移除旧合唱开关"),
            actions: vec![
                MigrationAction::ScaleFloatParam {
                    path: String::from("filter.q_factor"),
                    factor: 10.0,
                    offset: 1.0,
                    min_clamp: Some(1.0),
                    max_clamp: Some(10.0),
                },
                MigrationAction::RemoveObsoleteParam {
                    path: String::from("fx.chorus_enabled"),
                },
            ],
        })
        .map_err(|e| format!("注册第二段迁移规则失败：{e}"))?;

    let report = chain
        .migrate(&base, PluginSemVer::new(2, 0, 0))
        .map_err(|e| format!("执行跨版本迁移链失败：{e}"))?;

    if report.migrated.plugin_version != PluginSemVer::new(2, 0, 0) {
        return Err(String::from("迁移后版本号未更新为 2.0.0"));
    }
    if report.applied_steps
        != vec![
            (PluginSemVer::new(1, 0, 0), PluginSemVer::new(1, 2, 0)),
            (PluginSemVer::new(1, 2, 0), PluginSemVer::new(2, 0, 0)),
        ]
    {
        return Err(String::from("迁移链执行步骤序列与预期不一致"));
    }
    if report.migrated.params.contains_key("filter.resonance") {
        return Err(String::from("旧参数名 filter.resonance 应已被移除"));
    }
    match report.migrated.params.get("filter.q_factor") {
        Some(PresetValue::Float(v)) if (*v - 4.5).abs() <= 1e-6 => {}
        other => {
            return Err(format!("缩放后的 Q 值预期为 4.5，实际为：{other:?}"));
        }
    }
    if report.migrated.params.get("filter.drive_db") != Some(&PresetValue::Float(0.0)) {
        return Err(String::from("未补齐默认参数 filter.drive_db"));
    }
    if report.migrated.params.contains_key("fx.chorus_enabled") {
        return Err(String::from("废弃参数 fx.chorus_enabled 未被移除"));
    }
    if report.diagnostics.is_empty() {
        return Err(String::from("迁移报告应包含简体中文诊断记录"));
    }
    Ok(())
}

#[test]
fn test_semver_migration_rejects_downgrade_and_broken_chain() -> Result<(), String> {
    let mut snap = build_base_synth_preset();
    snap.plugin_version = PluginSemVer::new(1, 5, 0);

    let mut chain = MigrationChain::new("com.unbound.synth.poly");
    match chain.add_rule(MigrationRule {
        from_version: PluginSemVer::new(2, 0, 0),
        to_version: PluginSemVer::new(1, 0, 0),
        description: String::from("非法降级规则"),
        actions: Vec::new(),
    }) {
        Err(PresetPatchError::InvalidMigrationRule(_)) => {}
        other => {
            return Err(format!("预期拒绝逆向迁移规则，实际结果：{other:?}"));
        }
    }

    match chain.add_rule(MigrationRule {
        from_version: PluginSemVer::new(1, 5, 0),
        to_version: PluginSemVer::new(2, 0, 0),
        description: String::from("非法钳位边界"),
        actions: vec![MigrationAction::ScaleFloatParam {
            path: String::from("filter.cutoff_hz"),
            factor: 1.0,
            offset: 0.0,
            min_clamp: Some(100.0),
            max_clamp: Some(50.0),
        }],
    }) {
        Err(PresetPatchError::InvalidMigrationRule(_)) => {}
        other => {
            return Err(format!(
                "预期拒绝下界大于上界的缩放规则，实际结果：{other:?}"
            ));
        }
    }

    match chain.migrate(&snap, PluginSemVer::new(1, 0, 0)) {
        Err(PresetPatchError::MigrationPathNotFound { .. }) => {}
        other => {
            return Err(format!("预期拒绝跨版本降级请求，实际结果：{other:?}"));
        }
    }

    match chain.migrate(&snap, PluginSemVer::new(3, 0, 0)) {
        Err(PresetPatchError::MigrationPathNotFound { .. }) => {}
        other => {
            return Err(format!("预期拒绝不可达目标版本，实际结果：{other:?}"));
        }
    }

    let same_ver = chain
        .migrate(&snap, PluginSemVer::new(1, 5, 0))
        .map_err(|e| format!("同版本迁移应直接返回成功：{e}"))?;
    if !same_ver.applied_steps.is_empty() {
        return Err(String::from("同版本迁移不应执行任何步骤"));
    }
    Ok(())
}

#[test]
fn test_ab_compare_slots_and_undo_redo() -> Result<(), String> {
    let base = build_base_synth_preset();
    let mut bank =
        AbCompareBank::new(base.clone()).map_err(|e| format!("初始化 A/B 对比槽位失败：{e}"))?;

    if bank.active_slot() != AbSlotId::SlotA {
        return Err(String::from("初始激活槽位必须为槽位 A"));
    }

    let mut edited_a = base.clone();
    edited_a
        .params
        .insert(String::from("filter.cutoff_hz"), PresetValue::Float(6000.0));
    bank.update_active(edited_a.clone(), 1e-6)
        .map_err(|e| format!("更新槽位 A 失败：{e}"))?;

    if bank.undo_depth() != 1 || bank.redo_depth() != 0 {
        return Err(String::from("更新后撤销栈深度应为 1，重做栈深度应为 0"));
    }

    let diff_ab = bank
        .diff_a_to_b(1e-6)
        .map_err(|e| format!("计算 A/B 槽位差异失败：{e}"))?;
    if diff_ab.ops.len() != 1 {
        return Err(format!(
            "预期 A/B 槽位存在 1 项差异，实际为 {} 项",
            diff_ab.ops.len()
        ));
    }

    let undone = bank
        .undo_active(1e-6)
        .map_err(|e| format!("撤销槽位 A 修改失败：{e}"))?;
    if !undone || bank.active_snapshot() != &base {
        return Err(String::from("撤销后槽位 A 未还原到基准状态"));
    }

    let redone = bank
        .redo_active(1e-6)
        .map_err(|e| format!("重做槽位 A 修改失败：{e}"))?;
    if !redone || bank.active_snapshot() != &edited_a {
        return Err(String::from("重做后槽位 A 未恢复到编辑状态"));
    }

    bank.copy_active_to_other();
    if bank.slot_snapshot(AbSlotId::SlotB) != &edited_a {
        return Err(String::from("复制当前槽位到对侧槽位失败"));
    }

    let switched = bank.toggle_active();
    if switched != AbSlotId::SlotB {
        return Err(String::from("切换激活槽位后应为槽位 B"));
    }

    let mut edited_b = edited_a.clone();
    edited_b
        .params
        .insert(String::from("env.attack_ms"), PresetValue::Int(55));
    bank.update_active(edited_b.clone(), 1e-6)
        .map_err(|e| format!("更新槽位 B 失败：{e}"))?;

    bank.swap_slots();
    if bank.slot_snapshot(AbSlotId::SlotA) != &edited_b
        || bank.slot_snapshot(AbSlotId::SlotB) != &edited_a
    {
        return Err(String::from("交换 A/B 槽位后快照内容不符合预期"));
    }
    Ok(())
}

#[test]
fn test_snapshot_validation_and_subtree_query() -> Result<(), String> {
    let base = build_base_synth_preset();
    let filter_sub = base.subtree("filter");
    let keys: Vec<&String> = filter_sub.keys().collect();
    if keys != vec!["filter.cutoff_hz", "filter.resonance"] {
        return Err(format!("子树参数提取顺序不符合预期：{keys:?}"));
    }

    let bad_nan = base
        .clone()
        .with_param("filter.cutoff_hz", PresetValue::Float(f64::NAN));
    match bad_nan.validate() {
        Err(PresetPatchError::InvalidSnapshot(msg)) if msg.contains("非有限浮点值") => {}
        other => {
            return Err(format!("预期拒绝 NaN 浮点参数，实际结果：{other:?}"));
        }
    }

    let bad_path = base
        .clone()
        .with_param("filter..cutoff", PresetValue::Float(1000.0));
    match bad_path.validate() {
        Err(PresetPatchError::InvalidSnapshot(msg)) if msg.contains("参数路径格式非法") => {
        }
        other => {
            return Err(format!("预期拒绝非法参数路径，实际结果：{other:?}"));
        }
    }

    let empty_id = PresetSnapshot::new(
        "   ",
        "空标识预设",
        "com.unbound.synth.poly",
        PluginSemVer::new(1, 0, 0),
    );
    match empty_id.validate() {
        Err(PresetPatchError::InvalidSnapshot(msg)) if msg.contains("预设标识不能为空") => {
        }
        other => {
            return Err(format!("预期拒绝空白预设标识，实际结果：{other:?}"));
        }
    }
    Ok(())
}
