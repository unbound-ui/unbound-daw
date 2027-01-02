use super::*;
use std::collections::BTreeMap;

#[test]
fn pedal_diagram_roundtrip_compact_and_labeled() {
    let parsed = match HarpPedalConfig::parse_pedal_diagram("v^-|^v^-") {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(false, "解析合法紧凑踏板图失败: {}", err);
            return;
        }
    };
    assert_eq!(parsed, HarpPedalConfig::b7_dominant_enharmonic());
    assert_eq!(parsed.format_pedal_diagram(), "v^-|^v^-");
    assert_eq!(parsed.format_labeled_diagram(), "D♯ C♭ B♮ | E♭ F♯ G♭ A♮");

    let labeled = match HarpPedalConfig::parse_pedal_diagram("D# Cb Bn | Eb F# Gb An") {
        Ok(cfg) => cfg,
        Err(err) => {
            assert!(false, "解析合法带音名踏板图失败: {}", err);
            return;
        }
    };
    assert_eq!(labeled, parsed);
}

#[test]
fn pedal_diagram_rejects_malformed_inputs_with_chinese_errors() {
    let err_no_div = HarpPedalConfig::parse_pedal_diagram("-------");
    assert_eq!(err_no_div, Err(HarpGlissandoError::MissingDiagramDivider));
    if let Err(err) = err_no_div {
        assert!(err.to_string().contains("分隔符"));
    }

    let err_multi_div = HarpPedalConfig::parse_pedal_diagram("--|--|--");
    assert_eq!(
        err_multi_div,
        Err(HarpGlissandoError::MultipleDiagramDividers)
    );

    let err_left_count = HarpPedalConfig::parse_pedal_diagram("--|----");
    assert_eq!(
        err_left_count,
        Err(HarpGlissandoError::InvalidFootSlotCount {
            foot: PedalFoot::Left,
            actual: 2,
            required: 3,
        })
    );

    let err_right_count = HarpPedalConfig::parse_pedal_diagram("---|---");
    assert_eq!(
        err_right_count,
        Err(HarpGlissandoError::InvalidFootSlotCount {
            foot: PedalFoot::Right,
            actual: 3,
            required: 4,
        })
    );

    let err_order = HarpPedalConfig::parse_pedal_diagram("C♮ D♮ B♮ | E♮ F♮ G♮ A♮");
    assert_eq!(
        err_order,
        Err(HarpGlissandoError::WrongPedalOrder {
            slot_index: 0,
            required: PedalLetter::D,
            actual: PedalLetter::C,
        })
    );
    if let Err(err) = err_order {
        assert!(err.to_string().contains("顺序错误"));
    }

    let err_sym = HarpPedalConfig::parse_pedal_diagram("---|-x--");
    assert_eq!(
        err_sym,
        Err(HarpGlissandoError::InvalidPedalSymbol { symbol: 'x' })
    );
}

#[test]
fn pedal_transition_validates_left_right_foot_independence() {
    let base = HarpPedalConfig::all_natural();
    let cross_foot = base
        .with_pedal(PedalLetter::B, PedalPosition::Sharp)
        .with_pedal(PedalLetter::F, PedalPosition::Flat);
    let report_ok = base.validate_transition(cross_foot);
    assert!(report_ok.simultaneous_playable);
    assert_eq!(report_ok.left_changes.len(), 1);
    assert_eq!(report_ok.right_changes.len(), 1);
    assert_eq!(report_ok.minimum_steps, 1);

    let same_foot = base
        .with_pedal(PedalLetter::D, PedalPosition::Flat)
        .with_pedal(PedalLetter::C, PedalPosition::Sharp);
    let report_conflict = base.validate_transition(same_foot);
    assert!(!report_conflict.simultaneous_playable);
    assert_eq!(report_conflict.left_changes.len(), 2);
    assert_eq!(report_conflict.right_changes.len(), 0);
    assert_eq!(report_conflict.minimum_steps, 2);
}

