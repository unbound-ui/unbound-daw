use super::{
    BindingConflictPolicy, ClapParamDescriptor, ClapParamFlags, PageSlotRef, RemoteControlsError,
    RemoteControlsPage, RemoteControlsPageMapSpec, SlotValueScaling,
};

fn make_param(id: u32, name: &str, min: f64, max: f64, default: f64) -> ClapParamDescriptor {
    ClapParamDescriptor {
        param_id: id,
        module_path: String::from("synth/main"),
        name: String::from(name),
        min_value: min,
        max_value: max,
        default_value: default,
        flags: ClapParamFlags::default(),
    }
}

fn build_sample_spec(policy: BindingConflictPolicy) -> RemoteControlsPageMapSpec {
    let mut spec = RemoteControlsPageMapSpec::new(policy);
    let _ = spec.register_param(make_param(100, "Cutoff", 20.0, 20000.0, 1000.0));
    let _ = spec.register_param(make_param(101, "Resonance", 0.0, 1.0, 0.25));
    let _ = spec.register_param(make_param(102, "FilterMode", 0.0, 3.0, 0.0));
    let _ = spec.register_param(make_param(103, "Bypass", 0.0, 1.0, 0.0));
    let _ = spec.register_param(make_param(200, "Attack", 0.0, 10.0, 0.1));
    if let Ok(p1) = RemoteControlsPage::new(1, "滤波器", "主滤波", false) {
        let _ = spec.add_page(p1);
    }
    if let Ok(p2) = RemoteControlsPage::new(2, "包络", "预设包络", true) {
        let _ = spec.add_page(p2);
    }
    spec
}

#[test]
fn register_and_validate_param_errors_are_chinese() {
    let mut spec = RemoteControlsPageMapSpec::new(BindingConflictPolicy::Reject);
    let bad_id = make_param(u32::MAX, "Bad", 0.0, 1.0, 0.5);
    let err = spec.register_param(bad_id);
    assert!(matches!(
        err,
        Err(RemoteControlsError::InvalidParamId { .. })
    ));
    if let Err(e) = err {
        assert!(e.to_string().contains("无效"));
    }

    let bad_range = make_param(1, "Inv", 5.0, 1.0, 2.0);
    assert!(matches!(
        spec.register_param(bad_range),
        Err(RemoteControlsError::InvalidParamRange { .. })
    ));

    let bad_default = make_param(2, "Oob", 0.0, 1.0, 1.5);
    assert!(matches!(
        spec.register_param(bad_default),
        Err(RemoteControlsError::DefaultOutOfRange { .. })
    ));

    let bad_nan = make_param(3, "Nan", 0.0, f64::NAN, 0.0);
    assert!(matches!(
        spec.register_param(bad_nan),
        Err(RemoteControlsError::NonFiniteParamRange { .. })
    ));
}

#[test]
fn bind_slots_and_fixed_array_layout() {
    let mut spec = build_sample_spec(BindingConflictPolicy::Reject);
    let r0 = spec.bind_slot(
        1,
        0,
        100,
        "截止频率",
        SlotValueScaling::Exponential,
        false,
        false,
    );
    let r3 = spec.bind_slot(1, 3, 101, "共振", SlotValueScaling::Linear, false, false);
    assert_eq!(r0, Ok(true));
    assert_eq!(r3, Ok(true));

    let page = spec.page(1);
    assert!(page.is_some());
    if let Some(p) = page {
        assert_eq!(p.bound_slot_count(), 2);
        let arr = p.fixed_param_id_array();
        assert_eq!(arr[0], 100);
        assert_eq!(arr[1], u32::MAX);
        assert_eq!(arr[3], 101);
        assert_eq!(p.unbound_slot_indices(), vec![1, 2, 4, 5, 6, 7]);
    }
    assert!(spec.validate().is_ok());
}

#[test]
fn conflict_policies_behave_as_specified() {
    let mut reject_spec = build_sample_spec(BindingConflictPolicy::Reject);
    assert_eq!(
        reject_spec.bind_slot(1, 0, 100, "A", SlotValueScaling::Linear, false, false),
        Ok(true)
    );
    assert!(matches!(
        reject_spec.bind_slot(1, 0, 101, "B", SlotValueScaling::Linear, false, false),
        Err(RemoteControlsError::SlotConflict { .. })
    ));
    assert!(matches!(
        reject_spec.bind_slot(2, 0, 100, "C", SlotValueScaling::Linear, false, false),
        Err(RemoteControlsError::SharedParamRejected { .. })
    ));

    let mut first_spec = build_sample_spec(BindingConflictPolicy::PreferFirst);
    assert_eq!(
        first_spec.bind_slot(1, 0, 100, "A", SlotValueScaling::Linear, false, false),
        Ok(true)
    );
    assert_eq!(
        first_spec.bind_slot(1, 0, 101, "B", SlotValueScaling::Linear, false, false),
        Ok(false)
    );
    assert_eq!(
        first_spec.bind_slot(2, 1, 100, "C", SlotValueScaling::Linear, false, false),
        Ok(false)
    );

    let mut last_spec = build_sample_spec(BindingConflictPolicy::PreferLast);
    assert_eq!(
        last_spec.bind_slot(1, 0, 100, "A", SlotValueScaling::Linear, false, false),
        Ok(true)
    );
    assert_eq!(
        last_spec.bind_slot(2, 2, 100, "Moved", SlotValueScaling::Linear, false, false),
        Ok(true)
    );
    assert_eq!(
        last_spec.find_pages_for_param(100),
        vec![PageSlotRef {
            page_id: 2,
            slot_index: 2,
        }]
    );

    let mut shared_spec = build_sample_spec(BindingConflictPolicy::AllowShared);
    assert_eq!(
        shared_spec.bind_slot(1, 0, 100, "A", SlotValueScaling::Linear, false, false),
        Ok(true)
    );
    assert_eq!(
        shared_spec.bind_slot(2, 0, 100, "B", SlotValueScaling::Linear, false, false),
        Ok(true)
    );
    assert_eq!(shared_spec.find_pages_for_param(100).len(), 2);
}

