use std::collections::{BTreeMap, BTreeSet};

use unbound_daw_core::bus::{HistoryConfig, TransactionBus};
use unbound_daw_core::id::{ClipId, NoteId, TrackId};
use unbound_daw_core::model::{MidiClip, MidiNote, MidiPitch, MidiVelocity, Project};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{PPQ, Tick, TickDuration};
use unbound_daw_dsp::{DspNodeRegistry, build_demo_project};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use crate::views::piano_roll_compose::{
    ComposeCanvasProps, ComposeScaleKind, GhostNotesConfig, GhostOverlayGeometry, InvertConfig,
    InvertPivotMode, LegatoConfig, MIDI_MAX_PITCH, MIDI_PITCH_COUNT, PianoRollComposeAction,
    PianoRollComposeState, ScaleFoldConfig, ScaleFoldMap, ScaleSpec, StrumConfig, StrumDirection,
    TransposeMode, UI_COPY_CATALOG, build_piano_roll_compose_canvas_commands,
    collect_cross_track_ghost_notes, commit_compose_invert, commit_compose_legato,
    commit_compose_strum, commit_compose_transpose, hit_test_ghost_note_for_double_click,
    push_cross_track_ghost_draw_commands,
};
use crate::views::viewmodel::{MAX_FRAME_PRIMITIVES_BUDGET, PianoRollViewState};

fn make_note(id: u64, start: u64, dur: u64, pitch: u8, velocity: u8) -> MidiNote {
    MidiNote {
        id: NoteId::new(id),
        start_offset: Tick::new(start),
        duration: TickDuration::new(dur).expect("dur"),
        pitch: MidiPitch::new(pitch).expect("pitch"),
        velocity: MidiVelocity::new(velocity).expect("vel"),
        extra_fields: BTreeMap::new(),
    }
}

fn make_two_track_project(
    active_notes: Vec<MidiNote>,
    ghost_notes: Vec<MidiNote>,
    clip_dur: u64,
) -> (Project, TrackId, ClipId, TrackId, ClipId) {
    let mut project = (*build_demo_project().expect("demo project")).clone();
    let track_ids: Vec<TrackId> = project.tracks.keys().copied().collect();
    assert!(track_ids.len() >= 2);
    let t1_id = track_ids[0];
    let t2_id = track_ids[1];
    project
        .tracks
        .retain(|&tid, _| tid == t1_id || tid == t2_id);

    let c1_id = ClipId::new(100);
    let mut c1_notes = BTreeMap::new();
    for note in active_notes {
        c1_notes.insert(note.id, note);
    }
    let clip1 = MidiClip {
        id: c1_id,
        name: NonEmptyString::new("主旋律").expect("name"),
        start: Tick::new(0),
        duration: TickDuration::new(clip_dur).expect("dur"),
        notes: c1_notes,
        extra_fields: BTreeMap::new(),
    };
    let track1 = project.tracks.get_mut(&t1_id).expect("track1");
    track1.color_index = 0;
    track1.clips.clear();
    track1.clips.insert(c1_id, clip1);

    let c2_id = ClipId::new(200);
    let mut c2_notes = BTreeMap::new();
    for note in ghost_notes {
        c2_notes.insert(note.id, note);
    }
    let clip2 = MidiClip {
        id: c2_id,
        name: NonEmptyString::new("和声铺底").expect("name"),
        start: Tick::new(0),
        duration: TickDuration::new(clip_dur).expect("dur"),
        notes: c2_notes,
        extra_fields: BTreeMap::new(),
    };
    let track2 = project.tracks.get_mut(&t2_id).expect("track2");
    track2.color_index = 3;
    track2.clips.clear();
    track2.clips.insert(c2_id, clip2);

    project.id_allocator.ensure_above(5000).expect("id alloc");

    (project, t1_id, c1_id, t2_id, c2_id)
}

