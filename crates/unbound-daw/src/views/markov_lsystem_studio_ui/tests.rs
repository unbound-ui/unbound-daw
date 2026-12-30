use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::markov_lsystem_studio_ui::copy::{
    UI_COPY_CATALOG, format_bake_status, format_cell_weight, format_depth, format_evolution_bars,
    format_percent, format_seed_hex, format_temperature, state_label,
};
use crate::views::markov_lsystem_studio_ui::evolution_bar::EvolutionBarLayout;
use crate::views::markov_lsystem_studio_ui::lsystem_editor_view::LSystemEditorLayout;
use crate::views::markov_lsystem_studio_ui::markov_matrix_view::MarkovMatrixLayout;
use crate::views::markov_lsystem_studio_ui::{
    EUCLIDEAN_WHEEL_BUDGET_REFERENCE, EVOLUTION_BAR_MAX_PRIMITIVES, HEADER_BAR_MAX_PRIMITIVES,
    KEY_MARKOV_LSYSTEM_CANVAS, KEY_MARKOV_LSYSTEM_ROOT, LSYSTEM_EDITOR_MAX_PRIMITIVES,
    MARKOV_LSYSTEM_STUDIO_MAX_PRIMITIVES, MARKOV_MATRIX_MAX_PRIMITIVES, MARKOV_VISIBLE_WINDOW,
    MAX_LSYSTEM_DEPTH, MAX_MARKOV_STATES, MAX_VISIBLE_LSYSTEM_RULES, MIN_LSYSTEM_DEPTH,
    MarkovLSystemAction, MarkovLSystemColors, MarkovLSystemHitTarget, MarkovLSystemLayoutMetrics,
    MarkovLSystemProps, MarkovLSystemStudioView, MarkovOrderMode,
    POLYRHYTHM_STUDIO_COMBINED_MAX_PRIMITIVES, POLYRHYTHM_STUDIO_FRAME_CEILING, TurtleMappingMode,
    VariationSlotId, apply_markov_lsystem_action, build_markov_lsystem_studio_commands,
    build_markov_lsystem_studio_view, hit_test_markov_lsystem, next_deterministic_seed,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

struct MarkovLSystemTestApp {
    state: MarkovLSystemProps,
    width: f32,
    height: f32,
}

impl MarkovLSystemTestApp {
    fn new(state: MarkovLSystemProps, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for MarkovLSystemTestApp {
    type State = MarkovLSystemProps;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<MarkovLSystemAction>(ctx) {
            apply_markov_lsystem_action(state, &action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ =
            build_markov_lsystem_studio_view(state, Vec2::new(self.width, self.height), builder);
    }
}

fn module_source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir
        .join("src")
        .join("views")
        .join("markov_lsystem_studio_ui");
    let mut files = Vec::new();
    for entry in fs::read_dir(&dir).expect("read markov_lsystem_studio_ui dir") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

fn rect_inside(outer: Rect, inner: Rect) -> bool {
    inner.origin.x >= outer.origin.x - 0.5
        && inner.origin.y >= outer.origin.y - 0.5
        && inner.origin.x + inner.size.x <= outer.origin.x + outer.size.x + 0.5
        && inner.origin.y + inner.size.y <= outer.origin.y + outer.size.y + 0.5
}

fn rects_disjoint(a: Rect, b: Rect) -> bool {
    a.origin.x + a.size.x <= b.origin.x + 0.1
        || b.origin.x + b.size.x <= a.origin.x + 0.1
        || a.origin.y + a.size.y <= b.origin.y + 0.1
        || b.origin.y + b.size.y <= a.origin.y + 0.1
}

fn rect_center(rect: Rect) -> Vec2 {
    Vec2::new(
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

#[test]
fn source_hygiene_guard() {
    let files = module_source_files();
    assert_eq!(files.len(), 7);
    let line_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let unsafe_kw = concat!("un", "safe ");
    let extern_kw = concat!("ex", "tern ");
    let hash_map = concat!("Hash", "Map");
    let hash_set = concat!("Hash", "Set");
    let unwrap_call = concat!(".un", "wrap(");
    let expect_call = concat!(".ex", "pect(");
    let panic_macro = concat!("pa", "nic!(");
    let todo_macro = concat!("to", "do!(");
    let unimpl_macro = concat!("unimple", "mented!(");
    let hardcoded_rgba = concat!("Draw2d", "Color::", "Rgba");
    let hardcoded_from_rgba = concat!("Draw2d", "Color::", "from_rgba");
    let hardcoded_rgba8 = concat!("Rgba8", "::", "new(");

    for path in files {
        let content = fs::read_to_string(&path).expect("read source");
        let file_name = path
            .file_name()
            .and_then(|n| n.to_str())
            .unwrap_or_default();
        assert!(
            !content.contains(line_comment),
            "line comment found in {file_name}"
        );
        assert!(
            !content.contains(block_comment),
            "block comment found in {file_name}"
        );
        assert!(
            !content.contains(unsafe_kw),
            "forbidden kw u found in {file_name}"
        );
        assert!(
            !content.contains(extern_kw),
            "forbidden kw e found in {file_name}"
        );
        assert!(
            !content.contains(hash_map),
            "forbidden map found in {file_name}"
        );
        assert!(
            !content.contains(hash_set),
            "forbidden set found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba),
            "hardcoded rgba found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_from_rgba),
            "hardcoded from_rgba found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba8),
            "hardcoded rgba8 constructor found in {file_name}"
        );
        if file_name != "tests.rs" {
            assert!(
                !content.contains(unwrap_call),
                "unwrap found in {file_name}"
            );
            assert!(
                !content.contains(expect_call),
                "expect found in {file_name}"
            );
            assert!(!content.contains(panic_macro), "panic found in {file_name}");
            assert!(!content.contains(todo_macro), "todo found in {file_name}");
            assert!(
                !content.contains(unimpl_macro),
                "unimplemented found in {file_name}"
            );
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden_jargon = [
        "POLYGEN-W1",
        "POLYGEN-W2",
        "POLYGEN-W3",
        "POLYGEN-W4",
        "POLYGEN-W5",
        "Draw2d",
        "ViewBuilder",
        "BTreeMap",
        "BTreeSet",
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        "NaN",
        "RFC",
        "ADR",
        "DSP",
        "OffscreenTestHarness",
        "StudioThemeTokens",
        "Rgba",
        "MarkovLSystemProps",
    ];
    let mut seen = BTreeSet::new();
    for &entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c)),
            "copy must contain Simplified Chinese: {entry}"
        );
        for term in forbidden_jargon {
            assert!(
                !entry.contains(term),
                "forbidden jargon `{term}` in copy: {entry}"
            );
        }
        seen.insert(entry);
    }
    assert_eq!(seen.len(), UI_COPY_CATALOG.len());

    assert_eq!(state_label(0), "C3");
    assert_eq!(state_label(15), "休");
    assert_eq!(format_seed_hex(0x0123_4567_89AB_CDEF).len(), 16);
    assert_eq!(format_temperature(1.25), "1.25");
    assert_eq!(format_temperature(f32::NAN), "1.00");
    assert_eq!(format_percent(0.42), "42%");
    assert_eq!(format_cell_weight(0.37), "37");
    assert_eq!(format_evolution_bars(8), "8 小节");
    assert_eq!(format_depth(4), "4 代");
    assert_eq!(format_bake_status(0), "就绪");
    assert_eq!(format_bake_status(3), "已烘焙 3 次");
}

#[test]
fn all_four_themes_wcag_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let colors = MarkovLSystemColors::for_theme(theme_id);
        assert_eq!(colors.theme_id, theme_id);
        let min_ratio = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };
        assert!(contrast_ratio(colors.text_primary, colors.canvas_bg) >= min_ratio);
        assert!(contrast_ratio(colors.text_primary, colors.panel_bg) >= min_ratio);
        assert!(contrast_ratio(colors.text_primary, colors.card_bg) >= min_ratio);
        assert!(contrast_ratio(colors.text_primary, colors.overlay_bg) >= min_ratio);
        assert!(contrast_ratio(colors.lcd_digits, colors.lcd_bg) >= 4.5);

        for weight in [0.0f32, 0.12, 0.30, 0.58, 0.88] {
            let bg = colors.heat_cell_fill(weight);
            let fg = colors.readable_text_on(bg);
            assert!(contrast_ratio(fg, bg) >= 3.0);
        }
    }

    for legacy_id in [
        StudioThemeId::MidnightStudio,
        StudioThemeId::WarmAnalog,
        StudioThemeId::DaylightHighContrast,
    ] {
        let bridged = MarkovLSystemColors::for_studio_theme(legacy_id);
        assert!(contrast_ratio(bridged.text_primary, bridged.card_bg) >= 4.5);
    }
}

#[test]
fn full_load_primitive_budget_four_themes_dual_res() {
    assert!(
        EUCLIDEAN_WHEEL_BUDGET_REFERENCE + MARKOV_LSYSTEM_STUDIO_MAX_PRIMITIVES
            <= POLYRHYTHM_STUDIO_COMBINED_MAX_PRIMITIVES
    );
    assert!(POLYRHYTHM_STUDIO_COMBINED_MAX_PRIMITIVES <= POLYRHYTHM_STUDIO_FRAME_CEILING);

    for theme_id in DawThemeId::ALL {
        let theme = StudioThemeTokens::for_theme(theme_id);
        let state = MarkovLSystemProps::demo_full_load(theme_id);
        for (w, h) in [(1280.0f32, 800.0f32), (1024.0f32, 720.0f32)] {
            let mut cmds = Vec::new();
            let stats = MarkovLSystemStudioView::render_with_stats(
                &mut cmds,
                Rect::new(0.0, 0.0, w, h),
                theme,
                &state,
            );
            assert!(stats.header_primitives <= HEADER_BAR_MAX_PRIMITIVES);
            assert!(stats.markov_primitives <= MARKOV_MATRIX_MAX_PRIMITIVES);
            assert!(stats.lsystem_primitives <= LSYSTEM_EDITOR_MAX_PRIMITIVES);
            assert!(stats.evolution_primitives <= EVOLUTION_BAR_MAX_PRIMITIVES);
            assert!(stats.total_primitives <= MARKOV_LSYSTEM_STUDIO_MAX_PRIMITIVES);
            assert_eq!(stats.total_primitives, cmds.len());
            assert!(
                stats.total_primitives + EUCLIDEAN_WHEEL_BUDGET_REFERENCE
                    <= POLYRHYTHM_STUDIO_COMBINED_MAX_PRIMITIVES
            );

            let via_fn = build_markov_lsystem_studio_commands(&state, Vec2::new(w, h), theme_id);
            assert_eq!(via_fn.len(), cmds.len());
        }
    }
}

#[test]
fn dual_viewport_zero_overflow_zero_overlap() {
    for (w, h) in [(1280.0f32, 800.0f32), (1024.0f32, 720.0f32)] {
        let root = Rect::new(0.0, 0.0, w, h);
        let layout = MarkovLSystemLayoutMetrics::compute(root);

        assert!(rect_inside(root, layout.header_rect));
        assert!(rect_inside(root, layout.markov_rect));
        assert!(rect_inside(root, layout.lsystem_rect));
        assert!(rect_inside(root, layout.evolution_rect));

        assert!(rects_disjoint(layout.header_rect, layout.markov_rect));
        assert!(rects_disjoint(layout.header_rect, layout.lsystem_rect));
        assert!(rects_disjoint(layout.markov_rect, layout.lsystem_rect));
        assert!(rects_disjoint(layout.markov_rect, layout.evolution_rect));
        assert!(rects_disjoint(layout.lsystem_rect, layout.evolution_rect));

        let markov = MarkovMatrixLayout::compute(layout.markov_rect);
        assert!(rect_inside(layout.markov_rect, markov.grid_rect));
        assert!(rect_inside(layout.markov_rect, markov.temp_track_rect));

        let lsys = LSystemEditorLayout::compute(layout.lsystem_rect);
        assert!(rect_inside(layout.lsystem_rect, lsys.rule_list_rect));
        assert!(rect_inside(layout.lsystem_rect, lsys.contour_rect));
        assert!(rects_disjoint(lsys.rule_list_rect, lsys.contour_rect));

        let evo = EvolutionBarLayout::compute(layout.evolution_rect);
        assert!(rect_inside(layout.evolution_rect, evo.seed_box_rect));
        assert!(rect_inside(layout.evolution_rect, evo.bake_cta_rect));
        assert!(rects_disjoint(evo.harmony_snap_rect, evo.bake_cta_rect));
    }
}

#[test]
fn markov_matrix_drag_weight_and_row_normalization() {
    let mut state = MarkovLSystemProps::demo_full_load(DawThemeId::Dark);
    apply_markov_lsystem_action(
        &mut state,
        &MarkovLSystemAction::SetMatrixCellWeight {
            row: 1,
            col: 4,
            weight: 0.75,
        },
    );
    assert!((state.matrix_weight(1, 4) - 0.75).abs() < 1e-6);

    apply_markov_lsystem_action(
        &mut state,
        &MarkovLSystemAction::DragMatrixCellWeight {
            row: 1,
            col: 4,
            delta: 0.50,
        },
    );
    assert!((state.matrix_weight(1, 4) - 1.0).abs() < 1e-6);

    apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::NormalizeMatrixRow(1));
    assert!((state.row_weight_sum(1) - 1.0).abs() < 1e-5);

    for col in 0..MAX_MARKOV_STATES {
        state.matrix_weights[3][col] = 0.0;
    }
    apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::NormalizeAllMatrixRows);
    assert!((state.row_weight_sum(3) - 1.0).abs() < 1e-5);
    assert!((state.matrix_weight(3, 0) - 1.0 / MAX_MARKOV_STATES as f32).abs() < 1e-5);
}

