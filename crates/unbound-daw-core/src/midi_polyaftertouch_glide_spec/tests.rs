use super::*;

#[test]
fn interpolation_curves_cover_endpoints() {
    for curve in [
        InterpolationCurve::Linear,
        InterpolationCurve::Exponential,
        InterpolationCurve::SCurve,
        InterpolationCurve::Step,
    ] {
        let start = curve.evaluate(0.0, 2.0);
        let end = curve.evaluate(1.0, 2.0);
        assert_eq!(start, Ok(0.0));
        assert_eq!(end, Ok(1.0));
    }
}

#[test]
fn poly_aftertouch_interpolator_smooths_attack_and_release() {
    let config = AftertouchSmoothingConfig {
        sample_rate_hz: 1000.0,
        attack_ms: 10.0,
        release_ms: 20.0,
        deadzone: 0.0,
        curve: InterpolationCurve::Linear,
        curve_exponent: 1.0,
    };
    let mut interp = match PolyAftertouchInterpolator::new(config) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "初始化失败：{err}");
            return;
        }
    };
    assert!(interp.set_target(60, 1.0).is_ok());
    let mid = match interp.advance_frames(5) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "推进失败：{err}");
            return;
        }
    };
    let mid_val = mid.get(&60).copied().unwrap_or(0.0);
    assert!((mid_val - 0.5).abs() < 1e-6);

    let full = match interp.advance_frames(5) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "推进失败：{err}");
            return;
        }
    };
    let full_val = full.get(&60).copied().unwrap_or(0.0);
    assert!((full_val - 1.0).abs() < 1e-6);

    assert!(interp.set_target(60, 0.0).is_ok());
    let rel = match interp.advance_frames(10) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "释放推进失败：{err}");
            return;
        }
    };
    let rel_val = rel.get(&60).copied().unwrap_or(1.0);
    assert!((rel_val - 0.5).abs() < 1e-6);
    assert_eq!(interp.active_note_count(), 1);
}

#[test]
fn aftertouch_deadzone_filters_low_pressure() {
    let config = AftertouchSmoothingConfig {
        sample_rate_hz: 48_000.0,
        attack_ms: 0.0,
        release_ms: 0.0,
        deadzone: 0.1,
        curve: InterpolationCurve::Linear,
        curve_exponent: 1.0,
    };
    let filtered_low = config.apply_deadzone(0.08);
    assert_eq!(filtered_low, Ok(0.0));
    let filtered_mid = match config.apply_deadzone(0.55) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "死区映射失败：{err}");
            return;
        }
    };
    assert!((filtered_mid - 0.5).abs() < 1e-6);
}

#[test]
fn aftertouch_ramp_and_validation_errors_are_chinese() {
    let config = AftertouchSmoothingConfig {
        sample_rate_hz: 48_000.0,
        attack_ms: 10.0,
        release_ms: 10.0,
        deadzone: 0.0,
        curve: InterpolationCurve::SCurve,
        curve_exponent: 1.0,
    };
    let ramp = match evaluate_aftertouch_ramp(&config, 0.0, 1.0, 5) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "斜坡计算失败：{err}");
            return;
        }
    };
    assert_eq!(ramp.len(), 5);
    assert!((ramp[0] - 0.0).abs() < 1e-6);
    assert!((ramp[2] - 0.5).abs() < 1e-6);
    assert!((ramp[4] - 1.0).abs() < 1e-6);

    let err = GlideSpecError::InvalidNoteNumber(128).to_string();
    assert!(err.contains("音符编号"));
    assert!(
        GlideSpecError::InvalidSampleRate(0.0)
            .to_string()
            .contains("采样率")
    );
    assert!(
        GlideSpecError::InvalidPressure(1.5)
            .to_string()
            .contains("触后压力")
    );
}