#[test]
fn scale_fold_map_unfolded_and_folded_bijection_invariants() {
    let spec = ScaleSpec::new(0, ComposeScaleKind::Major);
    let unfolded = ScaleFoldMap::unfolded(spec);
    assert_eq!(unfolded.row_count(), MIDI_PITCH_COUNT);
    assert!(!unfolded.is_folded());
    for pitch in 0..=MIDI_MAX_PITCH {
        let row = unfolded.pitch_to_row(pitch).expect("unfolded row");
        assert_eq!(unfolded.row_to_pitch(row), Some(pitch));
        assert_eq!(unfolded.nearest_row_for_pitch(pitch), row);
    }

    let cfg = ScaleFoldConfig {
        spec,
        highlight_enabled: true,
        fold_enabled: true,
        preserve_out_of_scale_notes: false,
    };
    let folded = ScaleFoldMap::build(cfg, None);
    assert!(folded.is_folded());
    assert!(folded.row_count() < MIDI_PITCH_COUNT);
    assert_eq!(folded.pitch_to_row(61), None);
    assert!(folded.pitch_to_row(60).is_some());
    for row in 0..folded.row_count() {
        let pitch = folded.row_to_pitch(row).expect("folded pitch");
        assert_eq!(folded.pitch_to_row(pitch), Some(row));
        assert!(spec.is_pitch_in_scale(pitch));
        assert_eq!(folded.is_tonic_row(row), pitch.is_multiple_of(12));
    }

    let stepped_up = folded.step_pitch_by_rows(60, 1);
    assert_eq!(stepped_up, 62);
    let stepped_down = folded.step_pitch_by_rows(60, -1);
    assert_eq!(stepped_down, 59);
    assert_eq!(folded.step_pitch_by_rows(MIDI_MAX_PITCH, 5), 127);
    assert_eq!(folded.step_pitch_by_rows(0, -5), 0);

    let y = folded.pitch_to_y(60, 0, 14.0).expect("y");
    assert_eq!(folded.y_to_pitch(y + 1.0, 0, 14.0), 60);
}

#[test]
fn scale_fold_map_preserves_existing_out_of_scale_notes_when_enabled() {
    let (project, t1, c1, _, _) =
        make_two_track_project(vec![make_note(1, 0, PPQ, 61, 100)], Vec::new(), PPQ * 4);
    let clip = project.tracks[&t1].clips.get(&c1).expect("clip");
    let cfg = ScaleFoldConfig {
        spec: ScaleSpec::new(0, ComposeScaleKind::Major),
        highlight_enabled: true,
        fold_enabled: true,
        preserve_out_of_scale_notes: true,
    };
    let map = ScaleFoldMap::build(cfg, Some(clip));
    let row = map.pitch_to_row(61).expect("preserved out-of-scale note");
    assert!(!map.is_in_scale_row(row));
    assert_eq!(map.row_to_pitch(row), Some(61));
}

#[test]
fn cross_track_ghost_notes_filtering_hit_test_and_budget_guard() {
    let mut dense_ghosts = Vec::new();
    for idx in 0..600_u64 {
        dense_ghosts.push(make_note(
            1000 + idx,
            (idx % 16) * (PPQ / 4),
            PPQ / 4,
            48 + (idx % 36) as u8,
            90,
        ));
    }
    let (project, t1, c1, t2, c2) =
        make_two_track_project(vec![make_note(1, 0, PPQ, 60, 100)], dense_ghosts, PPQ * 8);
    let clip1 = project.tracks[&t1].clips.get(&c1).expect("clip1");
    let mut ghost_cfg = GhostNotesConfig::default();

    let all_ghosts = collect_cross_track_ghost_notes(&project, t1, clip1, &ghost_cfg, 0, PPQ * 8);
    assert_eq!(all_ghosts.len(), 600);
    assert!(all_ghosts.iter().all(|g| g.source_track_id == t2));

    ghost_cfg.toggle_track(&project, t1, t2);
    assert!(
        collect_cross_track_ghost_notes(&project, t1, clip1, &ghost_cfg, 0, PPQ * 8).is_empty()
    );

    ghost_cfg.set_all_tracks(true);
    let map = ScaleFoldMap::unfolded(ScaleSpec::default());
    let view_state = PianoRollViewState::default();
    let geom = GhostOverlayGeometry {
        grid_x: 52.0,
        canvas_width: 900.0,
        grid_height: 360.0,
        row_height_px: 14.0,
        scroll_top_row: 50,
        is_dark: true,
    };
    let mut cmds = Vec::new();
    let budget = 256;
    let rendered = push_cross_track_ghost_draw_commands(
        &mut cmds,
        &all_ghosts,
        &map,
        &view_state,
        geom,
        &ghost_cfg,
        budget,
    );
    assert!(rendered > 0);
    assert!(cmds.len() <= budget);

    let first_visible = all_ghosts
        .iter()
        .find(|g| g.pitch == 60 && g.local_start_tick == 0)
        .expect("visible ghost");
    let gy = map
        .pitch_to_y(first_visible.pitch, geom.scroll_top_row, geom.row_height_px)
        .expect("gy")
        + 3.0;
    let gx = geom.grid_x + view_state.tick_to_x(first_visible.local_start_tick) + 2.0;
    let hit = hit_test_ghost_note_for_double_click(
        &all_ghosts,
        &map,
        &view_state,
        geom,
        &ghost_cfg,
        gx,
        gy,
    );
    assert_eq!(hit.map(|t| (t.track_id, t.clip_id)), Some((t2, c2)));

    ghost_cfg.allow_double_click_track_switch = false;
    assert_eq!(
        hit_test_ghost_note_for_double_click(
            &all_ghosts,
            &map,
            &view_state,
            geom,
            &ghost_cfg,
            gx,
            gy
        ),
        None
    );
}

