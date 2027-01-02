use super::{
    AccentLevel, BarBeatTick, BasicSnapDirection, BeatGrouping, BeatGroupingPreset,
    CompoundMeterGridError, CompoundMeterTimeline, CompoundTimeSignature, GridLineKind,
    GridResolution, MeterCategory, MetronomeAccentProfile, MetronomePulseMode, PickupBarSpec,
    SnapMode, TimeSignatureChange, TransitionKind,
};
use AccentLevel::{Primary, Secondary, Weak};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn check_err<T, E>(res: Result<T, E>, label: &str) -> Result<E, Box<dyn std::error::Error>> {
    match res {
        Ok(_) => Err(format!("{label} 应返回错误但实际成功").into()),
        Err(err) => Ok(err),
    }
}

fn sig(p: BeatGroupingPreset) -> Result<CompoundTimeSignature, Box<dyn std::error::Error>> {
    Ok(CompoundTimeSignature::from_preset(p)?)
}

fn ts(bar_number: u32, signature: CompoundTimeSignature) -> TimeSignatureChange {
    TimeSignatureChange {
        bar_number,
        signature,
    }
}

fn chg(bar: u32, p: BeatGroupingPreset) -> Result<TimeSignatureChange, Box<dyn std::error::Error>> {
    Ok(ts(bar, sig(p)?))
}

#[test]
fn test_presets_categories_and_group_ticks() -> TestResult {
    let cases = [
        (
            BeatGroupingPreset::FiveEightTwoThree,
            MeterCategory::AdditiveMixed,
            "5/8 [2+3]",
        ),
        (
            BeatGroupingPreset::FiveEightThreeTwo,
            MeterCategory::AdditiveMixed,
            "5/8 [3+2]",
        ),
        (
            BeatGroupingPreset::SevenEightTwoTwoThree,
            MeterCategory::AdditiveMixed,
            "7/8 [2+2+3]",
        ),
        (
            BeatGroupingPreset::SevenEightThreeTwoTwo,
            MeterCategory::AdditiveMixed,
            "7/8 [3+2+2]",
        ),
        (
            BeatGroupingPreset::SevenEightTwoThreeTwo,
            MeterCategory::AdditiveMixed,
            "7/8 [2+3+2]",
        ),
        (
            BeatGroupingPreset::ElevenEightThreeThreeThreeTwo,
            MeterCategory::AdditiveMixed,
            "11/8 [3+3+3+2]",
        ),
        (
            BeatGroupingPreset::ElevenEightTwoTwoThreeTwoTwo,
            MeterCategory::AdditiveMixed,
            "11/8 [2+2+3+2+2]",
        ),
        (
            BeatGroupingPreset::TwelveEightCompoundFour,
            MeterCategory::Compound,
            "12/8 [3+3+3+3]",
        ),
        (
            BeatGroupingPreset::SixEightCompoundTwo,
            MeterCategory::Compound,
            "6/8 [3+3]",
        ),
        (
            BeatGroupingPreset::FourFourStandard,
            MeterCategory::Simple,
            "4/4 [2+2]",
        ),
    ];
    for (preset, cat, label) in cases {
        let s = sig(preset)?;
        assert_eq!((s.category(), s.signature_label().as_str()), (cat, label));
    }
    let d7 = CompoundTimeSignature::with_default_grouping(7, 8)?;
    assert_eq!(
        (
            d7.grouping().groups(),
            d7.grouping().format_notation().as_str()
        ),
        (&[2, 2, 3][..], "2+2+3")
    );
    Ok(())
}

