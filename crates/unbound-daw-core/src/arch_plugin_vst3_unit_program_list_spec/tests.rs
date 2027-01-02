use super::{
    ParameterUnitBinding, ProgramEntry, ProgramListInfo, UnitInfo, UnitProgramRegistry,
    UnitProgramSnapshot, Vst3UnitProgramError,
};
use std::collections::BTreeMap;

fn sample_snapshot() -> UnitProgramSnapshot {
    let mut pitch_names = BTreeMap::new();
    pitch_names.insert(36, "底鼓".to_string());
    pitch_names.insert(38, "军鼓".to_string());
    let mut attributes = BTreeMap::new();
    attributes.insert("category".to_string(), "Percussion".to_string());

    UnitProgramSnapshot {
        units: vec![
            UnitInfo {
                id: 0,
                parent_unit_id: -1,
                name: "根单元".to_string(),
                program_list_id: -1,
            },
            UnitInfo {
                id: 1,
                parent_unit_id: 0,
                name: "振荡器".to_string(),
                program_list_id: 10,
            },
            UnitInfo {
                id: 2,
                parent_unit_id: 1,
                name: "鼓组子单元".to_string(),
                program_list_id: 20,
            },
        ],
        program_lists: vec![
            ProgramListInfo {
                id: 10,
                name: "主音色库".to_string(),
                program_count: 4,
            },
            ProgramListInfo {
                id: 20,
                name: "鼓组列表".to_string(),
                program_count: 1,
            },
            ProgramListInfo {
                id: 30,
                name: "备用空列表".to_string(),
                program_count: 0,
            },
        ],
        program_entries: vec![
            ProgramEntry {
                list_id: 10,
                program_index: 0,
                name: "温暖锯齿".to_string(),
                pitch_names: BTreeMap::new(),
                attributes: BTreeMap::new(),
            },
            ProgramEntry {
                list_id: 10,
                program_index: 3,
                name: "明亮方波".to_string(),
                pitch_names: BTreeMap::new(),
                attributes: BTreeMap::new(),
            },
            ProgramEntry {
                list_id: 20,
                program_index: 0,
                name: "标准套件".to_string(),
                pitch_names,
                attributes,
            },
        ],
        param_bindings: vec![
            ParameterUnitBinding {
                param_id: 100,
                unit_id: 1,
                is_program_change: true,
                program_list_id: 10,
            },
            ParameterUnitBinding {
                param_id: 101,
                unit_id: 1,
                is_program_change: false,
                program_list_id: -1,
            },
            ParameterUnitBinding {
                param_id: 200,
                unit_id: 2,
                is_program_change: false,
                program_list_id: -1,
            },
        ],
    }
}

#[test]
fn valid_hierarchy_and_queries() -> Result<(), Vst3UnitProgramError> {
    let reg = UnitProgramRegistry::from_snapshot(sample_snapshot())?;
    assert_eq!(reg.depth_of(0)?, 0);
    assert_eq!(reg.depth_of(1)?, 1);
    assert_eq!(reg.depth_of(2)?, 2);
    assert_eq!(reg.parent_of(0), None);
    assert_eq!(reg.parent_of(2), Some(1));
    assert_eq!(reg.children_of(0), vec![1]);
    assert_eq!(reg.descendants_of(0)?, vec![1, 2]);
    assert_eq!(reg.unit_path(2)?, "根单元 / 振荡器 / 鼓组子单元");
    assert_eq!(reg.units_for_program_list(10), vec![1]);
    assert_eq!(reg.program_list(10).map(|l| l.program_count), Some(4));
    assert_eq!(reg.unit_info(1).map(|u| u.name.as_str()), Some("振荡器"));
    assert_eq!(reg.program_change_param_for_unit(1), Some(100));
    assert_eq!(reg.params_in_unit(1, false)?, vec![100, 101]);
    assert_eq!(reg.params_in_unit(1, true)?, vec![100, 101, 200]);

    let diag = reg.diagnostics();
    assert_eq!(diag.unit_count, 3);
    assert_eq!(diag.max_depth, 2);
    assert_eq!(diag.program_list_count, 3);
    assert_eq!(diag.total_program_slots, 5);
    assert_eq!(diag.named_program_count, 3);
    assert_eq!(diag.param_binding_count, 3);
    assert_eq!(diag.orphan_program_list_ids, vec![30]);
    assert_eq!(diag.empty_program_list_ids, vec![30]);
    Ok(())
}

