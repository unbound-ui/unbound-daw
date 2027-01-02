use super::{
    BankNavigationMode, BankSpillFocusState, ChannelStripSpec, FocusLockMode, PluginParamSpec,
    PluginSlotSpec, SpillKind, StripRole, SurfaceProfile, SurfaceProtocol, SyncDirection,
    SyncSpecError, compute_bank_window, compute_param_delta_allowed, derive_snapshot_digest,
    enter_spill, exit_spill, format_osc_address, plan_sync_messages, resolve_visible_strips,
    step_bank, sync_focus_plugin, validate_profile,
};
use std::collections::{BTreeMap, BTreeSet};

fn sample_profile() -> SurfaceProfile {
    SurfaceProfile {
        surface_id: 1,
        protocol: SurfaceProtocol::EuCon,
        fader_count: 4,
        encoder_page_size: 4,
        navigation_mode: BankNavigationMode::FixedBank,
        sync_direction: SyncDirection::Bidirectional,
        osc_namespace: "/daw/surface".to_owned(),
        max_osc_bundle_bytes: 1024,
        max_value_delta: 0.01,
        allow_hidden_strips: false,
    }
}

fn strip(
    strip_id: u64,
    display_order: usize,
    role: StripRole,
    parent_group_id: Option<u64>,
    vca_group_id: Option<u64>,
    send_targets: &[u64],
    hidden: bool,
) -> ChannelStripSpec {
    let mut send_target_ids = BTreeSet::new();
    for target in send_targets {
        send_target_ids.insert(*target);
    }
    ChannelStripSpec {
        strip_id,
        display_order,
        role,
        label: format!("通道{strip_id}"),
        parent_group_id,
        vca_group_id,
        send_target_ids,
        plugin_ids: vec![strip_id * 100],
        hidden,
    }
}

fn sample_strips() -> Vec<ChannelStripSpec> {
    vec![
        strip(10, 0, StripRole::Vca, None, None, &[], false),
        strip(11, 1, StripRole::Audio, Some(20), Some(10), &[30], false),
        strip(12, 2, StripRole::Audio, Some(20), Some(10), &[], false),
        strip(13, 3, StripRole::Instrument, None, None, &[30], false),
        strip(14, 4, StripRole::Audio, None, Some(10), &[], true),
        strip(20, 5, StripRole::Folder, None, None, &[], false),
        strip(30, 6, StripRole::Bus, None, None, &[], false),
        strip(40, 7, StripRole::Master, None, None, &[], false),
    ]
}

fn base_state() -> BankSpillFocusState {
    BankSpillFocusState {
        bank_offset: 0,
        active_spill: SpillKind::None,
        spill_source_id: None,
        selected_strip_id: Some(11),
        focused_plugin_id: Some(1100),
        focus_lock: FocusLockMode::FollowActiveWindow,
        plugin_param_page: 0,
        epoch: 1,
    }
}

fn sample_plugins() -> BTreeMap<u64, PluginSlotSpec> {
    let mut params = BTreeMap::new();
    for i in 0..6u64 {
        params.insert(
            i + 1,
            PluginParamSpec {
                param_id: i + 1,
                label: format!("参数{}", i + 1),
                normalized_value: (i as f64) * 0.15,
                stepped: i == 5,
                min_step: 0.01,
            },
        );
    }
    let mut map = BTreeMap::new();
    map.insert(
        1100,
        PluginSlotSpec {
            plugin_id: 1100,
            track_id: 11,
            slot_index: 0,
            title: "母带均衡器".to_owned(),
            params,
            bypassed: false,
        },
    );
    map
}

#[test]
fn validate_profile_accepts_valid_and_rejects_bad_inputs() {
    let ok = sample_profile();
    assert!(validate_profile(&ok).is_ok());

    let mut bad_fader = ok.clone();
    bad_fader.fader_count = 0;
    assert_eq!(
        validate_profile(&bad_fader),
        Err(SyncSpecError::InvalidFaderCount(0))
    );

    let mut bad_ns = ok.clone();
    bad_ns.osc_namespace = "daw/surface".to_owned();
    assert!(matches!(
        validate_profile(&bad_ns),
        Err(SyncSpecError::InvalidOscNamespace(_))
    ));

    let mut bad_budget = ok.clone();
    bad_budget.max_osc_bundle_bytes = 32;
    assert_eq!(
        validate_profile(&bad_budget),
        Err(SyncSpecError::InvalidBundleBudget(32))
    );

    let mut bad_delta = ok;
    bad_delta.max_value_delta = f64::NAN;
    assert_eq!(
        validate_profile(&bad_delta),
        Err(SyncSpecError::InvalidDeltaThreshold)
    );
}

#[test]
fn bank_window_and_stepping_handle_fixed_single_and_follow_modes() {
    let mut profile = sample_profile();
    let strips = sample_strips();
    let state = base_state();

    let window = compute_bank_window(&profile, &strips, &state);
    assert!(window.is_ok());
    let Ok(win) = window else {
        return;
    };
    assert_eq!(win.total_visible, 7);
    assert_eq!(win.slot_assignments.len(), 4);
    assert_eq!(win.slot_assignments.get(&0), Some(&10));
    assert_eq!(win.slot_assignments.get(&3), Some(&13));
    assert!(!win.can_bank_prev);
    assert!(win.can_bank_next);

    let stepped = step_bank(&profile, &strips, &state, 1);
    assert!(stepped.is_ok());
    let Ok(next_state) = stepped else {
        return;
    };
    assert_eq!(next_state.bank_offset, 3);
    assert_eq!(next_state.epoch, 2);

    profile.navigation_mode = BankNavigationMode::SingleStrip;
    let stepped_single = step_bank(&profile, &strips, &state, 2);
    assert!(stepped_single.is_ok());
    let Ok(single_state) = stepped_single else {
        return;
    };
    assert_eq!(single_state.bank_offset, 2);

    profile.navigation_mode = BankNavigationMode::FollowSelected;
    let mut follow_state = base_state();
    follow_state.selected_strip_id = Some(40);
    let follow_win = compute_bank_window(&profile, &strips, &follow_state);
    assert!(follow_win.is_ok());
    let Ok(fw) = follow_win else {
        return;
    };
    assert_eq!(fw.bank_offset, 3);
    assert_eq!(fw.slot_assignments.get(&3), Some(&40));
}

