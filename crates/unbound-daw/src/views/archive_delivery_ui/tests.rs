use crate::views::archive_delivery_ui::copy::{
    UI_COPY_CATALOG, format_progress_percent, format_stem_loudness_pair, passphrase_strength_label,
    wizard_step_label,
};
use crate::views::archive_delivery_ui::layout::ArchiveDeliveryLayout;
use crate::views::archive_delivery_ui::{
    ARCHIVE_DELIVERY_UI_MAX_PRIMITIVES, ArchiveDeliveryColors, ArchiveDeliveryUiCommand,
    ArchiveDeliveryUiSnapshot, ArchiveDeliveryWizardView, DeliveryWizardStep,
    PassphraseStrengthLevel, StemSelectionRowSnapshot,
};
use crate::views::studio_theme::ssot::DawThemeId;

fn sample_stems(count: usize, all_selected: bool) -> Vec<StemSelectionRowSnapshot> {
    (0..count)
        .map(|idx| StemSelectionRowSnapshot {
            stem_id: format!("stem-{idx:02}"),
            display_name: format!("分轨 {:02}", idx + 1),
            role_label_zh: "乐器分轨".to_string(),
            selected: all_selected || idx % 2 == 0,
            integrated_lufs: -14.2 + idx as f32 * 0.1,
            true_peak_dbtp: -1.1,
            sha256_short_hex: format!("{idx:08x}abcd"),
        })
        .collect()
}

fn sample_snapshot(step: DeliveryWizardStep) -> ArchiveDeliveryUiSnapshot {
    ArchiveDeliveryUiSnapshot {
        step,
        project_title: "午夜交响母带".to_string(),
        client_code: "CLT-2026-009".to_string(),
        encryption_enabled: true,
        high_security_kdf: true,
        passphrase_strength: PassphraseStrengthLevel::CommercialGrade,
        stems: sample_stems(16, true),
        merkle_root_hex: "0123456789abcdef0123456789abcdef".to_string(),
        progress_ratio: 0.65,
        status_message_zh: "正在执行确定性清单预检".to_string(),
        has_error: false,
    }
}

fn center_of(rect: unbound_ui::math::Rect) -> (f32, f32) {
    (
        rect.origin.x + rect.size.x * 0.5,
        rect.origin.y + rect.size.y * 0.5,
    )
}

#[test]
fn all_four_steps_stay_within_primitive_budget_1280x720() {
    for step in DeliveryWizardStep::ALL {
        let view = ArchiveDeliveryWizardView::new(sample_snapshot(step));
        let frame = view.render_draw2d(DawThemeId::Dark, 1280.0, 720.0);
        assert!(frame.primitive_count > 0);
        assert!(frame.primitive_count <= ARCHIVE_DELIVERY_UI_MAX_PRIMITIVES);
        assert_eq!(frame.commands.len(), frame.primitive_count);
    }
}

#[test]
fn all_four_steps_stay_within_primitive_budget_1920x1080() {
    for step in DeliveryWizardStep::ALL {
        let view = ArchiveDeliveryWizardView::new(sample_snapshot(step));
        let frame = view.render_draw2d(DawThemeId::Light, 1920.0, 1080.0);
        assert!(frame.primitive_count <= ARCHIVE_DELIVERY_UI_MAX_PRIMITIVES);
    }
}

#[test]
fn all_four_themes_render_distinct_canvas_colors() {
    let themes = [
        DawThemeId::Dark,
        DawThemeId::Light,
        DawThemeId::WarmAnalog,
        DawThemeId::HighContrast,
    ];
    let mut canvas_colors = Vec::new();
    let view =
        ArchiveDeliveryWizardView::new(sample_snapshot(DeliveryWizardStep::SelectStemsAndFormat));
    for theme in themes {
        let colors = ArchiveDeliveryColors::for_theme(theme);
        assert_eq!(colors.theme_id, theme);
        canvas_colors.push(colors.canvas_bg);
        let frame = view.render_draw2d(theme, 1280.0, 720.0);
        assert_eq!(frame.theme_id, theme);
        assert!(frame.primitive_count <= ARCHIVE_DELIVERY_UI_MAX_PRIMITIVES);
    }
    assert_ne!(canvas_colors[0], canvas_colors[1]);
    assert_ne!(canvas_colors[0], canvas_colors[2]);
    assert_ne!(canvas_colors[0], canvas_colors[3]);
}

