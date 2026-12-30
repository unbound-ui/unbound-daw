use crate::intercom_matrix_routing_model::{
    CrosspointMode, INTERCOM_MATRIX_SCHEMA_KEY, INTERCOM_MATRIX_SCHEMA_VERSION,
    IntercomEndpointKind, IntercomMatrixError, IntercomMatrixPlan, IntercomPort, KeyLatchMode,
    KeypanelAssignment, MAX_INTERCOM_PORTS, MAX_PARTYLINE_GROUPS, MatrixCrosspoint, PartylineGroup,
    compute_matrix_checksum, deserialize_intercom_matrix, register_intercom_port,
    register_partyline_group, resolve_mix_minus_feeds, serialize_intercom_matrix, set_crosspoint,
    validate_intercom_matrix,
};
use std::collections::{BTreeMap, BTreeSet};

fn empty_plan(title: &str) -> IntercomMatrixPlan {
    let mut plan = IntercomMatrixPlan {
        schema_version: INTERCOM_MATRIX_SCHEMA_VERSION,
        production_title: title.to_string(),
        ports: BTreeMap::new(),
        partylines: BTreeMap::new(),
        keypanels: BTreeMap::new(),
        crosspoints: BTreeMap::new(),
        checksum_fnv1a_64: 0,
    };
    plan.checksum_fnv1a_64 = compute_matrix_checksum(&plan);
    plan
}

fn make_port(id: &str, room: &str, kind: IntercomEndpointKind, mix_minus: bool) -> IntercomPort {
    IntercomPort {
        port_id: id.to_string(),
        room_name: room.to_string(),
        operator_label: format!("操作员-{id}"),
        kind,
        mix_minus_enabled: mix_minus,
        speaker_dim_db_x10: -120,
        online: true,
    }
}

#[test]
fn mix_minus_feed_excludes_self_and_expands_partyline() -> Result<(), IntercomMatrixError> {
    let mut plan = empty_plan("主演播室多房间对讲");
    assert_eq!(
        INTERCOM_MATRIX_SCHEMA_KEY,
        "intercom_matrix_routing_model_v1"
    );

    for idx in 0..16 {
        let port_id = format!("P{idx:02}");
        let kind = match idx % 7 {
            0 => IntercomEndpointKind::DirectorKeypanel,
            1 => IntercomEndpointKind::AudioEngineerKeypanel,
            2 => IntercomEndpointKind::StageManagerBeltpack,
            3 => IntercomEndpointKind::CameraOperatorHeadset,
            4 => IntercomEndpointKind::StudioFloorSpeaker,
            5 => IntercomEndpointKind::RemoteGuestCodec,
            _ => IntercomEndpointKind::ProgramFeedInput,
        };
        let mix_minus = idx % 2 == 0;
        register_intercom_port(
            &mut plan,
            make_port(&port_id, &format!("房间{}", idx / 4 + 1), kind, mix_minus),
        )?;
    }

    for group_idx in 0..4 {
        let mut members = BTreeSet::new();
        for offset in 0..4 {
            members.insert(format!("P{:02}", group_idx * 4 + offset));
        }
        register_partyline_group(
            &mut plan,
            PartylineGroup {
                group_id: format!("PL{group_idx}"),
                display_name: format!("群呼总线{group_idx}"),
                member_port_ids: members,
                allow_self_listen: group_idx == 1,
            },
        )?;
    }

    plan.keypanels.insert(
        "P00".to_string(),
        vec![KeypanelAssignment {
            key_index: 1,
            target_id: "PL0".to_string(),
            is_partyline_target: true,
            latch_mode: KeyLatchMode::Latching,
            talk_active: true,
            listen_active: true,
        }],
    );

    set_crosspoint(
        &mut plan,
        MatrixCrosspoint {
            source_port_id: "P01".to_string(),
            dest_port_id: "P00".to_string(),
            mode: CrosspointMode::ForceInterrupt,
            gain_db_x10: -30,
            dim_on_local_talk: true,
        },
    )?;

    let err = set_crosspoint(
        &mut plan,
        MatrixCrosspoint {
            source_port_id: "P00".to_string(),
            dest_port_id: "P00".to_string(),
            mode: CrosspointMode::TalkAndListen,
            gain_db_x10: 0,
            dim_on_local_talk: false,
        },
    );
    assert_eq!(
        err,
        Err(IntercomMatrixError::SelfLoopForbidden {
            port_id: "P00".to_string()
        })
    );

    let feeds = resolve_mix_minus_feeds(&plan)?;
    assert_eq!(feeds.len(), 16);

    for idx in 0..16 {
        let port_id = format!("P{idx:02}");
        let feed = feeds.get(&port_id);
        assert!(feed.is_some());
        if let Some(bus_feed) = feed {
            if idx % 2 == 0 {
                assert!(!bus_feed.contributor_gains_db_x10.contains_key(&port_id));
                assert!(bus_feed.excluded_self_feed);
            }
            let group_idx = idx / 4;
            for offset in 0..4 {
                let peer = format!("P{:02}", group_idx * 4 + offset);
                if peer != port_id {
                    assert!(bus_feed.contributor_gains_db_x10.contains_key(&peer));
                }
            }
        }
    }

    if let Some(p00_feed) = feeds.get("P00") {
        assert_eq!(p00_feed.contributor_gains_db_x10.get("P01"), Some(&-30));
    }

    validate_intercom_matrix(&plan)?;
    Ok(())
}

