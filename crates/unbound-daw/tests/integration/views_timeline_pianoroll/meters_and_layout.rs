use unbound_daw::bridge::SynthParamKey;
use unbound_daw::views::layout::{BottomDrawerTab, WorkspaceLayoutState};
use unbound_daw::views::meters::{
    METER_FALLOFF_DB_PER_SEC, METER_HOLD_DURATION_SECS, METER_SCALE_TICKS_DBFS, MeterHoldState,
    StereoMeterHoldState, build_meter_draw_commands, dbfs_segment_token, dbfs_to_meter_norm,
    format_dbfs, linear_to_dbfs,
};
use unbound_daw::views::whitebox::{
    default_synth_param, parse_inline_param_value, step_synth_param,
};
use unbound_ui::theme::Token;

#[test]
fn logarithmic_dbfs_meter_scale_colors_and_peak_hold() {
    let norms: Vec<f32> = METER_SCALE_TICKS_DBFS
        .iter()
        .map(|&db| dbfs_to_meter_norm(db))
        .collect();
    for pair in norms.windows(2) {
        assert!(pair[1] > pair[0]);
    }
    assert_eq!(norms[0], 0.0);
    assert!((norms[4] - 1.0).abs() < 1e-5);

    let norm_neg16_6 = dbfs_to_meter_norm(-16.6);
    assert!(norm_neg16_6 > 0.45 && norm_neg16_6 < 0.65);

    assert_eq!(dbfs_segment_token(-24.0), Token::SUCCESS);
    assert_eq!(dbfs_segment_token(-12.0), Token::WARNING);
    assert_eq!(dbfs_segment_token(-6.0), Token::WARNING);
    assert_eq!(dbfs_segment_token(-3.0), Token::ERROR);
    assert_eq!(dbfs_segment_token(0.0), Token::ERROR);

    assert_eq!(format_dbfs(linear_to_dbfs(0.0)), "-∞ dB");
    assert_eq!(format_dbfs(-16.6), "-16.6 dB");

    let mut hold = MeterHoldState::default();
    hold.update(0.5, 0.016);
    let initial_hold = hold.hold_dbfs;
    assert!((initial_hold - (-6.0206)).abs() < 0.05);
    assert!(hold.is_active());

    hold.update(0.0, METER_HOLD_DURATION_SECS * 0.5);
    assert!((hold.hold_dbfs - initial_hold).abs() < 1e-4);

    hold.update(0.0, METER_HOLD_DURATION_SECS);
    let expected_drop = METER_FALLOFF_DB_PER_SEC * (METER_HOLD_DURATION_SECS * 0.5);
    assert!((hold.hold_dbfs - (initial_hold - expected_drop)).abs() < 0.25);

    hold.update(0.0, 5.0);
    assert!(!hold.is_active());

    let mut stereo = StereoMeterHoldState::default();
    stereo.update(1.05, 0.25, 0.016);
    assert!(stereo.left.clipped);
    assert!(!stereo.right.clipped);
    stereo.reset_clip();
    assert!(!stereo.left.clipped);

    let cmds = build_meter_draw_commands(0.5, 0.25, 0.3, 0.15, Some(&stereo), 148.0, 320.0);
    assert!(cmds.len() >= 10);
}

#[test]
fn whitebox_fine_step_reset_inline_parse_and_layout_drawer() {
    let default_cutoff = default_synth_param(SynthParamKey::CutoffHz);
    let coarse = step_synth_param(SynthParamKey::CutoffHz, default_cutoff, 1.0, false);
    let fine = step_synth_param(SynthParamKey::CutoffHz, default_cutoff, 1.0, true);
    assert!((coarse - default_cutoff) > (fine - default_cutoff) * 9.0);

    assert_eq!(
        parse_inline_param_value(SynthParamKey::CutoffHz, "3200 Hz"),
        Some(3200.0)
    );
    assert_eq!(
        parse_inline_param_value(SynthParamKey::Sustain, "50%"),
        Some(0.5)
    );
    assert_eq!(
        parse_inline_param_value(SynthParamKey::Resonance, "nan"),
        None
    );

    let mut layout = WorkspaceLayoutState::default();
    let open_geom = layout.compute_panel_rects(1280.0, 800.0);
    layout.toggle_bottom_drawer();
    let collapsed_geom = layout.compute_panel_rects(1280.0, 800.0);
    assert!(collapsed_geom.timeline_height > open_geom.timeline_height);

    layout.select_bottom_tab(BottomDrawerTab::Mixer);
    assert!(layout.bottom_drawer_open);
    assert_eq!(layout.bottom_drawer_tab, BottomDrawerTab::Mixer);
}
