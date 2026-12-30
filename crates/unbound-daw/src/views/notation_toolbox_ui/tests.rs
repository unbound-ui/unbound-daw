use std::collections::BTreeSet;
use std::path::{Path, PathBuf};

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::notation_toolbox_ui::copy::UI_COPY_CATALOG;
use crate::views::notation_toolbox_ui::guitar_chord_db::{
    ChordQuality, GUITAR_FRET_WINDOW, GUITAR_STRING_COUNT, MAX_CAPO_FRET, PIANO_KEY_COUNT,
    PianoInversion, PitchClass, STANDARD_TUNING_MIDI, all_curated_guitar_voicings,
    compute_piano_chord_voicing, lookup_guitar_voicing_for_sounding_with_capo,
    primary_guitar_voicing,
};
use crate::views::notation_toolbox_ui::state::{
    ExportPageSize, ExportScope, ExportTemplateKind, NotationToolboxIntent, NotationToolboxState,
    SymbolCategory, SymbolId,
};
use crate::views::notation_toolbox_ui::symbol_palette::{SYMBOL_CATALOG, symbols_in_category};
use crate::views::notation_toolbox_ui::theme_map::NotationToolboxPalette;
use crate::views::notation_toolbox_ui::{
    KEY_NOTATION_TOOLBOX_CANVAS, KEY_NOTATION_TOOLBOX_ROOT, MAX_TOOLBOX_DRAW2D_COMMANDS,
    build_notation_toolbox_panel, handle_toolbox_click, handle_toolbox_hover,
    render_notation_toolbox_frame,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::ssot::DawThemeId;

#[test]
fn guitar_chord_db_covers_120_plus_voicings_and_all_valid() {
    let voicings = all_curated_guitar_voicings();
    assert!(
        voicings.len() >= 120,
        "expected >= 120 curated guitar voicings, got {}",
        voicings.len()
    );

    for v in &voicings {
        assert_eq!(v.frets.len(), GUITAR_STRING_COUNT);
        assert_eq!(v.fingers.len(), GUITAR_STRING_COUNT);

        let expected_pcs = v.quality.pitch_classes(v.root);
        let sounded_pcs = v.sounding_pitch_classes(0);
        let sounded_count = v.frets.iter().filter(|f| f.is_some()).count();
        assert!(
            sounded_count >= 3,
            "chord {} has too few sounded strings: {}",
            v.chord_name(),
            sounded_count
        );

        for pc in &sounded_pcs {
            assert!(
                expected_pcs.contains(pc),
                "chord {} produced foreign pitch class {:?} (expected {:?})",
                v.chord_name(),
                pc,
                expected_pcs
            );
        }

        for req_pc in &expected_pcs {
            assert!(
                sounded_pcs.contains(req_pc),
                "chord {} missing required chord tone {:?} (got {:?})",
                v.chord_name(),
                req_pc,
                sounded_pcs
            );
        }

        if let Some(expected_bass) = v.quality.slash_bass(v.root) {
            let lowest_midi = v.sounding_midi_notes(0).into_iter().next();
            assert!(lowest_midi.is_some());
            if let Some(midi) = lowest_midi {
                assert_eq!(
                    PitchClass::from_semitone(midi),
                    expected_bass,
                    "slash chord {} bass mismatch",
                    v.chord_name()
                );
            }
        }

        for (s_idx, fret_opt) in v.frets.iter().enumerate() {
            assert!(v.fingers[s_idx] <= 4);
            if let Some(fret) = fret_opt
                && *fret > 0
            {
                assert!(
                    *fret >= v.base_fret && *fret < v.base_fret + GUITAR_FRET_WINDOW,
                    "chord {} fret {} outside base {}..{}",
                    v.chord_name(),
                    fret,
                    v.base_fret,
                    v.base_fret + GUITAR_FRET_WINDOW
                );
            }
        }

        if let Some(barre) = v.barre {
            assert!(barre.start_string < barre.end_string);
            assert!(usize::from(barre.end_string) < GUITAR_STRING_COUNT);
            assert!(barre.finger >= 1 && barre.finger <= 4);
            assert!(
                barre.fret >= v.base_fret && barre.fret < v.base_fret + GUITAR_FRET_WINDOW,
                "chord {} barre fret {} outside window",
                v.chord_name(),
                barre.fret
            );
            for s_idx in usize::from(barre.start_string)..=usize::from(barre.end_string) {
                let f = v.frets[s_idx];
                assert!(
                    f.is_some_and(|val| val >= barre.fret),
                    "chord {} string {} under barre must be >= {}",
                    v.chord_name(),
                    s_idx,
                    barre.fret
                );
            }
        }
    }
}

#[test]
fn guitar_chord_db_12_keys_and_capo_transposition_exact() {
    for tonic in PitchClass::ALL {
        let diatonic_set = [
            (tonic, ChordQuality::Maj),
            (tonic.transpose(5), ChordQuality::Maj),
            (tonic.transpose(7), ChordQuality::Maj),
            (tonic.transpose(7), ChordQuality::Dom7),
            (tonic.transpose(9), ChordQuality::Min),
            (tonic, ChordQuality::Maj7),
            (tonic.transpose(9), ChordQuality::Min7),
            (tonic, ChordQuality::Sus2),
            (tonic, ChordQuality::Sus4),
        ];
        for (root, quality) in diatonic_set {
            let v = primary_guitar_voicing(root, quality);
            assert_eq!(v.sounding_pitch_classes(0), quality.pitch_classes(root));

            for capo in [2u8, 5u8] {
                let transposed = v.apply_capo(capo);
                assert_eq!(transposed.capo_fret, capo);
                assert_eq!(transposed.sounding_root, root.transpose(capo as i8));
                let expected_transposed_pcs = quality.pitch_classes(transposed.sounding_root);
                let actual_pcs: BTreeSet<PitchClass> = transposed
                    .sounding_midi_notes
                    .iter()
                    .map(|&m| PitchClass::from_semitone(m))
                    .collect();
                assert_eq!(actual_pcs, expected_transposed_pcs);

                let base_notes = v.sounding_midi_notes(0);
                assert_eq!(base_notes.len(), transposed.sounding_midi_notes.len());
                for (b, t) in base_notes.iter().zip(transposed.sounding_midi_notes.iter()) {
                    assert_eq!(*t, b.saturating_add(capo));
                }
            }
        }
    }

    let capo_d =
        lookup_guitar_voicing_for_sounding_with_capo(PitchClass::D, ChordQuality::Maj, 2, 0);
    assert_eq!(capo_d.shape_chord_name, "C");
    assert_eq!(capo_d.sounding_chord_name, "D");
    assert_eq!(capo_d.capo_fret, 2);

    let mut state = NotationToolboxState::default();
    state.set_capo_fret(15);
    assert_eq!(state.capo_fret, MAX_CAPO_FRET);
    assert_eq!(STANDARD_TUNING_MIDI.len(), 6);
}

#[test]
fn piano_chord_voicing_24_keys_and_inversions() {
    for root in PitchClass::ALL {
        for quality in ChordQuality::ALL {
            let expected_pcs = quality.pitch_classes(root);
            for inversion in PianoInversion::ALL {
                let voicing = compute_piano_chord_voicing(root, quality, inversion);
                assert!(usize::from(voicing.root_key_index) < PIANO_KEY_COUNT);
                assert!(voicing.active_keys.contains(&voicing.root_key_index));
                assert_eq!(PitchClass::from_semitone(voicing.root_key_index), root);
                let mut actual_pcs = BTreeSet::new();
                for &k in &voicing.active_keys {
                    assert!(usize::from(k) < PIANO_KEY_COUNT);
                    actual_pcs.insert(PitchClass::from_semitone(k));
                }
                assert_eq!(actual_pcs, expected_pcs);
            }
        }
    }
}

#[test]
fn full_load_draw2d_commands_strictly_within_900_budget() {
    let viewports = [(1280.0_f32, 800.0_f32), (1024.0, 720.0), (680.0, 520.0)];
    for theme_id in DawThemeId::ALL {
        let state = NotationToolboxState::full_load_sample(theme_id);
        for (w, h) in viewports {
            let frame = render_notation_toolbox_frame(&state, w, h);
            assert!(!frame.commands.is_empty());
            assert!(
                frame.commands.len() <= MAX_TOOLBOX_DRAW2D_COMMANDS,
                "theme {:?} viewport {}x{} exceeded 900 budget: {}",
                theme_id,
                w,
                h,
                frame.commands.len()
            );
            assert_eq!(frame.export_layout.page_targets.len(), 8);
        }
    }
}

#[test]
fn all_four_daw_themes_meet_wcag_contrast_thresholds() {
    for theme_id in DawThemeId::ALL {
        let p = NotationToolboxPalette::from_theme(theme_id);
        let min_body = theme_id.min_body_contrast_ratio();
        let min_ui = theme_id.min_ui_contrast_ratio();

        let body_pairs = [
            ("text_primary/canvas_bg", p.text_primary, p.canvas_bg),
            ("text_primary/panel_bg", p.text_primary, p.panel_bg),
            ("text_primary/card_bg", p.text_primary, p.card_bg),
            ("text_primary/overlay_bg", p.text_primary, p.overlay_bg),
            ("text_secondary/panel_bg", p.text_secondary, p.panel_bg),
            ("text_secondary/card_bg", p.text_secondary, p.card_bg),
            (
                "text_on_accent/accent_primary",
                p.text_on_accent,
                p.accent_primary,
            ),
            (
                "root_badge_text/root_badge_fill",
                p.root_badge_text,
                p.root_badge_fill,
            ),
        ];
        for (label, fg, bg) in body_pairs {
            let ratio = contrast_ratio(fg, bg);
            assert!(
                ratio >= min_body,
                "theme {:?} pair {label} contrast {ratio:.2} < {min_body:.1}",
                theme_id
            );
        }

        let ui_pairs = [
            ("accent_primary/card_bg", p.accent_primary, p.card_bg),
            ("border_strong/card_bg", p.border_strong, p.card_bg),
            ("control_border/card_bg", p.control_border, p.card_bg),
            ("guitar_string/card_bg", p.guitar_string, p.card_bg),
            ("guitar_nut/card_bg", p.guitar_nut, p.card_bg),
            ("root_badge_fill/card_bg", p.root_badge_fill, p.card_bg),
        ];
        for (label, fg, bg) in ui_pairs {
            let ratio = contrast_ratio(fg, bg);
            assert!(
                ratio >= min_ui,
                "theme {:?} pair {label} contrast {ratio:.2} < {min_ui:.1}",
                theme_id
            );
        }
    }
}

#[test]
fn ui_copy_zero_internal_jargon_guard() {
    let forbidden = [
        concat!("SCORE", "-W"),
        concat!("R", "FC"),
        concat!("Iss", "ue"),
        concat!("A", "DR"),
        concat!("Draw", "2d"),
        concat!("BTree", "Map"),
        concat!("Hash", "Map"),
        concat!("Hash", "Set"),
        concat!("JS", "ON"),
        concat!("TO", "DO"),
        concat!("Vul", "kan"),
        concat!("F", "FI"),
        concat!("M", "CP"),
        concat!("View", "Builder"),
        concat!("Offscreen", "TestHarness"),
        concat!("crates", "/"),
    ];

    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
            "copy entry must contain Simplified Chinese characters: {entry}"
        );
        for token in forbidden {
            assert!(
                !entry.contains(token),
                "unexpected internal token {token} in copy: {entry}"
            );
        }
    }

    for sym in SYMBOL_CATALOG {
        for text in [sym.display_name, sym.hover_explanation] {
            assert!(
                text.chars()
                    .any(|ch| ('\u{4e00}'..='\u{9fff}').contains(&ch)),
                "symbol text must contain Simplified Chinese characters: {text}"
            );
            for token in forbidden {
                assert!(
                    !text.contains(token),
                    "unexpected internal token {token} in symbol text: {text}"
                );
            }
        }
    }
}

