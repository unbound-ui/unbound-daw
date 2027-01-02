use super::{
    ControllerKind, MappingScaling, MidiEventValue, MidiMappingKey, MidiMappingRegistry,
    MidiMappingTarget, MidiUnitProgramError, ProgramAttributes, ProgramList, UnitNode,
    UnitProgramHost,
};

fn build_demo_host() -> Result<UnitProgramHost, MidiUnitProgramError> {
    let mut host = UnitProgramHost::new_with_root("主合成器")?;
    let factory_list = ProgramList::new(
        10,
        "出厂音色库",
        500,
        vec![
            ProgramAttributes::new("温暖锯齿波")
                .with_category("主音")
                .with_author("工厂团队"),
            ProgramAttributes::new("玻璃垫音")
                .with_category("铺底")
                .with_pitch_name(60, "中央钟声"),
            ProgramAttributes::new("弹性贝斯")
                .with_category("低音")
                .with_pitch_name(36, "底鼓触发"),
        ],
    )?;
    host.register_program_list(factory_list)?;
    let osc_unit = UnitNode::new(1, 0, "振荡器组", 10)?;
    let filter_unit = UnitNode::new(2, 1, "滤波器组", -1)?;
    host.register_unit(osc_unit)?;
    host.register_unit(filter_unit)?;
    Ok(host)
}

#[test]
fn midi_mapping_key_and_controller_validation() -> Result<(), MidiUnitProgramError> {
    let cc_key = MidiMappingKey::new(0, 1, 74)?;
    assert_eq!(cc_key.bus_index(), 0);
    assert_eq!(cc_key.channel(), 1);
    assert_eq!(cc_key.controller(), 74);
    assert_eq!(cc_key.controller_kind()?, ControllerKind::StandardCc(74));

    let at_key = MidiMappingKey::new(0, 0, 128)?;
    assert_eq!(at_key.controller_kind()?, ControllerKind::AfterTouch);

    let pb_key = MidiMappingKey::new(0, 15, 129)?;
    assert_eq!(pb_key.controller_kind()?, ControllerKind::PitchBend);

    assert!(matches!(
        MidiMappingKey::new(64, 0, 1),
        Err(MidiUnitProgramError::InvalidBusIndex { bus_index: 64 })
    ));
    assert!(matches!(
        MidiMappingKey::new(0, 16, 1),
        Err(MidiUnitProgramError::InvalidMidiChannel { channel: 16 })
    ));
    assert!(matches!(
        MidiMappingKey::new(0, 0, 130),
        Err(MidiUnitProgramError::InvalidControllerNumber { controller: 130 })
    ));
    Ok(())
}

#[test]
fn midi_mapping_registry_translate_and_batch_sort() -> Result<(), MidiUnitProgramError> {
    let mut registry = MidiMappingRegistry::new();
    let k1 = MidiMappingKey::new(0, 0, 74)?;
    let k2 = MidiMappingKey::new(0, 0, 129)?;
    let t1 = MidiMappingTarget::new(100, Some(1), false, 0.0, MappingScaling::Linear)?;
    let t2 = MidiMappingTarget::new(101, Some(1), true, 0.0, MappingScaling::Linear)?;

    registry.register(k1, t1)?;
    registry.register(k2, t2)?;
    assert!(matches!(
        registry.register(k1, t1),
        Err(MidiUnitProgramError::MappingConflict { .. })
    ));

    let batch = registry.translate_batch(&[
        (k1, MidiEventValue::Cc7Bit(127), 64),
        (k2, MidiEventValue::PitchBend(8192), 16),
    ])?;
    assert_eq!(batch.len(), 2);
    assert_eq!(batch[0].sample_offset, 16);
    assert_eq!(batch[0].param_id, 101);
    assert!((batch[0].normalized_value - 0.5).abs() < 1e-9);
    assert_eq!(batch[1].sample_offset, 64);
    assert_eq!(batch[1].param_id, 100);
    assert!((batch[1].normalized_value - 1.0).abs() < 1e-9);

    assert_eq!(registry.keys_for_param(100).len(), 1);
    assert_eq!(registry.clear_bus(0), 2);
    assert!(registry.is_empty());
    Ok(())
}

