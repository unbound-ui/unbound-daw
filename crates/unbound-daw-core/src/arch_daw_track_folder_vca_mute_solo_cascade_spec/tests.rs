use super::{
    AudibilityState, CascadeError, CascadePolicy, HierarchyMixer, MuteReason, SoloMode, SoloReason,
    TrackId, TrackKind, TrackNode, VcaGroup, VcaId, diff_snapshots, render_summary_zh,
};

fn build_basic_mixer() -> Result<HierarchyMixer, CascadeError> {
    let mut mixer = HierarchyMixer::new(CascadePolicy::standard_daw(), SoloMode::SoloInPlace)?;
    mixer.add_track(TrackNode::new(TrackId(1), "主输出", TrackKind::Master)?)?;
    mixer.add_track(TrackNode::new(
        TrackId(10),
        "鼓组文件夹",
        TrackKind::Folder,
    )?)?;
    mixer.add_track(
        TrackNode::new(TrackId(11), "底鼓", TrackKind::Audio)?.with_parent(TrackId(10)),
    )?;
    mixer.add_track(
        TrackNode::new(TrackId(12), "军鼓", TrackKind::Audio)?.with_parent(TrackId(10)),
    )?;
    mixer.add_track(
        TrackNode::new(TrackId(13), "铜钹子目录", TrackKind::Folder)?.with_parent(TrackId(10)),
    )?;
    mixer.add_track(
        TrackNode::new(TrackId(14), "吊麦", TrackKind::Audio)?.with_parent(TrackId(13)),
    )?;
    mixer.add_track(TrackNode::new(TrackId(20), "贝斯", TrackKind::Audio)?)?;
    mixer.add_track(
        TrackNode::new(TrackId(30), "混响返回", TrackKind::AuxBus)?.with_solo_safe(true),
    )?;
    Ok(mixer)
}

#[test]
fn test_folder_mute_cascade_and_clear() -> Result<(), CascadeError> {
    let mut mixer = build_basic_mixer()?;
    mixer.set_track_mute(TrackId(10), true)?;
    let report = mixer.evaluate();

    for tid in [
        TrackId(10),
        TrackId(11),
        TrackId(12),
        TrackId(13),
        TrackId(14),
    ] {
        let state = report.track_states.get(&tid);
        assert!(state.is_some());
        if let Some(st) = state {
            assert!(st.effective_mute);
        }
    }
    if let Some(oh) = report.track_states.get(&TrackId(14)) {
        assert_eq!(oh.audibility, AudibilityState::MutedByFolder);
        assert!(
            oh.mute_reasons
                .contains(&MuteReason::AncestorFolderMute(TrackId(10)))
        );
    }
    if let Some(bass) = report.track_states.get(&TrackId(20)) {
        assert!(!bass.effective_mute);
        assert_eq!(bass.audibility, AudibilityState::Audible);
    }

    mixer.clear_all_mutes();
    let cleared = mixer.evaluate();
    assert_eq!(cleared.muted_count, 0);
    assert_eq!(cleared.audible_count, 8);
    Ok(())
}

#[test]
fn test_folder_solo_bidirectional_and_solo_safe() -> Result<(), CascadeError> {
    let mut mixer = build_basic_mixer()?;
    mixer.set_track_solo(TrackId(14), true)?;
    let report = mixer.evaluate();

    assert!(report.any_solo_active);
    for tid in [TrackId(10), TrackId(13), TrackId(14)] {
        if let Some(st) = report.track_states.get(&tid) {
            assert!(st.effective_solo);
            assert!(!st.effective_mute);
            assert_eq!(st.audibility, AudibilityState::AudibleSoloed);
        }
    }
    if let Some(kick) = report.track_states.get(&TrackId(11)) {
        assert!(kick.effective_mute);
        assert_eq!(kick.audibility, AudibilityState::MutedImplicitSolo);
    }
    if let Some(reverb) = report.track_states.get(&TrackId(30)) {
        assert!(!reverb.effective_mute);
        assert_eq!(reverb.audibility, AudibilityState::AudibleSoloSafe);
    }
    if let Some(master) = report.track_states.get(&TrackId(1)) {
        assert!(!master.effective_mute);
        assert_eq!(master.audibility, AudibilityState::AudibleSoloSafe);
    }

    mixer.clear_all_solos();
    mixer.set_track_solo(TrackId(10), true)?;
    let folder_solo = mixer.evaluate();
    if let Some(oh) = folder_solo.track_states.get(&TrackId(14)) {
        assert!(oh.effective_solo);
        assert!(!oh.effective_mute);
        assert!(
            oh.solo_reasons
                .contains(&SoloReason::AncestorFolderSolo(TrackId(10)))
        );
    }
    Ok(())
}

