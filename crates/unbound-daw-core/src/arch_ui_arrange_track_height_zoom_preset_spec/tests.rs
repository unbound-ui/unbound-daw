use super::*;

fn setup_controller(
    viewport_height_px: u32,
    count: usize,
) -> Result<ArrangeTrackHeightController, TrackHeightZoomError> {
    let mut ctrl = ArrangeTrackHeightController::with_defaults(viewport_height_px)?;
    for idx in 1..=count {
        let id = format!("t{idx}");
        let name = format!("轨道 {idx}");
        ctrl.register_track(&id, &name, TrackHeightPreset::Standard)?;
    }
    Ok(ctrl)
}

#[test]
fn five_presets_monotonic_and_labels() -> Result<(), TrackHeightZoomError> {
    let table = PresetTable::default();
    table.validate()?;
    let presets = TrackHeightPreset::all();
    assert_eq!(presets.len(), 5);
    assert_eq!(presets[0].label_zh(), "极简");
    assert_eq!(presets[1].label_zh(), "紧凑");
    assert_eq!(presets[2].label_zh(), "标准");
    assert_eq!(presets[3].label_zh(), "展开");
    assert_eq!(presets[4].label_zh(), "全屏");

    let heights: Vec<u32> = presets.iter().map(|p| table.height_for(*p, 600)).collect();
    assert_eq!(heights, vec![28, 44, 72, 128, 600]);

    assert_eq!(
        TrackHeightPreset::Minimal.step_down(),
        TrackHeightPreset::Minimal
    );
    assert_eq!(
        TrackHeightPreset::Minimal.step_up(),
        TrackHeightPreset::Compact
    );
    assert_eq!(
        TrackHeightPreset::FullScreen.step_up(),
        TrackHeightPreset::FullScreen
    );
    assert_eq!(
        TrackHeightPreset::FullScreen.step_down(),
        TrackHeightPreset::Expanded
    );

    let mut invalid = PresetTable::default();
    invalid.compact_px = invalid.minimal_px;
    let err = invalid.validate().err();
    assert!(err.is_some());
    if let Some(e) = err {
        assert!(e.to_string().contains("单调递增"));
    }
    Ok(())
}

#[test]
fn global_preset_switch_and_step() -> Result<(), TrackHeightZoomError> {
    let mut ctrl = setup_controller(480, 4)?;
    let report = ctrl.apply_global_preset(TrackHeightPreset::Compact)?;
    assert_eq!(ctrl.global_preset(), TrackHeightPreset::Compact);
    assert_eq!(report.updated_count, 4);
    for idx in 1..=4 {
        let entry = ctrl.track_entry(&format!("t{idx}"));
        assert_eq!(entry.map(|e| e.effective_height_px), Some(44));
    }

    let step_up = ctrl.step_global_preset(true)?;
    assert_eq!(ctrl.global_preset(), TrackHeightPreset::Standard);
    assert_eq!(step_up.updated_count, 4);

    let step_down = ctrl.step_global_preset(false)?;
    assert_eq!(ctrl.global_preset(), TrackHeightPreset::Compact);
    assert_eq!(step_down.updated_count, 4);
    Ok(())
}

#[test]
fn auto_track_zoom_focus_switch_and_restore() -> Result<(), TrackHeightZoomError> {
    let mut ctrl = setup_controller(500, 4)?;
    ctrl.apply_global_preset(TrackHeightPreset::Compact)?;

    let r1 = ctrl.set_focused_track(Some("t2"))?;
    assert_eq!(r1.updated_count, 1);
    assert_eq!(
        ctrl.track_entry("t2").map(|e| e.effective_height_px),
        Some(128)
    );
    assert_eq!(
        ctrl.track_entry("t2").map(|e| e.auto_zoom_active),
        Some(true)
    );
    assert_eq!(
        ctrl.track_entry("t1").map(|e| e.effective_height_px),
        Some(44)
    );

    let r2 = ctrl.set_focused_track(Some("t3"))?;
    assert_eq!(r2.updated_count, 2);
    assert_eq!(
        ctrl.track_entry("t2").map(|e| e.effective_height_px),
        Some(44)
    );
    assert_eq!(
        ctrl.track_entry("t2").map(|e| e.auto_zoom_active),
        Some(false)
    );
    assert_eq!(
        ctrl.track_entry("t3").map(|e| e.effective_height_px),
        Some(128)
    );
    assert_eq!(
        ctrl.track_entry("t3").map(|e| e.auto_zoom_active),
        Some(true)
    );

    let r3 = ctrl.set_auto_zoom_enabled(false)?;
    assert_eq!(r3.updated_count, 1);
    assert_eq!(
        ctrl.track_entry("t3").map(|e| e.effective_height_px),
        Some(44)
    );
    assert!(ctrl.auto_zoomed_track_ids().is_empty());

    let mut multi_set = BTreeSet::new();
    multi_set.insert("t1".to_string());
    multi_set.insert("t4".to_string());
    let mut policy = AutoZoomPolicy::default();
    policy.expand_focused_only_on_multi_select = false;
    policy.target = AutoZoomTarget::ViewportFractionBps(3000);
    ctrl.set_auto_zoom_policy(policy)?;
    ctrl.set_selected_tracks(&multi_set, None)?;
    assert_eq!(
        ctrl.track_entry("t1").map(|e| e.effective_height_px),
        Some(150)
    );
    assert_eq!(
        ctrl.track_entry("t4").map(|e| e.effective_height_px),
        Some(150)
    );
    assert_eq!(
        ctrl.track_entry("t2").map(|e| e.effective_height_px),
        Some(44)
    );
    Ok(())
}