#[test]
fn legato_strum_transpose_invert_atomic_undo_redo_symmetry() {
    let notes = vec![
        make_note(1, 0, PPQ / 4, 60, 100),
        make_note(2, 0, PPQ / 4, 64, 100),
        make_note(3, 0, PPQ / 4, 67, 100),
        make_note(4, PPQ * 2, PPQ / 2, 72, 100),
    ];
    let (project, t1, c1, _, _) = make_two_track_project(notes, Vec::new(), PPQ * 4);
    let registry = DspNodeRegistry::new();
    let mut bus = TransactionBus::new(project, HistoryConfig::new(32).expect("hist"), &registry)
        .expect("bus");
    let empty_sel = BTreeSet::new();

    let before_legato = bus.snapshot().tracks[&t1].clips[&c1].notes.clone();
    let outcome = commit_compose_legato(
        &mut bus,
        &registry,
        t1,
        c1,
        &empty_sel,
        LegatoConfig::default(),
    )
    .expect("legato")
    .expect("committed");
    assert!(outcome.revision.get() > 0);
    let after_legato = bus.snapshot().tracks[&t1].clips[&c1].notes.clone();
    assert_eq!(after_legato[&NoteId::new(1)].duration.get(), PPQ * 2);
    assert_eq!(after_legato[&NoteId::new(2)].duration.get(), PPQ * 2);
    assert_eq!(after_legato[&NoteId::new(3)].duration.get(), PPQ * 2);
    bus.undo().expect("undo legato");
    assert_eq!(bus.snapshot().tracks[&t1].clips[&c1].notes, before_legato);
    bus.redo().expect("redo legato");
    assert_eq!(bus.snapshot().tracks[&t1].clips[&c1].notes, after_legato);
    bus.undo().expect("restore before strum");

    let before_strum = bus.snapshot().tracks[&t1].clips[&c1].notes.clone();
    commit_compose_strum(
        &mut bus,
        &registry,
        t1,
        c1,
        &empty_sel,
        StrumConfig {
            direction: StrumDirection::Up,
            step_ticks: 30,
            chord_window_ticks: 24,
            velocity_slope_pct: -20,
        },
    )
    .expect("strum")
    .expect("committed");
    let after_strum = bus.snapshot().tracks[&t1].clips[&c1].notes.clone();
    assert_eq!(after_strum[&NoteId::new(1)].start_offset.get(), 0);
    assert_eq!(after_strum[&NoteId::new(2)].start_offset.get(), 30);
    assert_eq!(after_strum[&NoteId::new(3)].start_offset.get(), 60);
    assert!(
        after_strum[&NoteId::new(3)].velocity.get() < after_strum[&NoteId::new(1)].velocity.get()
    );
    bus.undo().expect("undo strum");
    assert_eq!(bus.snapshot().tracks[&t1].clips[&c1].notes, before_strum);

    let mut sel = BTreeSet::new();
    sel.insert(NoteId::new(1));
    sel.insert(NoteId::new(4));
    commit_compose_transpose(
        &mut bus,
        &registry,
        t1,
        c1,
        &sel,
        TransposeMode::ScaleDegrees {
            spec: ScaleSpec::new(0, ComposeScaleKind::Major),
            degrees: 2,
        },
    )
    .expect("transpose")
    .expect("committed");
    let after_trans = bus.snapshot().tracks[&t1].clips[&c1].notes.clone();
    assert_eq!(after_trans[&NoteId::new(1)].pitch.get(), 64);
    assert_eq!(after_trans[&NoteId::new(2)].pitch.get(), 64);
    assert_eq!(after_trans[&NoteId::new(4)].pitch.get(), 76);
    bus.undo().expect("undo transpose");
    assert_eq!(bus.snapshot().tracks[&t1].clips[&c1].notes, before_strum);

    commit_compose_invert(
        &mut bus,
        &registry,
        t1,
        c1,
        &empty_sel,
        InvertConfig {
            pivot: InvertPivotMode::SelectionCenter,
            snap_to_scale: Some(ScaleSpec::new(0, ComposeScaleKind::Major)),
        },
    )
    .expect("invert")
    .expect("committed");
    let after_invert = bus.snapshot().tracks[&t1].clips[&c1].notes.clone();
    assert_eq!(after_invert[&NoteId::new(1)].pitch.get(), 72);
    assert_eq!(after_invert[&NoteId::new(4)].pitch.get(), 60);
    bus.undo().expect("undo invert");
    assert_eq!(bus.snapshot().tracks[&t1].clips[&c1].notes, before_strum);
}

