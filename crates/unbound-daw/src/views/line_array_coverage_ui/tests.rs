use std::fs;
use std::path::Path;

use unbound_ui::math::{Rect, Vec2};
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::line_array_coverage_ui::copy::UI_COPY_CATALOG;
use crate::views::line_array_coverage_ui::state::{
    CoverageCabinetVm, LINE_ARRAY_COVERAGE_MAX_PRIMITIVES, LineArrayCoverageAction,
    LineArrayCoverageViewState, MAX_DISPLAY_CABINETS, MAX_DISPLAY_POLAR_BINS, MAX_DISPLAY_PROBES,
};
use crate::views::line_array_coverage_ui::theme_bridge::LineArrayCoverageColors;
use crate::views::line_array_coverage_ui::{
    Draw2d, LineArrayCoverageLayout, hit_test_line_array_coverage, render_line_array_coverage,
};
use crate::views::studio_theme::ssot::DawThemeId;

#[test]
fn coverage_ui_primitive_budget_and_four_themes() {
    let state = LineArrayCoverageViewState::full_load_fixture();
    assert_eq!(state.cabinets.len(), MAX_DISPLAY_CABINETS);
    assert_eq!(state.probes.len(), MAX_DISPLAY_PROBES);
    assert_eq!(state.polar_bins.len(), MAX_DISPLAY_POLAR_BINS);

    let bounds = Rect::new(0.0, 0.0, 1280.0, 720.0);
    for theme_id in DawThemeId::ALL {
        let colors = LineArrayCoverageColors::for_theme(theme_id);
        assert!(colors.audit_wcag_contrast());

        let mut draw = Draw2d::new();
        let report = render_line_array_coverage(&mut draw, bounds, &state, theme_id);
        assert_eq!(report.primitive_count, draw.len());
        assert!(report.primitive_count > 160);
        assert!(report.primitive_count <= LINE_ARRAY_COVERAGE_MAX_PRIMITIVES);
        assert!(report.within_budget);

        let has_transparent_token = draw.iter().any(|cmd| match cmd {
            Draw2dCommand::Rect { stroke, .. }
            | Draw2dCommand::RoundedRect { stroke, .. }
            | Draw2dCommand::Circle { stroke, .. } => matches!(stroke, Draw2dColor::Token(_)),
            _ => false,
        });
        assert!(has_transparent_token);
    }
}

#[test]
fn ui_copy_catalog_zh_and_no_forbidden_terms() {
    let required = [
        "线阵吊挂与声场覆盖仿真",
        "箱体张角配置",
        "观众席声压分布",
        "吊挂载荷安全",
        "超低音阵列极坐标指向",
        "前向主瓣",
        "舞台后向抵消",
        "自动优化张角",
        "单点吊挂",
        "双点前后吊挂",
        "地面堆叠",
        "端射阵列",
        "心形阵列",
        "电子弧形延时",
        "前向声压",
        "前后抑制比",
        "均匀度偏差",
        "高频空气吸收",
        "安全系数达标",
        "载荷超限告警",
    ];
    for item in required {
        assert!(UI_COPY_CATALOG.contains(&item));
    }

    let forbidden = [
        concat!("LINE", "ARRAY"),
        concat!("R", "FC"),
        concat!("M", "16"),
        concat!("L", "R4"),
        concat!("C", "SA"),
        concat!("F", "BR"),
        concat!("D", "SP"),
        concat!("Draw", "2d"),
        concat!("Rg", "ba"),
        concat!("N", "aN"),
    ];
    for entry in UI_COPY_CATALOG {
        assert!(entry.chars().any(|ch| ch as u32 >= 0x4E00));
        for bad in forbidden {
            assert!(!entry.contains(bad));
        }
    }
}

