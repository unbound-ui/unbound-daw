use std::collections::BTreeSet;
use std::fs;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::keymap_matrix::{
    ConflictKind, ConflictResolutionStrategy, ConflictSeverity, DeltaOverrideAction,
    KEYMAP_MATRIX_SCHEMA_VERSION, KeymapMatrix, KeymapMatrixError, KeymapMatrixPatchDocument,
    MatrixCommandId, MatrixKeyChord, MatrixKeyCode, MatrixLoadStatus, MatrixModifiers,
    MatrixPresetId, MatrixScope, ReservedKeyKind, build_patch_document,
    check_reserved_accessibility_key, compute_patch_checksum, decode_matrix_patch_json_strict,
    decode_matrix_patch_json_with_fallback, encode_matrix_patch_json,
    load_matrix_file_with_fallback, save_matrix_atomic,
};

#[test]
fn all_four_presets_are_zero_conflict_and_zero_reserved_violations() {
    for preset in MatrixPresetId::ALL {
        let matrix = KeymapMatrix::from_preset(preset);
        let report = matrix.audit_matrix();
        assert!(
            report.same_scope_conflicts.is_empty(),
            "preset {preset:?} has same-scope conflicts: {:?}",
            report.same_scope_conflicts
        );
        assert!(
            report.reserved_key_violations.is_empty(),
            "preset {preset:?} has reserved key violations: {:?}",
            report.reserved_key_violations
        );
        assert!(
            report.shadowing_findings.is_empty(),
            "preset {preset:?} has shadowing findings: {:?}",
            report.shadowing_findings
        );
        assert!(report.is_clean());
        assert!(report.is_zero_blocking());

        let covered_scopes: BTreeSet<MatrixScope> = matrix
            .effective_bindings()
            .values()
            .map(|entry| entry.scope)
            .collect();
        for scope in MatrixScope::ALL {
            assert!(
                covered_scopes.contains(&scope),
                "preset {preset:?} missing scope {scope:?}"
            );
        }
    }
}

#[test]
fn preset_signatures_match_daw_conventions_without_bare_tab_or_f6() {
    let ableton = KeymapMatrix::from_preset(MatrixPresetId::AbletonStyle);
    assert_eq!(
        ableton
            .binding_for(MatrixCommandId::ToggleMixerSendView)
            .and_then(|e| e.chord),
        Some(MatrixKeyChord::new(
            MatrixKeyCode::Tab,
            MatrixModifiers::PRIMARY
        ))
    );
    assert_eq!(
        ableton
            .binding_for(MatrixCommandId::MuteSelectedClip)
            .and_then(|e| e.chord),
        Some(MatrixKeyChord::bare(MatrixKeyCode::Digit0))
    );
    assert_eq!(
        ableton
            .binding_for(MatrixCommandId::DuplicateSelection)
            .and_then(|e| e.chord),
        Some(MatrixKeyChord::new(
            MatrixKeyCode::KeyD,
            MatrixModifiers::PRIMARY
        ))
    );
    assert_eq!(
        ableton
            .binding_for(MatrixCommandId::SplitAtPlayhead)
            .and_then(|e| e.chord),
        Some(MatrixKeyChord::new(
            MatrixKeyCode::KeyE,
            MatrixModifiers::PRIMARY
        ))
    );

    let logic = KeymapMatrix::from_preset(MatrixPresetId::LogicStyle);
    assert_eq!(
        logic
            .binding_for(MatrixCommandId::ToggleLoop)
            .and_then(|e| e.chord),
        Some(MatrixKeyChord::bare(MatrixKeyCode::KeyC))
    );
    assert_eq!(
        logic
            .binding_for(MatrixCommandId::ToggleRecord)
            .and_then(|e| e.chord),
        Some(MatrixKeyChord::bare(MatrixKeyCode::KeyR))
    );
    assert_eq!(
        logic
            .binding_for(MatrixCommandId::ToggleAutomationOverlay)
            .and_then(|e| e.chord),
        Some(MatrixKeyChord::bare(MatrixKeyCode::KeyA))
    );
    assert_eq!(
        logic
            .binding_for(MatrixCommandId::ToggleToolSelector)
            .and_then(|e| e.chord),
        Some(MatrixKeyChord::bare(MatrixKeyCode::KeyT))
    );
    assert_eq!(
        logic
            .binding_for(MatrixCommandId::ReturnToZero)
            .and_then(|e| e.chord),
        Some(MatrixKeyChord::bare(MatrixKeyCode::NumpadEnter))
    );

    let pro_tools = KeymapMatrix::from_preset(MatrixPresetId::ProToolsStyle);
    assert_eq!(
        pro_tools
            .binding_for(MatrixCommandId::ToggleAutomationOverlay)
            .and_then(|e| e.chord),
        Some(MatrixKeyChord::new(
            MatrixKeyCode::KeyA,
            MatrixModifiers::ALT
        ))
    );
    assert_eq!(
        pro_tools
            .binding_for(MatrixCommandId::ToggleAutomationLaneVisibility)
            .and_then(|e| e.chord),
        Some(MatrixKeyChord::new(
            MatrixKeyCode::KeyV,
            MatrixModifiers::PRIMARY_ALT
        ))
    );
    assert_eq!(
        pro_tools
            .binding_for(MatrixCommandId::ToggleRecord)
            .and_then(|e| e.chord),
        Some(MatrixKeyChord::bare(MatrixKeyCode::Numpad3))
    );
    assert_eq!(
        pro_tools
            .binding_for(MatrixCommandId::SplitAtPlayhead)
            .and_then(|e| e.chord),
        Some(MatrixKeyChord::bare(MatrixKeyCode::KeyB))
    );
}

