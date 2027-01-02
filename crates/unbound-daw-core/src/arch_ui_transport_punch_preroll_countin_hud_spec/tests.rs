use super::*;

fn sample_ctx_44k_120bpm() -> TransportTimingContext {
    let sig = TimeSignature::new(4, 4).unwrap_or_default();
    TransportTimingContext::new(44_100, 120.0, sig, 44_100 * 600).unwrap_or(
        TransportTimingContext {
            sample_rate_hz: 44_100,
            bpm: 120.0,
            time_signature: sig,
            timeline_end_samples: 44_100 * 600,
        },
    )
}

fn default_studio_theme() -> HudThemePreset {
    let registry = HudPresetRegistry::with_builtins();
    registry.get("studio_dark").unwrap_or(HudThemePreset {
        id: "studio_dark",
        display_name_zh: "录音室深色",
        pre_roll_fill: HudColorArgb::from_rgb_bytes(245, 166, 35, 96),
        pre_roll_border: HudColorArgb::from_rgb_bytes(245, 166, 35, 220),
        punch_active_fill: HudColorArgb::from_rgb_bytes(235, 64, 52, 128),
        punch_active_border: HudColorArgb::from_rgb_bytes(255, 92, 80, 240),
        post_roll_fill: HudColorArgb::from_rgb_bytes(74, 144, 226, 96),
        post_roll_border: HudColorArgb::from_rgb_bytes(74, 144, 226, 220),
        downbeat_color: HudColorArgb::from_rgb_bytes(255, 92, 64, 255),
        secondary_accent_color: HudColorArgb::from_rgb_bytes(255, 196, 61, 240),
        weak_beat_color: HudColorArgb::from_rgb_bytes(110, 190, 255, 210),
        subdivision_color: HudColorArgb::from_rgb_bytes(160, 170, 185, 140),
        hud_background: HudColorArgb::from_rgb_bytes(24, 26, 32, 230),
    })
}

#[test]
fn timing_context_rejects_invalid_values() {
    let sig = TimeSignature::new(4, 4).unwrap_or_default();
    let err_sr = TransportTimingContext::new(100, 120.0, sig, 44_100);
    assert!(err_sr.is_err());
    if let Err(e) = err_sr {
        assert!(e.to_string().contains("采样率无效"));
    }

    let err_bpm = TransportTimingContext::new(48_000, f64::NAN, sig, 48_000);
    assert!(err_bpm.is_err());
    if let Err(e) = err_bpm {
        assert!(e.to_string().contains("速度参数无效"));
    }

    let err_sig = TimeSignature::new(4, 3);
    assert!(err_sig.is_err());
    if let Err(e) = err_sig {
        assert!(e.to_string().contains("拍号无效"));
    }
}

#[test]
fn roll_duration_conversion_roundtrip_and_clamping() {
    let ctx = sample_ctx_44k_120bpm();
    let samples = convert_to_samples(2.0, RollDurationUnit::Bars, &ctx);
    assert_eq!(samples, Ok(176_400));

    let ms = convert_roll_duration(
        2.0,
        RollDurationUnit::Bars,
        RollDurationUnit::Milliseconds,
        &ctx,
    );
    assert!(matches!(ms, Ok(v) if (v - 4_000.0).abs() < 0.5));

    let beats = convert_roll_duration(
        1.0,
        RollDurationUnit::Seconds,
        RollDurationUnit::Beats,
        &ctx,
    );
    assert!(matches!(beats, Ok(v) if (v - 2.0).abs() < 0.01));

    let punch = PunchRangeSpec {
        start_samples: 44_100,
        end_samples: 44_100 * 600 - 22_050,
        mode: PunchMode::PunchInAndOut,
        armed: true,
        pre_roll_enabled: true,
        post_roll_enabled: true,
    };
    let roll_cfg = RollConfig::default();
    let window = roll_cfg.resolve_window(&punch, &ctx);
    assert!(window.is_ok());
    if let Ok(w) = window {
        assert!(w.was_pre_clamped);
        assert!(w.was_post_clamped);
        assert_eq!(w.pre_roll_start_samples, 0);
        assert_eq!(w.post_roll_end_samples, ctx.timeline_end_samples);
    }
}

