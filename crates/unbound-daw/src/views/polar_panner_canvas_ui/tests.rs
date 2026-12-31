use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::polar_panner_canvas_ui::{
    MAX_POLAR_PANNER_CANVAS_PRIMITIVES, MAX_VISIBLE_POLAR_OBJECTS, PolarObjectMarkerView,
    PolarPannerCanvasViewModel, UI_COPY_CATALOG, build_polar_panner_canvas_draw_list,
};
use crate::views::studio_theme::ssot::DawThemeId;

fn sample_object(index: usize, selected: bool, muted: bool) -> PolarObjectMarkerView {
    let az = -165.0 + (index as f32 * 14.0);
    let el = -60.0 + ((index % 7) as f32 * 20.0);
    let dist = 0.25 + ((index % 4) as f32 * 0.22);
    let spread = 0.15 + ((index % 5) as f32 * 0.16);
    PolarObjectMarkerView {
        object_id: format!("obj-{index}"),
        display_name: format!("声源{}", index + 1),
        azimuth_deg: az,
        elevation_deg: el,
        distance_norm: dist,
        spread,
        selected,
        muted,
    }
}

fn sample_view_model(
    theme_id: DawThemeId,
    object_count: usize,
    trail_count: usize,
) -> PolarPannerCanvasViewModel {
    let mut objects = Vec::with_capacity(object_count);
    for idx in 0..object_count {
        objects.push(sample_object(idx, idx == 0, idx % 5 == 4));
    }
    let mut trail_points = Vec::with_capacity(trail_count);
    for idx in 0..trail_count {
        let t = idx as f32 * 0.18;
        trail_points.push((t.sin() * 0.72, t.cos() * 0.65));
    }
    PolarPannerCanvasViewModel {
        theme_id,
        layout_label: "全景声 7.1.4".to_owned(),
        binaural_enabled: true,
        head_yaw_deg: 12.5,
        objects,
        trail_points,
    }
}

fn contains_cjk(text: &str) -> bool {
    text.chars()
        .any(|ch| ('\u{4E00}'..='\u{9FFF}').contains(&ch))
}

#[test]
fn renders_all_four_themes_distinctly() {
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let mut first_fills = Vec::new();
    for theme in themes {
        let vm = sample_view_model(theme, 6, 12);
        let (cmds, stats) = build_polar_panner_canvas_draw_list(&vm, 960.0, 560.0);
        assert_eq!(stats.theme_id, theme);
        assert_eq!(stats.primitive_count, cmds.len());
        assert_eq!(stats.rendered_object_count, 6);
        assert!(stats.primitive_count > 40);
        assert!(stats.primitive_count <= MAX_POLAR_PANNER_CANVAS_PRIMITIVES);
        if let Some(Draw2dCommand::RoundedRect { fill, .. }) = cmds.first() {
            first_fills.push(format!("{fill:?}"));
        }
    }
    assert_eq!(first_fills.len(), 4);
    for i in 0..first_fills.len() {
        for j in (i + 1)..first_fills.len() {
            assert_ne!(first_fills[i], first_fills[j]);
        }
    }
}

#[test]
fn enforces_primitive_budget_at_full_load() {
    let vm = sample_view_model(DawThemeId::Dark, MAX_VISIBLE_POLAR_OBJECTS, 64);
    let (cmds, stats) = build_polar_panner_canvas_draw_list(&vm, 1280.0, 720.0);
    assert_eq!(stats.rendered_object_count, MAX_VISIBLE_POLAR_OBJECTS);
    assert_eq!(cmds.len(), stats.primitive_count);
    assert!(stats.primitive_count <= MAX_POLAR_PANNER_CANVAS_PRIMITIVES);
}

#[test]
fn caps_visible_objects_to_maximum() {
    let vm = sample_view_model(DawThemeId::WarmAnalog, 36, 10);
    let (_, stats) = build_polar_panner_canvas_draw_list(&vm, 1024.0, 640.0);
    assert_eq!(stats.rendered_object_count, MAX_VISIBLE_POLAR_OBJECTS);
    assert!(stats.primitive_count <= MAX_POLAR_PANNER_CANVAS_PRIMITIVES);
}