#[test]
fn concert_47_string_tuning_table_and_fixed_bass_behavior() {
    let pedals = HarpPedalConfig::c_major_pentatonic_enharmonic();
    let table = match build_tuning_table(pedals, HarpRangeConfig::concert_grand_47()) {
        Ok(tbl) => tbl,
        Err(err) => {
            assert!(false, "构建 47 弦定弦表失败: {}", err);
            return;
        }
    };
    assert_eq!(table.strings.len(), 47);
    assert_eq!(table.strings[0].letter, PedalLetter::C);
    assert_eq!(table.strings[0].octave, 1);
    assert_eq!(table.strings[0].midi_note, 24);
    assert_eq!(table.strings[46].letter, PedalLetter::G);
    assert_eq!(table.strings[46].octave, 7);
    assert_eq!(table.strings[46].midi_note, 103);

    assert_eq!(table.active_pitch_classes.len(), 5);
    assert!(table.active_pitch_classes.contains(&0));
    assert!(table.active_pitch_classes.contains(&2));
    assert!(table.active_pitch_classes.contains(&4));
    assert!(table.active_pitch_classes.contains(&7));
    assert!(table.active_pitch_classes.contains(&9));
    assert!(table.pitch_inversions.is_empty());

    let fixed_bass_pedals = HarpPedalConfig::all_natural()
        .with_pedal(PedalLetter::C, PedalPosition::Sharp)
        .with_pedal(PedalLetter::D, PedalPosition::Flat);
    let fixed_table = match build_tuning_table(
        fixed_bass_pedals,
        HarpRangeConfig::concert_grand_47_with_fixed_bass(),
    ) {
        Ok(tbl) => tbl,
        Err(err) => {
            assert!(false, "构建固定低音弦定弦表失败: {}", err);
            return;
        }
    };
    assert!(!fixed_table.strings[0].pedal_coupled);
    assert_eq!(fixed_table.strings[0].midi_note, 24);
    assert!(!fixed_table.strings[1].pedal_coupled);
    assert_eq!(fixed_table.strings[1].midi_note, 26);
    assert!(fixed_table.strings[7].pedal_coupled);
    assert_eq!(fixed_table.strings[7].midi_note, 37);
    assert_eq!(fixed_table.strings[8].midi_note, 37);
}

#[test]
fn enharmonic_b_sharp_and_c_natural_trigger_real_double_string_without_damping() {
    let pedals = HarpPedalConfig::c_major_pentatonic_enharmonic();
    let req = GlissandoRequest {
        pedals,
        range: HarpRangeConfig::concert_grand_47(),
        start_string_index: 14,
        end_string_index: 28,
        direction: GlissandoDirection::Ascending,
        repeat_turnaround_string: false,
        start_tick: 0,
        total_duration_ticks: default_ppq() * 2,
        timing_curve: GlissandoTimingCurve::Uniform,
        start_velocity: 72,
        end_velocity: 100,
        damping: DampingSpec::concert_default(),
    };
    let result = match expand_harp_glissando(&req) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "展开 C 大调五声异名同音滑奏失败: {}", err);
            return;
        }
    };
    assert_eq!(result.events.len(), 15);
    assert_eq!(result.damping_records.len(), 0);
    assert_eq!(result.same_string_retrigger_count, 0);

    let b_sharp_idx = result
        .events
        .iter()
        .position(|ev| ev.letter == PedalLetter::B && ev.octave == 3);
    let c4_idx = result
        .events
        .iter()
        .position(|ev| ev.letter == PedalLetter::C && ev.octave == 4);
    assert!(b_sharp_idx.is_some());
    assert!(c4_idx.is_some());
    if let (Some(bi), Some(ci)) = (b_sharp_idx, c4_idx) {
        assert_eq!(ci, bi + 1);
        assert_eq!(result.events[bi].midi_note, 60);
        assert_eq!(result.events[ci].midi_note, 60);
        assert_ne!(
            result.events[bi].string_index,
            result.events[ci].string_index
        );
        assert!(result.events[bi].is_enharmonic_double);
        assert!(result.events[ci].is_enharmonic_double);
        assert_eq!(result.events[bi].enharmonic_partner_event, Some(ci));
        assert_eq!(result.events[ci].enharmonic_partner_event, Some(bi));
        assert_eq!(result.events[bi].damped_by_event, None);
    }
    assert!(result.enharmonic_double_count >= 3);
}

