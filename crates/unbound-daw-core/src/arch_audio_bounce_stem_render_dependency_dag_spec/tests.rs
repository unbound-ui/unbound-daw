use super::{
    CollisionStrategy, NormalizationMode, OutputBitDepth, RenderConfig, RenderRange, StemNodeKind,
    StemRenderDagError, StemRenderNode, TailPolicy, build_stem_render_plan,
    compute_minimal_render_closure,
};
use std::collections::{BTreeMap, BTreeSet};

fn make_node(
    id: &str,
    display_name: &str,
    kind: StemNodeKind,
    deps: &[&str],
    tail_ms: u64,
    selected: bool,
    group_name: &str,
    track_index: u32,
) -> StemRenderNode {
    StemRenderNode {
        id: id.to_string(),
        display_name: display_name.to_string(),
        kind,
        dependencies: deps.iter().map(|d| (*d).to_string()).collect(),
        effect_tail_ms: tail_ms,
        selected_for_export: selected,
        channel_count: 2,
        group_name: group_name.to_string(),
        track_index,
    }
}

fn default_config(collision_strategy: CollisionStrategy) -> RenderConfig {
    RenderConfig {
        project_name: "DemoSong".to_string(),
        output_dir: "stems/mixdown".to_string(),
        range: RenderRange {
            start_frame: 0,
            end_frame: 48_000 * 10,
            sample_rate_hz: 48_000,
        },
        tail_policy: TailPolicy::AutoFromEffects {
            min_tail_ms: 500,
            max_tail_ms: 8_000,
        },
        bit_depth: OutputBitDepth::Pcm24,
        normalization: NormalizationMode::PeakDbfs(-1.0),
        bpm: 120,
        naming: super::NamingTemplate {
            pattern: "{index2}_{kind}_{track}".to_string(),
            extension: "wav".to_string(),
            lowercase_only: false,
            max_filename_len: 120,
            collision_strategy,
        },
    }
}

#[test]
fn builds_parallel_waves_and_propagates_tail_frames() {
    let nodes = vec![
        make_node(
            "kick",
            "Kick",
            StemNodeKind::AudioTrack,
            &[],
            200,
            true,
            "Drums",
            1,
        ),
        make_node(
            "snare",
            "Snare",
            StemNodeKind::AudioTrack,
            &[],
            300,
            true,
            "Drums",
            2,
        ),
        make_node(
            "drum_bus",
            "Drum Bus",
            StemNodeKind::Bus,
            &["kick", "snare"],
            1_000,
            true,
            "Drums",
            3,
        ),
        make_node(
            "reverb_fx",
            "Plate Reverb",
            StemNodeKind::SendFx,
            &["snare"],
            2_500,
            false,
            "FX",
            4,
        ),
        make_node(
            "master",
            "Master",
            StemNodeKind::Master,
            &["drum_bus", "reverb_fx"],
            400,
            true,
            "Out",
            5,
        ),
    ];

    let plan =
        match build_stem_render_plan(&nodes, &default_config(CollisionStrategy::AppendCounter)) {
            Ok(p) => p,
            Err(err) => return assert!(false, "意外失败: {err}"),
        };

    assert_eq!(plan.waves.len(), 3);
    assert_eq!(
        plan.waves[0].node_ids,
        vec!["kick".to_string(), "snare".to_string()]
    );
    assert_eq!(
        plan.waves[1].node_ids,
        vec!["drum_bus".to_string(), "reverb_fx".to_string()]
    );
    assert_eq!(plan.waves[2].node_ids, vec!["master".to_string()]);

    let master_tail = plan.tail_results.get("master");
    assert!(master_tail.is_some());
    if let Some(t) = master_tail {
        assert_eq!(t.propagated_tail_frames, 48_000 * 3200 / 1000);
        assert_eq!(t.effective_end_frame, 48_000 * 10 + 48_000 * 3200 / 1000);
    }

    assert_eq!(plan.total_unique_files, 4);
    assert!(plan.required_closure.contains("reverb_fx"));
}

