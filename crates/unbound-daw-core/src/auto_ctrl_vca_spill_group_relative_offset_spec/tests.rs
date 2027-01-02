use super::{
    AutomationEnvelope, AutomationPoint, MemberTrack, TrackId, VcaId, VcaMaster, VcaSpecError,
    VcaTopology, combine_gain_db,
};

fn build_demo_track(id: u64, name: &str, base_db: f64) -> Result<MemberTrack, VcaSpecError> {
    MemberTrack::new(TrackId(id), name.to_string(), base_db)
}

fn build_demo_vca(id: u64, name: &str, offset_db: f64) -> Result<VcaMaster, VcaSpecError> {
    VcaMaster::new(VcaId(id), name.to_string(), offset_db)
}

#[test]
fn validates_input_names_and_db_values() {
    assert_eq!(
        MemberTrack::new(TrackId(1), "   ".to_string(), 0.0),
        Err(VcaSpecError::EmptyName {
            label: "成员轨道"
        })
    );
    assert_eq!(
        VcaMaster::new(VcaId(1), "".to_string(), 0.0),
        Err(VcaSpecError::EmptyName {
            label: "VCA 主推子"
        })
    );
    assert!(matches!(
        MemberTrack::new(TrackId(1), "主唱".to_string(), f64::NAN),
        Err(VcaSpecError::InvalidDbValue { .. })
    ));
    assert!(matches!(
        VcaMaster::new(VcaId(1), "编组".to_string(), f64::INFINITY),
        Err(VcaSpecError::InvalidDbValue { .. })
    ));
    assert_eq!(combine_gain_db(-6.0, -3.5), -9.5);
    assert_eq!(combine_gain_db(f64::NEG_INFINITY, 12.0), f64::NEG_INFINITY);
    assert_eq!(combine_gain_db(3.0, f64::NEG_INFINITY), f64::NEG_INFINITY);
}

#[test]
fn rejects_self_parent_and_multi_hop_cycles() -> Result<(), VcaSpecError> {
    let mut topo = VcaTopology::new();
    topo.add_vca(build_demo_vca(1, "VCA-A", -2.0)?)?;
    topo.add_vca(build_demo_vca(2, "VCA-B", -3.0)?)?;
    topo.add_vca(build_demo_vca(3, "VCA-C", 1.5)?)?;

    assert_eq!(
        topo.set_vca_parent(VcaId(1), Some(VcaId(1))),
        Err(VcaSpecError::SelfParentCycle(1))
    );
    topo.set_vca_parent(VcaId(2), Some(VcaId(1)))?;
    topo.set_vca_parent(VcaId(3), Some(VcaId(2)))?;

    let err = topo.set_vca_parent(VcaId(1), Some(VcaId(3)));
    assert_eq!(
        err,
        Err(VcaSpecError::CycleDetected {
            vca_id: 1,
            ancestor_id: 1
        })
    );
    assert_eq!(topo.vca(VcaId(1)).and_then(|v| v.parent_vca), None);
    Ok(())
}

#[test]
fn enforces_max_nesting_depth() -> Result<(), VcaSpecError> {
    let mut topo = VcaTopology::with_max_depth(3);
    topo.add_vca(build_demo_vca(1, "L1", 0.0)?)?;
    topo.add_vca(build_demo_vca(2, "L2", 0.0)?)?;
    topo.add_vca(build_demo_vca(3, "L3", 0.0)?)?;
    topo.add_vca(build_demo_vca(4, "L4", 0.0)?)?;

    topo.set_vca_parent(VcaId(2), Some(VcaId(1)))?;
    topo.set_vca_parent(VcaId(3), Some(VcaId(2)))?;
    let err = topo.set_vca_parent(VcaId(4), Some(VcaId(3)));
    assert_eq!(
        err,
        Err(VcaSpecError::MaxNestingDepthExceeded {
            vca_id: 4,
            depth: 4,
            max_depth: 3
        })
    );
    Ok(())
}

#[test]
fn computes_nested_relative_gain_and_neg_inf_mute_priority() -> Result<(), VcaSpecError> {
    let mut topo = VcaTopology::new();
    topo.add_track(build_demo_track(10, "底鼓", -4.0)?)?;
    topo.add_track(build_demo_track(11, "军鼓", -6.0)?)?;

    topo.add_vca(build_demo_vca(1, "总控", -2.0)?)?;
    topo.add_vca(build_demo_vca(2, "鼓组", -3.5)?)?;
    topo.set_vca_parent(VcaId(2), Some(VcaId(1)))?;
    topo.assign_track_to_vca(VcaId(2), TrackId(10))?;
    topo.assign_track_to_vca(VcaId(2), TrackId(11))?;

    let report = topo.effective_track_gain(TrackId(10))?;
    assert_eq!(report.vca_chain, vec![VcaId(2), VcaId(1)]);
    assert!((report.combined_vca_offset_db - (-5.5)).abs() < 1e-9);
    assert!((report.effective_gain_db - (-9.5)).abs() < 1e-9);
    assert!(!report.muted_by_track);
    assert_eq!(report.muted_by_vca, None);

    if let Some(root) = topo.vca_mut(VcaId(1)) {
        root.muted = true;
    }
    let muted_report = topo.effective_track_gain(TrackId(10))?;
    assert_eq!(muted_report.effective_gain_db, f64::NEG_INFINITY);
    assert_eq!(muted_report.muted_by_vca, Some(VcaId(1)));
    Ok(())
}