#[test]
fn actions_and_hit_testing() {
    let mut state = LineArrayCoverageViewState::full_load_fixture();
    let bounds = Rect::new(0.0, 0.0, 1280.0, 720.0);
    let layout = LineArrayCoverageLayout::compute(bounds);

    let opt_pt = Vec2::new(
        layout.auto_optimize_btn.origin.x + 12.0,
        layout.auto_optimize_btn.origin.y + 10.0,
    );
    assert_eq!(
        hit_test_line_array_coverage(bounds, &state, opt_pt),
        Some(LineArrayCoverageAction::TriggerAutoOptimizeSplay)
    );

    let topo_pt = Vec2::new(
        layout.topology_btn.origin.x + 12.0,
        layout.topology_btn.origin.y + 10.0,
    );
    assert_eq!(
        hit_test_line_array_coverage(bounds, &state, topo_pt),
        Some(LineArrayCoverageAction::CycleSubTopology)
    );

    let sr = layout.rigging_layout.splay_strip_rect;
    let bar_pt = Vec2::new(sr.origin.x + 14.0, sr.origin.y + sr.size.y * 0.5);
    assert_eq!(
        hit_test_line_array_coverage(bounds, &state, bar_pt),
        Some(LineArrayCoverageAction::SelectCabinet { index: 0 })
    );

    state.apply_action(LineArrayCoverageAction::SelectCabinet { index: 5 });
    assert_eq!(state.selected_cabinet, Some(5));

    let before_splay = state.cabinets[5].splay_deg;
    state.apply_action(LineArrayCoverageAction::AdjustCabinetSplay {
        index: 5,
        delta_deg: 2.0,
    });
    assert!((state.cabinets[5].splay_deg - (before_splay + 2.0)).abs() < 1e-4);

    let before_std = state.uniformity_std_dev_db;
    state.apply_action(LineArrayCoverageAction::TriggerAutoOptimizeSplay);
    assert!(state.uniformity_std_dev_db <= before_std);

    let before_slot = state.detected_topology_slot();
    state.apply_action(LineArrayCoverageAction::CycleSubTopology);
    let after_slot = state.detected_topology_slot();
    assert_ne!(before_slot, after_slot);
}

#[test]
fn non_finite_state_is_sanitized_safely() {
    let mut state = LineArrayCoverageViewState::full_load_fixture();
    state.trim_height_m = f32::NAN;
    state.total_weight_kg = f32::INFINITY;
    state.safety_factor = f32::NEG_INFINITY;
    state.cabinets[0] = CoverageCabinetVm {
        index: 0,
        pos_x_m: f32::NAN,
        pos_z_m: f32::INFINITY,
        splay_deg: f32::NEG_INFINITY,
        cumulative_tilt_deg: f32::NAN,
    };

    let mut draw = Draw2d::new();
    let report = render_line_array_coverage(
        &mut draw,
        Rect::new(f32::NAN, f32::NAN, f32::INFINITY, f32::NEG_INFINITY),
        &state,
        DawThemeId::Dark,
    );
    assert!(report.within_budget);
    assert!(report.primitive_count > 100);
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("line_array_coverage_ui");
    let entries = fs::read_dir(&dir);
    assert!(entries.is_ok());
    let banned_color = concat!("Draw2dColor::", "Rgba");
    let banned_u = concat!("un", "safe");
    let banned_e = concat!("ex", "tern");
    let banned_hm = concat!("Hash", "Map");
    let banned_hs = concat!("Hash", "Set");
    let banned_lc = concat!("/", "/");
    let banned_bo = concat!("/", "*");
    let banned_bc = concat!("*", "/");
    let prod_panics = [
        concat!("un", "wrap("),
        concat!("ex", "pect("),
        concat!("pa", "nic!("),
        concat!("to", "do!("),
        concat!("unimple", "mented!("),
    ];

    if let Ok(read_dir) = entries {
        for entry_res in read_dir {
            assert!(entry_res.is_ok());
            if let Ok(entry) = entry_res {
                let path = entry.path();
                if path.extension().and_then(|s| s.to_str()) != Some("rs") {
                    continue;
                }
                let file_name = path
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or_default();
                let content_res = fs::read_to_string(&path);
                assert!(content_res.is_ok());
                if let Ok(content) = content_res {
                    assert!(!content.contains(banned_lc));
                    assert!(!content.contains(banned_bo));
                    assert!(!content.contains(banned_bc));
                    assert!(!content.contains(banned_u));
                    assert!(!content.contains(banned_e));
                    assert!(!content.contains(banned_hm));
                    assert!(!content.contains(banned_hs));
                    assert!(!content.contains(banned_color));

                    if file_name != "tests.rs" {
                        for bad in prod_panics {
                            assert!(!content.contains(bad));
                        }
                    }
                }
            }
        }
    }
}
