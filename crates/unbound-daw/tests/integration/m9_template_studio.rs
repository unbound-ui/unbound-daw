use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use unbound_app::prelude::{
    AppContext, AppEvent, AppRuntime, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::views::template_studio::{
    KEY_CARD_DEFAULT_BASE, KEY_CARD_FAV_BASE, KEY_CARD_PIN_BASE, KEY_FILTER_FAV_BTN,
    KEY_SAVE_CLEAR_AUDIO_BTN, KEY_SAVE_SUBMIT_BTN, KEY_TAB_SAVE_AS_BTN, KEY_TAB_WIZARD_BTN,
    KEY_WIZARD_BPM_UP_BTN, KEY_WIZARD_DELAY_TOGGLE, KEY_WIZARD_GENERATE_BTN,
    KEY_WIZARD_GROUP_TOGGLE, KEY_WIZARD_TIME_SIG_BTN, TemplateStudioAction, TemplateStudioTab,
    TemplateStudioViewState, TemplateStudioViewportMetrics, UI_COPY_CATALOG,
    apply_template_studio_action, build_template_studio_panel, build_topology_preview_commands,
    commercial_genre_key, indexed_template_key,
};
use unbound_daw_core::audio_clip::{AudioAssetRef, AudioClip, AudioFadeCurve};
use unbound_daw_core::model::{BusKind, MidiClip, MidiNote, MidiPitch, MidiVelocity};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::persistence::{decode_json, encode_json};
use unbound_daw_core::template_studio::{
    CommercialTemplateId, LoudnessScenario, MusicalKey, MusicalScale, QuickStartWizardConfig,
    SanitizeOptions, TEMPLATE_FILE_EXTENSION, TemplateCategory, TemplateFilterQuery,
    UserTemplateLibrary, build_commercial_template_project, commercial_template_catalog,
    generate_quick_start_project, preview_quick_start, sanitize_project_for_template,
    verify_bus_topology_integrity,
};
use unbound_daw_core::timebase::{Tick, TickDuration, TickRange};
use unbound_daw_dsp::DspNodeRegistry;
use unbound_ui::math::{Rect, Vec2};
use unbound_ui::theme::ThemeKind;

static M9_TPL_SEQ: AtomicU64 = AtomicU64::new(0);

fn temp_dir(label: &str) -> PathBuf {
    let seq = M9_TPL_SEQ.fetch_add(1, Ordering::Relaxed);
    let pid = std::process::id();
    let dir = std::env::temp_dir().join(format!("unbound_daw_m9_tpl_{label}_{pid}_{seq}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    dir
}

struct TemplateStudioHarnessApp {
    initial_theme: ThemeKind,
    viewport_width: f32,
    viewport_height: f32,
    scale_factor: f32,
    initial_tab: TemplateStudioTab,
}

impl TemplateStudioHarnessApp {
    fn new(
        theme: ThemeKind,
        width: f32,
        height: f32,
        scale_factor: f32,
        tab: TemplateStudioTab,
    ) -> Self {
        Self {
            initial_theme: theme,
            viewport_width: width,
            viewport_height: height,
            scale_factor,
            initial_tab: tab,
        }
    }
}

impl Application for TemplateStudioHarnessApp {
    type State = TemplateStudioViewState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        TemplateStudioViewState {
            active_tab: self.initial_tab,
            theme: self.initial_theme,
            ..TemplateStudioViewState::default()
        }
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let AppEvent::Theme { kind } = event {
            state.theme = kind;
            return EventOutcome::new(DirtyFlags::PAINT);
        }
        if let Some(action) = event.action::<TemplateStudioAction>(ctx)
            && apply_template_studio_action(state, &action)
        {
            return EventOutcome::new(DirtyFlags::PAINT | DirtyFlags::LAYOUT);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, view: &mut ViewBuilder<'_>) {
        let metrics = TemplateStudioViewportMetrics::from_viewport(
            self.viewport_width,
            self.viewport_height,
            self.scale_factor,
        );
        build_template_studio_panel(state, metrics, view);
    }
}

#[test]
fn sanitize_save_as_template_clears_clips_preserves_topology_and_validates() {
    let registry = DspNodeRegistry::new();
    let mut source = build_commercial_template_project(CommercialTemplateId::ModernPopHybrid)
        .expect("build commercial pop template");

    source.loop_enabled = true;
    source.loop_region = Some(
        TickRange::from_start_and_duration(Tick::ZERO, TickDuration::new(3840).unwrap()).unwrap(),
    );

    let asset_id = source.id_allocator.allocate_audio_asset().unwrap();
    source.audio_assets.insert(
        asset_id,
        AudioAssetRef {
            id: asset_id,
            name: NonEmptyString::new("人声素材.wav").unwrap(),
            relative_path: "assets/vocal.wav".to_owned(),
            sample_rate_hz: 48_000,
            channels: 2,
            frame_count: 96_000,
            content_fnv1a_64: 0x0123_4567_89ab_cdef,
            extra_fields: BTreeMap::new(),
        },
    );

    let first_track_id = *source.tracks.keys().next().unwrap();
    let clip_id = source.id_allocator.allocate_clip().unwrap();
    let note_id = source.id_allocator.allocate_note().unwrap();
    let audio_clip_id = source.id_allocator.allocate_audio_clip().unwrap();

    let mut notes = BTreeMap::new();
    notes.insert(
        note_id,
        MidiNote {
            id: note_id,
            start_offset: Tick::ZERO,
            duration: TickDuration::new(480).unwrap(),
            pitch: MidiPitch::new(60).unwrap(),
            velocity: MidiVelocity::new(100).unwrap(),
            extra_fields: BTreeMap::new(),
        },
    );

    let track = source.tracks.get_mut(&first_track_id).unwrap();
    track.mute = true;
    track.solo = true;
    track.clips.insert(
        clip_id,
        MidiClip {
            id: clip_id,
            name: NonEmptyString::new("临时鼓点片段").unwrap(),
            start: Tick::ZERO,
            duration: TickDuration::new(1920).unwrap(),
            notes,
            extra_fields: BTreeMap::new(),
        },
    );
    track.audio_clips.insert(
        audio_clip_id,
        AudioClip {
            id: audio_clip_id,
            name: NonEmptyString::new("人声干声").unwrap(),
            asset_id,
            start: Tick::ZERO,
            duration: TickDuration::new(1920).unwrap(),
            source_offset_frames: 0,
            gain_db: unbound_daw_core::model::GainDb::new(0.0).unwrap(),
            fade_in_ticks: 0,
            fade_out_ticks: 0,
            fade_curve: AudioFadeCurve::Linear,
            muted: false,
            stretch_mode: unbound_daw_core::tempo_map::AudioStretchMode::Off,
            stretch_ratio_milli: unbound_daw_core::tempo_map::StretchRatioMilli::default(),
            source_bpm_milli: None,
            extra_fields: BTreeMap::new(),
        },
    );

    source.validate(&registry).expect("source project valid");

    let original_track_count = source.tracks.len();
    let original_bus_count = source.buses.len();
    let original_send_count: usize = source.tracks.values().map(|t| t.sends.len()).sum();

    let (sanitized, report) =
        sanitize_project_for_template(&source, "个人流行母版", &SanitizeOptions::default())
            .expect("sanitize project");

    assert_eq!(report.removed_midi_clips, 1);
    assert_eq!(report.removed_audio_clips, 1);
    assert_eq!(report.removed_audio_assets, 1);
    assert!(report.reset_loop_region);
    assert_eq!(report.preserved_tracks, original_track_count);
    assert_eq!(report.preserved_sends, original_send_count);
    assert!(report.preserved_master_fx);

    assert!(!sanitized.loop_enabled);
    assert!(sanitized.loop_region.is_none());
    assert!(sanitized.audio_assets.is_empty());
    assert_eq!(sanitized.tracks.len(), original_track_count);
    assert_eq!(sanitized.buses.len(), original_bus_count);
    assert!(sanitized.tracks.values().all(|t| t.clips.is_empty()));
    assert!(sanitized.tracks.values().all(|t| t.audio_clips.is_empty()));
    assert!(sanitized.tracks.values().all(|t| !t.mute && !t.solo));
    assert!(sanitized.master_fx.is_some());

    sanitized
        .validate(&registry)
        .expect("sanitized template must pass Project::validate");
    verify_bus_topology_integrity(&sanitized).expect("sanitized bus topology intact");
}

#[test]
fn commercial_four_full_bus_templates_validate_with_acyclic_bus_topology() {
    let registry = DspNodeRegistry::new();
    let catalog = commercial_template_catalog();
    assert_eq!(catalog.len(), 4);

    for desc in catalog {
        let project =
            build_commercial_template_project(desc.id).expect("build commercial template");
        project
            .validate(&registry)
            .expect("commercial template passes Project::validate");

        let topo = verify_bus_topology_integrity(&project)
            .expect("commercial template passes topology verification");
        assert!(topo.track_count >= 4);
        assert!(topo.group_bus_count >= 2);
        assert!(topo.return_bus_count >= 2);
        assert!(topo.send_route_count >= 2);
        assert!(topo.has_master_fx);

        let encoded = encode_json(&project).expect("encode commercial template");
        let decoded = decode_json(&encoded, &registry).expect("decode commercial template");
        assert_eq!(decoded.project.tracks.len(), project.tracks.len());
        assert_eq!(decoded.project.buses.len(), project.buses.len());
    }
}

#[test]
fn quick_start_wizard_reflects_bpm_time_sig_loudness_and_bus_toggles() {
    let registry = DspNodeRegistry::new();

    let full_cfg = QuickStartWizardConfig {
        project_name: "深夜电音全总线".to_owned(),
        genre: CommercialTemplateId::EdmFullBus,
        bpm_milli: 134_000,
        time_sig_numerator: 6,
        time_sig_denominator: 8,
        musical_key: MusicalKey::A,
        musical_scale: MusicalScale::Minor,
        loudness_scenario: LoudnessScenario::Club,
        enable_group_buses: true,
        enable_reverb_send: true,
        enable_delay_send: true,
        enable_master_protection_chain: true,
    };
    let full_preview = preview_quick_start(&full_cfg).expect("preview full wizard");
    let full_project = generate_quick_start_project(&full_cfg).expect("generate full wizard");
    full_project.validate(&registry).expect("full wizard valid");

    assert_eq!(full_project.timebase.bpm_milli().get(), 134_000);
    assert_eq!(full_project.timebase.time_signature().numerator(), 6);
    assert_eq!(
        full_project
            .timebase
            .time_signature()
            .beat_unit()
            .denominator(),
        8
    );
    assert_eq!(full_project.tracks.len(), full_preview.tracks.len());
    let group_cnt = full_project
        .buses
        .values()
        .filter(|b| b.kind == BusKind::Group)
        .count();
    let return_cnt = full_project
        .buses
        .values()
        .filter(|b| b.kind == BusKind::Return)
        .count();
    assert_eq!(group_cnt, full_preview.group_buses.len());
    assert_eq!(return_cnt, full_preview.return_buses.len());
    assert!(full_project.master_fx.is_some());

    let stripped_cfg = QuickStartWizardConfig {
        enable_group_buses: false,
        enable_reverb_send: false,
        enable_delay_send: false,
        enable_master_protection_chain: false,
        ..full_cfg
    };
    let stripped_preview = preview_quick_start(&stripped_cfg).expect("preview stripped wizard");
    let stripped_project =
        generate_quick_start_project(&stripped_cfg).expect("generate stripped wizard");
    stripped_project
        .validate(&registry)
        .expect("stripped wizard valid");

    assert!(stripped_preview.group_buses.is_empty());
    assert!(stripped_preview.return_buses.is_empty());
    assert!(stripped_project.buses.is_empty());
    assert!(stripped_project.master_fx.is_none());
    assert!(stripped_project.tracks.values().all(|t| t.sends.is_empty()));
}

#[test]
fn user_template_library_atomic_persistence_corrupt_skip_favorites_default_and_io() {
    let registry = DspNodeRegistry::new();
    let root = temp_dir("library_store");

    let mut lib = UserTemplateLibrary::open(&root).expect("open empty library");
    assert_eq!(lib.user_template_count(), 0);
    assert!(lib.load_warnings().is_empty());

    let source = build_commercial_template_project(CommercialTemplateId::CinematicOrchestralStems)
        .expect("build cinematic template");
    let (saved_meta, _report) = lib
        .save_from_project(
            &source,
            unbound_daw_core::template_studio::SaveTemplateRequest {
                name: "管弦分轨自定义版",
                category: TemplateCategory::Cinematic,
                description: "个人影视配乐起步架构",
                author: "林作曲",
                tags: vec!["管弦".to_owned(), "影视".to_owned(), "管弦".to_owned()],
            },
            &SanitizeOptions::default(),
        )
        .expect("save user template");
    assert_eq!(saved_meta.tags.len(), 2);

    assert!(lib.toggle_favorite(&saved_meta.id).expect("toggle fav"));
    assert!(lib.toggle_pinned(&saved_meta.id).expect("toggle pin"));
    lib.set_default_startup_template(Some(&saved_meta.id))
        .expect("set default startup");

    let export_path = root.join("exports").join("exported_tpl.udaw-template.json");
    lib.export_template_to_file(&saved_meta.id, &export_path)
        .expect("export template");

    fs::write(
        root.join(format!("corrupted_file{TEMPLATE_FILE_EXTENSION}")),
        "{ this is broken json",
    )
    .expect("write corrupt template");
    fs::write(
        root.join(format!("bad_version{TEMPLATE_FILE_EXTENSION}")),
        r#"{"schema_version": 99, "metadata": {}, "project": {}}"#,
    )
    .expect("write bad version template");

    let mut reloaded = UserTemplateLibrary::open(&root).expect("reopen with corrupt files");
    assert_eq!(reloaded.user_template_count(), 1);
    assert_eq!(reloaded.load_warnings().len(), 2);
    for warning in reloaded.load_warnings() {
        assert!(warning.message_zh.contains("已自动跳过"));
    }
    assert_eq!(
        reloaded.default_startup_template_id(),
        Some(saved_meta.id.as_str())
    );

    let fav_items = reloaded.list_filtered(&TemplateFilterQuery {
        favorites_only: true,
        ..TemplateFilterQuery::default()
    });
    assert_eq!(fav_items.len(), 1);
    assert_eq!(fav_items[0].id, saved_meta.id);
    assert!(fav_items[0].pinned);

    let imported_meta = reloaded
        .import_template_from_file(&export_path)
        .expect("import exported template");
    assert_ne!(imported_meta.id, saved_meta.id);
    assert_eq!(reloaded.user_template_count(), 2);

    let instantiated = reloaded
        .instantiate_template(&imported_meta.id)
        .expect("instantiate imported");
    instantiated
        .validate(&registry)
        .expect("instantiated user template validates");

    let has_tmp = fs::read_dir(&root)
        .unwrap()
        .filter_map(Result::ok)
        .any(|entry| {
            entry
                .file_name()
                .to_str()
                .is_some_and(|name| name.contains(".tmp."))
        });
    assert!(!has_tmp, "atomic write must leave zero temporary files");

    let _ = fs::remove_dir_all(&root);
}

#[test]
fn template_studio_views_render_dark_light_narrow_and_interactive_dispatch() {
    for tab in [
        TemplateStudioTab::Library,
        TemplateStudioTab::CommercialPacks,
        TemplateStudioTab::QuickStartWizard,
        TemplateStudioTab::SaveAsTemplate,
    ] {
        let mut runtime = AppRuntime::new(
            TemplateStudioHarnessApp::new(ThemeKind::Dark, 1280.0, 800.0, 1.0, tab),
            Vec2::new(1280.0, 800.0),
        );
        let dark_report = runtime.frame(1.0 / 60.0);
        assert!(dark_report.primitives > 0);

        runtime.set_theme(ThemeKind::Light);
        let light_report = runtime.frame(1.0 / 60.0);
        assert!(light_report.primitives > 0);

        let mut narrow = AppRuntime::new(
            TemplateStudioHarnessApp::new(ThemeKind::Light, 960.0, 680.0, 1.5, tab),
            Vec2::new(960.0, 680.0),
        );
        let narrow_report = narrow.frame(1.0 / 60.0);
        assert!(narrow_report.primitives > 0);
    }

    let preview = preview_quick_start(&QuickStartWizardConfig::default()).unwrap();
    let dark_cmds = build_topology_preview_commands(&preview, ThemeKind::Dark, 480.0, 112.0);
    let light_cmds = build_topology_preview_commands(&preview, ThemeKind::Light, 480.0, 112.0);
    assert!(!dark_cmds.is_empty());
    assert_ne!(dark_cmds, light_cmds);

    let mut runtime = AppRuntime::new(
        TemplateStudioHarnessApp::new(
            ThemeKind::Dark,
            1280.0,
            800.0,
            1.0,
            TemplateStudioTab::Library,
        ),
        Vec2::new(1280.0, 800.0),
    );
    let _ = runtime.frame(1.0 / 60.0);

    for key in [
        indexed_template_key(KEY_CARD_FAV_BASE, 0),
        indexed_template_key(KEY_CARD_PIN_BASE, 0),
        indexed_template_key(KEY_CARD_DEFAULT_BASE, 0),
        KEY_FILTER_FAV_BTN,
        KEY_TAB_WIZARD_BTN,
        commercial_genre_key(CommercialTemplateId::EdmFullBus),
        KEY_WIZARD_BPM_UP_BTN,
        KEY_WIZARD_TIME_SIG_BTN,
        KEY_WIZARD_GROUP_TOGGLE,
        KEY_WIZARD_DELAY_TOGGLE,
        KEY_WIZARD_GENERATE_BTN,
        KEY_TAB_SAVE_AS_BTN,
        KEY_SAVE_CLEAR_AUDIO_BTN,
        KEY_SAVE_SUBMIT_BTN,
    ] {
        runtime.dispatch(AppEvent::Click {
            node: key,
            pos: Vec2::ZERO,
            count: 1,
        });
        let _ = runtime.frame(1.0 / 60.0);
    }

    let state = runtime.state();
    assert!(state.filter.favorites_only);
    assert!(state.default_startup_template_id.is_some());
    assert_eq!(state.wizard_config.genre, CommercialTemplateId::EdmFullBus);
    assert_eq!(state.wizard_config.bpm_milli, 130_000);
    assert_eq!(state.wizard_config.time_sig_numerator, 3);
    assert!(!state.wizard_config.enable_group_buses);
    assert!(!state.wizard_config.enable_delay_send);
    assert!(state.pending_wizard_generate);
    assert!(!state.save_draft.options.clear_audio_clips);
    assert!(state.pending_save_as_template);
    assert_eq!(state.active_tab, TemplateStudioTab::SaveAsTemplate);
}

#[test]
fn template_studio_offscreen_visual_capture_dual_theme_and_narrow() {
    let capture_dir = std::env::var_os("TEMPLATE_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create capture dir");
    }

    let cases = [
        (
            "library_1280x800_dark",
            1280u32,
            800u32,
            ThemeKind::Dark,
            TemplateStudioTab::Library,
        ),
        (
            "library_1280x800_light",
            1280u32,
            800u32,
            ThemeKind::Light,
            TemplateStudioTab::Library,
        ),
        (
            "wizard_1280x800_dark",
            1280u32,
            800u32,
            ThemeKind::Dark,
            TemplateStudioTab::QuickStartWizard,
        ),
        (
            "save_as_1024x720_light",
            1024u32,
            720u32,
            ThemeKind::Light,
            TemplateStudioTab::SaveAsTemplate,
        ),
    ];

    let mut dark_library_img = None;
    for (name, w, h, theme, tab) in cases {
        let app = TemplateStudioHarnessApp::new(theme, w as f32, h as f32, 1.0, tab);
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, w, h) else {
            return;
        };
        harness.runtime_mut().set_theme(theme);
        let img = harness.render_frame(0.0).expect("render offscreen frame");
        let full_rect = Rect::new(0.0, 0.0, w as f32, h as f32);
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save screenshot png");
        }

        if name == "library_1280x800_dark" {
            dark_library_img = Some(img);
        } else if name == "library_1280x800_light"
            && let Some(dark_img) = &dark_library_img
        {
            assert!(img.diff_region_ratio(dark_img, full_rect, 4) > 0.01);
        }
    }
}

#[test]
fn template_studio_ui_copy_has_zero_forbidden_jargon() {
    let banned_terms = [
        "ADR",
        "Issue",
        "PR",
        "unbound-ui",
        "Vulkan",
        "FFI",
        "MCP",
        "PatchGraph",
        "BpmMilli",
        "PPQ",
        "DSP",
        "JSON",
        "Bundle",
        "Manifest",
    ];
    assert!(!UI_COPY_CATALOG.is_empty());
    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        for term in banned_terms {
            assert!(
                !entry.contains(term),
                "forbidden term '{term}' found in ui copy '{entry}'"
            );
        }
    }
}