#[test]
fn markov_matrix_16_state_pagination_and_order_toggle() {
    let mut state = MarkovLSystemProps::demo_full_load(DawThemeId::Dark);
    assert_eq!(state.matrix_page_offset, 0);
    assert_eq!(state.markov_order, MarkovOrderMode::FirstOrder);

    apply_markov_lsystem_action(
        &mut state,
        &MarkovLSystemAction::SetMatrixPageOffset(MARKOV_VISIBLE_WINDOW),
    );
    assert_eq!(state.matrix_page_offset, MARKOV_VISIBLE_WINDOW);

    apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::ToggleMarkovOrder);
    assert_eq!(state.markov_order, MarkovOrderMode::SecondOrder);

    apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::SetMatrixPageOffset(0));
    assert_eq!(state.matrix_page_offset, 0);
}

#[test]
fn markov_temperature_clamping_and_active_edge() {
    let mut state = MarkovLSystemProps::demo_full_load(DawThemeId::Dark);
    apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::SetTemperature(9.5));
    assert!((state.temperature - 4.0).abs() < 1e-6);

    apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::SetTemperature(-1.0));
    assert!((state.temperature - 0.05).abs() < 1e-6);

    apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::SetTemperature(f32::NAN));
    assert!((state.temperature - 0.05).abs() < 1e-6);

    apply_markov_lsystem_action(
        &mut state,
        &MarkovLSystemAction::SetActiveTransition { from: 11, to: 14 },
    );
    assert_eq!(state.active_from_state, 11);
    assert_eq!(state.active_to_state, 14);
}

