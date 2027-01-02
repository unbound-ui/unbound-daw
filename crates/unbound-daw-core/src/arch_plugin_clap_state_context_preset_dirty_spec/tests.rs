use super::{
    ContextLimits, ContextStateSnapshot, DirtyReason, FieldScope, IsolationPolicy,
    StateContextCoordinator, StateContextError, StateContextKind, StateFieldEntry,
};
use std::collections::BTreeMap;

fn make_coordinator(instance_id: u64) -> Result<StateContextCoordinator, StateContextError> {
    StateContextCoordinator::new(
        "org.unbound.synth.poly",
        1,
        instance_id,
        ContextLimits::default(),
    )
}

#[test]
fn isolation_policy_matrix_matches_clap_semantics() {
    let project = IsolationPolicy::for_context(StateContextKind::ForProject);
    assert!(
        project
            .allowed_save_scopes
            .contains(&FieldScope::ProjectMediaRef)
    );
    assert!(
        project
            .allowed_save_scopes
            .contains(&FieldScope::HostInstanceIdentity)
    );
    assert!(
        !project
            .allowed_save_scopes
            .contains(&FieldScope::TransientRuntimeCache)
    );
    assert!(!project.regenerate_identity);

    let preset = IsolationPolicy::for_context(StateContextKind::ForPreset);
    assert!(
        preset
            .allowed_save_scopes
            .contains(&FieldScope::MusicalParam)
    );
    assert!(
        preset
            .allowed_save_scopes
            .contains(&FieldScope::ModulationMatrix)
    );
    assert!(
        !preset
            .allowed_save_scopes
            .contains(&FieldScope::ProjectMediaRef)
    );
    assert!(
        !preset
            .allowed_save_scopes
            .contains(&FieldScope::TrackRoutingBinding)
    );
    assert!(
        !preset
            .allowed_save_scopes
            .contains(&FieldScope::HostInstanceIdentity)
    );
    assert!(
        preset
            .preserved_on_load_scopes
            .contains(&FieldScope::MidiLearnBinding)
    );
    assert!(
        preset
            .preserved_on_load_scopes
            .contains(&FieldScope::EditorLayoutHint)
    );

    let duplicate = IsolationPolicy::for_context(StateContextKind::ForDuplicate);
    assert!(
        duplicate
            .allowed_save_scopes
            .contains(&FieldScope::ProjectMediaRef)
    );
    assert!(
        !duplicate
            .allowed_save_scopes
            .contains(&FieldScope::HostInstanceIdentity)
    );
    assert!(
        duplicate
            .preserved_on_load_scopes
            .contains(&FieldScope::HostInstanceIdentity)
    );
    assert!(duplicate.regenerate_identity);
}

#[test]
fn preset_save_and_load_isolates_project_and_host_scopes() -> Result<(), StateContextError> {
    let mut source = make_coordinator(10)?;
    source.set_field("param.cutoff", FieldScope::MusicalParam, b"1200".to_vec())?;
    source.set_field("mod.lfo1", FieldScope::ModulationMatrix, b"sine".to_vec())?;
    source.set_field(
        "media.wave",
        FieldScope::ProjectMediaRef,
        b"/src/a.wav".to_vec(),
    )?;
    source.set_field(
        "route.bus",
        FieldScope::TrackRoutingBinding,
        b"bus-3".to_vec(),
    )?;
    source.set_field(
        "midi.cc74",
        FieldScope::MidiLearnBinding,
        b"cutoff".to_vec(),
    )?;
    source.set_field("ui.width", FieldScope::EditorLayoutHint, b"960".to_vec())?;
    source.set_field(
        "cache.fft",
        FieldScope::TransientRuntimeCache,
        b"tmp".to_vec(),
    )?;

    let preset = source.save_with_context(StateContextKind::ForPreset)?;
    assert_eq!(preset.fields.len(), 2);
    assert!(preset.fields.contains_key("param.cutoff"));
    assert!(preset.fields.contains_key("mod.lfo1"));
    assert!(!preset.fields.contains_key("media.wave"));
    assert!(!preset.fields.contains_key("route.bus"));
    assert!(!preset.fields.contains_key("host.instance_id"));
    assert!(!preset.fields.contains_key("cache.fft"));
    assert!(!source.dirty_tracker().preset_dirty);
    assert!(source.dirty_tracker().project_dirty);

    let mut target = make_coordinator(99)?;
    target.set_field("param.cutoff", FieldScope::MusicalParam, b"440".to_vec())?;
    target.set_field(
        "media.wave",
        FieldScope::ProjectMediaRef,
        b"/dst/b.wav".to_vec(),
    )?;
    target.set_field(
        "route.bus",
        FieldScope::TrackRoutingBinding,
        b"bus-7".to_vec(),
    )?;
    target.set_field(
        "midi.cc74",
        FieldScope::MidiLearnBinding,
        b"resonance".to_vec(),
    )?;
    target.set_field("ui.width", FieldScope::EditorLayoutHint, b"1280".to_vec())?;
    target.set_field(
        "cache.fft",
        FieldScope::TransientRuntimeCache,
        b"live".to_vec(),
    )?;
    target.save_with_context(StateContextKind::ForProject)?;
    assert!(!target.dirty_tracker().project_dirty);
    assert!(target.dirty_tracker().preset_dirty);

    let report = target.load_with_context(&preset, StateContextKind::ForPreset)?;
    assert_eq!(target.instance_id(), 99);
    assert_eq!(
        target
            .get_field("param.cutoff")
            .map(|e| e.payload.as_slice()),
        Some(b"1200".as_slice())
    );
    assert_eq!(
        target.get_field("media.wave").map(|e| e.payload.as_slice()),
        Some(b"/dst/b.wav".as_slice())
    );
    assert_eq!(
        target.get_field("route.bus").map(|e| e.payload.as_slice()),
        Some(b"bus-7".as_slice())
    );
    assert_eq!(
        target.get_field("midi.cc74").map(|e| e.payload.as_slice()),
        Some(b"resonance".as_slice())
    );
    assert_eq!(
        target.get_field("ui.width").map(|e| e.payload.as_slice()),
        Some(b"1280".as_slice())
    );
    assert_eq!(
        target.get_field("cache.fft").map(|e| e.payload.as_slice()),
        Some(b"live".as_slice())
    );
    assert!(report.applied_keys.contains("param.cutoff"));
    assert!(report.preserved_keys.contains("media.wave"));
    assert!(report.resulting_project_dirty);
    assert!(!report.resulting_preset_dirty);
    assert!(
        target
            .dirty_tracker()
            .dirty_reasons
            .contains(&DirtyReason::PresetLoaded)
    );
    Ok(())
}