#[test]
fn program_index_normalization_and_names() -> Result<(), Vst3UnitProgramError> {
    let reg = UnitProgramRegistry::from_snapshot(sample_snapshot())?;
    assert_eq!(reg.program_index_to_normalized(20, 0)?, 0.0);
    assert_eq!(reg.normalized_to_program_index(20, 0.7)?, 0);
    assert!((reg.program_index_to_normalized(10, 1)? - (1.0 / 3.0)).abs() < 1e-12);
    assert_eq!(reg.program_index_to_normalized(10, 3)?, 1.0);
    assert_eq!(reg.normalized_to_program_index(10, 0.67)?, 2);
    assert_eq!(reg.program_name(10, 0)?, Some("温暖锯齿"));
    assert_eq!(reg.program_name(10, 1)?, None);
    assert_eq!(reg.program_pitch_name(20, 0, 36)?, Some("底鼓"));
    assert_eq!(reg.program_pitch_name(20, 0, 40)?, None);
    assert_eq!(
        reg.normalized_to_program_index(10, f64::NAN),
        Err(Vst3UnitProgramError::InvalidNormalizedValue)
    );
    assert_eq!(
        reg.normalized_to_program_index(10, 1.2),
        Err(Vst3UnitProgramError::InvalidNormalizedValue)
    );
    assert_eq!(
        reg.program_pitch_name(20, 0, 128),
        Err(Vst3UnitProgramError::InvalidMidiPitch {
            list_id: 20,
            program_index: 0,
            pitch: 128,
        })
    );
    Ok(())
}

#[test]
fn active_program_selection_and_stepping() -> Result<(), Vst3UnitProgramError> {
    let mut reg = UnitProgramRegistry::from_snapshot(sample_snapshot())?;
    assert_eq!(reg.active_program(0)?, None);
    assert_eq!(reg.active_program(1)?, Some(0));
    reg.set_active_program(1, 2)?;
    assert_eq!(reg.active_program(1)?, Some(2));
    assert_eq!(reg.step_active_program(1, 3, false)?, 3);
    assert_eq!(reg.step_active_program(1, 1, true)?, 0);
    assert_eq!(reg.step_active_program(1, -1, true)?, 3);
    assert_eq!(
        reg.set_active_program(0, 0),
        Err(Vst3UnitProgramError::UnitHasNoProgramList { unit_id: 0 })
    );
    assert_eq!(
        reg.set_active_program(1, 4),
        Err(Vst3UnitProgramError::ProgramIndexOutOfRange {
            list_id: 10,
            program_index: 4,
            program_count: 4,
        })
    );
    Ok(())
}

#[test]
fn validation_rejects_cycles_and_missing_references() {
    let empty = UnitProgramRegistry::from_snapshot(UnitProgramSnapshot::default());
    assert_eq!(empty.err(), Some(Vst3UnitProgramError::MissingRootUnit));

    let cyclic = UnitProgramSnapshot {
        units: vec![
            UnitInfo {
                id: 0,
                parent_unit_id: -1,
                name: "根".to_string(),
                program_list_id: -1,
            },
            UnitInfo {
                id: 1,
                parent_unit_id: 2,
                name: "甲".to_string(),
                program_list_id: -1,
            },
            UnitInfo {
                id: 2,
                parent_unit_id: 1,
                name: "乙".to_string(),
                program_list_id: -1,
            },
        ],
        ..UnitProgramSnapshot::default()
    };
    let cycle_err = UnitProgramRegistry::from_snapshot(cyclic).err();
    assert!(matches!(
        cycle_err,
        Some(Vst3UnitProgramError::UnitHierarchyCycle { .. })
    ));

    let mut bad_list = sample_snapshot();
    bad_list.units[1].program_list_id = 999;
    assert_eq!(
        UnitProgramRegistry::from_snapshot(bad_list).err(),
        Some(Vst3UnitProgramError::MissingProgramList {
            unit_id: 1,
            list_id: 999,
        })
    );

    let mut mismatch_pc = sample_snapshot();
    mismatch_pc.param_bindings[0].program_list_id = 20;
    assert_eq!(
        UnitProgramRegistry::from_snapshot(mismatch_pc).err(),
        Some(Vst3UnitProgramError::ProgramChangeListMismatch {
            param_id: 100,
            unit_id: 1,
            unit_list_id: 10,
            param_list_id: 20,
        })
    );
}

#[test]
fn error_display_messages_are_chinese() {
    let err = Vst3UnitProgramError::ProgramIndexOutOfRange {
        list_id: 10,
        program_index: 5,
        program_count: 4,
    };
    assert!(err.to_string().contains("程序索引越界"));
    let root_err = Vst3UnitProgramError::MissingRootUnit;
    assert!(root_err.to_string().contains("缺少根节点单元"));
}