#[test]
fn copy_catalog_contains_non_empty_chinese_entries() {
    assert!(UI_COPY_CATALOG.len() >= 40);
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(
            entry
                .chars()
                .any(|c| ('\u{4e00}'..='\u{9fff}').contains(&c))
        );
    }
    for step in DeliveryWizardStep::ALL {
        assert!(!wizard_step_label(step).is_empty());
    }
    assert!(!passphrase_strength_label(PassphraseStrengthLevel::TooShort).is_empty());
    assert!(!passphrase_strength_label(PassphraseStrengthLevel::CommercialGrade).is_empty());
}

#[test]
fn hit_test_step_tabs_emit_go_to_step() {
    let mut view =
        ArchiveDeliveryWizardView::new(sample_snapshot(DeliveryWizardStep::SelectStemsAndFormat));
    let layout = ArchiveDeliveryLayout::compute(1280.0, 720.0);
    for (idx, expected_step) in DeliveryWizardStep::ALL.iter().enumerate() {
        let (x, y) = center_of(layout.step_tab_rects[idx]);
        let cmd = view.handle_pointer_down(x, y, 1280.0, 720.0);
        assert_eq!(
            cmd,
            Some(ArchiveDeliveryUiCommand::GoToStep(*expected_step))
        );
    }
}

#[test]
fn hit_test_prev_and_next_step_navigation() {
    let layout = ArchiveDeliveryLayout::compute(1280.0, 720.0);
    let (px, py) = center_of(layout.prev_btn_rect);
    let (nx, ny) = center_of(layout.next_btn_rect);

    let mut first =
        ArchiveDeliveryWizardView::new(sample_snapshot(DeliveryWizardStep::SelectStemsAndFormat));
    assert_eq!(first.handle_pointer_down(px, py, 1280.0, 720.0), None);
    assert_eq!(
        first.handle_pointer_down(nx, ny, 1280.0, 720.0),
        Some(ArchiveDeliveryUiCommand::GoToStep(
            DeliveryWizardStep::ConfigureEncryption
        ))
    );

    let mut last =
        ArchiveDeliveryWizardView::new(sample_snapshot(DeliveryWizardStep::CompletedReceipt));
    assert_eq!(last.handle_pointer_down(nx, ny, 1280.0, 720.0), None);
    assert_eq!(
        last.handle_pointer_down(px, py, 1280.0, 720.0),
        Some(ArchiveDeliveryUiCommand::GoToStep(
            DeliveryWizardStep::VerifyManifestAndSeal
        ))
    );
}

#[test]
fn hit_test_stem_rows_toggle_selection() {
    let mut view =
        ArchiveDeliveryWizardView::new(sample_snapshot(DeliveryWizardStep::SelectStemsAndFormat));
    let layout = ArchiveDeliveryLayout::compute(1280.0, 720.0);
    let (x0, y0) = center_of(layout.stem_row_rects[0]);
    let (x15, y15) = center_of(layout.stem_row_rects[15]);
    assert_eq!(
        view.handle_pointer_down(x0, y0, 1280.0, 720.0),
        Some(ArchiveDeliveryUiCommand::ToggleStemSelection(
            "stem-00".to_string()
        ))
    );
    assert_eq!(
        view.handle_pointer_down(x15, y15, 1280.0, 720.0),
        Some(ArchiveDeliveryUiCommand::ToggleStemSelection(
            "stem-15".to_string()
        ))
    );
}

#[test]
fn hit_test_encryption_and_kdf_toggles() {
    let mut view =
        ArchiveDeliveryWizardView::new(sample_snapshot(DeliveryWizardStep::ConfigureEncryption));
    let layout = ArchiveDeliveryLayout::compute(1280.0, 720.0);
    let (ex, ey) = center_of(layout.encryption_toggle_rect);
    let (kx, ky) = center_of(layout.kdf_toggle_rect);
    assert_eq!(
        view.handle_pointer_down(ex, ey, 1280.0, 720.0),
        Some(ArchiveDeliveryUiCommand::ToggleEncryption(false))
    );
    assert_eq!(
        view.handle_pointer_down(kx, ky, 1280.0, 720.0),
        Some(ArchiveDeliveryUiCommand::ToggleHighSecurityKdf(false))
    );
}

#[test]
fn start_seal_blocked_when_passphrase_too_short_and_encrypted() {
    let mut snap = sample_snapshot(DeliveryWizardStep::VerifyManifestAndSeal);
    snap.encryption_enabled = true;
    snap.passphrase_strength = PassphraseStrengthLevel::TooShort;
    let mut view = ArchiveDeliveryWizardView::new(snap);
    let layout = ArchiveDeliveryLayout::compute(1280.0, 720.0);
    let (sx, sy) = center_of(layout.start_seal_btn_rect);
    assert_eq!(view.handle_pointer_down(sx, sy, 1280.0, 720.0), None);
}

