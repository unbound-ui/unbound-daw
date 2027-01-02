use super::{HierarchyConfig, UnitHierarchyError, UnitHierarchyIndex, UnitId, UnitNodeSpec};
use std::collections::BTreeSet;

fn sample_tree() -> Vec<UnitNodeSpec> {
    vec![
        UnitNodeSpec::new(0, None, "Root", Some(1)),
        UnitNodeSpec::new(1, Some(0), "Oscillator", None),
        UnitNodeSpec::new(2, Some(0), "Filter", None),
        UnitNodeSpec::new(3, Some(1), "Waveform", None),
        UnitNodeSpec::new(4, Some(1), "Pitch", Some(2)),
        UnitNodeSpec::new(5, Some(2), "Cutoff", None),
    ]
}

#[test]
fn builds_valid_tree_and_folded_paths() -> Result<(), String> {
    let idx = UnitHierarchyIndex::build_default(&sample_tree()).map_err(|e| e.to_string())?;
    assert_eq!(idx.root_id(), UnitId(0));
    assert_eq!(idx.len(), 6);
    assert!(!idx.is_empty());
    assert_eq!(idx.max_observed_depth(), 2);
    assert_eq!(idx.folded_path(UnitId(0)), Some("Root"));
    assert_eq!(
        idx.folded_path(UnitId(3)),
        Some("Root / Oscillator / Waveform")
    );
    assert_eq!(
        idx.ids_by_folded_path("Root / Filter / Cutoff"),
        &[UnitId(5)]
    );
    assert_eq!(
        idx.preorder(),
        &[
            UnitId(0),
            UnitId(1),
            UnitId(3),
            UnitId(4),
            UnitId(2),
            UnitId(5),
        ]
    );
    assert_eq!(idx.subtree_size(UnitId(0)).map_err(|e| e.to_string())?, 6);
    assert_eq!(idx.subtree_size(UnitId(1)).map_err(|e| e.to_string())?, 3);
    assert_eq!(idx.leaf_ids(), vec![UnitId(3), UnitId(4), UnitId(5)]);
    Ok(())
}

#[test]
fn vst3_raw_sentinel_normalization() -> Result<(), String> {
    let nodes = vec![
        UnitNodeSpec::from_vst3_raw(0, -1, "  Main  ", -1),
        UnitNodeSpec::from_vst3_raw(10, 0, "  EQ ", 3),
    ];
    let idx = UnitHierarchyIndex::build_default(&nodes).map_err(|e| e.to_string())?;
    let root = idx
        .entry(UnitId(0))
        .ok_or_else(|| "缺少根节点".to_string())?;
    assert_eq!(root.parent_id, None);
    assert_eq!(root.program_list_id, None);
    let eq = idx
        .entry(UnitId(10))
        .ok_or_else(|| "缺少 EQ 节点".to_string())?;
    assert_eq!(eq.parent_id, Some(UnitId(0)));
    assert_eq!(eq.program_list_id, Some(3));
    assert_eq!(eq.folded_path, "Main / EQ");
    Ok(())
}

#[test]
fn rejects_self_parent_cycle() {
    let nodes = vec![
        UnitNodeSpec::new(0, None, "Root", None),
        UnitNodeSpec::new(1, Some(1), "Loop", None),
    ];
    let err = UnitHierarchyIndex::build_default(&nodes);
    assert_eq!(err, Err(UnitHierarchyError::SelfParentCycle { id: 1 }));
    if let Err(msg) = err {
        assert!(msg.to_string().contains("自环"));
    }
}

#[test]
fn rejects_multi_node_cycle() {
    let nodes = vec![
        UnitNodeSpec::new(0, None, "Root", None),
        UnitNodeSpec::new(1, Some(3), "A", None),
        UnitNodeSpec::new(2, Some(1), "B", None),
        UnitNodeSpec::new(3, Some(2), "C", None),
    ];
    let err = UnitHierarchyIndex::build_default(&nodes);
    assert_eq!(
        err,
        Err(UnitHierarchyError::CycleDetected {
            cycle: vec![1, 3, 2, 1]
        })
    );
    if let Err(msg) = err {
        assert!(msg.to_string().contains("环路"));
    }
}

