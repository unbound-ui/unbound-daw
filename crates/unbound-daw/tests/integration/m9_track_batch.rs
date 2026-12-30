use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};

use unbound_app::prelude::{
    AppContext, AppEvent, Application, DirtyFlags, EventOutcome, ViewBuilder,
};
use unbound_app::testing::OffscreenTestHarness;
use unbound_daw::views::track_batch::{
    KEY_TRACK_BATCH_BODY, KEY_TRACK_BATCH_HEADER, KEY_TRACK_BATCH_ROOT, TrackBatchAction,
    TrackBatchPanelState, TrackBatchTab, TrackBatchViewportMetrics, build_track_batch_panel,
};
use unbound_daw_core::folder_vca::{
    FolderMember, FolderVcaCommand, apply_folder_vca_command, load_project_folder_vca,
};
use unbound_daw_core::freeze::{FreezeAssetMeta, TrackFreezeState};
use unbound_daw_core::id::{BusId, SendId, TrackId};
use unbound_daw_core::model::{BusSend, BusTarget, GainDb, MidiClip, Pan, Project, SendTap, Track};
use unbound_daw_core::patch::{
    FiniteF64, NodeKindId, NonEmptyString, ParamKey, ParamValue, PatchGraph, PatchNode,
};
use unbound_daw_core::timebase::{BeatUnit, BpmMilli, Tick, TickDuration, TimeSignature, Timebase};
use unbound_daw_core::track_batch::{
    BatchColorMode, BatchGainAdjust, BatchRenameRule, DARK_THEME_SURFACE_RGBA,
    LIGHT_THEME_SURFACE_RGBA, MIN_THEME_CONTRAST_RATIO, PanSpreadSpec, RenameValidationIssue,
    SequenceRule, SequenceStyle, TRACK_BATCH_PALETTE, TrackBatchError, TrackBatchHistory,
    TrackInstrumentCategory, TrackPresetLibrary, TrackVisibilityFilter, WildcardSimplifyRule,
    apply_batch_color, apply_batch_gain, apply_batch_rename, apply_pan_spread, apply_track_preset,
    apply_track_visibility_flags, capture_track_preset, compute_symmetric_pan_spread,
    contrast_ratio, effective_track_color_index, effective_track_icon_key,
    evaluate_track_visibility, is_track_hidden, load_track_preset, preview_batch_rename,
    save_track_preset_atomic, write_track_category, write_track_color_index, write_track_icon_key,
};
use unbound_ui::math::Rect;
use unbound_ui::theme::ThemeKind;

static TEMP_DIR_SEQ: AtomicU64 = AtomicU64::new(1);

fn make_temp_dir(tag: &str) -> PathBuf {
    let seq = TEMP_DIR_SEQ.fetch_add(1, Ordering::Relaxed);
    let dir = std::env::temp_dir().join(format!(
        "unbound_daw_m9_track_batch_{tag}_{}_{seq}",
        std::process::id()
    ));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).expect("create temp dir");
    dir
}

fn default_timebase() -> Timebase {
    Timebase::new(
        BpmMilli::new(120_000).expect("bpm"),
        TimeSignature::new(4, BeatUnit::Quarter).expect("ts"),
    )
}

fn add_track(project: &mut Project, name: &str) -> TrackId {
    let id = project.id_allocator.allocate_track().expect("track id");
    let node_id = project.id_allocator.allocate_patch_node().expect("node id");
    project.tracks.insert(
        id,
        Track {
            id,
            name: NonEmptyString::new(name).expect("valid track name"),
            mute: false,
            solo: false,
            gain_db: GainDb::new(0.0).expect("gain 0"),
            pan: Pan::new(0.0).expect("pan 0"),
            color_index: 0,
            output_target: BusTarget::Master,
            sends: BTreeMap::new(),
            record_arm: Default::default(),
            patch: PatchGraph::new(PatchNode {
                id: node_id,
                kind: NodeKindId::new("audio.pass").expect("kind"),
                bypass: false,
                params: BTreeMap::new(),
                extra_fields: BTreeMap::new(),
            }),
            clips: BTreeMap::new(),
            audio_clips: BTreeMap::new(),
            freeze_state: TrackFreezeState::Unfrozen,
            extra_fields: BTreeMap::new(),
        },
    );
    id
}