#[test]
fn test_three_tier_accents_and_custom_overrides() -> TestResult {
    assert!(Primary > Secondary && Secondary > Weak);
    assert_eq!(
        (Primary.label_zh(), Secondary.label_zh(), Weak.label_zh()),
        ("强拍", "次强拍", "弱拍")
    );
    assert!(Primary.default_tone().velocity > Secondary.default_tone().velocity);
    assert!(Secondary.default_tone().velocity > Weak.default_tone().velocity);

    let s223 = sig(BeatGroupingPreset::SevenEightTwoTwoThree)?;
    assert_eq!(
        s223.accent_sequence(),
        &[Primary, Weak, Secondary, Weak, Secondary, Weak, Weak]
    );
    assert_eq!(
        (
            s223.grouping().locate_beat(5),
            s223.grouping().locate_beat(7)
        ),
        (Some((2, 1)), None)
    );

    let s322 = sig(BeatGroupingPreset::SevenEightThreeTwoTwo)?;
    assert_eq!(
        s322.accent_sequence(),
        &[Primary, Weak, Weak, Secondary, Weak, Secondary, Weak]
    );
    let custom = vec![Primary, Weak, Weak, Secondary, Weak, Weak, Secondary];
    let csig = s322.with_custom_accents(custom.clone())?;
    assert_eq!(
        (csig.category(), csig.accent_sequence()),
        (MeterCategory::CustomGrouped, custom.as_slice())
    );
    assert_eq!(
        check_err(csig.clone().with_custom_accents(vec![Primary]), "重音长度")?,
        CompoundMeterGridError::AccentPatternLengthMismatch(7, 1)
    );
    assert_eq!(
        check_err(csig.with_custom_accents(vec![Secondary; 7]), "首拍非强拍")?,
        CompoundMeterGridError::FirstAccentNotPrimary
    );
    Ok(())
}

#[test]
fn test_validation_errors_in_chinese() -> TestResult {
    let e_num = check_err(CompoundTimeSignature::new(0, 8, vec![1]), "零分子")?;
    assert!(
        e_num == CompoundMeterGridError::InvalidNumerator(0)
            && e_num.to_string().contains("拍号分子无效")
    );

    let e_den = check_err(CompoundTimeSignature::new(7, 6, vec![2, 2, 3]), "非法分母")?;
    assert!(
        e_den == CompoundMeterGridError::InvalidDenominator(6)
            && e_den.to_string().contains("拍号分母无效")
    );

    let e_empty = check_err(BeatGrouping::new(5, vec![]), "空分组")?;
    assert!(
        e_empty == CompoundMeterGridError::EmptyBeatGrouping
            && e_empty.to_string().contains("拍子分组序列不能为空")
    );

    let e_zero = check_err(BeatGrouping::new(5, vec![2, 0, 3]), "零长度分组")?;
    assert!(
        e_zero == CompoundMeterGridError::ZeroBeatGroupLength(1)
            && e_zero.to_string().contains("第 2 个拍子分组长度不能为 0")
    );

    let e_sum = check_err(BeatGrouping::new(7, vec![2, 2, 2]), "分组之和")?;
    assert!(
        e_sum == CompoundMeterGridError::GroupingSumMismatch(7, 6)
            && e_sum.to_string().contains("与拍号分子 7 不一致")
    );

    let e_ppqn = check_err(
        sig(BeatGroupingPreset::ElevenEightThreeThreeThreeTwo)?.unit_beat_ticks(12),
        "过小 PPQN",
    )?;
    assert!(
        e_ppqn == CompoundMeterGridError::InvalidPpqn(12)
            && e_ppqn.to_string().contains("每四分音符刻度数无效")
    );
    Ok(())
}

#[test]
fn test_bidirectional_bar_beat_tick_conversion() -> TestResult {
    let tl = CompoundMeterTimeline::new(
        960,
        vec![
            chg(1, BeatGroupingPreset::FiveEightTwoThree)?,
            chg(3, BeatGroupingPreset::SevenEightTwoTwoThree)?,
            chg(5, BeatGroupingPreset::ElevenEightThreeThreeThreeTwo)?,
            chg(6, BeatGroupingPreset::TwelveEightCompoundFour)?,
        ],
        None,
    )?;
    for (bar, tick) in [
        (1, 0),
        (2, 2400),
        (3, 4800),
        (4, 8160),
        (5, 11520),
        (6, 16800),
    ] {
        assert_eq!(tl.bar_start_tick(bar)?, tick);
    }
    assert_eq!(tl.bar_end_tick(6)?, 22560);

    let probes = [
        (1_u32, 0_u16, 0_u64, 0_u64, 0_usize, 0_u16, Primary),
        (1, 2, 120, 1080, 1, 0, Secondary),
        (3, 4, 30, 6750, 2, 0, Secondary),
        (4, 6, 479, 11519, 2, 2, Weak),
        (5, 9, 240, 16080, 3, 0, Secondary),
        (6, 11, 15, 22095, 3, 2, Weak),
    ];
    for (bar, beat, sub, want_tick, grp, in_grp, accent) in probes {
        let tick = tl.bar_beat_to_tick(bar, beat, sub)?;
        assert_eq!(tick, want_tick);
        assert_eq!(
            tl.tick_to_bar_beat(tick)?,
            BarBeatTick {
                bar,
                beat_index: beat,
                group_index: grp,
                beat_in_group: in_grp,
                sub_tick: sub,
                accent,
                is_pickup: false
            }
        );
    }
    assert_eq!(
        check_err(tl.bar_beat_to_tick(1, 5, 0), "拍越界")?,
        CompoundMeterGridError::BeatOutOfRange(1, 5, 5)
    );
    assert_eq!(
        check_err(tl.bar_beat_to_tick(3, 0, 480), "子刻度越界")?,
        CompoundMeterGridError::SubTickOutOfRange(3, 0, 480, 480)
    );
    Ok(())
}