#[test]
fn detects_cycle_and_reports_chinese_error() {
    let nodes = vec![
        make_node("a", "A", StemNodeKind::Bus, &["c"], 0, true, "G", 1),
        make_node("b", "B", StemNodeKind::Bus, &["a"], 0, true, "G", 2),
        make_node("c", "C", StemNodeKind::Bus, &["b"], 0, true, "G", 3),
    ];

    let res = build_stem_render_plan(&nodes, &default_config(CollisionStrategy::Reject));
    match res {
        Err(StemRenderDagError::CycleDetected(path)) => {
            assert!(path.len() >= 3);
            let msg = StemRenderDagError::CycleDetected(path).to_string();
            assert!(msg.contains("循环依赖"));
        }
        other => assert!(false, "预期 CycleDetected，实际为: {other:?}"),
    }
}

#[test]
fn rejects_self_dependency_and_missing_dependency() {
    let self_dep = vec![make_node(
        "solo",
        "Solo",
        StemNodeKind::AudioTrack,
        &["solo"],
        0,
        true,
        "G",
        1,
    )];
    assert!(matches!(
        build_stem_render_plan(&self_dep, &default_config(CollisionStrategy::Reject)),
        Err(StemRenderDagError::SelfDependency(_))
    ));

    let missing_dep = vec![make_node(
        "lead",
        "Lead",
        StemNodeKind::AudioTrack,
        &["ghost_bus"],
        0,
        true,
        "G",
        1,
    )];
    assert!(matches!(
        build_stem_render_plan(&missing_dep, &default_config(CollisionStrategy::Reject)),
        Err(StemRenderDagError::MissingDependency { .. })
    ));
}

#[test]
fn handles_case_insensitive_collision_strategies() {
    let nodes = vec![
        make_node(
            "vox_a",
            "Lead",
            StemNodeKind::AudioTrack,
            &[],
            0,
            true,
            "Vox",
            1,
        ),
        make_node(
            "vox_b",
            "lead",
            StemNodeKind::AudioTrack,
            &[],
            0,
            true,
            "Vox",
            1,
        ),
    ];

    let reject = build_stem_render_plan(&nodes, &default_config(CollisionStrategy::Reject));
    assert!(matches!(
        reject,
        Err(StemRenderDagError::NamingCollision { .. })
    ));

    let counter_plan =
        match build_stem_render_plan(&nodes, &default_config(CollisionStrategy::AppendCounter)) {
            Ok(p) => p,
            Err(err) => return assert!(false, "意外失败: {err}"),
        };
    assert_eq!(counter_plan.outputs.len(), 2);
    assert_eq!(counter_plan.outputs[0].filename, "01_audio_Lead.wav");
    assert_eq!(counter_plan.outputs[1].filename, "01_audio_lead_02.wav");
    assert!(counter_plan.outputs[1].collision_disambiguated);

    let id_plan =
        match build_stem_render_plan(&nodes, &default_config(CollisionStrategy::AppendStemId)) {
            Ok(p) => p,
            Err(err) => return assert!(false, "意外失败: {err}"),
        };
    assert_eq!(id_plan.outputs[1].filename, "01_audio_lead_vox_b.wav");
}

#[test]
fn sanitizes_windows_reserved_names_and_blocks_path_traversal() {
    let nodes = vec![make_node(
        "n1",
        "CON",
        StemNodeKind::AudioTrack,
        &[],
        0,
        true,
        "G",
        1,
    )];
    let mut cfg = default_config(CollisionStrategy::Reject);
    cfg.naming.pattern = "{track}".to_string();
    let plan = match build_stem_render_plan(&nodes, &cfg) {
        Ok(p) => p,
        Err(err) => return assert!(false, "意外失败: {err}"),
    };
    assert_eq!(plan.outputs[0].filename, "CON_stem.wav");

    cfg.output_dir = "stems/../escape".to_string();
    assert!(matches!(
        build_stem_render_plan(&nodes, &cfg),
        Err(StemRenderDagError::PathTraversalDetected { .. })
    ));
}

