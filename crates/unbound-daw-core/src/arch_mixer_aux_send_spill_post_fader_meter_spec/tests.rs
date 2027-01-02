use super::*;

fn sample_bus(id: &str, name: &str, slot_order: u32) -> AuxBusSpec {
    AuxBusSpec {
        bus_id: String::from(id),
        display_name: String::from(name),
        return_fader_db: 0.0,
        return_muted: false,
        return_soloed: false,
        stereo_width: 1.0,
        slot_order,
    }
}

fn sample_send(bus_id: &str, tap_point: SendTapPoint, level_db: f64) -> AuxSendSlot {
    AuxSendSlot {
        bus_id: String::from(bus_id),
        tap_point,
        level_db,
        pan: 0.0,
        muted: false,
        invert_phase: false,
    }
}

fn sample_meter(pre_db: f64, post_peak_db: f64, post_rms_db: f64) -> PostFaderMeterFrame {
    PostFaderMeterFrame {
        pre_fader_peak_db: pre_db,
        post_fader_peak_db: post_peak_db,
        post_fader_rms_db: post_rms_db,
        clipped: false,
        sample_frame: 48000,
    }
}

fn sample_channel(
    id: &str,
    index: u32,
    fader_db: f64,
    meter: PostFaderMeterFrame,
    sends: BTreeMap<String, AuxSendSlot>,
) -> ChannelStripState {
    ChannelStripState {
        channel_id: String::from(id),
        display_name: String::from(id),
        channel_index: index,
        fader_db,
        pan: 0.0,
        muted: false,
        soloed: false,
        sends,
        meter,
    }
}

#[test]
fn config_validation_rejects_invalid_thresholds() {
    let mut cfg = MeterLinkageConfig::default();
    cfg.rms_window_ms = 5;
    let err = cfg.validate().err();
    assert!(matches!(
        err,
        Some(AuxSendSpillError::InvalidWindowMs { .. })
    ));

    let mut cfg2 = MeterLinkageConfig::default();
    cfg2.clip_threshold_db = cfg2.caution_threshold_db;
    let err2 = cfg2.validate().err();
    assert!(matches!(
        err2,
        Some(AuxSendSpillError::InvalidClipThresholdDb { .. })
    ));

    let msg = match err2 {
        Some(e) => e.to_string(),
        None => String::new(),
    };
    assert!(msg.contains("削波阈值"));
}

#[test]
fn spill_snapshot_filters_and_sorts_post_fader_linkage() {
    let mut ctrl = AuxSendSpillController::new(MeterLinkageConfig::default()).ok();
    assert!(ctrl.is_some());
    if let Some(ref mut c) = ctrl {
        assert!(c.register_bus(sample_bus("aux_verb", "混响", 1)).is_ok());

        let mut s1 = BTreeMap::new();
        s1.insert(
            String::from("aux_verb"),
            sample_send("aux_verb", SendTapPoint::PostFader, -6.0),
        );
        assert!(
            c.register_channel(sample_channel(
                "ch_vox",
                2,
                -2.0,
                sample_meter(-6.0, -8.0, -14.0),
                s1
            ))
            .is_ok()
        );

        let mut s2 = BTreeMap::new();
        s2.insert(
            String::from("aux_verb"),
            sample_send("aux_verb", SendTapPoint::PreFader, -3.0),
        );
        assert!(
            c.register_channel(sample_channel(
                "ch_gtr",
                1,
                -18.0,
                sample_meter(-4.0, -22.0, -28.0),
                s2
            ))
            .is_ok()
        );

        let mut s3 = BTreeMap::new();
        s3.insert(
            String::from("aux_verb"),
            sample_send("aux_verb", SendTapPoint::PostPan, -1.0),
        );
        assert!(
            c.register_channel(sample_channel(
                "ch_snare",
                3,
                0.0,
                sample_meter(-1.5, -1.5, -9.0),
                s3
            ))
            .is_ok()
        );

        c.set_sort_order(SpillSortOrder::PostFaderPeakDesc);
        let snap = c.open_spill("aux_verb", SpillLinkageMode::Manual);
        assert!(snap.is_ok());
        if let Ok(s) = snap {
            assert_eq!(s.entries.len(), 3);
            assert_eq!(s.entries[0].channel_id, "ch_snare");
            assert_eq!(s.entries[1].channel_id, "ch_vox");
            assert_eq!(s.entries[2].channel_id, "ch_gtr");
            assert_eq!(s.summary.post_fader_count, 2);
            assert_eq!(s.summary.pre_fader_count, 1);
            assert_eq!(s.summary.caution_count, 1);
            assert_eq!(s.summary.clip_count, 0);
            assert!(!s.collapsed);
        }

        c.set_visibility_filter(SpillVisibilityFilter::PostFaderOnly);
        let post_only = c.build_snapshot();
        assert!(post_only.is_ok());
        if let Ok(s) = post_only {
            assert_eq!(s.entries.len(), 2);
            assert!(s.entries.iter().all(|e| e.tap_point.follows_fader()));
        }
    }
}

