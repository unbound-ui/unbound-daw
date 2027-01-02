use super::*;

#[test]
fn bed_layout_routing_and_7_1_2_vs_7_1_4_channels() {
    assert_eq!(AtmosBedLayout::Layout7_1_2.channels().len(), 10);
    assert_eq!(AtmosBedLayout::Layout7_1_4.channels().len(), 12);

    let mut bed_712 = BedBus::new(AtmosBedLayout::Layout7_1_2);
    let err = bed_712.set_channel_gain_db(SpeakerChannel::Ltr, 0.0);
    assert_eq!(
        err,
        Err(AtmosPannerError::InvalidChannelForLayout {
            layout: AtmosBedLayout::Layout7_1_2,
            channel: SpeakerChannel::Ltr,
        })
    );
    assert!(
        err.err()
            .map(|e| e.to_string())
            .is_some_and(|s| s.contains("不支持声道"))
    );

    let mut bed_714 = BedBus::new(AtmosBedLayout::Layout7_1_4);
    assert!(
        bed_714
            .set_channel_gain_db(SpeakerChannel::Ltr, -3.0)
            .is_ok()
    );
    assert!(bed_714.set_trim_db(-2.0).is_ok());
    assert!(bed_714.set_lfe_send_db(-6.0).is_ok());
    let gains = bed_714.effective_gains();
    let ltr = gains.get(&SpeakerChannel::Ltr).copied().unwrap_or(0.0);
    assert!((ltr - db_to_linear(-5.0)).abs() < 1e-6);
    let lfe = gains.get(&SpeakerChannel::Lfe).copied().unwrap_or(0.0);
    assert!((lfe - db_to_linear(-8.0)).abs() < 1e-6);
}

#[test]
fn cartesian_bounds_clamp_and_reject_modes() {
    let clamped = CartesianPos::new(1.5, -2.0, 0.5, BoundaryMode::Clamp);
    assert_eq!(
        clamped,
        Ok(CartesianPos {
            x: 1.0,
            y: -1.0,
            z: 0.5,
        })
    );

    let rejected = CartesianPos::new(1.2, 0.0, 0.0, BoundaryMode::Reject);
    assert!(rejected.is_err());
    let msg = rejected.err().map(|e| e.to_string()).unwrap_or_default();
    assert!(msg.contains("越界"));

    let nan_err = CartesianPos::new(f64::NAN, 0.0, 0.0, BoundaryMode::Clamp);
    assert!(nan_err.is_err());
    let inf_err = CartesianPos::new(0.0, f64::INFINITY, 0.0, BoundaryMode::Clamp);
    assert!(inf_err.is_err());
}

#[test]
fn object_panning_height_weights_and_divergence_spread() {
    let floor_w = HeightLayerWeights::from_z(-1.0);
    assert!((floor_w.floor - 1.0).abs() < 1e-9);
    assert!(floor_w.ceiling.abs() < 1e-9);
    assert!((floor_w.energy_sum() - 1.0).abs() < 1e-9);

    let mid_w = HeightLayerWeights::from_z(0.0);
    assert!((mid_w.energy_sum() - 1.0).abs() < 1e-9);
    assert!((mid_w.floor - mid_w.ceiling).abs() < 1e-9);

    let ceil_w = HeightLayerWeights::from_z(1.0);
    assert!(ceil_w.floor.abs() < 1e-9);
    assert!((ceil_w.ceiling - 1.0).abs() < 1e-9);

    let pos = CartesianPos {
        x: -1.0,
        y: 1.0,
        z: -1.0,
    };
    let focused = AtmosObject::new(1, "Lead".to_string(), pos, ObjectDivergence::point(), 0.0);
    assert!(focused.is_ok());
    let wide_div = ObjectDivergence::new(1.0, 1.0, 1.0, 1.0);
    assert!(wide_div.is_ok());
    let wide = AtmosObject::new(
        2,
        "Pad".to_string(),
        pos,
        wide_div.unwrap_or(ObjectDivergence::point()),
        0.0,
    );
    assert!(wide.is_ok());

    let cfg = ObjectPannerConfig::default();
    let d_focused = focused
        .ok()
        .and_then(|o| o.compute_gains(AtmosBedLayout::Layout7_1_4, &cfg).ok());
    let d_wide = wide
        .ok()
        .and_then(|o| o.compute_gains(AtmosBedLayout::Layout7_1_4, &cfg).ok());
    assert!(d_focused.is_some() && d_wide.is_some());

    if let (Some(df), Some(dw)) = (d_focused, d_wide) {
        let l_f = df
            .channel_gains
            .get(&SpeakerChannel::L)
            .copied()
            .unwrap_or(0.0);
        let l_w = dw
            .channel_gains
            .get(&SpeakerChannel::L)
            .copied()
            .unwrap_or(0.0);
        let rrs_f = df
            .channel_gains
            .get(&SpeakerChannel::Rrs)
            .copied()
            .unwrap_or(0.0);
        let rrs_w = dw
            .channel_gains
            .get(&SpeakerChannel::Rrs)
            .copied()
            .unwrap_or(0.0);
        assert!(l_f > l_w);
        assert!(rrs_w > rrs_f);
        assert_eq!(
            df.channel_gains
                .get(&SpeakerChannel::Lfe)
                .copied()
                .unwrap_or(1.0),
            0.0
        );
    }

    let front = compute_off_axis_attenuation(CartesianPos {
        x: 0.0,
        y: 1.0,
        z: -1.0,
    });
    let rear_top = compute_off_axis_attenuation(CartesianPos {
        x: 0.0,
        y: -1.0,
        z: 1.0,
    });
    assert!(front.combined_gain > rear_top.combined_gain);
}