#[test]
fn enforces_strict_trim_and_fixed_tail_policies() {
    let nodes = vec![make_node(
        "pad",
        "Pad",
        StemNodeKind::InstrumentTrack,
        &[],
        3_000,
        true,
        "Keys",
        1,
    )];

    let mut trim_cfg = default_config(CollisionStrategy::Reject);
    trim_cfg.tail_policy = TailPolicy::StrictTrim;
    let trim_plan = match build_stem_render_plan(&nodes, &trim_cfg) {
        Ok(p) => p,
        Err(err) => return assert!(false, "意外失败: {err}"),
    };
    if let Some(t) = trim_plan.tail_results.get("pad") {
        assert_eq!(t.propagated_tail_frames, 0);
        assert_eq!(t.total_render_frames, 48_000 * 10);
    }

    let mut fixed_cfg = default_config(CollisionStrategy::Reject);
    fixed_cfg.tail_policy = TailPolicy::FixedMs(1_500);
    let fixed_plan = match build_stem_render_plan(&nodes, &fixed_cfg) {
        Ok(p) => p,
        Err(err) => return assert!(false, "意外失败: {err}"),
    };
    if let Some(t) = fixed_plan.tail_results.get("pad") {
        assert_eq!(t.propagated_tail_frames, 48_000 * 1500 / 1000);
    }
}

#[test]
fn validates_naming_template_and_empty_selection() {
    let nodes = vec![make_node(
        "a",
        "A",
        StemNodeKind::AudioTrack,
        &[],
        0,
        false,
        "G",
        1,
    )];
    assert!(matches!(
        build_stem_render_plan(&nodes, &default_config(CollisionStrategy::Reject)),
        Err(StemRenderDagError::EmptyRenderPlan)
    ));

    let selected = vec![make_node(
        "a",
        "A",
        StemNodeKind::AudioTrack,
        &[],
        0,
        true,
        "G",
        1,
    )];
    let mut cfg = default_config(CollisionStrategy::Reject);
    cfg.naming.pattern = "{unknown_token}".to_string();
    assert!(matches!(
        build_stem_render_plan(&selected, &cfg),
        Err(StemRenderDagError::InvalidNamingTemplate(_))
    ));

    cfg.naming.pattern = "{track".to_string();
    assert!(matches!(
        build_stem_render_plan(&selected, &cfg),
        Err(StemRenderDagError::InvalidNamingTemplate(_))
    ));
}

#[test]
fn computes_minimal_closure_and_truncates_long_filenames() {
    let mut map: BTreeMap<String, StemRenderNode> = BTreeMap::new();
    map.insert(
        "src".to_string(),
        make_node(
            "src",
            "Source",
            StemNodeKind::AudioTrack,
            &[],
            0,
            false,
            "G",
            1,
        ),
    );
    map.insert(
        "mid".to_string(),
        make_node("mid", "Mid", StemNodeKind::Bus, &["src"], 0, false, "G", 2),
    );
    map.insert(
        "unrelated".to_string(),
        make_node(
            "unrelated",
            "Other",
            StemNodeKind::AudioTrack,
            &[],
            0,
            false,
            "G",
            3,
        ),
    );

    let mut targets = BTreeSet::new();
    targets.insert("mid".to_string());
    let closure = match compute_minimal_render_closure(&map, &targets) {
        Ok(c) => c,
        Err(err) => return assert!(false, "意外失败: {err}"),
    };
    assert!(closure.contains("src"));
    assert!(closure.contains("mid"));
    assert!(!closure.contains("unrelated"));

    let nodes = vec![make_node(
        "long",
        "VeryLongTrackNameForTruncationVerification",
        StemNodeKind::AudioTrack,
        &[],
        0,
        true,
        "G",
        1,
    )];
    let mut cfg = default_config(CollisionStrategy::Reject);
    cfg.naming.max_filename_len = 24;
    let plan = match build_stem_render_plan(&nodes, &cfg) {
        Ok(p) => p,
        Err(err) => return assert!(false, "意外失败: {err}"),
    };
    assert!(plan.outputs[0].filename.chars().count() <= 24);
    assert!(plan.outputs[0].filename.ends_with(".wav"));
}