#[test]
fn test_vca_nested_mute_solo_and_gain_offset() -> Result<(), CascadeError> {
    let mut mixer = build_basic_mixer()?;
    mixer.add_track(TrackNode::new(
        TrackId(90),
        "全乐队VCA控制",
        TrackKind::Vca,
    )?)?;
    mixer.add_track(TrackNode::new(TrackId(91), "鼓VCA控制", TrackKind::Vca)?)?;

    let mut band_vca = VcaGroup::new(VcaId(1), "全乐队VCA")?.with_master_track(TrackId(90));
    band_vca.gain_offset_db = -3.0;
    mixer.add_vca_group(band_vca)?;

    let mut drum_vca = VcaGroup::new(VcaId(2), "鼓VCA")?
        .with_master_track(TrackId(91))
        .with_parent_vca(VcaId(1));
    drum_vca.gain_offset_db = -1.5;
    drum_vca.members.insert(TrackId(11));
    drum_vca.members.insert(TrackId(12));
    mixer.add_vca_group(drum_vca)?;

    mixer.set_vca_mute(VcaId(1), true)?;
    let muted = mixer.evaluate();
    if let Some(kick) = muted.track_states.get(&TrackId(11)) {
        assert!(kick.effective_mute);
        assert_eq!(kick.audibility, AudibilityState::MutedByVca);
        assert!((kick.effective_gain_offset_db - (-4.5)).abs() < 1e-9);
        assert!(
            kick.mute_reasons
                .contains(&MuteReason::NestedVcaMute(VcaId(1)))
        );
    }

    mixer.clear_all_mutes();
    mixer.set_vca_solo(VcaId(2), true)?;
    let soloed = mixer.evaluate();
    assert!(soloed.soloed_vcas.contains(&VcaId(2)));
    if let Some(snare) = soloed.track_states.get(&TrackId(12)) {
        assert!(snare.effective_solo);
        assert!(!snare.effective_mute);
        assert!(snare.solo_reasons.contains(&SoloReason::VcaSolo(VcaId(2))));
    }
    if let Some(bass) = soloed.track_states.get(&TrackId(20)) {
        assert!(bass.effective_mute);
        assert_eq!(bass.audibility, AudibilityState::MutedImplicitSolo);
    }
    Ok(())
}

#[test]
fn test_cycle_detection_and_depth_limits() -> Result<(), CascadeError> {
    let mut mixer = build_basic_mixer()?;

    let self_cycle = mixer.reparent_track(TrackId(10), Some(TrackId(10)));
    assert!(matches!(
        self_cycle,
        Err(CascadeError::FolderCycleDetected { .. })
    ));

    let desc_cycle = mixer.reparent_track(TrackId(10), Some(TrackId(13)));
    assert!(matches!(
        desc_cycle,
        Err(CascadeError::FolderCycleDetected { .. })
    ));

    let master_parent = mixer.reparent_track(TrackId(1), Some(TrackId(10)));
    assert!(matches!(
        master_parent,
        Err(CascadeError::MasterTrackCannotHaveParent(TrackId(1)))
    ));

    let not_folder = mixer.reparent_track(TrackId(20), Some(TrackId(11)));
    assert!(matches!(
        not_folder,
        Err(CascadeError::ParentNotFolder(TrackId(11)))
    ));

    mixer.add_vca_group(VcaGroup::new(VcaId(1), "VCA1")?)?;
    mixer.add_vca_group(VcaGroup::new(VcaId(2), "VCA2")?.with_parent_vca(VcaId(1)))?;
    let vca_cycle = mixer.reparent_vca(VcaId(1), Some(VcaId(2)));
    assert!(matches!(
        vca_cycle,
        Err(CascadeError::VcaCycleDetected { .. })
    ));

    let mut shallow_policy = CascadePolicy::standard_daw();
    shallow_policy.max_hierarchy_depth = 1;
    let mut shallow = HierarchyMixer::new(shallow_policy, SoloMode::SoloInPlace)?;
    shallow.add_track(TrackNode::new(TrackId(1), "根文件夹", TrackKind::Folder)?)?;
    shallow.add_track(
        TrackNode::new(TrackId(2), "一级文件夹", TrackKind::Folder)?.with_parent(TrackId(1)),
    )?;
    let too_deep = shallow
        .add_track(TrackNode::new(TrackId(3), "超深轨", TrackKind::Audio)?.with_parent(TrackId(2)));
    assert!(matches!(
        too_deep,
        Err(CascadeError::MaxHierarchyDepthExceeded { .. })
    ));
    Ok(())
}

