use std::collections::BTreeSet;

use super::{
    Auv3AddressMigrationMap, Auv3AutomationEvent, Auv3ObserverKind, Auv3ObserverOrigin,
    Auv3ObserverRegistry, Auv3ObserverState, Auv3ParameterAddress, Auv3ParameterFlags,
    Auv3ParameterGroupSpec, Auv3ParameterSpec, Auv3ParameterTree, Auv3ParameterUnit, Auv3TreeError,
    Auv3TreeNode, compare_parameter_trees,
};

fn build_synth_root() -> Result<Auv3ParameterGroupSpec, Auv3TreeError> {
    let mut root = Auv3ParameterGroupSpec::new("synth", "合成器");
    let mut filter = Auv3ParameterGroupSpec::new("filter", "滤波器");

    let mut cutoff_flags = Auv3ParameterFlags::default();
    cutoff_flags.is_display_logarithmic = true;

    filter.insert_child(Auv3TreeNode::Parameter(Auv3ParameterSpec {
        address: Auv3ParameterAddress(101),
        identifier: "cutoff".to_string(),
        display_name: "截止频率".to_string(),
        unit: Auv3ParameterUnit::Hertz,
        min_value: 20.0,
        max_value: 20000.0,
        default_value: 1000.0,
        value_strings: Vec::new(),
        dependent_addresses: Vec::new(),
        flags: cutoff_flags,
    }))?;

    filter.insert_child(Auv3TreeNode::Parameter(Auv3ParameterSpec {
        address: Auv3ParameterAddress(102),
        identifier: "mode".to_string(),
        display_name: "滤波模式".to_string(),
        unit: Auv3ParameterUnit::Indexed,
        min_value: 0.0,
        max_value: 2.0,
        default_value: 0.0,
        value_strings: vec!["低通".to_string(), "带通".to_string(), "高通".to_string()],
        dependent_addresses: vec![Auv3ParameterAddress(101)],
        flags: Auv3ParameterFlags {
            can_ramp: false,
            values_have_strings: true,
            ..Auv3ParameterFlags::default()
        },
    }))?;

    root.insert_child(Auv3TreeNode::Group(filter))?;

    root.insert_child(Auv3TreeNode::Parameter(Auv3ParameterSpec {
        address: Auv3ParameterAddress(201),
        identifier: "bypass".to_string(),
        display_name: "旁通".to_string(),
        unit: Auv3ParameterUnit::Boolean,
        min_value: 0.0,
        max_value: 1.0,
        default_value: 0.0,
        value_strings: Vec::new(),
        dependent_addresses: Vec::new(),
        flags: Auv3ParameterFlags {
            can_ramp: false,
            ..Auv3ParameterFlags::default()
        },
    }))?;

    root.insert_child(Auv3TreeNode::Parameter(Auv3ParameterSpec {
        address: Auv3ParameterAddress(301),
        identifier: "peak_meter".to_string(),
        display_name: "峰值电平".to_string(),
        unit: Auv3ParameterUnit::Decibels,
        min_value: -96.0,
        max_value: 12.0,
        default_value: -96.0,
        value_strings: Vec::new(),
        dependent_addresses: Vec::new(),
        flags: Auv3ParameterFlags::read_only_meter(),
    }))?;

    Ok(root)
}

#[test]
fn builds_tree_and_maps_addresses_and_paths() -> Result<(), Auv3TreeError> {
    let root = build_synth_root()?;
    let tree = Auv3ParameterTree::build_validated(root, 4)?;
    assert_eq!(tree.parameter_count(), 4);
    assert_eq!(
        tree.path_for_address(Auv3ParameterAddress(101)),
        Some("synth.filter.cutoff")
    );
    assert_eq!(
        tree.address_for_path("synth.filter.mode"),
        Some(Auv3ParameterAddress(102))
    );
    assert_eq!(
        tree.format_display_value(Auv3ParameterAddress(102), 1.0)?,
        "带通"
    );
    assert_eq!(
        tree.format_display_value(Auv3ParameterAddress(201), 1.0)?,
        "开启"
    );
    assert_eq!(
        tree.format_display_value(Auv3ParameterAddress(201), 0.0)?,
        "关闭"
    );
    Ok(())
}

