use super::*;

fn default_table() -> Result<MidiMappingTable, MidiMappingError> {
    MidiMappingTable::new(MidiMappingLimits::default())
}

fn make_endpoint(
    bus_index: i32,
    channel: i16,
    controller: MidiController,
) -> Result<MidiMappingEndpoint, MidiMappingError> {
    MidiMappingEndpoint::new(
        bus_index,
        channel,
        controller,
        &MidiMappingLimits::default(),
    )
}

#[test]
fn controller_numbers_match_vst3_spec() {
    assert_eq!(MidiController::ControlChange(0).vst3_controller_number(), 0);
    assert_eq!(
        MidiController::ControlChange(64).vst3_controller_number(),
        64
    );
    assert_eq!(
        MidiController::ChannelAftertouch.vst3_controller_number(),
        128
    );
    assert_eq!(MidiController::PitchBend.vst3_controller_number(), 129);
    assert_eq!(
        MidiController::PolyAftertouch(60).vst3_controller_number(),
        130
    );
}

#[test]
fn invalid_endpoints_are_rejected() {
    let limits = MidiMappingLimits::default();
    assert_eq!(
        MidiMappingEndpoint::new(-1, 0, MidiController::ControlChange(1), &limits),
        Err(MidiMappingError::InvalidBusIndex {
            bus_index: -1,
            max_bus_index: 15,
        })
    );
    assert_eq!(
        MidiMappingEndpoint::new(0, 16, MidiController::ControlChange(1), &limits),
        Err(MidiMappingError::InvalidChannel {
            channel: 16,
            max_channel: 15,
        })
    );
    assert_eq!(
        MidiMappingEndpoint::new(0, 0, MidiController::ControlChange(128), &limits),
        Err(MidiMappingError::InvalidControlChange { controller: 128 })
    );
    assert_eq!(
        MidiMappingEndpoint::new(0, 0, MidiController::ControlChange(123), &limits),
        Err(MidiMappingError::ReservedControlChange { controller: 123 })
    );
    assert_eq!(
        MidiMappingEndpoint::new(0, 0, MidiController::PolyAftertouch(128), &limits),
        Err(MidiMappingError::InvalidPolyAftertouchKey { key: 128 })
    );
}

#[test]
fn allow_channel_mode_cc_when_enabled() -> Result<(), MidiMappingError> {
    let limits = MidiMappingLimits {
        allow_channel_mode_cc: true,
        ..MidiMappingLimits::default()
    };
    let ep = MidiMappingEndpoint::new(0, 0, MidiController::ControlChange(123), &limits)?;
    let mut table = MidiMappingTable::new(limits)?;
    let outcome = table.register(
        MidiMappingEntry::with_default_priority(ep, 77, MappingSource::PluginDeclared),
        ConflictPolicy::Reject,
    )?;
    assert_eq!(outcome, RegistrationOutcome::Inserted);
    assert_eq!(table.lookup_param_id(&ep), Some(77));
    assert_eq!(table.lookup_endpoint(77), Some(ep));
    Ok(())
}

