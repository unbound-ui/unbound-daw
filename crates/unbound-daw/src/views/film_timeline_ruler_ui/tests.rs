use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw_core::film_hitpoint_solver::HitPointImportance;
use unbound_daw_core::film_timecode::{ALL_FILM_FRAME_RATES, FilmFrameRate, SubframeMode};
use unbound_ui::math::Rect;

use crate::views::film_timeline_ruler_ui::copy::{
    UI_COPY_CATALOG, format_countdown_readout, format_frame_offset_badge, format_hitpoint_summary,
    format_streamer_cue_readout, frame_rate_chip_label, importance_label, subframe_mode_label,
};
use crate::views::film_timeline_ruler_ui::hitpoint_lane::{
    MAX_HITPOINT_LANE_PRIMITIVES, hitpoint_flag_rect,
};
use crate::views::film_timeline_ruler_ui::ruler_lane::MAX_RULER_PRIMITIVES;
use crate::views::film_timeline_ruler_ui::streamer_punch_bar::MAX_STREAMER_PUNCH_PRIMITIVES;
use crate::views::film_timeline_ruler_ui::{
    FILM_TIMELINE_RULER_MAX_PRIMITIVES, FilmTimelineColors, FilmTimelineLayoutMetrics,
    FilmTimelineRulerAction, FilmTimelineRulerState, KEY_FILM_TIMELINE_CANVAS,
    KEY_FILM_TIMELINE_ROOT, MAX_VISIBLE_HITPOINTS, PunchFlashState,
    build_film_timeline_ruler_draw_commands, build_film_timeline_ruler_view,
    hit_test_film_timeline_ruler,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::DawThemeId;

struct FilmTimelineTestApp {
    state: FilmTimelineRulerState,
    width: f32,
    height: f32,
}

impl FilmTimelineTestApp {
    fn from_state(state: FilmTimelineRulerState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for FilmTimelineTestApp {
    type State = FilmTimelineRulerState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<FilmTimelineRulerAction>(ctx) {
            state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ = build_film_timeline_ruler_view(state, self.width, self.height, builder);
    }
}

fn film_timeline_source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir.join("src/views/film_timeline_ruler_ui");
    let mut files = Vec::new();
    let entries = fs::read_dir(&dir).expect("read film_timeline_ruler_ui dir");
    for entry in entries {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|e| e.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

#[test]
fn source_hygiene_guard() {
    let files = film_timeline_source_files();
    assert_eq!(files.len(), 9);
    let line_comment = concat!("/", "/");
    let block_comment = concat!("/", "*");
    let unsafe_kw = concat!("un", "safe ");
    let extern_kw = concat!("ex", "tern ");
    let hash_map = concat!("Hash", "Map");
    let hash_set = concat!("Hash", "Set");
    let unwrap_call = concat!(".un", "wrap(");
    let expect_call = concat!(".ex", "pect(");
    let panic_macro = concat!("pa", "nic!(");
    let hardcoded_rgba = concat!("Draw2d", "Color::", "Rgba");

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
            "forbidden low-level block keyword found in {file_name}"
        );
        assert!(
            !content.contains(extern_kw),
            "forbidden ffi linkage keyword found in {file_name}"
        );
        assert!(
            !content.contains(hash_map),
            "forbidden map type found in {file_name}"
        );
        assert!(
            !content.contains(hash_set),
            "forbidden set type found in {file_name}"
        );
        assert!(
            !content.contains(hardcoded_rgba),
            "hardcoded rgba color found in {file_name}"
        );
        if file_name != "tests.rs" {
            assert!(
                !content.contains(unwrap_call),
                "forbidden unchecked unwrap found in {file_name}"
            );
            assert!(
                !content.contains(expect_call),
                "forbidden unchecked expect found in {file_name}"
            );
            assert!(
                !content.contains(panic_macro),
                "forbidden abort macro found in {file_name}"
            );
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let forbidden_jargon = [
        "FILM-W1",
        "FILM-W2",
        "FILM-W3",
        "FILM-W4",
        "FILM-W5",
        "Draw2d",
        "ViewBuilder",
        "BTreeMap",
        "BTreeSet",
        "NaN",
        "RT",
        "RFC",
        "ADR",
        "JSON",
        "CSV",
        "EDL",
        "DSP",
        "OffscreenTestHarness",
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

    for rate in ALL_FILM_FRAME_RATES {
        let label = frame_rate_chip_label(rate);
        assert!(label.contains("帧"));
    }
    assert_eq!(subframe_mode_label(SubframeMode::Bit80), "八十子帧");
    assert_eq!(subframe_mode_label(SubframeMode::Hundred), "百分子帧");
    assert_eq!(importance_label(HitPointImportance::Critical), "关键切点");
    assert_eq!(importance_label(HitPointImportance::Major), "主要切点");
    assert_eq!(importance_label(HitPointImportance::Minor), "次要切点");
    assert!(format_frame_offset_badge(12).contains("+12 帧"));
    assert!(format_frame_offset_badge(-4).contains("-4 帧"));
    assert!(format_frame_offset_badge(0).contains("0 帧"));
    assert!(format_hitpoint_summary(48, 36).contains("48"));
    assert!(format_countdown_readout(48, 24, 2).contains("倒数 2 拍"));
    assert!(format_streamer_cue_readout("切点", 0.5).contains("50%"));
    assert!(format_streamer_cue_readout("切点", f32::NAN).contains("0%"));
}

#[test]
fn film_timeline_all_four_themes_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let colors = FilmTimelineColors::for_theme(theme_id);
        assert_eq!(colors.theme_id, theme_id);

        let min_text_ratio = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };

        assert!(
            contrast_ratio(colors.text_primary, colors.canvas_bg) >= min_text_ratio,
            "theme {:?} primary text on canvas_bg below {}",
            theme_id,
            min_text_ratio
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.panel_bg) >= min_text_ratio,
            "theme {:?} primary text on panel_bg below {}",
            theme_id,
            min_text_ratio
        );
        assert!(
            contrast_ratio(colors.text_primary, colors.card_bg) >= min_text_ratio,
            "theme {:?} primary text on card_bg below {}",
            theme_id,
            min_text_ratio
        );
        assert!(
            contrast_ratio(colors.lcd_digits, colors.lcd_bg) >= 4.5,
            "theme {:?} lcd digits contrast below 4.5",
            theme_id
        );

        let mut importance_colors = BTreeSet::new();
        for imp in [
            HitPointImportance::Critical,
            HitPointImportance::Major,
            HitPointImportance::Minor,
        ] {
            let c = colors.importance_color(imp);
            importance_colors.insert((c.r, c.g, c.b));
        }
        assert_eq!(importance_colors.len(), 3);
    }

    for legacy_id in [
        StudioThemeId::MidnightStudio,
        StudioThemeId::WarmAnalog,
        StudioThemeId::DaylightHighContrast,
    ] {
        let bridged = FilmTimelineColors::for_studio_theme(legacy_id);
        assert!(contrast_ratio(bridged.text_primary, bridged.card_bg) >= 4.5);
    }
}

#[test]
fn film_timeline_full_load_primitive_budget_hard_cap() {
    const {
        assert!(FILM_TIMELINE_RULER_MAX_PRIMITIVES == 1350);
        assert!(FILM_TIMELINE_RULER_MAX_PRIMITIVES + 1000 <= 2400);
        assert!(
            MAX_RULER_PRIMITIVES + MAX_HITPOINT_LANE_PRIMITIVES + MAX_STREAMER_PUNCH_PRIMITIVES
                <= FILM_TIMELINE_RULER_MAX_PRIMITIVES
        );
    }

    for theme_id in DawThemeId::ALL {
        for rate in [
            FilmFrameRate::Fps23_976,
            FilmFrameRate::Fps24,
            FilmFrameRate::Fps25,
            FilmFrameRate::Fps29_97Drop,
            FilmFrameRate::Fps60,
        ] {
            let state = FilmTimelineRulerState::full_load_demo(theme_id, rate);
            assert_eq!(
                state.visible_hitpoints_sorted().len(),
                MAX_VISIBLE_HITPOINTS
            );
            for (w, h) in [(1280.0, 420.0), (1440.0, 480.0), (960.0, 340.0)] {
                let (cmds, stats) = build_film_timeline_ruler_draw_commands(&state, w, h);
                assert_eq!(cmds.len(), stats.total_primitives);
                assert_eq!(
                    stats.ruler_primitives + stats.hitpoint_primitives + stats.streamer_primitives,
                    stats.total_primitives
                );
                assert!(
                    stats.ruler_primitives <= MAX_RULER_PRIMITIVES,
                    "ruler primitives {} > {}",
                    stats.ruler_primitives,
                    MAX_RULER_PRIMITIVES
                );
                assert!(
                    stats.hitpoint_primitives <= MAX_HITPOINT_LANE_PRIMITIVES,
                    "hitpoint primitives {} > {}",
                    stats.hitpoint_primitives,
                    MAX_HITPOINT_LANE_PRIMITIVES
                );
                assert!(
                    stats.streamer_primitives <= MAX_STREAMER_PUNCH_PRIMITIVES,
                    "streamer primitives {} > {}",
                    stats.streamer_primitives,
                    MAX_STREAMER_PUNCH_PRIMITIVES
                );
                assert!(
                    stats.total_primitives <= FILM_TIMELINE_RULER_MAX_PRIMITIVES,
                    "total primitives {} > {}",
                    stats.total_primitives,
                    FILM_TIMELINE_RULER_MAX_PRIMITIVES
                );
            }
        }
    }
}

#[test]
fn film_timeline_state_actions_and_frame_rate_switching() {
    let mut state = FilmTimelineRulerState::new(DawThemeId::Dark);
    assert!(state.display_playhead_timecode().contains(';'));

    state.apply_action(FilmTimelineRulerAction::SelectFrameRate(
        FilmFrameRate::Fps24,
    ));
    assert_eq!(state.frame_rate, FilmFrameRate::Fps24);
    assert!(!state.display_playhead_timecode().contains(';'));

    state.apply_action(FilmTimelineRulerAction::CycleFrameRate);
    assert_eq!(state.frame_rate, FilmFrameRate::Fps25);

    state.apply_action(FilmTimelineRulerAction::ToggleSubframeMode);
    assert_eq!(state.subframe_mode, SubframeMode::Hundred);

    state.apply_action(FilmTimelineRulerAction::AdjustFrameOffset(15));
    assert_eq!(state.frame_offset, 15);
    state.apply_action(FilmTimelineRulerAction::AdjustFrameOffset(-5));
    assert_eq!(state.frame_offset, 10);

    let initial_count = state.hitpoints.len();
    state.apply_action(FilmTimelineRulerAction::AddHitPointAtPlayhead);
    assert_eq!(state.hitpoints.len(), initial_count + 1);

    let new_id = state.selected_hitpoint_id.clone().expect("selected new hp");
    state.apply_action(FilmTimelineRulerAction::DragHitPointFrame {
        id: new_id.clone(),
        frame_index: state.view_start_frame + 500,
    });
    assert_eq!(
        state
            .hitpoints
            .iter()
            .find(|hp| hp.id == new_id)
            .expect("hp")
            .frame_index,
        state.view_start_frame + 500
    );

    state.apply_action(FilmTimelineRulerAction::ToggleHitPointLock(new_id.clone()));
    state.apply_action(FilmTimelineRulerAction::DragHitPointFrame {
        id: new_id.clone(),
        frame_index: state.view_start_frame + 900,
    });
    assert_eq!(
        state
            .hitpoints
            .iter()
            .find(|hp| hp.id == new_id)
            .expect("hp")
            .frame_index,
        state.view_start_frame + 500
    );

    state.apply_action(FilmTimelineRulerAction::ToggleHitPointDownbeat(
        new_id.clone(),
    ));
    assert!(
        state
            .hitpoints
            .iter()
            .find(|hp| hp.id == new_id)
            .expect("hp")
            .force_downbeat
    );

    let target = state
        .active_streamer
        .as_ref()
        .expect("active streamer")
        .target_frame;
    state.apply_action(FilmTimelineRulerAction::SeekPlayheadFrame(target));
    assert!(matches!(
        state.punch_state,
        PunchFlashState::Flashing { .. }
    ));

    state.apply_action(FilmTimelineRulerAction::ToggleStreamer(false));
    assert!(!state.streamer_enabled);
    state.apply_action(FilmTimelineRulerAction::TogglePunch(false));
    assert!(!state.punch_enabled);
    state.apply_action(FilmTimelineRulerAction::ToggleLtcLock(false));
    assert!(!state.ltc_locked);
}

#[test]
fn film_timeline_hit_testing_accuracy() {
    let state = FilmTimelineRulerState::new(DawThemeId::Dark);
    let w = 1280.0;
    let h = 420.0;
    let metrics = FilmTimelineLayoutMetrics::compute(w, h);
    let center = |r: Rect| (r.origin.x + r.size.x * 0.5, r.origin.y + r.size.y * 0.5);

    let (x, y) = center(metrics.offset_dec_btn);
    assert_eq!(
        hit_test_film_timeline_ruler(&state, w, h, x, y),
        Some(FilmTimelineRulerAction::AdjustFrameOffset(-1))
    );

    let (x, y) = center(metrics.offset_inc_btn);
    assert_eq!(
        hit_test_film_timeline_ruler(&state, w, h, x, y),
        Some(FilmTimelineRulerAction::AdjustFrameOffset(1))
    );

    let (x, y) = center(metrics.subframe_btn);
    assert_eq!(
        hit_test_film_timeline_ruler(&state, w, h, x, y),
        Some(FilmTimelineRulerAction::ToggleSubframeMode)
    );

    let (x, y) = center(metrics.ltc_btn);
    assert_eq!(
        hit_test_film_timeline_ruler(&state, w, h, x, y),
        Some(FilmTimelineRulerAction::ToggleLtcLock(false))
    );

    let (x, y) = center(metrics.add_hitpoint_btn);
    assert_eq!(
        hit_test_film_timeline_ruler(&state, w, h, x, y),
        Some(FilmTimelineRulerAction::AddHitPointAtPlayhead)
    );

    for (idx, rate) in ALL_FILM_FRAME_RATES.iter().copied().enumerate() {
        let (rx, ry) = center(metrics.rate_chip_rects[idx]);
        assert_eq!(
            hit_test_film_timeline_ruler(&state, w, h, rx, ry),
            Some(FilmTimelineRulerAction::SelectFrameRate(rate))
        );
    }

    let (x, y) = center(metrics.streamer_toggle_btn);
    assert_eq!(
        hit_test_film_timeline_ruler(&state, w, h, x, y),
        Some(FilmTimelineRulerAction::ToggleStreamer(false))
    );

    let (x, y) = center(metrics.punch_toggle_btn);
    assert_eq!(
        hit_test_film_timeline_ruler(&state, w, h, x, y),
        Some(FilmTimelineRulerAction::TogglePunch(false))
    );

    let ruler_mid_x = metrics.timeline_x + metrics.timeline_w * 0.5;
    let ruler_mid_y = metrics.ruler_rect.origin.y + metrics.ruler_rect.size.y * 0.5;
    assert!(matches!(
        hit_test_film_timeline_ruler(&state, w, h, ruler_mid_x, ruler_mid_y),
        Some(FilmTimelineRulerAction::SeekPlayheadFrame(_))
    ));

    let visible = state.visible_hitpoints_sorted();
    let flag0 = hitpoint_flag_rect(&state, &metrics, visible[0], 0, visible.len());
    let (fx, fy) = center(flag0);
    assert_eq!(
        hit_test_film_timeline_ruler(&state, w, h, fx, fy),
        Some(FilmTimelineRulerAction::SelectHitPoint(
            visible[0].id.clone()
        ))
    );

    assert_eq!(
        hit_test_film_timeline_ruler(&state, w, h, f32::NAN, 100.0),
        None
    );
}

#[test]
fn film_timeline_offscreen_render_visual_acceptance() {
    let capture_dir = std::env::var_os("FILM_TIMELINE_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create film timeline capture dir");
    }

    let mut light_standard = FilmTimelineRulerState::new(DawThemeId::Light);
    light_standard.apply_action(FilmTimelineRulerAction::SelectFrameRate(
        FilmFrameRate::Fps24,
    ));
    light_standard.punch_state = PunchFlashState::Flashing { intensity: 0.95 };

    let cases = [
        (
            "film_timeline_dark_standard_1280x420",
            FilmTimelineRulerState::new(DawThemeId::Dark),
            1280u32,
            420u32,
        ),
        (
            "film_timeline_light_standard_1280x420",
            light_standard,
            1280u32,
            420u32,
        ),
        (
            "film_timeline_dark_full_load_1280x420",
            FilmTimelineRulerState::full_load_demo(DawThemeId::Dark, FilmFrameRate::Fps29_97Drop),
            1280u32,
            420u32,
        ),
        (
            "film_timeline_high_contrast_full_load_1280x420",
            FilmTimelineRulerState::full_load_demo(DawThemeId::HighContrast, FilmFrameRate::Fps25),
            1280u32,
            420u32,
        ),
    ];

    let mut standard_pair = Vec::new();
    for (name, state, width, height) in cases {
        let theme_id = state.theme_id;
        let app = FilmTimelineTestApp::from_state(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render film timeline ruler frame");

        let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_FILM_TIMELINE_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_FILM_TIMELINE_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save film timeline png");
        }
        if name.contains("standard") {
            standard_pair.push(img);
        }
    }

    if standard_pair.len() == 2 {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 420.0);
        assert!(standard_pair[0].diff_region_ratio(&standard_pair[1], full_rect, 4) > 0.15);
    }
}
