use super::*;

fn make_bar(
    index: usize,
    display_number: u32,
    kind: BarKind,
    actual_ticks: u64,
    repeat: RepeatDirection,
    jump: NavigationJumpKind,
) -> ScoreBar {
    ScoreBar {
        index,
        display_number,
        expected_ticks: 3840,
        actual_ticks,
        kind,
        repeat,
        jump,
        target_mark_id: None,
    }
}

#[test]
fn valid_anacrusis_and_sequential_numbering() {
    let spec = ScoreFlowSpec {
        bars: vec![
            make_bar(
                0,
                0,
                BarKind::Anacrusis,
                960,
                RepeatDirection::None,
                NavigationJumpKind::None,
            ),
            make_bar(
                1,
                1,
                BarKind::Normal,
                3840,
                RepeatDirection::None,
                NavigationJumpKind::None,
            ),
            make_bar(
                2,
                2,
                BarKind::Normal,
                3840,
                RepeatDirection::None,
                NavigationJumpKind::None,
            ),
            make_bar(
                3,
                3,
                BarKind::Normal,
                3840,
                RepeatDirection::None,
                NavigationJumpKind::None,
            ),
        ],
        voltas: vec![],
        rehearsal_marks: vec![RehearsalMark {
            id: String::from("A"),
            kind: RehearsalMarkKind::Label,
            bar_index: 1,
        }],
        policy: BarNumberingPolicy::default(),
    };

    let report = match validate_score_flow(&spec) {
        Ok(r) => r,
        Err(errs) => {
            assert!(false, "意外校验失败: {}", format_violations_zh(&errs));
            return;
        }
    };
    assert_eq!(report.total_bars, 4);
    assert_eq!(report.numbered_bars, 3);
    assert_eq!(report.anacrusis_exempt_bars, 1);
    assert_eq!(report.expected_display_numbers.get(&0).copied(), Some(0));
    assert_eq!(report.expected_display_numbers.get(&1).copied(), Some(1));
    assert_eq!(report.playback_sequence.len(), 4);
    assert!(report.summary_zh.contains("校验通过"));
}

#[test]
fn invalid_anacrusis_position_duration_and_number() {
    let spec = ScoreFlowSpec {
        bars: vec![
            make_bar(
                0,
                1,
                BarKind::Anacrusis,
                3840,
                RepeatDirection::None,
                NavigationJumpKind::None,
            ),
            make_bar(
                1,
                2,
                BarKind::Anacrusis,
                960,
                RepeatDirection::None,
                NavigationJumpKind::None,
            ),
        ],
        voltas: vec![],
        rehearsal_marks: vec![],
        policy: BarNumberingPolicy::default(),
    };

    let errs = match validate_score_flow(&spec) {
        Ok(_) => {
            assert!(false, "应当返回弱起小节错误");
            return;
        }
        Err(e) => e,
    };

    let codes: BTreeSet<FlowViolationCode> = errs.iter().map(|e| e.code).collect();
    assert!(codes.contains(&FlowViolationCode::InvalidAnacrusisDuration));
    assert!(codes.contains(&FlowViolationCode::MisplacedAnacrusis));
    assert!(codes.contains(&FlowViolationCode::AnacrusisNumberingMismatch));
    let formatted = format_violations_zh(&errs);
    assert!(formatted.contains("弱起小节"));
}

#[test]
fn volta_endings_sequential_and_playback_skip() {
    let mut e1 = BTreeSet::new();
    e1.insert(1);
    let mut e2 = BTreeSet::new();
    e2.insert(2);

    let spec = ScoreFlowSpec {
        bars: vec![
            make_bar(
                0,
                1,
                BarKind::Normal,
                3840,
                RepeatDirection::Forward,
                NavigationJumpKind::None,
            ),
            make_bar(
                1,
                2,
                BarKind::VoltaEnding,
                3840,
                RepeatDirection::Backward,
                NavigationJumpKind::None,
            ),
            make_bar(
                2,
                3,
                BarKind::VoltaEnding,
                3840,
                RepeatDirection::None,
                NavigationJumpKind::None,
            ),
            make_bar(
                3,
                4,
                BarKind::Normal,
                3840,
                RepeatDirection::None,
                NavigationJumpKind::None,
            ),
        ],
        voltas: vec![
            VoltaBracket {
                id: String::from("V1"),
                ending_numbers: e1,
                start_bar_index: 1,
                end_bar_index: 1,
                is_closed: true,
            },
            VoltaBracket {
                id: String::from("V2"),
                ending_numbers: e2,
                start_bar_index: 2,
                end_bar_index: 2,
                is_closed: false,
            },
        ],
        rehearsal_marks: vec![],
        policy: BarNumberingPolicy::default(),
    };

    let report = match validate_score_flow(&spec) {
        Ok(r) => r,
        Err(errs) => {
            assert!(false, "意外校验失败: {}", format_violations_zh(&errs));
            return;
        }
    };
    assert_eq!(report.volta_group_count, 1);
    let played_bars: Vec<usize> = report
        .playback_sequence
        .iter()
        .map(|s| s.bar_index)
        .collect();
    assert_eq!(played_bars, vec![0, 1, 0, 2, 3]);
}

