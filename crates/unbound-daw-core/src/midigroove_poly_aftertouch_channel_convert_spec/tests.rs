use super::*;

fn no_thin_config() -> ThinningConfig {
    ThinningConfig {
        min_interval_ticks: 1,
        delta_threshold: 0,
        preserve_zero: true,
        preserve_peak: true,
        max_events_per_stream: 4096,
    }
}

#[test]
fn merge_poly_max_value_prefers_highest_pressure_in_window() {
    let events = vec![
        PolyAftertouchEvent::new(10, 0, 60, 40)
            .ok()
            .unwrap_or(PolyAftertouchEvent {
                tick: 0,
                channel: 0,
                note: 0,
                pressure: 0,
            }),
        PolyAftertouchEvent::new(12, 0, 64, 98)
            .ok()
            .unwrap_or(PolyAftertouchEvent {
                tick: 0,
                channel: 0,
                note: 0,
                pressure: 0,
            }),
        PolyAftertouchEvent::new(15, 0, 67, 72)
            .ok()
            .unwrap_or(PolyAftertouchEvent {
                tick: 0,
                channel: 0,
                note: 0,
                pressure: 0,
            }),
    ];
    let res = merge_poly_to_channel(&events, MergePolicy::MaxValue, 16, &no_thin_config());
    assert!(res.is_ok());
    if let Ok(report) = res {
        assert_eq!(report.events.len(), 1);
        assert_eq!(report.events[0].tick, 10);
        assert_eq!(report.events[0].channel, 0);
        assert_eq!(report.events[0].pressure, 98);
        assert_eq!(report.stats.merged_groups, 1);
        assert_eq!(report.stats.peak_pressure, 98);
    }
}

#[test]
fn merge_poly_mean_last_and_weighted_policies() {
    let events = vec![
        PolyAftertouchEvent {
            tick: 0,
            channel: 1,
            note: 60,
            pressure: 20,
        },
        PolyAftertouchEvent {
            tick: 2,
            channel: 1,
            note: 64,
            pressure: 100,
        },
        PolyAftertouchEvent {
            tick: 4,
            channel: 1,
            note: 67,
            pressure: 60,
        },
    ];
    let cfg = no_thin_config();
    let mean_res = merge_poly_to_channel(&events, MergePolicy::MeanRounded, 16, &cfg);
    assert!(mean_res.is_ok());
    if let Ok(r) = mean_res {
        assert_eq!(r.events[0].pressure, 60);
    }
    let last_res = merge_poly_to_channel(&events, MergePolicy::LastEvent, 16, &cfg);
    assert!(last_res.is_ok());
    if let Ok(r) = last_res {
        assert_eq!(r.events[0].pressure, 60);
    }
    let weighted_res = merge_poly_to_channel(
        &events,
        MergePolicy::WeightedMaxBias {
            max_weight_percent: 75,
        },
        16,
        &cfg,
    );
    assert!(weighted_res.is_ok());
    if let Ok(r) = weighted_res {
        assert_eq!(r.events[0].pressure, 90);
    }
}

#[test]
fn merge_poly_stateful_max_tracks_voice_releases() {
    let events = vec![
        PolyAftertouchEvent {
            tick: 0,
            channel: 0,
            note: 60,
            pressure: 80,
        },
        PolyAftertouchEvent {
            tick: 10,
            channel: 0,
            note: 64,
            pressure: 110,
        },
        PolyAftertouchEvent {
            tick: 20,
            channel: 0,
            note: 64,
            pressure: 0,
        },
        PolyAftertouchEvent {
            tick: 30,
            channel: 0,
            note: 60,
            pressure: 0,
        },
    ];
    let res = merge_poly_stateful_max_to_channel(&events, &no_thin_config());
    assert!(res.is_ok());
    if let Ok(report) = res {
        let pressures: Vec<u8> = report.events.iter().map(|e| e.pressure).collect();
        assert_eq!(pressures, vec![80, 110, 80, 0]);
        assert_eq!(report.stats.zero_reset_count, 1);
    }
}

#[test]
fn expand_channel_to_poly_broadcast_weight_highest_and_range() {
    let ch_events = vec![
        ChannelAftertouchEvent {
            tick: 10,
            channel: 0,
            pressure: 100,
        },
        ChannelAftertouchEvent {
            tick: 20,
            channel: 0,
            pressure: 0,
        },
    ];
    let spans = vec![
        ActiveNoteSpan {
            channel: 0,
            note: 48,
            start_tick: 0,
            end_tick: 50,
        },
        ActiveNoteSpan {
            channel: 0,
            note: 60,
            start_tick: 0,
            end_tick: 50,
        },
        ActiveNoteSpan {
            channel: 0,
            note: 72,
            start_tick: 0,
            end_tick: 50,
        },
    ];
    let mut weights = BTreeMap::new();
    weights.insert((0, 48), 50);
    weights.insert((0, 60), 80);
    weights.insert((0, 72), 100);
    let cfg = no_thin_config();

    let b = expand_channel_to_poly(
        &ch_events,
        &spans,
        ExpandPolicy::BroadcastEqual,
        &weights,
        &cfg,
    );
    assert!(b.is_ok());
    if let Ok(r) = b {
        assert_eq!(r.events.len(), 6);
    }

    let w = expand_channel_to_poly(
        &ch_events,
        &spans,
        ExpandPolicy::ProportionalToNoteWeight,
        &weights,
        &cfg,
    );
    assert!(w.is_ok());
    if let Ok(r) = w {
        let at_10: Vec<(u8, u8)> = r
            .events
            .iter()
            .filter(|e| e.tick == 10)
            .map(|e| (e.note, e.pressure))
            .collect();
        assert_eq!(at_10, vec![(48, 50), (60, 80), (72, 100)]);
    }

    let h = expand_channel_to_poly(
        &ch_events,
        &spans,
        ExpandPolicy::HighestNoteOnly,
        &weights,
        &cfg,
    );
    assert!(h.is_ok());
    if let Ok(r) = h {
        assert_eq!(r.events.len(), 2);
        assert_eq!(r.events[0].note, 72);
    }

    let f = expand_channel_to_poly(
        &ch_events,
        &spans,
        ExpandPolicy::NoteRangeFiltered { low: 55, high: 65 },
        &weights,
        &cfg,
    );
    assert!(f.is_ok());
    if let Ok(r) = f {
        assert_eq!(r.events.len(), 2);
        assert_eq!(r.events[0].note, 60);
    }
}

