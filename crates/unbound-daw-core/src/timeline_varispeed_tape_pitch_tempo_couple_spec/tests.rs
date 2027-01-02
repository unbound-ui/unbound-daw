use super::*;

#[test]
fn tape_coupled_ratio_and_semitones_roundtrip() {
    let semi_up = rate_to_semitones(2.0).ok().unwrap_or(0.0);
    assert!((semi_up - 12.0).abs() < 1e-9);

    let semi_down = rate_to_semitones(0.5).ok().unwrap_or(0.0);
    assert!((semi_down + 12.0).abs() < 1e-9);

    let rate_back = semitones_to_rate(7.0).ok().unwrap_or(0.0);
    let semi_back = rate_to_semitones(rate_back).ok().unwrap_or(0.0);
    assert!((semi_back - 7.0).abs() < 1e-9);

    let cents = rate_to_cents(2.0).ok().unwrap_or(0.0);
    assert!((cents - 1200.0).abs() < 1e-6);
}

#[test]
fn invalid_rates_and_bounds_return_chinese_errors() {
    let err = rate_to_semitones(0.0).err();
    assert_eq!(err, Some(VarispeedError::InvalidRate));
    if let Some(e) = err {
        assert_eq!(e.to_string(), "变速比例必须为有限正数");
    }

    let err_nan = rate_to_semitones(f64::NAN).err();
    assert_eq!(err_nan, Some(VarispeedError::InvalidRate));

    let err_bpm = VarispeedSessionSpec::new(-120.0, 48_000).err();
    assert_eq!(err_bpm, Some(VarispeedError::InvalidBpm));

    let err_sr = VarispeedSessionSpec::new(120.0, 0).err();
    assert_eq!(err_sr, Some(VarispeedError::InvalidSampleRate));

    let bounds_err = VarispeedSessionSpec::new(120.0, 48_000)
        .ok()
        .and_then(|s| s.with_rate_bounds(2.0, 1.5).err());
    assert_eq!(bounds_err, Some(VarispeedError::InvalidBounds));
}

#[test]
fn session_modes_couple_and_decouple_tempo_and_pitch() {
    let mut session = match VarispeedSessionSpec::new(120.0, 48_000) {
        Ok(s) => s,
        Err(_) => return,
    };

    let coupled = match session.set_mode_and_rate(VarispeedMode::TapeCoupled, 2.0) {
        Ok(c) => c,
        Err(_) => return,
    };
    assert!(session.is_tape_coupled());
    assert!((coupled.effective_bpm - 240.0).abs() < 1e-9);
    assert!((coupled.effective_sample_rate - 96_000.0).abs() < 1e-6);
    assert!((coupled.semitones - 12.0).abs() < 1e-9);
    assert!((coupled.duration_scale - 0.5).abs() < 1e-9);

    let speed_only = match session.set_mode_and_rate(VarispeedMode::SpeedOnly, 0.5) {
        Ok(c) => c,
        Err(_) => return,
    };
    assert!(!session.is_tape_coupled());
    assert!((speed_only.effective_bpm - 60.0).abs() < 1e-9);
    assert!((speed_only.semitones - 0.0).abs() < 1e-9);
    assert!((speed_only.duration_scale - 2.0).abs() < 1e-9);

    let pitch_only = match session.set_mode_and_rate(VarispeedMode::PitchOnly, 2.0) {
        Ok(c) => c,
        Err(_) => return,
    };
    assert!((pitch_only.effective_bpm - 120.0).abs() < 1e-9);
    assert!((pitch_only.semitones - 12.0).abs() < 1e-9);
    assert!((pitch_only.duration_scale - 1.0).abs() < 1e-9);

    let reset_snap = session.reset();
    assert_eq!(reset_snap.mode, VarispeedMode::Off);
    assert!((reset_snap.rate - 1.0).abs() < 1e-9);
    assert!((reset_snap.semitones - 0.0).abs() < 1e-9);
}

#[test]
fn semitone_setter_and_range_validation() {
    let mut session = match VarispeedSessionSpec::new(100.0, 44_100) {
        Ok(s) => s,
        Err(_) => return,
    };
    let snap = match session.set_semitones(-12.0) {
        Ok(c) => c,
        Err(_) => return,
    };
    assert!((snap.rate - 0.5).abs() < 1e-9);
    assert!((snap.effective_bpm - 50.0).abs() < 1e-9);

    let over = session.set_semitones(36.0).err();
    assert!(matches!(
        over,
        Some(VarispeedError::SemitonesOutOfRange { .. })
    ));

    let rate_over = session
        .set_mode_and_rate(VarispeedMode::TapeCoupled, 8.0)
        .err();
    assert!(matches!(
        rate_over,
        Some(VarispeedError::RateOutOfRange { .. })
    ));
}