#[test]
fn logarithmic_normalization_round_trip() -> Result<(), Auv3TreeError> {
    let root = build_synth_root()?;
    let tree = Auv3ParameterTree::build_validated(root, 4)?;
    let addr = Auv3ParameterAddress(101);
    let norm = tree.normalize_value(addr, 632.4555)?;
    assert!((norm - 0.5).abs() < 0.005);
    let restored = tree.denormalize_value(addr, norm)?;
    assert!((restored - 632.4555).abs() < 1.0);
    Ok(())
}

#[test]
fn rejects_duplicate_address_and_dependency_cycle() -> Result<(), Auv3TreeError> {
    let mut dup_root = build_synth_root()?;
    dup_root.insert_child(Auv3TreeNode::Parameter(Auv3ParameterSpec {
        address: Auv3ParameterAddress(101),
        identifier: "cutoff_dup".to_string(),
        display_name: "重复截止频率".to_string(),
        unit: Auv3ParameterUnit::Hertz,
        min_value: 20.0,
        max_value: 20000.0,
        default_value: 1000.0,
        value_strings: Vec::new(),
        dependent_addresses: Vec::new(),
        flags: Auv3ParameterFlags::default(),
    }))?;
    let dup_err = Auv3ParameterTree::build_validated(dup_root, 4);
    assert!(matches!(
        dup_err,
        Err(Auv3TreeError::DuplicateAddress { .. })
    ));

    let mut cyc_root = Auv3ParameterGroupSpec::new("root", "根组");
    cyc_root.insert_child(Auv3TreeNode::Parameter(Auv3ParameterSpec {
        address: Auv3ParameterAddress(1),
        identifier: "a".to_string(),
        display_name: "参数甲".to_string(),
        unit: Auv3ParameterUnit::Normalized,
        min_value: 0.0,
        max_value: 1.0,
        default_value: 0.5,
        value_strings: Vec::new(),
        dependent_addresses: vec![Auv3ParameterAddress(2)],
        flags: Auv3ParameterFlags::default(),
    }))?;
    cyc_root.insert_child(Auv3TreeNode::Parameter(Auv3ParameterSpec {
        address: Auv3ParameterAddress(2),
        identifier: "b".to_string(),
        display_name: "参数乙".to_string(),
        unit: Auv3ParameterUnit::Normalized,
        min_value: 0.0,
        max_value: 1.0,
        default_value: 0.5,
        value_strings: Vec::new(),
        dependent_addresses: vec![Auv3ParameterAddress(1)],
        flags: Auv3ParameterFlags::default(),
    }))?;
    let cyc_err = Auv3ParameterTree::build_validated(cyc_root, 4);
    assert!(matches!(
        cyc_err,
        Err(Auv3TreeError::DependencyCycle { .. })
    ));
    Ok(())
}