#[test]
fn glide_legato_last_note_priority_and_release() {
    let config = GlideConfig {
        mode: GlideMode::Legato,
        priority: RetriggerPriority::LastNote,
        glide_time_ms: 100.0,
        curve: InterpolationCurve::Linear,
        curve_exponent: 1.0,
        max_held_notes: 8,
        retrigger_on_release: false,
    };
    let mut resolver = match GlidePriorityResolver::new(config) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "滑音解析器初始化失败：{err}");
            return;
        }
    };

    let first = match resolver.note_on(60, 100) {
        Ok(Some(ev)) => ev,
        _ => {
            assert!(false, "首音触发事件缺失");
            return;
        }
    };
    assert!(first.retriggered);
    assert!((first.glide_duration_ms - 0.0).abs() < 1e-6);

    let second = match resolver.note_on(72, 100) {
        Ok(Some(ev)) => ev,
        _ => {
            assert!(false, "连奏滑音事件缺失");
            return;
        }
    };
    assert!(!second.retriggered);
    assert!((second.glide_duration_ms - 100.0).abs() < 1e-6);
    assert!((second.from_pitch_semitones - 60.0).abs() < 1e-6);
    assert!((second.to_pitch_semitones - 72.0).abs() < 1e-6);

    let mid_pitch = match resolver.sample_pitch_at(&second, 50.0) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "采样滑音失败：{err}");
            return;
        }
    };
    assert!((mid_pitch - 66.0).abs() < 1e-6);

    let released = match resolver.note_off(72) {
        Ok(Some(ev)) => ev,
        _ => {
            assert!(false, "释放回滑事件缺失");
            return;
        }
    };
    assert_eq!(released.note, 60);
    assert!(!released.retriggered);
    assert_eq!(resolver.current_note(), Some(60));
}

#[test]
fn glide_priorities_high_low_first_and_velocity() {
    let cases = [
        (RetriggerPriority::FirstNote, 60u8),
        (RetriggerPriority::LowNote, 55u8),
        (RetriggerPriority::HighNote, 72u8),
        (RetriggerPriority::HighestVelocity, 64u8),
    ];
    for (priority, expected_note) in cases {
        let config = GlideConfig {
            mode: GlideMode::Always,
            priority,
            glide_time_ms: 40.0,
            curve: InterpolationCurve::Linear,
            curve_exponent: 1.0,
            max_held_notes: 8,
            retrigger_on_release: true,
        };
        let mut resolver = match GlidePriorityResolver::new(config) {
            Ok(val) => val,
            Err(err) => {
                assert!(false, "初始化失败：{err}");
                return;
            }
        };
        assert!(resolver.note_on(60, 80).is_ok());
        assert!(resolver.note_on(55, 70).is_ok());
        assert!(resolver.note_on(72, 90).is_ok());
        assert!(resolver.note_on(64, 120).is_ok());
        assert_eq!(resolver.current_note(), Some(expected_note));
        assert_eq!(resolver.held_count(), 4);
    }
}

#[test]
fn glide_ramp_and_digest_determinism() {
    let config = GlideConfig {
        mode: GlideMode::Always,
        priority: RetriggerPriority::LastNote,
        glide_time_ms: 80.0,
        curve: InterpolationCurve::Linear,
        curve_exponent: 1.0,
        max_held_notes: 4,
        retrigger_on_release: true,
    };
    let ramp = match evaluate_glide_ramp(&config, 60.0, 72.0, 5) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "滑音斜坡失败：{err}");
            return;
        }
    };
    assert_eq!(ramp.len(), 5);
    assert!((ramp[0] - 60.0).abs() < 1e-6);
    assert!((ramp[2] - 66.0).abs() < 1e-6);
    assert!((ramp[4] - 72.0).abs() < 1e-6);

    let mut r1 = match GlidePriorityResolver::new(config) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "解析器 1 创建失败：{err}");
            return;
        }
    };
    let mut r2 = match GlidePriorityResolver::new(config) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "解析器 2 创建失败：{err}");
            return;
        }
    };
    assert!(r1.note_on(60, 100).is_ok());
    assert!(r2.note_on(60, 100).is_ok());
    assert_eq!(r1.digest_fnv1a(), r2.digest_fnv1a());
    r1.clear();
    assert_eq!(r1.held_count(), 0);
    assert_eq!(r1.current_note(), None);
}
