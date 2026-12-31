use super::*;

fn sample_spec() -> TrackFolderSpec {
    let mut spec = TrackFolderSpec::new();
    spec.add_track(TrackFolderNode::new(TrackId(1), "鼓组", TrackKind::Folder).with_order(0))
        .expect("创建鼓组文件夹失败");
    spec.add_track(
        TrackFolderNode::new(TrackId(2), "底鼓", TrackKind::Audio)
            .with_parent(TrackId(1))
            .with_order(0),
    )
    .expect("创建底鼓轨失败");
    spec.add_track(
        TrackFolderNode::new(TrackId(3), "军鼓", TrackKind::Audio)
            .with_parent(TrackId(1))
            .with_order(1),
    )
    .expect("创建军鼓轨失败");
    spec.add_track(
        TrackFolderNode::new(TrackId(4), "合成器组", TrackKind::Folder)
            .with_parent(TrackId(1))
            .with_order(2),
    )
    .expect("创建嵌套合成器组失败");
    spec.add_track(
        TrackFolderNode::new(TrackId(5), "主音合成器", TrackKind::Instrument)
            .with_parent(TrackId(4))
            .with_order(0),
    )
    .expect("创建主音合成器轨失败");
    spec.add_track(TrackFolderNode::new(TrackId(6), "人声", TrackKind::Audio).with_order(1))
        .expect("创建人声轨失败");
    spec
}

#[test]
fn add_track_validates_constraints() {
    let mut spec = TrackFolderSpec::with_max_depth(1);
    assert_eq!(
        spec.add_track(TrackFolderNode::new(TrackId(1), "   ", TrackKind::Audio)),
        Err(FolderSpecError::EmptyTrackName)
    );
    assert_eq!(
        spec.add_track(
            TrackFolderNode::new(TrackId(1), "底鼓", TrackKind::Audio).with_heights(0, 0)
        ),
        Err(FolderSpecError::InvalidTrackHeight {
            track_id: 1,
            height_px: 0,
        })
    );
    assert_eq!(
        spec.add_track(
            TrackFolderNode::new(TrackId(1), "底鼓", TrackKind::Audio).with_heights(40, 80)
        ),
        Err(FolderSpecError::InvalidTrackHeight {
            track_id: 1,
            height_px: 80,
        })
    );
    spec.add_track(TrackFolderNode::new(
        TrackId(1),
        "根文件夹",
        TrackKind::Folder,
    ))
    .expect("添加根文件夹失败");
    assert_eq!(
        spec.add_track(TrackFolderNode::new(TrackId(1), "重复", TrackKind::Audio)),
        Err(FolderSpecError::DuplicateTrackId(1))
    );
    assert_eq!(
        spec.add_track(
            TrackFolderNode::new(TrackId(2), "子轨", TrackKind::Audio).with_parent(TrackId(99))
        ),
        Err(FolderSpecError::ParentNotFound(99))
    );
    assert_eq!(
        spec.add_track(
            TrackFolderNode::new(TrackId(2), "自引用", TrackKind::Folder).with_parent(TrackId(2))
        ),
        Err(FolderSpecError::SelfParent(2))
    );
    spec.add_track(
        TrackFolderNode::new(TrackId(2), "子文件夹", TrackKind::Folder).with_parent(TrackId(1)),
    )
    .expect("添加一级子文件夹失败");
    assert_eq!(
        spec.add_track(
            TrackFolderNode::new(TrackId(3), "超深轨", TrackKind::Audio).with_parent(TrackId(2))
        ),
        Err(FolderSpecError::InvalidDepth {
            track_id: 3,
            depth: 2,
            max_depth: 1,
        })
    );
}

#[test]
fn collapse_and_minimize_control_visibility_and_offsets() {
    let mut spec = sample_spec();
    let expanded_rows = spec.compute_visible_rows();
    assert_eq!(expanded_rows.len(), 6);
    assert_eq!(spec.total_visible_height_px(), 6 * 64);

    spec.set_collapse_state(TrackId(1), FolderCollapseState::Minimized)
        .expect("最小化鼓组失败");
    let min_rows = spec.compute_visible_rows();
    assert_eq!(min_rows.len(), 6);
    assert_eq!(min_rows[0].effective_height_px, 24);
    assert_eq!(min_rows[1].y_offset_px, 24);
    assert_eq!(spec.total_visible_height_px(), 24 + 5 * 64);

    let next = spec.toggle_collapse(TrackId(1)).expect("切换折叠失败");
    assert_eq!(next, FolderCollapseState::Expanded);

    let next = spec.toggle_collapse(TrackId(1)).expect("再次折叠失败");
    assert_eq!(next, FolderCollapseState::Collapsed);
    let collapsed_rows = spec.compute_visible_rows();
    assert_eq!(collapsed_rows.len(), 2);
    assert_eq!(collapsed_rows[0].track_id, TrackId(1));
    assert_eq!(collapsed_rows[0].hidden_descendant_count, 4);
    assert_eq!(collapsed_rows[1].track_id, TrackId(6));
    assert_eq!(collapsed_rows[1].y_offset_px, 64);
}

