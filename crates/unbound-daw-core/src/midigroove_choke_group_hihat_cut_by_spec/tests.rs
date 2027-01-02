use super::{
    ChokeCutReason, ChokeError, ChokeFadeCurve, ChokeGroupRule, ChokePriority, ChokeSpec,
    DrumNoteEvent, DrumNoteMapping, HiHatRole, audit_no_hard_cut_clicks, resolve_choke_sequence,
    sample_fade_envelope,
};
use std::collections::BTreeSet;

fn make_event(
    event_id: u64,
    tick: u64,
    sample_pos: u64,
    note: u8,
    velocity: u8,
    duration_samples: u64,
) -> DrumNoteEvent {
    DrumNoteEvent {
        event_id,
        tick,
        sample_pos,
        channel: 9,
        note,
        velocity,
        duration_samples,
    }
}

#[test]
fn gm_hihat_default_spec_is_valid() {
    let spec = ChokeSpec::new_gm_hihat(48_000);
    assert!(spec.is_ok());
    if let Ok(s) = spec {
        assert_eq!(s.note_map.len(), 3);
        assert_eq!(s.rules.len(), 1);
        assert_eq!(s.fade_samples(12.0), Ok(576));
    }
}

#[test]
fn invalid_sample_rate_rejected() {
    let res = ChokeSpec::new_gm_hihat(4_000);
    assert_eq!(res, Err(ChokeError::InvalidSampleRate(4_000)));
}

#[test]
fn closed_hihat_chokes_open_hihat_with_fade_window() {
    let Ok(spec) = ChokeSpec::new_gm_hihat(48_000) else {
        assert!(false);
        return;
    };
    let events = [
        make_event(1, 0, 0, 46, 110, 48_000),
        make_event(2, 240, 12_000, 42, 95, 24_000),
    ];
    let Ok(report) = resolve_choke_sequence(&spec, &events) else {
        assert!(false);
        return;
    };
    assert_eq!(report.choked_count, 1);
    assert_eq!(report.peak_fade_overlap, 1);
    let d = &report.decisions[0];
    assert_eq!(d.victim_voice_id, 1);
    assert_eq!(d.cutter_voice_id, 2);
    assert_eq!(d.cut_at_sample, 12_000);
    assert_eq!(d.fade_out_samples, 576);
    assert_eq!(d.fade_end_sample, 12_576);
    assert_eq!(d.reason, ChokeCutReason::SameGroupMutex);
    assert_eq!(report.total_truncated_samples, 48_000 - 12_576);

    let victim = &report.resolved_voices[0];
    assert!((sample_fade_envelope(victim, 11_999) - 1.0).abs() < 1e-9);
    assert!((sample_fade_envelope(victim, 12_000) - 1.0).abs() < 1e-9);
    let mid = sample_fade_envelope(victim, 12_288);
    assert!(mid > 0.6 && mid < 0.8);
    assert_eq!(sample_fade_envelope(victim, 12_576), 0.0);
}

#[test]
fn pedal_hihat_reports_pedal_close_reason() {
    let Ok(spec) = ChokeSpec::new_gm_hihat(44_100) else {
        assert!(false);
        return;
    };
    let events = [
        make_event(10, 0, 0, 46, 100, 44_100),
        make_event(11, 120, 5_000, 44, 80, 10_000),
    ];
    let Ok(report) = resolve_choke_sequence(&spec, &events) else {
        assert!(false);
        return;
    };
    assert_eq!(report.decisions.len(), 1);
    assert_eq!(
        report.decisions[0].reason,
        ChokeCutReason::PedalCloseTruncate
    );
}

#[test]
fn closed_hat_wins_priority_blocks_open_cutting_closed() {
    let Ok(spec) = ChokeSpec::new_gm_hihat(48_000) else {
        assert!(false);
        return;
    };
    let events = [
        make_event(1, 0, 0, 42, 90, 24_000),
        make_event(2, 120, 6_000, 46, 120, 48_000),
    ];
    let Ok(report) = resolve_choke_sequence(&spec, &events) else {
        assert!(false);
        return;
    };
    assert_eq!(report.choked_count, 0);
    assert_eq!(report.resolved_voices[0].choked_at_sample, None);
}

#[test]
fn cross_group_cut_by_truncates_target_group() {
    let Ok(mut spec) = ChokeSpec::new_gm_hihat(48_000) else {
        assert!(false);
        return;
    };
    let mut cut_by = BTreeSet::new();
    cut_by.insert(2);
    let rule_target = ChokeGroupRule {
        group_id: 3,
        name: String::from("长尾吊镲组"),
        cut_by_groups: cut_by,
        fade_out_ms: 10.0,
        min_steal_ms: 2.0,
        fade_curve: ChokeFadeCurve::Linear,
        priority: ChokePriority::NewestWins,
        respect_pedal_choke: false,
        allow_self_retrigger_cut: false,
    };
    let rule_cutter = ChokeGroupRule {
        group_id: 2,
        name: String::from("短促手拍组"),
        cut_by_groups: BTreeSet::new(),
        fade_out_ms: 5.0,
        min_steal_ms: 1.0,
        fade_curve: ChokeFadeCurve::Cosine,
        priority: ChokePriority::NewestWins,
        respect_pedal_choke: false,
        allow_self_retrigger_cut: true,
    };
    assert!(spec.add_rule(rule_cutter).is_ok());
    assert!(spec.add_rule(rule_target).is_ok());
    assert!(
        spec.map_note(DrumNoteMapping {
            channel: 9,
            note: 49,
            group_id: 3,
            role: HiHatRole::None,
            label: String::from("吊镲"),
        })
        .is_ok()
    );
    assert!(
        spec.map_note(DrumNoteMapping {
            channel: 9,
            note: 39,
            group_id: 2,
            role: HiHatRole::None,
            label: String::from("拍手"),
        })
        .is_ok()
    );

    let events = [
        make_event(100, 0, 0, 49, 105, 96_000),
        make_event(101, 480, 24_000, 39, 110, 8_000),
    ];
    let Ok(report) = resolve_choke_sequence(&spec, &events) else {
        assert!(false);
        return;
    };
    assert_eq!(report.decisions.len(), 1);
    assert_eq!(report.decisions[0].reason, ChokeCutReason::CrossGroupCutBy);
    assert_eq!(report.decisions[0].fade_out_samples, 480);
}

