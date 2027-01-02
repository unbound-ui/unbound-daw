use super::{
    ConflictArbitrationPolicy, CurveInterpolation, ExpressionBreakpoint, HarmonicBrightnessProfile,
    MpePerNoteMessage, MpePerNotePayload, MpeResolution, MpeVst3Bridge, MpeZoneConfig, MpeZoneKind,
    MultiTrackRouteEntry, NoteExpressionEnvelope, NoteExpressionError, NoteExpressionRouter,
    NoteExpressionTypeDescriptor, NoteExpressionTypeId, NoteId, RouteSourceId, TuningPhysicalValue,
    Vst3NoteExpressionEvent,
};

fn assert_approx(actual: f64, target: f64, eps: f64) {
    assert!(
        (actual - target).abs() <= eps,
        "数值偏差超限：实际={actual}，目标={target}，容差={eps}"
    );
}

#[test]
fn vst3_type_id_roundtrip_and_custom_bounds() {
    let standards = [
        (NoteExpressionTypeId::Volume, 0u32),
        (NoteExpressionTypeId::Pan, 1u32),
        (NoteExpressionTypeId::Tuning, 2u32),
        (NoteExpressionTypeId::Vibrato, 3u32),
        (NoteExpressionTypeId::Expression, 4u32),
        (NoteExpressionTypeId::Brightness, 5u32),
    ];
    for (variant, raw) in standards {
        assert_eq!(variant.to_vst3_raw_id(), raw);
        let parsed = NoteExpressionTypeId::from_vst3_raw_id(raw);
        assert_eq!(parsed, Ok(variant));
    }

    let custom_ok = NoteExpressionTypeId::custom(100042);
    assert_eq!(custom_ok, Ok(NoteExpressionTypeId::Custom(100042)));
    assert_eq!(
        NoteExpressionTypeId::from_vst3_raw_id(100042),
        Ok(NoteExpressionTypeId::Custom(100042))
    );

    let custom_bad = NoteExpressionTypeId::custom(42);
    assert!(matches!(
        custom_bad,
        Err(NoteExpressionError::InvalidCustomTypeId { raw_id: 42 })
    ));
    assert!(NoteExpressionTypeId::from_vst3_raw_id(99).is_err());
}

#[test]
fn tuning_normalized_physical_and_frequency_conversion() {
    let center = match TuningPhysicalValue::from_normalized(0.5, 120.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "中心微音调换算失败：{err}");
            return;
        }
    };
    assert_approx(center.semitones, 0.0, 1e-12);
    assert_approx(center.cents, 0.0, 1e-12);
    assert_approx(center.frequency_ratio, 1.0, 1e-12);

    let a4_hz = match center.target_frequency_hz(69, 440.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "A4 频率计算失败：{err}");
            return;
        }
    };
    assert_approx(a4_hz, 440.0, 1e-9);

    let norm_up_octave = match TuningPhysicalValue::to_normalized(12.0, 120.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "八度归一化失败：{err}");
            return;
        }
    };
    assert_approx(norm_up_octave, 0.55, 1e-12);

    let up_octave = match TuningPhysicalValue::from_normalized(norm_up_octave, 120.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "八度物理换算失败：{err}");
            return;
        }
    };
    assert_approx(up_octave.semitones, 12.0, 1e-12);
    assert_approx(up_octave.cents, 1200.0, 1e-9);
    assert_approx(up_octave.frequency_ratio, 2.0, 1e-12);

    let err_out = TuningPhysicalValue::from_normalized(1.2, 120.0);
    assert!(matches!(
        err_out,
        Err(NoteExpressionError::InvalidNormalizedValue { .. })
    ));
}

#[test]
fn brightness_harmonic_profile_and_descriptor_roundtrip() {
    let bright_desc = NoteExpressionTypeDescriptor::standard(NoteExpressionTypeId::Brightness);
    let phys = match bright_desc.normalized_to_physical(0.75) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "亮度物理换算失败：{err}");
            return;
        }
    };
    assert_approx(phys, 1.0, 1e-12);
    let back = match bright_desc.physical_to_normalized(phys) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "亮度反向归一化失败：{err}");
            return;
        }
    };
    assert_approx(back, 0.75, 1e-12);

    let profile = match HarmonicBrightnessProfile::from_normalized(0.75, 4.0) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "泛音亮度画像失败：{err}");
            return;
        }
    };
    assert_approx(profile.spectral_tilt_octaves, 1.0, 1e-12);
    assert_approx(profile.cutoff_multiplier, 2.0, 1e-12);
    assert!(profile.upper_harmonic_gain > 0.5);
    assert!(profile.odd_harmonic_emphasis > 0.5);
}