#[test]
fn matrix_capacity_bounds_and_gain_validation() -> Result<(), IntercomMatrixError> {
    let mut plan = empty_plan("容量边界校验");

    for idx in 0..MAX_INTERCOM_PORTS {
        register_intercom_port(
            &mut plan,
            make_port(
                &format!("PORT_{idx:02}"),
                "演播厅",
                IntercomEndpointKind::CameraOperatorHeadset,
                true,
            ),
        )?;
    }

    let dup_err = register_intercom_port(
        &mut plan,
        make_port(
            "PORT_00",
            "演播厅",
            IntercomEndpointKind::DirectorKeypanel,
            true,
        ),
    );
    assert_eq!(
        dup_err,
        Err(IntercomMatrixError::DuplicatePort {
            port_id: "PORT_00".to_string()
        })
    );

    let limit_err = register_intercom_port(
        &mut plan,
        make_port(
            "PORT_64",
            "演播厅",
            IntercomEndpointKind::DirectorKeypanel,
            true,
        ),
    );
    assert_eq!(
        limit_err,
        Err(IntercomMatrixError::PortLimitExceeded {
            limit: MAX_INTERCOM_PORTS
        })
    );

    for group_idx in 0..MAX_PARTYLINE_GROUPS {
        let mut members = BTreeSet::new();
        members.insert("PORT_00".to_string());
        register_partyline_group(
            &mut plan,
            PartylineGroup {
                group_id: format!("GRP_{group_idx:02}"),
                display_name: format!("群组{group_idx}"),
                member_port_ids: members,
                allow_self_listen: false,
            },
        )?;
    }

    let group_limit_err = register_partyline_group(
        &mut plan,
        PartylineGroup {
            group_id: "GRP_16".to_string(),
            display_name: "超限群组".to_string(),
            member_port_ids: BTreeSet::new(),
            allow_self_listen: false,
        },
    );
    assert_eq!(
        group_limit_err,
        Err(IntercomMatrixError::PartylineLimitExceeded {
            limit: MAX_PARTYLINE_GROUPS
        })
    );

    for bad_gain in [-961i16, -2000, 121, 500] {
        let gain_err = set_crosspoint(
            &mut plan,
            MatrixCrosspoint {
                source_port_id: "PORT_00".to_string(),
                dest_port_id: "PORT_01".to_string(),
                mode: CrosspointMode::TalkAndListen,
                gain_db_x10: bad_gain,
                dim_on_local_talk: false,
            },
        );
        assert_eq!(
            gain_err,
            Err(IntercomMatrixError::GainOutOfRange {
                gain_db_x10: bad_gain
            })
        );
    }

    Ok(())
}