#[test]
fn thinning_preserves_endpoints_zero_reset_and_peaks() {
    let events = vec![
        ChannelAftertouchEvent {
            tick: 0,
            channel: 0,
            pressure: 10,
        },
        ChannelAftertouchEvent {
            tick: 2,
            channel: 0,
            pressure: 11,
        },
        ChannelAftertouchEvent {
            tick: 4,
            channel: 0,
            pressure: 11,
        },
        ChannelAftertouchEvent {
            tick: 6,
            channel: 0,
            pressure: 120,
        },
        ChannelAftertouchEvent {
            tick: 8,
            channel: 0,
            pressure: 100,
        },
        ChannelAftertouchEvent {
            tick: 10,
            channel: 0,
            pressure: 0,
        },
        ChannelAftertouchEvent {
            tick: 20,
            channel: 0,
            pressure: 5,
        },
    ];
    let cfg = ThinningConfig::default_balanced();
    let res = thin_channel_events(&events, &cfg);
    assert!(res.is_ok());
    if let Ok(report) = res {
        let ticks: Vec<u64> = report.events.iter().map(|e| e.tick).collect();
        assert!(ticks.contains(&0));
        assert!(ticks.contains(&6));
        assert!(ticks.contains(&10));
        assert!(ticks.contains(&20));
        assert!(!ticks.contains(&2));
        assert!(!ticks.contains(&4));
        assert!(report.stats.thinned_count >= 2);
    }
}

#[test]
fn roundtrip_max_error_is_zero_without_thinning() {
    let events = vec![
        PolyAftertouchEvent {
            tick: 0,
            channel: 0,
            note: 60,
            pressure: 30,
        },
        PolyAftertouchEvent {
            tick: 5,
            channel: 0,
            note: 64,
            pressure: 95,
        },
        PolyAftertouchEvent {
            tick: 16,
            channel: 0,
            note: 60,
            pressure: 50,
        },
        PolyAftertouchEvent {
            tick: 20,
            channel: 0,
            note: 67,
            pressure: 80,
        },
    ];
    let err = roundtrip_max_error(&events, 16, &no_thin_config());
    assert_eq!(err, Ok(0));
}

#[test]
fn validation_errors_use_chinese_messages() {
    let bad_ch = PolyAftertouchEvent::new(0, 16, 60, 10);
    assert!(matches!(bad_ch, Err(AftertouchError::InvalidChannel(16))));
    if let Err(e) = bad_ch {
        assert!(e.to_string().contains("通道"));
    }

    let bad_note = PolyAftertouchEvent::new(0, 0, 128, 10);
    assert!(matches!(bad_note, Err(AftertouchError::InvalidNote(128))));

    let bad_p = ChannelAftertouchEvent::new(0, 0, 200);
    assert!(matches!(bad_p, Err(AftertouchError::InvalidPressure(200))));

    let unsorted = vec![
        ChannelAftertouchEvent {
            tick: 10,
            channel: 0,
            pressure: 50,
        },
        ChannelAftertouchEvent {
            tick: 5,
            channel: 0,
            pressure: 60,
        },
    ];
    let res = thin_channel_events(&unsorted, &no_thin_config());
    assert!(matches!(
        res,
        Err(AftertouchError::UnsortedEvents {
            prev_tick: 10,
            curr_tick: 5
        })
    ));

    let empty_expand = expand_channel_to_poly(
        &[ChannelAftertouchEvent {
            tick: 10,
            channel: 0,
            pressure: 60,
        }],
        &[],
        ExpandPolicy::BroadcastEqual,
        &BTreeMap::new(),
        &no_thin_config(),
    );
    assert!(matches!(
        empty_expand,
        Err(AftertouchError::EmptyActiveNotes)
    ));
}

#[test]
fn envelope_tracks_min_max_and_time_bounds() {
    let events = vec![
        PolyAftertouchEvent {
            tick: 5,
            channel: 0,
            note: 60,
            pressure: 40,
        },
        PolyAftertouchEvent {
            tick: 15,
            channel: 0,
            note: 60,
            pressure: 105,
        },
        PolyAftertouchEvent {
            tick: 25,
            channel: 0,
            note: 60,
            pressure: 12,
        },
    ];
    let res = build_note_pressure_envelope(&events);
    assert_eq!(
        res.ok().and_then(|m| m.get(&(0, 60)).copied()),
        Some((12, 105, 5, 25))
    );
}