#[test]
fn midi_mapping_scaling_and_error_cases() -> Result<(), MidiUnitProgramError> {
    let stepped =
        MidiMappingTarget::new(200, None, false, 0.05, MappingScaling::Stepped { steps: 5 })?;
    assert!((stepped.shape_value(0.03)? - 0.0).abs() < 1e-9);
    assert!((stepped.shape_value(0.99)? - 1.0).abs() < 1e-9);

    let quad_inv = MidiMappingTarget::new(201, None, true, 0.0, MappingScaling::Quadratic)?;
    assert!((quad_inv.shape_value(0.5)? - 0.75).abs() < 1e-9);

    assert!(matches!(
        MidiMappingTarget::new(202, None, false, 0.5, MappingScaling::Linear),
        Err(MidiUnitProgramError::InvalidDeadzone { .. })
    ));
    assert!(matches!(
        MidiMappingTarget::new(203, None, false, 0.0, MappingScaling::Stepped { steps: 1 }),
        Err(MidiUnitProgramError::InvalidSteppedCount { steps: 1 })
    ));

    let err = MidiEventValue::PitchBend(8192).to_normalized_for_controller(74);
    assert!(matches!(
        err,
        Err(MidiUnitProgramError::InvalidMidiEventForController { controller: 74 })
    ));
    Ok(())
}

#[test]
fn unit_hierarchy_and_program_switch_lifecycle() -> Result<(), MidiUnitProgramError> {
    let mut host = build_demo_host()?;
    assert_eq!(host.unit_hierarchy_path(2)?, vec![0, 1, 2]);
    assert_eq!(host.active_program_info(1)?.name, "温暖锯齿波");

    let plan = host.begin_program_switch(1, 1)?;
    assert_eq!(plan.previous_index, 0);
    assert_eq!(plan.target_index, 1);
    assert!((plan.normalized_param_value - 0.5).abs() < 1e-9);
    assert!(plan.requires_controller_resync);

    assert!(matches!(
        host.begin_program_switch(1, 2),
        Err(MidiUnitProgramError::ProgramListBusy { list_id: 10 })
    ));

    let rev = host.commit_program_switch(10, 1)?;
    assert_eq!(rev, 1);
    assert_eq!(host.active_program_info(1)?.name, "玻璃垫音");
    assert_eq!(host.pitch_name_for_active_program(1, 60)?, Some("中央钟声"));

    let by_param = host.switch_program_by_param(500, 1.0)?;
    assert_eq!(by_param.target_index, 2);
    host.abort_program_switch(10)?;
    assert_eq!(host.active_program_info(1)?.name, "玻璃垫音");

    assert!(matches!(
        host.begin_program_switch(2, 0),
        Err(MidiUnitProgramError::UnitHasNoProgramList { unit_id: 2 })
    ));
    Ok(())
}

#[test]
fn host_snapshot_restore_and_dispatch_midi() -> Result<(), MidiUnitProgramError> {
    let mut host = build_demo_host()?;
    let key = MidiMappingKey::new(0, 2, 11)?;
    let target = MidiMappingTarget::new(777, Some(1), false, 0.0, MappingScaling::Linear)?;
    host.midi_mappings_mut().register(key, target)?;
    host.select_unit(1)?;
    let _ = host.begin_program_switch(1, 2)?;
    let _ = host.commit_program_switch(10, 2)?;

    let ev = host.dispatch_midi_event(key, MidiEventValue::Cc14Bit { msb: 127, lsb: 127 }, 32)?;
    assert_eq!(ev.param_id, 777);
    assert!((ev.normalized_value - 1.0).abs() < 1e-9);

    let snapshot = host.snapshot_state();
    host.select_unit(0)?;
    let _ = host.commit_program_switch(10, 0)?;
    host.midi_mappings_mut().unregister(key)?;
    assert!(host.midi_mappings().is_empty());

    host.restore_state(&snapshot)?;
    assert_eq!(host.selected_unit_id(), 1);
    assert_eq!(host.active_program_info(1)?.name, "弹性贝斯");
    assert!(host.midi_mappings().resolve(key).is_some());

    host.set_unit_active(1, false)?;
    assert!(matches!(
        host.dispatch_midi_event(key, MidiEventValue::Cc7Bit(64), 0),
        Err(MidiUnitProgramError::UnitNotFound { unit_id: 1 })
    ));
    Ok(())
}

#[test]
fn error_messages_are_simplified_chinese() {
    let err = MidiUnitProgramError::ProgramListBusy { list_id: 10 };
    assert!(err.to_string().contains("程序列表"));
    assert!(err.to_string().contains("正在切换中"));

    let err2 = MidiUnitProgramError::MappingConflict {
        bus_index: 0,
        channel: 1,
        controller: 74,
    };
    assert!(err2.to_string().contains("映射键冲突"));
}
