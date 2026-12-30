use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};

use crate::views::delivery_qc_checklist_ui::copy::{
    UI_COPY_CATALOG, format_checksum_hex, format_dbtp, format_gr_db, format_lu, format_lufs,
    format_ms, format_signed_db, format_target_pair,
};
use crate::views::delivery_qc_checklist_ui::{
    CERT_EXPORT_MAX_PRIMITIVES, CertificateFormat, ChecksumStatus, ComplianceGrade,
    DELIVERY_QC_MAX_PRIMITIVES, DeliveryQcAction, DeliveryQcChecklistState,
    DeliveryQcChecklistView, DeliveryQcColors, HEADER_BAR_MAX_PRIMITIVES, KEY_DELIVERY_QC_CANVAS,
    KEY_DELIVERY_QC_ROOT, LIMITER_STRIP_MAX_PRIMITIVES, LOUDNESS_COMBINED_MAX_PRIMITIVES,
    LoudnessStandardId, PENALTY_CHART_MAX_PRIMITIVES, PlatformPenaltyVm, STANDARD_COUNT,
    STANDARD_SELECTOR_MAX_PRIMITIVES, apply_delivery_qc_action,
    build_delivery_qc_checklist_commands, build_delivery_qc_checklist_view, compute_qc_checksum,
};
use crate::views::studio_theme::contrast::contrast_ratio;
use crate::views::studio_theme::preset::StudioThemeId;
use crate::views::studio_theme::ssot::{DawThemeId, StudioThemeTokens};

struct DeliveryQcTestApp {
    state: DeliveryQcChecklistState,
    width: f32,
    height: f32,
}

impl DeliveryQcTestApp {
    fn new(state: DeliveryQcChecklistState, width: f32, height: f32) -> Self {
        Self {
            state,
            width,
            height,
        }
    }
}