#[test]
fn mute_behavior_distinguishes_pre_and_post_fader() {
    let mut ctrl_opt = AuxSendSpillController::new(MeterLinkageConfig::default()).ok();
    assert!(ctrl_opt.is_some());
    if let Some(ref mut c) = ctrl_opt {
        assert!(c.register_bus(sample_bus("aux_cue", "耳机监听", 1)).is_ok());

        let mut s_pre = BTreeMap::new();
        s_pre.insert(
            String::from("aux_cue"),
            sample_send("aux_cue", SendTapPoint::PreFader, 0.0),
        );
        assert!(
            c.register_channel(sample_channel(
                "ch_pre",
                1,
                -6.0,
                sample_meter(-5.0, -11.0, -16.0),
                s_pre
            ))
            .is_ok()
        );

        let mut s_post = BTreeMap::new();
        s_post.insert(
            String::from("aux_cue"),
            sample_send("aux_cue", SendTapPoint::PostFader, 0.0),
        );
        assert!(
            c.register_channel(sample_channel(
                "ch_post",
                2,
                -6.0,
                sample_meter(-5.0, -11.0, -16.0),
                s_post
            ))
            .is_ok()
        );

        assert!(c.set_channel_mute("ch_pre", true).is_ok());
        assert!(c.set_channel_mute("ch_post", true).is_ok());

        let snap = c.open_spill("aux_cue", SpillLinkageMode::Manual);
        assert!(snap.is_ok());
        if let Ok(s) = snap {
            assert_eq!(s.entries.len(), 2);
            let pre_entry = &s.entries[0];
            let post_entry = &s.entries[1];
            assert!(pre_entry.audible);
            assert!(!post_entry.audible);
            assert_eq!(post_entry.effective_send_peak_db, c.config().noise_floor_db);
        }
    }
}

#[test]
fn follow_selected_and_soloed_bus_and_snapshot_diff() {
    let mut ctrl_opt = AuxSendSpillController::new(MeterLinkageConfig::default()).ok();
    assert!(ctrl_opt.is_some());
    if let Some(ref mut c) = ctrl_opt {
        assert!(c.register_bus(sample_bus("aux_a", "混响A", 1)).is_ok());
        assert!(c.register_bus(sample_bus("aux_b", "延迟B", 2)).is_ok());

        let mut s1 = BTreeMap::new();
        s1.insert(
            String::from("aux_a"),
            sample_send("aux_a", SendTapPoint::PostFader, -3.0),
        );
        assert!(
            c.register_channel(sample_channel(
                "ch_1",
                1,
                0.0,
                sample_meter(-8.0, -8.0, -14.0),
                s1
            ))
            .is_ok()
        );

        let snap1 = c.open_spill("aux_a", SpillLinkageMode::FollowSelectedBus);
        assert!(snap1.is_ok());
        assert!(
            c.set_channel_fader_and_meter("ch_1", 3.0, sample_meter(-2.0, 1.0, -5.0))
                .is_ok()
        );
        let snap2 = c.build_snapshot();
        assert!(snap2.is_ok());

        if let (Ok(p), Ok(n)) = (snap1, snap2) {
            assert_eq!(n.summary.clip_count, 1);
            let diff = diff_snapshots(&p, &n);
            assert!(diff.is_ok());
            if let Ok(d) = diff {
                assert_eq!(
                    d.clip_state_changed.get("ch_1"),
                    Some(&(MeterClipState::Nominal, MeterClipState::Over))
                );
                assert!(d.summary_headroom_delta_db < 0.0);
                let delta = match d.peak_delta_db.get("ch_1") {
                    Some(v) => *v,
                    None => 0.0,
                };
                assert!((delta - 9.0).abs() < 1.0e-6);
            }
        }

        let switched = c.sync_follow_bus(Some("aux_b"), &[]);
        assert!(switched.is_ok());
        if let Ok(Some(s)) = switched {
            assert_eq!(s.bus_id, "aux_b");
            assert!(s.collapsed);
            assert_eq!(s.entries.len(), 0);
        }

        let closed = c.sync_follow_bus(None, &[]);
        assert!(closed.is_ok());
        assert!(matches!(closed, Ok(None)));
        assert!(matches!(
            c.close_spill(),
            Err(AuxSendSpillError::SpillNotOpen)
        ));
    }
}

