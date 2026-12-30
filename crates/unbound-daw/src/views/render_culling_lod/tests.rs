use std::time::Instant;

use unbound_daw_core::PPQ;
use unbound_ui::math::Rect;
use unbound_ui::theme::Token;
use unbound_ui::widgets::{Draw2dColor, Draw2dCommand};

use crate::views::render_culling_lod::{
    AutomationDecimationConfig, AutomationDecimator, AutomationPointInput,
    DEFAULT_RENDER_FRAME_SOFT_BUDGET, PianoRollLodCluster, PianoRollNoteInput,
    PianoRollProtectedOverlays, RENDER_FRAME_ALERT_THRESHOLD, SpatialTickIndex, TimelineClipInput,
    TimelineClipKind, TimelineClipNoteSummary, TimelineLodPlan, TimelineProtectedOverlays,
    TimelineTrackInput, ViewportBounds, WaterfallBandLod, WaterfallHoverReadout,
    WaterfallLodConfig,
};

fn assert_all_commands_use_semantic_tokens(cmds: &[Draw2dCommand]) {
    for cmd in cmds {
        match cmd {
            Draw2dCommand::Rect { fill, stroke, .. }
            | Draw2dCommand::RoundedRect { fill, stroke, .. }
            | Draw2dCommand::Circle { fill, stroke, .. } => {
                assert!(matches!(fill, Draw2dColor::Token(_)));
                assert!(matches!(stroke, Draw2dColor::Token(_)));
            }
            Draw2dCommand::Line { color, .. } | Draw2dCommand::Polyline { color, .. } => {
                assert!(matches!(color, Draw2dColor::Token(_)));
            }
            Draw2dCommand::Text { color, .. } => {
                assert!(matches!(color, Draw2dColor::Token(_)));
            }
            _ => {}
        }
    }
}

fn build_64_track_fixture() -> (Vec<TimelineTrackInput>, SpatialTickIndex<TimelineClipInput>) {
    let mut tracks = Vec::with_capacity(64);
    let mut clips = Vec::with_capacity(64 * 16);
    let mut clip_id = 1_u64;
    let bar_ticks = PPQ * 4;

    for track_idx in 0..64 {
        tracks.push(TimelineTrackInput {
            track_index: track_idx,
            color_index: (track_idx % 12) as u8,
            top_y: track_idx as f32 * 52.0,
            height_px: 52.0,
            muted: false,
        });
        for slot in 0..16 {
            let start_tick = (slot as u64) * bar_ticks * 4;
            let end_tick = start_tick + bar_ticks * 3;
            let is_audio = (track_idx + slot) % 2 == 0;
            let waveform_peaks = if is_audio {
                (0..64)
                    .map(|i| ((i as f32 * 0.25).sin().abs() * 0.9).clamp(0.05, 1.0))
                    .collect()
            } else {
                Vec::new()
            };
            let midi_notes = if is_audio {
                Vec::new()
            } else {
                (0..32)
                    .map(|n| {
                        let ns = start_tick + (n as u64) * (PPQ / 2);
                        TimelineClipNoteSummary {
                            start_tick: ns,
                            end_tick: ns + (PPQ / 4),
                            pitch: (36 + (n % 48)) as u8,
                        }
                    })
                    .collect()
            };
            clips.push((
                start_tick,
                end_tick,
                TimelineClipInput {
                    clip_id,
                    track_index: track_idx,
                    start_tick,
                    end_tick,
                    kind: if is_audio {
                        TimelineClipKind::Audio
                    } else {
                        TimelineClipKind::Midi
                    },
                    color_index: (track_idx % 12) as u8,
                    selected: clip_id == 1,
                    waveform_peaks,
                    midi_notes,
                },
            ));
            clip_id += 1;
        }
    }

    (tracks, SpatialTickIndex::from_iter(clips))
}

