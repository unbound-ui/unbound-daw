use super::*;

fn sample_track(
    id: u64,
    parent_id: Option<u64>,
    kind: TrackKind,
    height_px: u32,
) -> TrackHeaderNode {
    TrackHeaderNode {
        id,
        parent_id,
        kind,
        height_px,
        folder_collapsed: false,
        automation_lane_height_px: 32,
        automation_expanded: false,
    }
}

#[test]
fn default_policy_validates_and_orders_presets() {
    let policy = HeightPolicy::default_policy();
    assert_eq!(policy.validate(), Ok(()));
    assert_eq!(policy.preset_height(HeightPreset::Micro), Ok(24));
    assert_eq!(policy.preset_height(HeightPreset::Compact), Ok(36));
    assert_eq!(policy.preset_height(HeightPreset::Standard), Ok(56));
    assert_eq!(policy.preset_height(HeightPreset::Expanded), Ok(84));
    assert_eq!(policy.preset_height(HeightPreset::Large), Ok(128));
}

#[test]
fn invalid_policy_returns_chinese_errors() {
    let mut bad_range = HeightPolicy::default_policy();
    bad_range.min_px = 100;
    bad_range.max_px = 50;
    let err = bad_range.validate().err();
    assert!(err.is_some());
    assert!(
        format!("{}", err.map_or(String::new(), |e| e.to_string())).contains("轨道高度范围无效")
    );

    let mut bad_width = HeightPolicy::default_policy();
    bad_width.header_width_px = 80;
    assert_eq!(
        bad_width.validate(),
        Err(HeaderSpecError::InvalidHeaderWidth { width_px: 80 })
    );

    let mut bad_bp = HeightPolicy::default_policy();
    bad_bp.control_breakpoints.insert(
        HeaderControl::Mute,
        vec![
            ControlBreakpoint {
                min_height_px: 56,
                visibility: ControlVisibility::IconOnly,
            },
            ControlBreakpoint {
                min_height_px: 36,
                visibility: ControlVisibility::Full,
            },
        ],
    );
    assert_eq!(
        bad_bp.validate(),
        Err(HeaderSpecError::InvalidBreakpointOrder {
            control: HeaderControl::Mute,
        })
    );
}

#[test]
fn control_visibility_layers_follow_height_breakpoints() {
    let policy = HeightPolicy::default_policy();

    let micro = policy.visible_controls(24, TrackKind::Audio);
    assert!(micro.contains(&HeaderControl::Mute));
    assert!(micro.contains(&HeaderControl::Solo));
    assert!(!micro.contains(&HeaderControl::RecordArm));
    assert!(!micro.contains(&HeaderControl::Pan));
    assert!(!micro.contains(&HeaderControl::AutomationExpand));

    let compact = policy.visible_controls(36, TrackKind::Audio);
    assert!(compact.contains(&HeaderControl::RecordArm));
    assert!(!compact.contains(&HeaderControl::Pan));

    let standard = policy.visible_controls(56, TrackKind::Audio);
    assert!(standard.contains(&HeaderControl::Pan));
    assert!(!standard.contains(&HeaderControl::AutomationExpand));
    assert_eq!(
        policy.control_visibility(HeaderControl::Mute, 56, TrackKind::Audio),
        ControlVisibility::Full
    );
    assert_eq!(
        policy.control_visibility(HeaderControl::Pan, 56, TrackKind::Audio),
        ControlVisibility::IconOnly
    );

    let large = policy.visible_controls(128, TrackKind::Audio);
    assert_eq!(large.len(), 5);
    assert_eq!(
        policy.control_visibility(HeaderControl::AutomationExpand, 128, TrackKind::Audio),
        ControlVisibility::Full
    );

    assert_eq!(
        policy.control_visibility(HeaderControl::RecordArm, 128, TrackKind::Folder),
        ControlVisibility::Hidden
    );
    assert_eq!(
        policy.control_visibility(HeaderControl::Solo, 128, TrackKind::Master),
        ControlVisibility::Hidden
    );
}

#[test]
fn continuous_drag_resize_supports_snap_commit_and_cancel() {
    let mut model = match TrackHeaderModel::new(HeightPolicy::default_policy()) {
        Ok(m) => m,
        Err(_) => return,
    };
    assert_eq!(
        model.insert_track(sample_track(1, None, TrackKind::Audio, 56)),
        Ok(())
    );

    assert_eq!(model.begin_drag(1, 100, true), Ok(()));
    assert_eq!(
        model.update_drag(126),
        Ok((84, Some(HeightPreset::Expanded)))
    );
    assert_eq!(
        model.commit_drag(),
        Ok((1, 84, Some(HeightPreset::Expanded)))
    );
    assert_eq!(model.track_height(1), Ok(84));

    assert_eq!(model.begin_drag(1, 200, false), Ok(()));
    assert_eq!(model.update_drag(185), Ok((69, None)));
    assert_eq!(model.cancel_drag(), Ok(84));
    assert_eq!(model.track_height(1), Ok(84));

    assert_eq!(model.begin_drag(1, 100, true), Ok(()));
    assert_eq!(model.update_drag(-500), Ok((24, Some(HeightPreset::Micro))));
    assert_eq!(model.update_drag(600), Ok((240, None)));
    assert_eq!(model.commit_drag(), Ok((1, 240, None)));
}