#[test]
fn transpose_and_invert_clamp_extreme_midi_boundaries() {
    let notes = vec![
        make_note(1, 0, PPQ, 2, 100),
        make_note(2, PPQ, PPQ, 126, 100),
    ];
    let (project, t1, c1, _, _) = make_two_track_project(notes, Vec::new(), PPQ * 4);
    let registry = DspNodeRegistry::new();
    let mut bus = TransactionBus::new(project, HistoryConfig::new(16).expect("hist"), &registry)
        .expect("bus");
    let empty = BTreeSet::new();

    commit_compose_transpose(
        &mut bus,
        &registry,
        t1,
        c1,
        &empty,
        TransposeMode::Octaves(2),
    )
    .expect("up");
    assert_eq!(
        bus.snapshot().tracks[&t1].clips[&c1].notes[&NoteId::new(2)]
            .pitch
            .get(),
        127
    );

    commit_compose_transpose(
        &mut bus,
        &registry,
        t1,
        c1,
        &empty,
        TransposeMode::Octaves(-12),
    )
    .expect("down");
    assert_eq!(
        bus.snapshot().tracks[&t1].clips[&c1].notes[&NoteId::new(1)]
            .pitch
            .get(),
        0
    );
}

#[test]
fn compose_canvas_respects_frame_primitive_budget_and_copy_is_clean() {
    let (project, t1, c1, _, _) = make_two_track_project(
        vec![make_note(1, 0, PPQ, 60, 100)],
        vec![make_note(2, 0, PPQ, 64, 90)],
        PPQ * 4,
    );
    let mut state = PianoRollComposeState::default();
    let view_state = PianoRollViewState::default();
    let cmds = build_piano_roll_compose_canvas_commands(
        &state,
        &ComposeCanvasProps {
            project: &project,
            active_track_id: Some(t1),
            active_clip: project.tracks[&t1].clips.get(&c1),
            view_state: &view_state,
            playhead_tick: PPQ / 2,
            time_sig_numerator: 4,
            canvas_size: Vec2::new(960.0, 320.0),
            theme: ThemeKind::Dark,
        },
    );
    assert!(!cmds.is_empty());
    assert!(cmds.len() <= MAX_FRAME_PRIMITIVES_BUDGET);

    let registry = DspNodeRegistry::new();
    let mut bus = TransactionBus::new(project, HistoryConfig::new(16).expect("hist"), &registry)
        .expect("bus");
    let sel = BTreeSet::new();
    let fold_out = state
        .apply_action(
            &PianoRollComposeAction::ToggleFoldToScale,
            &mut bus,
            &registry,
            t1,
            c1,
            &sel,
        )
        .expect("toggle fold");
    assert!(fold_out.state_changed);
    assert!(state.scale_fold.fold_enabled);

    for entry in UI_COPY_CATALOG {
        assert!(!entry.trim().is_empty());
        assert!(!entry.contains("ADR"));
        assert!(!entry.contains("Issue"));
        assert!(!entry.contains("unbound-ui"));
        assert!(!entry.contains("Vulkan"));
    }
}

