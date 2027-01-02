use super::*;

fn default_stack() -> LooperOverdubStack {
    match LooperOverdubStack::new(LooperConfig::default_live()) {
        Ok(stack) => stack,
        Err(err) => {
            assert!(false, "初始化默认循环器失败：{}", err);
            loop {}
        }
    }
}

fn commit_base(stack: &mut LooperOverdubStack, frames: u64) -> u64 {
    assert_eq!(stack.begin_base_record(), Ok(()));
    match stack.commit_base_layer("基础吉他".to_string(), frames, 0.85, 0.35, 100) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "提交基础层失败：{}", err);
            0
        }
    }
}

fn commit_overdub(stack: &mut LooperOverdubStack, label: &str, frames: u64, ts: u64) -> u64 {
    assert_eq!(stack.begin_overdub(), Ok(()));
    match stack.commit_overdub_layer(label.to_string(), frames, 0.65, 0.25, ts) {
        Ok(id) => id,
        Err(err) => {
            assert!(false, "提交叠录层失败：{}", err);
            0
        }
    }
}

#[test]
fn config_validation_rejects_out_of_range_values() {
    let mut cfg = LooperConfig::default_live();
    cfg.sample_rate_hz = 1_000;
    assert_eq!(
        cfg.validate(),
        Err(LooperStackError::InvalidSampleRate(1_000))
    );

    let mut cfg = LooperConfig::default_live();
    cfg.max_layers = 1;
    assert!(matches!(
        cfg.validate(),
        Err(LooperStackError::InvalidConfig(_))
    ));

    let mut cfg = LooperConfig::default_live();
    cfg.max_undo_steps = 0;
    assert!(matches!(
        cfg.validate(),
        Err(LooperStackError::InvalidConfig(_))
    ));

    let mut cfg = LooperConfig::default_live();
    cfg.boundary_fade_ms = 0.1;
    assert_eq!(
        cfg.validate(),
        Err(LooperStackError::InvalidFadeWindowMs(0.1))
    );

    let mut cfg = LooperConfig::default_live();
    cfg.overdub_feedback = 1.5;
    assert_eq!(cfg.validate(), Err(LooperStackError::InvalidFeedback(1.5)));
}

#[test]
fn base_record_and_overdub_commit_flow() {
    let mut stack = default_stack();
    assert_eq!(stack.state(), LooperStackState::Empty);

    let base_id = commit_base(&mut stack, 48_000);
    assert_eq!(base_id, 1);
    assert_eq!(stack.state(), LooperStackState::Playing);
    assert_eq!(stack.loop_frames(), 48_000);

    let d1 = commit_overdub(&mut stack, "贝斯叠录", 48_000, 200);
    let d2 = commit_overdub(&mut stack, "节奏打击乐", 48_000, 300);
    assert_eq!(d1, 2);
    assert_eq!(d2, 3);

    let snap = stack.snapshot();
    assert_eq!(snap.active_layer_count, 3);
    assert_eq!(snap.audible_layer_count, 3);
    assert_eq!(snap.undo_depth, 3);
    assert_eq!(snap.redo_depth, 0);
    assert!((snap.loop_duration_ms - 1_000.0).abs() < 1e-6);
}

#[test]
fn undo_redo_single_step_overdub_and_clear_redo_on_new_action() {
    let mut stack = default_stack();
    commit_base(&mut stack, 4_800);
    let d1 = commit_overdub(&mut stack, "主音", 4_800, 200);
    let d2 = commit_overdub(&mut stack, "和声", 4_800, 300);

    let undone = stack.undo();
    assert!(undone.is_ok());
    assert_eq!(
        stack.layer(d2).map(|layer| layer.status),
        Some(LayerStatus::Undone)
    );
    assert!(stack.can_redo());
    assert_eq!(stack.audible_layers().len(), 2);

    let redone = stack.redo();
    assert!(redone.is_ok());
    assert_eq!(
        stack.layer(d2).map(|layer| layer.status),
        Some(LayerStatus::Active)
    );
    assert_eq!(stack.audible_layers().len(), 3);

    assert!(stack.undo().is_ok());
    let d3 = commit_overdub(&mut stack, "新和声", 4_800, 400);
    assert_eq!(d3, 4);
    assert!(!stack.can_redo());
    assert_eq!(stack.redo(), Err(LooperStackError::NothingToRedo));
    assert!(stack.layer(d1).is_some());
}

#[test]
fn undo_base_layer_returns_to_empty_and_redo_restores() {
    let mut stack = default_stack();
    let base_id = commit_base(&mut stack, 9_600);
    assert_eq!(stack.state(), LooperStackState::Playing);

    assert!(stack.undo().is_ok());
    assert_eq!(stack.state(), LooperStackState::Empty);
    assert_eq!(stack.loop_frames(), 0);
    assert_eq!(
        stack.layer(base_id).map(|layer| layer.status),
        Some(LayerStatus::Undone)
    );

    assert!(stack.redo().is_ok());
    assert_eq!(stack.state(), LooperStackState::Playing);
    assert_eq!(stack.loop_frames(), 9_600);
    assert_eq!(
        stack.layer(base_id).map(|layer| layer.status),
        Some(LayerStatus::Active)
    );
}

