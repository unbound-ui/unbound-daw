use std::collections::{BTreeMap, BTreeSet};

use super::{
    ConflictActionTaken, ConflictKind, ConflictResolutionPolicy, ContainerFormat, FxbContainer,
    FxbPayload, FxpContainer, FxpPayload, InstrumentCategory, ParsedContainer, ParserPolicy,
    PresetLibraryOrchestrator, PresetLibraryOrigin, PresetMetadataInput, PresetQuery,
    PresetSortOrder, PresetSpecError, SoundCharacter, VstPresetChunkEntry, VstPresetChunkKind,
    VstPresetContainer, build_vstpreset_info_xml, compute_fnv1a_64, detect_container_format,
    parse_any_container, parse_fxb, parse_fxp, parse_vstpreset, parse_vstpreset_info_xml,
};

fn make_regular_fxp(fx_id: [u8; 4], fx_version: u32, name: &str, params: Vec<f32>) -> FxpContainer {
    let num_params = params.len() as u32;
    FxpContainer {
        version: 1,
        fx_id,
        fx_version,
        num_params,
        program_name: name.to_string(),
        payload: FxpPayload::RegularParams(params),
        content_hash: 0,
    }
}

fn make_opaque_fxp(fx_id: [u8; 4], fx_version: u32, name: &str, chunk: Vec<u8>) -> FxpContainer {
    FxpContainer {
        version: 1,
        fx_id,
        fx_version,
        num_params: 16,
        program_name: name.to_string(),
        payload: FxpPayload::OpaqueChunk(chunk),
        content_hash: 0,
    }
}

fn make_vstpreset(
    class_id: &str,
    comp: Vec<u8>,
    cont: Option<Vec<u8>>,
    xml_attrs: BTreeMap<String, String>,
) -> VstPresetContainer {
    let mut chunks = vec![VstPresetChunkEntry {
        kind: VstPresetChunkKind::ComponentState,
        offset: 0,
        size: comp.len() as u64,
        data: comp,
    }];
    if let Some(c) = cont {
        chunks.push(VstPresetChunkEntry {
            kind: VstPresetChunkKind::ControllerState,
            offset: 0,
            size: c.len() as u64,
            data: c,
        });
    }
    if !xml_attrs.is_empty() {
        let xml_bytes = build_vstpreset_info_xml(&xml_attrs);
        chunks.push(VstPresetChunkEntry {
            kind: VstPresetChunkKind::MetaInfoXml,
            offset: 0,
            size: xml_bytes.len() as u64,
            data: xml_bytes,
        });
    }
    VstPresetContainer {
        version: 1,
        class_id: class_id.to_string(),
        chunks,
        xml_attributes: xml_attrs,
        content_hash: 0,
    }
}

fn base_meta(
    name: &str,
    bank: &str,
    origin: PresetLibraryOrigin,
    cat: InstrumentCategory,
    tags: &[&str],
    updated_at: u64,
) -> PresetMetadataInput {
    PresetMetadataInput {
        display_name: name.to_string(),
        bank_name: bank.to_string(),
        author: "张伟".to_string(),
        category: cat,
        characters: BTreeSet::new(),
        tags: tags.iter().map(|s| (*s).to_string()).collect(),
        origin,
        source_path: format!("/library/{}/{}.fxp", bank, name),
        rating: 4,
        tempo_bpm: Some(124),
        created_at_epoch_sec: 1_700_000_000,
        updated_at_epoch_sec: updated_at,
        comment: "核心音色测试样本".to_string(),
    }
}

fn assert_chinese_error(err: &PresetSpecError) {
    let msg = err.to_string();
    assert!(!msg.is_empty());
    let has_cjk = msg.chars().any(|c| ('\u{4E00}'..='\u{9FFF}').contains(&c));
    assert!(has_cjk, "错误信息必须包含简体中文: {}", msg);
}