fn add_dummy_clip(project: &mut Project, track_id: TrackId, clip_name: &str) {
    let clip_id = project.id_allocator.allocate_clip().expect("clip id");
    let track = project.tracks.get_mut(&track_id).expect("track exists");
    track.clips.insert(
        clip_id,
        MidiClip {
            id: clip_id,
            name: NonEmptyString::new(clip_name).expect("clip name"),
            start: Tick::new(0),
            duration: TickDuration::new(960).expect("duration"),
            notes: BTreeMap::new(),
            extra_fields: BTreeMap::new(),
        },
    );
}

#[test]
fn batch_rename_rules_dry_run_parity_validation_and_undo() {
    let mut project = Project::new(
        NonEmptyString::new("多轨编排测试工程").expect("project name"),
        default_timebase(),
    );
    let t1 = add_track(&mut project, "RAW_Kick_take1");
    let t2 = add_track(&mut project, "RAW_Bass_take2");
    let t3 = add_track(&mut project, "RAW_Piano_take3");
    let t4 = add_track(&mut project, "RAW_Vocal_take4");
    let ids = vec![t1, t2, t3, t4];

    let rule = BatchRenameRule {
        prefix: "主干_".to_string(),
        suffix: "_混音".to_string(),
        find: "RAW_".to_string(),
        replace: String::new(),
        wildcard_simplify: Some(WildcardSimplifyRule {
            pattern: "_take?".to_string(),
            replacement: String::new(),
        }),
        sequence: Some(SequenceRule {
            style: SequenceStyle::ZeroPaddedTwoDigits,
            start: 1,
            step: 2,
            separator: "-".to_string(),
        }),
        by_instrument_category: false,
        max_name_chars: 64,
        allow_duplicate_names: false,
    };

    let preview = preview_batch_rename(&project, &ids, &rule).expect("preview rename");
    assert!(preview.is_valid());
    let expected: Vec<String> = preview
        .entries
        .iter()
        .map(|entry| entry.candidate_name.clone())
        .collect();
    assert_eq!(
        expected,
        vec![
            "主干_Kick_混音-01",
            "主干_Bass_混音-03",
            "主干_Piano_混音-05",
            "主干_Vocal_混音-07",
        ]
    );

    let mut history = TrackBatchHistory::default();
    let rec = apply_batch_rename(&mut project, &ids, &rule).expect("apply rename");
    history.push(rec);

    let actual: Vec<String> = ids
        .iter()
        .map(|id| project.tracks[id].name.as_str().to_string())
        .collect();
    assert_eq!(actual, expected);

    history.undo(&mut project).expect("undo rename");
    assert_eq!(project.tracks[&t1].name.as_str(), "RAW_Kick_take1");
    assert_eq!(project.tracks[&t4].name.as_str(), "RAW_Vocal_take4");

    let by_cat_rule = BatchRenameRule {
        by_instrument_category: true,
        sequence: Some(SequenceRule {
            style: SequenceStyle::UpperAlpha,
            start: 1,
            step: 1,
            separator: " ".to_string(),
        }),
        ..BatchRenameRule::default()
    };
    let cat_rec = apply_batch_rename(&mut project, &ids, &by_cat_rule).expect("category rename");
    assert_eq!(project.tracks[&t1].name.as_str(), "鼓组 A");
    assert_eq!(project.tracks[&t2].name.as_str(), "贝斯 B");
    assert_eq!(project.tracks[&t3].name.as_str(), "钢琴 C");
    assert_eq!(project.tracks[&t4].name.as_str(), "人声采样 D");
    cat_rec.apply_undo(&mut project).expect("undo cat rename");

    let empty_rule = BatchRenameRule {
        wildcard_simplify: Some(WildcardSimplifyRule {
            pattern: "*".to_string(),
            replacement: String::new(),
        }),
        ..BatchRenameRule::default()
    };
    let empty_preview = preview_batch_rename(&project, &[t1], &empty_rule).expect("empty preview");
    assert!(!empty_preview.is_valid());
    assert!(matches!(
        empty_preview.entries[0].issue,
        Some(RenameValidationIssue::EmptyResult)
    ));
    assert!(matches!(
        apply_batch_rename(&mut project, &[t1], &empty_rule),
        Err(TrackBatchError::RenameValidationFailed(_))
    ));

    let dup_rule = BatchRenameRule {
        wildcard_simplify: Some(WildcardSimplifyRule {
            pattern: "*".to_string(),
            replacement: "相同轨名".to_string(),
        }),
        ..BatchRenameRule::default()
    };
    let dup_preview = preview_batch_rename(&project, &[t1, t2], &dup_rule).expect("dup preview");
    assert!(!dup_preview.is_valid());
    assert!(matches!(
        dup_preview.entries[0].issue,
        Some(RenameValidationIssue::DuplicateName { .. })
    ));

    let long_rule = BatchRenameRule {
        prefix: "超长前缀".repeat(20),
        max_name_chars: 24,
        ..BatchRenameRule::default()
    };
    let long_preview = preview_batch_rename(&project, &[t1], &long_rule).expect("long preview");
    assert!(!long_preview.is_valid());
    assert!(matches!(
        long_preview.entries[0].issue,
        Some(RenameValidationIssue::ExceedsMaxLength { .. })
    ));
}