#[test]
fn bidirectional_lookup_and_removal() -> Result<(), MidiMappingError> {
    let mut table = default_table()?;
    let cc_ep = make_endpoint(0, 0, MidiController::ControlChange(74))?;
    let pb_ep = make_endpoint(0, 1, MidiController::PitchBend)?;
    let at_ep = make_endpoint(1, 2, MidiController::ChannelAftertouch)?;
    let poly_ep = make_endpoint(1, 3, MidiController::PolyAftertouch(64))?;

    table.register(
        MidiMappingEntry::with_default_priority(cc_ep, 1001, MappingSource::PluginDeclared),
        ConflictPolicy::Reject,
    )?;
    table.register(
        MidiMappingEntry::with_default_priority(pb_ep, 1002, MappingSource::HostPreset),
        ConflictPolicy::Reject,
    )?;
    table.register(
        MidiMappingEntry::with_default_priority(at_ep, 1003, MappingSource::UserLearn),
        ConflictPolicy::Reject,
    )?;
    table.register(
        MidiMappingEntry::with_default_priority(poly_ep, 1004, MappingSource::UserLearn),
        ConflictPolicy::Reject,
    )?;

    assert_eq!(table.len(), 4);
    assert_eq!(table.lookup_param_id(&cc_ep), Some(1001));
    assert_eq!(table.lookup_endpoint(1002), Some(pb_ep));
    assert_eq!(table.validate_bidirectional_integrity()?, 4);

    let removed_ep = table.remove_by_endpoint(&cc_ep)?;
    assert_eq!(removed_ep.param_id, 1001);
    assert_eq!(table.lookup_endpoint(1001), None);

    let removed_id = table.remove_by_param_id(1003)?;
    assert_eq!(removed_id.endpoint, at_ep);
    assert_eq!(table.lookup_param_id(&at_ep), None);

    let audit = table.audit()?;
    assert_eq!(audit.total_entries, 2);
    assert_eq!(audit.cc_count, 0);
    assert_eq!(audit.aftertouch_count, 0);
    assert_eq!(audit.pitch_bend_count, 1);
    assert_eq!(audit.poly_aftertouch_count, 1);
    assert!(audit.integrity_ok);
    Ok(())
}

#[test]
fn conflict_reject_keep_and_override_policies() -> Result<(), MidiMappingError> {
    let mut table = default_table()?;
    let ep1 = make_endpoint(0, 0, MidiController::ControlChange(1))?;
    let ep2 = make_endpoint(0, 0, MidiController::ControlChange(2))?;

    table.register(
        MidiMappingEntry::with_default_priority(ep1, 10, MappingSource::PluginDeclared),
        ConflictPolicy::Reject,
    )?;
    table.register(
        MidiMappingEntry::with_default_priority(ep2, 20, MappingSource::PluginDeclared),
        ConflictPolicy::Reject,
    )?;

    let reject_dup_ep = table.register(
        MidiMappingEntry::with_default_priority(ep1, 30, MappingSource::HostPreset),
        ConflictPolicy::Reject,
    );
    assert!(matches!(
        reject_dup_ep,
        Err(MidiMappingError::Conflict(MidiMappingConflict {
            kind: MidiMappingConflictKind::DuplicateEndpoint,
            ..
        }))
    ));

    let keep_dup_id = table.register(
        MidiMappingEntry::with_default_priority(
            make_endpoint(0, 0, MidiController::ControlChange(3))?,
            10,
            MappingSource::HostPreset,
        ),
        ConflictPolicy::KeepExisting,
    )?;
    assert!(matches!(
        keep_dup_id,
        RegistrationOutcome::KeptExisting {
            conflict: MidiMappingConflict {
                kind: MidiMappingConflictKind::DuplicateParamId,
                ..
            }
        }
    ));
    assert_eq!(table.lookup_endpoint(10), Some(ep1));

    let override_both = table.register(
        MidiMappingEntry::with_default_priority(ep1, 20, MappingSource::UserLearn),
        ConflictPolicy::OverrideExisting,
    )?;
    assert!(matches!(
        override_both,
        RegistrationOutcome::Overridden {
            ref replaced_endpoints,
            ref replaced_param_ids,
        } if replaced_endpoints.len() == 2 && replaced_param_ids.len() == 2
    ));
    assert_eq!(table.len(), 1);
    assert_eq!(table.lookup_param_id(&ep1), Some(20));
    assert_eq!(table.lookup_endpoint(20), Some(ep1));
    assert_eq!(table.lookup_param_id(&ep2), None);
    assert_eq!(table.lookup_endpoint(10), None);
    assert_eq!(table.validate_bidirectional_integrity()?, 1);
    Ok(())
}

