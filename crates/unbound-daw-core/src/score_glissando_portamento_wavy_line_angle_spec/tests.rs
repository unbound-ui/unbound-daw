use super::{
    GlissandoConfig, GlissandoKind, GlissandoLayoutError, GlissandoRegistry, LineStyle, NoteAnchor,
    ObstacleBox, ObstacleKind, Point2d, Rect2d, build_wavy_segments,
    compute_accidental_clearance_offset_sp, compute_dot_clearance_offset_sp,
    compute_layout_fingerprint, compute_rotated_label, layout_glissando,
    normalize_reading_angle_deg, segment_intersects_rect,
};

fn sample_anchor(id: u64, x_sp: f64, y_sp: f64, dot_count: u8, has_accidental: bool) -> NoteAnchor {
    NoteAnchor {
        id,
        x_sp,
        y_sp,
        notehead_width_sp: 1.2,
        notehead_height_sp: 1.0,
        dot_count,
        dot_width_sp: 0.35,
        dot_gap_sp: 0.25,
        has_accidental,
        accidental_width_sp: 0.9,
    }
}

#[test]
fn straight_glissando_angle_and_label_rotation() {
    let cfg = GlissandoConfig::default();
    let start = sample_anchor(1, 0.0, 2.0, 0, false);
    let end = sample_anchor(2, 6.0, -2.0, 0, false);

    let layout = match layout_glissando(
        101,
        GlissandoKind::Glissando,
        LineStyle::Straight,
        &start,
        &end,
        &[],
        None,
        &cfg,
    ) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "预期直滑音排版成功，实际错误：{err}");
            return;
        }
    };

    assert!(layout.angle_deg < 0.0);
    assert!(layout.label.visible);
    assert_eq!(layout.label.text, "gliss.");
    assert!((layout.label.rotation_deg - layout.angle_deg).abs() < 1.0e-3);
    assert!(layout.wavy_segments.is_empty());
    assert_eq!(layout.fingerprint, compute_layout_fingerprint(&layout));
}

#[test]
fn wavy_glissando_and_short_span_error() {
    let cfg = GlissandoConfig::default();
    let start = sample_anchor(1, 0.0, 0.0, 0, false);
    let end = sample_anchor(2, 5.5, 1.5, 0, false);

    let layout = match layout_glissando(
        102,
        GlissandoKind::Portamento,
        LineStyle::Wavy,
        &start,
        &end,
        &[],
        Some("port."),
        &cfg,
    ) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "预期波浪滑音排版成功，实际错误：{err}");
            return;
        }
    };

    assert!(layout.wavy_segments.len() >= 2);
    assert_eq!(layout.label.text, "port.");
    assert_eq!(layout.wavy_segments[0].half_cycle_sign, 1);
    assert_eq!(layout.wavy_segments[1].half_cycle_sign, -1);

    let p0 = Point2d {
        x_sp: 0.0,
        y_sp: 0.0,
    };
    let p1 = Point2d {
        x_sp: 0.5,
        y_sp: 0.0,
    };
    let err = build_wavy_segments(p0, p1, &cfg);
    assert!(matches!(
        err,
        Err(GlissandoLayoutError::SpanTooShortForWave { .. })
    ));
}

#[test]
fn dot_and_accidental_clearance_offsets() {
    let cfg = GlissandoConfig::default();
    let dotted = sample_anchor(1, 0.0, 0.0, 2, false);
    let accidental = sample_anchor(2, 8.0, -1.0, 0, true);

    let dot_offset = compute_dot_clearance_offset_sp(&dotted, &cfg);
    let acc_offset = compute_accidental_clearance_offset_sp(&accidental, &cfg);
    assert!(dot_offset > 1.0);
    assert!(acc_offset > 1.0);

    let layout = match layout_glissando(
        103,
        GlissandoKind::Glissando,
        LineStyle::Straight,
        &dotted,
        &accidental,
        &[],
        None,
        &cfg,
    ) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "预期附点与变音避让排版成功，实际错误：{err}");
            return;
        }
    };

    assert!((layout.avoidance.start_x_shift_sp - dot_offset).abs() < 1.0e-6);
    assert!((layout.avoidance.end_x_shift_sp + acc_offset).abs() < 1.0e-6);
    assert!(layout.avoidance.dot_cleared);
    assert!(layout.avoidance.accidental_cleared);
}

#[test]
fn obstacle_collision_y_shift_avoidance() {
    let cfg = GlissandoConfig::default();
    let start = sample_anchor(1, 0.0, 0.0, 0, false);
    let end = sample_anchor(2, 6.0, 0.0, 0, false);

    let bounds = match Rect2d::new(2.5, -0.25, 3.5, 0.25) {
        Ok(r) => r,
        Err(err) => {
            assert!(false, "构建障碍物包围盒失败：{err}");
            return;
        }
    };
    let obstacle = ObstacleBox {
        id: 77,
        kind: ObstacleKind::AugmentationDot,
        bounds,
        extra_margin_sp: 0.05,
    };

    assert!(segment_intersects_rect(
        Point2d {
            x_sp: 1.0,
            y_sp: 0.0
        },
        Point2d {
            x_sp: 5.0,
            y_sp: 0.0
        },
        &bounds
    ));

    let layout = match layout_glissando(
        104,
        GlissandoKind::Glissando,
        LineStyle::Straight,
        &start,
        &end,
        &[obstacle],
        None,
        &cfg,
    ) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "预期避让障碍物成功，实际错误：{err}");
            return;
        }
    };

    assert!(layout.avoidance.y_shift_sp.abs() > 0.0);
    assert!(layout.avoidance.avoided_obstacle_ids.contains(&77));
    assert!(layout.avoidance.unresolved_collision_ids.is_empty());
}