#[test]
fn project_round_trip_clears_dirty_and_skips_transient_cache() -> Result<(), StateContextError> {
    let mut coord = make_coordinator(7)?;
    coord.set_field("param.gain", FieldScope::MusicalParam, b"0.8".to_vec())?;
    coord.set_field(
        "media.sample",
        FieldScope::ProjectMediaRef,
        b"kick.wav".to_vec(),
    )?;
    coord.set_field(
        "cache.preview",
        FieldScope::TransientRuntimeCache,
        b"wave".to_vec(),
    )?;

    let saved = coord.save_with_context(StateContextKind::ForProject)?;
    assert!(!saved.fields.contains_key("cache.preview"));
    assert!(!coord.dirty_tracker().project_dirty);
    assert!(coord.dirty_tracker().preset_dirty);

    let mut restored = make_coordinator(88)?;
    restored.set_field("param.obsolete", FieldScope::MusicalParam, b"old".to_vec())?;
    let report = restored.load_with_context(&saved, StateContextKind::ForProject)?;
    assert_eq!(restored.instance_id(), 7);
    assert!(restored.get_field("param.obsolete").is_none());
    assert!(report.removed_keys.contains("param.obsolete"));
    assert!(!report.resulting_project_dirty);
    assert!(!report.resulting_preset_dirty);
    Ok(())
}

#[test]
fn duplicate_instance_mints_new_identity_and_drops_transient_cache() -> Result<(), StateContextError>
{
    let mut source = make_coordinator(101)?;
    source.set_field("param.mix", FieldScope::MusicalParam, b"0.5".to_vec())?;
    source.set_field(
        "media.ir",
        FieldScope::ProjectMediaRef,
        b"hall.wav".to_vec(),
    )?;
    source.set_field(
        "route.aux",
        FieldScope::TrackRoutingBinding,
        b"aux-1".to_vec(),
    )?;
    source.set_field(
        "cache.tail",
        FieldScope::TransientRuntimeCache,
        b"ring".to_vec(),
    )?;

    let (dup, report) = source.duplicate_instance(202)?;
    assert_eq!(dup.instance_id(), 202);
    assert_eq!(source.instance_id(), 101);
    assert_eq!(
        dup.get_field("param.mix").map(|e| e.payload.as_slice()),
        Some(b"0.5".as_slice())
    );
    assert_eq!(
        dup.get_field("media.ir").map(|e| e.payload.as_slice()),
        Some(b"hall.wav".as_slice())
    );
    assert!(dup.get_field("cache.tail").is_none());
    assert!(report.preserved_keys.contains("host.instance_id"));
    assert!(report.resulting_project_dirty);
    assert!(!report.resulting_preset_dirty);
    assert_eq!(source.dirty_tracker().duplicate_count, 1);
    assert_eq!(dup.dirty_tracker().duplicate_count, 1);

    let same_id_err = source.duplicate_instance(101);
    assert_eq!(
        same_id_err,
        Err(StateContextError::DuplicateInstanceIdUnchanged { instance_id: 101 })
    );
    Ok(())
}