#[test]
fn matrix_canonical_json_and_checksum_roundtrip() -> Result<(), IntercomMatrixError> {
    let mut plan = empty_plan("转播车晚会通信");
    register_intercom_port(
        &mut plan,
        make_port(
            "DIR",
            "导播间",
            IntercomEndpointKind::DirectorKeypanel,
            true,
        ),
    )?;
    register_intercom_port(
        &mut plan,
        make_port(
            "CAM1",
            "主舞台",
            IntercomEndpointKind::CameraOperatorHeadset,
            true,
        ),
    )?;
    set_crosspoint(
        &mut plan,
        MatrixCrosspoint {
            source_port_id: "DIR".to_string(),
            dest_port_id: "CAM1".to_string(),
            mode: CrosspointMode::TalkOnly,
            gain_db_x10: 0,
            dim_on_local_talk: true,
        },
    )?;

    let first_json = serialize_intercom_matrix(&plan)?;
    let second_json = serialize_intercom_matrix(&plan)?;
    assert_eq!(first_json, second_json);

    let restored = deserialize_intercom_matrix(&first_json)?;
    assert_eq!(
        restored.checksum_fnv1a_64,
        compute_matrix_checksum(&restored)
    );
    assert_eq!(restored, plan);

    let tampered = first_json.replacen("转播车晚会通信", "转播车晚会通迅", 1);
    assert_ne!(tampered, first_json);
    let tamper_err = deserialize_intercom_matrix(&tampered);
    assert!(matches!(
        tamper_err,
        Err(IntercomMatrixError::ChecksumMismatch { .. })
    ));

    let corrupt_err = deserialize_intercom_matrix("{bad_json");
    assert!(matches!(
        corrupt_err,
        Err(IntercomMatrixError::DeserializeFailed { .. })
    ));

    Ok(())
}

#[test]
fn source_hygiene_guard() {
    let slash_slash = format!("{}{}", '/', '/');
    let block_open = format!("{}{}", '/', '*');
    let block_close = format!("{}{}", '*', '/');
    let unsafe_kw = format!("un{} ", "safe");
    let extern_kw = format!("ex{} ", "tern");
    let hash_map = format!("Hash{}", "Map");
    let hash_set = format!("Hash{}", "Set");
    let unwrap_call = format!(".un{}()", "wrap");
    let expect_call = format!(".ex{}(", "pect");
    let panic_macro = format!("pa{}!(", "nic");

    let sources = [
        ("mod.rs", include_str!("mod.rs")),
        ("types.rs", include_str!("types.rs")),
        ("matrix.rs", include_str!("matrix.rs")),
        ("serialize.rs", include_str!("serialize.rs")),
        ("tests.rs", include_str!("tests.rs")),
    ];

    for (name, content) in sources {
        assert!(!content.contains(&slash_slash), "{name} 含有单行注释");
        assert!(!content.contains(&block_open), "{name} 含有块注释起始符");
        assert!(!content.contains(&block_close), "{name} 含有块注释结束符");
        assert!(!content.contains(&unsafe_kw), "{name} 含有禁止关键字");
        assert!(!content.contains(&extern_kw), "{name} 含有外部链接关键字");
        assert!(!content.contains(&hash_map), "{name} 含有非确定性集合");
        assert!(!content.contains(&hash_set), "{name} 含有非确定性集合");
        assert!(!content.contains(&unwrap_call), "{name} 含有不安全解包");
        assert!(!content.contains(&expect_call), "{name} 含有不安全断言解包");
        assert!(!content.contains(&panic_macro), "{name} 含有显式崩溃宏");
    }
}
