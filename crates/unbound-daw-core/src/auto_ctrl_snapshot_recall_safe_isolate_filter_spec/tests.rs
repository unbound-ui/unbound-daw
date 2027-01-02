use super::{
    AuditCode, AuditSeverity, ChannelDescriptor, ChannelKind, DiffAction, DomainRuleSet,
    FilterMatrix, FilterSpecError, IsolationRule, MatrixConfig, MergePolicy, MixerSnapshot,
    ParameterAddress, ParameterDomain, ParameterValue, PreviewOptions, RecallSafeMask,
    ResolutionSource, ScopeSelector, SnapshotFilterOverride, apply_if_audit_passes,
    apply_recall_with_filter, audit_recall_scope, preview_recall_diff,
};

fn build_channel(
    id: &str,
    name: &str,
    kind: ChannelKind,
    tags: &[&str],
) -> Result<ChannelDescriptor, FilterSpecError> {
    let mut ch = ChannelDescriptor::new(id, name, kind)?;
    for tag in tags {
        ch.add_group_tag(*tag)?;
    }
    Ok(ch)
}

fn addr(
    channel_id: &str,
    domain: ParameterDomain,
    slot: Option<u8>,
    name: &str,
) -> Result<ParameterAddress, FilterSpecError> {
    ParameterAddress::new(channel_id, domain, slot, name)
}

#[test]
fn mask_domain_and_slot_operations() -> Result<(), FilterSpecError> {
    let mut mask = RecallSafeMask::empty();
    assert_eq!(mask.bits(), 0);
    assert!(!mask.is_domain_isolated(ParameterDomain::Fader));

    mask.set_domain(ParameterDomain::Fader, true);
    mask.set_domain(ParameterDomain::Pan, true);
    assert!(mask.is_target_isolated(ParameterDomain::Fader, None));
    assert!(mask.is_target_isolated(ParameterDomain::Pan, None));
    assert!(!mask.is_target_isolated(ParameterDomain::Mute, None));

    mask.isolate_send_slot(2, 16)?;
    mask.isolate_plugin_slot(5, 32)?;
    assert!(mask.is_target_isolated(ParameterDomain::Send, Some(2)));
    assert!(!mask.is_target_isolated(ParameterDomain::Send, Some(3)));
    assert!(mask.is_target_isolated(ParameterDomain::Plugin, Some(5)));
    assert!(!mask.is_target_isolated(ParameterDomain::Plugin, Some(4)));

    let err = mask.isolate_send_slot(16, 16);
    assert!(matches!(err, Err(FilterSpecError::InvalidSlotIndex { .. })));

    let mut other = RecallSafeMask::empty();
    other.set_domain(ParameterDomain::Mute, true);
    other.set_domain(ParameterDomain::Pan, true);
    other.isolate_send_slot(2, 16)?;
    other.isolate_send_slot(4, 16)?;

    let merged = mask.union(&other);
    assert!(merged.is_domain_isolated(ParameterDomain::Fader));
    assert!(merged.is_domain_isolated(ParameterDomain::Mute));
    assert!(merged.is_target_isolated(ParameterDomain::Send, Some(4)));

    let common = mask.intersect(&other);
    assert!(common.is_domain_isolated(ParameterDomain::Pan));
    assert!(!common.is_domain_isolated(ParameterDomain::Fader));
    assert!(common.is_target_isolated(ParameterDomain::Send, Some(2)));
    assert!(!common.is_target_isolated(ParameterDomain::Send, Some(4)));

    mask.release_send_slot(2);
    mask.release_plugin_slot(5);
    assert!(!mask.is_target_isolated(ParameterDomain::Send, Some(2)));
    assert!(!mask.is_target_isolated(ParameterDomain::Plugin, Some(5)));
    Ok(())
}