#[test]
fn rejects_invalid_flags_and_indexed_labels() -> Result<(), Auv3TreeError> {
    let mut bad_root = Auv3ParameterGroupSpec::new("root", "根组");
    bad_root.insert_child(Auv3TreeNode::Parameter(Auv3ParameterSpec {
        address: Auv3ParameterAddress(10),
        identifier: "log_param".to_string(),
        display_name: "非法对数参数".to_string(),
        unit: Auv3ParameterUnit::Hertz,
        min_value: 0.0,
        max_value: 1000.0,
        default_value: 100.0,
        value_strings: Vec::new(),
        dependent_addresses: Vec::new(),
        flags: Auv3ParameterFlags {
            is_display_logarithmic: true,
            ..Auv3ParameterFlags::default()
        },
    }))?;
    assert!(matches!(
        Auv3ParameterTree::build_validated(bad_root, 4),
        Err(Auv3TreeError::InvalidFlags { .. })
    ));

    let mut idx_root = Auv3ParameterGroupSpec::new("root", "根组");
    idx_root.insert_child(Auv3TreeNode::Parameter(Auv3ParameterSpec {
        address: Auv3ParameterAddress(11),
        identifier: "wave".to_string(),
        display_name: "波形".to_string(),
        unit: Auv3ParameterUnit::Indexed,
        min_value: 0.0,
        max_value: 2.0,
        default_value: 0.0,
        value_strings: vec!["正弦".to_string(), "方波".to_string()],
        dependent_addresses: Vec::new(),
        flags: Auv3ParameterFlags {
            can_ramp: false,
            values_have_strings: true,
            ..Auv3ParameterFlags::default()
        },
    }))?;
    assert!(matches!(
        Auv3ParameterTree::build_validated(idx_root, 4),
        Err(Auv3TreeError::IndexedLabelCountMismatch { .. })
    ));
    Ok(())
}

#[test]
fn compatibility_report_supports_migration_mapping() -> Result<(), Auv3TreeError> {
    let baseline = Auv3ParameterTree::build_validated(build_synth_root()?, 4)?;
    let mut candidate_root = Auv3ParameterGroupSpec::new("synth", "合成器");
    candidate_root.insert_child(Auv3TreeNode::Parameter(Auv3ParameterSpec {
        address: Auv3ParameterAddress(1101),
        identifier: "cutoff".to_string(),
        display_name: "截止频率".to_string(),
        unit: Auv3ParameterUnit::Hertz,
        min_value: 10.0,
        max_value: 22000.0,
        default_value: 1000.0,
        value_strings: Vec::new(),
        dependent_addresses: Vec::new(),
        flags: Auv3ParameterFlags {
            is_display_logarithmic: true,
            ..Auv3ParameterFlags::default()
        },
    }))?;
    candidate_root.insert_child(Auv3TreeNode::Parameter(Auv3ParameterSpec {
        address: Auv3ParameterAddress(102),
        identifier: "mode".to_string(),
        display_name: "滤波模式".to_string(),
        unit: Auv3ParameterUnit::Indexed,
        min_value: 0.0,
        max_value: 2.0,
        default_value: 0.0,
        value_strings: vec!["低通".to_string(), "带通".to_string(), "高通".to_string()],
        dependent_addresses: Vec::new(),
        flags: Auv3ParameterFlags {
            can_ramp: false,
            values_have_strings: true,
            ..Auv3ParameterFlags::default()
        },
    }))?;
    candidate_root.insert_child(Auv3TreeNode::Parameter(Auv3ParameterSpec {
        address: Auv3ParameterAddress(201),
        identifier: "bypass".to_string(),
        display_name: "旁通".to_string(),
        unit: Auv3ParameterUnit::Boolean,
        min_value: 0.0,
        max_value: 1.0,
        default_value: 0.0,
        value_strings: Vec::new(),
        dependent_addresses: Vec::new(),
        flags: Auv3ParameterFlags {
            can_ramp: false,
            ..Auv3ParameterFlags::default()
        },
    }))?;
    candidate_root.insert_child(Auv3TreeNode::Parameter(Auv3ParameterSpec {
        address: Auv3ParameterAddress(301),
        identifier: "peak_meter".to_string(),
        display_name: "峰值电平".to_string(),
        unit: Auv3ParameterUnit::Decibels,
        min_value: -96.0,
        max_value: 12.0,
        default_value: -96.0,
        value_strings: Vec::new(),
        dependent_addresses: Vec::new(),
        flags: Auv3ParameterFlags::read_only_meter(),
    }))?;
    candidate_root.insert_child(Auv3TreeNode::Parameter(Auv3ParameterSpec {
        address: Auv3ParameterAddress(401),
        identifier: "drive".to_string(),
        display_name: "驱动".to_string(),
        unit: Auv3ParameterUnit::Percent,
        min_value: 0.0,
        max_value: 100.0,
        default_value: 0.0,
        value_strings: Vec::new(),
        dependent_addresses: Vec::new(),
        flags: Auv3ParameterFlags::default(),
    }))?;
    let candidate = Auv3ParameterTree::build_validated(candidate_root, 4)?;
    let mut migration = Auv3AddressMigrationMap::default();
    migration.insert(Auv3ParameterAddress(101), Auv3ParameterAddress(1101))?;

    let report = compare_parameter_trees(&baseline, &candidate, &migration)?;
    assert!(report.is_backward_compatible());
    assert_eq!(report.remapped_addresses.get(&101), Some(&1101));
    assert!(report.added_addresses.contains(&401));
    assert!(report.preserved_addresses.contains(&102));
    Ok(())
}

