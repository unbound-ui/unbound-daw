use super::*;

fn sample_pane(id: u64, kind: PanelKind, title: &str) -> PaneDescriptor {
    PaneDescriptor {
        id: PaneId(id),
        kind,
        title: title.to_string(),
        visible: true,
        pinned: false,
        closable: true,
        min_width_px: 100,
        min_height_px: 80,
        max_width_px: 0,
        max_height_px: 0,
        scroll_x: 0,
        scroll_y: 0,
        zoom_permille: 1000,
    }
}

fn sample_layout() -> DockLayoutDocument {
    let mut panes = BTreeMap::new();
    panes.insert(
        PaneId(1),
        sample_pane(1, PanelKind::Arrangement, "编排视图"),
    );
    panes.insert(
        PaneId(2),
        sample_pane(2, PanelKind::Browser, "素材浏览器|音频"),
    );
    panes.insert(PaneId(3), sample_pane(3, PanelKind::Mixer, "混音台"));
    panes.insert(PaneId(4), sample_pane(4, PanelKind::Inspector, "检查器"));
    panes.insert(
        PaneId(5),
        sample_pane(5, PanelKind::SpectrumAnalyzer, "频谱仪"),
    );

    let mut dock_pins = BTreeMap::new();
    dock_pins.insert(DockSlotSide::Left, PaneId(2));
    dock_pins.insert(DockSlotSide::Bottom, PaneId(3));

    let mut metadata = BTreeMap::new();
    metadata.insert("theme".to_string(), "dark\\high".to_string());
    metadata.insert("note".to_string(), "第一行\n第二行".to_string());

    let root = LayoutNode::Split(SplitNode {
        id: NodeId(100),
        axis: SplitAxis::Horizontal,
        ratio_bp: 2500,
        divider_locked: false,
        first: Box::new(LayoutNode::TabGroup(TabGroupNode {
            id: NodeId(101),
            tabs: vec![PaneId(2), PaneId(4)],
            active_tab_index: 0,
            collapsed: false,
            tab_bar_position: TabBarPosition::Top,
            lock_order: false,
        })),
        second: Box::new(LayoutNode::Split(SplitNode {
            id: NodeId(102),
            axis: SplitAxis::Vertical,
            ratio_bp: 6500,
            divider_locked: false,
            first: Box::new(LayoutNode::TabGroup(TabGroupNode {
                id: NodeId(103),
                tabs: vec![PaneId(1)],
                active_tab_index: 0,
                collapsed: false,
                tab_bar_position: TabBarPosition::Top,
                lock_order: true,
            })),
            second: Box::new(LayoutNode::TabGroup(TabGroupNode {
                id: NodeId(104),
                tabs: vec![PaneId(3)],
                active_tab_index: 0,
                collapsed: false,
                tab_bar_position: TabBarPosition::Bottom,
                lock_order: false,
            })),
        })),
    });

    let floating_windows = vec![FloatingWindowSpec {
        id: FloatingWindowId(10),
        title: "独立分析窗".to_string(),
        root: LayoutNode::TabGroup(TabGroupNode {
            id: NodeId(201),
            tabs: vec![PaneId(5)],
            active_tab_index: 0,
            collapsed: false,
            tab_bar_position: TabBarPosition::Top,
            lock_order: false,
        }),
        rect: WindowRect {
            x: 120,
            y: 80,
            width: 640,
            height: 400,
        },
        display_id: 1,
        always_on_top: true,
        opacity_permille: 950,
        minimized: false,
    }];

    DockLayoutDocument {
        version: LayoutVersion::current(),
        name: "默认混音工作区".to_string(),
        root,
        panes,
        floating_windows,
        dock_pins,
        active_pane: Some(PaneId(1)),
        metadata,
    }
}

#[test]
fn round_trip_serialization_preserves_full_document() {
    let policy = LayoutPolicy::standard();
    let doc = sample_layout();
    let encoded = match serialize_layout(&doc, &policy) {
        Ok(text) => text,
        Err(err) => {
            assert!(false, "序列化失败：{}", err);
            return;
        }
    };
    let decoded = match deserialize_layout(&encoded, &policy) {
        Ok(value) => value,
        Err(err) => {
            assert!(false, "反序列化失败：{}", err);
            return;
        }
    };
    assert_eq!(doc, decoded);
    let metrics = match validate_layout(&decoded, &policy) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "校验失败：{}", err);
            return;
        }
    };
    assert_eq!(metrics.pane_count, 5);
    assert_eq!(metrics.floating_count, 1);
    assert_eq!(metrics.split_count, 2);
    assert_eq!(metrics.tab_group_count, 4);
    assert_eq!(metrics.max_depth, 3);
    let summary = format_layout_summary(&decoded, &metrics);
    assert!(summary.contains("默认混音工作区"));
}

#[test]
fn recovery_falls_back_on_checksum_tampering() {
    let policy = LayoutPolicy::standard();
    let doc = sample_layout();
    let encoded = match serialize_layout(&doc, &policy) {
        Ok(text) => text,
        Err(err) => {
            assert!(false, "序列化失败：{}", err);
            return;
        }
    };
    let tampered = encoded.replace("默认混音工作区", "被篡改工作区");
    let outcome = recover_layout(&tampered, &doc, &policy);
    assert!(outcome.used_fallback);
    assert_eq!(outcome.reason, Some(RecoveryReason::ChecksumMismatch));
    assert_eq!(outcome.document, doc);
    let msg = match outcome.diagnostic {
        Some(text) => text,
        None => String::new(),
    };
    assert!(msg.contains("校验和不匹配"));
}