#[test]
fn fxp_regular_and_opaque_roundtrip_and_validation() {
    let policy = ParserPolicy::default();

    let reg = make_regular_fxp(
        *b"SYNT",
        100,
        "Warm Analog Lead",
        vec![0.25, 0.5, 0.75, 1.0],
    );
    let encoded = match reg.encode() {
        Ok(bytes) => bytes,
        Err(e) => {
            assert!(false, "编码常规 FXP 失败: {}", e);
            return;
        }
    };
    assert_eq!(
        detect_container_format(&encoded),
        Ok(ContainerFormat::FxpRegular)
    );
    let parsed = match parse_fxp(&encoded, &policy) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "解析常规 FXP 失败: {}", e);
            return;
        }
    };
    assert_eq!(parsed.fx_id, *b"SYNT");
    assert_eq!(parsed.fx_version, 100);
    assert_eq!(parsed.program_name, "Warm Analog Lead");
    assert_eq!(parsed.content_hash, compute_fnv1a_64(&encoded));
    match parsed.payload {
        FxpPayload::RegularParams(vals) => {
            assert_eq!(vals.len(), 4);
            assert!((vals[0] - 0.25).abs() < 1e-6);
            assert!((vals[3] - 1.0).abs() < 1e-6);
        }
        FxpPayload::OpaqueChunk(_) => assert!(false, "不应解析为不透明块"),
    }

    let opaque = make_opaque_fxp(
        *b"VMOD",
        210,
        "Deep Sub Chunk",
        vec![0xDE, 0xAD, 0xBE, 0xEF, 0x42],
    );
    let encoded_op = match opaque.encode() {
        Ok(bytes) => bytes,
        Err(e) => {
            assert!(false, "编码不透明 FXP 失败: {}", e);
            return;
        }
    };
    assert_eq!(
        detect_container_format(&encoded_op),
        Ok(ContainerFormat::FxpOpaqueChunk)
    );
    let parsed_op = match parse_fxp(&encoded_op, &policy) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "解析不透明 FXP 失败: {}", e);
            return;
        }
    };
    assert_eq!(parsed_op.program_name, "Deep Sub Chunk");
    match parsed_op.payload {
        FxpPayload::OpaqueChunk(bytes) => assert_eq!(bytes, vec![0xDE, 0xAD, 0xBE, 0xEF, 0x42]),
        FxpPayload::RegularParams(_) => assert!(false, "不应解析为参数数组"),
    }

    let mut bad_nan = encoded.clone();
    let nan_bits = f32::NAN.to_bits().to_be_bytes();
    bad_nan[56..60].copy_from_slice(&nan_bits);
    let nan_err = parse_fxp(&bad_nan, &policy);
    assert!(matches!(
        nan_err,
        Err(PresetSpecError::InvalidFloatParameter { index: 0, .. })
    ));
    if let Err(e) = nan_err {
        assert_chinese_error(&e);
    }

    let mut lenient = policy.clone();
    lenient.reject_non_finite_params = false;
    let sanitized = match parse_fxp(&bad_nan, &lenient) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "宽容模式应净化 NaN 参数: {}", e);
            return;
        }
    };
    if let FxpPayload::RegularParams(vals) = sanitized.payload {
        assert_eq!(vals[0], 0.0);
    } else {
        assert!(false, "期望常规参数数组");
    }

    let mut trailing = encoded;
    trailing.push(0x99);
    let mismatch_err = parse_fxp(&trailing, &policy);
    assert!(matches!(
        mismatch_err,
        Err(PresetSpecError::ByteSizeMismatch { .. })
    ));
    if let Err(e) = mismatch_err {
        assert_chinese_error(&e);
    }
}

