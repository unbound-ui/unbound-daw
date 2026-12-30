use std::collections::BTreeMap;
use std::fs;
use std::path::PathBuf;
use std::time::{Instant, SystemTime, UNIX_EPOCH};

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::views::keymap_studio::{
    KEY_KEYMAP_BINDING_LIST, KEY_KEYMAP_PRESET_ROW, KEY_KEYMAP_STUDIO_ROOT, KeyCaptureOutcome,
    KeyCaptureState, KeymapStudioAction, KeymapStudioState, KeymapStudioTab,
    KeymapStudioViewportMetrics, UI_COPY_CATALOG, build_keymap_studio_view,
};
use unbound_daw_core::arranger_track::{
    ArrangerSection, ArrangerSectionId, ArrangerSectionKind, ArrangerTrackDocument,
    store_arranger_track,
};
use unbound_daw_core::audio_clip::{AudioClip, AudioFadeCurve};
use unbound_daw_core::automation::{AutomationLane, AutomationTarget};
use unbound_daw_core::id::{
    AudioAssetId, AudioClipId, AutomationLaneId, BusId, ClipId, PatchNodeId, TrackId,
};
use unbound_daw_core::keymap::{
    ActionMacro, BindingTarget, BuiltinCommandId, ConflictResolution, EntityKind,
    GlobalEntityIndex, KeyChord, KeyCode, KeyModifiers, KeyScope, KeymapError, KeymapPresetId,
    KeymapProfile, MacroId, MacroStep, expand_macro,
};
use unbound_daw_core::model::{BusKind, GainDb, MidiClip, MixerBus, Pan, Project, Track};
use unbound_daw_core::patch::{NodeKindId, NonEmptyString, ParamKey, PatchGraph, PatchNode};
use unbound_daw_core::tempo_map::{AudioStretchMode, StretchRatioMilli};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, Tick, TickDuration, TimeSignature, Timebase};
use unbound_ui::math::Rect;
use unbound_ui::theme::ThemeKind;

fn unique_keymap_path(tag: &str) -> PathBuf {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    std::env::temp_dir()
        .join(format!(
            "unbound_daw_m9_keymap_{tag}_{}_{nanos}",
            std::process::id()
        ))
        .join("keymap_profile.json")
}