#[test]
fn snap_mode_nearest_speaker_and_zone_lock() {
    let near_left = CartesianPos {
        x: -0.95,
        y: 0.95,
        z: -0.95,
    };
    let obj = AtmosObject::new(
        7,
        "Vox".to_string(),
        near_left,
        ObjectDivergence::point(),
        0.0,
    );
    assert!(obj.is_ok());
    if let Ok(o) = obj {
        let snapped = o.effective_position(
            AtmosBedLayout::Layout7_1_4,
            SnapMode::NearestSpeaker { threshold: 0.2 },
        );
        assert_eq!(snapped, Ok(SpeakerChannel::L.position()));

        let not_snapped = o.effective_position(
            AtmosBedLayout::Layout7_1_4,
            SnapMode::NearestSpeaker { threshold: 0.01 },
        );
        assert_eq!(not_snapped, Ok(near_left));

        let locked_top = o.effective_position(
            AtmosBedLayout::Layout7_1_4,
            SnapMode::ZoneLock { height_only: true },
        );
        assert_eq!(locked_top.map(|p| p.z), Ok(1.0));

        let locked_floor = o.effective_position(
            AtmosBedLayout::Layout7_1_4,
            SnapMode::ZoneLock { height_only: false },
        );
        assert_eq!(locked_floor.map(|p| p.z), Ok(-1.0));

        let bad_thr = o.effective_position(
            AtmosBedLayout::Layout7_1_4,
            SnapMode::NearestSpeaker { threshold: -0.5 },
        );
        assert!(bad_thr.is_err());
    }
}