#[test]
fn sample_accurate_envelope_interpolation_and_pruning() {
    let note_id = match NoteId::new(7) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "创建 NoteId 失败：{err}");
            return;
        }
    };
    let mut env = match NoteExpressionEnvelope::new(note_id, NoteExpressionTypeId::Tuning, 0.5) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "创建包络失败：{err}");
            return;
        }
    };
    let bp0 = match ExpressionBreakpoint::new(10, 0.5, CurveInterpolation::Linear) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "断点 0 创建失败：{err}");
            return;
        }
    };
    let bp1 = match ExpressionBreakpoint::new(20, 0.7, CurveInterpolation::Step) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "断点 1 创建失败：{err}");
            return;
        }
    };
    let bp2 = match ExpressionBreakpoint::new(30, 0.9, CurveInterpolation::SmoothCubic) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "断点 2 创建失败：{err}");
            return;
        }
    };
    assert!(env.insert_breakpoint(bp0).is_ok());
    assert!(env.insert_breakpoint(bp1).is_ok());
    assert!(env.insert_breakpoint(bp2).is_ok());

    assert_approx(env.evaluate_at_sample(5), 0.5, 1e-12);
    assert_approx(env.evaluate_at_sample(15), 0.6, 1e-12);
    assert_approx(env.evaluate_at_sample(25), 0.7, 1e-12);
    assert_approx(env.evaluate_at_sample(30), 0.9, 1e-12);
    assert_approx(env.evaluate_at_sample(50), 0.9, 1e-12);

    let block = match env.sample_block(10, 11) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "音频块采样失败：{err}");
            return;
        }
    };
    assert_eq!(block.len(), 11);
    assert_approx(block[0], 0.5, 1e-12);
    assert_approx(block[5], 0.6, 1e-12);
    assert_approx(block[10], 0.7, 1e-12);

    let events = match env.slice_events_in_block(12, 20) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "块内事件切片失败：{err}");
            return;
        }
    };
    assert_eq!(events.len(), 2);
    assert_eq!(events[0].sample_offset_in_block, 8);
    assert_eq!(events[1].sample_offset_in_block, 18);

    env.prune_before(25);
    assert_eq!(env.breakpoint_count(), 2);
    assert_approx(env.evaluate_at_sample(25), 0.7, 1e-12);
    assert_approx(env.evaluate_at_sample(30), 0.9, 1e-12);
}