#[test]
fn observer_lifecycle_prevents_self_echo_and_enforces_constraints() -> Result<(), Auv3TreeError> {
    let mut tree = Auv3ParameterTree::build_validated(build_synth_root()?, 4)?;
    let mut registry = Auv3ObserverRegistry::new(4, 8);

    let mut only_cutoff = BTreeSet::new();
    only_cutoff.insert(101);
    let ui_token = registry.register(
        &tree,
        "主界面滑块",
        Auv3ObserverKind::ValueObserver,
        &only_cutoff,
    )?;
    let rec_token = registry.register(
        &tree,
        "宿主自动化录制器",
        Auv3ObserverKind::RecordingObserver,
        &BTreeSet::new(),
    )?;

    assert_eq!(registry.active_count(), 2);

    registry.enqueue_event(
        &mut tree,
        Auv3AutomationEvent {
            address: Auv3ParameterAddress(101),
            value: 2500.0,
            ramp_duration_frames: 64,
            sample_offset: 0,
            origin: Auv3ObserverOrigin::UserInterface,
            originator_token: Some(ui_token),
        },
    )?;

    let deliveries = registry.dispatch_next_batch(4);
    assert_eq!(deliveries.len(), 1);
    assert_eq!(deliveries[0].token, rec_token);
    assert_eq!(
        registry.record(ui_token).map(|r| r.skipped_self_count),
        Some(1)
    );

    let ro_err = registry.enqueue_event(
        &mut tree,
        Auv3AutomationEvent {
            address: Auv3ParameterAddress(301),
            value: -6.0,
            ramp_duration_frames: 0,
            sample_offset: 0,
            origin: Auv3ObserverOrigin::HostAutomation,
            originator_token: None,
        },
    );
    assert!(matches!(
        ro_err,
        Err(Auv3TreeError::ReadOnlyParameterWrite { address: 301 })
    ));

    let ramp_err = registry.enqueue_event(
        &mut tree,
        Auv3AutomationEvent {
            address: Auv3ParameterAddress(201),
            value: 1.0,
            ramp_duration_frames: 32,
            sample_offset: 0,
            origin: Auv3ObserverOrigin::HostAutomation,
            originator_token: None,
        },
    );
    assert!(matches!(
        ramp_err,
        Err(Auv3TreeError::RampNotSupported { address: 201 })
    ));

    registry.pause(rec_token)?;
    assert_eq!(
        registry.record(rec_token).map(|r| r.state),
        Some(Auv3ObserverState::Paused)
    );
    registry.resume(rec_token)?;
    registry.detach(ui_token)?;
    assert!(matches!(
        registry.detach(ui_token),
        Err(Auv3TreeError::InvalidObserverTransition { .. })
    ));
    let reclaimed = registry.reclaim_detached();
    assert_eq!(reclaimed, 1);
    assert_eq!(
        registry.record(ui_token).map(|r| r.state),
        Some(Auv3ObserverState::Reclaimed)
    );
    Ok(())
}