#[test]
fn batch_color_covers_all_16_palette_indices_contrast_and_folder_inheritance() {
    let mut project = Project::new(
        NonEmptyString::new("配色工程").expect("project name"),
        default_timebase(),
    );
    let mut ids = Vec::new();
    for idx in 0..16 {
        ids.push(add_track(&mut project, &format!("轨 {:02}", idx + 1)));
    }

    assert_eq!(TRACK_BATCH_PALETTE.len(), 16);
    for swatch in TRACK_BATCH_PALETTE {
        assert!(
            contrast_ratio(swatch.dark_rgba, DARK_THEME_SURFACE_RGBA) >= MIN_THEME_CONTRAST_RATIO
        );
        assert!(
            contrast_ratio(swatch.light_rgba, LIGHT_THEME_SURFACE_RGBA) >= MIN_THEME_CONTRAST_RATIO
        );
    }

    apply_batch_color(
        &mut project,
        &ids,
        BatchColorMode::Gradient {
            start_color_index: 0,
            end_color_index: 15,
        },
    )
    .expect("apply full 16-color gradient");

    let observed: BTreeSet<u8> = ids
        .iter()
        .map(|id| effective_track_color_index(&project.tracks[id]))
        .collect();
    assert_eq!(observed.len(), 16);
    for idx in 0u8..16 {
        assert!(observed.contains(&idx));
    }

    let folder_cmd = FolderVcaCommand::CreateFolder {
        name: NonEmptyString::new("弦乐编组").expect("folder name"),
        color_index: 6,
        parent_folder_id: None,
        members: vec![
            FolderMember::Track(ids[0]),
            FolderMember::Track(ids[1]),
            FolderMember::Track(ids[2]),
        ],
    };
    apply_folder_vca_command(&mut project, &folder_cmd).expect("create folder");
    let folder_state = load_project_folder_vca(&project).expect("load folder state");
    let folder_id = *folder_state.folders.keys().next().expect("folder id");

    apply_batch_color(
        &mut project,
        &[],
        BatchColorMode::FolderInherit {
            folder_id,
            step_stride: 1,
        },
    )
    .expect("folder inherit color");
    assert_eq!(effective_track_color_index(&project.tracks[&ids[0]]), 6);
    assert_eq!(effective_track_color_index(&project.tracks[&ids[1]]), 7);
    assert_eq!(effective_track_color_index(&project.tracks[&ids[2]]), 8);
}

