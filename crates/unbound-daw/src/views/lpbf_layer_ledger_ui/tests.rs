use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use super::{
    LPBF_COMBINED_MAX_DRAW2D_OPS, LPBF_HOST_DRAW2D_LIMIT, LPBF_LEDGER_MAX_DRAW2D_OPS,
    LPBF_MAX_TREND_LAYERS, LPBF_MAX_VISIBLE_INCIDENTS, LPBF_MONITOR_MAX_DRAW2D_OPS,
    LpbfDefectCategoryView, LpbfDensityBarPoint, LpbfIncidentRowView, LpbfLayerDispositionView,
    LpbfLedgerViewState, StudioThemeKind, UI_COPY_CATALOG, ViewportRect,
    render_lpbf_layer_ledger_view,
};

fn build_full_load_state(chain_verified: bool, approved: bool) -> LpbfLedgerViewState {
    let mut recent_layers = Vec::with_capacity(LPBF_MAX_TREND_LAYERS);
    let mut pass_layers = 0u32;
    let mut hold_layers = 0u32;
    let mut paused_or_scrap_layers = 0u32;
    let mut sum_density = 0.0f32;
    let mut min_density = 100.0f32;

    for idx in 0..LPBF_MAX_TREND_LAYERS {
        let layer_index = (idx as u32).saturating_add(1);
        let (density, disp) = match idx {
            16 => (97.6, LpbfLayerDispositionView::AutoPausedRecoaterFault),
            27 => (98.4, LpbfLayerDispositionView::HoldForCtInspection),
            34 => (96.9, LpbfLayerDispositionView::ScrapLayerExceeded),
            41 => (98.9, LpbfLayerDispositionView::HoldForCtInspection),
            _ => (
                99.55 + ((idx % 5) as f32) * 0.08,
                LpbfLayerDispositionView::PassNominal,
            ),
        };
        match disp {
            LpbfLayerDispositionView::PassNominal => pass_layers = pass_layers.saturating_add(1),
            LpbfLayerDispositionView::HoldForCtInspection => {
                hold_layers = hold_layers.saturating_add(1)
            }
            LpbfLayerDispositionView::AutoPausedRecoaterFault
            | LpbfLayerDispositionView::ScrapLayerExceeded => {
                paused_or_scrap_layers = paused_or_scrap_layers.saturating_add(1)
            }
        }
        sum_density += density;
        if density < min_density {
            min_density = density;
        }
        recent_layers.push(LpbfDensityBarPoint {
            layer_index,
            estimated_density_pct: density,
            disposition: disp,
        });
    }

    let categories = [
        LpbfDefectCategoryView::KeyholePorosityCluster,
        LpbfDefectCategoryView::LackOfFusionZone,
        LpbfDefectCategoryView::ExcessiveSpatterPlume,
        LpbfDefectCategoryView::RecoaterBladeImpact,
        LpbfDefectCategoryView::ArgonShieldDrop,
    ];
    let mut incidents = Vec::with_capacity(LPBF_MAX_VISIBLE_INCIDENTS);
    for idx in 0..LPBF_MAX_VISIBLE_INCIDENTS {
        incidents.push(LpbfIncidentRowView {
            incident_seq: (idx as u32).saturating_add(1),
            layer_index: 12 + (idx as u32) * 4,
            category: categories[idx % categories.len()],
            severity_score: (35 + idx * 8).min(98) as u8,
            peak_keyhole_ratio: 1.12 + (idx as f32) * 0.14,
            spatter_count: 14 + (idx as u32) * 9,
        });
    }

    LpbfLedgerViewState {
        build_job_label: String::from("钛合金涡轮叶片-042"),
        total_layers_recorded: LPBF_MAX_TREND_LAYERS as u32,
        pass_layers,
        hold_layers,
        paused_or_scrap_layers,
        mean_estimated_density_pct: sum_density / (LPBF_MAX_TREND_LAYERS as f32),
        min_estimated_density_pct: min_density,
        density_pass_threshold_pct: 99.5,
        overall_release_approved: approved,
        chain_verified,
        selected_layer_index: Some(17),
        head_chain_digest_hex: String::from("0x9A4F2C81E7B03D65"),
        recent_layers,
        incidents,
    }
}

