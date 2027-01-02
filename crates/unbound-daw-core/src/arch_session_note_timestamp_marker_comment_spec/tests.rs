use super::*;

fn setup_store() -> SessionNoteStore {
    let mut store = match SessionNoteStore::with_defaults("sess_01", "专辑母带审校", 600_000)
    {
        Ok(s) => s,
        Err(_) => SessionNoteStore {
            session_id: String::new(),
            session_title: String::new(),
            frame_rate: FrameRate::fps_24(),
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            duration_ms: 1000,
            collaborators: BTreeMap::new(),
            markers: BTreeMap::new(),
            threads: BTreeMap::new(),
            audit_log: Vec::new(),
            next_seq: 1,
        },
    };
    for (id, name, role, color) in [
        ("owner", "林总监", CollaboratorRole::Owner, "#112233"),
        ("prod", "陈制作", CollaboratorRole::Producer, "#223344"),
        ("mix", "周混音", CollaboratorRole::MixingEngineer, "#334455"),
        ("rev", "郑审校", CollaboratorRole::Reviewer, "#445566"),
        ("guest", "访客", CollaboratorRole::GuestViewer, "#556677"),
    ] {
        if let Ok(m) = Collaborator::new(id, name, role, color) {
            assert!(store.add_collaborator(m, 100).is_ok());
        }
    }
    store
}

fn anchor(start: u64, end: u64) -> TimestampAnchor {
    TimestampAnchor::new_range(
        start,
        end,
        FrameRate::fps_24(),
        DEFAULT_SAMPLE_RATE_HZ,
        AnchorTarget::TimelineRange,
    )
    .unwrap_or(TimestampAnchor {
        start_ms: start,
        end_ms: end,
        frame_rate: FrameRate::fps_24(),
        sample_offset: 0,
        target: AnchorTarget::TimelinePoint,
    })
}

#[test]
fn test_timecode_ndf_and_df_roundtrip() {
    let fps24 = FrameRate::fps_24();
    let tc = SmpteTimecode::from_millis(65_500, fps24);
    assert!(tc.is_ok());
    if let Ok(t) = tc {
        assert_eq!(t.format_canonical(), "00:01:05:12");
        assert_eq!(SmpteTimecode::parse("00:01:05:12", fps24), Ok(t));
        assert_eq!(t.to_millis(fps24), Ok(65_500));
        assert_eq!(t.to_samples(48_000, fps24), Ok(3_144_000));
    }
    let df = FrameRate::fps_29_97_df();
    assert_eq!(df.drop_per_min(), 2);
    assert!(SmpteTimecode::parse("00:01:00;00", df).is_err());
    assert!(SmpteTimecode::parse("00:01:00;02", df).is_ok());
    assert!(SmpteTimecode::parse("00:10:00;00", df).is_ok());
    assert!(FrameRate::custom(24, 1, true).is_err());
}

#[test]
fn test_anchor_and_shift() {
    assert!(
        TimestampAnchor::new_range(
            500,
            100,
            FrameRate::fps_24(),
            48_000,
            AnchorTarget::TimelineRange
        )
        .is_err()
    );
    let a = anchor(1000, 3000);
    let b = anchor(2500, 2600);
    assert!(a.overlaps(&b));
    assert!(a.contains_ms(2500));
    assert_eq!(a.duration_ms(), 2000);
    assert!(a.to_timecode_span().is_ok());
    let shifted = a.shift_by_ms(500, 48_000);
    assert!(shifted.is_ok());
    if let Ok(s) = shifted {
        assert_eq!((s.start_ms, s.end_ms), (1500, 3500));
    }
}

#[test]
fn test_collaborator_rbac() {
    let mut store = setup_store();
    assert!(
        store
            .create_marker(
                "m_guest",
                "无权",
                MarkerKind::Note,
                NotePriority::Low,
                anchor(0, 100),
                &[],
                "guest",
                1
            )
            .is_err()
    );
    assert!(
        store
            .set_collaborator_active("mix", "guest", false, 2)
            .is_err()
    );
    assert!(
        store
            .set_collaborator_active("owner", "guest", false, 3)
            .is_ok()
    );
    assert!(Collaborator::new("bad id", "名称", CollaboratorRole::Editor, "#112233").is_err());
    assert!(Collaborator::new("ok_id", "名称", CollaboratorRole::Editor, "112233").is_err());
}

