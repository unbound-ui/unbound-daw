use std::collections::BTreeMap;

use super::{
    ClapStateContextType, RollbackPolicy, StateContextError, StateContextManager, StateEntry,
    StateSchemaVersion, StateScope, StateSnapshot,
};

fn build_full_project_entries(version: StateSchemaVersion) -> BTreeMap<String, StateEntry> {
    let mut map = BTreeMap::new();
    let specs = [
        ("param.gain", StateScope::MusicalParam, b"0.75".to_vec()),
        ("mod.lfo1", StateScope::ModulationMatrix, b"sine".to_vec()),
        (
            "rt.voice_cache",
            StateScope::InstanceRuntime,
            b"warm".to_vec(),
        ),
        (
            "proj.track_bus",
            StateScope::ProjectBinding,
            b"bus-3".to_vec(),
        ),
        (
            "sess.token",
            StateScope::SessionUniqueToken,
            b"tok-99".to_vec(),
        ),
        ("ui.panel", StateScope::UiLayout, b"compact".to_vec()),
    ];
    for (key, scope, payload) in specs {
        let entry = StateEntry {
            key: key.to_string(),
            scope,
            payload,
            version,
        };
        map.insert(key.to_string(), entry);
    }
    map
}

#[test]
fn context_code_round_trip_and_invalid_code() {
    assert_eq!(
        ClapStateContextType::from_clap_code(1),
        Ok(ClapStateContextType::ForProject)
    );
    assert_eq!(
        ClapStateContextType::from_clap_code(2),
        Ok(ClapStateContextType::ForPreset)
    );
    assert_eq!(
        ClapStateContextType::from_clap_code(3),
        Ok(ClapStateContextType::ForDuplicate)
    );
    let err = ClapStateContextType::from_clap_code(99);
    assert_eq!(err, Err(StateContextError::InvalidContextCode(99)));
    if let Err(e) = err {
        assert!(e.to_string().contains("无效的 CLAP 状态上下文编码"));
    }
}

#[test]
fn isolation_matrix_enforces_three_context_boundaries() {
    let v1 = StateSchemaVersion::new(1, 0, 0);
    let manager = StateContextManager::new(v1, RollbackPolicy::default());
    let matrix = manager.isolation_matrix();
    assert_eq!(matrix.len(), 3);
    assert_eq!(
        matrix
            .get(&ClapStateContextType::ForProject)
            .map(|s| s.len()),
        Some(6)
    );
    assert_eq!(
        matrix
            .get(&ClapStateContextType::ForPreset)
            .map(|s| s.len()),
        Some(2)
    );
    assert_eq!(
        matrix
            .get(&ClapStateContextType::ForDuplicate)
            .map(|s| s.len()),
        Some(4)
    );
}

#[test]
fn preset_save_rejects_project_and_runtime_scopes() {
    let v1 = StateSchemaVersion::new(1, 0, 0);
    let mut manager = StateContextManager::new(v1, RollbackPolicy::default());
    let entries = build_full_project_entries(v1);
    let result = manager.save_for_context(ClapStateContextType::ForPreset, entries);
    assert!(matches!(
        result,
        Err(StateContextError::ScopeForbiddenForContext {
            context: ClapStateContextType::ForPreset,
            ..
        })
    ));
}

#[test]
fn project_with_isolation_strips_forbidden_scopes_for_preset_and_duplicate() {
    let v1 = StateSchemaVersion::new(1, 2, 0);
    let mut manager = StateContextManager::new(v1, RollbackPolicy::default());
    let entries = build_full_project_entries(v1);
    let saved = manager.save_for_context(ClapStateContextType::ForProject, entries);
    assert!(saved.is_ok());
    let Ok((_, project_snap)) = saved else {
        return;
    };

    let preset_res = manager.project_with_isolation(&project_snap, ClapStateContextType::ForPreset);
    assert!(preset_res.is_ok());
    if let Ok((_, preset_snap)) = preset_res {
        assert_eq!(preset_snap.entries.len(), 2);
        assert!(preset_snap.entries.contains_key("param.gain"));
        assert!(preset_snap.entries.contains_key("mod.lfo1"));
        assert!(!preset_snap.entries.contains_key("proj.track_bus"));
        assert!(!preset_snap.entries.contains_key("sess.token"));
        assert!(preset_snap.verify_integrity().is_ok());
    }

    let dup_res = manager.project_with_isolation(&project_snap, ClapStateContextType::ForDuplicate);
    assert!(dup_res.is_ok());
    if let Ok((_, dup_snap)) = dup_res {
        assert_eq!(dup_snap.entries.len(), 4);
        assert!(dup_snap.entries.contains_key("rt.voice_cache"));
        assert!(dup_snap.entries.contains_key("ui.panel"));
        assert!(!dup_snap.entries.contains_key("proj.track_bus"));
        assert!(!dup_snap.entries.contains_key("sess.token"));
    }

    assert!(manager.isolated_keys().contains("proj.track_bus"));
    assert!(manager.isolated_keys().contains("sess.token"));
}