#[test]
fn height_lock_protection_across_operations() -> Result<(), TrackHeightZoomError> {
    let mut ctrl = setup_controller(480, 4)?;
    ctrl.set_track_height_manual("t2", 90)?;
    ctrl.set_track_lock("t2", HeightLockMode::LockedManual)?;
    ctrl.set_track_lock("t3", HeightLockMode::LockedByFolder)?;

    let manual_err = ctrl.set_track_height_manual("t2", 120).err();
    assert!(manual_err.is_some());
    if let Some(e) = manual_err {
        assert!(e.to_string().contains("已锁定"));
    }

    let preset_err = ctrl
        .set_track_preset("t3", TrackHeightPreset::Expanded)
        .err();
    assert!(preset_err.is_some());

    let global_report = ctrl.apply_global_preset(TrackHeightPreset::Minimal)?;
    assert_eq!(global_report.skipped_locked_count, 2);
    assert_eq!(global_report.updated_count, 2);
    assert_eq!(
        ctrl.track_entry("t1").map(|e| e.effective_height_px),
        Some(28)
    );
    assert_eq!(
        ctrl.track_entry("t2").map(|e| e.effective_height_px),
        Some(90)
    );
    assert_eq!(
        ctrl.track_entry("t3").map(|e| e.effective_height_px),
        Some(72)
    );
    assert_eq!(
        ctrl.track_entry("t4").map(|e| e.effective_height_px),
        Some(28)
    );

    let focus_report = ctrl.set_focused_track(Some("t2"))?;
    assert_eq!(focus_report.skipped_locked_count, 2);
    assert_eq!(
        ctrl.track_entry("t2").map(|e| e.effective_height_px),
        Some(90)
    );
    let diags = ctrl.diagnose();
    assert!(diags.iter().any(|d| d.message_zh.contains("跳过自动放大")));

    ctrl.set_track_lock("t2", HeightLockMode::Unlocked)?;
    ctrl.set_track_height_manual("t2", 110)?;
    assert_eq!(
        ctrl.track_entry("t2").map(|e| e.effective_height_px),
        Some(110)
    );
    Ok(())
}

#[test]
fn viewport_anchor_preservation_top_and_pinned() -> Result<(), TrackHeightZoomError> {
    let mut ctrl = setup_controller(200, 10)?;
    ctrl.apply_global_preset(TrackHeightPreset::Standard)?;
    let initial_layout = ctrl.compute_layout();
    assert!(initial_layout.total_content_height_px > 200);

    let t5_top = initial_layout
        .spans
        .iter()
        .find(|s| s.track_id == "t5")
        .map(|s| s.top_px)
        .unwrap_or(0);
    ctrl.set_scroll_y(t5_top + 36);
    let anchor_before = ctrl.capture_anchor();
    assert_eq!(
        anchor_before.as_ref().map(|a| a.anchor_track_id.as_str()),
        Some("t5")
    );
    assert_eq!(
        anchor_before.as_ref().map(|a| a.ratio_within_track_bps),
        Some(5000)
    );

    ctrl.apply_global_preset(TrackHeightPreset::Expanded)?;
    let expanded_layout = ctrl.compute_layout();
    let t5_expanded_top = expanded_layout
        .spans
        .iter()
        .find(|s| s.track_id == "t5")
        .map(|s| s.top_px)
        .unwrap_or(0);
    assert_eq!(ctrl.viewport().scroll_y_px, t5_expanded_top + 64);

    ctrl.set_anchor_strategy(ScrollAnchorStrategy::PinnedTrack {
        track_id: "t6".to_string(),
        ratio_bps: 2500,
    })?;
    let pinned_anchor = ctrl.capture_anchor();
    assert_eq!(
        pinned_anchor.as_ref().map(|a| a.anchor_track_id.as_str()),
        Some("t6")
    );
    ctrl.set_viewport_height(260)?;
    assert_eq!(ctrl.viewport().viewport_height_px, 260);
    Ok(())
}