#[test]
fn reserved_accessibility_keys_are_enforced_strictly() {
    let mut matrix = KeymapMatrix::from_preset(MatrixPresetId::Standard);
    let reserved_chords = [
        (
            MatrixKeyChord::bare(MatrixKeyCode::Tab),
            ReservedKeyKind::FocusTraverseForward,
        ),
        (
            MatrixKeyChord::new(MatrixKeyCode::Tab, MatrixModifiers::SHIFT),
            ReservedKeyKind::FocusTraverseBackward,
        ),
        (
            MatrixKeyChord::bare(MatrixKeyCode::F6),
            ReservedKeyKind::RegionJumpForward,
        ),
        (
            MatrixKeyChord::new(MatrixKeyCode::F6, MatrixModifiers::SHIFT),
            ReservedKeyKind::RegionJumpBackward,
        ),
        (
            MatrixKeyChord::bare(MatrixKeyCode::Escape),
            ReservedKeyKind::ModalEscape,
        ),
    ];

    for (chord, expected_kind) in reserved_chords {
        assert_eq!(
            check_reserved_accessibility_key(
                MatrixScope::Timeline,
                MatrixCommandId::SplitAtPlayhead,
                chord
            ),
            Some(expected_kind)
        );

        let strategies = [
            None,
            Some(ConflictResolutionStrategy::Replace),
            Some(ConflictResolutionStrategy::Swap),
            Some(ConflictResolutionStrategy::CoexistScoped),
            Some(ConflictResolutionStrategy::RejectReserved),
        ];
        for strategy in strategies {
            let result = matrix.rebind(
                MatrixCommandId::SplitAtPlayhead,
                MatrixScope::Timeline,
                chord,
                strategy,
            );
            assert!(
                matches!(result, Err(KeymapMatrixError::ReservedKeyBlocked { .. })),
                "expected ReservedKeyBlocked for {chord} with strategy {strategy:?}, got {result:?}"
            );
        }
    }

    assert_eq!(
        check_reserved_accessibility_key(
            MatrixScope::Modal,
            MatrixCommandId::DismissModalDialog,
            MatrixKeyChord::bare(MatrixKeyCode::Escape)
        ),
        None
    );
    assert_eq!(
        check_reserved_accessibility_key(
            MatrixScope::Mixer,
            MatrixCommandId::ToggleMixerSendView,
            MatrixKeyChord::new(MatrixKeyCode::Tab, MatrixModifiers::PRIMARY)
        ),
        None
    );
}