#[test]
fn test_marker_lock_link_and_ripple() {
    let mut store = setup_store();
    assert!(
        store
            .create_marker(
                "m1",
                "低频",
                MarkerKind::MixRevision,
                NotePriority::High,
                anchor(1000, 2000),
                &["Bass".to_string()],
                "mix",
                10
            )
            .is_ok()
    );
    assert!(
        store
            .create_marker(
                "m2",
                "剪辑",
                MarkerKind::EditFix,
                NotePriority::Normal,
                anchor(3000, 3500),
                &[],
                "prod",
                11
            )
            .is_ok()
    );
    assert!(
        store
            .create_marker(
                "m3",
                "母带",
                MarkerKind::MasterCheck,
                NotePriority::Critical,
                anchor(5000, 5200),
                &[],
                "owner",
                12
            )
            .is_ok()
    );
    assert!(store.link_markers("m1", "m2", "mix", 13).is_ok());
    assert!(store.link_markers("m2", "m3", "mix", 14).is_ok());
    assert!(matches!(
        store.link_markers("m3", "m1", "mix", 15),
        Err(SessionNoteError::CycleDetected(_, _))
    ));
    assert!(store.set_marker_locked("m1", "mix", true, 16).is_ok());
    assert_eq!(store.ripple_shift_after("prod", 500, 1000, 17), Ok(2));
    assert_eq!(
        store.markers().get("m1").map(|m| m.anchor.start_ms),
        Some(1000)
    );
    assert_eq!(
        store.markers().get("m2").map(|m| m.anchor.start_ms),
        Some(4000)
    );
}

#[test]
fn test_comments_mentions_edits_and_reactions() {
    let mut store = setup_store();
    assert!(
        store
            .create_marker(
                "m1",
                "人声",
                MarkerKind::MixRevision,
                NotePriority::High,
                anchor(1000, 2000),
                &[],
                "mix",
                10
            )
            .is_ok()
    );
    assert!(
        store
            .create_thread(
                "t1",
                "m1",
                "齿音处理",
                NotePriority::High,
                Some("mix"),
                Some(9000),
                "prod",
                20
            )
            .is_ok()
    );
    assert!(
        store
            .add_comment("t1", "c1", None, "prod", "请 @mix 调整", 30)
            .is_ok()
    );
    assert!(matches!(
        store.add_comment("t1", "c_bad", None, "prod", "找 @nobody", 31),
        Err(SessionNoteError::UnresolvedMentions(_))
    ));
    assert!(
        store
            .add_comment("t1", "c2", Some("c1"), "mix", "已处理", 32)
            .is_ok()
    );
    assert!(
        store
            .edit_comment("t1", "c2", "mix", "已衰减3dB", 33)
            .is_ok()
    );
    assert!(store.edit_comment("t1", "c2", "rev", "越权", 34).is_err());
    assert!(store.add_reaction("t1", "c2", "rev", "ok", 35).is_ok());
    assert!(matches!(
        store.add_reaction("t1", "c2", "rev", "ok", 36),
        Err(SessionNoteError::DuplicateReaction(_, _))
    ));
    assert!(store.delete_comment("t1", "c2", "mix", 37).is_ok());
    assert_eq!(
        store.threads().get("t1").map(|t| t.active_comment_count()),
        Some(1)
    );
    assert!(extract_mentions("cc @mix, mail a@b.com").contains("mix"));
}

#[test]
fn test_reply_depth_limit() {
    let mut store = setup_store();
    assert!(
        store
            .create_marker(
                "m1",
                "嵌套",
                MarkerKind::Note,
                NotePriority::Low,
                anchor(0, 500),
                &[],
                "owner",
                1
            )
            .is_ok()
    );
    assert!(
        store
            .create_thread(
                "t1",
                "m1",
                "深度",
                NotePriority::Normal,
                None,
                None,
                "owner",
                2
            )
            .is_ok()
    );
    let mut prev: Option<String> = None;
    for i in 0..=MAX_REPLY_DEPTH {
        let cid = format!("c{}", i);
        assert!(
            store
                .add_comment("t1", &cid, prev.as_deref(), "owner", "回复", 10 + i as u64)
                .is_ok()
        );
        prev = Some(cid);
    }
    assert!(matches!(
        store.add_comment("t1", "c_over", prev.as_deref(), "owner", "超限", 99),
        Err(SessionNoteError::ReplyDepthExceeded(_, _))
    ));
}