#[test]
fn zero_hardcoded_draw2d_rgba_in_module_sources() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("src/views/notation_toolbox_ui");
    let tok_rgba = concat!("Draw2dColor", "::", "Rgba");
    let tok_raw_block = concat!("un", "safe ");
    let tok_abi = concat!("ext", "ern ");
    let tok_umap = concat!("Hash", "Map");
    let tok_uset = concat!("Hash", "Set");

    let entries = std::fs::read_dir(&dir).expect("read notation_toolbox_ui dir");
    let mut checked_files = 0usize;
    for entry in entries.flatten() {
        let path = entry.path();
        if path.extension().and_then(|e| e.to_str()) != Some("rs") {
            continue;
        }
        checked_files += 1;
        let content = std::fs::read_to_string(&path).expect("read source file");
        assert!(
            !content.contains(tok_rgba),
            "forbidden color literal found in {:?}",
            path
        );
        assert!(
            !content.contains(tok_raw_block),
            "forbidden raw-block keyword found in {:?}",
            path
        );
        assert!(
            !content.contains(tok_abi),
            "forbidden foreign-abi keyword found in {:?}",
            path
        );
        assert!(
            !content.contains(tok_umap),
            "forbidden unordered map found in {:?}",
            path
        );
        assert!(
            !content.contains(tok_uset),
            "forbidden unordered set found in {:?}",
            path
        );
    }
    assert!(checked_files >= 7);
}