#[test]
fn highest_velocity_priority_respects_velocity() {
    let Ok(mut spec) = ChokeSpec::new_gm_hihat(48_000) else {
        assert!(false);
        return;
    };
    if let Some(rule) = spec.rules.get_mut(&1) {
        rule.priority = ChokePriority::HighestVelocityWins;
    }
    let events = [
        make_event(1, 0, 0, 46, 120, 48_000),
        make_event(2, 120, 4_000, 42, 60, 24_000),
        make_event(3, 240, 8_000, 42, 125, 24_000),
    ];
    let Ok(report) = resolve_choke_sequence(&spec, &events) else {
        assert!(false);
        return;
    };
    assert_eq!(report.decisions.len(), 2);
    assert_eq!(report.decisions[0].victim_voice_id, 1);
    assert_eq!(report.decisions[0].cutter_voice_id, 3);
    assert_eq!(report.decisions[1].victim_voice_id, 2);
    assert_eq!(report.decisions[1].cutter_voice_id, 3);
    assert_eq!(report.peak_fade_overlap, 2);
}

#[test]
fn self_retrigger_cuts_previous_instance() {
    let Ok(spec) = ChokeSpec::new_gm_hihat(48_000) else {
        assert!(false);
        return;
    };
    let events = [
        make_event(1, 0, 0, 46, 100, 48_000),
        make_event(2, 240, 10_000, 46, 100, 48_000),
    ];
    let Ok(report) = resolve_choke_sequence(&spec, &events) else {
        assert!(false);
        return;
    };
    assert_eq!(report.decisions.len(), 1);
    assert_eq!(report.decisions[0].reason, ChokeCutReason::SelfRetrigger);
}

#[test]
fn fade_window_clamped_to_remaining_voice_duration() {
    let Ok(spec) = ChokeSpec::new_gm_hihat(48_000) else {
        assert!(false);
        return;
    };
    let events = [
        make_event(1, 0, 0, 46, 100, 10_100),
        make_event(2, 240, 10_000, 42, 100, 10_000),
    ];
    let Ok(report) = resolve_choke_sequence(&spec, &events) else {
        assert!(false);
        return;
    };
    assert_eq!(report.decisions[0].fade_out_samples, 100);
    let flagged = audit_no_hard_cut_clicks(&report, 200);
    assert_eq!(flagged, vec![1]);
}

#[test]
fn velocity_zero_events_are_ignored() {
    let Ok(spec) = ChokeSpec::new_gm_hihat(48_000) else {
        assert!(false);
        return;
    };
    let events = [
        make_event(1, 0, 0, 46, 100, 48_000),
        make_event(2, 120, 4_000, 42, 0, 10_000),
    ];
    let Ok(report) = resolve_choke_sequence(&spec, &events) else {
        assert!(false);
        return;
    };
    assert_eq!(report.choked_count, 0);
    assert_eq!(report.resolved_voices.len(), 1);
}

#[test]
fn invalid_tick_order_returns_chinese_error() {
    let Ok(spec) = ChokeSpec::new_gm_hihat(48_000) else {
        assert!(false);
        return;
    };
    let events = [
        make_event(1, 240, 10_000, 46, 100, 48_000),
        make_event(2, 120, 12_000, 42, 100, 24_000),
    ];
    let res = resolve_choke_sequence(&spec, &events);
    assert_eq!(
        res,
        Err(ChokeError::InvalidTickOrder {
            prev_tick: 240,
            next_tick: 120,
        })
    );
    if let Err(err) = res {
        assert!(err.to_string().contains("Tick 顺序非法"));
    }
}

#[test]
fn fade_curves_are_monotonically_decreasing() {
    for curve in [
        ChokeFadeCurve::Linear,
        ChokeFadeCurve::EqualPower,
        ChokeFadeCurve::Exponential,
        ChokeFadeCurve::Cosine,
    ] {
        let mut prev = curve.gain_at(0.0);
        assert!((prev - 1.0).abs() < 1e-6);
        for step in 1..=10 {
            let ratio = step as f64 / 10.0;
            let cur = curve.gain_at(ratio);
            assert!(cur <= prev + 1e-9);
            prev = cur;
        }
        assert!(prev < 1e-3);
    }
}

#[test]
fn ms_to_ticks_calculates_correctly() {
    let Ok(spec) = ChokeSpec::new_gm_hihat(48_000) else {
        assert!(false);
        return;
    };
    let Ok(ticks) = spec.ms_to_ticks(500.0) else {
        assert!(false);
        return;
    };
    assert!((ticks - 480.0).abs() < 1e-6);
}