fn build_10000_note_fixture() -> SpatialTickIndex<PianoRollNoteInput> {
    let mut notes = Vec::with_capacity(10_000);
    for idx in 0..10_000_u64 {
        let start_tick = idx * 18;
        let end_tick = start_tick + 120;
        let pitch = (24 + (idx % 72)) as u8;
        let velocity = (40 + ((idx * 7) % 87)) as u8;
        notes.push((
            start_tick,
            end_tick,
            PianoRollNoteInput {
                note_id: idx + 1,
                start_tick,
                end_tick,
                pitch,
                velocity,
                selected: idx % 500 == 0,
            },
        ));
    }
    SpatialTickIndex::from_iter(notes)
}

#[test]
fn extreme_64_tracks_and_10000_notes_budget_and_spatial_query_latency() {
    let (tracks, clip_index) = build_64_track_fixture();
    let note_index = build_10000_note_fixture();

    let timeline_viewport = ViewportBounds::new(0, 1920.0, 1080.0, 0.0, 0.01);
    let piano_viewport = ViewportBounds::new(0, 1920.0, 480.0, 0.0, 0.01).with_pitch_range(24, 96);

    let timeline_overlays = TimelineProtectedOverlays {
        playhead_tick: Some(96_000),
        selection_ticks: Some((19_200, 76_800)),
        drag_ghost_rects: vec![Rect::new(240.0, 60.0, 120.0, 44.0)],
    };
    let piano_overlays = PianoRollProtectedOverlays {
        playhead_tick: Some(96_000),
        selection_rect: Some(Rect::new(120.0, 40.0, 260.0, 140.0)),
        drag_ghost_rects: vec![Rect::new(400.0, 90.0, 48.0, 12.0)],
    };

    let iterations = 20_u32;
    let mut scratch_clips = Vec::with_capacity(1_024);
    let mut scratch_notes = Vec::with_capacity(10_000);
    let query_start = Instant::now();
    for _ in 0..iterations {
        clip_index.query_range_into(
            timeline_viewport.start_tick,
            timeline_viewport.end_tick,
            &mut scratch_clips,
        );
        note_index.query_range_into(
            piano_viewport.start_tick,
            piano_viewport.end_tick,
            &mut scratch_notes,
        );
    }
    let avg_query_us = query_start.elapsed().as_secs_f64() * 1_000_000.0 / f64::from(iterations);
    assert!(
        avg_query_us < 500.0,
        "spatial index query exceeded 0.5 ms: {avg_query_us:.2} us"
    );
    assert_eq!(scratch_notes.len(), 10_000);

    let plan = TimelineLodPlan::compute(&timeline_viewport, 4, tracks.len(), 960);
    let timeline_out =
        plan.build_draw_commands(&timeline_viewport, &tracks, &clip_index, &timeline_overlays);

    let piano_cluster = PianoRollLodCluster::new(760);
    let piano_out =
        piano_cluster.build_draw_commands(&piano_viewport, &note_index, &piano_overlays);

    let combined_primitives = timeline_out.commands.len() + piano_out.commands.len();
    assert!(
        combined_primitives <= DEFAULT_RENDER_FRAME_SOFT_BUDGET,
        "combined primitives {combined_primitives} exceeded soft budget {DEFAULT_RENDER_FRAME_SOFT_BUDGET}"
    );
    assert!(combined_primitives < RENDER_FRAME_ALERT_THRESHOLD);
    assert!(piano_out.metrics.clustered_mode);

    let last_col = piano_out.columns.last();
    assert!(last_col.is_some());
    if let Some(col) = last_col {
        assert!(
            col.max_end_tick >= 160_000,
            "trailing notes were truncated; max_end_tick={}",
            col.max_end_tick
        );
    }

    assert_all_commands_use_semantic_tokens(&timeline_out.commands);
    assert_all_commands_use_semantic_tokens(&piano_out.commands);
}