#[test]
fn detects_pitch_inversion_when_b_sharp_meets_c_flat() {
    let inverted_pedals = HarpPedalConfig::all_natural()
        .with_pedal(PedalLetter::B, PedalPosition::Sharp)
        .with_pedal(PedalLetter::C, PedalPosition::Flat);
    let table = match build_tuning_table(inverted_pedals, HarpRangeConfig::concert_grand_47()) {
        Ok(tbl) => tbl,
        Err(err) => {
            assert!(false, "构建交叉音高定弦表失败: {}", err);
            return;
        }
    };
    assert!(!table.pitch_inversions.is_empty());
    let first_inv = table.pitch_inversions[0];
    assert_eq!(first_inv.lower_midi_note, 36);
    assert_eq!(first_inv.upper_midi_note, 35);
}

#[test]
fn timing_curves_produce_strict_uniform_accelerando_and_decelerando_intervals() {
    let make_req = |curve: GlissandoTimingCurve| GlissandoRequest {
        pedals: HarpPedalConfig::all_natural(),
        range: HarpRangeConfig::concert_grand_47(),
        start_string_index: 14,
        end_string_index: 21,
        direction: GlissandoDirection::Ascending,
        repeat_turnaround_string: false,
        start_tick: 480,
        total_duration_ticks: 1920,
        timing_curve: curve,
        start_velocity: 64,
        end_velocity: 112,
        damping: DampingSpec::concert_default(),
    };

    let uniform = match expand_harp_glissando(&make_req(GlissandoTimingCurve::Uniform)) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "匀速滑奏展开失败: {}", err);
            return;
        }
    };
    let accel = match expand_harp_glissando(&make_req(GlissandoTimingCurve::Accelerando {
        curvature_milli: 2200,
    })) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "加速滑奏展开失败: {}", err);
            return;
        }
    };
    let decel = match expand_harp_glissando(&make_req(GlissandoTimingCurve::Decelerando {
        curvature_milli: 2200,
    })) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "减速滑奏展开失败: {}", err);
            return;
        }
    };

    let intervals = |evs: &[GlissandoNoteEvent]| -> Vec<u64> {
        evs.windows(2)
            .map(|w| w[1].start_tick - w[0].start_tick)
            .collect()
    };

    let u_dt = intervals(&uniform.events);
    let a_dt = intervals(&accel.events);
    let d_dt = intervals(&decel.events);

    assert_eq!(uniform.events[0].start_tick, 480);
    assert_eq!(uniform.events[7].start_tick, 2400);
    assert!(u_dt.iter().all(|&dt| dt == 274 || dt == 275));

    assert!(a_dt.windows(2).all(|w| w[0] > w[1]));
    assert!(d_dt.windows(2).all(|w| w[0] < w[1]));
}