#[test]
fn punch_highlight_segments_clip_strictly_to_viewport() {
    let ctx = sample_ctx_44k_120bpm();
    let punch = PunchRangeSpec {
        start_samples: 44_100 * 10,
        end_samples: 44_100 * 20,
        mode: PunchMode::PunchInAndOut,
        armed: true,
        pre_roll_enabled: true,
        post_roll_enabled: true,
    };
    let roll = RollConfig::default().resolve_window(&punch, &ctx);
    assert!(roll.is_ok());
    let Some(resolved) = roll.ok() else {
        return;
    };
    let theme = default_studio_theme();
    let segs = compute_highlight_segments(
        &punch,
        &resolved,
        44_100 * 8,
        44_100 * 22,
        1_000.0,
        44_100 * 12,
        &theme,
    );
    assert!(segs.is_ok());
    if let Ok(list) = segs {
        assert_eq!(list.len(), 3);
        assert_eq!(list[0].zone, PunchZone::InPreRoll);
        assert!(!list[0].is_active);
        assert_eq!(list[1].zone, PunchZone::ActivePunch);
        assert!(list[1].is_active);
        assert_eq!(list[2].zone, PunchZone::InPostRoll);
        assert!(!list[2].is_active);
        for seg in &list {
            assert!(seg.x_px >= 0.0);
            assert!(seg.x_px + seg.width_px <= 1_000.0001);
            assert!(seg.width_px > 0.0);
        }
    }
}

#[test]
fn punch_validation_and_zone_classification() {
    let ctx = sample_ctx_44k_120bpm();
    let bad_punch = PunchRangeSpec {
        start_samples: 200_000,
        end_samples: 200_000,
        mode: PunchMode::PunchInAndOut,
        armed: true,
        pre_roll_enabled: false,
        post_roll_enabled: false,
    };
    assert!(bad_punch.validate(&ctx).is_err());

    let disabled = PunchRangeSpec {
        start_samples: 0,
        end_samples: 0,
        mode: PunchMode::Disabled,
        armed: false,
        pre_roll_enabled: false,
        post_roll_enabled: false,
    };
    let roll = RollConfig::default().resolve_window(&disabled, &ctx);
    assert!(roll.is_ok());
    if let Ok(w) = roll {
        assert_eq!(disabled.classify_position(100, &w), PunchZone::Inactive);
    }
}

#[test]
fn beat_flash_distinguishes_downbeat_accent_and_weak_beat() {
    let sig = TimeSignature::new(4, 4).unwrap_or_default();
    let policy = BeatFlashPolicy::default();
    let theme = default_studio_theme();
    let custom = BTreeMap::new();

    let downbeat = evaluate_beat_flash(0, 0.0, sig, &policy, &theme, &custom);
    let accent = evaluate_beat_flash(2, 0.0, sig, &policy, &theme, &custom);
    let weak = evaluate_beat_flash(1, 0.0, sig, &policy, &theme, &custom);
    let decayed = evaluate_beat_flash(0, 0.9, sig, &policy, &theme, &custom);

    assert!(downbeat.is_ok() && accent.is_ok() && weak.is_ok() && decayed.is_ok());
    if let (Ok(d), Ok(a), Ok(w), Ok(dec)) = (downbeat, accent, weak, decayed) {
        assert_eq!(d.strength, BeatStrength::Downbeat);
        assert_eq!(d.label_zh, "强拍");
        assert!(d.is_lit);
        assert_eq!(a.strength, BeatStrength::SecondaryAccent);
        assert_eq!(a.label_zh, "次强拍");
        assert_eq!(w.strength, BeatStrength::WeakBeat);
        assert_eq!(w.label_zh, "弱拍");
        assert!(d.scale_factor > a.scale_factor);
        assert!(a.scale_factor > w.scale_factor);
        assert!(!dec.is_lit);
        assert!((dec.intensity - policy.min_idle_intensity).abs() < 1e-9);
    }

    let invalid_phase = evaluate_beat_flash(0, 1.5, sig, &policy, &theme, &custom);
    assert!(invalid_phase.is_err());
}