#[test]
fn protected_overlays_never_truncated_under_extreme_budget_pressure() {
    let (tracks, clip_index) = build_64_track_fixture();
    let note_index = build_10000_note_fixture();

    let timeline_viewport = ViewportBounds::new(0, 1920.0, 1080.0, 0.0, 0.01);
    let timeline_overlays = TimelineProtectedOverlays {
        playhead_tick: Some(48_000),
        selection_ticks: Some((12_000, 36_000)),
        drag_ghost_rects: vec![
            Rect::new(100.0, 80.0, 90.0, 40.0),
            Rect::new(220.0, 140.0, 90.0, 40.0),
        ],
    };

    for tight_budget in [16_usize, 32, 128, 960] {
        let plan = TimelineLodPlan::compute(&timeline_viewport, 4, tracks.len(), tight_budget);
        let out =
            plan.build_draw_commands(&timeline_viewport, &tracks, &clip_index, &timeline_overlays);
        assert_eq!(
            out.metrics.protected_commands,
            timeline_overlays.required_primitive_slots()
        );
        assert!(
            out.commands.len() <= tight_budget.max(timeline_overlays.required_primitive_slots())
        );
        let has_playhead = out.commands.iter().any(|cmd| {
            matches!(
                cmd,
                Draw2dCommand::Line {
                    color: Draw2dColor::Token(Token::WARNING),
                    ..
                }
            )
        });
        let has_selection = out.commands.iter().any(|cmd| {
            matches!(
                cmd,
                Draw2dCommand::Rect {
                    fill: Draw2dColor::Token(Token::SELECTION),
                    ..
                }
            )
        });
        let ghost_count = out
            .commands
            .iter()
            .filter(|cmd| {
                matches!(
                    cmd,
                    Draw2dCommand::RoundedRect {
                        fill: Draw2dColor::Token(Token::ACCENT_SOFT),
                        stroke: Draw2dColor::Token(Token::ACCENT),
                        ..
                    }
                )
            })
            .count();
        assert!(has_playhead);
        assert!(has_selection);
        assert_eq!(ghost_count, 2);
    }

    let piano_viewport = ViewportBounds::new(0, 1920.0, 480.0, 0.0, 0.01).with_pitch_range(24, 96);
    let piano_overlays = PianoRollProtectedOverlays {
        playhead_tick: Some(50_000),
        selection_rect: Some(Rect::new(40.0, 30.0, 200.0, 120.0)),
        drag_ghost_rects: vec![Rect::new(300.0, 100.0, 36.0, 10.0)],
    };
    for tight_budget in [16_usize, 32, 128, 760] {
        let cluster = PianoRollLodCluster::new(tight_budget);
        let out = cluster.build_draw_commands(&piano_viewport, &note_index, &piano_overlays);
        assert_eq!(
            out.metrics.protected_commands,
            piano_overlays.required_primitive_slots()
        );
        assert!(out.commands.len() <= tight_budget.max(piano_overlays.required_primitive_slots()));
        let has_playhead = out.commands.iter().any(|cmd| {
            matches!(
                cmd,
                Draw2dCommand::Line {
                    color: Draw2dColor::Token(Token::WARNING),
                    ..
                }
            )
        });
        let has_selection = out.commands.iter().any(|cmd| {
            matches!(
                cmd,
                Draw2dCommand::Rect {
                    fill: Draw2dColor::Token(Token::SELECTION),
                    ..
                }
            )
        });
        let has_ghost = out.commands.iter().any(|cmd| {
            matches!(
                cmd,
                Draw2dCommand::RoundedRect {
                    fill: Draw2dColor::Token(Token::ACCENT_SOFT),
                    stroke: Draw2dColor::Token(Token::ACCENT),
                    ..
                }
            )
        });
        assert!(has_playhead);
        assert!(has_selection);
        assert!(has_ghost);
    }
}