#[test]
fn timeline_linear_and_spherical_interpolation() {
    let kf0 = ObjectKeyframe {
        sample_frame: 0,
        pos: CartesianPos {
            x: -1.0,
            y: 0.0,
            z: 0.0,
        },
        divergence: ObjectDivergence::point(),
        gain_db: -6.0,
    };
    let kf1 = ObjectKeyframe {
        sample_frame: 1000,
        pos: CartesianPos {
            x: 0.0,
            y: 1.0,
            z: 0.0,
        },
        divergence: ObjectDivergence {
            size_x: 0.5,
            size_y: 0.5,
            size_z: 0.0,
            diffuse: 0.2,
        },
        gain_db: 0.0,
    };

    let mut step_tl = ObjectTimeline::new(1, InterpolationMode::Step);
    assert!(step_tl.push_keyframe(kf0).is_ok());
    assert!(step_tl.push_keyframe(kf1).is_ok());
    let s_mid = step_tl.sample_at(500);
    assert_eq!(s_mid.map(|k| k.pos), Ok(kf0.pos));

    let mut lin_tl = ObjectTimeline::new(1, InterpolationMode::Linear);
    assert!(lin_tl.push_keyframe(kf0).is_ok());
    assert!(lin_tl.push_keyframe(kf1).is_ok());
    let l_mid = lin_tl.sample_at(500);
    assert!(l_mid.is_ok());
    if let Ok(k) = l_mid {
        assert!((k.pos.x + 0.5).abs() < 1e-6);
        assert!((k.pos.y - 0.5).abs() < 1e-6);
        assert!((k.gain_db + 3.0).abs() < 1e-6);
    }

    let mut slerp_tl = ObjectTimeline::new(1, InterpolationMode::Spherical);
    assert!(slerp_tl.push_keyframe(kf0).is_ok());
    assert!(slerp_tl.push_keyframe(kf1).is_ok());
    let sp_mid = slerp_tl.sample_at(500);
    assert!(sp_mid.is_ok());
    if let Ok(k) = sp_mid {
        assert!((k.pos.magnitude() - 1.0).abs() < 1e-6);
        assert!((k.pos.x + std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-6);
        assert!((k.pos.y - std::f64::consts::FRAC_1_SQRT_2).abs() < 1e-6);
    }

    let opp_a = CartesianPos {
        x: 1.0,
        y: 0.0,
        z: 0.0,
    };
    let opp_b = CartesianPos {
        x: -1.0,
        y: 0.0,
        z: 0.0,
    };
    let degenerate = opp_a.slerp(opp_b, 0.5);
    assert!(degenerate.is_finite());
    assert!(degenerate.x.abs() < 1e-9);
}

#[test]
fn timeline_error_paths_empty_and_non_monotonic() {
    let mut tl = ObjectTimeline::new(42, InterpolationMode::Linear);
    let empty_err = tl.sample_at(100);
    assert_eq!(
        empty_err,
        Err(AtmosPannerError::EmptyAutomation { object_id: 42 })
    );
    assert!(
        empty_err
            .err()
            .map(|e| e.to_string())
            .is_some_and(|s| s.contains("为空"))
    );

    let kf = ObjectKeyframe {
        sample_frame: 200,
        pos: CartesianPos::center(),
        divergence: ObjectDivergence::point(),
        gain_db: 0.0,
    };
    assert!(tl.push_keyframe(kf).is_ok());
    let non_mono = tl.push_keyframe(kf);
    assert_eq!(
        non_mono,
        Err(AtmosPannerError::NonMonotonicTimestamp {
            object_id: 42,
            prev: 200,
            next: 200,
        })
    );
    assert!(
        non_mono
            .err()
            .map(|e| e.to_string())
            .is_some_and(|s| s.contains("严格递增"))
    );
}

#[test]
fn downmix_7_1_4_to_5_1_and_2_0_energy_conservation() {
    let mut input = BTreeMap::new();
    for &ch in AtmosBedLayout::Layout7_1_4.channels() {
        input.insert(ch, 0.25);
    }
    let dm_5_1 = DownmixMatrix::energy_conserving(DownmixTarget::Surround5_1);
    let out_5_1 = dm_5_1.apply_energy_conserved(&input);
    assert_eq!(out_5_1.len(), 6);
    let e_in_51 = total_signal_energy(&input, false);
    let e_out_51 = total_signal_energy(&out_5_1, false);
    assert!((e_in_51 - e_out_51).abs() < 1e-9);

    let dm_2_0 = DownmixMatrix::energy_conserving(DownmixTarget::Stereo2_0);
    let out_2_0 = dm_2_0.apply_energy_conserved(&input);
    assert_eq!(out_2_0.len(), 2);
    assert!(!out_2_0.contains_key(&SpeakerChannel::Lfe));
    let e_in_20 = total_signal_energy(&input, true);
    let e_out_20 = total_signal_energy(&out_2_0, true);
    assert!((e_in_20 - e_out_20).abs() < 1e-9);
}

#[test]
fn overload_limiter_detection_and_gain_reduction() {
    let mut gains = BTreeMap::new();
    gains.insert(SpeakerChannel::L, 2.0);
    gains.insert(SpeakerChannel::R, 0.5);
    let res = detect_and_limit(&gains, 0.0);
    assert!(res.is_ok());
    if let Ok((limited, report)) = res {
        assert!(report.has_overload);
        assert_eq!(report.events.len(), 1);
        assert_eq!(report.events[0].channel, SpeakerChannel::L);
        assert!((report.events[0].reduction_db - linear_to_db(2.0)).abs() < 1e-6);
        assert!((limited.get(&SpeakerChannel::L).copied().unwrap_or(0.0) - 1.0).abs() < 1e-9);
        assert!((limited.get(&SpeakerChannel::R).copied().unwrap_or(0.0) - 0.5).abs() < 1e-9);
    }

    let safe_res = detect_and_limit(&gains, 12.0);
    assert!(safe_res.is_ok());
    if let Ok((_, report)) = safe_res {
        assert!(!report.has_overload);
        assert!(report.events.is_empty());
    }
}

#[test]
fn engine_full_snapshot_audit_and_deterministic_digest() {
    let cfg = ObjectPannerConfig::default();
    let mut eng_a = AtmosPannerEngine::new(48_000, AtmosBedLayout::Layout7_1_4, cfg.clone());
    let mut eng_b = AtmosPannerEngine::new(48_000, AtmosBedLayout::Layout7_1_4, cfg);
    assert!(eng_a.is_ok() && eng_b.is_ok());

    if let (Ok(ea), Ok(eb)) = (&mut eng_a, &mut eng_b) {
        let obj = AtmosObject::new(
            1,
            "Synth".to_string(),
            CartesianPos::center(),
            ObjectDivergence::point(),
            0.0,
        );
        assert!(obj.is_ok());
        if let Ok(o) = obj {
            assert!(ea.add_object(o.clone()).is_ok());
            assert_eq!(
                ea.add_object(o.clone()),
                Err(AtmosPannerError::DuplicateObject { id: 1 })
            );
            assert!(eb.add_object(o).is_ok());
        }
        assert_eq!(
            ea.get_object(99),
            Err(AtmosPannerError::ObjectNotFound { id: 99 })
        );

        let mut tl = ObjectTimeline::new(1, InterpolationMode::Spherical);
        assert!(
            tl.push_keyframe(ObjectKeyframe {
                sample_frame: 0,
                pos: CartesianPos {
                    x: -1.0,
                    y: 0.5,
                    z: -0.5,
                },
                divergence: ObjectDivergence::point(),
                gain_db: -3.0,
            })
            .is_ok()
        );
        assert!(
            tl.push_keyframe(ObjectKeyframe {
                sample_frame: 48_000,
                pos: CartesianPos {
                    x: 1.0,
                    y: 0.5,
                    z: 0.5,
                },
                divergence: ObjectDivergence::point(),
                gain_db: 0.0,
            })
            .is_ok()
        );
        assert!(ea.set_timeline(1, tl.clone()).is_ok());
        assert!(eb.set_timeline(1, tl).is_ok());

        let snap_a = ea.render_snapshot(24_000);
        let snap_b = eb.render_snapshot(24_000);
        assert!(snap_a.is_ok() && snap_b.is_ok());
        if let (Ok(sa), Ok(sb)) = (snap_a, snap_b) {
            assert_eq!(sa.snapshot_digest, sb.snapshot_digest);
            assert_eq!(sa.object_count, 1);
            assert!(ea.audit_snapshot(0).is_ok());
            assert_eq!(ea.snapshots().len(), 1);
            assert_eq!(
                ea.audit_snapshot(5),
                Err(AtmosPannerError::InvalidSnapshotIndex { index: 5, total: 1 })
            );
        }
    }
}

#[test]
fn validation_errors_and_chinese_display_messages() {
    assert_eq!(
        AtmosPannerEngine::new(
            0,
            AtmosBedLayout::Layout7_1_4,
            ObjectPannerConfig::default()
        )
        .err(),
        Some(AtmosPannerError::InvalidSampleRate { sample_rate: 0 })
    );
    assert!(ObjectDivergence::new(1.5, 0.0, 0.0, 0.0).is_err());
    assert!(validate_gain_db(30.0).is_err());
    assert!(validate_gain_db(-150.0).is_err());

    let mut obj = AtmosObject::new(
        10,
        "Sub".to_string(),
        CartesianPos::center(),
        ObjectDivergence::point(),
        0.0,
    )
    .ok();
    if let Some(ref mut o) = obj {
        assert!(o.set_lfe_send(1.2).is_err());
        assert!(o.set_lfe_send(0.5).is_ok());
        let mut cfg = ObjectPannerConfig::default();
        cfg.lfe_bleed_disabled = false;
        let dist = o.compute_gains(AtmosBedLayout::Layout7_1_4, &cfg);
        assert!(dist.is_ok());
        if let Ok(d) = dist {
            assert!(
                (d.channel_gains
                    .get(&SpeakerChannel::Lfe)
                    .copied()
                    .unwrap_or(0.0)
                    - 0.5)
                    .abs()
                    < 1e-9
            );
        }
        o.muted = true;
        let muted_dist = o.compute_gains(AtmosBedLayout::Layout7_1_4, &cfg);
        assert!(muted_dist.is_ok());
        if let Ok(d) = muted_dist {
            assert!(total_signal_energy(&d.channel_gains, false) < 1e-12);
        }
    }
}