#[test]
fn pan_spread_symmetry_for_odd_and_even_counts_and_relative_gain() {
    for count in [1usize, 2, 3, 4, 5, 6, 7, 8, 15, 16] {
        for alternate in [false, true] {
            let pans = compute_symmetric_pan_spread(
                count,
                PanSpreadSpec {
                    width: 0.9,
                    center_pan: 0.0,
                    alternate_sides: alternate,
                },
            )
            .expect("compute pan spread");
            assert_eq!(pans.len(), count);
            let mean: f64 = pans.iter().sum::<f64>() / (count as f64);
            assert!(
                mean.abs() < 1e-6,
                "pan mean must be symmetric for count={count}, alternate={alternate}, mean={mean}"
            );
            let left_energy: f64 = pans.iter().filter(|&&p| p < 0.0).map(|&p| -p).sum();
            let right_energy: f64 = pans.iter().filter(|&&p| p > 0.0).sum();
            assert!((left_energy - right_energy).abs() < 1e-6);
        }
    }

    let mut project = Project::new(
        NonEmptyString::new("混音批量测试").expect("project name"),
        default_timebase(),
    );
    let t1 = add_track(&mut project, "弦乐 1");
    let t2 = add_track(&mut project, "弦乐 2");
    let t3 = add_track(&mut project, "弦乐 3");
    project.tracks.get_mut(&t1).expect("t1").gain_db = GainDb::new(-6.0).expect("db");
    project.tracks.get_mut(&t2).expect("t2").gain_db = GainDb::new(-3.0).expect("db");
    project.tracks.get_mut(&t3).expect("t3").gain_db = GainDb::new(0.0).expect("db");

    apply_batch_gain(
        &mut project,
        &[t1, t2, t3],
        BatchGainAdjust {
            delta_db: -2.5,
            clamp_to_bounds: true,
        },
    )
    .expect("apply relative gain");
    assert!((project.tracks[&t1].gain_db.get() - (-8.5)).abs() < 1e-6);
    assert!((project.tracks[&t2].gain_db.get() - (-5.5)).abs() < 1e-6);
    assert!((project.tracks[&t3].gain_db.get() - (-2.5)).abs() < 1e-6);

    apply_pan_spread(
        &mut project,
        &[t1, t2, t3],
        PanSpreadSpec {
            width: 0.8,
            center_pan: 0.0,
            alternate_sides: false,
        },
    )
    .expect("apply pan spread");
    assert!((project.tracks[&t1].pan.get() - (-0.8)).abs() < 1e-6);
    assert!(project.tracks[&t2].pan.get().abs() < 1e-6);
    assert!((project.tracks[&t3].pan.get() - 0.8).abs() < 1e-6);
}

#[test]
fn visibility_filter_handles_empty_muted_frozen_and_category_predicates() {
    let mut project = Project::new(
        NonEmptyString::new("筛选工程").expect("project name"),
        default_timebase(),
    );
    let t_active_drum = add_track(&mut project, "主鼓组");
    let t_empty_bass = add_track(&mut project, "空贝斯");
    let t_muted_piano = add_track(&mut project, "静音钢琴");
    let t_frozen_vocal = add_track(&mut project, "冻结人声");

    add_dummy_clip(&mut project, t_active_drum, "鼓点片段");
    add_dummy_clip(&mut project, t_muted_piano, "和弦片段");
    add_dummy_clip(&mut project, t_frozen_vocal, "人声片段");

    project.tracks.get_mut(&t_muted_piano).expect("piano").mute = true;
    let frozen_asset = project
        .id_allocator
        .allocate_audio_asset()
        .expect("asset id");
    project
        .tracks
        .get_mut(&t_frozen_vocal)
        .expect("vocal")
        .freeze_state = TrackFreezeState::Frozen(FreezeAssetMeta {
        asset_id: frozen_asset,
        sha256_hex: "0".repeat(64),
        sample_rate: 48_000,
        channels: 2,
        frame_count: 48_000,
        tail_frames: 0,
        source_revision: 1,
    });

    let filter = TrackVisibilityFilter {
        hide_empty: true,
        hide_muted: true,
        hide_frozen: true,
        categories: BTreeSet::new(),
        search_query: String::new(),
    };
    let summary = evaluate_track_visibility(&project, &filter);
    assert_eq!(summary.visible_track_ids, vec![t_active_drum]);
    assert_eq!(summary.hidden_track_ids.len(), 3);

    apply_track_visibility_flags(&mut project, &filter);
    assert!(!is_track_hidden(&project.tracks[&t_active_drum]));
    assert!(is_track_hidden(&project.tracks[&t_empty_bass]));
    assert!(is_track_hidden(&project.tracks[&t_muted_piano]));
    assert!(is_track_hidden(&project.tracks[&t_frozen_vocal]));

    let mut cat_filter = TrackVisibilityFilter::default();
    cat_filter.categories.insert(TrackInstrumentCategory::Bass);
    let cat_summary = evaluate_track_visibility(&project, &cat_filter);
    assert_eq!(cat_summary.visible_track_ids, vec![t_empty_bass]);
}