#[test]
fn symbol_palette_and_export_preview_interactions() {
    assert_eq!(
        symbols_in_category(SymbolCategory::DynamicsAndArticulation).len(),
        12
    );
    assert_eq!(
        symbols_in_category(SymbolCategory::ExpressionTerms).len(),
        7
    );
    assert_eq!(
        symbols_in_category(SymbolCategory::RepeatsAndStructure).len(),
        7
    );

    let mut state = NotationToolboxState::full_load_sample(DawThemeId::Dark);
    let frame = render_notation_toolbox_frame(&state, 1024.0, 720.0);

    let second_tab = frame.symbol_layout.tabs[1];
    let tab_center = Vec2::new(
        second_tab.rect.origin.x + second_tab.rect.size.x * 0.5,
        second_tab.rect.origin.y + second_tab.rect.size.y * 0.5,
    );
    assert_eq!(handle_toolbox_click(&mut state, &frame, tab_center), None);
    assert_eq!(
        state.active_symbol_category,
        SymbolCategory::ExpressionTerms
    );

    let frame2 = render_notation_toolbox_frame(&state, 1024.0, 720.0);
    let first_cell = frame2.symbol_layout.cells[0];
    let cell_center = Vec2::new(
        first_cell.rect.origin.x + first_cell.rect.size.x * 0.5,
        first_cell.rect.origin.y + first_cell.rect.size.y * 0.5,
    );
    handle_toolbox_hover(&mut state, &frame2, cell_center);
    assert_eq!(state.hovered_symbol_id, Some(SymbolId::Cantabile));
    assert!(
        state
            .hovered_symbol_entry()
            .is_some_and(|e| e.hover_explanation.contains("如歌的"))
    );

    let click_intent = handle_toolbox_click(&mut state, &frame2, cell_center);
    assert_eq!(
        click_intent,
        Some(NotationToolboxIntent::InsertSymbol {
            symbol_id: SymbolId::Cantabile,
            category: SymbolCategory::ExpressionTerms,
        })
    );

    let scope_intent = state.set_export_scope(ExportScope::FullScore);
    assert!(matches!(
        scope_intent,
        NotationToolboxIntent::UpdateExportConfig(_)
    ));
    let _ = state.set_export_template(ExportTemplateKind::DualStaffJianpu);
    let _ = state.set_export_page_size(ExportPageSize::Letter);
    assert_eq!(state.export_config.page_size, ExportPageSize::Letter);

    let export_btn = frame2.export_layout.export_button_rect;
    let export_center = Vec2::new(
        export_btn.origin.x + export_btn.size.x * 0.5,
        export_btn.origin.y + export_btn.size.y * 0.5,
    );
    let export_intent = handle_toolbox_click(&mut state, &frame2, export_center);
    assert!(matches!(
        export_intent,
        Some(NotationToolboxIntent::RequestSvgExport(cfg))
            if cfg.page_size == ExportPageSize::Letter
                && cfg.template == ExportTemplateKind::DualStaffJianpu
    ));
}