#[test]
fn mute_solo_and_gain_controls_are_undoable() {
    let mut stack = default_stack();
    let base_id = commit_base(&mut stack, 4_800);
    let d1 = commit_overdub(&mut stack, "合成器", 4_800, 200);

    assert_eq!(stack.set_layer_muted(base_id, true, 250), Ok(()));
    assert_eq!(stack.audible_layers().len(), 1);
    assert_eq!(stack.audible_layers()[0].id, d1);

    assert_eq!(stack.set_layer_solo(base_id, true, 300), Ok(()));
    assert_eq!(stack.audible_layers().len(), 1);
    assert_eq!(stack.audible_layers()[0].id, base_id);

    assert_eq!(stack.set_layer_gain_db(base_id, -6.0, 350), Ok(()));
    let gain_after = stack
        .layer(base_id)
        .map(|layer| layer.gain_db)
        .unwrap_or(0.0);
    assert!((gain_after - (-6.0)).abs() < 1e-6);

    assert!(stack.undo().is_ok());
    let gain_restored = stack
        .layer(base_id)
        .map(|layer| layer.gain_db)
        .unwrap_or(-1.0);
    assert!((gain_restored - 0.0).abs() < 1e-6);

    assert!(stack.undo().is_ok());
    assert_eq!(
        stack.layer(base_id).map(|layer| layer.status),
        Some(LayerStatus::Muted)
    );

    assert!(stack.undo().is_ok());
    assert_eq!(
        stack.layer(base_id).map(|layer| layer.status),
        Some(LayerStatus::Active)
    );
}

#[test]
fn boundary_envelope_applies_seamless_fade_in_and_out() {
    let mut stack = default_stack();
    commit_base(&mut stack, 4_800);
    let env = match stack.boundary_envelope() {
        Ok(env) => env,
        Err(err) => {
            assert!(false, "创建边界包络失败：{}", err);
            return;
        }
    };
    assert_eq!(env.fade_frames, 240);
    assert!((env.envelope_gain(0) - 0.0).abs() < 1e-9);
    assert!((env.envelope_gain(4_799) - 0.0).abs() < 1e-9);
    assert!((env.envelope_gain(2_400) - 1.0).abs() < 1e-9);

    let mut samples = vec![1.0_f32; 4_800];
    let touched = match env.apply_to_buffer(&mut samples) {
        Ok(n) => n,
        Err(err) => {
            assert!(false, "应用边界淡化失败：{}", err);
            0
        }
    };
    assert_eq!(touched, 480);
    assert!(samples[0].abs() < 1e-6);
    assert!(samples[4_799].abs() < 1e-6);
    assert!((samples[2_400] - 1.0).abs() < 1e-6);
}

#[test]
fn boundary_crossfade_seam_preserves_equal_power() {
    let env = match BoundaryFadeEnvelope::new(FadeCurveShape::EqualPower, 16, 256) {
        Ok(env) => env,
        Err(err) => {
            assert!(false, "创建等功率包络失败：{}", err);
            return;
        }
    };
    let tail = vec![1.0_f32; 8];
    let head = vec![1.0_f32; 8];
    let mut out = Vec::new();
    assert_eq!(env.crossfade_seam(&tail, &head, &mut out), Ok(()));
    assert_eq!(out.len(), 8);
    assert!((out[0] - 1.0).abs() < 1e-5);
    assert!((out[7] - 1.0).abs() < 1e-5);
    assert!(out[3] >= 1.0);
}

#[test]
fn clear_all_and_undo_restore_entire_stack() {
    let mut stack = default_stack();
    commit_base(&mut stack, 4_800);
    commit_overdub(&mut stack, "层一", 4_800, 200);
    commit_overdub(&mut stack, "层二", 4_800, 300);

    assert_eq!(stack.clear_all(500), Ok(()));
    assert_eq!(stack.state(), LooperStackState::Empty);
    assert_eq!(stack.ordered_layers().len(), 0);

    assert!(stack.undo().is_ok());
    assert_eq!(stack.state(), LooperStackState::Stopped);
    assert_eq!(stack.ordered_layers().len(), 3);
    assert_eq!(stack.loop_frames(), 4_800);
}

#[test]
fn stack_full_and_undo_capacity_limits_enforced() {
    let cfg = LooperConfig {
        sample_rate_hz: 48_000,
        max_layers: 2,
        max_undo_steps: 2,
        boundary_fade_ms: 5.0,
        fade_curve: FadeCurveShape::Linear,
        overdub_feedback: 0.9,
    };
    let mut stack = match LooperOverdubStack::new(cfg) {
        Ok(s) => s,
        Err(err) => {
            assert!(false, "初始化失败：{}", err);
            return;
        }
    };
    commit_base(&mut stack, 2_400);
    commit_overdub(&mut stack, "唯一叠录层", 2_400, 200);
    assert_eq!(
        stack.begin_overdub(),
        Err(LooperStackError::StackFull { current: 2, max: 2 })
    );

    assert_eq!(stack.set_layer_muted(2, true, 300), Ok(()));
    let snap = stack.snapshot();
    assert_eq!(snap.undo_depth, 2);
}

#[test]
fn overdub_length_mismatch_and_non_finite_guards() {
    let mut stack = default_stack();
    commit_base(&mut stack, 4_800);
    assert_eq!(stack.begin_overdub(), Ok(()));
    assert_eq!(
        stack.commit_overdub_layer("错误长度".to_string(), 2_400, 0.5, 0.2, 200),
        Err(LooperStackError::BufferLengthMismatch {
            expected: 4_800,
            actual: 2_400,
        })
    );
    assert_eq!(stack.cancel_recording(), Ok(()));
    assert_eq!(stack.state(), LooperStackState::Playing);

    assert_eq!(
        stack.mix_overdub_sample(f64::NAN, 0.2),
        Err(LooperStackError::NonFiniteSample)
    );
    assert_eq!(stack.mix_overdub_sample(0.6, 0.8), Ok(1.0));
}