#[test]
fn fxb_regular_and_opaque_bank_roundtrip_and_limits() {
    let policy = ParserPolicy::default();
    let p1 = make_regular_fxp(*b"BANK", 300, "Init Saw", vec![0.1, 0.2]);
    let p2 = make_opaque_fxp(*b"BANK", 300, "Lush Pad", vec![1, 2, 3, 4, 5, 6]);
    let bank = FxbContainer {
        version: 1,
        fx_id: *b"BANK",
        fx_version: 300,
        num_programs: 2,
        current_program: 1,
        payload: FxbPayload::RegularPrograms(vec![p1, p2]),
        content_hash: 0,
    };
    let encoded = match bank.encode() {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "编码常规 FXB 失败: {}", e);
            return;
        }
    };
    assert_eq!(
        detect_container_format(&encoded),
        Ok(ContainerFormat::FxbRegularBank)
    );
    let parsed = match parse_fxb(&encoded, &policy) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "解析常规 FXB 失败: {}", e);
            return;
        }
    };
    assert_eq!(parsed.num_programs, 2);
    assert_eq!(parsed.current_program, 1);
    match parsed.payload {
        FxbPayload::RegularPrograms(progs) => {
            assert_eq!(progs.len(), 2);
            assert_eq!(progs[0].program_name, "Init Saw");
            assert_eq!(progs[1].program_name, "Lush Pad");
        }
        FxbPayload::OpaqueBankChunk(_) => assert!(false, "不应解析为不透明库块"),
    }

    let mut tight_policy = policy.clone();
    tight_policy.max_programs_per_bank = 1;
    let limit_err = parse_fxb(&encoded, &tight_policy);
    assert!(matches!(
        limit_err,
        Err(PresetSpecError::ProgramCountExceeded { count: 2, limit: 1 })
    ));
    if let Err(e) = limit_err {
        assert_chinese_error(&e);
    }

    let opaque_bank = FxbContainer {
        version: 2,
        fx_id: *b"OBNK",
        fx_version: 410,
        num_programs: 128,
        current_program: 0,
        payload: FxbPayload::OpaqueBankChunk(vec![0xAA; 48]),
        content_hash: 0,
    };
    let encoded_ob = match opaque_bank.encode() {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "编码不透明 FXB 失败: {}", e);
            return;
        }
    };
    assert_eq!(
        detect_container_format(&encoded_ob),
        Ok(ContainerFormat::FxbOpaqueChunkBank)
    );
    let parsed_ob = match parse_any_container(&encoded_ob, &policy) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "自动探测解析不透明 FXB 失败: {}", e);
            return;
        }
    };
    assert!(matches!(
        parsed_ob,
        ParsedContainer::Fxb(FxbContainer {
            payload: FxbPayload::OpaqueBankChunk(_),
            ..
        })
    ));
}