#[test]
fn automation_2000_dense_points_decimation_fidelity_and_reduction() {
    let mut points = Vec::with_capacity(2_000);
    for i in 0..2_000_u64 {
        let t = i as f32 / 1_999.0;
        let smooth = 0.5 + 0.35 * (t * std::f32::consts::TAU * 3.0).sin();
        let ramp = if i > 1_200 && i < 1_400 {
            0.15 * ((i - 1_200) as f32 / 200.0)
        } else {
            0.0
        };
        points.push(AutomationPointInput {
            tick: i * 10,
            value: (smooth + ramp).clamp(0.0, 1.0),
        });
    }

    let viewport = ViewportBounds::new(0, 1_200.0, 120.0, 0.0, 0.06);
    let solid_cfg = AutomationDecimationConfig {
        tolerance_px: 0.75,
        lane_top_y: 10.0,
        lane_height_px: 100.0,
        dashed: false,
        ..AutomationDecimationConfig::default()
    };
    let solid_res = AutomationDecimator::decimate_sorted(&points, &viewport, &solid_cfg);
    assert_eq!(solid_res.visible_input_count, 2_000);
    assert!(
        solid_res.max_deviation_px <= 1.0,
        "max deviation {:.3} px exceeded 1.0 px",
        solid_res.max_deviation_px
    );
    assert!(
        solid_res.point_reduction_ratio() >= 0.80,
        "point reduction {:.3} below 80%",
        solid_res.point_reduction_ratio()
    );
    assert!(
        solid_res.primitive_reduction_ratio() >= 0.80,
        "primitive reduction {:.3} below 80%",
        solid_res.primitive_reduction_ratio()
    );
    assert_all_commands_use_semantic_tokens(&solid_res.commands);

    let dashed_cfg = AutomationDecimationConfig {
        dashed: true,
        ..solid_cfg
    };
    let dashed_res = AutomationDecimator::decimate_sorted(&points, &viewport, &dashed_cfg);
    assert!(dashed_res.max_deviation_px <= 1.0);
    assert!(dashed_res.primitive_reduction_ratio() >= 0.80);
    assert_all_commands_use_semantic_tokens(&dashed_res.commands);
}

#[test]
fn waterfall_band_lod_protects_hover_readout_and_main_spectrum() {
    let history_rows: Vec<Vec<f32>> = (0..64)
        .map(|row| {
            (0..512)
                .map(|bin| -80.0 + ((row + bin) % 64) as f32)
                .collect()
        })
        .collect();
    let live_spectrum: Vec<f32> = (0..512)
        .map(|bin| -72.0 + ((bin as f32 * 0.05).sin().abs() * 60.0))
        .collect();
    let peak_hold: Vec<f32> = live_spectrum.iter().map(|v| (v + 4.0).min(0.0)).collect();
    let hover = WaterfallHoverReadout {
        norm_x: 0.42,
        norm_y: 0.35,
        label: "1.24 kHz | -18.4 dB".to_string(),
    };
    let plot_rect = Rect::new(8.0, 8.0, 640.0, 220.0);
    let cfg = WaterfallLodConfig {
        target_bands: 24,
        max_history_rows: 16,
        primitive_budget: 96,
        ..WaterfallLodConfig::default()
    };

    let out = WaterfallBandLod::build_draw_commands(
        plot_rect,
        &history_rows,
        &live_spectrum,
        Some(&peak_hold),
        Some(&hover),
        &cfg,
    );

    assert!(out.commands.len() <= cfg.primitive_budget);
    assert_eq!(out.metrics.protected_commands, 7);
    let polyline_count = out
        .commands
        .iter()
        .filter(|cmd| matches!(cmd, Draw2dCommand::Polyline { .. }))
        .count();
    let has_hover_text = out.commands.iter().any(|cmd| match cmd {
        Draw2dCommand::Text { text, .. } => *text == hover.label,
        _ => false,
    });
    assert_eq!(polyline_count, 2);
    assert!(has_hover_text);
    assert_all_commands_use_semantic_tokens(&out.commands);
}

#[test]
fn spatial_tick_index_matches_exhaustive_linear_scan() {
    let mut items = Vec::with_capacity(256);
    for i in 0..256_u64 {
        let start = (i * 37) % 1_000;
        let len = if i % 17 == 0 { 600 } else { (i * 13) % 90 };
        items.push((start, start + len, i));
    }
    let index = SpatialTickIndex::from_iter(items.clone());

    for (q_start, q_end) in [(0, 0), (150, 320), (500, 500), (850, 1_500), (2_000, 2_500)] {
        let mut expected: Vec<u64> = items
            .iter()
            .filter(|(s, e, _)| *s <= q_end && *e >= q_start)
            .map(|(_, _, id)| *id)
            .collect();
        expected.sort_unstable();

        let mut actual: Vec<u64> = index
            .query_range(q_start, q_end)
            .into_iter()
            .map(|span| span.payload)
            .collect();
        actual.sort_unstable();

        assert_eq!(actual, expected);
        assert_eq!(index.count_range(q_start, q_end), expected.len());
    }
}