#[test]
fn test_pickup_anacrusis_bar_end_and_bar_start() -> TestResult {
    let s7 = sig(BeatGroupingPreset::SevenEightTwoTwoThree)?;
    let pickup_end = PickupBarSpec::from_unit_beats(3, &s7, 960, true)?;
    assert_eq!(
        (
            pickup_end.pickup_ticks,
            pickup_end.leading_silent_ticks(&s7, 960)?
        ),
        (1440, 1920)
    );

    let tl = CompoundMeterTimeline::single_meter(960, s7.clone(), Some(pickup_end))?;
    assert_eq!(
        (
            tl.pickup_ticks(),
            tl.bar_start_tick(0)?,
            tl.bar_end_tick(0)?,
            tl.bar_start_tick(1)?
        ),
        (1440, 0, 1440, 1440)
    );
    assert_eq!(tl.bar_beat_to_tick(0, 4, 0)?, 0);
    let pos0 = tl.tick_to_bar_beat(0)?;
    assert_eq!(
        (
            pos0.bar,
            pos0.beat_index,
            pos0.group_index,
            pos0.accent,
            pos0.is_pickup
        ),
        (0, 4, 2, Secondary, true)
    );
    let pos_mid = tl.tick_to_bar_beat(1080)?;
    assert_eq!(
        (
            pos_mid.bar,
            pos_mid.beat_index,
            pos_mid.sub_tick,
            tl.bar_beat_to_tick(0, 6, 120)?
        ),
        (0, 6, 120, 1080)
    );
    assert_eq!(
        check_err(tl.bar_beat_to_tick(0, 2, 0), "尾对齐静默拍")?,
        CompoundMeterGridError::PickupPositionOutOfRange(960, 1440)
    );

    let tl_start = CompoundMeterTimeline::single_meter(
        960,
        s7.clone(),
        Some(PickupBarSpec {
            pickup_ticks: 960,
            aligned_to_bar_end: false,
        }),
    )?;
    let p_s = tl_start.tick_to_bar_beat(0)?;
    assert_eq!((p_s.beat_index, p_s.accent), (0, Primary));
    assert_eq!(
        check_err(
            CompoundMeterTimeline::single_meter(
                960,
                s7,
                Some(PickupBarSpec {
                    pickup_ticks: 3360,
                    aligned_to_bar_end: true
                })
            ),
            "不完全小节超限"
        )?,
        CompoundMeterGridError::InvalidPickupTicks(3360, 3360)
    );
    let no_pickup =
        CompoundMeterTimeline::single_meter(960, sig(BeatGroupingPreset::FourFourStandard)?, None)?;
    assert_eq!(
        check_err(no_pickup.bar_start_tick(0), "未配置不完全小节")?,
        CompoundMeterGridError::PickupNotConfigured
    );
    Ok(())
}