#[test]
fn spill_modes_filter_expected_strips_and_reject_wrong_roles() {
    let strips = sample_strips();
    let state = base_state();

    let vca = enter_spill(&strips, &state, SpillKind::VcaSpill, 10);
    assert!(vca.is_ok());
    let Ok(vca_state) = vca else {
        return;
    };
    assert_eq!(
        resolve_visible_strips(&strips, &vca_state, false),
        Ok(vec![10, 11, 12])
    );
    assert_eq!(
        resolve_visible_strips(&strips, &vca_state, true),
        Ok(vec![10, 11, 12, 14])
    );

    let folder = enter_spill(&strips, &state, SpillKind::FolderSpill, 20);
    assert!(folder.is_ok());
    let Ok(folder_state) = folder else {
        return;
    };
    assert_eq!(
        resolve_visible_strips(&strips, &folder_state, false),
        Ok(vec![11, 12, 20])
    );

    let bus = enter_spill(&strips, &state, SpillKind::BusSendSpill, 30);
    assert!(bus.is_ok());
    let Ok(bus_state) = bus else {
        return;
    };
    assert_eq!(
        resolve_visible_strips(&strips, &bus_state, false),
        Ok(vec![11, 13, 30])
    );

    let restored = exit_spill(&bus_state);
    assert_eq!(restored.active_spill, SpillKind::None);
    assert_eq!(restored.spill_source_id, None);
    assert_eq!(restored.epoch, bus_state.epoch + 1);

    assert_eq!(
        enter_spill(&strips, &state, SpillKind::VcaSpill, 11),
        Err(SyncSpecError::SpillSourceRoleMismatch(11))
    );
}

#[test]
fn focus_plugin_sync_enforces_epoch_lock_pagination_and_direction() {
    let mut profile = sample_profile();
    let plugins = sample_plugins();
    let mut state = base_state();
    state.plugin_param_page = 1;

    let plan = sync_focus_plugin(&profile, &plugins, &state, 1100, 2);
    assert!(plan.is_ok());
    let Ok(p) = plan else {
        return;
    };
    assert_eq!(p.page_index, 1);
    assert_eq!(p.total_pages, 2);
    assert_eq!(p.bindings.len(), 2);
    assert_eq!(p.bindings.get(&0).map(|b| b.param_id), Some(5));

    assert_eq!(
        sync_focus_plugin(&profile, &plugins, &state, 1100, 0),
        Err(SyncSpecError::StaleEpoch {
            incoming: 0,
            current: 1,
        })
    );

    state.focus_lock = FocusLockMode::LockedToPlugin;
    assert_eq!(
        sync_focus_plugin(&profile, &plugins, &state, 9999, 3),
        Err(SyncSpecError::FocusLocked(1100))
    );

    profile.sync_direction = SyncDirection::SurfaceToDaw;
    assert_eq!(
        sync_focus_plugin(&profile, &plugins, &state, 1100, 3),
        Err(SyncSpecError::DirectionRejected(
            SyncDirection::SurfaceToDaw
        ))
    );
}

#[test]
fn osc_address_bundle_budget_delta_and_digest_are_deterministic() {
    let mut profile = sample_profile();
    let strips = sample_strips();
    let plugins = sample_plugins();
    let state = base_state();

    let addr = format_osc_address(&profile.osc_namespace, "strip", 0);
    assert_eq!(addr, Ok("/daw/surface/strip/0".to_owned()));

    let win = compute_bank_window(&profile, &strips, &state);
    let focus = sync_focus_plugin(&profile, &plugins, &state, 1100, 1);
    let (Ok(bank_win), Ok(focus_plan)) = (win, focus) else {
        return;
    };

    let bundle = plan_sync_messages(&profile, &bank_win, Some(&focus_plan));
    assert!(bundle.is_ok());
    let Ok(b) = bundle else {
        return;
    };
    assert_eq!(b.messages.len(), 8);
    assert!(b.estimated_bytes <= profile.max_osc_bundle_bytes);

    profile.max_osc_bundle_bytes = 64;
    assert!(matches!(
        plan_sync_messages(&profile, &bank_win, Some(&focus_plan)),
        Err(SyncSpecError::BundleBudgetExceeded { .. })
    ));

    profile.max_osc_bundle_bytes = 1024;
    assert_eq!(compute_param_delta_allowed(&profile, 0.5, 0.505), Ok(false));
    assert_eq!(compute_param_delta_allowed(&profile, 0.5, 0.52), Ok(true));

    let d1 = derive_snapshot_digest(&state, &bank_win, Some(&focus_plan));
    let d2 = derive_snapshot_digest(&state, &bank_win, Some(&focus_plan));
    assert_eq!(d1, d2);
}
