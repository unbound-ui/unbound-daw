use super::{
    JumpDirective, JumpEventKind, PlayPassKind, ScoreBarSpec, UnrollConfig, UnrollError,
    VoltaEnding, build_logical_to_playback_map, build_playback_to_logical_map, unroll_score,
};

fn simple_bars(count: u32, ticks: u64) -> Vec<ScoreBarSpec> {
    (1..=count).map(|n| ScoreBarSpec::new(n, ticks)).collect()
}

#[test]
fn dc_al_fine_with_no_repeat_on_dc_toggle() {
    let mut bars = simple_bars(4, 480);
    bars[0] = bars[0].clone().with_start_repeat();
    bars[1] = bars[1].clone().with_end_repeat(2).with_fine();
    bars[3] = bars[3].clone().with_jump(JumpDirective::DaCapoAlFine);

    let cfg_skip = UnrollConfig {
        no_repeat_on_dc: true,
        ..UnrollConfig::default()
    };
    let tl_skip = unroll_score(&bars, &cfg_skip);
    assert!(tl_skip.is_ok());
    let tl_skip = match tl_skip {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(tl_skip.logical_bars(), vec![1, 2, 1, 2, 3, 4, 1, 2]);
    assert_eq!(tl_skip.total_ticks, 8 * 480);
    assert_eq!(tl_skip.total_playback_bars, 8);
    assert_eq!(tl_skip.total_jumps, 2);

    let cfg_keep = UnrollConfig {
        no_repeat_on_dc: false,
        ..UnrollConfig::default()
    };
    let tl_keep = match unroll_score(&bars, &cfg_keep) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(tl_keep.logical_bars(), vec![1, 2, 1, 2, 3, 4, 1, 2]);
}

#[test]
fn ds_al_coda_with_double_repeat_barlines() {
    let mut bars = simple_bars(6, 100);
    bars[0] = bars[0].clone().with_start_repeat();
    bars[1] = bars[1].clone().with_end_repeat(2).with_segno();
    bars[2] = bars[2].clone().with_start_repeat().with_to_coda();
    bars[3] = bars[3].clone().with_end_repeat(2);
    bars[4] = bars[4].clone().with_jump(JumpDirective::DalSegnoAlCoda);
    bars[5] = bars[5].clone().with_coda_target();

    let cfg_skip = UnrollConfig {
        no_repeat_on_dc: true,
        ..UnrollConfig::default()
    };
    let tl_skip = match unroll_score(&bars, &cfg_skip) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(
        tl_skip.logical_bars(),
        vec![1, 2, 1, 2, 3, 4, 3, 4, 5, 2, 3, 6]
    );
    assert!(
        tl_skip
            .jump_events
            .iter()
            .any(|ev| ev.kind == JumpEventKind::DalSegnoJump)
    );
    assert!(
        tl_skip
            .jump_events
            .iter()
            .any(|ev| ev.kind == JumpEventKind::ToCodaJump)
    );
    assert_eq!(
        tl_skip.entries.last().map(|e| e.pass_kind),
        Some(PlayPassKind::CodaSection)
    );

    let cfg_keep = UnrollConfig {
        no_repeat_on_dc: false,
        ..UnrollConfig::default()
    };
    let tl_keep = match unroll_score(&bars, &cfg_keep) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(
        tl_keep.logical_bars(),
        vec![1, 2, 1, 2, 3, 4, 3, 4, 5, 2, 1, 2, 3, 6]
    );
}

#[test]
fn dc_al_coda_and_ds_al_fine() {
    let mut bars_coda = simple_bars(5, 240);
    bars_coda[1] = bars_coda[1].clone().with_to_coda();
    bars_coda[3] = bars_coda[3].clone().with_jump(JumpDirective::DaCapoAlCoda);
    bars_coda[4] = bars_coda[4].clone().with_coda_target();

    let tl_coda = match unroll_score(&bars_coda, &UnrollConfig::default()) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(tl_coda.logical_bars(), vec![1, 2, 3, 4, 1, 2, 5]);

    let mut bars_fine = simple_bars(5, 240);
    bars_fine[1] = bars_fine[1].clone().with_segno();
    bars_fine[2] = bars_fine[2].clone().with_fine();
    bars_fine[4] = bars_fine[4]
        .clone()
        .with_jump(JumpDirective::DalSegnoAlFine);

    let tl_fine = match unroll_score(&bars_fine, &UnrollConfig::default()) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(tl_fine.logical_bars(), vec![1, 2, 3, 4, 5, 2, 3]);
    assert!(
        tl_fine
            .jump_events
            .iter()
            .any(|ev| ev.kind == JumpEventKind::FineStop)
    );
}

#[test]
fn volta_endings_skip_and_dc_no_repeat() {
    let mut bars = simple_bars(4, 100);
    bars[0] = bars[0].clone().with_start_repeat();
    bars[1] = bars[1]
        .clone()
        .with_volta(VoltaEnding::single(1))
        .with_end_repeat(2);
    bars[2] = bars[2]
        .clone()
        .with_volta(VoltaEnding::single(2))
        .with_fine();
    bars[3] = bars[3].clone().with_jump(JumpDirective::DaCapoAlFine);

    let tl = match unroll_score(&bars, &UnrollConfig::default()) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(tl.logical_bars(), vec![1, 2, 1, 3, 4, 1, 3]);
}

#[test]
fn nested_repeats_and_bidirectional_remap() {
    let mut bars = simple_bars(4, 480);
    bars[0] = bars[0].clone().with_start_repeat();
    bars[1] = bars[1].clone().with_start_repeat();
    bars[2] = bars[2].clone().with_end_repeat(2);
    bars[3] = bars[3].clone().with_end_repeat(2);

    let tl = match unroll_score(&bars, &UnrollConfig::default()) {
        Ok(val) => val,
        Err(err) => {
            assert!(false, "意外错误: {err}");
            return;
        }
    };
    assert_eq!(tl.logical_bars(), vec![1, 2, 3, 2, 3, 4, 1, 2, 3, 2, 3, 4]);

    let pb_to_log = build_playback_to_logical_map(&tl);
    let log_to_pb = build_logical_to_playback_map(&tl);
    assert_eq!(pb_to_log.get(&1), Some(&1));
    assert_eq!(pb_to_log.get(&4), Some(&2));
    assert_eq!(log_to_pb.get(&1), Some(&vec![1, 7]));
    assert_eq!(log_to_pb.get(&2), Some(&vec![2, 4, 8, 10]));

    assert_eq!(tl.remap_playback_to_logical(10), Ok(2));
    assert_eq!(tl.remap_logical_occurrence(2, 3), Ok(8));
    assert_eq!(tl.logical_bar_at_tick(0), Some(1));
    assert_eq!(tl.logical_bar_at_tick(480 * 3), Some(2));
    assert_eq!(tl.logical_bar_at_tick(tl.total_ticks), None);
    assert_eq!(tl.first_tick_for_logical(4), Some(480 * 5));
    assert_eq!(tl.ticks_for_logical(1), vec![(0, 480), (2880, 3360)]);
    assert!(tl.fingerprint.starts_with("score-unroll-v1:"));
}

#[test]
fn jump_limit_and_step_limit_prevent_infinite_loop() {
    let mut loop_bars = simple_bars(3, 100);
    loop_bars[0] = loop_bars[0].clone().with_segno();
    loop_bars[1] = loop_bars[1]
        .clone()
        .with_jump(JumpDirective::DalSegnoAlFine);
    loop_bars[2] = loop_bars[2].clone().with_fine();

    let cfg_jump = UnrollConfig {
        max_jumps: 4,
        max_unroll_bars: 500,
        ..UnrollConfig::default()
    };
    let err_jump = unroll_score(&loop_bars, &cfg_jump);
    assert_eq!(
        err_jump,
        Err(UnrollError::JumpLimitExceeded { limit: 4, bar: 2 })
    );
    if let Err(err) = err_jump {
        assert!(err.message().contains("死循环"));
    }

    let cfg_step = UnrollConfig {
        max_jumps: 100,
        max_unroll_bars: 5,
        ..UnrollConfig::default()
    };
    let err_step = unroll_score(&loop_bars, &cfg_step);
    assert!(matches!(
        err_step,
        Err(UnrollError::StepLimitExceeded { .. })
    ));
}

#[test]
fn validation_errors_use_simplified_chinese() {
    let cfg = UnrollConfig::default();
    assert!(matches!(
        unroll_score(&[], &cfg),
        Err(UnrollError::EmptyScore)
    ));

    let mut missing_segno = simple_bars(2, 100);
    missing_segno[1] = missing_segno[1].clone().with_jump(JumpDirective::DalSegno);
    let res = unroll_score(&missing_segno, &cfg);
    assert_eq!(res, Err(UnrollError::MissingSegno));
    if let Err(err) = res {
        assert!(err.message().contains("Segno"));
        assert!(err.message().contains("缺少"));
    }

    let mut bad_repeat = simple_bars(2, 100);
    bad_repeat[1] = bad_repeat[1].clone().with_end_repeat(1);
    assert_eq!(
        unroll_score(&bad_repeat, &cfg),
        Err(UnrollError::InvalidRepeatCount { bar: 2, times: 1 })
    );

    let mut missing_coda = simple_bars(2, 100);
    missing_coda[1] = missing_coda[1]
        .clone()
        .with_jump(JumpDirective::DaCapoAlCoda);
    assert_eq!(
        unroll_score(&missing_coda, &cfg),
        Err(UnrollError::MissingCodaTarget)
    );

    let mut missing_fine = simple_bars(2, 100);
    missing_fine[1] = missing_fine[1]
        .clone()
        .with_jump(JumpDirective::DaCapoAlFine);
    assert_eq!(
        unroll_score(&missing_fine, &cfg),
        Err(UnrollError::MissingFine)
    );
}