#[test]
fn lsystem_rules_add_remove_toggle_and_cap() {
    let mut state = MarkovLSystemProps::demo_full_load(DawThemeId::Dark);
    assert_eq!(state.lsystem_rules.len(), MAX_VISIBLE_LSYSTEM_RULES);

    apply_markov_lsystem_action(
        &mut state,
        &MarkovLSystemAction::AddRule {
            predecessor: 'X',
            successor: "F+F".to_string(),
        },
    );
    assert_eq!(state.lsystem_rules.len(), MAX_VISIBLE_LSYSTEM_RULES);

    let was_enabled = state.lsystem_rules[0].enabled;
    apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::ToggleRuleEnabled(0));
    assert_eq!(state.lsystem_rules[0].enabled, !was_enabled);

    apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::RemoveRule(7));
    assert_eq!(state.lsystem_rules.len(), 7);

    apply_markov_lsystem_action(
        &mut state,
        &MarkovLSystemAction::AddRule {
            predecessor: 'K',
            successor: "F-G+F".to_string(),
        },
    );
    assert_eq!(state.lsystem_rules.len(), 8);
    assert_eq!(state.lsystem_rules[7].predecessor, 'K');

    for _ in 0..10 {
        apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::RemoveRule(0));
    }
    assert_eq!(state.lsystem_rules.len(), 1);
}

