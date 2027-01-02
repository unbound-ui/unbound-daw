use std::collections::BTreeSet;

use super::{
    AnchorKind, JumpDirective, NavigationUnrollError, PlayRepeatsOnDaCapo, ScoreNavigationSpec,
    TerminationReason, TransitionKind, VoltaBracket, unroll_score_navigation,
};

fn passes_set(items: &[u32]) -> BTreeSet<u32> {
    items.iter().copied().collect()
}

#[test]
fn test_volta_first_and_second_ending_unroll() {
    let mut spec = ScoreNavigationSpec::new(6);
    spec.mark_mut(1).start_repeat = true;
    spec.mark_mut(3).end_repeat_total_passes = Some(2);
    spec.add_volta(VoltaBracket::new(3, 3, passes_set(&[1]), false));
    spec.add_volta(VoltaBracket::new(4, 4, passes_set(&[2]), true));

    let timeline = match unroll_score_navigation(&spec) {
        Ok(result) => result,
        Err(err) => {
            assert!(false, "一二房子记号展开失败：{}", err);
            return;
        }
    };

    assert_eq!(
        timeline.measure_sequence(),
        vec![1, 2, 3, 1, 2, 4, 5, 6],
        "一二房子展开小节序列不符合预期"
    );
    assert_eq!(
        timeline.termination_reason,
        TerminationReason::ReachedScoreEnd,
        "一二房子展开应在乐谱末尾正常结束"
    );
    assert_eq!(
        timeline.steps[5].entered_via,
        TransitionKind::VoltaSkip,
        "第二遍跳过第一房子进入第二房子应标记为房子跳过"
    );
    assert_eq!(
        timeline.total_jump_count, 1,
        "一二房子标准展开应仅发生一次反复回跳"
    );
}

#[test]
fn test_volta_three_endings_with_shared_passes() {
    let mut spec = ScoreNavigationSpec::new(5);
    spec.mark_mut(1).start_repeat = true;
    spec.mark_mut(3).end_repeat_total_passes = Some(3);
    spec.add_volta(VoltaBracket::new(3, 3, passes_set(&[1, 2]), false));
    spec.add_volta(VoltaBracket::new(4, 4, passes_set(&[3]), true));

    let timeline = match unroll_score_navigation(&spec) {
        Ok(result) => result,
        Err(err) => {
            assert!(false, "三遍共享房子记号展开失败：{}", err);
            return;
        }
    };

    assert_eq!(
        timeline.measure_sequence(),
        vec![1, 2, 3, 1, 2, 3, 1, 2, 4, 5],
        "三遍共享房子（1.2. 与 3.）展开序列不符合预期"
    );
    assert_eq!(timeline.total_jump_count, 2, "三遍反复应发生两次回跳");
}

#[test]
fn test_dal_segno_al_coda_full_jump() {
    let mut spec = ScoreNavigationSpec::new(8);
    spec.mark_mut(2).segno = true;
    spec.mark_mut(4).to_coda = true;
    spec.mark_mut(6).jump_directive = Some(JumpDirective::DalSegnoAlCoda);
    spec.mark_mut(7).coda = true;

    let timeline = match unroll_score_navigation(&spec) {
        Ok(result) => result,
        Err(err) => {
            assert!(false, "D.S. al Coda 完整跳转展开失败：{}", err);
            return;
        }
    };

    assert_eq!(
        timeline.measure_sequence(),
        vec![1, 2, 3, 4, 5, 6, 2, 3, 4, 7, 8],
        "D.S. al Coda 完整跳转序列不符合预期"
    );
    assert_eq!(
        timeline.steps[6].entered_via,
        TransitionKind::DalSegnoJump,
        "从第 6 小节返回 Segno 应记录为 DalSegnoJump"
    );
    assert_eq!(
        timeline.steps[9].entered_via,
        TransitionKind::ToCodaJump,
        "从第 4 小节跳至 Coda 应记录为 ToCodaJump"
    );
    assert!(
        timeline.steps[9].in_da_capo_or_dal_segno_pass,
        "进入 Coda 时应处于 D.S. 二遍导航阶段"
    );
}

#[test]
fn test_da_capo_al_fine_termination() {
    let mut spec = ScoreNavigationSpec::new(6);
    spec.mark_mut(3).fine = true;
    spec.mark_mut(6).jump_directive = Some(JumpDirective::DaCapoAlFine);

    let timeline = match unroll_score_navigation(&spec) {
        Ok(result) => result,
        Err(err) => {
            assert!(false, "D.C. al Fine 展开失败：{}", err);
            return;
        }
    };

    assert_eq!(
        timeline.measure_sequence(),
        vec![1, 2, 3, 4, 5, 6, 1, 2, 3],
        "D.C. al Fine 应在第二遍第 3 小节 Fine 处终止"
    );
    assert_eq!(
        timeline.termination_reason,
        TerminationReason::ReachedFine,
        "D.C. al Fine 终止原因必须为 ReachedFine"
    );
}