#[test]
fn vstpreset_chunk_table_xml_and_corruption_guards() {
    let policy = ParserPolicy::default();
    let class_id = "A1B2C3D4E5F60718293A4B5C6D7E8F90";
    let mut attrs = BTreeMap::new();
    attrs.insert("PlugInName".to_string(), "Unbound PolySynth".to_string());
    attrs.insert("Author".to_string(), "林知夏".to_string());
    attrs.insert("MusicalInstrument".to_string(), "Synth Pad".to_string());
    attrs.insert("MusicalStyle".to_string(), "Ambient|Cinematic".to_string());
    attrs.insert("MusicalCharacter".to_string(), "Warm|Evolving".to_string());

    let preset = make_vstpreset(
        class_id,
        vec![0x10, 0x20, 0x30, 0x40],
        Some(vec![0x50, 0x60]),
        attrs,
    );
    let encoded = match preset.encode() {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "编码 VSTPreset 失败: {}", e);
            return;
        }
    };
    assert_eq!(
        detect_container_format(&encoded),
        Ok(ContainerFormat::VstPreset)
    );
    let parsed = match parse_vstpreset(&encoded, &policy) {
        Ok(c) => c,
        Err(e) => {
            assert!(false, "解析 VSTPreset 失败: {}", e);
            return;
        }
    };
    assert_eq!(parsed.class_id, class_id);
    assert_eq!(parsed.chunks.len(), 3);
    assert!(
        parsed
            .chunk_by_kind(VstPresetChunkKind::ComponentState)
            .is_some()
    );
    assert!(
        parsed
            .chunk_by_kind(VstPresetChunkKind::ControllerState)
            .is_some()
    );
    assert_eq!(
        parsed.xml_attributes.get("PlugInName").map(String::as_str),
        Some("Unbound PolySynth")
    );

    let mut overlapping = encoded.clone();
    let list_offset = u64::from_le_bytes([
        overlapping[40],
        overlapping[41],
        overlapping[42],
        overlapping[43],
        overlapping[44],
        overlapping[45],
        overlapping[46],
        overlapping[47],
    ]) as usize;
    let second_entry_offset_pos = list_offset + 8 + 20 + 4;
    overlapping[second_entry_offset_pos..second_entry_offset_pos + 8]
        .copy_from_slice(&50u64.to_le_bytes());
    let overlap_err = parse_vstpreset(&overlapping, &policy);
    assert!(matches!(
        overlap_err,
        Err(PresetSpecError::OverlappingChunks { .. })
    ));
    if let Err(e) = overlap_err {
        assert_chinese_error(&e);
    }

    let mut duplicate_id = encoded.clone();
    let second_entry_id_pos = list_offset + 8 + 20;
    duplicate_id[second_entry_id_pos..second_entry_id_pos + 4].copy_from_slice(b"Comp");
    let dup_err = parse_vstpreset(&duplicate_id, &policy);
    assert!(matches!(
        dup_err,
        Err(PresetSpecError::DuplicateChunkId { .. })
    ));
    if let Err(e) = dup_err {
        assert_chinese_error(&e);
    }

    let no_comp = VstPresetContainer {
        version: 1,
        class_id: class_id.to_string(),
        chunks: vec![VstPresetChunkEntry {
            kind: VstPresetChunkKind::ControllerState,
            offset: 0,
            size: 2,
            data: vec![1, 2],
        }],
        xml_attributes: BTreeMap::new(),
        content_hash: 0,
    };
    let no_comp_bytes = match no_comp.encode() {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "编码无 Comp 容器失败: {}", e);
            return;
        }
    };
    let missing_err = parse_vstpreset(&no_comp_bytes, &policy);
    assert!(matches!(
        missing_err,
        Err(PresetSpecError::MissingRequiredChunk { .. })
    ));
    if let Err(e) = missing_err {
        assert_chinese_error(&e);
    }

    let bad_xml_err = parse_vstpreset_info_xml(b"not valid xml payload");
    assert!(matches!(
        bad_xml_err,
        Err(PresetSpecError::InvalidXmlMetadata { .. })
    ));
}