#[test]
fn viewport_anchor_focused_center_and_visibility() -> Result<(), TrackHeightZoomError> {
    let mut ctrl = setup_controller(240, 8)?;
    ctrl.set_anchor_strategy(ScrollAnchorStrategy::FocusedTrackCenter)?;
    ctrl.set_focused_track(Some("t4"))?;
    let snap = ctrl.capture_anchor();
    assert_eq!(
        snap.as_ref().map(|s| s.anchor_track_id.as_str()),
        Some("t4")
    );
    assert_eq!(snap.as_ref().map(|s| s.ratio_within_track_bps), Some(5000));

    let hide_report = ctrl.set_track_visibility("t2", false)?;
    assert_eq!(hide_report.skipped_hidden_count, 1);
    assert_eq!(ctrl.visible_track_ids().len(), 7);

    let fit_report = ctrl.zoom_to_fit_all_visible()?;
    assert_eq!(fit_report.skipped_hidden_count, 1);
    let fit_layout = ctrl.compute_layout();
    assert!(fit_layout.total_content_height_px <= 240);
    Ok(())
}

#[test]
fn snapshot_save_restore_and_checksum_determinism() -> Result<(), TrackHeightZoomError> {
    let mut ctrl = setup_controller(400, 5)?;
    ctrl.apply_global_preset(TrackHeightPreset::Compact)?;
    ctrl.set_track_height_manual("t1", 60)?;
    ctrl.set_track_lock("t1", HeightLockMode::LockedManual)?;
    ctrl.set_scroll_y(40);
    let checksum_a = ctrl.checksum_hex();
    let snap_id = ctrl.save_snapshot("初始布局")?;

    ctrl.set_track_lock("t1", HeightLockMode::Unlocked)?;
    ctrl.apply_global_preset(TrackHeightPreset::Expanded)?;
    let checksum_b = ctrl.checksum_hex();
    assert_ne!(checksum_a, checksum_b);

    let restore_report = ctrl.restore_snapshot(snap_id)?;
    assert!(restore_report.updated_count >= 4);
    assert_eq!(ctrl.checksum_hex(), checksum_a);
    assert_eq!(ctrl.track_entry("t1").map(|e| e.is_locked()), Some(true));
    assert_eq!(
        ctrl.track_entry("t1").map(|e| e.effective_height_px),
        Some(60)
    );
    Ok(())
}

#[test]
fn validation_errors_are_simplified_chinese() -> Result<(), TrackHeightZoomError> {
    let mut ctrl = setup_controller(300, 2)?;
    let e1 = ctrl
        .register_track("   ", "空", TrackHeightPreset::Standard)
        .err();
    assert!(e1.is_some());
    if let Some(e) = e1 {
        assert!(e.to_string().contains("不能为空"));
    }

    let e2 = ctrl
        .register_track("t1", "重复", TrackHeightPreset::Standard)
        .err();
    assert!(e2.is_some());
    if let Some(e) = e2 {
        assert!(e.to_string().contains("重复"));
    }

    let e3 = ctrl.set_track_height_manual("missing", 50).err();
    assert!(e3.is_some());
    if let Some(e) = e3 {
        assert!(e.to_string().contains("未找到"));
    }

    let e4 = ctrl.set_track_height_manual("t1", 5).err();
    assert!(e4.is_some());
    if let Some(e) = e4 {
        assert!(e.to_string().contains("越界"));
    }

    let e5 = ctrl
        .set_anchor_strategy(ScrollAnchorStrategy::PinnedTrack {
            track_id: "t1".to_string(),
            ratio_bps: 10_001,
        })
        .err();
    assert!(e5.is_some());
    if let Some(e) = e5 {
        assert!(e.to_string().contains("锚点比例越界"));
    }

    let e6 = ctrl.restore_snapshot(999).err();
    assert!(e6.is_some());
    if let Some(e) = e6 {
        assert!(e.to_string().contains("历史快照"));
    }
    Ok(())
}
