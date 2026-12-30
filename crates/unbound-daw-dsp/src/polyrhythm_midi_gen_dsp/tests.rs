use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use assert_no_alloc::assert_no_alloc;

use super::{
    BlockWindow, CompiledLSystemBuffer, CompiledLane, CompiledMarkovTable, CompiledStep,
    CompiledStudioSnapshot, FixedEventBlock, LSystemSymbol, MAX_EVENTS_PER_BLOCK, MAX_LANES,
    MAX_LSYSTEM_SYMBOLS, MAX_MARKOV_STATES, MAX_VOICES, MidiEventKind, NoteTriggerSpec,
    OfflineMidiEvent, PolymeterRatio, PolyrhythmDspError, PolyrhythmMidiGenProcessor,
    ScheduledMidiEvent, TransportState, build_euclidean_steps, render_offline_events,
};
use crate::{BLOCK_FRAMES, RenderSeed};

fn make_full_8_lane_snapshot() -> CompiledStudioSnapshot {
    let ratios = [
        PolymeterRatio::new(1, 4),
        PolymeterRatio::new(1, 3),
        PolymeterRatio::new(1, 5),
        PolymeterRatio::new(1, 6),
        PolymeterRatio::new(1, 7),
        PolymeterRatio::new(2, 5),
        PolymeterRatio::new(3, 8),
        PolymeterRatio::new(1, 2),
    ];
    let step_counts = [16_u8, 12, 15, 9, 14, 10, 11, 8];
    let pulses = [5_u8, 5, 7, 4, 6, 3, 5, 3];
    let base_pitches = [36_u8, 42, 48, 55, 60, 64, 67, 72];

    let mut lanes = [CompiledLane::default(); MAX_LANES];
    for i in 0..MAX_LANES {
        let mut steps = build_euclidean_steps(
            step_counts[i],
            pulses[i],
            (i as u8) % step_counts[i],
            base_pitches[i],
            96 + ((i as u8) * 3),
        );
        for (s_idx, step) in steps.iter_mut().enumerate().take(step_counts[i] as usize) {
            if step.active {
                step.probability = if s_idx % 3 == 0 { 0.85 } else { 1.0 };
                step.gate_ratio = 0.45;
                step.microtiming_ms = if s_idx % 2 == 0 { 4.5 } else { -3.2 };
                step.ratchet_count = match (i + s_idx) % 4 {
                    0 => 1,
                    1 => 2,
                    2 => 3,
                    _ => 4,
                };
                step.markov_pitch_enabled = i % 2 == 0;
                step.lsystem_mod_enabled = i % 2 == 1;
            }
        }
        lanes[i] = CompiledLane {
            enabled: true,
            muted: false,
            mono_legato: i == 0,
            step_count: step_counts[i],
            rotation: (i as u8) % step_counts[i],
            ratio: ratios[i],
            base_pitch: base_pitches[i],
            min_pitch: 24,
            max_pitch: 108,
            swing: if i % 2 == 0 { 0.12 } else { 0.0 },
            steps,
        };
    }

    let mut weights = [[0.0_f32; MAX_MARKOV_STATES]; MAX_MARKOV_STATES];
    for (r, row) in weights.iter_mut().enumerate().take(6) {
        row[(r + 1) % 6] = 0.5;
        row[(r + 2) % 6] = 0.3;
        row[r] = 0.2;
    }
    let markov = CompiledMarkovTable::from_weights(
        6,
        [0, 2, 4, 7, 9, 12, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        weights,
    );
    let lsystem = CompiledLSystemBuffer::from_slice(
        &[
            LSystemSymbol::Trigger,
            LSystemSymbol::PitchUp,
            LSystemSymbol::Accent,
            LSystemSymbol::Trigger,
            LSystemSymbol::Push,
            LSystemSymbol::GateHalf,
            LSystemSymbol::Trigger,
            LSystemSymbol::Pop,
            LSystemSymbol::PitchDown,
            LSystemSymbol::Trigger,
        ],
        2,
        14,
    );

    CompiledStudioSnapshot {
        revision: 1,
        bpm: 120.0,
        lanes,
        markov,
        lsystem,
    }
}

fn collect_rt_events(
    snapshot: &CompiledStudioSnapshot,
    sample_rate_hz: f64,
    seed: RenderSeed,
    total_frames: u64,
    block_frames: usize,
) -> Vec<OfflineMidiEvent> {
    let mut proc = PolyrhythmMidiGenProcessor::new(sample_rate_hz, seed);
    proc.load_snapshot(*snapshot);
    let mut out = FixedEventBlock::new();
    proc.set_transport(
        TransportState {
            is_playing: true,
            bpm: snapshot.bpm,
            position_frames: 0,
            loop_enabled: false,
            loop_start_frames: 0,
            loop_end_frames: 0,
        },
        &mut out,
    );

    let mut events = Vec::new();
    let mut cursor = 0_u64;
    while cursor < total_frames {
        let chunk = (total_frames - cursor).min(block_frames as u64) as usize;
        proc.process_block(chunk, &mut out);
        for ev in out.as_slice() {
            assert!((ev.sample_offset as usize) < chunk);
            let abs_frame = cursor + (ev.sample_offset as u64);
            events.push(OfflineMidiEvent {
                abs_frame,
                time_secs: (abs_frame as f64) / sample_rate_hz,
                lane_index: ev.lane_index,
                kind: ev.kind,
                pitch: ev.pitch,
                velocity: ev.velocity,
            });
        }
        cursor += chunk as u64;
    }
    events
}

#[test]
fn rt_zero_alloc_10000_blocks_full_load_under_assert_no_alloc() {
    let snapshot = make_full_8_lane_snapshot();
    let mut proc = PolyrhythmMidiGenProcessor::new(48_000.0, RenderSeed::new(0xC0FF_EE42));
    proc.load_snapshot(snapshot);
    let mut out = FixedEventBlock::new();
    proc.set_transport(
        TransportState {
            is_playing: true,
            bpm: snapshot.bpm,
            position_frames: 0,
            loop_enabled: false,
            loop_start_frames: 0,
            loop_end_frames: 0,
        },
        &mut out,
    );

    let mut total_events = 0_u64;
    let mut last_telemetry = assert_no_alloc(|| {
        let mut t = proc.process_block(BLOCK_FRAMES, &mut out);
        total_events += out.len() as u64;
        for _ in 1..10_000 {
            t = proc.process_block(BLOCK_FRAMES, &mut out);
            total_events += out.len() as u64;
        }
        t
    });
    assert!(total_events > 1_000);
    assert!(last_telemetry.total_notes_triggered > 500);

    assert_no_alloc(|| {
        proc.stop_and_flush(&mut out);
        last_telemetry = proc.process_block(BLOCK_FRAMES, &mut out);
    });
    assert_eq!(last_telemetry.active_voice_count, 0);
}

#[test]
fn rt_vs_offline_consistency_8_bars_within_1e_6() {
    let snapshot = make_full_8_lane_snapshot();
    let sr = 48_000.0;
    let eight_bars_frames = (8.0 * 4.0 * 0.5 * sr) as u64;
    let seed = RenderSeed::new(0x1234_5678_9ABC_DEF0);

    let rt_events = collect_rt_events(&snapshot, sr, seed, eight_bars_frames, BLOCK_FRAMES);
    let offline_events = render_offline_events(&snapshot, sr, seed, eight_bars_frames);

    assert!(!rt_events.is_empty());
    assert_eq!(rt_events.len(), offline_events.len());
    let mut max_dt = 0.0_f64;
    for (rt, off) in rt_events.iter().zip(offline_events.iter()) {
        assert_eq!(rt.lane_index, off.lane_index);
        assert_eq!(rt.kind, off.kind);
        assert_eq!(rt.pitch, off.pitch);
        assert_eq!(rt.velocity, off.velocity);
        let dt = (rt.time_secs - off.time_secs).abs();
        if dt > max_dt {
            max_dt = dt;
        }
        assert!(dt <= 1e-6);
    }
    assert!(max_dt <= 1e-6);
}

#[test]
fn block_size_invariance_64_128_256_512_8_bars() {
    let snapshot = make_full_8_lane_snapshot();
    let sr = 48_000.0;
    let eight_bars_frames = (8.0 * 4.0 * 0.5 * sr) as u64;
    let seed = RenderSeed::new(0x779_0001);

    let ref_128 = collect_rt_events(&snapshot, sr, seed, eight_bars_frames, 128);
    assert!(!ref_128.is_empty());

    for block_size in [64_usize, 256, 512] {
        let cur = collect_rt_events(&snapshot, sr, seed, eight_bars_frames, block_size);
        assert_eq!(cur.len(), ref_128.len());
        for (a, b) in cur.iter().zip(ref_128.iter()) {
            assert_eq!(a.abs_frame, b.abs_frame);
            assert_eq!(a.lane_index, b.lane_index);
            assert_eq!(a.kind, b.kind);
            assert_eq!(a.pitch, b.pitch);
            assert_eq!(a.velocity, b.velocity);
        }
    }
}

#[test]
fn transport_stop_and_flush_zero_stuck_notes() {
    let mut snapshot = make_full_8_lane_snapshot();
    for lane in &mut snapshot.lanes {
        for step in &mut lane.steps {
            step.gate_ratio = 0.95;
        }
    }

    let mut proc = PolyrhythmMidiGenProcessor::new(48_000.0, RenderSeed::new(77));
    proc.load_snapshot(snapshot);
    let mut out = FixedEventBlock::new();
    proc.set_transport(
        TransportState {
            is_playing: true,
            bpm: snapshot.bpm,
            position_frames: 0,
            loop_enabled: false,
            loop_start_frames: 0,
            loop_end_frames: 0,
        },
        &mut out,
    );

    let mut balance: BTreeMap<(u8, u8), i32> = BTreeMap::new();
    for _ in 0..300 {
        proc.process_block(BLOCK_FRAMES, &mut out);
        for ev in out.as_slice() {
            match ev.kind {
                MidiEventKind::NoteOn => {
                    *balance.entry((ev.lane_index, ev.pitch)).or_insert(0) += 1;
                }
                MidiEventKind::NoteOff => {
                    *balance.entry((ev.lane_index, ev.pitch)).or_insert(0) -= 1;
                }
                MidiEventKind::AllNotesOff => {}
            }
        }
    }
    assert!(proc.active_voice_count() > 0);

    out.clear();
    proc.stop_and_flush(&mut out);
    let mut saw_all_notes_off = false;
    for ev in out.as_slice() {
        match ev.kind {
            MidiEventKind::NoteOn => {
                *balance.entry((ev.lane_index, ev.pitch)).or_insert(0) += 1;
            }
            MidiEventKind::NoteOff => {
                *balance.entry((ev.lane_index, ev.pitch)).or_insert(0) -= 1;
            }
            MidiEventKind::AllNotesOff => {
                saw_all_notes_off = true;
            }
        }
    }

    assert!(saw_all_notes_off);
    assert_eq!(proc.active_voice_count(), 0);
    for count in balance.values() {
        assert_eq!(*count, 0);
    }
}

#[test]
fn transport_seek_jump_zero_stuck_notes() {
    let snapshot = make_full_8_lane_snapshot();
    let mut proc = PolyrhythmMidiGenProcessor::new(48_000.0, RenderSeed::new(88));
    proc.load_snapshot(snapshot);
    let mut out = FixedEventBlock::new();
    let mut balance: BTreeMap<(u8, u8), i32> = BTreeMap::new();

    let record = |buf: &FixedEventBlock, map: &mut BTreeMap<(u8, u8), i32>| {
        for ev in buf.as_slice() {
            match ev.kind {
                MidiEventKind::NoteOn => {
                    *map.entry((ev.lane_index, ev.pitch)).or_insert(0) += 1;
                }
                MidiEventKind::NoteOff => {
                    *map.entry((ev.lane_index, ev.pitch)).or_insert(0) -= 1;
                }
                MidiEventKind::AllNotesOff => {}
            }
        }
    };

    proc.set_transport(
        TransportState {
            is_playing: true,
            bpm: 120.0,
            position_frames: 0,
            loop_enabled: false,
            loop_start_frames: 0,
            loop_end_frames: 0,
        },
        &mut out,
    );
    record(&out, &mut balance);

    for _ in 0..120 {
        proc.process_block(BLOCK_FRAMES, &mut out);
        record(&out, &mut balance);
    }

    out.clear();
    proc.set_transport(
        TransportState {
            is_playing: true,
            bpm: 120.0,
            position_frames: 96_000,
            loop_enabled: false,
            loop_start_frames: 0,
            loop_end_frames: 0,
        },
        &mut out,
    );
    record(&out, &mut balance);
    assert_eq!(proc.active_voice_count(), 0);

    for _ in 0..120 {
        proc.process_block(BLOCK_FRAMES, &mut out);
        record(&out, &mut balance);
    }

    out.clear();
    proc.set_transport(
        TransportState {
            is_playing: false,
            bpm: 120.0,
            position_frames: 0,
            loop_enabled: false,
            loop_start_frames: 0,
            loop_end_frames: 0,
        },
        &mut out,
    );
    record(&out, &mut balance);

    assert_eq!(proc.active_voice_count(), 0);
    for count in balance.values() {
        assert_eq!(*count, 0);
    }
}

#[test]
fn transport_loop_wrap_zero_stuck_notes_mid_block() {
    let snapshot = make_full_8_lane_snapshot();
    let mut proc = PolyrhythmMidiGenProcessor::new(48_000.0, RenderSeed::new(99));
    proc.load_snapshot(snapshot);
    let mut out = FixedEventBlock::new();
    let mut balance: BTreeMap<(u8, u8), i32> = BTreeMap::new();

    proc.set_transport(
        TransportState {
            is_playing: true,
            bpm: 120.0,
            position_frames: 0,
            loop_enabled: true,
            loop_start_frames: 0,
            loop_end_frames: 24_050,
        },
        &mut out,
    );

    for _ in 0..600 {
        proc.process_block(BLOCK_FRAMES, &mut out);
        for ev in out.as_slice() {
            assert!((ev.sample_offset as usize) < BLOCK_FRAMES);
            match ev.kind {
                MidiEventKind::NoteOn => {
                    *balance.entry((ev.lane_index, ev.pitch)).or_insert(0) += 1;
                }
                MidiEventKind::NoteOff => {
                    *balance.entry((ev.lane_index, ev.pitch)).or_insert(0) -= 1;
                }
                MidiEventKind::AllNotesOff => {}
            }
        }
    }

    out.clear();
    proc.stop_and_flush(&mut out);
    for ev in out.as_slice() {
        match ev.kind {
            MidiEventKind::NoteOn => {
                *balance.entry((ev.lane_index, ev.pitch)).or_insert(0) += 1;
            }
            MidiEventKind::NoteOff => {
                *balance.entry((ev.lane_index, ev.pitch)).or_insert(0) -= 1;
            }
            MidiEventKind::AllNotesOff => {}
        }
    }

    assert_eq!(proc.active_voice_count(), 0);
    for count in balance.values() {
        assert_eq!(*count, 0);
    }
}

#[test]
fn voice_tracker_64_slot_overflow_deterministic_stealing() {
    let mut tracker = super::VoiceTracker::new();
    let mut out = FixedEventBlock::new();
    let mut balance: BTreeMap<(u8, u8), i32> = BTreeMap::new();

    for i in 0..80_u8 {
        out.clear();
        let lane = i % (MAX_LANES as u8);
        let pitch = 24 + i;
        tracker.trigger_note(
            NoteTriggerSpec {
                lane_index: lane,
                pitch,
                velocity: 100,
                trigger_frame: i as u64,
                gate_frames: 100_000,
                mono_legato: false,
            },
            BlockWindow {
                seg_start: 0,
                seg_offset_base: 0,
                block_frames: BLOCK_FRAMES,
            },
            &mut out,
        );
        assert!((tracker.active_voice_count() as usize) <= MAX_VOICES);
        for ev in out.as_slice() {
            match ev.kind {
                MidiEventKind::NoteOn => {
                    *balance.entry((ev.lane_index, ev.pitch)).or_insert(0) += 1;
                }
                MidiEventKind::NoteOff => {
                    *balance.entry((ev.lane_index, ev.pitch)).or_insert(0) -= 1;
                }
                MidiEventKind::AllNotesOff => {}
            }
        }
    }

    assert_eq!(tracker.active_voice_count() as usize, MAX_VOICES);
    out.clear();
    tracker.stop_and_flush(0, false, &mut out);
    for ev in out.as_slice() {
        if ev.kind == MidiEventKind::NoteOff {
            *balance.entry((ev.lane_index, ev.pitch)).or_insert(0) -= 1;
        }
    }
    assert_eq!(tracker.active_voice_count(), 0);
    for count in balance.values() {
        assert_eq!(*count, 0);
    }
}

#[test]
fn voice_tracker_mono_legato_truncates_previous_note() {
    let mut tracker = super::VoiceTracker::new();
    let mut out = FixedEventBlock::new();

    let win = BlockWindow {
        seg_start: 0,
        seg_offset_base: 0,
        block_frames: BLOCK_FRAMES,
    };
    tracker.trigger_note(
        NoteTriggerSpec {
            lane_index: 0,
            pitch: 60,
            velocity: 100,
            trigger_frame: 10,
            gate_frames: 500,
            mono_legato: true,
        },
        win,
        &mut out,
    );
    tracker.trigger_note(
        NoteTriggerSpec {
            lane_index: 0,
            pitch: 64,
            velocity: 110,
            trigger_frame: 40,
            gate_frames: 500,
            mono_legato: true,
        },
        win,
        &mut out,
    );
    out.sort_stable_by_offset();

    assert_eq!(tracker.active_voice_count(), 1);
    let evs = out.as_slice();
    assert_eq!(evs.len(), 3);
    assert_eq!(evs[0].kind, MidiEventKind::NoteOn);
    assert_eq!(evs[0].pitch, 60);
    assert_eq!(evs[0].sample_offset, 10);
    assert_eq!(evs[1].kind, MidiEventKind::NoteOff);
    assert_eq!(evs[1].pitch, 60);
    assert_eq!(evs[1].sample_offset, 40);
    assert_eq!(evs[2].kind, MidiEventKind::NoteOn);
    assert_eq!(evs[2].pitch, 64);
    assert_eq!(evs[2].sample_offset, 40);
}

#[test]
fn ratchet_2x_3x_4x_subpulse_timing_precision() {
    let sr = 48_000.0;
    for subdiv in [2_u8, 3, 4] {
        let mut snapshot = CompiledStudioSnapshot {
            bpm: 120.0,
            ..CompiledStudioSnapshot::default()
        };
        let mut lane = CompiledLane {
            enabled: true,
            step_count: 4,
            ratio: PolymeterRatio::new(1, 1),
            ..CompiledLane::default()
        };
        lane.steps[0] = CompiledStep {
            active: true,
            pitch: 60,
            velocity: 100,
            probability: 1.0,
            gate_ratio: 0.4,
            microtiming_ms: 0.0,
            ratchet_count: subdiv,
            markov_pitch_enabled: false,
            lsystem_mod_enabled: false,
        };
        snapshot.lanes[0] = lane;

        let one_beat_frames = (0.5 * sr) as u64;
        let events = collect_rt_events(
            &snapshot,
            sr,
            RenderSeed::new(1),
            one_beat_frames,
            BLOCK_FRAMES,
        );
        let note_ons: Vec<u64> = events
            .iter()
            .filter(|e| e.kind == MidiEventKind::NoteOn)
            .map(|e| e.abs_frame)
            .collect();
        assert_eq!(note_ons.len(), subdiv as usize);
        let expected_step = (one_beat_frames as f64) / (subdiv as f64);
        for (idx, frame) in note_ons.iter().enumerate() {
            let expected = ((idx as f64) * expected_step).round() as i64;
            let diff = ((*frame as i64) - expected).abs();
            assert!(diff <= 1);
        }
    }
}

#[test]
fn polymeter_clock_arbitrary_ratios_and_bpm_change() {
    let mut snapshot = make_full_8_lane_snapshot();
    snapshot.bpm = 120.0;
    let mut proc = PolyrhythmMidiGenProcessor::new(48_000.0, RenderSeed::new(55));
    proc.load_snapshot(snapshot);
    let mut out = FixedEventBlock::new();

    proc.set_transport(
        TransportState {
            is_playing: true,
            bpm: 120.0,
            position_frames: 0,
            loop_enabled: false,
            loop_start_frames: 0,
            loop_end_frames: 0,
        },
        &mut out,
    );

    let mut count_120 = 0_usize;
    for _ in 0..200 {
        proc.process_block(BLOCK_FRAMES, &mut out);
        for ev in out.as_slice() {
            assert!((ev.sample_offset as usize) < BLOCK_FRAMES);
            if ev.kind == MidiEventKind::NoteOn {
                count_120 += 1;
            }
        }
    }

    let pos = proc.current_frame();
    proc.set_transport(
        TransportState {
            is_playing: true,
            bpm: 180.0,
            position_frames: pos,
            loop_enabled: false,
            loop_start_frames: 0,
            loop_end_frames: 0,
        },
        &mut out,
    );

    let mut count_180 = 0_usize;
    for _ in 0..200 {
        proc.process_block(BLOCK_FRAMES, &mut out);
        for ev in out.as_slice() {
            assert!((ev.sample_offset as usize) < BLOCK_FRAMES);
            if ev.kind == MidiEventKind::NoteOn {
                count_180 += 1;
            }
        }
    }

    assert!(count_180 > count_120);
}

#[test]
fn markov_table_normalization_and_deterministic_walk() {
    let mut weights = [[0.0_f32; MAX_MARKOV_STATES]; MAX_MARKOV_STATES];
    weights[0][0] = f32::NAN;
    weights[0][1] = f32::INFINITY;
    weights[0][2] = -5.0;
    weights[1][0] = 1.0;
    weights[1][1] = 3.0;
    let table = CompiledMarkovTable::from_weights(
        3,
        [0, 5, 7, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0],
        weights,
    );

    assert!((table.cdf_rows[0][2] - 1.0).abs() <= 1e-6);
    assert!((table.cdf_rows[1][0] - 0.25).abs() <= 1e-6);
    assert!((table.cdf_rows[1][2] - 1.0).abs() <= 1e-6);
    assert_eq!(table.sample_next(1, 0.1), 0);
    assert_eq!(table.sample_next(1, 0.5), 1);
    assert_eq!(table.sample_next(0, f64::NAN), 0);
}

#[test]
fn lsystem_turtle_modulation_and_stack_safety() {
    let mut snapshot = CompiledStudioSnapshot {
        bpm: 120.0,
        ..CompiledStudioSnapshot::default()
    };
    let mut lane = CompiledLane {
        enabled: true,
        step_count: 8,
        ratio: PolymeterRatio::new(1, 4),
        base_pitch: 60,
        min_pitch: 24,
        max_pitch: 108,
        ..CompiledLane::default()
    };
    for s in lane.steps.iter_mut().take(8) {
        *s = CompiledStep {
            active: true,
            pitch: 60,
            velocity: 80,
            probability: 1.0,
            gate_ratio: 0.5,
            microtiming_ms: 0.0,
            ratchet_count: 1,
            markov_pitch_enabled: false,
            lsystem_mod_enabled: true,
        };
    }
    snapshot.lanes[0] = lane;
    snapshot.lsystem = CompiledLSystemBuffer::from_slice(
        &[
            LSystemSymbol::Pop,
            LSystemSymbol::Push,
            LSystemSymbol::PitchUp,
            LSystemSymbol::Accent,
            LSystemSymbol::Trigger,
            LSystemSymbol::Rest,
            LSystemSymbol::Pop,
            LSystemSymbol::Trigger,
        ],
        3,
        20,
    );

    let events = collect_rt_events(&snapshot, 48_000.0, RenderSeed::new(11), 24_000, 128);
    let ons: Vec<(u8, u8)> = events
        .iter()
        .filter(|e| e.kind == MidiEventKind::NoteOn)
        .map(|e| (e.pitch, e.velocity))
        .collect();
    assert!(ons.len() >= 2);
    assert_eq!(ons[0], (63, 100));
    assert_eq!(ons[1], (60, 80));
}

#[test]
fn numeric_stability_nan_inf_denormal_and_extreme_bpm() {
    let mut snapshot = make_full_8_lane_snapshot();
    snapshot.bpm = f64::NAN;
    snapshot.lanes[0].swing = f32::INFINITY;
    snapshot.lanes[0].steps[0].probability = f32::NAN;
    snapshot.lanes[0].steps[0].gate_ratio = f32::NEG_INFINITY;
    snapshot.lanes[0].steps[0].microtiming_ms = 1e-40_f32;
    snapshot.lanes[0].steps[0].pitch = 250;
    snapshot.lanes[0].steps[0].velocity = 255;

    let mut proc = PolyrhythmMidiGenProcessor::new(f64::NAN, RenderSeed::new(33));
    proc.load_snapshot(snapshot);
    let mut out = FixedEventBlock::new();
    proc.set_transport(
        TransportState {
            is_playing: true,
            bpm: f64::INFINITY,
            position_frames: 0,
            loop_enabled: false,
            loop_start_frames: 0,
            loop_end_frames: 0,
        },
        &mut out,
    );

    for _ in 0..50 {
        let tel = proc.process_block(BLOCK_FRAMES, &mut out);
        for p in tel.lane_phase {
            assert!(p.is_finite());
            assert!((0.0..=1.0).contains(&p));
            assert!(p == 0.0 || p.abs() >= 1e-30);
        }
        for ev in out.as_slice() {
            assert!(ev.pitch <= 127);
            assert!(ev.velocity <= 127);
        }
    }
}

#[test]
fn deterministic_seed_reproducibility_and_divergence() {
    let snapshot = make_full_8_lane_snapshot();
    let sr = 48_000.0;
    let frames = 48_000_u64;

    let run_a1 = collect_rt_events(&snapshot, sr, RenderSeed::new(1001), frames, 128);
    let run_a2 = collect_rt_events(&snapshot, sr, RenderSeed::new(1001), frames, 128);
    let run_b = collect_rt_events(&snapshot, sr, RenderSeed::new(2002), frames, 128);

    assert_eq!(run_a1, run_a2);
    assert_ne!(run_a1, run_b);
}

#[test]
fn telemetry_frame_tracks_steps_phase_hits_and_counts() {
    let snapshot = make_full_8_lane_snapshot();
    let mut proc = PolyrhythmMidiGenProcessor::new(48_000.0, RenderSeed::new(42));
    proc.load_snapshot(snapshot);
    let mut out = FixedEventBlock::new();
    proc.set_transport(
        TransportState {
            is_playing: true,
            bpm: 120.0,
            position_frames: 0,
            loop_enabled: false,
            loop_start_frames: 0,
            loop_end_frames: 0,
        },
        &mut out,
    );

    let mut saw_hit = false;
    let mut max_step = 0_u8;
    let mut last_total = 0_u64;
    for _ in 0..200 {
        let tel = proc.process_block(BLOCK_FRAMES, &mut out);
        assert!(tel.is_playing);
        if tel.lane_hit_mask != 0 {
            saw_hit = true;
        }
        if tel.lane_current_step[0] > max_step {
            max_step = tel.lane_current_step[0];
        }
        assert!(tel.total_notes_triggered >= last_total);
        last_total = tel.total_notes_triggered;
        for p in tel.lane_phase {
            assert!((0.0..=1.0).contains(&p));
        }
    }
    assert!(saw_hit);
    assert!(max_step > 0);
    assert!(last_total > 0);
}

#[test]
fn snapshot_validation_rejects_invalid_configs() {
    assert!(matches!(
        PolyrhythmMidiGenProcessor::try_new(0.0, RenderSeed::new(1)),
        Err(PolyrhythmDspError::InvalidSampleRate(_))
    ));

    let mut proc = PolyrhythmMidiGenProcessor::new(48_000.0, RenderSeed::new(1));

    let bad_bpm = CompiledStudioSnapshot {
        bpm: 999.0,
        ..CompiledStudioSnapshot::default()
    };
    assert!(matches!(
        proc.try_load_snapshot(bad_bpm),
        Err(PolyrhythmDspError::InvalidBpm(_))
    ));

    let mut bad_ratio = CompiledStudioSnapshot::default();
    bad_ratio.lanes[2].ratio = PolymeterRatio::new(1, 0);
    assert!(matches!(
        proc.try_load_snapshot(bad_ratio),
        Err(PolyrhythmDspError::InvalidPolymeterRatio { lane: 2, .. })
    ));

    let mut bad_steps = CompiledStudioSnapshot::default();
    bad_steps.lanes[1].step_count = 0;
    assert!(matches!(
        proc.try_load_snapshot(bad_steps),
        Err(PolyrhythmDspError::InvalidStepCount { lane: 1, .. })
    ));

    let mut bad_markov = CompiledStudioSnapshot::default();
    bad_markov.markov.state_count = 0;
    assert!(matches!(
        proc.try_load_snapshot(bad_markov),
        Err(PolyrhythmDspError::InvalidMarkovStateCount(0))
    ));

    let mut bad_lsys = CompiledStudioSnapshot::default();
    bad_lsys.lsystem.len = (MAX_LSYSTEM_SYMBOLS as u16) + 1;
    assert!(matches!(
        proc.try_load_snapshot(bad_lsys),
        Err(PolyrhythmDspError::InvalidLSystemLength(_))
    ));
}

#[test]
fn fixed_event_block_capacity_and_stable_ordering() {
    let mut blk = FixedEventBlock::new();
    blk.push(ScheduledMidiEvent {
        sample_offset: 10,
        lane_index: 0,
        kind: MidiEventKind::NoteOn,
        pitch: 60,
        velocity: 100,
    });
    blk.push(ScheduledMidiEvent {
        sample_offset: 10,
        lane_index: 0,
        kind: MidiEventKind::NoteOff,
        pitch: 60,
        velocity: 0,
    });
    blk.sort_stable_by_offset();
    assert_eq!(blk.as_slice()[0].kind, MidiEventKind::NoteOff);
    assert_eq!(blk.as_slice()[1].kind, MidiEventKind::NoteOn);

    blk.clear();
    for i in 0..(MAX_EVENTS_PER_BLOCK + 5) {
        let pushed = blk.push(ScheduledMidiEvent {
            sample_offset: i as u32,
            lane_index: 0,
            kind: MidiEventKind::NoteOn,
            pitch: 60,
            velocity: 100,
        });
        assert_eq!(pushed, i < MAX_EVENTS_PER_BLOCK);
    }
    assert_eq!(blk.len(), MAX_EVENTS_PER_BLOCK);
    assert_eq!(blk.overflow_count(), 5);
}

#[test]
fn source_hygiene_guard() {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("src")
        .join("polyrhythm_midi_gen_dsp");
    let entries = fs::read_dir(&dir).expect("read module dir");

    let tok_a = ["/", "/"].concat();
    let tok_b = ["/", "*"].concat();
    let tok_c = ["un", "safe"].concat();
    let tok_d = ["ex", "tern"].concat();
    let tok_e = ["Hash", "Map"].concat();
    let tok_f = ["Hash", "Set"].concat();
    let ban_a = [".un", "wrap("].concat();
    let ban_b = [".ex", "pect("].concat();
    let ban_c = ["pa", "nic!("].concat();
    let ban_d = ["to", "do!("].concat();
    let ban_e = ["unimple", "mented!("].concat();

    let mut checked = 0_usize;
    for entry in entries {
        let entry = entry.expect("dir entry");
        let path = entry.path();
        if path.extension().and_then(|s| s.to_str()) != Some("rs") {
            continue;
        }
        let file_name = path
            .file_name()
            .and_then(|s| s.to_str())
            .expect("file name");
        let content = fs::read_to_string(&path).expect("read rs file");
        checked += 1;

        assert!(
            !content.contains(&tok_a),
            "forbidden token {tok_a} in {file_name}"
        );
        assert!(
            !content.contains(&tok_b),
            "forbidden token {tok_b} in {file_name}"
        );
        assert!(
            !content.contains(&tok_c),
            "forbidden token {tok_c} in {file_name}"
        );
        assert!(
            !content.contains(&tok_d),
            "forbidden token {tok_d} in {file_name}"
        );
        assert!(
            !content.contains(&tok_e),
            "forbidden token {tok_e} in {file_name}"
        );
        assert!(
            !content.contains(&tok_f),
            "forbidden token {tok_f} in {file_name}"
        );

        if file_name != "tests.rs" {
            assert!(
                !content.contains(&ban_a),
                "forbidden token {ban_a} in {file_name}"
            );
            assert!(
                !content.contains(&ban_b),
                "forbidden token {ban_b} in {file_name}"
            );
            assert!(
                !content.contains(&ban_c),
                "forbidden token {ban_c} in {file_name}"
            );
            assert!(
                !content.contains(&ban_d),
                "forbidden token {ban_d} in {file_name}"
            );
            assert!(
                !content.contains(&ban_e),
                "forbidden token {ban_e} in {file_name}"
            );
        }
    }
    assert!(
        checked >= 6,
        "expected at least 6 rs files, checked {checked}"
    );
}