#[test]
fn cross_context_load_is_blocked() {
    let v1 = StateSchemaVersion::new(1, 0, 0);
    let mut manager = StateContextManager::new(v1, RollbackPolicy::default());
    let mut entries = BTreeMap::new();
    entries.insert(
        "param.cutoff".to_string(),
        StateEntry {
            key: "param.cutoff".to_string(),
            scope: StateScope::MusicalParam,
            payload: b"1200".to_vec(),
            version: v1,
        },
    );
    let saved = manager.save_for_context(ClapStateContextType::ForPreset, entries);
    assert!(saved.is_ok());
    let Ok((_, preset_snap)) = saved else {
        return;
    };

    let loaded = manager.load_for_context(&preset_snap, ClapStateContextType::ForProject);
    assert!(matches!(
        loaded,
        Err(StateContextError::CrossContextIsolationViolation {
            source: ClapStateContextType::ForPreset,
            target: ClapStateContextType::ForProject,
            ..
        })
    ));
}

#[test]
fn envelope_encode_decode_round_trip_and_tamper_detection() {
    let v1 = StateSchemaVersion::new(1, 1, 3);
    let mut manager = StateContextManager::new(v1, RollbackPolicy::default());
    let entries = build_full_project_entries(v1);
    let saved = manager.save_for_context(ClapStateContextType::ForProject, entries);
    assert!(saved.is_ok());
    let Ok((_, snap)) = saved else {
        return;
    };

    let encoded = snap.encode();
    assert!(encoded.is_ok());
    let Ok(mut bytes) = encoded else {
        return;
    };

    let decoded = StateSnapshot::decode(&bytes);
    assert_eq!(decoded, Ok(snap));

    let last_idx = bytes.len().saturating_sub(1);
    bytes[last_idx] ^= 0x0f;
    let tampered = StateSnapshot::decode(&bytes);
    assert!(matches!(
        tampered,
        Err(StateContextError::ChecksumMismatch { .. })
    ));

    let truncated = StateSnapshot::decode(&bytes[..3]);
    assert!(matches!(
        truncated,
        Err(StateContextError::CorruptEnvelope(_))
    ));
}

#[test]
fn version_rollback_respects_policy_and_retention() {
    let v10 = StateSchemaVersion::new(1, 0, 0);
    let v11 = StateSchemaVersion::new(1, 1, 0);
    let v20 = StateSchemaVersion::new(2, 0, 0);
    let policy = RollbackPolicy {
        allow_minor_downgrade: true,
        allow_major_rollback: false,
        max_retained_revisions: 2,
    };
    let mut manager = StateContextManager::new(v10, policy);

    let mut e1 = BTreeMap::new();
    e1.insert(
        "param.a".to_string(),
        StateEntry {
            key: "param.a".to_string(),
            scope: StateScope::MusicalParam,
            payload: b"1".to_vec(),
            version: v10,
        },
    );
    let r1 = manager.save_for_context(ClapStateContextType::ForProject, e1);
    assert!(r1.is_ok());
    let Ok((rev1, _)) = r1 else {
        return;
    };

    manager.set_host_version(v11);
    let mut e2 = BTreeMap::new();
    e2.insert(
        "param.a".to_string(),
        StateEntry {
            key: "param.a".to_string(),
            scope: StateScope::MusicalParam,
            payload: b"2".to_vec(),
            version: v11,
        },
    );
    let r2 = manager.save_for_context(ClapStateContextType::ForProject, e2);
    assert!(r2.is_ok());

    let rb = manager.rollback_to_revision(rev1);
    assert!(rb.is_ok());
    assert_eq!(manager.host_version(), v10);

    manager.set_host_version(v20);
    let mut e3 = BTreeMap::new();
    e3.insert(
        "param.a".to_string(),
        StateEntry {
            key: "param.a".to_string(),
            scope: StateScope::MusicalParam,
            payload: b"3".to_vec(),
            version: v20,
        },
    );
    let r3 = manager.save_for_context(ClapStateContextType::ForProject, e3);
    assert!(r3.is_ok());
    assert_eq!(manager.revision_count(), 2);

    let major_rb = manager.rollback_to_version(v11);
    assert!(matches!(
        major_rb,
        Err(StateContextError::RollbackVersionRejected {
            current,
            target
        }) if current == v20 && target == v11
    ));

    let missing_rb = manager.rollback_to_revision(rev1);
    assert_eq!(
        missing_rb,
        Err(StateContextError::RollbackRevisionNotFound(rev1))
    );
}