#[test]
fn renders_empty_scene_without_panic() {
    let vm = PolarPannerCanvasViewModel {
        theme_id: DawThemeId::Light,
        layout_label: String::new(),
        binaural_enabled: false,
        head_yaw_deg: 0.0,
        objects: Vec::new(),
        trail_points: Vec::new(),
    };
    let (cmds, stats) = build_polar_panner_canvas_draw_list(&vm, 800.0, 500.0);
    assert_eq!(stats.rendered_object_count, 0);
    assert!(stats.primitive_count > 10);
    assert_eq!(cmds.len(), stats.primitive_count);
}

#[test]
fn sanitizes_nan_and_degenerate_inputs() {
    let vm = PolarPannerCanvasViewModel {
        theme_id: DawThemeId::HighContrast,
        layout_label: "测试阵型".to_owned(),
        binaural_enabled: true,
        head_yaw_deg: f32::NAN,
        objects: vec![PolarObjectMarkerView {
            object_id: "nan-obj".to_owned(),
            display_name: "异常对象".to_owned(),
            azimuth_deg: f32::INFINITY,
            elevation_deg: f32::NEG_INFINITY,
            distance_norm: f32::NAN,
            spread: 99.0,
            selected: true,
            muted: false,
        }],
        trail_points: vec![(f32::NAN, 0.5), (10.0, -10.0)],
    };
    let (cmds, stats) = build_polar_panner_canvas_draw_list(&vm, f32::NAN, -200.0);
    assert_eq!(stats.rendered_object_count, 1);
    assert!(stats.primitive_count <= MAX_POLAR_PANNER_CANVAS_PRIMITIVES);
    assert!(!cmds.is_empty());
}

#[test]
fn uses_token_none_for_transparent_strokes() {
    let vm = sample_view_model(DawThemeId::Dark, 4, 8);
    let (cmds, _) = build_polar_panner_canvas_draw_list(&vm, 960.0, 560.0);
    let none_stroke_count = cmds
        .iter()
        .filter(|cmd| match cmd {
            Draw2dCommand::Circle { stroke, .. } | Draw2dCommand::RoundedRect { stroke, .. } => {
                *stroke == Draw2dColor::Token(Token::NONE)
            }
            _ => false,
        })
        .count();
    assert!(none_stroke_count > 0);
}

#[test]
fn selection_and_binaural_states_change_render_output() {
    let mut vm_a = sample_view_model(DawThemeId::Dark, 3, 6);
    vm_a.binaural_enabled = true;
    vm_a.objects[0].selected = true;
    let mut vm_b = vm_a.clone();
    vm_b.binaural_enabled = false;
    vm_b.objects[0].selected = false;

    let (cmds_a, stats_a) = build_polar_panner_canvas_draw_list(&vm_a, 960.0, 560.0);
    let (cmds_b, stats_b) = build_polar_panner_canvas_draw_list(&vm_b, 960.0, 560.0);
    assert!(stats_a.primitive_count > stats_b.primitive_count);
    assert_ne!(format!("{cmds_a:?}"), format!("{cmds_b:?}"));
}

#[test]
fn copy_catalog_is_simplified_chinese_without_internal_tokens() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let banned = [
        concat!("PR", "#"),
        concat!("Issue", "#"),
        concat!("M15", "-W"),
        concat!("SPATIAL", "MIX"),
        concat!("polar_", "panner"),
    ];
    for &(key, value) in UI_COPY_CATALOG {
        assert!(!key.trim().is_empty());
        assert!(!value.trim().is_empty());
        assert!(contains_cjk(value), "文案缺少中文字符: {value}");
        assert!(
            !value.chars().any(|ch| ch.is_ascii_alphabetic()),
            "文案包含未本地化拉丁字母: {value}"
        );
        for token in banned {
            assert!(!value.contains(token), "文案包含内部标识: {value}");
        }
    }
}

#[test]
fn source_files_comply_with_redlines() {
    let files = [
        ("mod.rs", include_str!("mod.rs")),
        ("copy.rs", include_str!("copy.rs")),
        ("model.rs", include_str!("model.rs")),
        ("render.rs", include_str!("render.rs")),
    ];
    let banned_common = [
        concat!("un", "safe"),
        concat!("ex", "tern"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("Draw2dColor::", "Rgba"),
        concat!("/", "/"),
        concat!("/", "*"),
    ];
    let banned_prod = [
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pa", "nic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
    ];
    for (name, content) in files {
        for needle in banned_common {
            assert!(!content.contains(needle), "{name} 命中禁令: {needle}");
        }
        for needle in banned_prod {
            assert!(!content.contains(needle), "{name} 命中生产禁用宏: {needle}");
        }
    }
}
