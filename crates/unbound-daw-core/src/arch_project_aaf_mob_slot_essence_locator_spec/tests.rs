use super::{
    AafLocatorError, AafMob, AafProjectGraph, EssenceDataRecord, MobId, MobKind, PathPlatform,
    PathRemapRule, ResolvedEssenceLocation, SlotKind, SourceClipRef, format_path_for_platform,
    parse_and_normalize_locator, remap_locator_path,
};

fn mob_id(raw: &str) -> MobId {
    match MobId::parse(raw) {
        Ok(id) => id,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            fallback_mob_id()
        }
    }
}

fn fallback_mob_id() -> MobId {
    match MobId::parse("fallback-mob-id") {
        Ok(id) => id,
        Err(_) => loop {},
    }
}

fn make_clip(slot_id: u32, name: &str, target: &str, target_slot_id: u32) -> SourceClipRef {
    SourceClipRef {
        slot_id,
        slot_kind: SlotKind::Sound,
        slot_name: name.to_string(),
        source_mob_id: mob_id(target),
        source_mob_slot_id: target_slot_id,
        start_time_frames: 0,
        length_frames: 48000,
        edit_rate_num: 48000,
        edit_rate_den: 1,
    }
}

#[test]
fn resolve_full_chain_embedded_and_remapped_external() {
    let mut graph = AafProjectGraph::new();

    let mut comp = AafMob::new(mob_id("comp-001"), "主时间线", MobKind::CompositionMob);
    assert!(comp.add_slot(make_clip(1, "对白", "master-dx", 1)).is_ok());
    assert!(comp.add_slot(make_clip(2, "音乐", "master-mx", 1)).is_ok());
    assert!(comp.add_slot(make_clip(3, "音效", "master-fx", 1)).is_ok());
    assert!(graph.insert_mob(comp).is_ok());

    let mut master_dx = AafMob::new(mob_id("master-dx"), "对白主剪辑", MobKind::MasterMob);
    assert!(
        master_dx
            .add_slot(make_clip(1, "对白轨", "src-dx-emb", 1))
            .is_ok()
    );
    assert!(graph.insert_mob(master_dx).is_ok());

    let mut master_mx = AafMob::new(mob_id("master-mx"), "音乐主剪辑", MobKind::MasterMob);
    assert!(
        master_mx
            .add_slot(make_clip(1, "音乐轨", "src-mx-ext", 1))
            .is_ok()
    );
    assert!(graph.insert_mob(master_mx).is_ok());

    let mut master_fx = AafMob::new(mob_id("master-fx"), "音效主剪辑", MobKind::MasterMob);
    assert!(
        master_fx
            .add_slot(make_clip(1, "音效轨", "src-fx-miss", 1))
            .is_ok()
    );
    assert!(graph.insert_mob(master_fx).is_ok());

    let mut src_dx = AafMob::new(mob_id("src-dx-emb"), "内嵌对白", MobKind::SourceMob);
    src_dx.has_embedded_essence = true;
    assert!(graph.insert_mob(src_dx).is_ok());
    graph.register_embedded_essence(EssenceDataRecord {
        mob_id: mob_id("src-dx-emb"),
        byte_length: 1024 * 1024,
        format_tag: "PCM24".to_string(),
        sample_rate_hz: Some(48000),
        channels: Some(1),
        checksum_hex: Some("a1b2c3d4".to_string()),
    });

    let mut src_mx = AafMob::new(mob_id("src-mx-ext"), "外部音乐", MobKind::SourceMob);
    src_mx.add_locator("file:///D:/OldStudio/Music/Theme%20Main.wav", None);
    assert!(graph.insert_mob(src_mx).is_ok());

    let mut src_fx = AafMob::new(mob_id("src-fx-miss"), "缺失音效", MobKind::SourceMob);
    src_fx.add_locator("\\\\nas01\\share\\SFX\\Boom.wav", None);
    assert!(graph.insert_mob(src_fx).is_ok());

    let rule_win_to_posix = PathRemapRule::new(
        "D:\\OldStudio",
        "/Volumes/ProjectRAID",
        PathPlatform::Posix,
        true,
    );
    assert!(rule_win_to_posix.is_ok());
    let rule_unc_to_posix = PathRemapRule::new(
        "\\\\nas01\\share",
        "/mnt/studio_nas",
        PathPlatform::Posix,
        true,
    );
    assert!(rule_unc_to_posix.is_ok());

    let rules = match (rule_win_to_posix, rule_unc_to_posix) {
        (Ok(r1), Ok(r2)) => vec![r1, r2],
        _ => Vec::new(),
    };
    assert_eq!(rules.len(), 2);

    assert!(
        graph
            .register_available_path("/Volumes/ProjectRAID/Music/Theme Main.wav")
            .is_ok()
    );

    let report = match graph.resolve_composition(&mob_id("comp-001"), &rules) {
        Ok(r) => r,
        Err(err) => {
            assert_eq!(err.to_string(), "");
            return;
        }
    };

    assert_eq!(report.resolved_slots.len(), 3);
    assert_eq!(report.embedded_count, 1);
    assert_eq!(report.external_found_count, 1);
    assert_eq!(report.external_remapped_count, 1);
    assert_eq!(report.missing_entries.len(), 1);
    assert_eq!(report.referenced_source_mobs.len(), 3);

    match &report.resolved_slots[0].location {
        ResolvedEssenceLocation::Embedded {
            byte_length,
            format_tag,
            ..
        } => {
            assert_eq!(*byte_length, 1024 * 1024);
            assert_eq!(format_tag, "PCM24");
        }
        other => assert_eq!(format!("{:?}", other), "Embedded"),
    }

    match &report.resolved_slots[1].location {
        ResolvedEssenceLocation::External {
            remapped_path,
            matched_rule_index,
            exists,
            ..
        } => {
            assert_eq!(remapped_path, "/Volumes/ProjectRAID/Music/Theme Main.wav");
            assert_eq!(*matched_rule_index, Some(0));
            assert!(*exists);
        }
        other => assert_eq!(format!("{:?}", other), "External"),
    }

    assert_eq!(
        report.missing_entries[0].remapped_path.as_deref(),
        Some("/mnt/studio_nas/SFX/Boom.wav")
    );
    assert!(report.summary_text.contains("缺失 1"));
}