fn build_large_test_project() -> Project {
    let mut project = Project::new(
        NonEmptyString::new("商业流行母带测试工程").expect("project name"),
        Timebase::new(
            BpmMilli::new(120_000).expect("bpm"),
            TimeSignature::new(4, BeatUnit::Quarter).expect("time sig"),
        ),
    );

    let track_names = [
        "底鼓 Kick",
        "军鼓 Snare",
        "贝斯 Bass",
        "主唱人声 Vocal",
        "钢琴 Piano",
        "合成主音 Lead",
        "铺底弦乐 Pad",
        "吉他 Guitar",
        "和声 ChorusVocal",
        "打击乐 Perc",
    ];

    let mut next_clip_id = 1_u64;
    let mut next_audio_clip_id = 1_u64;
    let mut next_node_id = 1_u64;
    let mut next_lane_id = 1_u64;

    for (t_idx, t_name) in track_names.iter().enumerate() {
        let track_id = TrackId::new((t_idx + 1) as u64);
        let out_node_id = PatchNodeId::new(next_node_id);
        next_node_id += 1;
        let mut patch = PatchGraph::new(PatchNode {
            id: out_node_id,
            kind: NodeKindId::new("parametric_eq").expect("fx kind"),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        });
        let fx_kinds = ["compressor", "hall_reverb", "tape_delay", "saturator"];
        for fx_kind in fx_kinds {
            let node_id = PatchNodeId::new(next_node_id);
            next_node_id += 1;
            patch.nodes.insert(
                node_id,
                PatchNode {
                    id: node_id,
                    kind: NodeKindId::new(fx_kind).expect("fx kind"),
                    bypass: false,
                    params: BTreeMap::new(),
                    extra_fields: BTreeMap::new(),
                },
            );
        }

        let mut clips = BTreeMap::new();
        for c_idx in 0..20_u64 {
            let clip_id = ClipId::new(next_clip_id);
            next_clip_id += 1;
            let clip_name = if t_idx == 3 && c_idx == 0 {
                "副歌人声主轨片段".to_string()
            } else {
                format!("{t_name} 乐句片段 {}", c_idx + 1)
            };
            clips.insert(
                clip_id,
                MidiClip {
                    id: clip_id,
                    name: NonEmptyString::new(clip_name).expect("clip name"),
                    start: Tick::new(c_idx * 1920),
                    duration: TickDuration::new(1920).expect("clip duration"),
                    notes: BTreeMap::new(),
                    extra_fields: BTreeMap::new(),
                },
            );
        }

        let mut audio_clips = BTreeMap::new();
        for a_idx in 0..10_u64 {
            let audio_clip_id = AudioClipId::new(next_audio_clip_id);
            next_audio_clip_id += 1;
            audio_clips.insert(
                audio_clip_id,
                AudioClip {
                    id: audio_clip_id,
                    asset_id: AudioAssetId::new(1),
                    name: NonEmptyString::new(format!("{t_name} 录音采样 {}", a_idx + 1))
                        .expect("audio clip name"),
                    start: Tick::new(a_idx * 3840),
                    duration: TickDuration::new(3840).expect("audio clip duration"),
                    source_offset_frames: 0,
                    gain_db: GainDb::new(0.0).expect("gain"),
                    fade_in_ticks: 0,
                    fade_out_ticks: 0,
                    fade_curve: AudioFadeCurve::Linear,
                    muted: false,
                    stretch_mode: AudioStretchMode::default(),
                    stretch_ratio_milli: StretchRatioMilli::default(),
                    source_bpm_milli: None,
                    extra_fields: BTreeMap::new(),
                },
            );
        }

        project.tracks.insert(
            track_id,
            Track {
                id: track_id,
                name: NonEmptyString::new(*t_name).expect("track name"),
                mute: false,
                solo: false,
                gain_db: GainDb::new(0.0).expect("gain"),
                pan: Pan::new(0.0).expect("pan"),
                color_index: (t_idx % 8) as u8,
                output_target: Default::default(),
                sends: BTreeMap::new(),
                record_arm: Default::default(),
                patch,
                clips,
                audio_clips,
                freeze_state: Default::default(),
                extra_fields: BTreeMap::new(),
            },
        );

        for target in [
            AutomationTarget::TrackGainDb { track_id },
            AutomationTarget::TrackPan { track_id },
            AutomationTarget::TrackNodeParam {
                track_id,
                node_id: PatchNodeId::new(next_node_id - 1),
                param_key: ParamKey::new("cutoff_hz").expect("param key"),
            },
        ] {
            let lane_id = AutomationLaneId::new(next_lane_id);
            next_lane_id += 1;
            project.automation_lanes.insert(
                lane_id,
                AutomationLane {
                    id: lane_id,
                    target,
                    enabled: true,
                    points: BTreeMap::new(),
                    extra_fields: BTreeMap::new(),
                },
            );
        }
    }

    for b_idx in 1..=6_u64 {
        let bus_id = BusId::new(b_idx);
        let bus_out_id = PatchNodeId::new(next_node_id);
        next_node_id += 1;
        let mut fx_chain = PatchGraph::new(PatchNode {
            id: bus_out_id,
            kind: NodeKindId::new("bus_glue_comp").expect("bus fx"),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        });
        for fx_kind in ["shimmer_reverb", "stereo_delay"] {
            let node_id = PatchNodeId::new(next_node_id);
            next_node_id += 1;
            fx_chain.nodes.insert(
                node_id,
                PatchNode {
                    id: node_id,
                    kind: NodeKindId::new(fx_kind).expect("bus fx"),
                    bypass: false,
                    params: BTreeMap::new(),
                    extra_fields: BTreeMap::new(),
                },
            );
        }
        let bus_name = if b_idx == 1 {
            "人声混响总线".to_string()
        } else {
            format!("编组总线 {b_idx}")
        };
        project.buses.insert(
            bus_id,
            MixerBus {
                id: bus_id,
                name: NonEmptyString::new(bus_name).expect("bus name"),
                kind: BusKind::Return,
                mute: false,
                solo: false,
                gain_db: GainDb::new(0.0).expect("gain"),
                pan: Pan::new(0.0).expect("pan"),
                output_target: Default::default(),
                fx_chain,
                extra_fields: BTreeMap::new(),
            },
        );
    }

    let master_out_id = PatchNodeId::new(next_node_id);
    next_node_id += 1;
    let mut master_fx = PatchGraph::new(PatchNode {
        id: master_out_id,
        kind: NodeKindId::new("master_eq").expect("master fx"),
        bypass: false,
        params: BTreeMap::new(),
        extra_fields: BTreeMap::new(),
    });
    let limiter_id = PatchNodeId::new(next_node_id);
    master_fx.nodes.insert(
        limiter_id,
        PatchNode {
            id: limiter_id,
            kind: NodeKindId::new("master_limiter").expect("master fx"),
            bypass: false,
            params: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        },
    );
    project.master_fx = Some(master_fx);

    let mut arranger = ArrangerTrackDocument::default();
    let section_templates = [
        ("前奏 Intro", ArrangerSectionKind::Intro),
        ("主歌 Verse A", ArrangerSectionKind::Verse),
        ("副歌 Chorus 1", ArrangerSectionKind::Chorus),
        ("桥段 Bridge", ArrangerSectionKind::Bridge),
        ("尾奏 Outro", ArrangerSectionKind::Outro),
    ];
    for s_idx in 0..120_u64 {
        let (base_name, kind) = section_templates[(s_idx as usize) % section_templates.len()];
        let name = if s_idx < 5 {
            base_name.to_string()
        } else {
            format!("{base_name} #{s_idx}")
        };
        arranger.sections.push(ArrangerSection {
            id: ArrangerSectionId::new(s_idx + 1),
            name: NonEmptyString::new(name).expect("section name"),
            kind,
            start_tick: Tick::new(s_idx * 3840),
            duration_ticks: TickDuration::new(3840).expect("section duration"),
            color_index: kind.default_color_index(),
            extra_fields: BTreeMap::new(),
        });
    }
    arranger.next_section_id = 121;
    store_arranger_track(&mut project, &arranger).expect("store arranger track");

    project
}

