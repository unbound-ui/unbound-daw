mod views {
    pub use unbound_daw::views::studio_theme;

    #[path = "../src/views/polar_panner_canvas_ui/mod.rs"]
    pub mod polar_panner_canvas_ui;
}

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::polar_panner_canvas_ui::copy::{
    COPY_FOOTER_OBJECTS_PREFIX, COPY_FOOTER_TRAIL_PREFIX, COPY_HEAD_YAW_PREFIX,
    COPY_LAYOUT_FALLBACK, COPY_LAYOUT_PREFIX, COPY_OBJECT_FALLBACK, COPY_UNIT_DEG, format_degrees,
    format_footer_objects, format_footer_trail, format_head_yaw_badge, format_layout_badge,
    format_object_display_name, format_ratio_percent,
};
use crate::views::polar_panner_canvas_ui::model::{
    MIN_VIEWPORT_H, MIN_VIEWPORT_W, clamp_elevation_deg, clamp_unit, elevation_to_arc_point,
    polar_to_disc_point, sanitize_finite, sanitize_viewport_dim, trail_coord_to_disc_point,
    wrap_azimuth_deg,
};
use crate::views::polar_panner_canvas_ui::{
    MAX_POLAR_PANNER_CANVAS_PRIMITIVES, MAX_TRAIL_POINTS, MAX_VISIBLE_POLAR_OBJECTS,
    PolarObjectMarkerView, PolarPannerCanvasViewModel, UI_COPY_CATALOG,
    build_polar_panner_canvas_draw_list,
};
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

fn make_object(index: usize, selected: bool, muted: bool) -> PolarObjectMarkerView {
    let az = -168.0 + (index as f32 * 13.5);
    let el = -70.0 + ((index % 8) as f32 * 20.0);
    let dist = 0.2 + ((index % 5) as f32 * 0.18);
    let spread = 0.1 + ((index % 6) as f32 * 0.15);
    PolarObjectMarkerView {
        object_id: format!("suite-obj-{index}"),
        display_name: format!("声像{}", index + 1),
        azimuth_deg: az,
        elevation_deg: el,
        distance_norm: dist,
        spread,
        selected,
        muted,
    }
}

fn make_view_model(
    theme_id: DawThemeId,
    object_count: usize,
    trail_count: usize,
) -> PolarPannerCanvasViewModel {
    let mut objects = Vec::with_capacity(object_count);
    for idx in 0..object_count {
        objects.push(make_object(idx, idx == 0, idx % 6 == 5));
    }
    let mut trail_points = Vec::with_capacity(trail_count);
    for idx in 0..trail_count {
        let phase = idx as f32 * 0.15;
        trail_points.push((phase.sin() * 0.78, phase.cos() * 0.72));
    }
    PolarPannerCanvasViewModel {
        theme_id,
        layout_label: "全景声 7.1.4".to_owned(),
        binaural_enabled: true,
        head_yaw_deg: 18.0,
        objects,
        trail_points,
    }
}