#[test]
fn priority_merge_local_overrides_global_and_snapshot() -> Result<(), FilterSpecError> {
    let mut matrix = FilterMatrix::new(MatrixConfig::default());
    let vocal = build_channel("ch_vocal", "主唱", ChannelKind::Audio, &["vox", "lead"])?;

    matrix.set_global_domain(ParameterDomain::Fader, IsolationRule::Safe);
    matrix.set_global_domain(ParameterDomain::Pan, IsolationRule::Recallable);

    let mut kind_rules = DomainRuleSet::new();
    kind_rules.set_domain_rule(ParameterDomain::Fader, IsolationRule::Recallable);
    matrix.set_kind_rules(ChannelKind::Audio, kind_rules)?;

    let mut group_rules = DomainRuleSet::new();
    group_rules.set_domain_rule(ParameterDomain::Fader, IsolationRule::Safe);
    group_rules.set_domain_rule(ParameterDomain::Mute, IsolationRule::Safe);
    matrix.set_group_rules("vox", group_rules)?;

    let mut ch_rules = DomainRuleSet::new();
    ch_rules.set_domain_rule(ParameterDomain::Fader, IsolationRule::Recallable);
    ch_rules.set_send_slot_rule(1, IsolationRule::Safe, 16)?;
    ch_rules.set_plugin_slot_rule(0, IsolationRule::Safe, 32)?;
    matrix.set_channel_override("ch_vocal", ch_rules)?;

    let mut snap_ov = SnapshotFilterOverride::new();
    let mut snap_ch = DomainRuleSet::new();
    snap_ch.set_domain_rule(ParameterDomain::Pan, IsolationRule::Safe);
    snap_ov.set_channel_override("ch_vocal", snap_ch)?;
    matrix.set_snapshot_override("snap_chorus", snap_ov)?;

    let d_fader = matrix.resolve(&vocal, Some("snap_chorus"), ParameterDomain::Fader, None);
    assert!(!d_fader.blocked);
    assert_eq!(d_fader.source, ResolutionSource::ChannelDomain);
    assert!(d_fader.conflict_detected);

    let d_mute = matrix.resolve(&vocal, Some("snap_chorus"), ParameterDomain::Mute, None);
    assert!(d_mute.blocked);
    assert_eq!(d_mute.source, ResolutionSource::GroupTagRule);

    let d_pan = matrix.resolve(&vocal, Some("snap_chorus"), ParameterDomain::Pan, None);
    assert!(d_pan.blocked);
    assert_eq!(d_pan.source, ResolutionSource::SnapshotChannelDomain);

    let d_send1 = matrix.resolve(&vocal, Some("snap_chorus"), ParameterDomain::Send, Some(1));
    assert!(d_send1.blocked);
    assert_eq!(d_send1.source, ResolutionSource::ChannelSlot);

    let d_send2 = matrix.resolve(&vocal, Some("snap_chorus"), ParameterDomain::Send, Some(2));
    assert!(!d_send2.blocked);

    let d_plugin0 = matrix.resolve(
        &vocal,
        Some("snap_chorus"),
        ParameterDomain::Plugin,
        Some(0),
    );
    assert!(d_plugin0.blocked);
    assert_eq!(d_plugin0.source, ResolutionSource::ChannelSlot);
    Ok(())
}

#[test]
fn safe_always_wins_policy_blocks_local_unlock() -> Result<(), FilterSpecError> {
    let config = MatrixConfig {
        merge_policy: MergePolicy::SafeAlwaysWins,
        ..MatrixConfig::default()
    };
    let mut matrix = FilterMatrix::new(config);
    let drum = build_channel("ch_kick", "底鼓", ChannelKind::Audio, &["drums"])?;

    matrix.set_global_domain(ParameterDomain::Fader, IsolationRule::Safe);
    let mut ch_rules = DomainRuleSet::new();
    ch_rules.set_domain_rule(ParameterDomain::Fader, IsolationRule::Recallable);
    matrix.set_channel_override("ch_kick", ch_rules)?;

    let decision = matrix.resolve(&drum, None, ParameterDomain::Fader, None);
    assert!(decision.blocked);
    assert_eq!(decision.source, ResolutionSource::GlobalDomain);
    assert!(decision.conflict_detected);
    Ok(())
}