#[test]
fn lsystem_depth_clamping_and_turtle_mapping_switch() {
    let mut state = MarkovLSystemProps::demo_full_load(DawThemeId::Dark);
    apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::SetLSystemDepth(99));
    assert_eq!(state.lsystem_depth, MAX_LSYSTEM_DEPTH);

    apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::SetLSystemDepth(0));
    assert_eq!(state.lsystem_depth, MIN_LSYSTEM_DEPTH);

    apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::StepLSystemDepth(2));
    assert_eq!(state.lsystem_depth, 3);

    for mode in TurtleMappingMode::ALL {
        apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::SetTurtleMapping(mode));
        assert_eq!(state.turtle_mapping, mode);
    }

    apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::SetLSystemCursor(40));
    assert_eq!(state.lsystem_cursor_index, 8);
}

#[test]
fn seed_reroll_deterministic_and_four_freeze_locks() {
    let mut state = MarkovLSystemProps::demo_full_load(DawThemeId::Dark);
    let seed0 = state.master_seed;
    let expected = next_deterministic_seed(seed0);
    apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::RerollSeed);
    assert_eq!(state.master_seed, expected);
    assert_ne!(state.master_seed, seed0);
    assert_ne!(state.master_seed, 0);

    let r0 = state.freeze_mask.freeze_rhythm;
    let p0 = state.freeze_mask.freeze_pitch;
    let v0 = state.freeze_mask.freeze_velocity;
    let pr0 = state.freeze_mask.freeze_probability;

    apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::ToggleFreezeRhythm);
    apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::ToggleFreezePitch);
    apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::ToggleFreezeVelocity);
    apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::ToggleFreezeProbability);

    assert_eq!(state.freeze_mask.freeze_rhythm, !r0);
    assert_eq!(state.freeze_mask.freeze_pitch, !p0);
    assert_eq!(state.freeze_mask.freeze_velocity, !v0);
    assert_eq!(state.freeze_mask.freeze_probability, !pr0);
}