#[test]
fn linked_selection_propagates_down_and_up() {
    let mut spec = sample_spec();
    let changed = spec
        .set_track_selected(TrackId(1), true)
        .expect("选中鼓组文件夹失败");
    assert_eq!(
        changed,
        vec![TrackId(1), TrackId(2), TrackId(3), TrackId(4), TrackId(5)]
    );

    spec.set_collapse_state(TrackId(4), FolderCollapseState::Collapsed)
        .expect("折叠合成器组失败");
    let summary = spec.selection_summary();
    assert_eq!(summary.visible_selected_count, 4);
    assert_eq!(summary.hidden_selected_count, 1);
    assert_eq!(summary.fully_selected_folders, vec![TrackId(1), TrackId(4)]);
    assert!(summary.partially_selected_folders.is_empty());

    spec.set_track_selected(TrackId(2), false)
        .expect("取消选中底鼓失败");
    let after_partial = spec.selection_summary();
    assert_eq!(after_partial.partially_selected_folders, vec![TrackId(1)]);

    spec.set_track_selected(TrackId(3), false)
        .expect("取消选中军鼓失败");
    spec.set_track_selected(TrackId(4), false)
        .expect("取消选中合成器组失败");
    let after_empty = spec.selection_summary();
    assert!(after_empty.selected_ids.is_empty());
}

#[test]
fn independent_selection_mode_does_not_propagate() {
    let mut spec = sample_spec();
    spec.set_selection_link(TrackId(1), SelectionLinkMode::Independent)
        .expect("设置独立选择模式失败");
    let changed = spec
        .set_track_selected(TrackId(1), true)
        .expect("选中独立文件夹失败");
    assert_eq!(changed, vec![TrackId(1)]);
    assert!(!spec.node(TrackId(2)).expect("缺少底鼓节点").selected);

    let exclusive = spec.select_exclusive(TrackId(6)).expect("独占选择人声失败");
    assert_eq!(exclusive, vec![TrackId(1), TrackId(6)]);
    assert!(!spec.node(TrackId(1)).expect("缺少鼓组节点").selected);
    assert!(spec.node(TrackId(6)).expect("缺少人声节点").selected);
}

#[test]
fn reparent_detects_cycles_and_enforces_depth_limit() {
    let mut spec = sample_spec();
    assert_eq!(
        spec.reparent_track(TrackId(1), Some(TrackId(4))),
        Err(FolderSpecError::CycleDetected {
            track_id: 1,
            parent_id: 4,
        })
    );
    assert_eq!(
        spec.reparent_track(TrackId(6), Some(TrackId(2))),
        Err(FolderSpecError::ParentNotFolder(2))
    );
    spec.reparent_track(TrackId(6), Some(TrackId(4)))
        .expect("移动人声到合成器组失败");
    assert_eq!(spec.depth_of(TrackId(6)), Ok(2));
    assert_eq!(
        spec.ancestors_of(TrackId(6)),
        Ok(vec![TrackId(4), TrackId(1)])
    );
    spec.validate_invariants().expect("结构不变量校验失败");
}

#[test]
fn reorder_and_remove_and_mute_solo_propagation() {
    let mut spec = sample_spec();
    assert!(
        spec.reorder_siblings(Some(TrackId(1)), &[TrackId(2), TrackId(3)])
            .is_err()
    );
    spec.reorder_siblings(Some(TrackId(1)), &[TrackId(4), TrackId(3), TrackId(2)])
        .expect("重排鼓组子轨道失败");
    assert_eq!(
        spec.children_of(Some(TrackId(1))),
        vec![TrackId(4), TrackId(3), TrackId(2)]
    );

    spec.set_track_muted(TrackId(1), true)
        .expect("设置文件夹静音失败");
    spec.set_track_solo(TrackId(4), true)
        .expect("设置子文件夹独奏失败");
    let rows = spec.compute_visible_rows();
    let synth_row = rows
        .iter()
        .find(|row| row.track_id == TrackId(5))
        .expect("缺少主音合成器可见行");
    assert!(synth_row.effective_muted);
    assert!(synth_row.effective_solo);

    assert_eq!(
        spec.remove_track(TrackId(1), false),
        Err(FolderSpecError::FolderNotEmpty(1))
    );
    let removed = spec
        .remove_track(TrackId(4), true)
        .expect("级联移除合成器组失败");
    assert_eq!(removed, vec![TrackId(5), TrackId(4)]);
    assert_eq!(spec.len(), 4);
    assert_eq!(
        FolderSpecError::EmptyTrackName.to_string(),
        "轨道名称不能为空"
    );
}