#[test]
fn test_exclusive_solo_and_pfl_mode() -> Result<(), CascadeError> {
    let mut mixer =
        HierarchyMixer::new(CascadePolicy::broadcast_console(), SoloMode::ExclusiveSolo)?;
    mixer.add_track(TrackNode::new(TrackId(1), "人声", TrackKind::Audio)?)?;
    mixer.add_track(TrackNode::new(TrackId(2), "吉他", TrackKind::Audio)?)?;
    mixer.add_track(TrackNode::new(TrackId(3), "键盘", TrackKind::Audio)?)?;

    mixer.set_track_mute(TrackId(1), true)?;
    mixer.set_track_solo(TrackId(1), true)?;
    let r1 = mixer.evaluate();
    if let Some(vocal) = r1.track_states.get(&TrackId(1)) {
        assert!(!vocal.effective_mute);
        assert!(vocal.effective_solo);
    }

    mixer.set_track_solo(TrackId(2), true)?;
    let r2 = mixer.evaluate();
    assert_eq!(r2.soloed_tracks.len(), 1);
    assert!(r2.soloed_tracks.contains(&TrackId(2)));

    mixer.set_solo_mode(SoloMode::Pfl);
    let r_pfl = mixer.evaluate();
    if let Some(kb) = r_pfl.track_states.get(&TrackId(3)) {
        assert!(!kb.effective_mute);
        assert_eq!(kb.audibility, AudibilityState::Audible);
    }
    Ok(())
}

#[test]
fn test_vca_and_logic_for_film_stem_mix() -> Result<(), CascadeError> {
    let mut mixer = HierarchyMixer::new(CascadePolicy::film_stem_mix(), SoloMode::SoloInPlace)?;
    mixer.add_track(TrackNode::new(TrackId(1), "对白", TrackKind::Audio)?)?;
    mixer.add_vca_group(VcaGroup::new(VcaId(1), "编组A")?)?;
    mixer.add_vca_group(VcaGroup::new(VcaId(2), "编组B")?)?;
    mixer.assign_track_to_vca(VcaId(1), TrackId(1))?;
    mixer.assign_track_to_vca(VcaId(2), TrackId(1))?;

    mixer.set_vca_solo(VcaId(1), true)?;
    let r1 = mixer.evaluate();
    if let Some(dx) = r1.track_states.get(&TrackId(1)) {
        assert!(!dx.effective_solo);
        assert!(dx.effective_mute);
    }

    mixer.set_vca_solo(VcaId(2), true)?;
    let r2 = mixer.evaluate();
    if let Some(dx) = r2.track_states.get(&TrackId(1)) {
        assert!(dx.effective_solo);
        assert!(!dx.effective_mute);
    }
    Ok(())
}

#[test]
fn test_snapshot_diff_audit_and_chinese_messages() -> Result<(), CascadeError> {
    let mut mixer = build_basic_mixer()?;
    let before = mixer.create_snapshot();
    mixer.verify_snapshot(&before)?;

    let audit = mixer.audit_integrity();
    assert!(audit.passed);
    assert_eq!(audit.track_count, 8);
    assert_eq!(audit.folder_count, 2);
    assert_eq!(audit.max_observed_folder_depth, 2);

    mixer.set_track_mute(TrackId(20), true)?;
    let after = mixer.create_snapshot();
    assert!(matches!(
        mixer.verify_snapshot(&before),
        Err(CascadeError::SnapshotMismatch { .. })
    ));

    let diffs = diff_snapshots(&before, &after);
    assert_eq!(diffs.len(), 1);
    assert_eq!(diffs[0].track_id, TrackId(20));

    let summary = render_summary_zh(&mixer.evaluate());
    assert!(summary.contains("独奏模式=原位独奏"));
    assert!(summary.contains("静音轨=1"));

    let empty_err = TrackNode::new(TrackId(99), "   ", TrackKind::Audio);
    assert!(empty_err.is_err());
    if let Err(err) = empty_err {
        assert!(err.to_string().contains("名称不能为空"));
    }

    mixer.remove_track(TrackId(13))?;
    let after_rm = mixer.audit_integrity();
    assert!(after_rm.passed);
    assert_eq!(after_rm.max_observed_folder_depth, 1);
    Ok(())
}