#[test]
fn test_da_capo_repeat_policy_ignore_vs_honor() {
    let mut spec_ignore =
        ScoreNavigationSpec::new(5).with_da_capo_policy(PlayRepeatsOnDaCapo::IgnoreInternalRepeats);
    spec_ignore.mark_mut(1).start_repeat = true;
    spec_ignore.mark_mut(2).end_repeat_total_passes = Some(2);
    spec_ignore.mark_mut(3).fine = true;
    spec_ignore.mark_mut(5).jump_directive = Some(JumpDirective::DaCapoAlFine);

    let timeline_ignore = match unroll_score_navigation(&spec_ignore) {
        Ok(result) => result,
        Err(err) => {
            assert!(false, "忽略内部反复策略展开失败：{}", err);
            return;
        }
    };
    assert_eq!(
        timeline_ignore.measure_sequence(),
        vec![1, 2, 1, 2, 3, 4, 5, 1, 2, 3],
        "D.C. 忽略内部反复策略应跳过二遍内部反复"
    );

    let spec_honor = spec_ignore.with_da_capo_policy(PlayRepeatsOnDaCapo::HonorInternalRepeats);
    let timeline_honor = match unroll_score_navigation(&spec_honor) {
        Ok(result) => result,
        Err(err) => {
            assert!(false, "保留内部反复策略展开失败：{}", err);
            return;
        }
    };
    assert_eq!(
        timeline_honor.measure_sequence(),
        vec![1, 2, 1, 2, 3, 4, 5, 1, 2, 1, 2, 3],
        "D.C. 保留内部反复策略应在二遍中再次执行内部反复"
    );
}

#[test]
fn test_missing_segno_coda_and_fine_anchors_error() {
    let mut missing_segno = ScoreNavigationSpec::new(4);
    missing_segno.mark_mut(4).jump_directive = Some(JumpDirective::DalSegno);
    let err_segno = unroll_score_navigation(&missing_segno);
    assert_eq!(
        err_segno,
        Err(NavigationUnrollError::MissingSegnoAnchor),
        "缺失 Segno 锚点时必须返回 MissingSegnoAnchor"
    );
    if let Err(err) = err_segno {
        assert!(
            err.to_string().contains("缺失 Segno 记号锚点"),
            "缺失 Segno 报错文案必须为简体中文"
        );
    }

    let mut missing_coda = ScoreNavigationSpec::new(4);
    missing_coda.mark_mut(2).to_coda = true;
    missing_coda.mark_mut(4).jump_directive = Some(JumpDirective::DaCapoAlCoda);
    let err_coda = unroll_score_navigation(&missing_coda);
    assert_eq!(
        err_coda,
        Err(NavigationUnrollError::MissingCodaAnchor),
        "缺失 Coda 锚点时必须返回 MissingCodaAnchor"
    );
    if let Err(err) = err_coda {
        assert!(
            err.to_string().contains("缺失 Coda 目标锚点"),
            "缺失 Coda 报错文案必须为简体中文"
        );
    }

    let mut missing_to_coda = ScoreNavigationSpec::new(4);
    missing_to_coda.mark_mut(4).coda = true;
    missing_to_coda.mark_mut(3).jump_directive = Some(JumpDirective::DaCapoAlCoda);
    assert_eq!(
        unroll_score_navigation(&missing_to_coda),
        Err(NavigationUnrollError::MissingToCodaMarker),
        "缺失 To Coda 出口标记时必须返回 MissingToCodaMarker"
    );

    let mut duplicate_fine = ScoreNavigationSpec::new(4);
    duplicate_fine.mark_mut(2).fine = true;
    duplicate_fine.mark_mut(3).fine = true;
    assert_eq!(
        unroll_score_navigation(&duplicate_fine),
        Err(NavigationUnrollError::DuplicateAnchor {
            anchor: AnchorKind::Fine,
            first_measure: 2,
            duplicate_measure: 3,
        }),
        "重复定义 Fine 锚点时必须返回 DuplicateAnchor"
    );
}

#[test]
fn test_infinite_loop_detection_and_interception() {
    let mut backward_coda_loop = ScoreNavigationSpec::new(5);
    backward_coda_loop.mark_mut(2).coda = true;
    backward_coda_loop.mark_mut(4).to_coda = true;
    backward_coda_loop.mark_mut(5).jump_directive = Some(JumpDirective::DaCapoAlCoda);

    let coda_loop_result = unroll_score_navigation(&backward_coda_loop);
    match coda_loop_result {
        Err(NavigationUnrollError::InfiniteLoopDetected { measure, .. }) => {
            assert_eq!(measure, 2, "反向 Coda 闭环应在重复进入第 2 小节时被拦截");
        }
        other => {
            assert!(
                false,
                "反向 Coda 环路应触发死循环拦截，实际结果：{:?}",
                other
            );
        }
    }

    let mut unguarded_ds_loop = ScoreNavigationSpec::new(4);
    unguarded_ds_loop.mark_mut(2).segno = true;
    let mark = unguarded_ds_loop.mark_mut(4);
    mark.jump_directive = Some(JumpDirective::DalSegno);
    mark.allow_repeat_jump_directive = true;

    let ds_loop_result = unroll_score_navigation(&unguarded_ds_loop);
    match ds_loop_result {
        Err(NavigationUnrollError::InfiniteLoopDetected { measure, .. }) => {
            assert_eq!(
                measure, 2,
                "无终止保护的 D.S. 闭环应在重复进入第 2 小节时被拦截"
            );
        }
        other => {
            assert!(
                false,
                "无终止保护的 D.S. 环路应触发死循环拦截，实际结果：{:?}",
                other
            );
        }
    }
}

#[test]
fn test_max_unroll_steps_limit_guard() {
    let mut spec = ScoreNavigationSpec::new(4).with_max_unroll_steps(5);
    spec.mark_mut(1).start_repeat = true;
    spec.mark_mut(3).end_repeat_total_passes = Some(4);

    let result = unroll_score_navigation(&spec);
    assert_eq!(
        result,
        Err(NavigationUnrollError::MaxUnrollStepsExceeded {
            max_steps: 5,
            current_measure: 3,
        }),
        "展开步数超过安全上限时必须触发 MaxUnrollStepsExceeded 拦截"
    );
    if let Err(err) = result {
        assert!(
            err.to_string().contains("超出安全上限"),
            "步数超限报错文案必须为简体中文"
        );
    }
}