#[test]
fn dry_run_preview_and_filtered_apply() -> Result<(), FilterSpecError> {
    let mut matrix = FilterMatrix::new(MatrixConfig::default());
    let cfg = matrix.config().clone();
    matrix.set_global_domain(ParameterDomain::Mute, IsolationRule::Safe);

    let mut ch_ov = DomainRuleSet::new();
    ch_ov.set_plugin_slot_rule(1, IsolationRule::Safe, 32)?;
    matrix.set_channel_override("ch_bass", ch_ov)?;

    let mut current = MixerSnapshot::new("base", "当前")?;
    let mut target = MixerSnapshot::new("verse", "主歌")?;

    let bass = build_channel("ch_bass", "贝斯", ChannelKind::Audio, &["rhythm"])?;
    current.register_channel(bass.clone())?;
    target.register_channel(bass)?;

    let a_fader = addr("ch_bass", ParameterDomain::Fader, None, "gain_db")?;
    let a_pan = addr("ch_bass", ParameterDomain::Pan, None, "pan")?;
    let a_mute = addr("ch_bass", ParameterDomain::Mute, None, "mute")?;
    let a_send = addr("ch_bass", ParameterDomain::Send, Some(0), "level")?;
    let a_plug = addr("ch_bass", ParameterDomain::Plugin, Some(1), "threshold")?;
    let a_extra = addr("ch_bass", ParameterDomain::Send, Some(2), "pre_fader")?;

    current.set_parameter(a_fader.clone(), ParameterValue::Float(0.0), &cfg)?;
    target.set_parameter(a_fader.clone(), ParameterValue::Float(-3.5), &cfg)?;

    current.set_parameter(a_pan.clone(), ParameterValue::Float(0.2), &cfg)?;
    target.set_parameter(a_pan.clone(), ParameterValue::Float(0.2), &cfg)?;

    current.set_parameter(a_mute.clone(), ParameterValue::Bool(false), &cfg)?;
    target.set_parameter(a_mute.clone(), ParameterValue::Bool(true), &cfg)?;

    current.set_parameter(a_send.clone(), ParameterValue::Float(-12.0), &cfg)?;
    target.set_parameter(a_send.clone(), ParameterValue::Float(-6.0), &cfg)?;

    current.set_parameter(a_plug.clone(), ParameterValue::Float(-18.0), &cfg)?;
    target.set_parameter(a_plug.clone(), ParameterValue::Float(-10.0), &cfg)?;

    current.set_parameter(a_extra, ParameterValue::Bool(true), &cfg)?;

    let options = PreviewOptions::default();
    let preview = preview_recall_diff(&matrix, &current, &target, &options)?;

    assert_eq!(preview.will_apply_count, 2);
    assert_eq!(preview.blocked_count, 2);
    assert_eq!(preview.unchanged_count, 1);
    assert_eq!(preview.extra_count, 1);
    assert_eq!(preview.total_inspected, 6);
    assert!(preview.affected_channels.contains("ch_bass"));
    assert!(preview.blocked_channels.contains("ch_bass"));

    let preview_again = preview_recall_diff(&matrix, &current, &target, &options)?;
    assert_eq!(preview.fingerprint, preview_again.fingerprint);

    let applied = apply_recall_with_filter(&matrix, &mut current, &target, &options)?;
    assert_eq!(applied.applied_count, 2);
    assert_eq!(applied.skipped_safe_count, 2);
    assert_eq!(applied.preview_fingerprint, preview.fingerprint);

    assert_eq!(
        current.get_parameter(&a_fader),
        Some(&ParameterValue::Float(-3.5))
    );
    assert_eq!(
        current.get_parameter(&a_send),
        Some(&ParameterValue::Float(-6.0))
    );
    assert_eq!(
        current.get_parameter(&a_mute),
        Some(&ParameterValue::Bool(false))
    );
    assert_eq!(
        current.get_parameter(&a_plug),
        Some(&ParameterValue::Float(-18.0))
    );
    Ok(())
}

#[test]
fn scope_selector_filters_channels_and_domains() -> Result<(), FilterSpecError> {
    let matrix = FilterMatrix::new(MatrixConfig::default());
    let cfg = matrix.config().clone();
    let mut current = MixerSnapshot::new("c", "当前")?;
    let mut target = MixerSnapshot::new("t", "目标")?;

    let ch1 = build_channel("ch_1", "吉他", ChannelKind::Audio, &["guitar"])?;
    let ch2 = build_channel("ch_2", "钢琴", ChannelKind::Instrument, &["keys"])?;
    current.register_channel(ch1.clone())?;
    target.register_channel(ch1)?;
    current.register_channel(ch2.clone())?;
    target.register_channel(ch2)?;

    let p1 = addr("ch_1", ParameterDomain::Fader, None, "gain")?;
    let p2 = addr("ch_1", ParameterDomain::Pan, None, "pan")?;
    let p3 = addr("ch_2", ParameterDomain::Fader, None, "gain")?;
    current.set_parameter(p1.clone(), ParameterValue::Float(0.0), &cfg)?;
    target.set_parameter(p1, ParameterValue::Float(-2.0), &cfg)?;
    current.set_parameter(p2.clone(), ParameterValue::Float(0.0), &cfg)?;
    target.set_parameter(p2, ParameterValue::Float(0.5), &cfg)?;
    current.set_parameter(p3.clone(), ParameterValue::Float(0.0), &cfg)?;
    target.set_parameter(p3, ParameterValue::Float(-4.0), &cfg)?;

    let mut scope = ScopeSelector::all();
    scope.group_tags.insert("guitar".to_owned());
    scope.domains.insert(ParameterDomain::Fader);

    let options = PreviewOptions {
        scope,
        ..PreviewOptions::default()
    };
    let preview = preview_recall_diff(&matrix, &current, &target, &options)?;
    assert_eq!(preview.will_apply_count, 1);
    assert_eq!(preview.out_of_scope_count, 2);

    let out_items = preview
        .entries
        .iter()
        .filter(|e| e.action == DiffAction::OutOfScope)
        .count();
    assert_eq!(out_items, 2);
    Ok(())
}