#[test]
fn conflict_resolution_strategies_work_deterministically() {
    let mut matrix = KeymapMatrix::from_preset(MatrixPresetId::Standard);
    let chord_a = MatrixKeyChord::bare(MatrixKeyCode::KeyA);
    let chord_s = MatrixKeyChord::bare(MatrixKeyCode::KeyS);

    let no_strategy = matrix.rebind(
        MatrixCommandId::SplitAtPlayhead,
        MatrixScope::Timeline,
        chord_a,
        None,
    );
    assert!(matches!(
        no_strategy,
        Err(KeymapMatrixError::ConflictRequiresResolution { .. })
    ));

    let coexist_rejected = matrix.rebind(
        MatrixCommandId::SplitAtPlayhead,
        MatrixScope::Timeline,
        chord_a,
        Some(ConflictResolutionStrategy::CoexistScoped),
    );
    assert!(matches!(
        coexist_rejected,
        Err(KeymapMatrixError::CoexistNotApplicable { .. })
    ));

    let swap_outcome = matrix.rebind(
        MatrixCommandId::SplitAtPlayhead,
        MatrixScope::Timeline,
        chord_a,
        Some(ConflictResolutionStrategy::Swap),
    );
    assert!(swap_outcome.is_ok());
    assert_eq!(
        matrix
            .binding_for(MatrixCommandId::SplitAtPlayhead)
            .and_then(|e| e.chord),
        Some(chord_a)
    );
    assert_eq!(
        matrix
            .binding_for(MatrixCommandId::ToggleAutomationOverlay)
            .and_then(|e| e.chord),
        Some(chord_s)
    );

    let chord_g = MatrixKeyChord::bare(MatrixKeyCode::KeyG);
    let replace_outcome = matrix.rebind(
        MatrixCommandId::SplitAtPlayhead,
        MatrixScope::Timeline,
        chord_g,
        Some(ConflictResolutionStrategy::Replace),
    );
    assert!(replace_outcome.is_ok());
    assert_eq!(
        matrix
            .binding_for(MatrixCommandId::SplitAtPlayhead)
            .and_then(|e| e.chord),
        Some(chord_g)
    );
    assert_eq!(
        matrix
            .binding_for(MatrixCommandId::ToggleSnapGrid)
            .and_then(|e| e.chord),
        None
    );

    let global_undo_chord = MatrixKeyChord::new(MatrixKeyCode::KeyZ, MatrixModifiers::PRIMARY);
    let shadow_conflicts = matrix.detect_conflicts_for(
        MatrixCommandId::QuantizeSelection,
        MatrixScope::Timeline,
        global_undo_chord,
    );
    assert_eq!(shadow_conflicts.len(), 1);
    assert_eq!(shadow_conflicts[0].kind, ConflictKind::GlobalLocalShadowing);
    assert_eq!(shadow_conflicts[0].severity, ConflictSeverity::Warning);

    let coexist_ok = matrix.rebind(
        MatrixCommandId::QuantizeSelection,
        MatrixScope::Timeline,
        global_undo_chord,
        Some(ConflictResolutionStrategy::CoexistScoped),
    );
    assert!(coexist_ok.is_ok());
    assert_eq!(
        matrix.resolve_chord(MatrixScope::Timeline, global_undo_chord),
        Some(MatrixCommandId::QuantizeSelection)
    );
    assert_eq!(
        matrix.resolve_chord(MatrixScope::Mixer, global_undo_chord),
        Some(MatrixCommandId::Undo)
    );
}