struct KeymapStudioIntegrationApp {
    state: KeymapStudioState,
    metrics: KeymapStudioViewportMetrics,
}

impl Application for KeymapStudioIntegrationApp {
    type State = KeymapStudioState;

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        self.state.clone()
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<KeymapStudioAction>(ctx) {
            let _ = state.apply_action(action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_keymap_studio_view(state, self.metrics, builder);
    }
}

#[test]
fn all_four_presets_have_zero_same_scope_conflicts_and_support_switch_and_reset() {
    for preset in KeymapPresetId::ALL {
        let profile = KeymapProfile::from_preset(preset);
        assert!(
            profile.validate_zero_same_scope_conflicts().is_ok(),
            "preset {preset:?} must have zero same-scope conflicts"
        );
        assert_eq!(profile.bindings.len(), BuiltinCommandId::ALL.len());
    }

    let mut profile = KeymapProfile::from_preset(KeymapPresetId::Default);
    let default_split = profile
        .builtin_binding(BuiltinCommandId::SplitAtPlayhead)
        .and_then(|b| b.chord);
    profile.switch_preset(KeymapPresetId::ElectronicLive);
    let live_split = profile
        .builtin_binding(BuiltinCommandId::SplitAtPlayhead)
        .and_then(|b| b.chord);
    assert_ne!(default_split, live_split);

    let custom_chord = KeyChord::new(KeyCode::KeyB, KeyModifiers::PRIMARY_ALT);
    profile
        .bind_chord(
            BindingTarget::Builtin(BuiltinCommandId::SplitAtPlayhead),
            KeyScope::Timeline,
            custom_chord,
            None,
        )
        .expect("custom bind");
    assert_eq!(
        profile
            .builtin_binding(BuiltinCommandId::SplitAtPlayhead)
            .and_then(|b| b.chord),
        Some(custom_chord)
    );

    assert!(
        profile.reset_single_binding(&BindingTarget::Builtin(BuiltinCommandId::SplitAtPlayhead))
    );
    assert_eq!(
        profile
            .builtin_binding(BuiltinCommandId::SplitAtPlayhead)
            .and_then(|b| b.chord),
        live_split
    );
}

#[test]
fn interactive_key_capture_supports_esc_cancel_backspace_clear_conflict_swap_and_coexist() {
    let mut state = KeymapStudioState::default();
    let split_target = BindingTarget::Builtin(BuiltinCommandId::SplitAtPlayhead);
    let snap_target = BindingTarget::Builtin(BuiltinCommandId::ToggleSnapToGrid);

    let initial_split = state
        .profile
        .binding_for(&split_target)
        .and_then(|b| b.chord)
        .expect("split chord");
    let initial_snap = state
        .profile
        .binding_for(&snap_target)
        .and_then(|b| b.chord)
        .expect("snap chord");

    assert_eq!(
        state.begin_capture(split_target.clone(), KeyScope::Timeline),
        KeyCaptureOutcome::Started
    );
    assert_eq!(
        state.handle_capture_key(KeyChord::bare(KeyCode::Escape)),
        KeyCaptureOutcome::Cancelled
    );
    assert_eq!(state.capture, KeyCaptureState::Idle);
    assert_eq!(
        state
            .profile
            .binding_for(&split_target)
            .and_then(|b| b.chord),
        Some(initial_split)
    );

    state.begin_capture(split_target.clone(), KeyScope::Timeline);
    let conflict_outcome = state.handle_capture_key(initial_snap);
    assert!(matches!(
        conflict_outcome,
        KeyCaptureOutcome::NeedsConflictResolution(ref list) if list.iter().any(|c| c.same_scope)
    ));
    assert!(matches!(
        state.resolve_capture_conflict(ConflictResolution::CoexistDifferentScope),
        KeyCaptureOutcome::Error(_)
    ));
    assert_eq!(
        state.resolve_capture_conflict(ConflictResolution::SwapBindings),
        KeyCaptureOutcome::Swapped
    );
    assert_eq!(
        state
            .profile
            .binding_for(&split_target)
            .and_then(|b| b.chord),
        Some(initial_snap)
    );
    assert_eq!(
        state
            .profile
            .binding_for(&snap_target)
            .and_then(|b| b.chord),
        Some(initial_split)
    );

    state.begin_capture(split_target.clone(), KeyScope::Timeline);
    assert_eq!(
        state.handle_capture_key(KeyChord::bare(KeyCode::Backspace)),
        KeyCaptureOutcome::Cleared
    );
    assert_eq!(
        state
            .profile
            .binding_for(&split_target)
            .and_then(|b| b.chord),
        None
    );

    let global_loop_chord = state
        .profile
        .builtin_binding(BuiltinCommandId::ToggleLoop)
        .and_then(|b| b.chord)
        .expect("global loop chord");
    state.begin_capture(split_target.clone(), KeyScope::Timeline);
    let cross_scope = state.handle_capture_key(global_loop_chord);
    assert!(matches!(
        cross_scope,
        KeyCaptureOutcome::NeedsConflictResolution(ref list) if list.iter().all(|c| !c.same_scope)
    ));
    assert_eq!(
        state.resolve_capture_conflict(ConflictResolution::CoexistDifferentScope),
        KeyCaptureOutcome::Coexisted
    );
    assert_eq!(
        state
            .profile
            .resolve_chord(KeyScope::Timeline, global_loop_chord),
        Some(&split_target)
    );
    assert_eq!(
        state
            .profile
            .resolve_chord(KeyScope::Mixer, global_loop_chord),
        Some(&BindingTarget::Builtin(BuiltinCommandId::ToggleLoop))
    );
}

#[test]
fn keymap_profile_atomic_json_persistence_and_import_export_roundtrip() {
    let mut profile = KeymapProfile::from_preset(KeymapPresetId::ArrangementRecording);
    let macro_id = MacroId::new("split_fade_rename").expect("macro id");
    let chord = KeyChord::new(KeyCode::F7, KeyModifiers::PRIMARY_SHIFT);
    profile
        .bind_chord(
            BindingTarget::Macro(macro_id.clone()),
            KeyScope::Timeline,
            chord,
            None,
        )
        .expect("bind macro");

    let path = unique_keymap_path("roundtrip");
    profile.save_atomic(&path).expect("atomic save");
    let reloaded = KeymapProfile::load_file(&path).expect("reload file");
    assert_eq!(reloaded, profile);

    let exported = profile.export_json().expect("export json");
    let imported = KeymapProfile::import_json(&exported).expect("import json");
    assert_eq!(imported, profile);

    if let Some(parent) = path.parent() {
        let _ = fs::remove_dir_all(parent);
    }
}

#[test]
fn action_macro_executor_enforces_step_bounds_cycle_interception_and_max_steps() {
    let bad_short = ActionMacro::new(
        MacroId::new("too_short").expect("id"),
        "仅一步宏",
        vec![MacroStep::Builtin(BuiltinCommandId::SplitAtPlayhead)],
    );
    assert!(matches!(
        bad_short,
        Err(KeymapError::MacroStepCountOutOfRange { .. })
    ));

    let bad_long = ActionMacro::new(
        MacroId::new("too_long").expect("id"),
        "超过五步宏",
        vec![
            MacroStep::Builtin(BuiltinCommandId::SplitAtPlayhead),
            MacroStep::Builtin(BuiltinCommandId::AddMicroFade),
            MacroStep::Builtin(BuiltinCommandId::NormalizeClipName),
            MacroStep::Builtin(BuiltinCommandId::DuplicateClip),
            MacroStep::Builtin(BuiltinCommandId::ToggleSnapToGrid),
            MacroStep::Builtin(BuiltinCommandId::SaveProject),
        ],
    );
    assert!(matches!(
        bad_long,
        Err(KeymapError::MacroStepCountOutOfRange { .. })
    ));

    let id_a = MacroId::new("macro_a").expect("id a");
    let id_b = MacroId::new("macro_b").expect("id b");
    let id_c = MacroId::new("macro_c").expect("id c");

    let cycle_catalog = vec![
        ActionMacro::new(
            id_a.clone(),
            "循环宏甲",
            vec![
                MacroStep::Builtin(BuiltinCommandId::SplitAtPlayhead),
                MacroStep::InvokeMacro(id_b.clone()),
            ],
        )
        .expect("macro a"),
        ActionMacro::new(
            id_b.clone(),
            "循环宏乙",
            vec![
                MacroStep::Builtin(BuiltinCommandId::AddMicroFade),
                MacroStep::InvokeMacro(id_c.clone()),
            ],
        )
        .expect("macro b"),
        ActionMacro::new(
            id_c,
            "循环宏丙",
            vec![
                MacroStep::Builtin(BuiltinCommandId::NormalizeClipName),
                MacroStep::InvokeMacro(id_a.clone()),
            ],
        )
        .expect("macro c"),
    ];
    let cycle_err = expand_macro(&id_a, &cycle_catalog, 32).expect_err("must detect cycle");
    assert!(matches!(cycle_err, KeymapError::MacroCycleDetected { .. }));

    let leaf_id = MacroId::new("leaf").expect("leaf");
    let mid_id = MacroId::new("mid").expect("mid");
    let top_id = MacroId::new("top").expect("top");
    let deep_catalog = vec![
        ActionMacro::new(
            leaf_id.clone(),
            "底层宏",
            vec![
                MacroStep::Builtin(BuiltinCommandId::SplitAtPlayhead),
                MacroStep::Builtin(BuiltinCommandId::AddMicroFade),
                MacroStep::Builtin(BuiltinCommandId::NormalizeClipName),
                MacroStep::Builtin(BuiltinCommandId::DuplicateClip),
                MacroStep::Builtin(BuiltinCommandId::SaveProject),
            ],
        )
        .expect("leaf"),
        ActionMacro::new(
            mid_id.clone(),
            "中层宏",
            vec![
                MacroStep::InvokeMacro(leaf_id.clone()),
                MacroStep::InvokeMacro(leaf_id.clone()),
                MacroStep::InvokeMacro(leaf_id),
            ],
        )
        .expect("mid"),
        ActionMacro::new(
            top_id.clone(),
            "顶层宏",
            vec![
                MacroStep::InvokeMacro(mid_id.clone()),
                MacroStep::InvokeMacro(mid_id.clone()),
                MacroStep::InvokeMacro(mid_id),
            ],
        )
        .expect("top"),
    ];
    let limit_err = expand_macro(&top_id, &deep_catalog, 32).expect_err("must hit step limit");
    assert!(matches!(
        limit_err,
        KeymapError::MacroMaxStepsExceeded { .. }
    ));

    let profile = KeymapProfile::default();
    let sample_id = MacroId::new("split_fade_rename").expect("sample");
    let plan = profile.execute_macro(&sample_id).expect("expand sample");
    assert_eq!(
        plan.steps,
        vec![
            BuiltinCommandId::SplitAtPlayhead,
            BuiltinCommandId::AddMicroFade,
            BuiltinCommandId::NormalizeClipName,
        ]
    );
}

#[test]
fn global_entity_index_500_entities_under_5ms_and_bilingual_abbreviation_hits() {
    let project = build_large_test_project();
    let index = GlobalEntityIndex::from_project(&project);
    assert!(
        index.len() >= 500,
        "expected >= 500 indexed entities, got {}",
        index.len()
    );

    let queries = [
        ("副歌", Some(EntityKind::ArrangerSection)),
        ("fg", Some(EntityKind::ArrangerSection)),
        ("chorus", Some(EntityKind::ArrangerSection)),
        ("reverb", Some(EntityKind::FxSlot)),
        ("hx", Some(EntityKind::FxSlot)),
        ("音量", Some(EntityKind::AutomationLane)),
        ("zdh", Some(EntityKind::AutomationLane)),
        ("人声", Some(EntityKind::Clip)),
    ];

    for (query, expected_kind) in queries {
        let start = Instant::now();
        let hits = index.search(query, expected_kind, 20);
        let elapsed = start.elapsed();
        assert!(
            !hits.is_empty(),
            "query `{query}` with filter {expected_kind:?} must hit at least one entity"
        );
        assert!(
            elapsed.as_secs_f64() * 1000.0 < 5.0,
            "query `{query}` took {:?}, exceeding 5ms budget",
            elapsed
        );
    }
}

#[test]
fn keymap_studio_offscreen_render_dual_theme_standard_and_narrow() {
    assert!(!UI_COPY_CATALOG.is_empty());
    let project = build_large_test_project();
    let capture_dir = std::env::var_os("KEYMAP_STUDIO_CAPTURE_DIR").map(PathBuf::from);
    if let Some(dir) = &capture_dir {
        fs::create_dir_all(dir).expect("create capture dir");
    }

    let cases = [
        (
            "standard_1280x800_dark",
            1280u32,
            800u32,
            ThemeKind::Dark,
            KeymapStudioTab::Bindings,
        ),
        (
            "standard_1280x800_light",
            1280u32,
            800u32,
            ThemeKind::Light,
            KeymapStudioTab::Bindings,
        ),
        (
            "narrow_1024x720_dark",
            1024u32,
            720u32,
            ThemeKind::Dark,
            KeymapStudioTab::EntitySearch,
        ),
        (
            "narrow_1024x720_light",
            1024u32,
            720u32,
            ThemeKind::Light,
            KeymapStudioTab::Macros,
        ),
    ];

    let mut standard_dark_img = None;
    for (name, w, h, theme, tab) in cases {
        let mut state = KeymapStudioState::from_project(theme, &project);
        state.active_tab = tab;
        if tab == KeymapStudioTab::Bindings {
            state.begin_capture(
                BindingTarget::Builtin(BuiltinCommandId::SplitAtPlayhead),
                KeyScope::Timeline,
            );
            let _ = state.handle_capture_key(KeyChord::bare(KeyCode::KeyG));
        } else if tab == KeymapStudioTab::EntitySearch {
            let _ = state.apply_action(KeymapStudioAction::SetEntityQuery("副歌".to_string()));
        }

        let app = KeymapStudioIntegrationApp {
            state,
            metrics: KeymapStudioViewportMetrics::from_viewport(w as f32, h as f32, 1.5),
        };
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, w, h) else {
            return;
        };
        harness.runtime_mut().set_theme(theme);
        let img = harness.render_frame(0.0).expect("render offscreen frame");

        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_KEYMAP_STUDIO_ROOT)
                .is_some()
        );
        assert!(
            harness
                .runtime_mut()
                .widget_rect(KEY_KEYMAP_PRESET_ROW)
                .is_some()
        );
        if tab == KeymapStudioTab::Bindings {
            assert!(
                harness
                    .runtime_mut()
                    .widget_rect(KEY_KEYMAP_BINDING_LIST)
                    .is_some()
            );
        }

        let full_rect = Rect::new(0.0, 0.0, w as f32, h as f32);
        assert!(!img.region_is_uniform(full_rect));

        if let Some(dir) = &capture_dir {
            let png_path = dir.join(format!("{name}.png"));
            img.save_png(&png_path).expect("save screenshot png");
        }

        if name == "standard_1280x800_dark" {
            standard_dark_img = Some(img);
        } else if name == "standard_1280x800_light"
            && let Some(dark_img) = &standard_dark_img
        {
            assert!(img.diff_region_ratio(dark_img, full_rect, 4) > 0.01);
        }
    }
}