#[test]
fn mpe_vst3_bidirectional_lossless_roundtrip() {
    let mut cfg = MpeZoneConfig::default_lower();
    cfg.member_channel_count = 4;
    cfg.pitch_bend_range_semitones = 48.0;
    cfg.vst3_tuning_range_semitones = 120.0;
    cfg.timbre_resolution = MpeResolution::FourteenBit;
    cfg.pressure_resolution = MpeResolution::SevenBit;

    let mut bridge = match MpeVst3Bridge::new(cfg) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "初始化 MPE 桥接器失败：{err}");
            return;
        }
    };
    let note_id = match bridge.note_on_mpe(1, 60) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "MPE 音符开启失败：{err}");
            return;
        }
    };
    assert_eq!(bridge.channel_for_note(note_id), Some(1));
    assert_eq!(bridge.note_for_channel(1), Some(note_id));

    for bend in [0u16, 1, 2048, 4096, 8191, 8192, 8193, 12288, 16382, 16383] {
        let mpe_msg = MpePerNoteMessage {
            channel: 1,
            sample_offset: 64,
            payload: MpePerNotePayload::PitchBend14(bend),
        };
        let vst3_ev = match bridge.mpe_message_to_vst3(mpe_msg) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "弯音正向桥接失败：{err}");
                return;
            }
        };
        assert_eq!(vst3_ev.type_id, NoteExpressionTypeId::Tuning);
        let back = match bridge.vst3_event_to_mpe(vst3_ev) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "弯音反向桥接失败：{err}");
                return;
            }
        };
        assert_eq!(back, mpe_msg);
    }

    for timbre in [0u16, 1, 4096, 8192, 12345, 16383] {
        let mpe_msg = MpePerNoteMessage {
            channel: 1,
            sample_offset: 128,
            payload: MpePerNotePayload::TimbreCc74 {
                value: timbre,
                resolution: MpeResolution::FourteenBit,
            },
        };
        let vst3_ev = match bridge.mpe_message_to_vst3(mpe_msg) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "音色正向桥接失败：{err}");
                return;
            }
        };
        assert_eq!(vst3_ev.type_id, NoteExpressionTypeId::Brightness);
        let back = match bridge.vst3_event_to_mpe(vst3_ev) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "音色反向桥接失败：{err}");
                return;
            }
        };
        assert_eq!(back, mpe_msg);
    }

    for pressure in [0u16, 1, 64, 100, 127] {
        let mpe_msg = MpePerNoteMessage {
            channel: 1,
            sample_offset: 192,
            payload: MpePerNotePayload::ChannelPressure {
                value: pressure,
                resolution: MpeResolution::SevenBit,
            },
        };
        let vst3_ev = match bridge.mpe_message_to_vst3(mpe_msg) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "触后正向桥接失败：{err}");
                return;
            }
        };
        assert_eq!(vst3_ev.type_id, NoteExpressionTypeId::Expression);
        let back = match bridge.vst3_event_to_mpe(vst3_ev) {
            Ok(v) => v,
            Err(err) => {
                assert!(false, "触后反向桥接失败：{err}");
                return;
            }
        };
        assert_eq!(back, mpe_msg);
    }

    assert_eq!(bridge.note_off_mpe(1), Ok(note_id));
    assert_eq!(bridge.active_voice_count(), 0);
}

#[test]
fn mpe_upper_zone_voice_stealing_and_error_guards() {
    let mut cfg = MpeZoneConfig::default_lower();
    cfg.zone = MpeZoneKind::Upper;
    cfg.member_channel_count = 2;
    cfg.allow_voice_stealing = true;

    let mut bridge = match MpeVst3Bridge::new(cfg) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "上区 MPE 桥接器初始化失败：{err}");
            return;
        }
    };
    let n1 = match NoteId::new(10) {
        Ok(v) => v,
        Err(_) => return,
    };
    let n2 = match NoteId::new(11) {
        Ok(v) => v,
        Err(_) => return,
    };
    let n3 = match NoteId::new(12) {
        Ok(v) => v,
        Err(_) => return,
    };
    let ch1 = match bridge.bind_vst3_note(n1, 60) {
        Ok(v) => v,
        Err(_) => return,
    };
    let ch2 = match bridge.bind_vst3_note(n2, 64) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(ch1, 13);
    assert_eq!(ch2, 14);
    let ch3 = match bridge.bind_vst3_note(n3, 67) {
        Ok(v) => v,
        Err(_) => return,
    };
    assert_eq!(ch3, 13);
    assert_eq!(bridge.channel_for_note(n1), None);
    assert_eq!(bridge.channel_for_note(n3), Some(13));

    let bad_ev = Vst3NoteExpressionEvent {
        note_id: n3,
        type_id: NoteExpressionTypeId::Pan,
        sample_offset: 0,
        normalized_value: 0.5,
    };
    assert!(matches!(
        bridge.vst3_event_to_mpe(bad_ev),
        Err(NoteExpressionError::UnsupportedBridgeType {
            type_id: NoteExpressionTypeId::Pan
        })
    ));
}