#[test]
fn filters_spill_view_direct_and_recursive() -> Result<(), VcaSpecError> {
    let mut topo = VcaTopology::new();
    for (id, name) in [(1, "底鼓"), (2, "军鼓"), (3, "沙锤"), (4, "人声")] {
        topo.add_track(build_demo_track(id, name, -3.0)?)?;
    }
    topo.add_vca(build_demo_vca(10, "节奏总控", 0.0)?)?;
    topo.add_vca(build_demo_vca(20, "打击乐子组", 0.0)?)?;
    topo.add_vca(build_demo_vca(30, "主唱组", 0.0)?)?;
    topo.set_vca_parent(VcaId(20), Some(VcaId(10)))?;

    topo.assign_track_to_vca(VcaId(10), TrackId(1))?;
    topo.assign_track_to_vca(VcaId(20), TrackId(2))?;
    topo.assign_track_to_vca(VcaId(20), TrackId(3))?;
    topo.assign_track_to_vca(VcaId(30), TrackId(4))?;

    let direct = topo.spill_view(VcaId(10), false)?;
    assert_eq!(direct.included_vcas, vec![VcaId(10)]);
    assert_eq!(direct.included_tracks, vec![TrackId(1)]);

    let recursive = topo.spill_view(VcaId(10), true)?;
    assert_eq!(recursive.included_vcas, vec![VcaId(10), VcaId(20)]);
    assert_eq!(
        recursive.included_tracks,
        vec![TrackId(1), TrackId(2), TrackId(3)]
    );
    Ok(())
}

#[test]
fn envelope_rejects_unsorted_ticks_and_interpolates() -> Result<(), VcaSpecError> {
    let bad = AutomationEnvelope::from_points(vec![
        AutomationPoint { tick: 100, db: 0.0 },
        AutomationPoint {
            tick: 100,
            db: -3.0,
        },
    ]);
    assert_eq!(
        bad,
        Err(VcaSpecError::NonMonotonicEnvelopeTick {
            previous_tick: 100,
            current_tick: 100
        })
    );

    let env = AutomationEnvelope::from_points(vec![
        AutomationPoint { tick: 0, db: -6.0 },
        AutomationPoint { tick: 200, db: 6.0 },
    ])?;
    assert!((env.sample_db(0) - (-6.0)).abs() < 1e-9);
    assert!((env.sample_db(100) - 0.0).abs() < 1e-9);
    assert!((env.sample_db(200) - 6.0).abs() < 1e-9);
    assert!((env.sample_db(500) - 6.0).abs() < 1e-9);
    Ok(())
}

#[test]
fn coalesce_merges_envelopes_and_resets_master_to_zero() -> Result<(), VcaSpecError> {
    let mut topo = VcaTopology::new();
    let mut lead = build_demo_track(1, "主旋律", -5.0)?;
    lead.envelope = AutomationEnvelope::from_points(vec![
        AutomationPoint { tick: 0, db: 0.0 },
        AutomationPoint {
            tick: 200,
            db: -4.0,
        },
    ])?;
    topo.add_track(lead)?;

    let mut group = build_demo_vca(10, "乐器组", 2.0)?;
    group.envelope = AutomationEnvelope::from_points(vec![
        AutomationPoint {
            tick: 100,
            db: -3.0,
        },
        AutomationPoint {
            tick: 200,
            db: -1.0,
        },
    ])?;
    topo.add_vca(group)?;
    topo.assign_track_to_vca(VcaId(10), TrackId(1))?;

    let before_0 = topo.effective_track_gain_at_tick(TrackId(1), 0)?;
    let before_100 = topo.effective_track_gain_at_tick(TrackId(1), 100)?;
    let before_200 = topo.effective_track_gain_at_tick(TrackId(1), 200)?;

    let report = topo.coalesce_vca(VcaId(10))?;
    assert!(report.master_reset_to_zero);
    assert_eq!(report.affected_tracks, vec![TrackId(1)]);
    assert_eq!(report.merged_point_count, 3);

    if let Some(master) = topo.vca(VcaId(10)) {
        assert_eq!(master.master_offset_db, 0.0);
        assert!(master.envelope.is_empty());
        assert!(!master.muted);
    }

    let after_0 = topo.effective_track_gain_at_tick(TrackId(1), 0)?;
    let after_100 = topo.effective_track_gain_at_tick(TrackId(1), 100)?;
    let after_200 = topo.effective_track_gain_at_tick(TrackId(1), 200)?;

    assert!((before_0 - after_0).abs() < 1e-9);
    assert!((before_100 - after_100).abs() < 1e-9);
    assert!((before_200 - after_200).abs() < 1e-9);
    Ok(())
}

#[test]
fn coalesce_propagates_mute_to_members_and_child_vca() -> Result<(), VcaSpecError> {
    let mut topo = VcaTopology::new();
    topo.add_track(build_demo_track(1, "轨道甲", -2.0)?)?;
    topo.add_vca(build_demo_vca(1, "父级", -3.0)?)?;
    let mut child = build_demo_vca(2, "子级", -1.0)?;
    child.parent_vca = Some(VcaId(1));
    topo.add_vca(child)?;
    topo.assign_track_to_vca(VcaId(2), TrackId(1))?;

    if let Some(parent) = topo.vca_mut(VcaId(1)) {
        parent.muted = true;
    }
    let report = topo.coalesce_vca(VcaId(1))?;
    assert_eq!(report.affected_child_vcas, vec![VcaId(2)]);
    assert_eq!(topo.vca(VcaId(1)).map(|v| v.muted), Some(false));
    assert_eq!(topo.vca(VcaId(2)).map(|v| v.muted), Some(true));
    assert_eq!(
        topo.effective_track_gain(TrackId(1))
            .map(|r| r.effective_gain_db),
        Ok(f64::NEG_INFINITY)
    );
    Ok(())
}