#[test]
fn cross_preset_switching_and_override_rollback_behave_correctly() {
    let mut matrix = KeymapMatrix::from_preset(MatrixPresetId::Standard);
    let custom_chord = MatrixKeyChord::new(MatrixKeyCode::F11, MatrixModifiers::ALT);
    let rebind_res = matrix.rebind(
        MatrixCommandId::QuantizeSelection,
        MatrixScope::Timeline,
        custom_chord,
        None,
    );
    assert!(rebind_res.is_ok());
    assert!(matrix.is_customized(MatrixCommandId::QuantizeSelection));

    let conflict_in_pro_tools = MatrixKeyChord::bare(MatrixKeyCode::KeyB);
    let rebind_b = matrix.rebind(
        MatrixCommandId::MuteSelectedClip,
        MatrixScope::Timeline,
        conflict_in_pro_tools,
        None,
    );
    assert!(rebind_b.is_ok());

    let report = matrix.switch_preset(MatrixPresetId::ProToolsStyle, true);
    assert_eq!(report.active_preset, MatrixPresetId::ProToolsStyle);
    assert!(
        report
            .preserved_overrides
            .contains(&MatrixCommandId::QuantizeSelection)
    );
    assert!(
        report
            .dropped_overrides
            .contains(&MatrixCommandId::MuteSelectedClip)
    );
    assert_eq!(
        matrix
            .binding_for(MatrixCommandId::QuantizeSelection)
            .and_then(|e| e.chord),
        Some(custom_chord)
    );
    assert_eq!(
        matrix
            .binding_for(MatrixCommandId::SplitAtPlayhead)
            .and_then(|e| e.chord),
        Some(MatrixKeyChord::bare(MatrixKeyCode::KeyB))
    );

    matrix.reset_command(MatrixCommandId::QuantizeSelection);
    assert!(!matrix.is_customized(MatrixCommandId::QuantizeSelection));
    assert_eq!(
        matrix
            .binding_for(MatrixCommandId::QuantizeSelection)
            .and_then(|e| e.chord),
        Some(MatrixKeyChord::bare(MatrixKeyCode::KeyQ))
    );

    matrix.unbind(MatrixCommandId::ToggleLoop);
    assert!(matrix.is_customized(MatrixCommandId::ToggleLoop));
    assert_eq!(
        matrix
            .binding_for(MatrixCommandId::ToggleLoop)
            .and_then(|e| e.chord),
        None
    );

    matrix.reset_all();
    assert!(matrix.overrides().is_empty());
    assert!(matrix.audit_matrix().is_clean());

    let clean_switch = matrix.switch_preset(MatrixPresetId::LogicStyle, false);
    assert_eq!(clean_switch.active_preset, MatrixPresetId::LogicStyle);
    assert!(clean_switch.preserved_overrides.is_empty());
    assert!(clean_switch.dropped_overrides.is_empty());
}