#[test]
fn piano_roll_and_compose_support_four_distinct_themes_within_budget() {
    use crate::views::piano_roll::build_piano_roll_draw_commands_for_theme;
    use crate::views::piano_roll_compose::build_piano_roll_compose_canvas_commands_for_theme;
    use crate::views::studio_theme::ssot::DawThemeId;

    let (project, t1, c1, _, _) = make_two_track_project(
        vec![make_note(1, 0, PPQ, 60, 100)],
        vec![make_note(2, 0, PPQ, 64, 90)],
        PPQ * 4,
    );
    let state = PianoRollComposeState::default();
    let view_state = PianoRollViewState::default();
    let active_clip = project.tracks.get(&t1).and_then(|t| t.clips.get(&c1));

    let mut pr_sets: Vec<Vec<unbound_ui::widgets::Draw2dCommand>> = Vec::new();
    let mut compose_sets: Vec<Vec<unbound_ui::widgets::Draw2dCommand>> = Vec::new();

    for theme_id in DawThemeId::ALL {
        let pr_cmds = build_piano_roll_draw_commands_for_theme(
            active_clip,
            &view_state,
            PPQ / 2,
            4,
            960.0,
            320.0,
            None,
            theme_id,
        );
        assert!(!pr_cmds.is_empty());
        assert!(pr_cmds.len() <= MAX_FRAME_PRIMITIVES_BUDGET);
        pr_sets.push(pr_cmds);

        let compose_cmds = build_piano_roll_compose_canvas_commands_for_theme(
            &state,
            &ComposeCanvasProps {
                project: &project,
                active_track_id: Some(t1),
                active_clip,
                view_state: &view_state,
                playhead_tick: PPQ / 2,
                time_sig_numerator: 4,
                canvas_size: Vec2::new(960.0, 320.0),
                theme: theme_id.theme_kind(),
            },
            theme_id,
        );
        assert!(!compose_cmds.is_empty());
        assert!(compose_cmds.len() <= MAX_FRAME_PRIMITIVES_BUDGET);
        compose_sets.push(compose_cmds);
    }

    for i in 0..DawThemeId::ALL.len() {
        for j in (i + 1)..DawThemeId::ALL.len() {
            assert_ne!(pr_sets[i], pr_sets[j]);
            assert_ne!(compose_sets[i], compose_sets[j]);
        }
    }
}

#[test]
fn piano_roll_compose_layers_respect_budget_across_four_themes() {
    use crate::views::piano_roll_compose::{
        push_cross_track_ghost_draw_commands_for_theme,
        push_scale_highlight_and_fold_commands_for_theme,
    };
    use crate::views::studio_theme::ssot::DawThemeId;

    let (project, t1, c1, _, _) = make_two_track_project(
        vec![make_note(1, 0, PPQ, 60, 100)],
        vec![make_note(2, 0, PPQ, 64, 90)],
        PPQ * 4,
    );
    let Some(clip1) = project.tracks.get(&t1).and_then(|t| t.clips.get(&c1)) else {
        return;
    };
    let map = ScaleFoldMap::unfolded(ScaleSpec::default());
    let view_state = PianoRollViewState::default();
    let mut ghost_cfg = GhostNotesConfig::default();
    ghost_cfg.set_all_tracks(true);
    let ghosts = collect_cross_track_ghost_notes(&project, t1, clip1, &ghost_cfg, 0, PPQ * 4);
    let mut prev_scale = Vec::new();
    let mut prev_ghost = Vec::new();

    for theme_id in DawThemeId::ALL {
        let mut scale_cmds = Vec::new();
        let scale_budget = 64;
        let _ = push_scale_highlight_and_fold_commands_for_theme(
            &mut scale_cmds,
            &map,
            ScaleFoldConfig::default(),
            crate::views::piano_roll_compose::ScaleOverlayGeometry {
                canvas_width: 900.0,
                key_width: 52.0,
                grid_height: 300.0,
                row_height_px: 14.0,
                scroll_top_row: 50,
                is_dark: theme_id.is_dark(),
            },
            theme_id,
            scale_budget,
        );
        assert!(scale_cmds.len() <= scale_budget);
        if !prev_scale.is_empty() {
            assert_ne!(scale_cmds, prev_scale);
        }
        prev_scale = scale_cmds;

        let mut ghost_cmds = Vec::new();
        let ghost_budget = 32;
        let _ = push_cross_track_ghost_draw_commands_for_theme(
            &mut ghost_cmds,
            &ghosts,
            &map,
            &view_state,
            GhostOverlayGeometry {
                grid_x: 52.0,
                canvas_width: 900.0,
                grid_height: 300.0,
                row_height_px: 14.0,
                scroll_top_row: 50,
                is_dark: theme_id.is_dark(),
            },
            &ghost_cfg,
            theme_id,
            ghost_budget,
        );
        assert!(ghost_cmds.len() <= ghost_budget);
        if !prev_ghost.is_empty() {
            assert_ne!(ghost_cmds, prev_ghost);
        }
        prev_ghost = ghost_cmds;
    }
}