#[test]
fn start_seal_blocked_when_zero_stems_selected() {
    let mut snap = sample_snapshot(DeliveryWizardStep::VerifyManifestAndSeal);
    for stem in &mut snap.stems {
        stem.selected = false;
    }
    let mut view = ArchiveDeliveryWizardView::new(snap);
    let layout = ArchiveDeliveryLayout::compute(1280.0, 720.0);
    let (sx, sy) = center_of(layout.start_seal_btn_rect);
    assert_eq!(view.handle_pointer_down(sx, sy, 1280.0, 720.0), None);
}

#[test]
fn start_seal_allowed_when_valid_or_unencrypted() {
    let layout = ArchiveDeliveryLayout::compute(1280.0, 720.0);
    let (sx, sy) = center_of(layout.start_seal_btn_rect);

    let mut valid_view =
        ArchiveDeliveryWizardView::new(sample_snapshot(DeliveryWizardStep::VerifyManifestAndSeal));
    assert_eq!(
        valid_view.handle_pointer_down(sx, sy, 1280.0, 720.0),
        Some(ArchiveDeliveryUiCommand::StartSealAndExport)
    );

    let mut unenc_snap = sample_snapshot(DeliveryWizardStep::VerifyManifestAndSeal);
    unenc_snap.encryption_enabled = false;
    unenc_snap.passphrase_strength = PassphraseStrengthLevel::TooShort;
    let mut unenc_view = ArchiveDeliveryWizardView::new(unenc_snap);
    assert_eq!(
        unenc_view.handle_pointer_down(sx, sy, 1280.0, 720.0),
        Some(ArchiveDeliveryUiCommand::StartSealAndExport)
    );
}

#[test]
fn hit_test_verify_and_reset_buttons() {
    let mut view =
        ArchiveDeliveryWizardView::new(sample_snapshot(DeliveryWizardStep::CompletedReceipt));
    let layout = ArchiveDeliveryLayout::compute(1280.0, 720.0);
    let (vx, vy) = center_of(layout.verify_btn_rect);
    let (rx, ry) = center_of(layout.reset_btn_rect);
    assert_eq!(
        view.handle_pointer_down(vx, vy, 1280.0, 720.0),
        Some(ArchiveDeliveryUiCommand::VerifyExistingArchive)
    );
    assert_eq!(
        view.handle_pointer_down(rx, ry, 1280.0, 720.0),
        Some(ArchiveDeliveryUiCommand::ResetWizard)
    );
}

#[test]
fn out_of_bounds_and_non_finite_pointers_return_none() {
    let mut view =
        ArchiveDeliveryWizardView::new(sample_snapshot(DeliveryWizardStep::SelectStemsAndFormat));
    assert_eq!(view.handle_pointer_down(-5.0, 10.0, 1280.0, 720.0), None);
    assert_eq!(view.handle_pointer_down(1281.0, 50.0, 1280.0, 720.0), None);
    assert_eq!(
        view.handle_pointer_down(f32::NAN, 50.0, 1280.0, 720.0),
        None
    );
    assert_eq!(
        view.handle_pointer_down(50.0, f32::INFINITY, 1280.0, 720.0),
        None
    );
}

#[test]
fn sync_snapshot_and_empty_stem_state_render_cleanly() {
    let mut view =
        ArchiveDeliveryWizardView::new(sample_snapshot(DeliveryWizardStep::SelectStemsAndFormat));
    let mut empty = sample_snapshot(DeliveryWizardStep::SelectStemsAndFormat);
    empty.stems.clear();
    empty.merkle_root_hex.clear();
    empty.progress_ratio = f32::NAN;
    empty.has_error = true;
    view.sync_snapshot(empty);
    assert_eq!(view.state.selected_stem_count(), 0);
    assert!(!view.state.can_start_seal());
    let frame = view.render_draw2d(DawThemeId::WarmAnalog, 640.0, 480.0);
    assert!(frame.primitive_count <= ARCHIVE_DELIVERY_UI_MAX_PRIMITIVES);
    assert_eq!(format_progress_percent(f32::NAN), "0%");
    assert_eq!(
        format_stem_loudness_pair(f32::NAN, f32::INFINITY),
        "-14.0 LUFS / -1.00 dBTP"
    );
}