impl Application for DeliveryQcTestApp {
    type State = DeliveryQcChecklistState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<DeliveryQcAction>(ctx) {
            apply_delivery_qc_action(state, &action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        let _ =
            build_delivery_qc_checklist_view(state, Vec2::new(self.width, self.height), builder);
    }
}

fn panel_source_files() -> Vec<PathBuf> {
    let manifest_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let dir = manifest_dir
        .join("src")
        .join("views")
        .join("delivery_qc_checklist_ui");
    let mut files = Vec::new();
    for entry in fs::read_dir(&dir).expect("read delivery qc checklist ui dir") {
        let path = entry.expect("dir entry").path();
        if path.extension().and_then(|s| s.to_str()) == Some("rs") {
            files.push(path);
        }
    }
    files.sort();
    files
}

#[test]
fn source_hygiene_guard() {
    let files = panel_source_files();
    assert_eq!(files.len(), 8);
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
        "LOUDNESS-W1",
        "LOUDNESS-W2",
        "LOUDNESS-W3",
        "LOUDNESS-W4",
        "LOUDNESS-W5",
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

    assert_eq!(format_lufs(-14.0), "-14.0 LUFS");
    assert_eq!(format_lufs(f32::NAN), "-14.0 LUFS");
    assert_eq!(
        format_target_pair(-23.0, -1.0, false),
        "-23 LUFS / -1.0 dBTP"
    );
    assert_eq!(
        format_target_pair(-24.0, -2.0, true),
        "-24 LKFS / -2.0 dBTP"
    );
    assert_eq!(format_dbtp(-0.85), "-0.85 dBTP");
    assert_eq!(format_lu(6.8), "6.8 LU");
    assert_eq!(format_signed_db(0.0), "0.0 dB");
    assert_eq!(format_signed_db(2.4), "+2.4 dB");
    assert_eq!(format_signed_db(-1.6), "-1.6 dB");
    assert_eq!(format_gr_db(0.0), "0.0 dB");
    assert_eq!(format_gr_db(2.6), "-2.6 dB");
    assert_eq!(format_ms(4.0), "4.0 ms");
    assert_eq!(format_checksum_hex(0x0123_4567_89AB_CDEF).len(), 16);
}

#[test]
fn delivery_qc_all_four_themes_contrast_audit() {
    for theme_id in DawThemeId::ALL {
        let colors = DeliveryQcColors::for_theme(theme_id);
        assert_eq!(colors.theme_id, theme_id);

        let min_text_ratio = if theme_id == DawThemeId::HighContrast {
            7.0
        } else {
            4.5
        };
        assert!(contrast_ratio(colors.text_primary, colors.canvas_bg) >= min_text_ratio);
        assert!(contrast_ratio(colors.text_primary, colors.panel_bg) >= min_text_ratio);
        assert!(contrast_ratio(colors.text_primary, colors.card_bg) >= min_text_ratio);
        assert!(contrast_ratio(colors.text_primary, colors.overlay_bg) >= min_text_ratio);
        assert!(contrast_ratio(colors.lcd_digits, colors.lcd_bg) >= 4.5);
        assert!(contrast_ratio(colors.text_on_accent, colors.accent_primary) >= 3.0);
    }

    for legacy_id in [
        StudioThemeId::MidnightStudio,
        StudioThemeId::WarmAnalog,
        StudioThemeId::DaylightHighContrast,
    ] {
        let bridged = DeliveryQcColors::for_studio_theme(legacy_id);
        assert!(contrast_ratio(bridged.text_primary, bridged.card_bg) >= 4.5);
    }
}

#[test]
fn delivery_qc_full_load_primitive_budget_four_themes_dual_res() {
    for theme_id in DawThemeId::ALL {
        let theme = StudioThemeTokens::for_theme(theme_id);
        let state = DeliveryQcChecklistState::demo_full_load(theme_id);
        for (w, h) in [(1280.0f32, 800.0f32), (1024.0f32, 720.0f32)] {
            let mut cmds = Vec::new();
            let stats = DeliveryQcChecklistView::render_with_stats(
                &mut cmds,
                Rect::new(0.0, 0.0, w, h),
                theme,
                &state,
            );
            assert!(stats.header_primitives <= HEADER_BAR_MAX_PRIMITIVES);
            assert!(stats.selector_primitives <= STANDARD_SELECTOR_MAX_PRIMITIVES);
            assert!(stats.penalty_primitives <= PENALTY_CHART_MAX_PRIMITIVES);
            assert!(stats.limiter_primitives <= LIMITER_STRIP_MAX_PRIMITIVES);
            assert!(stats.export_primitives <= CERT_EXPORT_MAX_PRIMITIVES);
            assert!(stats.total_primitives <= DELIVERY_QC_MAX_PRIMITIVES);
            assert_eq!(stats.total_primitives, cmds.len());
            assert!(stats.total_primitives + 1350 <= LOUDNESS_COMBINED_MAX_PRIMITIVES);

            let via_fn = build_delivery_qc_checklist_commands(&state, Vec2::new(w, h), theme_id);
            assert_eq!(via_fn.len(), cmds.len());
        }
    }
}

#[test]
fn delivery_qc_actions_and_checksum_deterministic() {
    let mut state = DeliveryQcChecklistState::demo_full_load(DawThemeId::Dark);
    assert_eq!(state.penalties.len(), STANDARD_COUNT);
    let initial_checksum = compute_qc_checksum(&state);
    assert_eq!(state.certificate.fnv1a_checksum, initial_checksum);

    let pass_case = PlatformPenaltyVm::evaluate(LoudnessStandardId::Spotify, -14.0, -1.2);
    assert_eq!(pass_case.grade, ComplianceGrade::Pass);
    let fail_case = PlatformPenaltyVm::evaluate(LoudnessStandardId::Netflix, -12.0, 0.2);
    assert_eq!(fail_case.grade, ComplianceGrade::Fail);

    apply_delivery_qc_action(
        &mut state,
        &DeliveryQcAction::SelectStandard(LoudnessStandardId::EbuR128),
    );
    assert_eq!(state.selected_standard, LoudnessStandardId::EbuR128);
    assert_ne!(state.certificate.fnv1a_checksum, initial_checksum);

    apply_delivery_qc_action(&mut state, &DeliveryQcAction::CycleStandard);
    assert_eq!(state.selected_standard, LoudnessStandardId::AtscA85);

    apply_delivery_qc_action(&mut state, &DeliveryQcAction::SetCeilingDbtp(-2.5));
    assert!((state.limiter.ceiling_dbtp - (-2.5)).abs() < 1e-6);
    apply_delivery_qc_action(&mut state, &DeliveryQcAction::AdjustCeilingDbtp(10.0));
    assert!((state.limiter.ceiling_dbtp - (-0.1)).abs() < 1e-6);
    apply_delivery_qc_action(&mut state, &DeliveryQcAction::SetLookaheadMs(100.0));
    assert!((state.limiter.lookahead_ms - 10.0).abs() < 1e-6);

    apply_delivery_qc_action(&mut state, &DeliveryQcAction::ToggleNormAudition);
    assert!(state.limiter.norm_audition_enabled);
    apply_delivery_qc_action(&mut state, &DeliveryQcAction::ToggleLimiterBypass);
    assert!(state.limiter.bypass_active);
    assert!(state.limiter.gain_reduction_db.abs() < 1e-6);
    apply_delivery_qc_action(&mut state, &DeliveryQcAction::ToggleLimiterBypass);
    assert!(!state.limiter.bypass_active);

    apply_delivery_qc_action(
        &mut state,
        &DeliveryQcAction::SetCertificateFormat(CertificateFormat::Csv),
    );
    assert_eq!(state.certificate.format, CertificateFormat::Csv);
    assert_eq!(state.certificate.checksum_status, ChecksumStatus::Verified);

    let prev_exports = state.certificate.export_count;
    apply_delivery_qc_action(&mut state, &DeliveryQcAction::TriggerExportCertificate);
    assert_eq!(state.certificate.export_count, prev_exports + 1);

    let recomputed = compute_qc_checksum(&state);
    apply_delivery_qc_action(&mut state, &DeliveryQcAction::VerifyChecksum);
    assert_eq!(state.certificate.fnv1a_checksum, recomputed);
}

#[test]
fn delivery_qc_offscreen_render_four_themes_visual_acceptance() {
    let capture_dir = std::env::var_os("DELIVERY_QC_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create delivery qc capture dir");
    }