#[test]
fn roundtrip_glissando_triggers_same_string_damping_and_buzz_detection() {
    let req = GlissandoRequest {
        pedals: HarpPedalConfig::b_diminished_seventh_enharmonic(),
        range: HarpRangeConfig::concert_grand_47(),
        start_string_index: 14,
        end_string_index: 21,
        direction: GlissandoDirection::AscendingThenDescending,
        repeat_turnaround_string: true,
        start_tick: 0,
        total_duration_ticks: 960,
        timing_curve: GlissandoTimingCurve::Uniform,
        start_velocity: 80,
        end_velocity: 96,
        damping: DampingSpec::concert_default(),
    };
    let result = match expand_harp_glissando(&req) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "往返滑奏展开失败: {}", err);
            return;
        }
    };

    assert_eq!(result.events.len(), 16);
    assert_eq!(result.same_string_retrigger_count, 8);
    assert_eq!(result.damping_records.len(), 8);
    assert!(result.max_polyphony > 0 && result.max_polyphony <= 8);

    let apex_record = result
        .damping_records
        .iter()
        .find(|rec| rec.string_index == 21);
    assert!(apex_record.is_some());
    if let Some(rec) = apex_record {
        assert_eq!(rec.previous_event_index, 7);
        assert_eq!(rec.next_event_index, 8);
        assert!(rec.buzz_risk);
        assert!(rec.residual_energy_permille > 900);
        let prev = result.events[rec.previous_event_index];
        assert_eq!(prev.damped_by_event, Some(rec.next_event_index));
        assert_eq!(
            prev.start_tick + prev.effective_duration_ticks,
            rec.damped_end_tick
        );
        assert!(rec.damped_end_tick <= result.events[rec.next_event_index].start_tick);
    }
}

#[test]
fn descending_then_ascending_without_turnaround_repeat_skips_trough_retrigger() {
    let req = GlissandoRequest {
        pedals: HarpPedalConfig::all_natural(),
        range: HarpRangeConfig::concert_grand_47(),
        start_string_index: 20,
        end_string_index: 24,
        direction: GlissandoDirection::DescendingThenAscending,
        repeat_turnaround_string: false,
        start_tick: 100,
        total_duration_ticks: 800,
        timing_curve: GlissandoTimingCurve::Uniform,
        start_velocity: 90,
        end_velocity: 70,
        damping: DampingSpec::concert_default(),
    };
    let result = match expand_harp_glissando(&req) {
        Ok(res) => res,
        Err(err) => {
            assert!(false, "下行再上行滑奏展开失败: {}", err);
            return;
        }
    };
    let order: Vec<u8> = result.events.iter().map(|ev| ev.string_index).collect();
    assert_eq!(order, vec![24, 23, 22, 21, 20, 21, 22, 23, 24]);
    assert_eq!(result.same_string_retrigger_count, 4);
    assert_eq!(result.events[4].damped_by_event, None);
}

#[test]
fn letter_map_and_request_validation_errors_are_complete() {
    let mut partial = BTreeMap::new();
    partial.insert(PedalLetter::D, PedalPosition::Flat);
    let err_missing = HarpPedalConfig::from_letter_map(&partial);
    assert_eq!(
        err_missing,
        Err(HarpGlissandoError::MissingPedalLetter {
            letter: PedalLetter::C,
        })
    );

    let bad_req = GlissandoRequest {
        pedals: HarpPedalConfig::all_natural(),
        range: HarpRangeConfig::concert_grand_47(),
        start_string_index: 25,
        end_string_index: 20,
        direction: GlissandoDirection::Ascending,
        repeat_turnaround_string: false,
        start_tick: 0,
        total_duration_ticks: 960,
        timing_curve: GlissandoTimingCurve::Uniform,
        start_velocity: 80,
        end_velocity: 80,
        damping: DampingSpec::concert_default(),
    };
    assert_eq!(
        expand_harp_glissando(&bad_req),
        Err(HarpGlissandoError::InvertedStringRange {
            start_string: 25,
            end_string: 20,
        })
    );

    let bad_curve = GlissandoRequest {
        start_string_index: 10,
        end_string_index: 15,
        timing_curve: GlissandoTimingCurve::Accelerando {
            curvature_milli: 1000,
        },
        ..bad_req
    };
    assert_eq!(
        expand_harp_glissando(&bad_curve),
        Err(HarpGlissandoError::InvalidCurvatureMilli {
            curvature_milli: 1000,
        })
    );

    let bad_vel = GlissandoRequest {
        start_string_index: 10,
        end_string_index: 15,
        start_velocity: 0,
        ..bad_req
    };
    assert_eq!(
        expand_harp_glissando(&bad_vel),
        Err(HarpGlissandoError::InvalidVelocity { velocity: 0 })
    );
}