#[test]
fn frame_mapping_and_clip_duration_scaling() {
    let tl = map_source_frame_to_timeline(48_000, 2.0).ok();
    assert_eq!(tl, Some(24_000));
    let src = map_timeline_frame_to_source(24_000, 2.0).ok();
    assert_eq!(src, Some(48_000));

    let mut session = match VarispeedSessionSpec::new(120.0, 48_000) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert_eq!(
        session.effective_clip_duration_frames(0).err(),
        Some(VarispeedError::InvalidDuration)
    );
    let _ = session.set_mode_and_rate(VarispeedMode::TapeCoupled, 0.5);
    assert_eq!(
        session.effective_clip_duration_frames(48_000).ok(),
        Some(96_000)
    );
}

#[test]
fn transient_protection_filters_clamps_and_avoids_overlap() {
    let mut session = match VarispeedSessionSpec::new(120.0, 48_000) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert!(session.register_track(1, false).is_ok());
    assert!(session.register_track(2, true).is_ok());
    assert_eq!(
        session.register_track(1, false).err(),
        Some(VarispeedError::DuplicateTrackId(1))
    );
    assert_eq!(session.track_ids(), vec![1, 2]);

    let markers = vec![
        TransientMarker {
            id: 10,
            position_frames: 1_000,
            strength: 0.2,
            locked: false,
        },
        TransientMarker {
            id: 11,
            position_frames: 2_000,
            strength: 0.8,
            locked: false,
        },
        TransientMarker {
            id: 12,
            position_frames: 2_200,
            strength: 0.9,
            locked: false,
        },
        TransientMarker {
            id: 13,
            position_frames: 2_400,
            strength: 0.1,
            locked: true,
        },
    ];
    assert!(session.replace_track_markers(1, markers).is_ok());
    let _ = session.set_mode_and_rate(VarispeedMode::TapeCoupled, 2.0);

    let cfg = TransientProtectionConfig {
        enabled: true,
        sensitivity: 0.5,
        attack_preserve_frames: 400,
        min_spacing_frames: 300,
        crossfade_frames: 64,
        high_speed_clamp_ratio: 0.5,
    };
    let spans = match session.evaluate_track_protection(1, cfg) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert_eq!(spans.len(), 2);
    assert_eq!(spans[0].marker_id, 11);
    assert_eq!(spans[0].peak_frame, 1_000);
    assert_eq!(spans[0].preserved_attack_frames, 200);
    assert_eq!(spans[1].marker_id, 13);
    assert_eq!(spans[1].peak_frame, 1_200);
    assert!(spans[0].end_frame <= spans[1].start_frame);
}

#[test]
fn pinned_track_bypass_and_marker_order_validation() {
    let mut session = match VarispeedSessionSpec::new(128.0, 48_000) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert!(session.register_track(7, false).is_ok());
    assert!(session.set_track_bypass(7, true).is_ok());
    assert!(session.pin_transient_track(7).is_ok());
    assert!(session.pinned_tracks().contains(&7));

    let bad_markers = vec![
        TransientMarker {
            id: 1,
            position_frames: 500,
            strength: 0.5,
            locked: false,
        },
        TransientMarker {
            id: 2,
            position_frames: 500,
            strength: 0.6,
            locked: false,
        },
    ];
    assert_eq!(
        session.replace_track_markers(7, bad_markers).err(),
        Some(VarispeedError::MarkerOutOfOrder {
            track_id: 7,
            frame: 500,
        })
    );

    let good_markers = vec![TransientMarker {
        id: 3,
        position_frames: 1_000,
        strength: 0.1,
        locked: false,
    }];
    assert!(session.replace_track_markers(7, good_markers).is_ok());
    let _ = session.set_mode_and_rate(VarispeedMode::TapeCoupled, 2.0);
    let cfg = TransientProtectionConfig {
        enabled: false,
        ..TransientProtectionConfig::default()
    };
    let spans = match session.evaluate_track_protection(7, cfg) {
        Ok(s) => s,
        Err(_) => return,
    };
    assert_eq!(spans.len(), 1);
    assert_eq!(spans[0].peak_frame, 1_000);
    assert!(session.unpin_transient_track(7));
}