#[test]
fn test_continuity_validation_and_transitions() -> TestResult {
    let s7a = sig(BeatGroupingPreset::SevenEightTwoTwoThree)?;
    let valid = vec![
        ts(1, s7a.clone()),
        chg(3, BeatGroupingPreset::SevenEightThreeTwoTwo)?,
        chg(5, BeatGroupingPreset::ElevenEightTwoTwoThreeTwoTwo)?,
        chg(7, BeatGroupingPreset::FourFourStandard)?,
        TimeSignatureChange {
            bar_number: 9,
            signature: CompoundTimeSignature::with_default_grouping(12, 16)?,
        },
        ts(11, s7a.clone()),
    ];
    let rep = CompoundMeterTimeline::validate_continuity(960, &valid, None);
    assert!(rep.is_valid && rep.errors.is_empty() && rep.segment_count == 6);
    assert_eq!(
        rep.transitions.iter().map(|t| t.kind).collect::<Vec<_>>(),
        vec![
            TransitionKind::GroupingRebarOnly,
            TransitionKind::SameDenominator,
            TransitionKind::DenominatorHalved,
            TransitionKind::MetricModulation,
            TransitionKind::DenominatorHalved
        ]
    );
    let doubled = CompoundMeterTimeline::validate_continuity(
        960,
        &[
            chg(1, BeatGroupingPreset::FourFourStandard)?,
            ts(2, s7a.clone()),
        ],
        None,
    );
    assert_eq!(
        doubled.transitions[0].kind,
        TransitionKind::DenominatorDoubled
    );

    let empty_rep = CompoundMeterTimeline::validate_continuity(960, &[], None);
    assert!(
        !empty_rep.is_valid
            && empty_rep.errors == vec![CompoundMeterGridError::EmptyTimeSignatureTrack]
    );

    let bad_rep = CompoundMeterTimeline::validate_continuity(
        960,
        &[ts(2, s7a.clone()), ts(2, s7a.clone()), ts(1, s7a)],
        None,
    );
    assert!(!bad_rep.is_valid);
    assert!(
        bad_rep
            .errors
            .contains(&CompoundMeterGridError::FirstChangeNotAtBarOne(2))
    );
    assert!(
        bad_rep
            .errors
            .contains(&CompoundMeterGridError::DuplicateBarIndex(2))
    );
    assert!(
        bad_rep
            .errors
            .contains(&CompoundMeterGridError::NonMonotonicBarIndex(2, 1))
    );
    Ok(())
}

#[test]
fn test_grid_subdivisions_and_snap_modes() -> TestResult {
    let s7 = sig(BeatGroupingPreset::SevenEightTwoTwoThree)?;
    let pickup = PickupBarSpec::from_unit_beats(2, &s7, 960, true)?;
    let tl = CompoundMeterTimeline::new(
        960,
        vec![
            ts(1, s7.clone()),
            chg(2, BeatGroupingPreset::TwelveEightCompoundFour)?,
        ],
        Some(pickup),
    )?;
    let bars = tl.generate_grid_lines(0, 10080, GridResolution::Bar)?;
    assert_eq!(
        bars.iter().map(|g| g.tick).collect::<Vec<_>>(),
        vec![0, 960, 4320]
    );
    assert_eq!(
        (bars[0].kind, bars[1].kind),
        (GridLineKind::PickupBoundary, GridLineKind::Barline)
    );

    let groups = tl.generate_grid_lines(960, 4320, GridResolution::BeatGroup)?;
    assert_eq!(
        groups.iter().map(|g| g.tick).collect::<Vec<_>>(),
        vec![960, 1920, 2880]
    );

    let subs = tl.generate_grid_lines(960, 1920, GridResolution::SubdivideUnitBeat(2))?;
    assert_eq!(
        subs.iter().map(|g| g.tick).collect::<Vec<_>>(),
        vec![960, 1200, 1440, 1680]
    );
    assert_eq!(subs[1].kind, GridLineKind::Subdivision);

    let single = CompoundMeterTimeline::single_meter(960, s7, None)?;
    assert_eq!(
        single
            .snap_tick(240, GridResolution::MeterUnitBeat, SnapMode::Nearest)?
            .snapped_tick,
        0
    );
    assert_eq!(
        single
            .snap_tick(300, GridResolution::MeterUnitBeat, SnapMode::Nearest)?
            .snapped_tick,
        480
    );
    assert_eq!(
        single
            .snap_tick(479, GridResolution::MeterUnitBeat, SnapMode::Floor)?
            .snapped_tick,
        0
    );
    assert_eq!(
        single
            .snap_tick(481, GridResolution::MeterUnitBeat, SnapMode::Ceil)?
            .snapped_tick,
        960
    );

    let mag_hit = single.snap_tick(990, GridResolution::MeterUnitBeat, SnapMode::Magnetic(40))?;
    assert!(mag_hit.did_snap && mag_hit.snapped_tick == 960 && mag_hit.delta_ticks == -30);
    let mag_miss = single.snap_tick(1120, GridResolution::MeterUnitBeat, SnapMode::Magnetic(40))?;
    assert!(!mag_miss.did_snap && mag_miss.snapped_tick == 1120);

    let acc_snap = single.snap_tick(
        1500,
        GridResolution::MeterUnitBeat,
        SnapMode::AccentFiltered(Secondary, BasicSnapDirection::Ceil),
    )?;
    assert_eq!(acc_snap.snapped_tick, 1920);
    assert_eq!(
        check_err(
            single.snap_tick(100, GridResolution::MeterUnitBeat, SnapMode::Magnetic(0)),
            "零阈值"
        )?,
        CompoundMeterGridError::InvalidMagneticThreshold(0)
    );
    assert_eq!(
        check_err(
            single.generate_grid_lines(0, 480, GridResolution::SubdivideUnitBeat(0)),
            "零细分"
        )?,
        CompoundMeterGridError::InvalidSubdivision(0)
    );
    Ok(())
}