#[test]
fn bus_return_mute_silences_contribution_and_records_note() {
    let mut ctrl_opt = AuxSendSpillController::new(MeterLinkageConfig::default()).ok();
    assert!(ctrl_opt.is_some());
    if let Some(ref mut c) = ctrl_opt {
        assert!(
            c.register_bus(sample_bus("aux_plate", "板式混响", 1))
                .is_ok()
        );
        assert!(
            c.register_channel(sample_channel(
                "ch_drum",
                1,
                0.0,
                sample_meter(-6.0, -6.0, -12.0),
                BTreeMap::new()
            ))
            .is_ok()
        );
        assert!(
            c.upsert_send(
                "ch_drum",
                sample_send("aux_plate", SendTapPoint::PostFader, 0.0)
            )
            .is_ok()
        );
        assert!(
            c.set_bus_return_state("aux_plate", -3.0, true, false)
                .is_ok()
        );

        let snap = c.open_spill("aux_plate", SpillLinkageMode::Manual);
        assert!(snap.is_ok());
        if let Ok(s) = snap {
            assert_eq!(s.summary.audible_count, 0);
            assert_eq!(s.summary.summed_contribution_db, c.config().noise_floor_db);
            assert!(s.diagnostic_notes.iter().any(|n| n.contains("静音")));
        }
    }
}

#[test]
fn db_and_linear_helpers_stay_bounded() {
    let lin = db_to_linear(0.0);
    assert!((lin - 1.0).abs() < 1.0e-9);
    assert_eq!(db_to_linear(-144.0), 0.0);
    assert_eq!(linear_to_db(0.0, -96.0), -96.0);
    assert!((linear_to_db(1.0, -96.0) - 0.0).abs() < 1.0e-9);
    assert_eq!(SendTapPoint::PostFader.label_zh(), "推后");
    assert_eq!(MeterClipState::Over.label_zh(), "削波");
}

#[test]
fn diff_rejects_mismatched_bus_and_backward_revision() {
    let mut ctrl_opt = AuxSendSpillController::new(MeterLinkageConfig::default()).ok();
    assert!(ctrl_opt.is_some());
    if let Some(ref mut c) = ctrl_opt {
        assert!(c.register_bus(sample_bus("aux_1", "总线1", 1)).is_ok());
        assert!(c.register_bus(sample_bus("aux_2", "总线2", 2)).is_ok());

        let s1 = c.open_spill("aux_1", SpillLinkageMode::Manual);
        let s2 = c.open_spill("aux_2", SpillLinkageMode::Manual);
        if let (Ok(p), Ok(n)) = (s1, s2) {
            let err = diff_snapshots(&p, &n);
            assert!(matches!(
                err,
                Err(AuxSendSpillError::MismatchedBusComparison { .. })
            ));
            let err_rev = diff_snapshots(&n, &p);
            assert!(matches!(
                err_rev,
                Err(AuxSendSpillError::MismatchedBusComparison { .. })
            ));

            let mut reversed = n.clone();
            reversed.revision = p.revision;
            let mut same_bus_old = n;
            same_bus_old.revision = reversed.revision.saturating_add(1);
            let err_order = diff_snapshots(&same_bus_old, &reversed);
            assert!(matches!(
                err_order,
                Err(AuxSendSpillError::InvalidRevisionOrder { .. })
            ));
        }
    }
}