#[test]
fn count_in_state_machine_full_lifecycle_and_layout() {
    let ctx = sample_ctx_44k_120bpm();
    let sig = TimeSignature::new(4, 4).unwrap_or_default();
    let theme = default_studio_theme();
    let mut sm = match CountInStateMachine::new(2, true, sig, BeatFlashPolicy::default(), theme) {
        Ok(m) => m,
        Err(_) => return,
    };

    assert_eq!(sm.phase(), CountInPhase::Idle);
    assert!(sm.enter_post_roll().is_err());
    assert!(sm.arm().is_ok());
    assert_eq!(sm.phase(), CountInPhase::Armed);
    assert!(sm.start_count_in().is_ok());
    assert_eq!(sm.total_count_in_beats(), 8);

    let snap_start = sm.advance_elapsed_samples(0, &ctx);
    assert!(snap_start.is_ok());
    if let Ok(s) = snap_start {
        assert_eq!(s.display_text, "8");
        assert_eq!(s.remaining_beats, 8);
        assert_eq!(s.flash.strength, BeatStrength::Downbeat);
    }

    let snap_mid = sm.advance_elapsed_samples(22_050 * 4, &ctx);
    assert!(snap_mid.is_ok());
    if let Ok(s) = snap_mid {
        assert_eq!(s.display_text, "4");
        assert_eq!(s.current_bar, 2);
        assert_eq!(s.current_beat_in_bar, 0);
    }

    let snap_done = sm.advance_elapsed_samples(22_050 * 8, &ctx);
    assert!(snap_done.is_ok());
    if let Ok(s) = snap_done {
        assert_eq!(s.phase, CountInPhase::Recording);
        assert_eq!(s.display_text, "录");
    }

    assert!(sm.enter_post_roll().is_ok());
    assert_eq!(sm.phase(), CountInPhase::PostRoll);
    assert!(sm.complete().is_ok());
    assert_eq!(sm.phase(), CountInPhase::Completed);

    let layout = sm.layout_metrics(1280.0, 720.0);
    assert!(layout.is_ok());
    if let Ok(m) = layout {
        assert!(m.countdown_font_px >= 32.0);
        assert!(m.panel_x_px + m.panel_width_px <= 1280.0);
        assert!(m.panel_y_px + m.panel_height_px <= 720.0);
    }
    assert!(sm.layout_metrics(40.0, 40.0).is_err());
}

#[test]
fn preset_registry_and_custom_accent_pattern() {
    let registry = HudPresetRegistry::with_builtins();
    let ids = registry.list_ids();
    assert!(ids.contains(&"studio_dark".to_owned()));
    assert!(ids.contains(&"stage_high_contrast".to_owned()));
    assert!(ids.contains(&"compact_minimal".to_owned()));
    assert!(registry.get("nonexistent").is_err());

    let sig = TimeSignature::new(7, 8).unwrap_or_default();
    let theme = default_studio_theme();
    let mut pattern = BTreeMap::new();
    pattern.insert(0, BeatStrength::Downbeat);
    pattern.insert(3, BeatStrength::SecondaryAccent);
    pattern.insert(5, BeatStrength::SecondaryAccent);
    let sm = CountInStateMachine::new(1, false, sig, BeatFlashPolicy::default(), theme)
        .and_then(|m| m.with_accent_pattern(pattern));
    assert!(sm.is_ok());

    let mut bad_pattern = BTreeMap::new();
    bad_pattern.insert(9, BeatStrength::Downbeat);
    let bad_sm = CountInStateMachine::new(1, false, sig, BeatFlashPolicy::default(), theme)
        .and_then(|m| m.with_accent_pattern(bad_pattern));
    assert!(bad_sm.is_err());
}