#[test]
fn detect_reference_cycle_in_master_mobs() {
    let mut graph = AafProjectGraph::new();

    let mut comp = AafMob::new(mob_id("comp-cyc"), "环路合成", MobKind::CompositionMob);
    assert!(comp.add_slot(make_clip(1, "环路槽", "master-a", 1)).is_ok());
    assert!(graph.insert_mob(comp).is_ok());

    let mut m_a = AafMob::new(mob_id("master-a"), "主A", MobKind::MasterMob);
    assert!(m_a.add_slot(make_clip(1, "去B", "master-b", 1)).is_ok());
    assert!(graph.insert_mob(m_a).is_ok());

    let mut m_b = AafMob::new(mob_id("master-b"), "主B", MobKind::MasterMob);
    assert!(m_b.add_slot(make_clip(1, "回A", "master-a", 1)).is_ok());
    assert!(graph.insert_mob(m_b).is_ok());

    let err = match graph.resolve_composition(&mob_id("comp-cyc"), &[]) {
        Ok(_) => return assert!(false, "应当返回引用环路错误"),
        Err(e) => e,
    };

    match err {
        AafLocatorError::ReferenceCycleDetected { cycle } => {
            assert_eq!(cycle, vec!["master-a", "master-b", "master-a"]);
        }
        other => assert_eq!(format!("{}", other), "ReferenceCycleDetected"),
    }
}

