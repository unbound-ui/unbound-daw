use unbound_daw::views::piano_roll::{
    format_pitch_name, hit_test_piano_key, hit_test_piano_note, is_black_key,
};
use unbound_daw::views::viewmodel::{
    MarqueeSelection, NoteDragMode, PianoRollViewState, QuantizeGrid, WorkspaceAction,
};
use unbound_daw_core::timebase::PPQ;

use super::{commit_action, new_test_bus};

#[test]
fn piano_roll_marquee_drag_quantize_velocity_ramp_and_undo_redo() {
    let mut bus = new_test_bus();
    commit_action(
        &mut bus,
        &WorkspaceAction::AddTrack {
            name: "钢琴".to_string(),
            color_index: 1,
        },
    );
    let track_id = *bus.snapshot().tracks.keys().next().expect("track");
    commit_action(
        &mut bus,
        &WorkspaceAction::AddMidiClip {
            track_id,
            name: "和弦".to_string(),
            start_tick: 0,
            duration_ticks: 4 * PPQ,
        },
    );
    let clip_id = *bus.snapshot().tracks[&track_id]
        .clips
        .keys()
        .next()
        .expect("clip");

    for (start, pitch, vel) in [(15, 60, 70), (315, 64, 70), (650, 67, 70)] {
        commit_action(
            &mut bus,
            &WorkspaceAction::AddMidiNote {
                track_id,
                clip_id,
                start_offset: start,
                duration: 200,
                pitch,
                velocity: vel,
            },
        );
    }

    let mut pr = PianoRollViewState {
        quantize_grid: QuantizeGrid::EighthTriplet,
        ..PianoRollViewState::default()
    };
    pr.select_in_marquee(
        &bus.snapshot().tracks[&track_id].clips[&clip_id],
        MarqueeSelection {
            start_tick: 0,
            end_tick: 1000,
            min_pitch: 58,
            max_pitch: 70,
        },
    );
    assert_eq!(pr.selected_notes.len(), 3);

    let q_action = pr
        .build_quantize_action(track_id, &bus.snapshot().tracks[&track_id].clips[&clip_id])
        .expect("quantize action");
    commit_action(&mut bus, &q_action);
    for note in bus.snapshot().tracks[&track_id].clips[&clip_id]
        .notes
        .values()
    {
        assert_eq!(note.start_offset.get() % 320, 0);
        assert_eq!(note.duration.get(), 320);
    }

    let ramp_action = pr
        .build_velocity_ramp_action(
            track_id,
            &bus.snapshot().tracks[&track_id].clips[&clip_id],
            0,
            640,
            40,
            120,
        )
        .expect("velocity ramp");
    commit_action(&mut bus, &ramp_action);
    let vels: Vec<u8> = bus.snapshot().tracks[&track_id].clips[&clip_id]
        .notes
        .values()
        .map(|n| n.velocity.get())
        .collect();
    assert_eq!(vels, vec![40, 80, 120]);

    pr.begin_note_drag(NoteDragMode::Move);
    pr.update_note_drag(320, 2);
    let drag_action = pr
        .commit_note_drag(track_id, &bus.snapshot().tracks[&track_id].clips[&clip_id])
        .expect("drag action");
    commit_action(&mut bus, &drag_action);
    let pitches: Vec<u8> = bus.snapshot().tracks[&track_id].clips[&clip_id]
        .notes
        .values()
        .map(|n| n.pitch.get())
        .collect();
    assert_eq!(pitches, vec![62, 66, 69]);

    let _ = bus.undo().expect("undo drag");
    let restored_pitches: Vec<u8> = bus.snapshot().tracks[&track_id].clips[&clip_id]
        .notes
        .values()
        .map(|n| n.pitch.get())
        .collect();
    assert_eq!(restored_pitches, vec![60, 64, 67]);

    assert!(is_black_key(61));
    assert!(!is_black_key(60));
    assert_eq!(format_pitch_name(60), "C4");
    assert_eq!(format_pitch_name(69), "A4");

    let hit_key_out_of_view = hit_test_piano_key(&pr, 12.0, pr.pitch_to_y(60) + 4.0, 240.0);
    assert_eq!(hit_key_out_of_view, None);
    let hit_key = hit_test_piano_key(&pr, 12.0, pr.pitch_to_y(60) + 4.0, 480.0);
    assert_eq!(hit_key, Some(60));

    let snap_for_hit = bus.snapshot();
    let first_note = snap_for_hit.tracks[&track_id].clips[&clip_id]
        .notes
        .values()
        .next()
        .expect("first note");
    let note_hit = hit_test_piano_note(
        &bus.snapshot().tracks[&track_id].clips[&clip_id],
        &pr,
        52.0 + pr.tick_to_x(first_note.start_offset.get()) + 4.0,
        pr.pitch_to_y(first_note.pitch.get()) + 4.0,
    );
    assert_eq!(note_hit, Some((first_note.id, NoteDragMode::Move)));
}
