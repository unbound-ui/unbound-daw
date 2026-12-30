use std::collections::BTreeSet;
use std::fs;
use std::path::PathBuf;

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

use crate::views::i18n::{
    AUDIO_GLOSSARY, AcousticPreviewPreset, FormatError, GlossaryCategory, I18nAction, I18nState,
    I18nViewportMetrics, Locale, MessageKey, Translator, audit_catalog_integrity, build_i18n_panel,
    format_bpm, format_bpm_milli, format_db, format_dbtp, format_duration_ms, format_hz,
    format_latency_summary, format_loudness_target, format_lufs, format_message, format_ms,
    format_tempo_signature, glossary_for_category, lookup_raw, search_glossary,
};

struct I18nHarnessApp {
    initial_state: I18nState,
    metrics: I18nViewportMetrics,
}

impl I18nHarnessApp {
    fn new(locale: Locale, theme: ThemeKind, width: f32, height: f32) -> Self {
        Self {
            initial_state: I18nState::with_locale_and_theme(locale, theme),
            metrics: I18nViewportMetrics::from_viewport(width, height, 1.0),
        }
    }
}

impl Application for I18nHarnessApp {
    type State = I18nState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.initial_state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<I18nAction>(ctx)
            && state.apply_action(action)
        {
            return EventOutcome::new(DirtyFlags::PAINT);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_i18n_panel(state, self.metrics, builder);
    }
}

#[test]
fn locale_defaults_parsing_and_fallback_chain() {
    assert_eq!(Locale::default(), Locale::ZhCn);
    assert!(Locale::ZhCn.is_default());
    assert!(!Locale::EnUs.is_default());
    assert_eq!(Locale::ZhCn.tag(), "zh-CN");
    assert_eq!(Locale::EnUs.tag(), "en-US");
    assert_eq!(Locale::from_tag("zh-CN"), Some(Locale::ZhCn));
    assert_eq!(Locale::from_tag("zh_Hans_CN"), Some(Locale::ZhCn));
    assert_eq!(Locale::from_tag("en_US"), Some(Locale::EnUs));
    assert_eq!(Locale::from_tag("fr-FR"), None);
    assert_eq!(Locale::resolve_or_default("unknown"), Locale::ZhCn);
    assert_eq!(Locale::EnUs.fallback_chain(), &[Locale::EnUs, Locale::ZhCn]);
    assert_eq!(Locale::ZhCn.toggle(), Locale::EnUs);
    assert_eq!(Locale::EnUs.toggle(), Locale::ZhCn);
}

#[test]
fn bilingual_catalog_has_100_percent_coverage_zero_empty_and_zero_jargon() {
    let report = audit_catalog_integrity();
    assert!(report.is_clean(), "catalog audit failed: {report:?}");
    assert_eq!(report.total_keys, MessageKey::ALL.len());
    assert_eq!(report.zh_cn_covered, MessageKey::ALL.len());
    assert_eq!(report.en_us_covered, MessageKey::ALL.len());

    let forbidden_internal = [
        concat!("A", "DR"),
        concat!("Iss", "ue"),
        concat!("P", "R"),
        concat!("unbound-", "ui"),
        concat!("unbound-", "webview"),
        concat!("Vul", "kan"),
        concat!("F", "FI"),
        concat!("M", "CP"),
        concat!("Patch", "Graph"),
        concat!("Bpm", "Milli"),
        concat!("Sample", "Frame"),
        concat!("P", "PQ"),
        concat!("Engine", "Snapshot"),
        concat!("View", "Builder"),
        concat!("Offscreen", "TestHarness"),
        concat!("Lava", "pipe"),
        concat!("Win", "VDD"),
    ];

    for &key in MessageKey::ALL {
        for &locale in Locale::ALL {
            let text = lookup_raw(locale, key);
            assert!(!text.trim().is_empty(), "empty text for {locale:?} {key:?}");
            for token in forbidden_internal {
                assert!(
                    !text.contains(token),
                    "forbidden internal token `{token}` found in {locale:?} {key:?}: {text}"
                );
            }
        }
        let zh = lookup_raw(Locale::ZhCn, key);
        assert!(
            !zh.contains("音轨"),
            "zh-CN must use 轨道 instead of 音轨 in {key:?}: {zh}"
        );
        assert!(
            !zh.contains("拍/分"),
            "zh-CN must use BPM instead of 拍/分 in {key:?}: {zh}"
        );
    }
}