#[test]
fn preset_stepping_and_batch_apply() {
    let mut model = match TrackHeaderModel::new(HeightPolicy::default_policy()) {
        Ok(m) => m,
        Err(_) => return,
    };
    assert_eq!(
        model.insert_track(sample_track(1, None, TrackKind::Audio, 30)),
        Ok(())
    );
    assert_eq!(
        model.insert_track(sample_track(2, None, TrackKind::Midi, 56)),
        Ok(())
    );

    assert_eq!(model.step_preset(1, true), Ok((HeightPreset::Compact, 36)));
    assert_eq!(model.step_preset(1, false), Ok((HeightPreset::Micro, 24)));
    assert_eq!(model.apply_preset_all(HeightPreset::Standard), Ok(56));
    assert_eq!(model.track_height(1), Ok(56));
    assert_eq!(model.track_height(2), Ok(56));
}

#[test]
fn folder_indentation_and_collapse_filtering() {
    let mut model = match TrackHeaderModel::new(HeightPolicy::default_policy()) {
        Ok(m) => m,
        Err(_) => return,
    };
    assert_eq!(
        model.insert_track(sample_track(10, None, TrackKind::Folder, 36)),
        Ok(())
    );
    assert_eq!(
        model.insert_track(sample_track(11, Some(10), TrackKind::Folder, 36)),
        Ok(())
    );
    assert_eq!(
        model.insert_track(sample_track(12, Some(11), TrackKind::Audio, 56)),
        Ok(())
    );
    assert_eq!(
        model.insert_track(sample_track(13, None, TrackKind::Bus, 36)),
        Ok(())
    );

    let expanded = match model.effective_rows() {
        Ok(rows) => rows,
        Err(_) => return,
    };
    assert_eq!(expanded.len(), 4);
    assert_eq!(expanded[0].depth, 0);
    assert_eq!(expanded[0].indent_px, 0);
    assert_eq!(expanded[1].depth, 1);
    assert_eq!(expanded[1].indent_px, 14);
    assert_eq!(expanded[2].depth, 2);
    assert_eq!(expanded[2].indent_px, 28);
    assert_eq!(expanded[3].depth, 0);
    assert_eq!(expanded[3].y_start_px, 128);

    assert_eq!(model.toggle_folder_collapsed(10), Ok(true));
    let collapsed = match model.effective_rows() {
        Ok(rows) => rows,
        Err(_) => return,
    };
    assert_eq!(collapsed.len(), 2);
    assert_eq!(collapsed[0].track_id, 10);
    assert_eq!(collapsed[1].track_id, 13);
    assert_eq!(collapsed[1].y_start_px, 36);
}

#[test]
fn virtual_scroll_window_and_automation_lane_hit_test() {
    let mut model = match TrackHeaderModel::new(HeightPolicy::default_policy()) {
        Ok(m) => m,
        Err(_) => return,
    };
    for id in 1..=10u64 {
        assert_eq!(
            model.insert_track(sample_track(id, None, TrackKind::Audio, 50)),
            Ok(())
        );
    }
    assert_eq!(model.toggle_automation_expanded(3), Ok(true));

    let win = match model.compute_virtual_window(120, 100, 10) {
        Ok(w) => w,
        Err(_) => return,
    };
    assert_eq!(win.total_content_height_px, 532);
    assert_eq!(win.first_row_index, 2);
    assert_eq!(win.end_row_index, 4);
    assert_eq!(win.rows.len(), 2);
    assert_eq!(win.rows[0].track_id, 3);
    assert_eq!(win.rows[0].automation_height_px, 32);
    assert_eq!(win.rows[0].total_height_px, 82);

    let hit = match model.hit_test_track(180) {
        Ok(h) => h,
        Err(_) => return,
    };
    assert_eq!(hit.map(|r| r.track_id), Some(3));

    let miss = model.hit_test_track(600);
    assert_eq!(miss, Ok(None));
}

#[test]
fn header_layout_hit_testing_and_overflow_collapse() {
    let policy = HeightPolicy::default_policy();
    let layout = match policy.compute_header_layout(56, 2, TrackKind::Audio) {
        Ok(l) => l,
        Err(_) => return,
    };
    assert_eq!(layout.indent_px, 28);
    assert_eq!(layout.content_left_px, 34);
    let mute_slot = layout.controls.get(&HeaderControl::Mute);
    assert!(mute_slot.is_some());
    if let Some(slot) = mute_slot {
        assert_eq!(
            layout.hit_test_control(slot.x + 1, slot.y + 1),
            Some(HeaderControl::Mute)
        );
    }
    assert_eq!(layout.hit_test_control(2, 2), None);

    let mut narrow = HeightPolicy::default_policy();
    narrow.header_width_px = 120;
    let tight = match narrow.compute_header_layout(36, 4, TrackKind::Audio) {
        Ok(l) => l,
        Err(_) => return,
    };
    assert!(!tight.collapsed_controls.is_empty());
}

#[test]
fn rejects_duplicate_and_non_folder_parent() {
    let mut model = match TrackHeaderModel::new(HeightPolicy::default_policy()) {
        Ok(m) => m,
        Err(_) => return,
    };
    assert_eq!(
        model.insert_track(sample_track(1, None, TrackKind::Audio, 36)),
        Ok(())
    );
    assert_eq!(
        model.insert_track(sample_track(1, None, TrackKind::Midi, 36)),
        Err(HeaderSpecError::DuplicateTrack { track_id: 1 })
    );
    assert_eq!(
        model.insert_track(sample_track(2, Some(1), TrackKind::Audio, 36)),
        Err(HeaderSpecError::ParentMustBeFolder {
            track_id: 2,
            parent_id: 1,
        })
    );
}
