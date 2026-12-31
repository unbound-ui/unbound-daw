use unbound_daw_core::automation_pro::ProCurveKind;

use crate::views::studio_theme::DawThemeId;

use super::copy::UI_COPY_CATALOG;
use super::render::{render_automation_envelope_draw2d, render_automation_envelope_with_stats};
use super::state::{
    AutomationEnvelopeViewModel, AutomationWriteMode, EnvelopeUiError, MAX_DRAW2D_COMMANDS_BUDGET,
    MAX_VISIBLE_NODES,
};

#[test]
fn renders_all_four_themes_within_primitive_budget() {
    let model = AutomationEnvelopeViewModel::new_demo(DawThemeId::Dark);
    for theme in DawThemeId::ALL {
        let (cmds, stats) = render_automation_envelope_with_stats(&model, theme, 1280.0, 720.0);
        assert!(!cmds.is_empty());
        assert_eq!(stats.primitive_count, cmds.len());
        assert!(stats.within_budget);
        assert!(stats.primitive_count <= MAX_DRAW2D_COMMANDS_BUDGET);
        assert!(stats.curve_segment_count > 0);
        assert_eq!(stats.node_count, model.nodes.len());
        assert_eq!(stats.lane_count, model.lanes.len());
    }
}

#[test]
fn respects_budget_cap_under_max_visible_nodes() {
    let mut model = AutomationEnvelopeViewModel::new_demo(DawThemeId::Dark);
    model.nodes.clear();
    model.next_node_id = 1;
    for idx in 0..MAX_VISIBLE_NODES {
        let tick = (idx as u64) * 240;
        let value = (idx % 10) as f64 / 9.0;
        let curve = if idx % 3 == 0 {
            ProCurveKind::SCurve { steepness: 0.4 }
        } else {
            ProCurveKind::Linear
        };
        let added = model.add_node(tick, value, curve);
        assert!(added.is_ok());
    }
    model.visible_start_tick = 0;
    model.visible_end_tick = (MAX_VISIBLE_NODES as u64) * 240;

    let (cmds, stats) =
        render_automation_envelope_with_stats(&model, DawThemeId::HighContrast, 1280.0, 720.0);
    assert!(stats.within_budget);
    assert!(cmds.len() <= MAX_DRAW2D_COMMANDS_BUDGET);
}

#[test]
fn supports_node_crud_and_rejects_invalid_inputs() {
    let mut model = AutomationEnvelopeViewModel::new_demo(DawThemeId::Light);
    let initial_len = model.nodes.len();

    assert_eq!(
        model.add_node(1200, f64::NAN, ProCurveKind::Linear),
        Err(EnvelopeUiError::NonFiniteValue)
    );
    assert_eq!(
        model.add_node(1200, 0.5, ProCurveKind::Exponential { tension: 2.5 }),
        Err(EnvelopeUiError::InvalidCurve)
    );

    let new_id = model.add_node(1440, 0.55, ProCurveKind::Linear);
    assert!(new_id.is_ok());
    let id = match new_id {
        Ok(value) => value,
        Err(_) => return,
    };
    assert_eq!(model.nodes.len(), initial_len + 1);
    assert_eq!(model.selected_node().map(|node| node.id), Some(id));

    assert_eq!(model.update_node_value(id, 0.8), Ok(()));
    assert_eq!(
        model.update_node_value(id, f64::INFINITY),
        Err(EnvelopeUiError::NonFiniteValue)
    );
    assert_eq!(model.update_node_curve(id, ProCurveKind::Step), Ok(()));
    assert_eq!(model.remove_node(1), Err(EnvelopeUiError::NodeLocked));
    assert_eq!(model.remove_node(id), Ok(()));
    assert_eq!(model.nodes.len(), initial_len);
}

#[test]
fn handles_mode_transitions_touch_and_trim_offset() {
    let mut model = AutomationEnvelopeViewModel::new_demo(DawThemeId::WarmAnalog);
    model.set_mode(AutomationWriteMode::Read);
    model.set_touch_active(true);
    assert!(!model.is_recording_pass);
    assert!(!model.override_active);

    model.set_mode(AutomationWriteMode::Touch);
    model.set_touch_active(true);
    assert!(model.is_recording_pass);
    assert!(model.override_active);

    model.set_touch_active(false);
    assert!(!model.is_recording_pass);

    model.set_mode(AutomationWriteMode::Trim);
    assert_eq!(
        model.set_trim_offset(f64::NAN),
        Err(EnvelopeUiError::NonFiniteValue)
    );
    assert_eq!(
        model.set_trim_offset(1.5),
        Err(EnvelopeUiError::InvalidTrimOffset)
    );
    assert_eq!(model.set_trim_offset(0.1), Ok(()));
    let evaluated = model.evaluate_at_tick(0);
    assert!((evaluated - 0.35).abs() < 1e-6);
}

#[test]
fn renders_default_theme_and_non_finite_dimensions_safely() {
    let model = AutomationEnvelopeViewModel::new_demo(DawThemeId::Dark);
    let cmds = render_automation_envelope_draw2d(&model, f32::NAN, f32::INFINITY);
    assert!(!cmds.is_empty());
    assert!(cmds.len() <= MAX_DRAW2D_COMMANDS_BUDGET);
}

#[test]
fn ui_copy_catalog_is_non_empty_and_simplified_chinese() {
    assert!(!UI_COPY_CATALOG.is_empty());
    for item in UI_COPY_CATALOG {
        assert!(!item.trim().is_empty());
        assert!(
            item.chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch))
        );
    }
}