#[test]
fn enforces_root_constraints() {
    let missing_root = vec![UnitNodeSpec::new(1, None, "CustomRoot", None)];
    assert_eq!(
        UnitHierarchyIndex::build_default(&missing_root),
        Err(UnitHierarchyError::RootUnitMissing)
    );

    let root_with_parent = vec![
        UnitNodeSpec::new(0, Some(1), "Root", None),
        UnitNodeSpec::new(1, None, "Other", None),
    ];
    assert_eq!(
        UnitHierarchyIndex::build_default(&root_with_parent),
        Err(UnitHierarchyError::RootHasParent {
            id: 0,
            parent_id: 1
        })
    );

    let multi_root = vec![
        UnitNodeSpec::new(0, None, "RootA", None),
        UnitNodeSpec::new(1, None, "RootB", None),
    ];
    assert_eq!(
        UnitHierarchyIndex::build_default(&multi_root),
        Err(UnitHierarchyError::MultipleRoots {
            root_ids: vec![0, 1]
        })
    );
}

#[test]
fn allows_custom_multi_root_when_configured() -> Result<(), String> {
    let config = HierarchyConfig {
        require_root_unit_id_zero: false,
        reject_multiple_roots: false,
        path_separator: "::".to_string(),
        ..HierarchyConfig::default()
    };
    let nodes = vec![
        UnitNodeSpec::new(10, None, "BankA", None),
        UnitNodeSpec::new(11, Some(10), "SubA", None),
        UnitNodeSpec::new(20, None, "BankB", None),
    ];
    let idx = UnitHierarchyIndex::build(&nodes, config).map_err(|e| e.to_string())?;
    assert_eq!(idx.root_id(), UnitId(10));
    assert_eq!(idx.folded_path(UnitId(11)), Some("BankA::SubA"));
    assert_eq!(
        idx.lowest_common_ancestor(UnitId(11), UnitId(20))
            .map_err(|e| e.to_string())?,
        None
    );
    Ok(())
}

#[test]
fn enforces_depth_and_sibling_name_limits() {
    let nodes = vec![
        UnitNodeSpec::new(0, None, "Root", None),
        UnitNodeSpec::new(1, Some(0), "L1", None),
        UnitNodeSpec::new(2, Some(1), "L2", None),
    ];
    let depth_cfg = HierarchyConfig {
        max_depth: 1,
        ..HierarchyConfig::default()
    };
    assert_eq!(
        UnitHierarchyIndex::build(&nodes, depth_cfg),
        Err(UnitHierarchyError::MaxDepthExceeded {
            id: 2,
            depth: 2,
            max_depth: 1
        })
    );

    let dup_siblings = vec![
        UnitNodeSpec::new(0, None, "Root", None),
        UnitNodeSpec::new(1, Some(0), "Gain", None),
        UnitNodeSpec::new(2, Some(0), "Gain", None),
    ];
    let unique_cfg = HierarchyConfig {
        require_unique_sibling_names: true,
        ..HierarchyConfig::default()
    };
    assert_eq!(
        UnitHierarchyIndex::build(&dup_siblings, unique_cfg),
        Err(UnitHierarchyError::DuplicateSiblingName {
            parent_id: Some(0),
            name: "Gain".to_string(),
            first_id: 1,
            second_id: 2
        })
    );
}