#[test]
fn metadata_index_faceted_search_tags_and_favorites() {
    let mut orch = match PresetLibraryOrchestrator::new(
        ParserPolicy::default(),
        ConflictResolutionPolicy::UserShadowsFactory,
    ) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "初始化编排器失败: {}", e);
            return;
        }
    };

    let fxp1 = make_regular_fxp(*b"POLY", 100, "Neon Pluck", vec![0.4, 0.8]);
    let b1 = match fxp1.encode() {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "编码失败: {}", e);
            return;
        }
    };
    let mut m1 = base_meta(
        "Neon Pluck",
        "Factory Vol 1",
        PresetLibraryOrigin::Factory,
        InstrumentCategory::SynthLead,
        &["Synthwave", "Bright", "Arp"],
        1_700_000_100,
    );
    m1.characters.insert(SoundCharacter::Bright);
    m1.rating = 5;
    let s1 = match orch.ingest_container_bytes(&b1, "PolySynth", m1) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "导入音色 1 失败: {}", e);
            return;
        }
    };
    let uid1 = s1.imported_uids[0];

    let mut xml_attrs = BTreeMap::new();
    xml_attrs.insert("PlugInName".to_string(), "Unbound Pad".to_string());
    xml_attrs.insert("Author".to_string(), "陈思远".to_string());
    xml_attrs.insert("MusicalInstrument".to_string(), "Synth Pad".to_string());
    xml_attrs.insert("MusicalStyle".to_string(), "Ambient|Chill".to_string());
    xml_attrs.insert("MusicalCharacter".to_string(), "Warm|Evolving".to_string());
    let vst = make_vstpreset(
        "0123456789ABCDEF0123456789ABCDEF",
        vec![9, 8, 7, 6],
        None,
        xml_attrs,
    );
    let b2 = match vst.encode() {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "编码 VST3 失败: {}", e);
            return;
        }
    };
    let mut m2 = base_meta(
        "Aurora Horizon",
        "Skyline",
        PresetLibraryOrigin::User,
        InstrumentCategory::Utility,
        &["Drone"],
        1_700_000_200,
    );
    m2.rating = 3;
    let s2 = match orch.ingest_container_bytes(&b2, "Fallback", m2) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "导入 VST3 失败: {}", e);
            return;
        }
    };
    let uid2 = s2.imported_uids[0];

    assert!(orch.toggle_favorite(uid1, true).is_ok());
    assert!(
        orch.favorites_mut()
            .create_collection("live_set", "现场演出精选", "#FF6B35", true)
            .is_ok()
    );
    assert_eq!(orch.add_preset_to_collection("live_set", uid1), Ok(true));
    assert_eq!(orch.add_preset_to_collection("live_set", uid2), Ok(true));
    assert!(orch.touch_preset_usage(uid2, 1_700_009_000).is_ok());
    assert!(orch.touch_preset_usage(uid1, 1_700_009_500).is_ok());
    assert_eq!(orch.favorites().recent_uids(), &[uid1, uid2]);

    let mut q_fav = PresetQuery::default();
    q_fav.favorites_only = true;
    q_fav.required_tags.insert("synthwave".to_string());
    let res_fav = match orch.query_presets(&q_fav) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "查询收藏夹失败: {}", e);
            return;
        }
    };
    assert_eq!(res_fav.total_matched, 1);
    assert_eq!(res_fav.hits[0].uid, uid1);
    assert!(res_fav.hits[0].is_favorite);

    let mut q_xml = PresetQuery::default();
    q_xml.required_tags.insert("ambient".to_string());
    q_xml.required_characters.insert(SoundCharacter::Evolving);
    q_xml.excluded_tags.insert("synthwave".to_string());
    q_xml.collection_id = Some("live_set".to_string());
    let res_xml = match orch.query_presets(&q_xml) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "查询 XML 增强元数据失败: {}", e);
            return;
        }
    };
    assert_eq!(res_xml.total_matched, 1);
    assert_eq!(res_xml.hits[0].uid, uid2);
    assert_eq!(
        res_xml
            .facets
            .by_category
            .get(&InstrumentCategory::SynthPad),
        Some(&1)
    );

    assert_eq!(orch.add_preset_tag(uid2, "FilmScore"), Ok(true));
    assert_eq!(orch.remove_preset_tag(uid2, "drone"), Ok(true));
    assert!(orch.audit_all().is_ok());
}