#[test]
fn detect_dangling_mob_reference_and_missing_slot() {
    let mut graph = AafProjectGraph::new();

    let mut comp = AafMob::new(mob_id("comp-d"), "悬空合成", MobKind::CompositionMob);
    assert!(
        comp.add_slot(make_clip(1, "缺失目标", "missing-mob", 1))
            .is_ok()
    );
    assert!(graph.insert_mob(comp).is_ok());

    let err = match graph.resolve_composition(&mob_id("comp-d"), &[]) {
        Ok(_) => return assert!(false, "应当返回悬空引用错误"),
        Err(e) => e,
    };
    assert!(matches!(
        err,
        AafLocatorError::DanglingMobReference {
            slot_id: 1,
            ref target_mob_id,
            ..
        } if target_mob_id == "missing-mob"
    ));

    let mut graph2 = AafProjectGraph::new();
    let mut comp2 = AafMob::new(mob_id("comp-s"), "缺槽合成", MobKind::CompositionMob);
    assert!(
        comp2
            .add_slot(make_clip(2, "引用槽9", "master-s", 9))
            .is_ok()
    );
    assert!(graph2.insert_mob(comp2).is_ok());

    let mut m_s = AafMob::new(mob_id("master-s"), "主S", MobKind::MasterMob);
    assert!(m_s.add_slot(make_clip(1, "仅有槽1", "src-s", 1)).is_ok());
    assert!(graph2.insert_mob(m_s).is_ok());

    let err2 = match graph2.resolve_composition(&mob_id("comp-s"), &[]) {
        Ok(_) => return assert!(false, "应当返回缺槽错误"),
        Err(e) => e,
    };
    assert!(matches!(
        err2,
        AafLocatorError::MissingSourceSlot {
            target_slot_id: 9,
            ..
        }
    ));
}

#[test]
fn cross_platform_locator_normalization_and_longest_prefix_remap() {
    let parsed_uri =
        match parse_and_normalize_locator("file:///Volumes/Audio%20Box/sub/../kick.wav") {
            Ok(p) => p,
            Err(err) => return assert_eq!(err.to_string(), ""),
        };
    assert_eq!(parsed_uri.platform, PathPlatform::FileUri);
    assert_eq!(parsed_uri.normalized, "/Volumes/Audio Box/kick.wav");

    let parsed_unc = match parse_and_normalize_locator("\\\\Server01\\Media\\./film\\vo.wav") {
        Ok(p) => p,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(parsed_unc.platform, PathPlatform::Unc);
    assert_eq!(parsed_unc.normalized, "//Server01/Media/film/vo.wav");

    let short_rule =
        match PathRemapRule::new("/Volumes/Audio", "X:\\Short", PathPlatform::Windows, false) {
            Ok(r) => r,
            Err(err) => return assert_eq!(err.to_string(), ""),
        };
    let long_rule = match PathRemapRule::new(
        "/Volumes/Audio/ProjectA",
        "Y:\\ProjectA",
        PathPlatform::Windows,
        false,
    ) {
        Ok(r) => r,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };

    let remapped = match remap_locator_path(
        "/Volumes/Audio/ProjectA/stems/snare.wav",
        &[short_rule, long_rule],
    ) {
        Ok(r) => r,
        Err(err) => return assert_eq!(err.to_string(), ""),
    };
    assert_eq!(remapped.matched_rule_index, Some(1));
    assert_eq!(remapped.formatted_output, "Y:\\ProjectA\\stems\\snare.wav");

    let uri_out = format_path_for_platform("/mnt/media/cue 01.wav", PathPlatform::FileUri);
    assert_eq!(uri_out, "file:///mnt/media/cue%2001.wav");
}

#[test]
fn embedded_missing_record_and_chinese_errors() {
    let mut graph = AafProjectGraph::new();
    let mut comp = AafMob::new(mob_id("comp-e"), "内嵌缺失合成", MobKind::CompositionMob);
    assert!(comp.add_slot(make_clip(1, "对白", "src-e", 1)).is_ok());
    assert!(graph.insert_mob(comp).is_ok());

    let mut src = AafMob::new(mob_id("src-e"), "空内嵌源", MobKind::SourceMob);
    src.has_embedded_essence = true;
    assert!(graph.insert_mob(src).is_ok());

    let err = match graph.resolve_composition(&mob_id("comp-e"), &[]) {
        Ok(_) => return assert!(false, "应当返回内嵌数据缺失错误"),
        Err(e) => e,
    };
    assert!(err.to_string().contains("EssenceData"));

    let invalid_id = MobId::parse("bad mob/id");
    assert!(invalid_id.is_err());
    if let Err(e) = invalid_id {
        assert!(e.to_string().contains("非法字符"));
    }

    let bad_url = parse_and_normalize_locator("relative/path.wav");
    assert!(bad_url.is_err());
    if let Err(e) = bad_url {
        assert!(e.to_string().contains("无效的定位器路径"));
    }
}