#[test]
fn dirty_state_distinguishes_project_only_and_reconciles_revert() -> Result<(), StateContextError> {
    let mut coord = make_coordinator(5)?;
    coord.set_field("param.drive", FieldScope::MusicalParam, b"1.0".to_vec())?;
    coord.set_field("ui.zoom", FieldScope::EditorLayoutHint, b"100".to_vec())?;
    coord.save_with_context(StateContextKind::ForProject)?;
    coord.save_with_context(StateContextKind::ForPreset)?;
    assert!(coord.dirty_tracker().is_clean());

    coord.set_field("ui.zoom", FieldScope::EditorLayoutHint, b"150".to_vec())?;
    assert!(coord.dirty_tracker().project_dirty);
    assert!(!coord.dirty_tracker().preset_dirty);

    coord.set_field("ui.zoom", FieldScope::EditorLayoutHint, b"100".to_vec())?;
    assert!(coord.dirty_tracker().is_clean());

    coord.set_field("param.drive", FieldScope::MusicalParam, b"2.0".to_vec())?;
    assert!(coord.dirty_tracker().project_dirty);
    assert!(coord.dirty_tracker().preset_dirty);

    coord.set_field("param.drive", FieldScope::MusicalParam, b"1.0".to_vec())?;
    assert!(coord.dirty_tracker().is_clean());

    coord.set_field(
        "cache.meter",
        FieldScope::TransientRuntimeCache,
        b"peak".to_vec(),
    )?;
    assert!(coord.dirty_tracker().is_clean());
    Ok(())
}

#[test]
fn locked_key_prevents_direct_edit_and_keeps_preset_dirty_on_partial_load()
-> Result<(), StateContextError> {
    let mut source = make_coordinator(1)?;
    source.set_field("param.pitch", FieldScope::MusicalParam, b"12".to_vec())?;
    let preset = source.save_with_context(StateContextKind::ForPreset)?;

    let mut target = make_coordinator(2)?;
    target.set_field("param.pitch", FieldScope::MusicalParam, b"0".to_vec())?;
    target.lock_key("param.pitch")?;

    let direct_err = target.set_field("param.pitch", FieldScope::MusicalParam, b"7".to_vec());
    assert_eq!(
        direct_err,
        Err(StateContextError::FieldKeyLocked {
            key: "param.pitch".to_owned(),
        })
    );

    let report = target.load_with_context(&preset, StateContextKind::ForPreset)?;
    assert!(report.skipped_locked_keys.contains("param.pitch"));
    assert_eq!(
        target
            .get_field("param.pitch")
            .map(|e| e.payload.as_slice()),
        Some(b"0".as_slice())
    );
    assert!(report.resulting_preset_dirty);
    Ok(())
}

#[test]
fn integrity_guards_reject_leaked_scope_context_mismatch_and_tampering()
-> Result<(), StateContextError> {
    let mut coord = make_coordinator(42)?;
    coord.set_field("param.tone", FieldScope::MusicalParam, b"warm".to_vec())?;
    let preset = coord.save_with_context(StateContextKind::ForPreset)?;

    let ctx_err = coord.load_with_context(&preset, StateContextKind::ForProject);
    assert_eq!(
        ctx_err,
        Err(StateContextError::ContextMismatch {
            expected: StateContextKind::ForProject,
            actual: StateContextKind::ForPreset,
        })
    );

    let mut tampered = preset.clone();
    tampered.digest = tampered.digest.wrapping_add(1);
    let digest_err = coord.load_with_context(&tampered, StateContextKind::ForPreset);
    assert!(matches!(
        digest_err,
        Err(StateContextError::SnapshotDigestMismatch { .. })
    ));

    let mut leaked_fields = BTreeMap::new();
    leaked_fields.insert(
        "route.leak".to_owned(),
        StateFieldEntry {
            key: "route.leak".to_owned(),
            scope: FieldScope::TrackRoutingBinding,
            payload: b"bus-1".to_vec(),
            revision: 1,
        },
    );
    let mut leaked = ContextStateSnapshot {
        context: StateContextKind::ForPreset,
        plugin_id: "org.unbound.synth.poly".to_owned(),
        format_major: 1,
        source_instance_id: 42,
        fields: leaked_fields,
        digest: 0,
    };
    leaked.digest = leaked.compute_digest();
    let leak_err = coord.load_with_context(&leaked, StateContextKind::ForPreset);
    assert!(matches!(
        leak_err,
        Err(StateContextError::ForbiddenScopeLeaked {
            context: StateContextKind::ForPreset,
            scope: FieldScope::TrackRoutingBinding,
            ..
        })
    ));

    let err_text = format!("{}", StateContextError::EmptyPluginId);
    assert!(err_text.contains("插件标识"));
    Ok(())
}

#[test]
fn payload_budget_and_field_count_limits_are_enforced() -> Result<(), StateContextError> {
    let limits = ContextLimits {
        max_payload_bytes: 16,
        max_field_count: 2,
    };
    let mut coord = StateContextCoordinator::new("org.unbound.eq", 1, 3, limits)?;
    let budget_err = coord.set_field("param.curve", FieldScope::MusicalParam, vec![1u8; 20]);
    assert!(matches!(
        budget_err,
        Err(StateContextError::PayloadBudgetExceeded { .. })
    ));

    coord.set_field("param.a", FieldScope::MusicalParam, vec![1u8; 4])?;
    let count_err = coord.set_field("param.b", FieldScope::MusicalParam, vec![2u8; 4]);
    assert!(matches!(
        count_err,
        Err(StateContextError::FieldCountExceeded { .. })
    ));
    Ok(())
}