#[test]
fn test_metronome_pulse_table_and_barline_anchors() -> TestResult {
    let s5 = sig(BeatGroupingPreset::FiveEightThreeTwo)?;
    let pickup = PickupBarSpec::from_unit_beats(2, &s5, 960, true)?;
    let tl = CompoundMeterTimeline::new(
        960,
        vec![
            ts(1, s5),
            chg(2, BeatGroupingPreset::ElevenEightTwoTwoThreeTwoTwo)?,
        ],
        Some(pickup),
    )?;
    assert_eq!(tl.segments().len(), 2);

    let anchors = tl.barline_ticks_in_range(0, 8640)?;
    assert_eq!(
        anchors
            .iter()
            .map(|a| (a.bar_number, a.tick, a.is_pickup))
            .collect::<Vec<_>>(),
        vec![(0, 0, true), (1, 960, false), (2, 3360, false)]
    );

    let profile = MetronomeAccentProfile::default();
    profile.validate()?;
    let table =
        tl.build_metronome_pulse_table(0, 8640, MetronomePulseMode::EveryUnitBeat, &profile)?;
    assert_eq!(
        (table.start_tick, table.end_tick, table.pulses.len()),
        (0, 8640, 18)
    );
    assert_eq!(
        (
            table.pulses_in_bar(0).len(),
            table.pulses_in_bar(1).len(),
            table.pulses_in_bar(2).len()
        ),
        (2, 5, 11)
    );
    assert_eq!(table.primary_pulse_ticks(), vec![960, 3360]);
    assert_eq!(table.accent_counts.get(&Primary), Some(&2));
    assert_eq!(table.bar_pulse_counts.get(&2), Some(&11));

    let heads =
        tl.build_metronome_pulse_table(960, 8640, MetronomePulseMode::GroupHeadsOnly, &profile)?;
    assert_eq!(heads.pulses.len(), 7);

    let mut no_pickup = profile.clone();
    no_pickup.include_pickup = false;
    let sub_table = tl.build_metronome_pulse_table(
        0,
        3360,
        MetronomePulseMode::UnitBeatWithSubdivision(2),
        &no_pickup,
    )?;
    assert_eq!(
        (
            sub_table.pulses_in_bar(0).len(),
            sub_table.pulses_in_bar(1).len()
        ),
        (0, 10)
    );
    assert!(sub_table.pulses.iter().any(|p| p.is_subdivision));

    let mut bad_vel = profile.clone();
    bad_vel.weak.velocity = 0;
    assert!(bad_vel.validate().is_err());

    let mut bad_gain = profile;
    bad_gain.secondary.gain_permille = 1100;
    assert!(bad_gain.validate().is_err());
    assert_eq!(
        check_err(tl.barline_ticks_in_range(500, 100), "逆序区间")?,
        CompoundMeterGridError::InvalidRange(500, 100)
    );
    Ok(())
}