#[test]
fn serialization_is_deterministic_idempotent_and_safe_on_corruption() {
    let mut matrix_a = KeymapMatrix::from_preset(MatrixPresetId::AbletonStyle);
    let chord_1 = MatrixKeyChord::new(MatrixKeyCode::F11, MatrixModifiers::PRIMARY);
    let chord_2 = MatrixKeyChord::new(MatrixKeyCode::F12, MatrixModifiers::ALT);
    assert!(
        matrix_a
            .rebind(
                MatrixCommandId::QuantizeSelection,
                MatrixScope::Timeline,
                chord_1,
                None
            )
            .is_ok()
    );
    assert!(
        matrix_a
            .rebind(
                MatrixCommandId::TapTempo,
                MatrixScope::Transport,
                chord_2,
                None
            )
            .is_ok()
    );

    let mut matrix_b = KeymapMatrix::from_preset(MatrixPresetId::AbletonStyle);
    assert!(
        matrix_b
            .rebind(
                MatrixCommandId::TapTempo,
                MatrixScope::Transport,
                chord_2,
                None
            )
            .is_ok()
    );
    assert!(
        matrix_b
            .rebind(
                MatrixCommandId::QuantizeSelection,
                MatrixScope::Timeline,
                chord_1,
                None
            )
            .is_ok()
    );

    let json_a = match encode_matrix_patch_json(&matrix_a) {
        Ok(value) => value,
        Err(err) => panic!("encode failed: {err}"),
    };
    let json_b = match encode_matrix_patch_json(&matrix_b) {
        Ok(value) => value,
        Err(err) => panic!("encode failed: {err}"),
    };
    assert_eq!(json_a, json_b);

    let decoded = match decode_matrix_patch_json_strict(&json_a) {
        Ok(value) => value,
        Err(err) => panic!("strict decode failed: {err}"),
    };
    assert_eq!(decoded, matrix_a);

    let reencoded = match encode_matrix_patch_json(&decoded) {
        Ok(value) => value,
        Err(err) => panic!("re-encode failed: {err}"),
    };
    assert_eq!(reencoded, json_a);

    let bad_json = decode_matrix_patch_json_with_fallback("{broken-json");
    assert_eq!(bad_json.status, MatrixLoadStatus::CorruptedFellBack);
    assert_eq!(
        bad_json.matrix,
        KeymapMatrix::from_preset(MatrixPresetId::Standard)
    );
    assert!(bad_json.warning_zh.is_some());

    let mut tampered_doc = match build_patch_document(&matrix_a) {
        Ok(doc) => doc,
        Err(err) => panic!("build doc failed: {err}"),
    };
    tampered_doc.checksum = "0000000000000000".to_string();
    let tampered_raw = match serde_json::to_string(&tampered_doc) {
        Ok(s) => s,
        Err(err) => panic!("serialize tampered doc failed: {err}"),
    };
    assert!(matches!(
        decode_matrix_patch_json_strict(&tampered_raw),
        Err(KeymapMatrixError::ChecksumMismatch { .. })
    ));
    let tampered_fallback = decode_matrix_patch_json_with_fallback(&tampered_raw);
    assert_eq!(
        tampered_fallback.status,
        MatrixLoadStatus::CorruptedFellBack
    );
    assert_eq!(
        tampered_fallback.matrix.active_preset(),
        MatrixPresetId::Standard
    );

    let mut bad_version_doc = match build_patch_document(&matrix_a) {
        Ok(doc) => doc,
        Err(err) => panic!("build doc failed: {err}"),
    };
    bad_version_doc.schema_version = KEYMAP_MATRIX_SCHEMA_VERSION + 99;
    let bad_version_raw = match serde_json::to_string(&bad_version_doc) {
        Ok(s) => s,
        Err(err) => panic!("serialize bad version doc failed: {err}"),
    };
    assert!(matches!(
        decode_matrix_patch_json_strict(&bad_version_raw),
        Err(KeymapMatrixError::UnknownSchemaVersion { .. })
    ));

    let mut reserved_overrides = std::collections::BTreeMap::new();
    reserved_overrides.insert(
        MatrixCommandId::SplitAtPlayhead,
        DeltaOverrideAction::Rebind {
            scope: MatrixScope::Timeline,
            chord: MatrixKeyChord::bare(MatrixKeyCode::Tab),
        },
    );
    let reserved_checksum = match compute_patch_checksum(
        KEYMAP_MATRIX_SCHEMA_VERSION,
        MatrixPresetId::Standard,
        &reserved_overrides,
    ) {
        Ok(sum) => sum,
        Err(err) => panic!("checksum failed: {err}"),
    };
    let reserved_doc = KeymapMatrixPatchDocument {
        schema_version: KEYMAP_MATRIX_SCHEMA_VERSION,
        preset: MatrixPresetId::Standard,
        overrides: reserved_overrides,
        checksum: reserved_checksum,
    };
    let reserved_raw = match serde_json::to_string(&reserved_doc) {
        Ok(s) => s,
        Err(err) => panic!("serialize reserved doc failed: {err}"),
    };
    assert!(matches!(
        decode_matrix_patch_json_strict(&reserved_raw),
        Err(KeymapMatrixError::ReservedKeyBlocked { .. })
    ));
    let reserved_fallback = decode_matrix_patch_json_with_fallback(&reserved_raw);
    assert_eq!(
        reserved_fallback.status,
        MatrixLoadStatus::CorruptedFellBack
    );
}