#[test]
fn priority_override_rules_are_enforced() -> Result<(), MidiMappingError> {
    let mut table = default_table()?;
    let ep = make_endpoint(0, 0, MidiController::ControlChange(11))?;

    table.register_with_priority_override(MidiMappingEntry::with_default_priority(
        ep,
        50,
        MappingSource::HostPreset,
    ))?;

    let lower = table.register_with_priority_override(MidiMappingEntry::with_default_priority(
        ep,
        51,
        MappingSource::PluginDeclared,
    ));
    assert!(matches!(
        lower,
        Err(MidiMappingError::OverrideDenied(MidiMappingConflict {
            kind: MidiMappingConflictKind::PriorityTooLow,
            ..
        }))
    ));

    let equal_preset = table.register_with_priority_override(
        MidiMappingEntry::with_default_priority(ep, 52, MappingSource::HostPreset),
    );
    assert!(matches!(
        equal_preset,
        Err(MidiMappingError::OverrideDenied(_))
    ));

    let higher_user = table.register_with_priority_override(
        MidiMappingEntry::with_default_priority(ep, 53, MappingSource::UserLearn),
    )?;
    assert!(matches!(
        higher_user,
        RegistrationOutcome::Overridden { .. }
    ));
    assert_eq!(table.lookup_param_id(&ep), Some(53));

    let equal_user = table.register_with_priority_override(
        MidiMappingEntry::with_default_priority(ep, 54, MappingSource::UserLearn),
    )?;
    assert!(matches!(equal_user, RegistrationOutcome::Overridden { .. }));
    assert_eq!(table.lookup_param_id(&ep), Some(54));
    Ok(())
}

#[test]
fn batch_apply_and_capacity_limits() -> Result<(), MidiMappingError> {
    let limits = MidiMappingLimits {
        max_entries: 2,
        ..MidiMappingLimits::default()
    };
    let mut table = MidiMappingTable::new(limits)?;
    let ep1 = MidiMappingEndpoint::new(0, 0, MidiController::ControlChange(7), &limits)?;
    let ep2 = MidiMappingEndpoint::new(0, 0, MidiController::ControlChange(10), &limits)?;
    let ep3 = MidiMappingEndpoint::new(0, 0, MidiController::ControlChange(11), &limits)?;

    let batch = [
        MidiMappingEntry::with_default_priority(ep1, 1, MappingSource::PluginDeclared),
        MidiMappingEntry::with_default_priority(ep1, 1, MappingSource::PluginDeclared),
        MidiMappingEntry::with_default_priority(ep2, 2, MappingSource::PluginDeclared),
        MidiMappingEntry::with_default_priority(ep2, 9, MappingSource::HostPreset),
    ];
    let report = table.apply_batch(&batch, ConflictPolicy::Reject, false)?;
    assert_eq!(report.inserted, 2);
    assert_eq!(report.unchanged, 1);
    assert_eq!(report.rejected, 1);
    assert_eq!(report.conflicts.len(), 1);

    let overflow = table.register(
        MidiMappingEntry::with_default_priority(ep3, 3, MappingSource::PluginDeclared),
        ConflictPolicy::Reject,
    );
    assert_eq!(
        overflow,
        Err(MidiMappingError::CapacityExceeded { max_entries: 2 })
    );
    Ok(())
}

#[test]
fn raw_and_normalized_conversions() -> Result<(), MidiMappingError> {
    let cc = MidiController::ControlChange(74);
    assert_eq!(raw_value_to_normalized(cc, 0)?, 0.0);
    assert_eq!(raw_value_to_normalized(cc, 127)?, 1.0);
    assert_eq!(normalized_to_raw_value(cc, 0.5)?, 64);
    assert_eq!(
        raw_value_to_normalized(cc, 128),
        Err(MidiMappingError::InvalidRawValue {
            value: 128,
            max_value: 127,
        })
    );

    let pb = MidiController::PitchBend;
    assert_eq!(raw_value_to_normalized(pb, 0)?, 0.0);
    assert_eq!(raw_value_to_normalized(pb, 16383)?, 1.0);
    assert_eq!(normalized_to_raw_value(pb, 0.5)?, 8192);
    assert_eq!(
        normalized_to_raw_value(pb, f64::NAN),
        Err(MidiMappingError::InvalidNormalizedValue)
    );
    assert_eq!(
        normalized_to_raw_value(pb, 1.2),
        Err(MidiMappingError::InvalidNormalizedValue)
    );
    Ok(())
}

#[test]
fn error_messages_are_non_empty_chinese() {
    let err = MidiMappingError::InvalidLimits;
    assert!(!err.message().is_empty());
    assert_eq!(format!("{err}"), err.message());
}