#[test]
fn page_navigation_preset_filter_and_remove() {
    let mut spec = build_sample_spec(BindingConflictPolicy::Reject);
    assert_eq!(spec.active_page_id(), Some(1));
    assert_eq!(spec.next_page(), Some(2));
    assert_eq!(spec.next_page(), Some(1));
    assert_eq!(spec.prev_page(), Some(2));
    assert_eq!(spec.preset_page_ids(), vec![2]);

    assert!(spec.remove_page(2).is_ok());
    assert_eq!(spec.active_page_id(), Some(1));
    assert_eq!(spec.page_order(), &[1]);
}

#[test]
fn swap_and_unbind_slots() {
    let mut spec = build_sample_spec(BindingConflictPolicy::Reject);
    let _ = spec.bind_slot(1, 0, 100, "Cutoff", SlotValueScaling::Linear, false, false);
    let _ = spec.bind_slot(1, 4, 101, "Res", SlotValueScaling::Linear, false, false);
    assert!(spec.swap_slots(1, 0, 4).is_ok());

    if let Some(p) = spec.page(1) {
        let arr = p.fixed_param_id_array();
        assert_eq!(arr[0], 101);
        assert_eq!(arr[4], 100);
    }

    let removed = spec.unbind_slot(1, 0);
    assert!(matches!(removed, Ok(Some(_))));
    let empty_removed = spec.unbind_slot(1, 0);
    assert!(matches!(empty_removed, Ok(None)));
}

#[test]
fn scaling_normalize_and_denormalize_roundtrip() {
    let mut spec = build_sample_spec(BindingConflictPolicy::Reject);
    let _ = spec.bind_slot(
        1,
        0,
        100,
        "Cutoff",
        SlotValueScaling::Exponential,
        false,
        false,
    );
    let _ = spec.bind_slot(1, 1, 101, "InvRes", SlotValueScaling::Linear, true, false);
    let _ = spec.bind_slot(1, 2, 102, "Mode", SlotValueScaling::Stepped, false, false);
    let _ = spec.bind_slot(1, 3, 103, "Bypass", SlotValueScaling::Toggle, false, false);

    if let Ok(val) = spec.denormalize_slot_value(1, 0, 0.5) {
        assert!((val - 5015.0).abs() < 1e-6);
        if let Ok(back) = spec.normalize_slot_value(1, 0, val) {
            assert!((back - 0.5).abs() < 1e-6);
        }
    } else {
        assert!(false);
    }

    if let Ok(val) = spec.denormalize_slot_value(1, 1, 0.25) {
        assert!((val - 0.75).abs() < 1e-6);
        if let Ok(back) = spec.normalize_slot_value(1, 1, val) {
            assert!((back - 0.25).abs() < 1e-6);
        }
    } else {
        assert!(false);
    }

    assert_eq!(spec.denormalize_slot_value(1, 2, 0.6), Ok(2.0));
    assert_eq!(spec.denormalize_slot_value(1, 3, 0.49), Ok(0.0));
    assert_eq!(spec.denormalize_slot_value(1, 3, 0.5), Ok(1.0));
    assert!(matches!(
        spec.denormalize_slot_value(1, 0, 1.2),
        Err(RemoteControlsError::NormalizedOutOfRange { .. })
    ));
}

#[test]
fn audit_report_tracks_warnings_and_deterministic_fingerprint() {
    let mut spec = RemoteControlsPageMapSpec::new(BindingConflictPolicy::AllowShared);
    let mut hidden = make_param(300, "Secret", 0.0, 1.0, 0.0);
    hidden.flags.is_hidden = true;
    hidden.flags.is_readonly = true;
    hidden.flags.is_automatable = false;
    let _ = spec.register_param(hidden);

    if let Ok(p1) = RemoteControlsPage::new(10, "工具", "诊断页", true) {
        let _ = spec.add_page(p1);
    }
    if let Ok(p2) = RemoteControlsPage::new(11, "", "空页", false) {
        let _ = spec.add_page(p2);
    }
    let _ = spec.bind_slot(10, 0, 300, "秘密A", SlotValueScaling::Linear, false, false);
    let _ = spec.bind_slot(10, 1, 300, "秘密B", SlotValueScaling::Linear, false, false);

    let report_a = spec.build_audit_report();
    let report_b = spec.build_audit_report();
    assert_eq!(report_a, report_b);
    assert_eq!(report_a.total_pages, 2);
    assert_eq!(report_a.preset_pages, 1);
    assert_eq!(report_a.total_capacity_slots, 16);
    assert_eq!(report_a.bound_slots, 2);
    assert_eq!(report_a.unbound_slots, 14);
    assert_eq!(report_a.distinct_bound_params, 1);
    assert_eq!(report_a.shared_params, 1);
    assert!(report_a.warning_tags.contains("空分页:11"));
    assert!(report_a.warning_tags.contains("绑定隐藏参数:300"));
    assert!(report_a.warning_tags.contains("绑定只读参数:300"));
    assert!(report_a.warning_tags.contains("绑定不可自动化参数:300"));
    assert!(report_a.warning_tags.contains("存在跨槽位共享参数"));
    assert_eq!(report_a.section_counts.get("默认分区"), Some(&1));
    assert_eq!(report_a.section_counts.get("工具"), Some(&1));
}