#[test]
fn template_interpolation_resolves_placeholders_and_rejects_missing() {
    let zh = format_message(
        Locale::ZhCn,
        MessageKey::I18nCoverageSummary,
        &[("keys", "140"), ("terms", "28")],
    )
    .expect("zh coverage summary");
    assert!(!zh.contains('{'));
    assert!(!zh.contains('}'));
    assert!(zh.contains("140"));
    assert!(zh.contains("28"));

    let en = format_message(
        Locale::EnUs,
        MessageKey::I18nCoverageSummary,
        &[("keys", "140"), ("terms", "28")],
    )
    .expect("en coverage summary");
    assert!(!en.contains('{'));
    assert!(!en.contains('}'));
    assert!(en.contains("140"));
    assert!(en.contains("28"));

    let err = format_message(
        Locale::ZhCn,
        MessageKey::I18nLoudnessTargetSummary,
        &[("lufs", "-14.0 LUFS")],
    )
    .expect_err("missing dbtp placeholder must fail");
    assert!(matches!(
        err,
        FormatError::MissingPlaceholder { placeholder, .. } if placeholder == "dbtp"
    ));

    let unresolved = format_message(
        Locale::EnUs,
        MessageKey::I18nTrackCountSummary,
        &[("count", "{nested}")],
    )
    .expect_err("unresolved placeholder in output must fail");
    assert!(matches!(
        unresolved,
        FormatError::UnresolvedPlaceholder { placeholder, .. } if placeholder == "nested"
    ));
}

#[test]
fn acoustic_unit_formatters_match_commercial_standards() {
    assert_eq!(format_lufs(-14.0), "-14.0 LUFS");
    assert_eq!(format_lufs(-0.01), "0.0 LUFS");
    assert_eq!(format_lufs(0.5), "+0.5 LUFS");
    assert_eq!(format_lufs(-140.0), "-∞ LUFS");
    assert_eq!(format_lufs(f64::NEG_INFINITY), "-∞ LUFS");
    assert_eq!(format_lufs(f64::NAN), "-- LUFS");

    assert_eq!(format_dbtp(-1.0), "-1.0 dBTP");
    assert_eq!(format_dbtp(-0.3), "-0.3 dBTP");
    assert_eq!(format_dbtp(0.2), "+0.2 dBTP");
    assert_eq!(format_dbtp(-0.01), "0.0 dBTP");
    assert_eq!(format_dbtp(f64::NEG_INFINITY), "-∞ dBTP");

    assert_eq!(format_db(-12.0), "-12.0 dB");
    assert_eq!(format_db(3.5), "+3.5 dB");

    assert_eq!(format_hz(440.0), "440 Hz");
    assert_eq!(format_hz(82.4), "82.4 Hz");
    assert_eq!(format_hz(1_000.0), "1.00 kHz");
    assert_eq!(format_hz(44_100.0), "44.1 kHz");
    assert_eq!(format_hz(48_000.0), "48.0 kHz");
    assert_eq!(format_hz(-10.0), "-- Hz");

    assert_eq!(format_ms(5.33), "5.33 ms");
    assert_eq!(format_ms(10.66), "10.7 ms");
    assert_eq!(format_ms(125.4), "125 ms");
    assert_eq!(format_ms(-1.0), "-- ms");

    assert_eq!(format_bpm(120.0), "120 BPM");
    assert_eq!(format_bpm(128.5), "128.5 BPM");
    assert_eq!(format_bpm(0.0), "-- BPM");
    assert_eq!(format_bpm_milli(120_000), "120 BPM");
    assert_eq!(format_bpm_milli(128_500), "128.5 BPM");
    assert_eq!(format_tempo_signature(120.0, 4, 4), "120 BPM · 4/4");
    assert_eq!(format_duration_ms(214_580), "03:34.580");

    let zh_target = format_loudness_target(Locale::ZhCn, -14.0, -1.0);
    assert_eq!(zh_target, "目标响度 -14.0 LUFS / 真峰值上限 -1.0 dBTP");
    let en_target = format_loudness_target(Locale::EnUs, -14.0, -1.0);
    assert_eq!(en_target, "Target -14.0 LUFS / True Peak Ceiling -1.0 dBTP");

    let zh_latency = format_latency_summary(Locale::ZhCn, 5.33, 5.33);
    assert_eq!(zh_latency, "输入 5.33 ms · 输出 5.33 ms · 往返 10.7 ms");
    let en_latency = format_latency_summary(Locale::EnUs, 5.33, 5.33);
    assert_eq!(en_latency, "In 5.33 ms · Out 5.33 ms · Round-Trip 10.7 ms");
}

#[test]
fn glossary_integrity_and_filtering() {
    let mut ids = BTreeSet::new();
    for entry in AUDIO_GLOSSARY {
        assert!(ids.insert(entry.id), "duplicate glossary id: {}", entry.id);
        assert!(!entry.zh_cn.trim().is_empty());
        assert!(!entry.en_us.trim().is_empty());
        assert!(!entry.zh_cn.contains("音轨"));
        assert!(!entry.zh_cn.contains("拍/分"));
    }

    for &cat in GlossaryCategory::ALL {
        let items = glossary_for_category(Some(cat));
        assert!(!items.is_empty(), "empty glossary category: {cat:?}");
        assert!(items.iter().all(|e| e.category == cat));
    }

    let lufs_hits = search_glossary("LUFS");
    assert!(!lufs_hits.is_empty());
    let track_hits = search_glossary("轨道");
    assert!(track_hits.iter().any(|e| e.id == "track"));
}