#[test]
fn track_channel_preset_atomic_roundtrip_is_lossless() {
    let mut project = Project::new(
        NonEmptyString::new("模板工程").expect("project name"),
        default_timebase(),
    );
    let src_id = add_track(&mut project, "源合成器轨");
    let dst_id = add_track(&mut project, "目标空白轨");

    let node_id = project.id_allocator.allocate_patch_node().expect("node id");
    let fx_node_id = project
        .id_allocator
        .allocate_patch_node()
        .expect("fx node id");
    let send_id = SendId::new(1);
    let bus_id = BusId::new(1);

    {
        let src = project.tracks.get_mut(&src_id).expect("src");
        src.gain_db = GainDb::new(-4.5).expect("gain");
        src.pan = Pan::new(-0.35).expect("pan");
        write_track_color_index(src, 14).expect("color 14");
        write_track_icon_key(src, "synth");
        write_track_category(src, TrackInstrumentCategory::Synth);

        let mut synth_params = BTreeMap::new();
        synth_params.insert(
            ParamKey::new("cutoff_hz").expect("param key"),
            ParamValue::Float(FiniteF64::new(1420.5).expect("finite")),
        );
        src.patch.nodes.insert(
            node_id,
            PatchNode {
                id: node_id,
                kind: NodeKindId::new("synth.subtractive").expect("kind"),
                bypass: false,
                params: synth_params,
                extra_fields: BTreeMap::new(),
            },
        );
        let mut eq_params = BTreeMap::new();
        eq_params.insert(
            ParamKey::new("low_cut_hz").expect("param key"),
            ParamValue::Float(FiniteF64::new(80.0).expect("finite")),
        );
        src.patch.nodes.insert(
            fx_node_id,
            PatchNode {
                id: fx_node_id,
                kind: NodeKindId::new("fx.eq_parametric").expect("kind"),
                bypass: false,
                params: eq_params,
                extra_fields: BTreeMap::new(),
            },
        );
        src.sends.insert(
            send_id,
            BusSend {
                id: send_id,
                target_bus: bus_id,
                gain_db: GainDb::new(-9.0).expect("send gain"),
                tap: SendTap::PreFader,
                enabled: true,
                extra_fields: BTreeMap::new(),
            },
        );
    }

    let preset = capture_track_preset(
        &project.tracks[&src_id],
        "lead_synth_channel",
        NonEmptyString::new("主力合成器通道条").expect("preset name"),
        TrackInstrumentCategory::Synth,
        vec!["电子".to_string(), "主音".to_string()],
    )
    .expect("capture preset");

    let dir = make_temp_dir("preset_roundtrip");
    let file_path = dir.join("lead_synth_channel.trackpreset.json");
    save_track_preset_atomic(&file_path, &preset).expect("save preset atomically");
    let loaded = load_track_preset(&file_path).expect("load preset");
    assert_eq!(loaded, preset);

    fs::write(dir.join("broken.json"), "{ invalid json").expect("write broken json");
    let lib = TrackPresetLibrary::load_from_dir(&dir).expect("load library");
    assert_eq!(lib.len(), 1);
    assert_eq!(lib.skipped_corrupt_files(), 1);
    assert_eq!(
        lib.search("电子", Some(TrackInstrumentCategory::Synth))
            .len(),
        1
    );

    apply_track_preset(&mut project, dst_id, &loaded).expect("apply preset to dst");
    let src = &project.tracks[&src_id];
    let dst = &project.tracks[&dst_id];
    assert_eq!(dst.patch, src.patch);
    assert_eq!(dst.sends, src.sends);
    assert_eq!(dst.gain_db, src.gain_db);
    assert_eq!(dst.pan, src.pan);
    assert_eq!(
        effective_track_color_index(dst),
        effective_track_color_index(src)
    );
    assert_eq!(effective_track_icon_key(dst), effective_track_icon_key(src));

    let _ = fs::remove_dir_all(&dir);
}