#[test]
fn multi_track_concurrent_routing_conflict_arbitration() {
    let mut router = NoteExpressionRouter::new(ConflictArbitrationPolicy::HighestPriorityWins);
    assert!(
        router
            .set_policy_for_type(
                NoteExpressionTypeId::Brightness,
                ConflictArbitrationPolicy::AdditiveSumClamped
            )
            .is_ok()
    );
    assert!(
        router
            .set_policy_for_type(
                NoteExpressionTypeId::Vibrato,
                ConflictArbitrationPolicy::WeightedAverage
            )
            .is_ok()
    );

    let note_id = match NoteId::new(101) {
        Ok(v) => v,
        Err(_) => return,
    };
    let entries = [
        MultiTrackRouteEntry {
            source: RouteSourceId {
                track_id: 1,
                lane_id: 0,
            },
            note_id,
            type_id: NoteExpressionTypeId::Tuning,
            sample_offset: 256,
            normalized_value: 0.55,
            interpolation: CurveInterpolation::Linear,
            priority: 10,
            weight: 1.0,
            sequence_order: 1,
        },
        MultiTrackRouteEntry {
            source: RouteSourceId {
                track_id: 2,
                lane_id: 1,
            },
            note_id,
            type_id: NoteExpressionTypeId::Tuning,
            sample_offset: 256,
            normalized_value: 0.60,
            interpolation: CurveInterpolation::SmoothCubic,
            priority: 25,
            weight: 1.0,
            sequence_order: 2,
        },
        MultiTrackRouteEntry {
            source: RouteSourceId {
                track_id: 1,
                lane_id: 2,
            },
            note_id,
            type_id: NoteExpressionTypeId::Brightness,
            sample_offset: 256,
            normalized_value: 0.70,
            interpolation: CurveInterpolation::Linear,
            priority: 5,
            weight: 1.0,
            sequence_order: 3,
        },
        MultiTrackRouteEntry {
            source: RouteSourceId {
                track_id: 3,
                lane_id: 0,
            },
            note_id,
            type_id: NoteExpressionTypeId::Brightness,
            sample_offset: 256,
            normalized_value: 0.65,
            interpolation: CurveInterpolation::Linear,
            priority: 5,
            weight: 1.0,
            sequence_order: 4,
        },
        MultiTrackRouteEntry {
            source: RouteSourceId {
                track_id: 1,
                lane_id: 3,
            },
            note_id,
            type_id: NoteExpressionTypeId::Vibrato,
            sample_offset: 256,
            normalized_value: 0.20,
            interpolation: CurveInterpolation::Linear,
            priority: 1,
            weight: 1.0,
            sequence_order: 5,
        },
        MultiTrackRouteEntry {
            source: RouteSourceId {
                track_id: 4,
                lane_id: 0,
            },
            note_id,
            type_id: NoteExpressionTypeId::Vibrato,
            sample_offset: 256,
            normalized_value: 0.80,
            interpolation: CurveInterpolation::Linear,
            priority: 1,
            weight: 3.0,
            sequence_order: 6,
        },
    ];

    let records = match router.submit_concurrent_routes(&entries) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "多轨并发仲裁失败：{err}");
            return;
        }
    };
    assert_eq!(records.len(), 3);
    assert_eq!(router.audit_log().len(), 3);

    for rec in &records {
        assert!(rec.conflict_detected);
        match rec.type_id {
            NoteExpressionTypeId::Tuning => {
                assert_approx(rec.resolved_value, 0.60, 1e-12);
                assert_eq!(
                    rec.winning_sources,
                    vec![RouteSourceId {
                        track_id: 2,
                        lane_id: 1
                    }]
                );
                assert_eq!(rec.dropped_sources.len(), 1);
            }
            NoteExpressionTypeId::Brightness => {
                assert_approx(rec.resolved_value, 0.85, 1e-12);
                assert_eq!(rec.winning_sources.len(), 2);
                assert!(rec.dropped_sources.is_empty());
            }
            NoteExpressionTypeId::Vibrato => {
                assert_approx(rec.resolved_value, 0.65, 1e-12);
                assert_eq!(rec.winning_sources.len(), 2);
            }
            _ => {}
        }
    }

    let snapshot = match router.evaluate_note_snapshot(note_id, 256) {
        Ok(v) => v,
        Err(err) => {
            assert!(false, "音符快照评估失败：{err}");
            return;
        }
    };
    assert_approx(snapshot.tuning.semitones, 24.0, 1e-9);
    assert_approx(
        snapshot.brightness_profile.normalized_brightness,
        0.85,
        1e-12,
    );
    assert!(snapshot.brightness_profile.cutoff_multiplier > 2.5);
}

#[test]
fn chinese_error_messages_are_non_empty() {
    let err = NoteExpressionError::NoAvailableMpeChannel;
    let text = format!("{err}");
    assert!(text.contains("MPE"));
    assert!(text.contains("通道"));
}