#[test]
fn label_reading_angle_normalization_and_short_visibility() {
    assert!((normalize_reading_angle_deg(150.0) - (-30.0)).abs() < 1.0e-6);
    assert!((normalize_reading_angle_deg(-135.0) - 45.0).abs() < 1.0e-6);

    let mut cfg = GlissandoConfig::default();
    cfg.label_max_rotation_deg = 45.0;
    let short_start = Point2d {
        x_sp: 0.0,
        y_sp: 0.0,
    };
    let short_end = Point2d {
        x_sp: 1.2,
        y_sp: 0.4,
    };
    let short_label = match compute_rotated_label(
        GlissandoKind::Glissando,
        LineStyle::Straight,
        short_start,
        short_end,
        None,
        &cfg,
    ) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "预期短线文本计算成功，实际错误：{err}");
            return;
        }
    };
    assert!(!short_label.visible);

    let steep_end = Point2d {
        x_sp: 1.0,
        y_sp: 6.0,
    };
    let steep_label = match compute_rotated_label(
        GlissandoKind::Glissando,
        LineStyle::Wavy,
        short_start,
        steep_end,
        None,
        &cfg,
    ) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "预期陡峭滑音文本限幅成功，实际错误：{err}");
            return;
        }
    };
    assert!((steep_label.rotation_deg - 45.0).abs() < 1.0e-6);
}

#[test]
fn excessive_angle_rejection_and_degenerate_span() {
    let mut cfg = GlissandoConfig::default();
    cfg.reject_excessive_angle = true;
    cfg.max_abs_angle_deg = 50.0;

    let start = sample_anchor(1, 0.0, 0.0, 0, false);
    let steep_end = sample_anchor(2, 3.0, 8.0, 0, false);
    let err = layout_glissando(
        105,
        GlissandoKind::Glissando,
        LineStyle::Straight,
        &start,
        &steep_end,
        &[],
        None,
        &cfg,
    );
    assert!(matches!(
        err,
        Err(GlissandoLayoutError::ExcessiveAngle { .. })
    ));

    let too_close = sample_anchor(3, 1.5, 0.0, 0, false);
    let span_err = layout_glissando(
        106,
        GlissandoKind::Glissando,
        LineStyle::Straight,
        &start,
        &too_close,
        &[],
        None,
        &cfg,
    );
    assert!(matches!(
        span_err,
        Err(GlissandoLayoutError::DegenerateSpan { .. })
    ));
}

#[test]
fn registry_crud_locking_and_summary() {
    let cfg = GlissandoConfig::default();
    let start = sample_anchor(1, 0.0, 0.0, 1, false);
    let end = sample_anchor(2, 6.0, -1.5, 0, true);
    let l1 = match layout_glissando(
        1,
        GlissandoKind::Glissando,
        LineStyle::Straight,
        &start,
        &end,
        &[],
        None,
        &cfg,
    ) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "创建排版 1 失败：{err}");
            return;
        }
    };
    let l2 = match layout_glissando(
        2,
        GlissandoKind::Portamento,
        LineStyle::Wavy,
        &start,
        &end,
        &[],
        None,
        &cfg,
    ) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "创建排版 2 失败：{err}");
            return;
        }
    };

    let mut reg = GlissandoRegistry::new();
    assert!(reg.is_empty());
    assert!(reg.insert(l1.clone()).is_ok());
    assert!(matches!(
        reg.insert(l1.clone()),
        Err(GlissandoLayoutError::DuplicateLayoutId { id: 1 })
    ));
    assert!(reg.insert(l2).is_ok());
    assert_eq!(reg.len(), 2);

    assert!(reg.lock(1).is_ok());
    assert!(matches!(
        reg.update(l1.clone()),
        Err(GlissandoLayoutError::LayoutLocked { id: 1 })
    ));
    assert!(matches!(
        reg.remove(1),
        Err(GlissandoLayoutError::LayoutLocked { id: 1 })
    ));
    assert!(reg.unlock(1).is_ok());

    let summary = reg.summary();
    assert_eq!(summary.total_count, 2);
    assert_eq!(summary.straight_count, 1);
    assert_eq!(summary.wavy_count, 1);
    assert_eq!(summary.dot_cleared_count, 2);
    assert_eq!(summary.accidental_cleared_count, 2);

    assert!(reg.remove(1).is_ok());
    assert_eq!(reg.len(), 1);
    assert!(matches!(
        reg.remove(99),
        Err(GlissandoLayoutError::LayoutNotFound { id: 99 })
    ));
}