#[test]
fn variation_snapshots_abcd_and_bake_midi_action() {
    let mut state = MarkovLSystemProps::demo_full_load(DawThemeId::Dark);
    assert_eq!(state.variation_slot, VariationSlotId::A);

    apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::SetMutationRate(0.61));
    apply_markov_lsystem_action(
        &mut state,
        &MarkovLSystemAction::SelectVariationSlot(VariationSlotId::B),
    );
    assert_eq!(state.variation_slot, VariationSlotId::B);
    assert!((state.mutation_rate - 0.52).abs() < 1e-6);

    apply_markov_lsystem_action(
        &mut state,
        &MarkovLSystemAction::SelectVariationSlot(VariationSlotId::A),
    );
    assert_eq!(state.variation_slot, VariationSlotId::A);
    assert!((state.mutation_rate - 0.61).abs() < 1e-6);

    let prev_bakes = state.baked_clip_count;
    apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::BakeToMidiClip);
    assert_eq!(state.baked_clip_count, prev_bakes + 1);
}

#[test]
fn mutation_evolution_cycle_and_harmony_snap_actions() {
    let mut state = MarkovLSystemProps::demo_full_load(DawThemeId::Dark);
    apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::SetMutationRate(1.5));
    assert!((state.mutation_rate - 1.0).abs() < 1e-6);

    apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::SetEvolutionCycleBars(64));
    assert_eq!(state.evolution_cycle_bars, 32);

    apply_markov_lsystem_action(
        &mut state,
        &MarkovLSystemAction::StepEvolutionCycleBars(-40),
    );
    assert_eq!(state.evolution_cycle_bars, 1);

    let snap0 = state.harmony_snap_enabled;
    apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::ToggleHarmonySnap);
    assert_eq!(state.harmony_snap_enabled, !snap0);

    let scale0 = state.active_scale_label;
    apply_markov_lsystem_action(&mut state, &MarkovLSystemAction::CycleHarmonyScale);
    assert_ne!(state.active_scale_label, scale0);
}