fn assert_token_only(commands: &[Draw2dCommand]) {
    for cmd in commands {
        match cmd {
            Draw2dCommand::Rect { fill, stroke, .. }
            | Draw2dCommand::RoundedRect { fill, stroke, .. }
            | Draw2dCommand::Circle { fill, stroke, .. } => {
                assert!(matches!(fill, Draw2dColor::Token(_)));
                assert!(matches!(stroke, Draw2dColor::Token(_)));
            }
            Draw2dCommand::Line { color, .. }
            | Draw2dCommand::Polyline { color, .. }
            | Draw2dCommand::Text { color, .. } => {
                assert!(matches!(color, Draw2dColor::Token(_)));
            }
            _ => {}
        }
    }
}

#[test]
fn draw2d_budget_and_combined_headroom() {
    let state = build_full_load_state(true, false);
    let viewport = ViewportRect::new(0.0, 0.0, 1280.0, 760.0);
    let output = render_lpbf_layer_ledger_view(&state, viewport, StudioThemeKind::Dark);
    assert_eq!(output.commands.len(), output.op_count);
    assert!(output.op_count > 0);
    assert!(output.op_count <= LPBF_LEDGER_MAX_DRAW2D_OPS);
    assert_eq!(LPBF_LEDGER_MAX_DRAW2D_OPS, 950);
    assert_eq!(LPBF_MONITOR_MAX_DRAW2D_OPS, 1150);
    assert!(
        LPBF_MONITOR_MAX_DRAW2D_OPS + LPBF_LEDGER_MAX_DRAW2D_OPS <= LPBF_COMBINED_MAX_DRAW2D_OPS
    );
    assert!(LPBF_COMBINED_MAX_DRAW2D_OPS <= LPBF_HOST_DRAW2D_LIMIT);
    assert!(LPBF_MONITOR_MAX_DRAW2D_OPS + output.op_count <= LPBF_COMBINED_MAX_DRAW2D_OPS);
    println!("LASERAM_W5_FULL_LOAD_48_8={}", output.op_count);
}

#[test]
fn ui_copy_catalog_pure_simplified_chinese() {
    let fields = [
        UI_COPY_CATALOG.panel_title,
        UI_COPY_CATALOG.panel_subtitle,
        UI_COPY_CATALOG.section_build_summary,
        UI_COPY_CATALOG.section_density_trend,
        UI_COPY_CATALOG.section_incident_timeline,
        UI_COPY_CATALOG.section_chain_audit,
        UI_COPY_CATALOG.status_pass,
        UI_COPY_CATALOG.status_hold_ct,
        UI_COPY_CATALOG.status_paused_fault,
        UI_COPY_CATALOG.status_scrap,
        UI_COPY_CATALOG.category_keyhole,
        UI_COPY_CATALOG.category_lof,
        UI_COPY_CATALOG.category_spatter,
        UI_COPY_CATALOG.category_recoater,
        UI_COPY_CATALOG.category_argon,
        UI_COPY_CATALOG.audit_verified,
        UI_COPY_CATALOG.audit_broken,
        UI_COPY_CATALOG.label_mean_density,
        UI_COPY_CATALOG.label_min_density,
        UI_COPY_CATALOG.label_pass_layers,
        UI_COPY_CATALOG.label_hold_layers,
        UI_COPY_CATALOG.action_export_report,
    ];
    for text in fields {
        assert!(!text.is_empty());
        assert!(text.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)));
        assert!(!text.chars().any(|c| c.is_ascii_alphabetic()));
    }
}