struct TrackBatchOffscreenApp {
    project: Project,
    state: TrackBatchPanelState,
    metrics: TrackBatchViewportMetrics,
}

impl Application for TrackBatchOffscreenApp {
    type State = (Project, TrackBatchPanelState);

    fn init(&mut self, _ctx: &mut AppContext) -> Self::State {
        (self.project.clone(), self.state.clone())
    }

    fn reduce(
        &mut self,
        state: &mut Self::State,
        event: AppEvent,
        ctx: &mut AppContext,
    ) -> EventOutcome {
        if let Some(action) = event.action::<TrackBatchAction>(ctx) {
            let _ = state.1.apply_action(&mut state.0, action);
            return EventOutcome::new(DirtyFlags::ALL);
        }
        EventOutcome::new(DirtyFlags::NONE)
    }

    fn view(&mut self, state: &Self::State, builder: &mut ViewBuilder<'_>) {
        build_track_batch_panel(&state.1, &state.0, self.metrics, builder);
    }
}

#[test]
fn track_batch_offscreen_dark_and_light_snapshots() {
    let mut project = Project::new(
        NonEmptyString::new("商业编曲工程").expect("project name"),
        default_timebase(),
    );
    let t1 = add_track(&mut project, "RAW_Kick_01");
    let t2 = add_track(&mut project, "RAW_Bass_02");
    let t3 = add_track(&mut project, "RAW_Piano_03");
    let t4 = add_track(&mut project, "RAW_Strings_04");
    let t5 = add_track(&mut project, "RAW_Vocal_05");
    add_dummy_clip(&mut project, t1, "主鼓律动");
    add_dummy_clip(&mut project, t2, "贝斯律动");
    add_dummy_clip(&mut project, t3, "钢琴和弦");
    add_dummy_clip(&mut project, t4, "弦乐铺底");
    add_dummy_clip(&mut project, t5, "主唱旋律");

    let out_dir = std::env::var("M9_TRACK_BATCH_SNAPSHOT_DIR")
        .ok()
        .map(PathBuf::from);
    if let Some(dir) = &out_dir {
        fs::create_dir_all(dir).expect("create snapshot dir");
    }

    for (theme, tag, tab) in [
        (
            ThemeKind::Dark,
            "dark_color_mix",
            TrackBatchTab::ColorAndMix,
        ),
        (ThemeKind::Light, "light_rename", TrackBatchTab::BatchRename),
    ] {
        let mut state = TrackBatchPanelState::new(theme);
        state.sync_from_project(&project);
        state.active_tab = tab;
        state.rename_rule.prefix = "正式_".to_string();
        state.rename_rule.find = "RAW_".to_string();
        state.rename_rule.sequence = Some(SequenceRule::default());
        state.refresh_derived(&project);

        let app = TrackBatchOffscreenApp {
            project: project.clone(),
            state,
            metrics: TrackBatchViewportMetrics::from_viewport(1160.0, 680.0, 1.0),
        };
        let Ok(mut harness) = OffscreenTestHarness::try_new(app, 1160, 680) else {
            return;
        };
        harness.runtime_mut().set_theme(theme);
        let img = harness.render_frame(0.0).expect("render frame");
        assert!(!img.region_is_uniform(Rect::new(0.0, 0.0, 1160.0, 680.0)));

        let root_rect = harness
            .runtime_mut()
            .widget_rect(KEY_TRACK_BATCH_ROOT)
            .expect("root rect");
        let header_rect = harness
            .runtime_mut()
            .widget_rect(KEY_TRACK_BATCH_HEADER)
            .expect("header rect");
        let body_rect = harness
            .runtime_mut()
            .widget_rect(KEY_TRACK_BATCH_BODY)
            .expect("body rect");
        assert!(root_rect.size.x >= 900.0 && root_rect.size.y >= 500.0);
        assert!(header_rect.size.y > 20.0 && body_rect.size.y > 120.0);

        if let Some(dir) = &out_dir {
            img.save_png(dir.join(format!("m9_track_batch_{tag}.png")))
                .expect("save snapshot png");
        }
    }
}