struct NotationToolboxTestApp {
    state: NotationToolboxState,
    width: f32,
    height: f32,
}

impl NotationToolboxTestApp {
    fn new(theme_id: DawThemeId, width: f32, height: f32) -> Self {
        Self {
            state: NotationToolboxState::full_load_sample(theme_id),
            width,
            height,
        }
    }
}

impl Application for NotationToolboxTestApp {
    type State = NotationToolboxState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        _state: &mut Self::State,
        _event: AppEvent,
        _ctx: &mut AppContext,
    ) -> EventOutcome {
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_notation_toolbox_panel(state, self.width, self.height, builder);
    }
}

#[test]
fn notation_toolbox_offscreen_render_dark_light_two_viewports_and_capture() {
    let capture_dir = std::env::var_os("NOTATION_TOOLBOX_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        std::fs::create_dir_all(dir).expect("create capture dir");
    }

    let cases = [
        (
            "notation_toolbox_dark_1280x800",
            DawThemeId::Dark,
            1280u32,
            800u32,
        ),
        (
            "notation_toolbox_light_1280x800",
            DawThemeId::Light,
            1280u32,
            800u32,
        ),
        (
            "notation_toolbox_dark_1024x720",
            DawThemeId::Dark,
            1024u32,
            720u32,
        ),
        (
            "notation_toolbox_light_1024x720",
            DawThemeId::Light,
            1024u32,
            720u32,
        ),
    ];

    let mut rendered_1280 = Vec::new();
    for (name, theme_id, width, height) in cases {
        let app = NotationToolboxTestApp::new(theme_id, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness
            .render_frame(0.0)
            .expect("render notation toolbox frame");

        let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_NOTATION_TOOLBOX_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_NOTATION_TOOLBOX_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save notation toolbox png");
        }
        if width == 1280 {
            rendered_1280.push(img);
        }
    }

    if rendered_1280.len() == 2 {
        let full_rect = Rect::new(0.0, 0.0, 1280.0, 800.0);
        assert!(rendered_1280[0].diff_region_ratio(&rendered_1280[1], full_rect, 4) > 0.15);
    }
}