#[test]
fn volta_alternative_display_numbering_mode() {
    let mut e1 = BTreeSet::new();
    e1.insert(1);
    let mut e2 = BTreeSet::new();
    e2.insert(2);

    let mut policy = BarNumberingPolicy::default();
    policy.skip_volta_alternatives_in_display = true;

    let spec = ScoreFlowSpec {
        bars: vec![
            make_bar(
                0,
                1,
                BarKind::Normal,
                3840,
                RepeatDirection::Forward,
                NavigationJumpKind::None,
            ),
            make_bar(
                1,
                2,
                BarKind::VoltaEnding,
                3840,
                RepeatDirection::Backward,
                NavigationJumpKind::None,
            ),
            make_bar(
                2,
                2,
                BarKind::VoltaEnding,
                3840,
                RepeatDirection::None,
                NavigationJumpKind::None,
            ),
            make_bar(
                3,
                3,
                BarKind::Normal,
                3840,
                RepeatDirection::None,
                NavigationJumpKind::None,
            ),
        ],
        voltas: vec![
            VoltaBracket {
                id: String::from("V1"),
                ending_numbers: e1,
                start_bar_index: 1,
                end_bar_index: 1,
                is_closed: true,
            },
            VoltaBracket {
                id: String::from("V2"),
                ending_numbers: e2,
                start_bar_index: 2,
                end_bar_index: 2,
                is_closed: false,
            },
        ],
        rehearsal_marks: vec![],
        policy,
    };

    let report = match validate_score_flow(&spec) {
        Ok(r) => r,
        Err(errs) => {
            assert!(false, "意外校验失败: {}", format_violations_zh(&errs));
            return;
        }
    };
    assert_eq!(report.expected_display_numbers.get(&1).copied(), Some(2));
    assert_eq!(report.expected_display_numbers.get(&2).copied(), Some(2));
    assert_eq!(report.expected_display_numbers.get(&3).copied(), Some(3));
}

#[test]
fn volta_overlap_duplicate_and_missing_repeat() {
    let mut e1 = BTreeSet::new();
    e1.insert(1);
    let mut e1_dup = BTreeSet::new();
    e1_dup.insert(1);
    e1_dup.insert(3);

    let spec = ScoreFlowSpec {
        bars: vec![
            make_bar(
                0,
                1,
                BarKind::Normal,
                3840,
                RepeatDirection::Forward,
                NavigationJumpKind::None,
            ),
            make_bar(
                1,
                2,
                BarKind::VoltaEnding,
                3840,
                RepeatDirection::None,
                NavigationJumpKind::None,
            ),
            make_bar(
                2,
                3,
                BarKind::VoltaEnding,
                3840,
                RepeatDirection::None,
                NavigationJumpKind::None,
            ),
        ],
        voltas: vec![
            VoltaBracket {
                id: String::from("V1"),
                ending_numbers: e1,
                start_bar_index: 1,
                end_bar_index: 2,
                is_closed: true,
            },
            VoltaBracket {
                id: String::from("V2"),
                ending_numbers: e1_dup,
                start_bar_index: 2,
                end_bar_index: 2,
                is_closed: false,
            },
        ],
        rehearsal_marks: vec![],
        policy: BarNumberingPolicy::default(),
    };

    let errs = match validate_score_flow(&spec) {
        Ok(_) => {
            assert!(false, "应当检出重叠/重复/缺反复错误");
            return;
        }
        Err(e) => e,
    };
    let codes: BTreeSet<FlowViolationCode> = errs.iter().map(|e| e.code).collect();
    assert!(codes.contains(&FlowViolationCode::OverlappingVoltaBracket));
}