#[test]
fn scope_audit_detects_master_unprotected_and_unreferenced_rules() -> Result<(), FilterSpecError> {
    let mut matrix = FilterMatrix::new(MatrixConfig::default());
    let cfg = matrix.config().clone();

    let mut unlock_master = DomainRuleSet::new().with_channel_lock(IsolationRule::Recallable);
    unlock_master.set_domain_rule(ParameterDomain::Fader, IsolationRule::Recallable);
    matrix.set_kind_rules(ChannelKind::Master, unlock_master)?;
    matrix.set_channel_override(
        "ch_ghost",
        DomainRuleSet::new().with_channel_lock(IsolationRule::Safe),
    )?;
    matrix.set_group_rules(
        "unused_group",
        DomainRuleSet::new().with_channel_lock(IsolationRule::Safe),
    )?;

    let mut current = MixerSnapshot::new("cur", "当前")?;
    let mut target = MixerSnapshot::new("tgt", "目标")?;
    let master = build_channel("ch_master", "主输出", ChannelKind::Master, &["main"])?;
    current.register_channel(master.clone())?;
    target.register_channel(master)?;

    let mf = addr("ch_master", ParameterDomain::Fader, None, "gain_db")?;
    current.set_parameter(mf.clone(), ParameterValue::Float(0.0), &cfg)?;
    target.set_parameter(mf, ParameterValue::Float(-20.0), &cfg)?;

    let options = PreviewOptions::default();
    let report = audit_recall_scope(&matrix, &current, &target, &options)?;

    assert!(!report.is_clean);
    assert!(report.critical_count >= 1);
    assert!(
        report.findings.iter().any(
            |f| f.code == AuditCode::MasterUnprotected && f.severity == AuditSeverity::Critical
        )
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == AuditCode::UnreferencedChannelRule)
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == AuditCode::UnreferencedGroupRule)
    );
    assert!(
        report
            .findings
            .iter()
            .any(|f| f.code == AuditCode::LargeParameterDelta)
    );

    let rejected = apply_if_audit_passes(&matrix, &mut current, &target, &options);
    assert!(matches!(
        rejected,
        Err(FilterSpecError::AuditRejected { .. })
    ));
    Ok(())
}

#[test]
fn validation_errors_emit_chinese_messages() -> Result<(), FilterSpecError> {
    let e1 = ChannelDescriptor::new("", "空通道", ChannelKind::Audio);
    assert!(matches!(e1, Err(FilterSpecError::EmptyChannelId)));
    if let Err(err) = e1 {
        assert!(err.to_string().contains("通道标识"));
    }

    let e2 = MixerSnapshot::new("   ", "空快照");
    assert!(matches!(e2, Err(FilterSpecError::EmptySnapshotId)));

    let mut snap = MixerSnapshot::new("s1", "测试")?;
    let ch = build_channel("ch_1", "轨1", ChannelKind::Audio, &[])?;
    snap.register_channel(ch)?;
    let dup = build_channel("ch_1", "轨1重复", ChannelKind::Audio, &[])?;
    assert!(matches!(
        snap.register_channel(dup),
        Err(FilterSpecError::DuplicateChannel { .. })
    ));

    let cfg = MatrixConfig::default();
    let bad_float = snap.set_parameter(
        addr("ch_1", ParameterDomain::Fader, None, "gain")?,
        ParameterValue::Float(f64::NAN),
        &cfg,
    );
    assert!(matches!(
        bad_float,
        Err(FilterSpecError::InvalidFloatValue { .. })
    ));
    if let Err(err) = bad_float {
        assert!(err.to_string().contains("非有限"));
    }

    let matrix = FilterMatrix::new(cfg.clone());
    let mut cur = MixerSnapshot::new("s0", "当前")?;
    let mut tgt = MixerSnapshot::new("s1", "目标")?;
    cur.register_channel(build_channel("c1", "A", ChannelKind::Audio, &[])?)?;
    tgt.register_channel(build_channel("c1", "A", ChannelKind::Audio, &[])?)?;
    let p = addr("c1", ParameterDomain::Mute, None, "mute")?;
    cur.set_parameter(p.clone(), ParameterValue::Bool(false), &cfg)?;
    tgt.set_parameter(p, ParameterValue::Int(1), &cfg)?;
    let mismatch = preview_recall_diff(&matrix, &cur, &tgt, &PreviewOptions::default());
    assert!(matches!(
        mismatch,
        Err(FilterSpecError::ValueTypeMismatch { .. })
    ));
    Ok(())
}