    let cases = [
        (
            "delivery_qc_dark_1280x800",
            DawThemeId::Dark,
            DeliveryQcChecklistState::demo_full_load(DawThemeId::Dark),
        ),
        (
            "delivery_qc_light_1280x800",
            DawThemeId::Light,
            DeliveryQcChecklistState::demo_full_load(DawThemeId::Light),
        ),
        (
            "delivery_qc_warm_analog_1280x800",
            DawThemeId::WarmAnalog,
            DeliveryQcChecklistState::demo_broadcast_compliance(DawThemeId::WarmAnalog),
        ),
        (
            "delivery_qc_high_contrast_1280x800",
            DawThemeId::HighContrast,
            DeliveryQcChecklistState::demo_full_load(DawThemeId::HighContrast),
        ),
    ];

    let width = 1280u32;
    let height = 800u32;
    let full_rect = Rect::new(0.0, 0.0, width as f32, height as f32);
    let mut rendered = Vec::new();

    for (name, theme_id, state) in cases {
        let app = DeliveryQcTestApp::new(state, width as f32, height as f32);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, width, height) else {
            return;
        };
        harness.runtime_mut().set_theme(theme_id.theme_kind());
        let img = harness.render_frame(0.0).expect("render delivery qc frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_DELIVERY_QC_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_DELIVERY_QC_CANVAS)
                .is_some()
        );
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save delivery qc png");
        }
        rendered.push(img);
    }

    if rendered.len() == 4 {
        assert!(rendered[0].diff_region_ratio(&rendered[1], full_rect, 4) > 0.15);
        assert!(rendered[0].diff_region_ratio(&rendered[2], full_rect, 4) > 0.10);
        assert!(rendered[0].diff_region_ratio(&rendered[3], full_rect, 4) > 0.10);
    }
}