#[test]
fn test_review_status_transitions() {
    let mut store = setup_store();
    assert!(
        store
            .create_marker(
                "m1",
                "底鼓",
                MarkerKind::MixRevision,
                NotePriority::High,
                anchor(0, 500),
                &[],
                "mix",
                1
            )
            .is_ok()
    );
    assert!(
        store
            .create_thread(
                "t1",
                "m1",
                "低频",
                NotePriority::High,
                Some("mix"),
                Some(8000),
                "prod",
                2
            )
            .is_ok()
    );
    assert!(matches!(
        store.transition_status("t1", ReviewStatus::NeedsChanges, "rev", "  ", None, 3),
        Err(SessionNoteError::MissingReason)
    ));
    assert!(
        store
            .transition_status("t1", ReviewStatus::InReview, "mix", "送审", Some(1), 4)
            .is_ok()
    );
    assert!(
        store
            .transition_status("t1", ReviewStatus::Approved, "mix", "自审", None, 5)
            .is_err()
    );
    assert!(
        store
            .transition_status("t1", ReviewStatus::Approved, "rev", "通过", Some(2), 6)
            .is_ok()
    );
    assert!(
        store
            .transition_status("t1", ReviewStatus::Open, "rev", "重开", None, 7)
            .is_err()
    );
    assert!(
        store
            .transition_status("t1", ReviewStatus::Open, "owner", "追加修改", None, 8)
            .is_ok()
    );
    assert!(
        store
            .transition_status("t1", ReviewStatus::Archived, "owner", "归档", None, 9)
            .is_ok()
    );
    assert!(matches!(
        store.add_comment("t1", "c_late", None, "owner", "留言", 10),
        Err(SessionNoteError::ThreadArchived(_))
    ));
}

#[test]
fn test_query_report_snapshot_and_export() {
    let mut store = setup_store();
    let s0 = store.take_snapshot();
    assert!(
        store
            .create_marker(
                "m1",
                "混音",
                MarkerKind::MixRevision,
                NotePriority::High,
                anchor(1000, 2000),
                &[],
                "mix",
                1
            )
            .is_ok()
    );
    assert!(
        store
            .create_marker(
                "m2",
                "爆音",
                MarkerKind::DeliveryBlocker,
                NotePriority::Critical,
                anchor(4000, 5000),
                &[],
                "owner",
                2
            )
            .is_ok()
    );
    assert!(
        store
            .create_thread(
                "t1",
                "m1",
                "动态压缩",
                NotePriority::High,
                Some("mix"),
                Some(3000),
                "prod",
                3
            )
            .is_ok()
    );
    assert!(
        store
            .create_thread(
                "t2",
                "m2",
                "限幅削波",
                NotePriority::Critical,
                Some("owner"),
                Some(9000),
                "prod",
                4
            )
            .is_ok()
    );
    assert!(
        store
            .transition_status("t2", ReviewStatus::Resolved, "owner", "已修复", None, 5)
            .is_ok()
    );

    let mut f = ThreadFilter::default();
    f.priority_min = Some(NotePriority::Critical);
    assert_eq!(store.query_threads(&f, SortOrder::TimestampAsc).len(), 1);
    let r = store.build_progress_report(5000);
    assert_eq!(
        (
            r.total_markers,
            r.total_threads,
            r.overdue_threads,
            r.completion_ratio_bps
        ),
        (2, 2, 1, 5000)
    );
    assert!(
        store
            .export_markdown(5000)
            .is_ok_and(|s| s.contains("专辑母带审校"))
    );
    let s1 = store.take_snapshot();
    assert!(SessionNoteStore::diff_snapshots(&s0, &s1).is_ok_and(|d| !d.is_empty()));
    assert!(
        SessionNoteError::MissingReason
            .to_string()
            .contains("状态流转")
    );
}

#[test]
fn test_reply_tree_and_audit_log() {
    let mut store = setup_store();
    assert!(
        store
            .create_marker(
                "m1",
                "主歌",
                MarkerKind::Note,
                NotePriority::Normal,
                anchor(0, 1000),
                &[],
                "owner",
                1
            )
            .is_ok()
    );
    assert!(
        store
            .create_thread(
                "t1",
                "m1",
                "树形回复",
                NotePriority::Normal,
                None,
                None,
                "owner",
                2
            )
            .is_ok()
    );
    assert!(
        store
            .add_comment("t1", "r1", None, "owner", "根评论", 3)
            .is_ok()
    );
    assert!(
        store
            .add_comment("t1", "r2", Some("r1"), "mix", "子回复", 4)
            .is_ok()
    );
    if let Some(t) = store.threads().get("t1") {
        let tree = t.build_reply_tree();
        assert_eq!(tree.len(), 1);
        assert_eq!(tree[0].comment_id, "r1");
        assert_eq!(tree[0].children.len(), 1);
        assert_eq!(tree[0].children[0].comment_id, "r2");
    }
    assert!(store.audit_log().len() >= 9);
}