#[test]
fn factory_readonly_shadow_override_and_revert_lifecycle() {
    let mut orch = match PresetLibraryOrchestrator::new(
        ParserPolicy::default(),
        ConflictResolutionPolicy::UserShadowsFactory,
    ) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "初始化编排器失败: {}", e);
            return;
        }
    };

    let factory_fxp = make_regular_fxp(*b"DX70", 100, "Electric Piano 1", vec![0.1, 0.9]);
    let factory_bytes = match factory_fxp.encode() {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "编码工厂音色失败: {}", e);
            return;
        }
    };
    let factory_meta = base_meta(
        "Electric Piano 1",
        "ROM1A",
        PresetLibraryOrigin::Factory,
        InstrumentCategory::Keys,
        &["FM", "Classic"],
        1_700_000_000,
    );
    let f_sum = match orch.ingest_container_bytes(&factory_bytes, "FM70", factory_meta) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "导入工厂音色失败: {}", e);
            return;
        }
    };
    let factory_uid = f_sum.imported_uids[0];

    let delete_err = orch.delete_user_preset(factory_uid);
    assert!(matches!(
        delete_err,
        Err(PresetSpecError::FactoryPresetReadOnly { .. })
    ));
    if let Err(e) = delete_err {
        assert_chinese_error(&e);
    }

    let user_fxp = make_regular_fxp(*b"DX70", 100, "Electric Piano 1", vec![0.2, 0.85]);
    let user_bytes = match user_fxp.encode() {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "编码用户覆盖音色失败: {}", e);
            return;
        }
    };
    let user_meta = base_meta(
        "Electric Piano 1",
        "ROM1A",
        PresetLibraryOrigin::User,
        InstrumentCategory::Keys,
        &["FM", "Custom"],
        1_700_001_000,
    );
    let u_sum = match orch.ingest_container_bytes(&user_bytes, "FM70", user_meta) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "导入用户覆盖副本失败: {}", e);
            return;
        }
    };
    let user_uid = u_sum.imported_uids[0];
    assert_eq!(u_sum.conflicts.len(), 1);
    assert_eq!(
        u_sum.conflicts[0].kind,
        ConflictKind::FactoryReadOnlyProtection
    );
    assert_eq!(
        u_sum.conflicts[0].action,
        ConflictActionTaken::CreatedUserShadowOverride
    );

    let default_q = PresetQuery::default();
    let visible = match orch.query_presets(&default_q) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "默认查询失败: {}", e);
            return;
        }
    };
    assert_eq!(visible.total_matched, 1);
    assert_eq!(visible.hits[0].uid, user_uid);
    assert_eq!(visible.hits[0].origin, PresetLibraryOrigin::User);

    let mut include_shadowed = PresetQuery::default();
    include_shadowed.include_shadowed_factory = true;
    let all_res = match orch.query_presets(&include_shadowed) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "包含被遮蔽工厂音色查询失败: {}", e);
            return;
        }
    };
    assert_eq!(all_res.total_matched, 2);

    let restored_uid = match orch.revert_user_shadow_to_factory(user_uid) {
        Ok(uid) => uid,
        Err(e) => {
            assert!(false, "回退至工厂原版失败: {}", e);
            return;
        }
    };
    assert_eq!(restored_uid, factory_uid);

    let after_revert = match orch.query_presets(&PresetQuery::default()) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "回退后查询失败: {}", e);
            return;
        }
    };
    assert_eq!(after_revert.total_matched, 1);
    assert_eq!(after_revert.hits[0].uid, factory_uid);
    assert_eq!(after_revert.hits[0].origin, PresetLibraryOrigin::Factory);
    assert!(orch.audit_all().is_ok());
}