fn approx_eq(a: f32, b: f32, eps: f32) -> bool {
    (a - b).abs() <= eps
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

fn rect_is_finite(rect: Rect) -> bool {
    rect.origin.x.is_finite()
        && rect.origin.y.is_finite()
        && rect.size.x.is_finite()
        && rect.size.y.is_finite()
        && rect.size.x >= 0.0
        && rect.size.y >= 0.0
}

fn command_geometry_is_finite(cmd: &Draw2dCommand) -> bool {
    match cmd {
        Draw2dCommand::RoundedRect {
            rect,
            radii,
            stroke_width,
            opacity,
            ..
        } => {
            rect_is_finite(*rect)
                && radii.iter().all(|r| r.is_finite() && *r >= 0.0)
                && stroke_width.is_finite()
                && opacity.is_finite()
        }
        Draw2dCommand::Circle {
            center,
            radius,
            stroke_width,
            opacity,
            ..
        } => {
            center.x.is_finite()
                && center.y.is_finite()
                && radius.is_finite()
                && *radius >= 0.0
                && stroke_width.is_finite()
                && opacity.is_finite()
        }
        Draw2dCommand::Line {
            start,
            end,
            width,
            opacity,
            ..
        } => {
            start.x.is_finite()
                && start.y.is_finite()
                && end.x.is_finite()
                && end.y.is_finite()
                && width.is_finite()
                && opacity.is_finite()
        }
        Draw2dCommand::Polyline {
            points,
            width,
            opacity,
            ..
        } => {
            points.iter().all(|p| p.x.is_finite() && p.y.is_finite())
                && width.is_finite()
                && opacity.is_finite()
        }
        _ => true,
    }
}

fn hit_test_polar_disc(
    objects: &[PolarObjectMarkerView],
    center: Vec2,
    radius: f32,
    pointer: Vec2,
    hit_radius: f32,
) -> Option<usize> {
    let mut best: Option<(usize, f32)> = None;
    let limit_sq = hit_radius * hit_radius;
    for (idx, obj) in objects.iter().enumerate() {
        let projected = polar_to_disc_point(center, radius, obj.azimuth_deg, obj.distance_norm);
        let dx = pointer.x - projected.x;
        let dy = pointer.y - projected.y;
        let dist_sq = dx * dx + dy * dy;
        if dist_sq <= limit_sq {
            let replace = match best {
                Some((_, best_sq)) => dist_sq < best_sq,
                None => true,
            };
            if replace {
                best = Some((idx, dist_sq));
            }
        }
    }
    best.map(|(idx, _)| idx)
}

#[test]
fn suite_renders_all_four_themes_and_matches_lcd_contract() {
    let themes = DawThemeId::ALL;
    assert_eq!(themes.len(), 4);

    let mut root_fills = Vec::with_capacity(4);
    for theme in themes {
        let tokens = StudioThemeTokens::for_theme(theme);
        let vm = make_view_model(theme, 8, 16);
        let (cmds, stats) = build_polar_panner_canvas_draw_list(&vm, 1120.0, 640.0);

        assert_eq!(stats.theme_id, theme);
        assert_eq!(stats.rendered_object_count, 8);
        assert_eq!(stats.primitive_count, cmds.len());
        assert!(stats.primitive_count > 40);
        assert!(stats.primitive_count <= MAX_POLAR_PANNER_CANVAS_PRIMITIVES);

        let target_lcd_bg = tokens.lcd.background.to_draw2d();
        let target_lcd_border = tokens.lcd.border.to_draw2d();
        let lcd_panel_count = cmds
            .iter()
            .filter(|cmd| match cmd {
                Draw2dCommand::RoundedRect { fill, stroke, .. } => {
                    *fill == target_lcd_bg && *stroke == target_lcd_border
                }
                _ => false,
            })
            .count();
        assert!(lcd_panel_count >= 1);

        assert_ne!(tokens.lcd.primary_digits, tokens.lcd.background);
        assert_ne!(tokens.lcd.secondary_label, tokens.lcd.background);
        assert!(tokens.lcd.active_glow.a > 0);

        if let Some(Draw2dCommand::RoundedRect { fill, .. }) = cmds.first() {
            root_fills.push(format!("{fill:?}"));
        }
    }

    assert_eq!(root_fills.len(), 4);
    for i in 0..root_fills.len() {
        for j in (i + 1)..root_fills.len() {
            assert_ne!(root_fills[i], root_fills[j]);
        }
    }
}

#[test]
fn suite_enforces_primitive_budget_and_viewport_minimum_at_full_load() {
    let exact_vm = make_view_model(DawThemeId::Dark, MAX_VISIBLE_POLAR_OBJECTS, MAX_TRAIL_POINTS);
    let (exact_cmds, exact_stats) = build_polar_panner_canvas_draw_list(&exact_vm, 1280.0, 720.0);
    assert_eq!(exact_stats.rendered_object_count, MAX_VISIBLE_POLAR_OBJECTS);
    assert_eq!(exact_cmds.len(), exact_stats.primitive_count);
    assert!(exact_stats.primitive_count <= MAX_POLAR_PANNER_CANVAS_PRIMITIVES);

    let overflow_vm = make_view_model(
        DawThemeId::WarmAnalog,
        MAX_VISIBLE_POLAR_OBJECTS + 16,
        MAX_TRAIL_POINTS + 64,
    );
    let (overflow_cmds, overflow_stats) =
        build_polar_panner_canvas_draw_list(&overflow_vm, 100.0, 80.0);
    assert_eq!(
        overflow_stats.rendered_object_count,
        MAX_VISIBLE_POLAR_OBJECTS
    );
    assert_eq!(overflow_cmds.len(), overflow_stats.primitive_count);
    assert!(overflow_stats.primitive_count <= MAX_POLAR_PANNER_CANVAS_PRIMITIVES);

    if let Some(Draw2dCommand::RoundedRect { rect, .. }) = overflow_cmds.first() {
        assert_eq!(*rect, Rect::new(0.0, 0.0, MIN_VIEWPORT_W, MIN_VIEWPORT_H));
    } else {
        assert!(false);
    }
}

#[test]
fn suite_uses_token_none_for_transparent_strokes_and_focus_ring_fill() {
    let vm = make_view_model(DawThemeId::Dark, 6, 12);
    let (cmds, _) = build_polar_panner_canvas_draw_list(&vm, 960.0, 560.0);

    let transparent_stroke_count = cmds
        .iter()
        .filter(|cmd| match cmd {
            Draw2dCommand::Circle { stroke, .. } | Draw2dCommand::RoundedRect { stroke, .. } => {
                *stroke == Draw2dColor::Token(Token::NONE)
            }
            _ => false,
        })
        .count();
    assert!(transparent_stroke_count > 0);

    let transparent_fill_count = cmds
        .iter()
        .filter(|cmd| match cmd {
            Draw2dCommand::Circle { fill, .. } => *fill == Draw2dColor::Token(Token::NONE),
            _ => false,
        })
        .count();
    assert!(transparent_fill_count >= 3);
}

#[test]
fn suite_sanitizes_non_finite_values_and_keeps_geometry_finite() {
    assert_eq!(sanitize_finite(f32::NAN, 7.0), 7.0);
    assert_eq!(sanitize_finite(f32::INFINITY, -3.0), -3.0);
    assert_eq!(sanitize_finite(f32::NEG_INFINITY, 2.0), 2.0);
    assert_eq!(sanitize_finite(42.0, 0.0), 42.0);

    assert_eq!(sanitize_viewport_dim(f32::NAN, MIN_VIEWPORT_W), MIN_VIEWPORT_W);
    assert_eq!(sanitize_viewport_dim(-50.0, MIN_VIEWPORT_H), MIN_VIEWPORT_H);
    assert_eq!(sanitize_viewport_dim(900.0, MIN_VIEWPORT_W), 900.0);

    assert_eq!(wrap_azimuth_deg(f32::NAN), 0.0);
    assert_eq!(wrap_azimuth_deg(f32::INFINITY), 0.0);
    assert!(approx_eq(wrap_azimuth_deg(-180.0), 180.0, 1e-4));
    assert!(approx_eq(wrap_azimuth_deg(540.0), 180.0, 1e-4));
    assert!(approx_eq(wrap_azimuth_deg(-270.0), 90.0, 1e-4));

    assert_eq!(clamp_elevation_deg(f32::NAN), 0.0);
    assert_eq!(clamp_elevation_deg(f32::INFINITY), 0.0);
    assert_eq!(clamp_elevation_deg(120.0), 90.0);
    assert_eq!(clamp_elevation_deg(-120.0), -90.0);

    assert_eq!(clamp_unit(f32::NAN), 0.0);
    assert_eq!(clamp_unit(-1.5), 0.0);
    assert_eq!(clamp_unit(2.5), 1.0);

    let vm = PolarPannerCanvasViewModel {
        theme_id: DawThemeId::HighContrast,
        layout_label: "异常清洗测试".to_owned(),
        binaural_enabled: true,
        head_yaw_deg: f32::NEG_INFINITY,
        objects: vec![PolarObjectMarkerView {
            object_id: "non-finite".to_owned(),
            display_name: "异常声源".to_owned(),
            azimuth_deg: f32::NAN,
            elevation_deg: f32::INFINITY,
            distance_norm: f32::NEG_INFINITY,
            spread: f32::NAN,
            selected: true,
            muted: false,
        }],
        trail_points: vec![(f32::NAN, f32::INFINITY), (12.0, -12.0), (0.2, 0.3)],
    };
    let (cmds, stats) = build_polar_panner_canvas_draw_list(&vm, f32::NAN, f32::NEG_INFINITY);
    assert_eq!(stats.rendered_object_count, 1);
    assert!(stats.primitive_count <= MAX_POLAR_PANNER_CANVAS_PRIMITIVES);
    assert!(cmds.iter().all(command_geometry_is_finite));
}

#[test]
fn suite_projects_polar_elevation_trail_and_hit_tests_markers() {
    let center = Vec2::new(200.0, 220.0);
    let radius = 100.0;

    let front = polar_to_disc_point(center, radius, 0.0, 1.0);
    let right = polar_to_disc_point(center, radius, 90.0, 1.0);
    let back = polar_to_disc_point(center, radius, 180.0, 1.0);
    let left = polar_to_disc_point(center, radius, -90.0, 1.0);
    let wrapped_right = polar_to_disc_point(center, radius, -270.0, 1.0);

    assert!(approx_eq(front.x, 200.0, 1e-3) && approx_eq(front.y, 120.0, 1e-3));
    assert!(approx_eq(right.x, 300.0, 1e-3) && approx_eq(right.y, 220.0, 1e-3));
    assert!(approx_eq(back.x, 200.0, 1e-3) && approx_eq(back.y, 320.0, 1e-3));
    assert!(approx_eq(left.x, 100.0, 1e-3) && approx_eq(left.y, 220.0, 1e-3));
    assert!(approx_eq(wrapped_right.x, right.x, 1e-3) && approx_eq(wrapped_right.y, right.y, 1e-3));

    let origin = Vec2::new(50.0, 150.0);
    let horizon = elevation_to_arc_point(origin, radius, 0.0, 1.0);
    let zenith = elevation_to_arc_point(origin, radius, 90.0, 1.0);
    let nadir = elevation_to_arc_point(origin, radius, -90.0, 1.0);
    let clamped_min = elevation_to_arc_point(origin, radius, 0.0, 0.0);

    assert!(approx_eq(horizon.x, 150.0, 1e-3) && approx_eq(horizon.y, 150.0, 1e-3));
    assert!(approx_eq(zenith.x, 50.0, 1e-3) && approx_eq(zenith.y, 50.0, 1e-3));
    assert!(approx_eq(nadir.x, 50.0, 1e-3) && approx_eq(nadir.y, 250.0, 1e-3));
    assert!(approx_eq(clamped_min.x, 68.0, 1e-3) && approx_eq(clamped_min.y, 150.0, 1e-3));

    let trail_nan = trail_coord_to_disc_point(center, radius, (f32::NAN, f32::INFINITY));
    assert!(approx_eq(trail_nan.x, center.x, 1e-3) && approx_eq(trail_nan.y, center.y, 1e-3));
    let trail_outer = trail_coord_to_disc_point(center, radius, (1.0, 1.0));
    let outer_dx = trail_outer.x - center.x;
    let outer_dy = trail_outer.y - center.y;
    assert!(approx_eq((outer_dx * outer_dx + outer_dy * outer_dy).sqrt(), radius, 1e-2));

    let objects = vec![
        PolarObjectMarkerView {
            object_id: "front".to_owned(),
            display_name: "前方声源".to_owned(),
            azimuth_deg: 0.0,
            elevation_deg: 0.0,
            distance_norm: 0.8,
            spread: 0.2,
            selected: true,
            muted: false,
        },
        PolarObjectMarkerView {
            object_id: "right".to_owned(),
            display_name: "右侧声源".to_owned(),
            azimuth_deg: 90.0,
            elevation_deg: 0.0,
            distance_norm: 0.8,
            spread: 0.2,
            selected: false,
            muted: false,
        },
    ];
    let p_front = polar_to_disc_point(center, radius, 0.0, 0.8);
    let p_right = polar_to_disc_point(center, radius, 90.0, 0.8);

    assert_eq!(
        hit_test_polar_disc(&objects, center, radius, Vec2::new(p_front.x + 2.0, p_front.y), 12.0),
        Some(0)
    );
    assert_eq!(
        hit_test_polar_disc(&objects, center, radius, Vec2::new(p_right.x - 1.5, p_right.y), 12.0),
        Some(1)
    );
    assert_eq!(hit_test_polar_disc(&objects, center, radius, center, 12.0), None);
}

#[test]
fn suite_validates_pure_simplified_chinese_copy_catalog_and_formatters() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let banned = [
        concat!("PR", "#"),
        concat!("Issue", "#"),
        concat!("M15", "-Y"),
        concat!("M15", "-W"),
        concat!("SPATIAL", "MIX"),
        concat!("polar_", "panner"),
    ];

    for (idx, &(key, value)) in UI_COPY_CATALOG.iter().enumerate() {
        assert!(!key.trim().is_empty());
        assert!(!value.trim().is_empty());
        assert!(contains_cjk(value));
        assert!(!value.chars().any(|ch| ch.is_ascii_alphabetic()));
        for token in banned {
            assert!(!value.contains(token));
        }
        for &(other_key, _) in &UI_COPY_CATALOG[(idx + 1)..] {
            assert_ne!(key, other_key);
        }
    }

    assert_eq!(
        format_layout_badge("   "),
        format!("{COPY_LAYOUT_PREFIX}{COPY_LAYOUT_FALLBACK}")
    );
    assert_eq!(
        format_head_yaw_badge(f32::NAN),
        format!("{COPY_HEAD_YAW_PREFIX}+0{COPY_UNIT_DEG}")
    );
    assert_eq!(
        format_degrees(f32::INFINITY),
        format!("+0.0{COPY_UNIT_DEG}")
    );
    assert_eq!(format_ratio_percent(f32::NAN), "0%");
    assert_eq!(format_ratio_percent(1.4), "100%");
    assert_eq!(format_object_display_name(""), COPY_OBJECT_FALLBACK);
    assert_eq!(
        format_footer_objects(4, 12),
        format!("{COPY_FOOTER_OBJECTS_PREFIX}4/12")
    );
    assert_eq!(
        format_footer_trail(16),
        format!("{COPY_FOOTER_TRAIL_PREFIX}16")
    );
}

#[test]
fn suite_source_files_comply_with_redlines() {
    let files = [
        ("polar_panner_canvas_ui_suite.rs", include_str!("polar_panner_canvas_ui_suite.rs")),
        ("mod.rs", include_str!("../src/views/polar_panner_canvas_ui/mod.rs")),
        ("copy.rs", include_str!("../src/views/polar_panner_canvas_ui/copy.rs")),
        ("model.rs", include_str!("../src/views/polar_panner_canvas_ui/model.rs")),
        ("render.rs", include_str!("../src/views/polar_panner_canvas_ui/render.rs")),
    ];
    let banned = [
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("Draw2dColor::", "Rgba"),
        concat!("/", "/"),
        concat!("/", "*"),
        concat!("un", "wrap"),
        concat!("ex", "pect"),
        concat!("pa", "nic!"),
        concat!("to", "do!"),
        concat!("unimple", "mented!"),
    ];
    for (name, content) in files {
        for needle in banned {
            assert!(!content.contains(needle), "{name}:{needle}");
        }
    }
}
