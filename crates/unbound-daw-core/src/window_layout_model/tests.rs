use crate::model::Project;
use crate::patch::NonEmptyString;
use crate::timebase::{BeatUnit, BpmMilli, TimeSignature, Timebase};

use super::{
    DockNode, DockRect, FloatingWindowMode, MonitorId, PaneId, STUDIO_WINDOW_LAYOUT_EXTENSION_KEY,
    SplitAxis, WindowLayoutError, WindowLayoutPresetKind, WindowLayoutState, decode_layout_json,
    encode_layout_json, load_window_layout_from_project, resolve_dock_rects,
    save_window_layout_to_project,
};

#[test]
fn all_presets_validate_and_resolve_without_overflow() {
    for preset in WindowLayoutPresetKind::ALL {
        let state = WindowLayoutState::from_preset(preset);
        assert!(state.validate().is_ok());

        for (monitor_id, root) in &state.screen_docks {
            let monitor = match state.monitors.get(monitor_id) {
                Some(m) => m,
                None => panic!("monitor missing"),
            };
            let bounds = DockRect::new(0.0, 0.0, monitor.width_px as f32, monitor.height_px as f32);
            let rects = resolve_dock_rects(root, bounds, 8.0);
            assert_eq!(rects.len(), root.pane_count());
            for rect in rects.values() {
                assert!(rect.is_valid());
                assert!(rect.x >= bounds.x);
                assert!(rect.y >= bounds.y);
                assert!(rect.right() <= bounds.right() + 0.01);
                assert!(rect.bottom() <= bounds.bottom() + 0.01);
            }
        }
    }
}

#[test]
fn floating_window_state_machine_lifecycle() {
    let mut state = WindowLayoutState::from_preset(WindowLayoutPresetKind::DualScreenMixAndStudio);
    let m0 = MonitorId::new(0);
    let m1 = MonitorId::new(1);

    let win_id = match state.undock_studio("vocoder_studio", m0, 1024, 640) {
        Ok(id) => id,
        Err(err) => panic!("undock failed: {err}"),
    };
    assert!(state.floating_windows.contains_key(&win_id));

    assert!(
        state
            .transition_window_mode(win_id, FloatingWindowMode::Minimized)
            .is_ok()
    );
    assert_eq!(
        state.floating_windows.get(&win_id).map(|w| w.mode),
        Some(FloatingWindowMode::Minimized)
    );

    assert!(
        state
            .transition_window_mode(win_id, FloatingWindowMode::Maximized)
            .is_ok()
    );
    assert_eq!(
        state.floating_windows.get(&win_id).map(|w| w.width_px),
        Some(1920)
    );

    assert!(state.move_window_to_monitor(win_id, m1).is_ok());
    assert_eq!(
        state.floating_windows.get(&win_id).map(|w| w.monitor_id),
        Some(m1)
    );

    let z = match state.bring_to_front(win_id) {
        Ok(z) => z,
        Err(err) => panic!("bring_to_front failed: {err}"),
    };
    assert!(z >= 2);

    let redocked = match state.redock_window(win_id, m0) {
        Ok(studio) => studio,
        Err(err) => panic!("redock failed: {err}"),
    };
    assert_eq!(redocked, "vocoder_studio");
    assert!(!state.floating_windows.contains_key(&win_id));
}

#[test]
fn project_extra_fields_fnv1a_roundtrip_and_tamper_detection() {
    let project_name = match NonEmptyString::new("M13 窗口布局测试工程") {
        Ok(n) => n,
        Err(err) => panic!("project name failed: {err}"),
    };
    let bpm = match BpmMilli::new(120_000) {
        Ok(b) => b,
        Err(err) => panic!("bpm failed: {err}"),
    };
    let sig = match TimeSignature::new(4, BeatUnit::Quarter) {
        Ok(s) => s,
        Err(err) => panic!("sig failed: {err}"),
    };
    let mut project = Project::new(project_name, Timebase::new(bpm, sig));
    let state = WindowLayoutState::from_preset(WindowLayoutPresetKind::TripleScreenMastering);

    assert!(save_window_layout_to_project(&mut project, &state).is_ok());
    assert!(
        project
            .extra_fields
            .contains_key(STUDIO_WINDOW_LAYOUT_EXTENSION_KEY)
    );

    let loaded = match load_window_layout_from_project(&project) {
        Ok(Some(s)) => s,
        Ok(None) => panic!("expected stored layout"),
        Err(err) => panic!("load failed: {err}"),
    };
    assert_eq!(loaded, state.normalized());

    if let Some(entry) = project
        .extra_fields
        .get_mut(STUDIO_WINDOW_LAYOUT_EXTENSION_KEY)
        && let Some(obj) = entry.as_object_mut()
    {
        obj.insert(
            "checksum_fnv1a_64".to_owned(),
            serde_json::Value::String("0000000000000000".to_owned()),
        );
    }
    let tampered = load_window_layout_from_project(&project);
    assert!(matches!(
        tampered,
        Err(WindowLayoutError::ChecksumMismatch { .. })
    ));
}

#[test]
fn json_roundtrip_and_nested_split_geometry() {
    let state = WindowLayoutState::from_preset(WindowLayoutPresetKind::FloatingInspector);
    let raw = match encode_layout_json(&state) {
        Ok(s) => s,
        Err(err) => panic!("encode failed: {err}"),
    };
    let decoded = match decode_layout_json(&raw) {
        Ok(s) => s,
        Err(err) => panic!("decode failed: {err}"),
    };
    assert_eq!(decoded, state.normalized());

    let nested = DockNode::split(
        SplitAxis::Horizontal,
        400,
        DockNode::tab_group(PaneId::new(1), vec!["a".to_owned()], 0),
        DockNode::split(
            SplitAxis::Vertical,
            600,
            DockNode::tab_group(PaneId::new(2), vec!["b".to_owned()], 0),
            DockNode::tab_group(PaneId::new(3), vec!["c".to_owned()], 0),
        ),
    );
    let rects = resolve_dock_rects(&nested, DockRect::new(0.0, 0.0, 1280.0, 720.0), 8.0);
    assert_eq!(rects.len(), 3);
    for rect in rects.values() {
        assert!(rect.width > 0.0 && rect.height > 0.0);
        assert!(rect.right() <= 1280.01 && rect.bottom() <= 720.01);
    }
}