#[test]
fn validates_inputs_and_orphans() {
    assert_eq!(
        UnitHierarchyIndex::build_default(&[]),
        Err(UnitHierarchyError::EmptyUnitList)
    );
    let empty_sep = HierarchyConfig {
        path_separator: String::new(),
        ..HierarchyConfig::default()
    };
    assert_eq!(
        UnitHierarchyIndex::build(&sample_tree(), empty_sep),
        Err(UnitHierarchyError::EmptyPathSeparator)
    );
    let neg_id = vec![UnitNodeSpec::new(-2, None, "Bad", None)];
    assert_eq!(
        UnitHierarchyIndex::build_default(&neg_id),
        Err(UnitHierarchyError::InvalidUnitId { id: -2 })
    );
    let neg_prog = vec![UnitNodeSpec::new(0, None, "Root", Some(-5))];
    assert_eq!(
        UnitHierarchyIndex::build_default(&neg_prog),
        Err(UnitHierarchyError::InvalidProgramListId {
            id: 0,
            program_list_id: -5
        })
    );
    let dup_id = vec![
        UnitNodeSpec::new(0, None, "Root", None),
        UnitNodeSpec::new(0, None, "Dup", None),
    ];
    assert_eq!(
        UnitHierarchyIndex::build_default(&dup_id),
        Err(UnitHierarchyError::DuplicateUnitId { id: 0 })
    );
    let orphan = vec![
        UnitNodeSpec::new(0, None, "Root", None),
        UnitNodeSpec::new(5, Some(99), "Orphan", None),
    ];
    assert_eq!(
        UnitHierarchyIndex::build_default(&orphan),
        Err(UnitHierarchyError::OrphanParent {
            id: 5,
            parent_id: 99
        })
    );
    let empty_name = vec![UnitNodeSpec::new(0, None, "   ", None)];
    assert_eq!(
        UnitHierarchyIndex::build_default(&empty_name),
        Err(UnitHierarchyError::EmptyUnitName { id: 0 })
    );
}

#[test]
fn supports_queries_and_fold_visible_rows() -> Result<(), String> {
    let idx = UnitHierarchyIndex::build_default(&sample_tree()).map_err(|e| e.to_string())?;
    assert_eq!(
        idx.ancestors(UnitId(3)).map_err(|e| e.to_string())?,
        &[UnitId(0), UnitId(1), UnitId(3)]
    );
    assert_eq!(
        idx.children(UnitId(1)).map_err(|e| e.to_string())?,
        &[UnitId(3), UnitId(4)]
    );
    assert_eq!(
        idx.descendants(UnitId(0)).map_err(|e| e.to_string())?,
        vec![UnitId(1), UnitId(3), UnitId(4), UnitId(2), UnitId(5)]
    );
    assert!(
        idx.is_ancestor_of(UnitId(1), UnitId(4))
            .map_err(|e| e.to_string())?
    );
    assert!(
        !idx.is_ancestor_of(UnitId(2), UnitId(4))
            .map_err(|e| e.to_string())?
    );
    assert_eq!(
        idx.lowest_common_ancestor(UnitId(3), UnitId(4))
            .map_err(|e| e.to_string())?,
        Some(UnitId(1))
    );
    assert_eq!(
        idx.lowest_common_ancestor(UnitId(3), UnitId(5))
            .map_err(|e| e.to_string())?,
        Some(UnitId(0))
    );
    assert_eq!(
        idx.ancestors(UnitId(404)),
        Err(UnitHierarchyError::UnitNotFound { id: 404 })
    );

    let mut collapsed = BTreeSet::new();
    collapsed.insert(UnitId(1));
    let rows = idx.fold_visible_rows(&collapsed);
    let visible_ids: Vec<UnitId> = rows.iter().map(|r| r.id).collect();
    assert_eq!(
        visible_ids,
        vec![UnitId(0), UnitId(1), UnitId(2), UnitId(5)]
    );
    assert!(rows[1].has_children);
    assert!(rows[1].is_collapsed);
    assert!(!rows[2].is_collapsed);
    assert!(rows[2].has_children);
    assert!(!rows[3].has_children);
    Ok(())
}