#[test]
fn conflict_policies_auto_rename_dedup_timestamp_and_fxb_unpack() {
    let mut orch = match PresetLibraryOrchestrator::new(
        ParserPolicy::default(),
        ConflictResolutionPolicy::AutoRenameWithSuffix,
    ) {
        Ok(o) => o,
        Err(e) => {
            assert!(false, "初始化失败: {}", e);
            return;
        }
    };

    let p1 = make_regular_fxp(*b"SUBB", 100, "Sub Punch", vec![0.5, 0.5]);
    let p2 = make_regular_fxp(*b"SUBB", 100, "Sub Punch", vec![0.6, 0.4]);
    let bank = FxbContainer {
        version: 1,
        fx_id: *b"SUBB",
        fx_version: 100,
        num_programs: 2,
        current_program: 0,
        payload: FxbPayload::RegularPrograms(vec![p1.clone(), p2]),
        content_hash: 0,
    };
    let bank_bytes = match bank.encode() {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "编码 FXB 失败: {}", e);
            return;
        }
    };
    let bank_meta = base_meta(
        "Bass Pack",
        "LowEnd",
        PresetLibraryOrigin::User,
        InstrumentCategory::Bass,
        &["808", "Sub"],
        1_700_005_000,
    );
    let sum = match orch.ingest_container_bytes(&bank_bytes, "SubEngine", bank_meta) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "拆包导入 FXB 失败: {}", e);
            return;
        }
    };
    assert_eq!(sum.imported_uids.len(), 2);
    assert_eq!(sum.conflicts.len(), 1);
    assert_eq!(
        sum.conflicts[0].action,
        ConflictActionTaken::RenamedWithNumericSuffix
    );
    let second_rec = orch.index().get(sum.imported_uids[1]);
    assert_eq!(
        second_rec.map(|r| r.display_name.as_str()),
        Some("Sub Punch (2)")
    );

    orch.set_conflict_policy(ConflictResolutionPolicy::DeduplicateByContentHash);
    let p1_bytes = match p1.encode() {
        Ok(b) => b,
        Err(e) => {
            assert!(false, "编码单音色失败: {}", e);
            return;
        }
    };
    let dup_meta = base_meta(
        "Sub Punch Copy",
        "OtherBank",
        PresetLibraryOrigin::User,
        InstrumentCategory::Bass,
        &["Copy"],
        1_700_006_000,
    );
    let dup_sum = match orch.ingest_container_bytes(&p1_bytes, "SubEngine", dup_meta) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "内容哈希去重导入失败: {}", e);
            return;
        }
    };
    assert_eq!(dup_sum.imported_uids[0], sum.imported_uids[0]);
    assert_eq!(
        dup_sum.conflicts[0].action,
        ConflictActionTaken::DeduplicatedExisting
    );

    orch.set_conflict_policy(ConflictResolutionPolicy::KeepNewestByTimestamp);
    let older_meta = base_meta(
        "Sub Punch",
        "LowEnd",
        PresetLibraryOrigin::User,
        InstrumentCategory::Bass,
        &["Older"],
        1_700_000_001,
    );
    let older_sum = match orch.ingest_container_bytes(&p1_bytes, "SubEngine", older_meta) {
        Ok(s) => s,
        Err(e) => {
            assert!(false, "时间戳保留策略失败: {}", e);
            return;
        }
    };
    assert_eq!(
        older_sum.conflicts[0].action,
        ConflictActionTaken::KeptExistingNewerRecord
    );

    orch.set_conflict_policy(ConflictResolutionPolicy::RejectOnConflict);
    let reject_meta = base_meta(
        "Sub Punch",
        "LowEnd",
        PresetLibraryOrigin::User,
        InstrumentCategory::Bass,
        &["Reject"],
        1_700_009_999,
    );
    let reject_err = orch.ingest_container_bytes(&p1_bytes, "SubEngine", reject_meta);
    assert!(matches!(
        reject_err,
        Err(PresetSpecError::PresetConflictRejected { .. })
    ));
    if let Err(e) = reject_err {
        assert_chinese_error(&e);
    }

    let mut sort_q = PresetQuery::default();
    sort_q.sort_order = PresetSortOrder::NameAsc;
    let sorted = match orch.query_presets(&sort_q) {
        Ok(r) => r,
        Err(e) => {
            assert!(false, "排序查询失败: {}", e);
            return;
        }
    };
    assert_eq!(sorted.total_matched, 2);
    assert_eq!(sorted.hits[0].display_name, "Sub Punch");
    assert_eq!(sorted.hits[1].display_name, "Sub Punch (2)");
    assert!(orch.audit_all().is_ok());
}