#[test]
fn runtime_locale_switching_and_state_transitions() {
    let mut state = I18nState::default();
    assert_eq!(state.locale, Locale::ZhCn);
    assert_eq!(state.switch_count, 0);
    assert_eq!(
        Translator::new(state.locale).t(MessageKey::TrackSingular),
        "轨道"
    );

    assert!(!state.apply_action(I18nAction::SetLocale(Locale::ZhCn)));
    assert!(state.apply_action(I18nAction::SetLocale(Locale::EnUs)));
    assert_eq!(state.locale, Locale::EnUs);
    assert_eq!(state.switch_count, 1);
    assert!(state.status_message.contains("English (US)"));
    assert_eq!(
        Translator::new(state.locale).t(MessageKey::TrackSingular),
        "Track"
    );

    assert!(state.apply_action(I18nAction::SelectPreset(AcousticPreviewPreset::ClubMaster)));
    assert_eq!(state.active_preset, AcousticPreviewPreset::ClubMaster);
    assert!(state.apply_action(I18nAction::SelectCategory(Some(
        GlossaryCategory::Mastering
    ))));
    assert_eq!(state.selected_category, Some(GlossaryCategory::Mastering));

    assert!(state.apply_action(I18nAction::ToggleTheme));
    assert_eq!(state.theme, ThemeKind::Light);

    let app = I18nHarnessApp::new(Locale::ZhCn, ThemeKind::Dark, 1280.0, 800.0);
    let mut runtime = AppRuntime::new(app, Vec2::new(1280.0, 800.0));
    assert_eq!(runtime.state().locale, Locale::ZhCn);
    assert!(runtime.state_mut().apply_action(I18nAction::ToggleLocale));
    assert_eq!(runtime.state().locale, Locale::EnUs);
}

#[test]
fn offscreen_renders_bilingual_and_dual_theme_at_standard_and_compact_viewports() {
    let dump_dir = std::env::var("UNBOUND_I18N_DUMP_DIR")
        .ok()
        .map(PathBuf::from);
    if let Some(dir) = &dump_dir {
        let _ = fs::create_dir_all(dir);
    }

    let app_1280 = I18nHarnessApp::new(Locale::ZhCn, ThemeKind::Dark, 1280.0, 800.0);
    let Ok(mut harness_1280) = OffscreenTestHarness::try_new(app_1280, 1280, 800) else {
        return;
    };
    let rect_1280 = Rect::new(0.0, 0.0, 1280.0, 800.0);

    harness_1280.runtime_mut().set_theme(ThemeKind::Dark);
    let zh_dark_1280 = harness_1280
        .render_frame(0.0)
        .expect("render zh-CN dark 1280x800");
    assert!(!zh_dark_1280.region_is_uniform(rect_1280));

    harness_1280
        .runtime_mut()
        .state_mut()
        .apply_action(I18nAction::SetLocale(Locale::EnUs));
    harness_1280.runtime_mut().invalidate();
    let en_dark_1280 = harness_1280
        .render_frame(1.0 / 60.0)
        .expect("render en-US dark 1280x800");
    assert!(!en_dark_1280.region_is_uniform(rect_1280));
    assert!(
        en_dark_1280.diff_region_ratio(&zh_dark_1280, rect_1280, 4) > 0.001,
        "zh-CN and en-US frames at 1280x800 must visibly differ"
    );

    let app_1024 = I18nHarnessApp::new(Locale::ZhCn, ThemeKind::Light, 1024.0, 720.0);
    let Ok(mut harness_1024) = OffscreenTestHarness::try_new(app_1024, 1024, 720) else {
        return;
    };
    let rect_1024 = Rect::new(0.0, 0.0, 1024.0, 720.0);

    harness_1024.runtime_mut().set_theme(ThemeKind::Light);
    let zh_light_1024 = harness_1024
        .render_frame(0.0)
        .expect("render zh-CN light 1024x720");
    assert!(!zh_light_1024.region_is_uniform(rect_1024));

    harness_1024
        .runtime_mut()
        .state_mut()
        .apply_action(I18nAction::SetLocale(Locale::EnUs));
    harness_1024.runtime_mut().invalidate();
    let en_light_1024 = harness_1024
        .render_frame(1.0 / 60.0)
        .expect("render en-US light 1024x720");
    assert!(!en_light_1024.region_is_uniform(rect_1024));
    assert!(
        en_light_1024.diff_region_ratio(&zh_light_1024, rect_1024, 4) > 0.001,
        "zh-CN and en-US frames at 1024x720 must visibly differ"
    );

    if let Some(dir) = &dump_dir {
        zh_dark_1280
            .save_png(dir.join("i18n-zh-cn-dark-1280x800.png"))
            .expect("save zh dark 1280 png");
        en_dark_1280
            .save_png(dir.join("i18n-en-us-dark-1280x800.png"))
            .expect("save en dark 1280 png");
        zh_light_1024
            .save_png(dir.join("i18n-zh-cn-light-1024x720.png"))
            .expect("save zh light 1024 png");
        en_light_1024
            .save_png(dir.join("i18n-en-us-light-1024x720.png"))
            .expect("save en light 1024 png");
    }
}