#[test]
fn hit_testing_all_interactive_regions_dual_res() {
    let state = MarkovLSystemProps::demo_full_load(DawThemeId::Dark);
    for (w, h) in [(1280.0f32, 800.0f32), (1024.0f32, 720.0f32)] {
        let root = Rect::new(0.0, 0.0, w, h);
        let layout = MarkovLSystemLayoutMetrics::compute(root);
        let markov = MarkovMatrixLayout::compute(layout.markov_rect);
        let lsys = LSystemEditorLayout::compute(layout.lsystem_rect);
        let evo = EvolutionBarLayout::compute(layout.evolution_rect);

        assert_eq!(
            hit_test_markov_lsystem(&state, root, rect_center(markov.cell_rect(2, 5))),
            Some(MarkovLSystemHitTarget::MarkovCell { row: 2, col: 5 })
        );
        assert_eq!(
            hit_test_markov_lsystem(&state, root, rect_center(markov.page_high_rect)),
            Some(MarkovLSystemHitTarget::MarkovPageHigh)
        );
        assert_eq!(
            hit_test_markov_lsystem(&state, root, rect_center(markov.normalize_row_rect)),
            Some(MarkovLSystemHitTarget::MarkovNormalizeRow)
        );
        assert_eq!(
            hit_test_markov_lsystem(&state, root, rect_center(lsys.depth_inc_rect)),
            Some(MarkovLSystemHitTarget::LSystemDepthInc)
        );
        assert_eq!(
            hit_test_markov_lsystem(&state, root, rect_center(lsys.rule_toggle_rect(0))),
            Some(MarkovLSystemHitTarget::LSystemRuleToggle(0))
        );
        assert_eq!(
            hit_test_markov_lsystem(&state, root, rect_center(evo.reroll_btn_rect)),
            Some(MarkovLSystemHitTarget::SeedReroll)
        );
        assert_eq!(
            hit_test_markov_lsystem(&state, root, rect_center(evo.freeze_pitch_rect)),
            Some(MarkovLSystemHitTarget::FreezePitch)
        );
        assert_eq!(
            hit_test_markov_lsystem(&state, root, rect_center(evo.snapshot_rects[2])),
            Some(MarkovLSystemHitTarget::VariationSlot(VariationSlotId::C))
        );
        assert_eq!(
            hit_test_markov_lsystem(&state, root, rect_center(evo.bake_cta_rect)),
            Some(MarkovLSystemHitTarget::BakeToMidiClip)
        );
    }
}

#[test]
fn offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("MARKOV_LSYSTEM_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create markov lsystem capture dir");
    }

    let mut warm_state = MarkovLSystemProps::demo_full_load(DawThemeId::WarmAnalog);
    apply_markov_lsystem_action(
        &mut warm_state,
        &MarkovLSystemAction::SetMatrixPageOffset(MARKOV_VISIBLE_WINDOW),
    );
    apply_markov_lsystem_action(
        &mut warm_state,
        &MarkovLSystemAction::SetActiveTransition { from: 10, to: 13 },
    );
    apply_markov_lsystem_action(
        &mut warm_state,
        &MarkovLSystemAction::SelectVariationSlot(VariationSlotId::B),
    );

    let cases = [
        (
            "markov_lsystem_dark_1280x800",
            DawThemeId::Dark,
            MarkovLSystemProps::demo_full_load(DawThemeId::Dark),
        ),
        (
            "markov_lsystem_light_1280x800",
            DawThemeId::Light,
            MarkovLSystemProps::demo_full_load(DawThemeId::Light),
        ),
        (
            "markov_lsystem_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
            warm_state,
        ),
        (
            "markov_lsystem_high_contrast_1280x800",
            DawThemeId::HighContrast,
            MarkovLSystemProps::demo_full_load(DawThemeId::HighContrast),
        ),
    ];

    let width = 1280u32;
    let height = 800u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id, state) in cases {
        let app = MarkovLSystemTestApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render markov lsystem frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_MARKOV_LSYSTEM_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_MARKOV_LSYSTEM_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save markov lsystem png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[2], full_rect, 4) > 0.10);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.10);
    }
}