#[test]
fn token_only_colors_no_rgba_across_four_themes() {
    let state = build_full_load_state(false, false);
    let viewports = [
        ViewportRect::new(0.0, 0.0, 960.0, 540.0),
        ViewportRect::new(0.0, 0.0, 1280.0, 760.0),
        ViewportRect::new(0.0, 0.0, 1920.0, 1080.0),
    ];
    for theme in StudioThemeKind::ALL {
        for viewport in viewports {
            let output = render_lpbf_layer_ledger_view(&state, viewport, theme);
            assert_eq!(output.commands.len(), output.op_count);
            assert!(output.op_count <= LPBF_LEDGER_MAX_DRAW2D_OPS);
            assert_token_only(&output.commands);
        }
    }
}

#[test]
fn empty_and_nan_state_resilience() {
    let empty_state = LpbfLedgerViewState {
        build_job_label: String::new(),
        total_layers_recorded: 0,
        pass_layers: 0,
        hold_layers: 0,
        paused_or_scrap_layers: 0,
        mean_estimated_density_pct: f32::NAN,
        min_estimated_density_pct: f32::INFINITY,
        density_pass_threshold_pct: f32::NEG_INFINITY,
        overall_release_approved: true,
        chain_verified: false,
        selected_layer_index: None,
        head_chain_digest_hex: String::new(),
        recent_layers: Vec::new(),
        incidents: Vec::new(),
    };
    let bad_viewport = ViewportRect::new(f32::NAN, f32::INFINITY, -10.0, f32::NAN);
    let output = render_lpbf_layer_ledger_view(&empty_state, bad_viewport, StudioThemeKind::Light);
    assert_eq!(output.commands.len(), output.op_count);
    assert!(output.op_count <= LPBF_LEDGER_MAX_DRAW2D_OPS);
    let has_broken = output.commands.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => text == UI_COPY_CATALOG.audit_broken,
        _ => false,
    });
    assert!(has_broken);
}

#[test]
fn source_hygiene_guard() {
    let dir = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("views")
        .join("lpbf_layer_ledger_ui");
    let slash_slash = ["/", "/"].concat();
    let slash_star = ["/", "*"].concat();
    let star_slash = ["*", "/"].concat();
    let rgba_ctor = ["Draw2dColor", "::", "Rgba"].concat();
    let kw_u = ["un", "safe"].concat();
    let kw_e = ["ex", "tern"].concat();
    let kw_tm = ["trans", "mute"].concat();
    let kw_hm = ["Hash", "Map"].concat();
    let kw_hs = ["Hash", "Set"].concat();
    let call_uw = ["un", "wrap("].concat();
    let call_ex = ["ex", "pect("].concat();
    let call_pn = ["pan", "ic!("].concat();
    let call_td = ["to", "do!("].concat();
    let call_ui = ["unimple", "mented!("].concat();
    let kw_g = ["g", "en"].concat();

    let all_files = [
        "mod.rs",
        "copy_catalog.rs",
        "state.rs",
        "render.rs",
        "tests.rs",
    ];
    for name in all_files {
        let path = dir.join(name);
        let content = match std::fs::read_to_string(&path) {
            Ok(text) => text,
            Err(_) => {
                assert!(false);
                return;
            }
        };
        assert!(!content.contains(&slash_slash));
        assert!(!content.contains(&slash_star));
        assert!(!content.contains(&star_slash));
        assert!(!content.contains(&rgba_ctor));
        assert!(!content.contains(&kw_u));
        assert!(!content.contains(&kw_e));
        assert!(!content.contains(&kw_tm));
        assert!(!content.contains(&kw_hm));
        assert!(!content.contains(&kw_hs));
        assert!(!content.contains(&call_uw));
        assert!(!content.contains(&call_ex));
        assert!(!content.contains(&call_pn));
        assert!(!content.contains(&call_td));
        assert!(!content.contains(&call_ui));
        let has_g_ident = content
            .split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
            .any(|tok| tok == kw_g);
        assert!(!has_g_ident);
    }
}