#[test]
fn atomic_file_persistence_roundtrip_and_missing_fallback() {
    let nonce = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos())
        .unwrap_or(0);
    let temp_dir = std::env::temp_dir().join(format!("unbound_daw_keymap_matrix_{nonce}"));
    let file_path = temp_dir.join("keymap_matrix.json");

    let missing = load_matrix_file_with_fallback(&file_path);
    assert_eq!(missing.status, MatrixLoadStatus::MissingUsedDefault);
    assert_eq!(
        missing.matrix,
        KeymapMatrix::from_preset(MatrixPresetId::Standard)
    );

    let mut matrix = KeymapMatrix::from_preset(MatrixPresetId::LogicStyle);
    assert!(
        matrix
            .rebind(
                MatrixCommandId::ToggleControlRoomDim,
                MatrixScope::Mixer,
                MatrixKeyChord::new(MatrixKeyCode::F12, MatrixModifiers::PRIMARY),
                None
            )
            .is_ok()
    );

    let save_res = save_matrix_atomic(&file_path, &matrix);
    assert!(save_res.is_ok(), "atomic save failed: {save_res:?}");

    let loaded = load_matrix_file_with_fallback(&file_path);
    assert_eq!(loaded.status, MatrixLoadStatus::Loaded);
    assert_eq!(loaded.matrix, matrix);
    assert!(loaded.warning_zh.is_none());

    let _ = fs::write(&file_path, "not valid json!!!");
    let corrupted = load_matrix_file_with_fallback(&file_path);
    assert_eq!(corrupted.status, MatrixLoadStatus::CorruptedFellBack);
    assert_eq!(
        corrupted.matrix,
        KeymapMatrix::from_preset(MatrixPresetId::Standard)
    );

    let _ = fs::remove_dir_all(&temp_dir);
}

#[test]
fn key_labels_and_chinese_copy_have_zero_internal_jargon() {
    let forbidden = ["A11Y-W2", "RFC", "#554", "#502", "crates/", "keymap_matrix"];
    let sample_keys = [
        MatrixKeyCode::F1,
        MatrixKeyCode::F6,
        MatrixKeyCode::F12,
        MatrixKeyCode::Numpad0,
        MatrixKeyCode::Numpad3,
        MatrixKeyCode::Numpad9,
        MatrixKeyCode::NumpadEnter,
        MatrixKeyCode::NumpadMultiply,
        MatrixKeyCode::Backquote,
        MatrixKeyCode::Equal,
        MatrixKeyCode::Semicolon,
    ];
    for key in sample_keys {
        assert!(!key.display_label_zh().is_empty());
    }
    for scope in MatrixScope::ALL {
        let label = scope.label_zh();
        assert!(!label.is_empty());
        for bad in forbidden {
            assert!(!label.contains(bad));
        }
    }
    for preset in MatrixPresetId::ALL {
        let label = preset.label_zh();
        let desc = preset.description_zh();
        assert!(!label.is_empty() && !desc.is_empty());
        for bad in forbidden {
            assert!(!label.contains(bad) && !desc.contains(bad));
        }
    }
    for &cmd in MatrixCommandId::ALL {
        let title = cmd.title_zh();
        assert!(!title.is_empty());
        for bad in forbidden {
            assert!(!title.contains(bad));
        }
    }
}