#[test]
fn recovery_falls_back_on_incompatible_version() {
    let policy = LayoutPolicy::standard();
    let doc = sample_layout();
    let mut bad_doc = doc.clone();
    bad_doc.version = LayoutVersion { major: 2, minor: 0 };
    let encoded = match serialize_layout(&bad_doc, &policy) {
        Ok(text) => text,
        Err(err) => {
            assert!(false, "序列化失败：{}", err);
            return;
        }
    };
    let outcome = recover_layout(&encoded, &doc, &policy);
    assert!(outcome.used_fallback);
    assert_eq!(outcome.reason, Some(RecoveryReason::IncompatibleVersion));
    assert_eq!(outcome.document, doc);
}

#[test]
fn geometry_solver_respects_divider_and_min_sizes() {
    let policy = LayoutPolicy::standard();
    let doc = sample_layout();
    let viewport = WindowRect {
        x: 0,
        y: 0,
        width: 1600,
        height: 900,
    };
    let (node_rects, pane_rects) = match compute_layout_geometry(&doc, viewport, 4, &policy) {
        Ok(pair) => pair,
        Err(err) => {
            assert!(false, "几何计算失败：{}", err);
            return;
        }
    };
    let left_rect = match node_rects.get(&NodeId(101)) {
        Some(r) => *r,
        None => {
            assert!(false, "缺少左侧标签组矩形");
            return;
        }
    };
    let right_rect = match node_rects.get(&NodeId(102)) {
        Some(r) => *r,
        None => {
            assert!(false, "缺少右侧分屏矩形");
            return;
        }
    };
    assert_eq!(left_rect.width + 4 + right_rect.width, 1600);
    assert_eq!(left_rect.height, 900);
    assert!(pane_rects.contains_key(&PaneId(1)));
    assert!(pane_rects.contains_key(&PaneId(2)));
    assert!(pane_rects.contains_key(&PaneId(3)));
    assert!(!pane_rects.contains_key(&PaneId(4)));
    assert!(pane_rects.contains_key(&PaneId(5)));
}

#[test]
fn split_close_ratio_and_diff_operations() {
    let policy = LayoutPolicy::standard();
    let before = sample_layout();
    let mut after = before.clone();

    let new_pane = sample_pane(6, PanelKind::PluginRack, "插件机架");
    if let Err(err) = split_group_with_new_pane(
        &mut after,
        NodeId(103),
        NodeId(105),
        NodeId(106),
        SplitAxis::Horizontal,
        5000,
        new_pane,
        false,
        &policy,
    ) {
        assert!(false, "拆分失败：{}", err);
        return;
    }
    if let Err(err) = set_split_ratio(&mut after, NodeId(100), 3000, &policy) {
        assert!(false, "调整分屏比例失败：{}", err);
        return;
    }
    if let Err(err) = close_pane(&mut after, PaneId(5), &policy) {
        assert!(false, "关闭浮动面板失败：{}", err);
        return;
    }
    let diff = diff_layouts(&before, &after);
    assert!(diff.added_panes.contains(&PaneId(6)));
    assert!(diff.removed_panes.contains(&PaneId(5)));
    assert!(diff.changed_splits.contains(&NodeId(100)));
    assert!(diff.changed_splits.contains(&NodeId(105)));
    assert!(diff.root_changed);
    assert!(diff.floating_changed);
    assert!(after.floating_windows.is_empty());
}

#[test]
fn validation_rejects_duplicate_and_out_of_bounds_state() {
    let policy = LayoutPolicy::standard();
    let mut bad_ratio = sample_layout();
    if let LayoutNode::Split(ref mut split) = bad_ratio.root {
        split.ratio_bp = 100;
    }
    let err = match validate_layout(&bad_ratio, &policy) {
        Ok(_) => {
            assert!(false, "应当拒绝越界分屏比例");
            return;
        }
        Err(e) => e,
    };
    assert!(err.to_string().contains("超出策略范围"));

    let mut bad_dup = sample_layout();
    if let LayoutNode::Split(ref mut split) = bad_dup.root
        && let LayoutNode::TabGroup(ref mut group) = *split.first
    {
        group.tabs.push(PaneId(1));
    }
    let err2 = match validate_layout(&bad_dup, &policy) {
        Ok(_) => {
            assert!(false, "应当拒绝重复挂载面板");
            return;
        }
        Err(e) => e,
    };
    assert!(err2.to_string().contains("重复挂载"));
}

#[test]
fn recovery_falls_back_on_corrupted_header() {
    let policy = LayoutPolicy::standard();
    let fallback = sample_layout();
    let outcome = recover_layout("INVALID\nCHECKSUM|0000000000000000\n", &fallback, &policy);
    assert!(outcome.used_fallback);
    assert_eq!(outcome.reason, Some(RecoveryReason::ChecksumMismatch));
    let outcome2 = recover_layout("只有一行内容", &fallback, &policy);
    assert!(outcome2.used_fallback);
    assert_eq!(outcome2.reason, Some(RecoveryReason::CorruptedFormat));
}

#[test]
fn close_pane_promotes_sibling_when_group_becomes_empty() {
    let policy = LayoutPolicy::standard();
    let mut doc = sample_layout();
    if let Err(err) = close_pane(&mut doc, PaneId(3), &policy) {
        assert!(false, "关闭混音台失败：{}", err);
        return;
    }
    let metrics = match validate_layout(&doc, &policy) {
        Ok(m) => m,
        Err(err) => {
            assert!(false, "关闭后校验失败：{}", err);
            return;
        }
    };
    assert_eq!(metrics.split_count, 1);
    assert_eq!(metrics.tab_group_count, 3);
    assert_eq!(metrics.pane_count, 4);
}