#[test]
fn dal_segno_al_coda_playback_flow() {
    let spec = ScoreFlowSpec {
        bars: vec![
            make_bar(
                0,
                1,
                BarKind::Normal,
                3840,
                RepeatDirection::None,
                NavigationJumpKind::None,
            ),
            make_bar(
                1,
                2,
                BarKind::Normal,
                3840,
                RepeatDirection::None,
                NavigationJumpKind::ToCoda,
            ),
            make_bar(
                2,
                3,
                BarKind::Normal,
                3840,
                RepeatDirection::None,
                NavigationJumpKind::DalSegnoAlCoda,
            ),
            make_bar(
                3,
                4,
                BarKind::Normal,
                3840,
                RepeatDirection::None,
                NavigationJumpKind::None,
            ),
        ],
        voltas: vec![],
        rehearsal_marks: vec![
            RehearsalMark {
                id: String::from("S"),
                kind: RehearsalMarkKind::Segno,
                bar_index: 0,
            },
            RehearsalMark {
                id: String::from("C"),
                kind: RehearsalMarkKind::Coda,
                bar_index: 3,
            },
        ],
        policy: BarNumberingPolicy::default(),
    };

    let report = match validate_score_flow(&spec) {
        Ok(r) => r,
        Err(errs) => {
            assert!(false, "意外校验失败: {}", format_violations_zh(&errs));
            return;
        }
    };
    let played_bars: Vec<usize> = report
        .playback_sequence
        .iter()
        .map(|s| s.bar_index)
        .collect();
    assert_eq!(played_bars, vec![0, 1, 2, 0, 1, 3]);
    assert_eq!(
        report.playback_sequence[3].via_jump,
        NavigationJumpKind::DalSegnoAlCoda
    );
    assert_eq!(
        report.playback_sequence[5].via_jump,
        NavigationJumpKind::ToCoda
    );
}

#[test]
fn missing_rehearsal_marks_and_self_loop_rejected() {
    let mut bar_self = make_bar(
        1,
        2,
        BarKind::Normal,
        3840,
        RepeatDirection::None,
        NavigationJumpKind::DalSegnoAlCoda,
    );
    bar_self.target_mark_id = Some(String::from("M1"));

    let spec = ScoreFlowSpec {
        bars: vec![
            make_bar(
                0,
                1,
                BarKind::Normal,
                3840,
                RepeatDirection::None,
                NavigationJumpKind::DaCapoAlFine,
            ),
            bar_self,
        ],
        voltas: vec![],
        rehearsal_marks: vec![
            RehearsalMark {
                id: String::from("M1"),
                kind: RehearsalMarkKind::Label,
                bar_index: 1,
            },
            RehearsalMark {
                id: String::from("M1"),
                kind: RehearsalMarkKind::Label,
                bar_index: 0,
            },
        ],
        policy: BarNumberingPolicy::default(),
    };

    let errs = match validate_score_flow(&spec) {
        Ok(_) => {
            assert!(false, "应当检出缺少记号、重复标识和自身死循环");
            return;
        }
        Err(e) => e,
    };
    let codes: BTreeSet<FlowViolationCode> = errs.iter().map(|e| e.code).collect();
    assert!(codes.contains(&FlowViolationCode::DuplicateRehearsalMarkId));
    assert!(codes.contains(&FlowViolationCode::MissingFineMark));
    assert!(codes.contains(&FlowViolationCode::MissingSegnoMark));
    assert!(codes.contains(&FlowViolationCode::MissingCodaMark));
    assert!(codes.contains(&FlowViolationCode::InfiniteJumpLoop));
}

#[test]
fn policy_and_discontinuity_errors_in_chinese() {
    let policy = BarNumberingPolicy {
        start_bar_number: 0,
        exempt_anacrusis_from_numbering: true,
        skip_volta_alternatives_in_display: false,
        allow_coda_jump_without_rehearsal_mark: false,
        max_repeat_iterations: 0,
        max_volta_endings: 0,
        max_bars: 0,
    };
    let policy_errs = validate_policy(&policy);
    assert_eq!(policy_errs.len(), 4);
    assert!(format_violations_zh(&policy_errs).contains("起始小节编号"));

    let spec = ScoreFlowSpec {
        bars: vec![
            make_bar(
                0,
                1,
                BarKind::Normal,
                3840,
                RepeatDirection::None,
                NavigationJumpKind::None,
            ),
            make_bar(
                1,
                5,
                BarKind::Normal,
                3840,
                RepeatDirection::None,
                NavigationJumpKind::None,
            ),
        ],
        voltas: vec![],
        rehearsal_marks: vec![],
        policy: BarNumberingPolicy::default(),
    };
    let errs = match validate_score_flow(&spec) {
        Ok(_) => {
            assert!(false, "应当检出小节编号不连续");
            return;
        }
        Err(e) => e,
    };
    assert_eq!(errs[0].code, FlowViolationCode::BarNumberDiscontinuity);
    assert!(errs[0].message.contains("不连续"));
}
