pub mod collision;
pub mod gourlay;
pub mod input_contract;
pub mod ir;
pub mod lyric_chord;
pub mod metrics;
pub mod paginator;
pub mod stem_beam;

#[cfg(test)]
mod tests;

pub use input_contract::{
    AccidentalKind, ArticulationKind, BarlineStyle, ChordSymbolEvent, ClefKind, ClefPolicy,
    DurationKind, DynamicMarking, KeySignature, LayoutConfig, LayoutMode, LyricSyllable, ModeKind,
    NotationDocument, NotationEvent, NotationEventKind, NotationLayoutError, NotationMeasure,
    PartId, PitchLetter, ScorePart, SpelledPitch, Tick, TimeSignatureSpec, TupletGroup, VoiceLane,
};
pub use ir::{
    EngravedMeasure, EngravedPage, EngravedScore, EngravedSystem, HitTarget, HitTargetKind,
    LayoutRect, PlacedAccidental, PlacedBeam, PlacedChordSymbol, PlacedDot, PlacedDynamic,
    PlacedLedgerLine, PlacedLyric, PlacedNotehead, PlacedRest, PlacedStem, PlacedTie,
    StaffLineGroup, StemDirection,
};
pub use metrics::{MM_PER_STAFF_SPACE, STAFF_SPACE};

use collision::{
    AccidentalRequest, RawChordNote, build_notehead_rect, displace_second_intervals,
    generate_dots_for_notehead, generate_ledger_lines, pack_accidentals,
    resolve_all_accidental_overlaps, resolve_cross_voice_collisions,
    resolve_global_notehead_overlaps, resolve_intra_voice_notehead_overlaps,
};
use gourlay::{compute_measure_spacing, scale_measure_columns};
use lyric_chord::{place_chords_for_system, place_lyrics_for_system};
use metrics::{
    CLEF_WIDTH, KEY_SIG_STEP_WIDTH, REST_HEIGHT, REST_WIDTH, STAFF_HEIGHT, TIME_SIG_WIDTH,
    pitch_to_staff_y, resolve_staff_for_pitch, staff_defs_for_policy,
};
use paginator::break_measures_into_systems;
use std::collections::{BTreeMap, BTreeSet};
use stem_beam::{
    BeamContext, EventStemAnchor, build_event_stem_anchor, determine_stem_direction,
    generate_stems_and_beams,
};

fn compute_prefix_width(key_fifths: i8, show_time_sig: bool) -> f32 {
    CLEF_WIDTH
        + f32::from(key_fifths.unsigned_abs()) * KEY_SIG_STEP_WIDTH
        + if show_time_sig { TIME_SIG_WIDTH } else { 0.8 }
}

pub fn layout_score(doc: &NotationDocument) -> Result<EngravedScore, NotationLayoutError> {
    layout_score_with_config(doc, &LayoutConfig::default_page())
}

pub fn layout_score_with_config(
    doc: &NotationDocument,
    config: &LayoutConfig,
) -> Result<EngravedScore, NotationLayoutError> {
    if doc.parts.is_empty() {
        return Err(NotationLayoutError::EmptyDocument);
    }
    if doc.ppq == 0 {
        return Err(NotationLayoutError::InvalidPpq);
    }
    if !config.page_width_sp.is_finite()
        || !config.page_height_sp.is_finite()
        || config.page_width_sp <= 0.0
        || config.page_height_sp <= 0.0
    {
        return Err(NotationLayoutError::InvalidConfig {
            reason: "page dimensions must be positive finite values".to_string(),
        });
    }

    let mut bar_index_set: BTreeSet<u32> = BTreeSet::new();
    for part in doc.parts.values() {
        for m in &part.measures {
            bar_index_set.insert(m.bar_index);
        }
    }
    let bar_indices: Vec<u32> = bar_index_set.into_iter().collect();
    if bar_indices.is_empty() {
        return Ok(EngravedScore {
            pages: vec![EngravedPage {
                page_index: 0,
                width: config.page_width_sp,
                height: config.page_height_sp,
                system_indices: Vec::new(),
            }],
            systems: Vec::new(),
            measure_rects: BTreeMap::new(),
            hit_targets: Vec::new(),
        });
    }

    let spacing_metrics: Vec<_> = bar_indices
        .iter()
        .map(|&bar| compute_measure_spacing(doc, bar, config))
        .collect();

    let first_part = doc.parts.values().next();
    let prefix_widths: Vec<f32> = bar_indices
        .iter()
        .enumerate()
        .map(|(idx, &bar)| {
            let measure = first_part.and_then(|p| p.measures.iter().find(|m| m.bar_index == bar));
            let key_fifths = measure.map_or(0, |m| m.key_signature.fifths);
            compute_prefix_width(key_fifths, idx == 0)
        })
        .collect();

    let system_plans = break_measures_into_systems(&spacing_metrics, &prefix_widths, config);

    let mut total_staves_per_system = 0_usize;
    let mut part_staff_offsets: BTreeMap<PartId, usize> = BTreeMap::new();
    for part in doc.parts.values() {
        part_staff_offsets.insert(part.id, total_staves_per_system);
        total_staves_per_system += staff_defs_for_policy(part.clef_policy).len();
    }
    let staff_stack_height = if total_staves_per_system == 0 {
        STAFF_HEIGHT
    } else {
        (total_staves_per_system - 1) as f32 * config.staff_distance_sp + STAFF_HEIGHT
    };

    let system_height = staff_stack_height + 10.0;
    let usable_height = config.usable_height_sp();

    let mut pages = Vec::new();
    let mut systems = Vec::with_capacity(system_plans.len());
    let mut measure_rects: BTreeMap<u32, LayoutRect> = BTreeMap::new();
    let mut hit_targets: Vec<HitTarget> = Vec::new();

    let mut current_page_index = 0_usize;
    let mut cursor_y = config.margin_top_sp + 4.0;
    let mut current_page_systems = Vec::new();

    for plan in &system_plans {
        if config.mode == LayoutMode::Page
            && !current_page_systems.is_empty()
            && cursor_y + system_height > config.margin_top_sp + usable_height
        {
            pages.push(EngravedPage {
                page_index: current_page_index,
                width: config.page_width_sp,
                height: config.page_height_sp,
                system_indices: current_page_systems,
            });
            current_page_systems = Vec::new();
            current_page_index += 1;
            cursor_y = config.margin_top_sp + 4.0;
        }

        let sys_x = config.margin_left_sp
            + if plan.system_index == 0 {
                config.first_system_indent_sp
            } else {
                0.0
            };
        let sys_top_staff_y = cursor_y;
        let sys_bar_indices: Vec<u32> =
            bar_indices[plan.measure_range.0..plan.measure_range.1].to_vec();

        let mut staff_lines = Vec::new();
        for part in doc.parts.values() {
            let base_slot = part_staff_offsets.get(&part.id).copied().unwrap_or(0);
            let first_bar = sys_bar_indices.first().copied().unwrap_or(0);
            let first_m = part.measures.iter().find(|m| m.bar_index == first_bar);
            let key_fifths = first_m.map_or(0, |m| m.key_signature.fifths);
            let time_sig = first_m.map_or(
                TimeSignatureSpec {
                    numerator: 4,
                    denominator: 4,
                },
                |m| m.time_signature,
            );
            for (staff_idx, clef) in staff_defs_for_policy(part.clef_policy) {
                let top_y = sys_top_staff_y
                    + (base_slot + usize::from(staff_idx)) as f32 * config.staff_distance_sp;
                staff_lines.push(StaffLineGroup {
                    part_id: part.id,
                    staff_index: staff_idx,
                    top_y,
                    x_start: sys_x,
                    x_end: sys_x + plan.justified_width,
                    line_spacing: STAFF_SPACE,
                    clef,
                    key_fifths,
                    time_signature: time_sig,
                    show_clef: true,
                    show_key_signature: true,
                    show_time_signature: plan.system_index == 0,
                });
            }
        }

        let mut engraved_measures = Vec::new();
        let mut system_lyric_anchors: Vec<(&LyricSyllable, f32)> = Vec::new();
        let mut system_chord_anchors: Vec<(&ChordSymbolEvent, f32)> = Vec::new();
        let mut highest_sys_y = sys_top_staff_y;
        let mut lowest_sys_y = sys_top_staff_y + staff_stack_height;

        let mut measure_x = sys_x + plan.prefix_width;
        for (local_idx, &bar_index) in sys_bar_indices.iter().enumerate() {
            let global_idx = plan.measure_range.0 + local_idx;
            let bar_width = plan.measure_widths[local_idx];
            let barline_left_x = measure_x;
            let barline_right_x = measure_x + bar_width;
            let metrics = &spacing_metrics[global_idx];
            let col_xs = scale_measure_columns(metrics, bar_width);

            let bar_rect = LayoutRect::new(
                barline_left_x,
                sys_top_staff_y,
                bar_width,
                staff_stack_height,
            );
            measure_rects.insert(bar_index, bar_rect);
            hit_targets.push(HitTarget {
                target_id: u64::from(bar_index),
                kind: HitTargetKind::Measure,
                part_id: 0,
                bar_index,
                page_index: current_page_index,
                system_index: plan.system_index,
                rect: bar_rect,
            });

            for chord in doc.chord_symbols.values() {
                if chord.bar_index != bar_index {
                    continue;
                }
                let anchor_x = metrics
                    .column_index_by_tick
                    .get(&chord.onset_ticks)
                    .and_then(|&ci| col_xs.get(ci).copied())
                    .map_or(barline_left_x + 1.5, |off| barline_left_x + off);
                system_chord_anchors.push((chord, anchor_x));
            }

            for part in doc.parts.values() {
                let Some(measure) = part.measures.iter().find(|m| m.bar_index == bar_index) else {
                    continue;
                };
                let base_slot = part_staff_offsets.get(&part.id).copied().unwrap_or(0);
                let has_multi_voices = measure.voices.len() > 1;

                let mut noteheads = Vec::new();
                let mut accidental_requests = Vec::new();
                let mut stems = Vec::new();
                let mut beams = Vec::new();
                let mut dots = Vec::new();
                let mut ledger_lines = Vec::new();
                let mut rests = Vec::new();
                let mut ties = Vec::new();
                let mut dynamics = Vec::new();

                let mut voice_stem_anchors: BTreeMap<(u8, VoiceLane), Vec<EventStemAnchor>> =
                    BTreeMap::new();
                let mut note_x_by_part_voice_tick: BTreeMap<(VoiceLane, u64), f32> =
                    BTreeMap::new();

                for (&voice, events) in &measure.voices {
                    for event in events {
                        let col_idx = metrics
                            .column_index_by_tick
                            .get(&event.onset_ticks)
                            .copied()
                            .unwrap_or(0);
                        let col_x_off = col_xs.get(col_idx).copied().unwrap_or(1.5);
                        let event_x = barline_left_x + col_x_off;
                        note_x_by_part_voice_tick.insert((voice, event.onset_ticks), event_x);

                        if let Some(marking) = event.dynamic {
                            let dyn_y = sys_top_staff_y
                                + (base_slot as f32) * config.staff_distance_sp
                                + STAFF_HEIGHT
                                + 1.8;
                            let dyn_rect = LayoutRect::new(event_x - 1.0, dyn_y - 0.8, 2.0, 1.4);
                            lowest_sys_y = lowest_sys_y.max(dyn_rect.bottom());
                            dynamics.push(PlacedDynamic {
                                event_id: event.id,
                                part_id: part.id,
                                staff_index: 0,
                                bar_index,
                                marking,
                                x: event_x,
                                y: dyn_y,
                                rect: dyn_rect,
                            });
                        }

                        match &event.kind {
                            NotationEventKind::Rest => {
                                let staff_top_y =
                                    sys_top_staff_y + base_slot as f32 * config.staff_distance_sp;
                                let rect = LayoutRect::new(
                                    event_x - REST_WIDTH * 0.5,
                                    staff_top_y + 1.0,
                                    REST_WIDTH,
                                    REST_HEIGHT,
                                );
                                hit_targets.push(HitTarget {
                                    target_id: event.id,
                                    kind: HitTargetKind::Rest,
                                    part_id: part.id,
                                    bar_index,
                                    page_index: current_page_index,
                                    system_index: plan.system_index,
                                    rect,
                                });
                                rests.push(PlacedRest {
                                    event_id: event.id,
                                    part_id: part.id,
                                    staff_index: 0,
                                    voice,
                                    bar_index,
                                    duration_kind: event.duration_kind,
                                    dots: event.dots,
                                    rect,
                                });
                            }
                            NotationEventKind::Note { note_id, pitch } => {
                                let (staff_idx, clef) =
                                    resolve_staff_for_pitch(*pitch, part.clef_policy);
                                let staff_top_y = sys_top_staff_y
                                    + (base_slot + usize::from(staff_idx)) as f32
                                        * config.staff_distance_sp;
                                let local_y = pitch_to_staff_y(*pitch, clef);
                                let world_y = staff_top_y + local_y;
                                let direction =
                                    determine_stem_direction(&[local_y], voice, has_multi_voices);
                                let rect =
                                    build_notehead_rect(event_x, world_y, event.duration_kind);
                                highest_sys_y = highest_sys_y.min(rect.y);
                                lowest_sys_y = lowest_sys_y.max(rect.bottom());

                                if let Some(acc) = pitch.accidental {
                                    accidental_requests.push(AccidentalRequest {
                                        note_id: *note_id,
                                        part_id: part.id,
                                        staff_index: staff_idx,
                                        voice,
                                        bar_index,
                                        kind: acc,
                                        note_x: event_x,
                                        note_y: world_y,
                                        note_left_edge: rect.x,
                                    });
                                }

                                let ledgers = generate_ledger_lines(
                                    part.id,
                                    staff_idx,
                                    bar_index,
                                    staff_top_y,
                                    event_x,
                                    local_y,
                                );
                                for ll in &ledgers {
                                    highest_sys_y = highest_sys_y.min(ll.y);
                                    lowest_sys_y = lowest_sys_y.max(ll.y);
                                }
                                ledger_lines.extend(ledgers);

                                dots.extend(generate_dots_for_notehead(
                                    *note_id,
                                    event_x,
                                    staff_top_y,
                                    local_y,
                                    event.dots,
                                ));

                                if event.tie_start {
                                    let tie_arch_up = matches!(direction, StemDirection::Down);
                                    let tie_y = if tie_arch_up {
                                        world_y - 0.7
                                    } else {
                                        world_y + 0.7
                                    };
                                    let tie_rect =
                                        LayoutRect::new(event_x + 0.4, tie_y - 0.4, 2.2, 0.8);
                                    highest_sys_y = highest_sys_y.min(tie_rect.y);
                                    lowest_sys_y = lowest_sys_y.max(tie_rect.bottom());
                                    ties.push(PlacedTie {
                                        start_note_id: *note_id,
                                        end_note_id: None,
                                        part_id: part.id,
                                        staff_index: staff_idx,
                                        bar_index,
                                        x_start: event_x + 0.4,
                                        y_start: tie_y,
                                        x_end: event_x + 2.6,
                                        y_end: tie_y,
                                        arch_up: tie_arch_up,
                                        rect: tie_rect,
                                    });
                                }

                                let nh = PlacedNotehead {
                                    note_id: *note_id,
                                    event_id: event.id,
                                    part_id: part.id,
                                    staff_index: staff_idx,
                                    voice,
                                    bar_index,
                                    onset_ticks: event.onset_ticks,
                                    duration_kind: event.duration_kind,
                                    pitch: *pitch,
                                    stem_direction: direction,
                                    is_filled: event.duration_kind.is_filled_head(),
                                    x: event_x,
                                    y: world_y,
                                    rect,
                                    articulations: event.articulations.clone(),
                                };
                                if let Some(anchor) = build_event_stem_anchor(
                                    event.id,
                                    event.onset_ticks,
                                    event.duration_kind,
                                    &[&nh],
                                    direction,
                                    config.min_stem_length_sp,
                                ) {
                                    voice_stem_anchors
                                        .entry((staff_idx, voice))
                                        .or_default()
                                        .push(anchor);
                                }
                                noteheads.push(nh);
                            }
                            NotationEventKind::Chord { note_ids, pitches } => {
                                let mut by_staff: BTreeMap<u8, (ClefKind, Vec<RawChordNote>)> =
                                    BTreeMap::new();
                                for (idx, pitch) in pitches.iter().enumerate() {
                                    let note_id =
                                        note_ids.get(idx).copied().unwrap_or(event.id + idx as u64);
                                    let (staff_idx, clef) =
                                        resolve_staff_for_pitch(*pitch, part.clef_policy);
                                    let local_y = pitch_to_staff_y(*pitch, clef);
                                    by_staff
                                        .entry(staff_idx)
                                        .or_insert_with(|| (clef, Vec::new()))
                                        .1
                                        .push(RawChordNote {
                                            note_id,
                                            pitch: *pitch,
                                            staff_y: local_y,
                                        });
                                }

                                for (staff_idx, (_clef, mut chord_notes)) in by_staff {
                                    let local_ys: Vec<f32> =
                                        chord_notes.iter().map(|n| n.staff_y).collect();
                                    let direction = determine_stem_direction(
                                        &local_ys,
                                        voice,
                                        has_multi_voices,
                                    );
                                    let offsets =
                                        displace_second_intervals(&mut chord_notes, direction);
                                    let staff_top_y = sys_top_staff_y
                                        + (base_slot + usize::from(staff_idx)) as f32
                                            * config.staff_distance_sp;

                                    let mut event_heads = Vec::with_capacity(chord_notes.len());
                                    for (rn, dx) in chord_notes.iter().zip(offsets.iter()) {
                                        let nx = event_x + *dx;
                                        let wy = staff_top_y + rn.staff_y;
                                        let rect = build_notehead_rect(nx, wy, event.duration_kind);
                                        highest_sys_y = highest_sys_y.min(rect.y);
                                        lowest_sys_y = lowest_sys_y.max(rect.bottom());

                                        if let Some(acc) = rn.pitch.accidental {
                                            accidental_requests.push(AccidentalRequest {
                                                note_id: rn.note_id,
                                                part_id: part.id,
                                                staff_index: staff_idx,
                                                voice,
                                                bar_index,
                                                kind: acc,
                                                note_x: nx,
                                                note_y: wy,
                                                note_left_edge: rect.x,
                                            });
                                        }

                                        let ledgers = generate_ledger_lines(
                                            part.id,
                                            staff_idx,
                                            bar_index,
                                            staff_top_y,
                                            nx,
                                            rn.staff_y,
                                        );
                                        for ll in &ledgers {
                                            highest_sys_y = highest_sys_y.min(ll.y);
                                            lowest_sys_y = lowest_sys_y.max(ll.y);
                                        }
                                        ledger_lines.extend(ledgers);

                                        dots.extend(generate_dots_for_notehead(
                                            rn.note_id,
                                            nx,
                                            staff_top_y,
                                            rn.staff_y,
                                            event.dots,
                                        ));

                                        event_heads.push(PlacedNotehead {
                                            note_id: rn.note_id,
                                            event_id: event.id,
                                            part_id: part.id,
                                            staff_index: staff_idx,
                                            voice,
                                            bar_index,
                                            onset_ticks: event.onset_ticks,
                                            duration_kind: event.duration_kind,
                                            pitch: rn.pitch,
                                            stem_direction: direction,
                                            is_filled: event.duration_kind.is_filled_head(),
                                            x: nx,
                                            y: wy,
                                            rect,
                                            articulations: event.articulations.clone(),
                                        });
                                    }

                                    let refs: Vec<&PlacedNotehead> = event_heads.iter().collect();
                                    if let Some(anchor) = build_event_stem_anchor(
                                        event.id,
                                        event.onset_ticks,
                                        event.duration_kind,
                                        &refs,
                                        direction,
                                        config.min_stem_length_sp,
                                    ) {
                                        voice_stem_anchors
                                            .entry((staff_idx, voice))
                                            .or_default()
                                            .push(anchor);
                                    }
                                    noteheads.extend(event_heads);
                                }
                            }
                        }
                    }
                }

                resolve_intra_voice_notehead_overlaps(&mut noteheads);
                resolve_cross_voice_collisions(&mut noteheads);
                resolve_global_notehead_overlaps(&mut noteheads);

                for ((staff_idx, voice), anchors) in &voice_stem_anchors {
                    let (mut v_stems, mut v_beams) = generate_stems_and_beams(
                        BeamContext {
                            part_id: part.id,
                            staff_index: *staff_idx,
                            voice: *voice,
                            bar_index,
                        },
                        anchors,
                        doc.ppq,
                        measure.time_signature,
                        config,
                    );
                    for s in &v_stems {
                        highest_sys_y = highest_sys_y.min(s.y_start.min(s.y_end));
                        lowest_sys_y = lowest_sys_y.max(s.y_start.max(s.y_end));
                    }
                    for b in &v_beams {
                        highest_sys_y = highest_sys_y.min(b.y_start.min(b.y_end) - b.thickness);
                        lowest_sys_y = lowest_sys_y.max(b.y_start.max(b.y_end) + b.thickness);
                    }
                    stems.append(&mut v_stems);
                    beams.append(&mut v_beams);
                }

                let mut acc_by_tick: BTreeMap<u64, Vec<AccidentalRequest>> = BTreeMap::new();
                for req in accidental_requests {
                    let tick = noteheads
                        .iter()
                        .find(|nh| nh.note_id == req.note_id)
                        .map_or(0, |nh| nh.onset_ticks);
                    acc_by_tick.entry(tick).or_default().push(req);
                }

                let mut accidentals = Vec::new();
                for (tick, reqs) in &acc_by_tick {
                    let col_heads: Vec<LayoutRect> = noteheads
                        .iter()
                        .filter(|nh| nh.onset_ticks == *tick)
                        .map(|nh| nh.rect)
                        .collect();
                    accidentals.extend(pack_accidentals(reqs, &col_heads));
                }
                resolve_all_accidental_overlaps(&mut accidentals, &noteheads);

                for nh in &noteheads {
                    hit_targets.push(HitTarget {
                        target_id: nh.note_id,
                        kind: HitTargetKind::Notehead,
                        part_id: part.id,
                        bar_index,
                        page_index: current_page_index,
                        system_index: plan.system_index,
                        rect: nh.rect,
                    });
                }

                for lyric in doc.lyrics.values() {
                    if lyric.part_id != part.id || lyric.bar_index != bar_index {
                        continue;
                    }
                    let anchor_x = note_x_by_part_voice_tick
                        .get(&(lyric.voice, lyric.onset_ticks))
                        .copied()
                        .unwrap_or(barline_left_x + 1.5);
                    system_lyric_anchors.push((lyric, anchor_x));
                }

                engraved_measures.push(EngravedMeasure {
                    bar_index,
                    part_id: part.id,
                    rect: bar_rect,
                    barline_left_x,
                    barline_right_x,
                    barline_left: measure.barline_left,
                    barline_right: measure.barline_right,
                    noteheads,
                    accidentals,
                    stems,
                    beams,
                    dots,
                    ledger_lines,
                    rests,
                    ties,
                    lyrics: Vec::new(),
                    chords: Vec::new(),
                    dynamics,
                });
            }

            measure_x += bar_width;
        }

        let placed_lyrics = place_lyrics_for_system(&system_lyric_anchors, lowest_sys_y);
        let placed_chords = place_chords_for_system(&system_chord_anchors, highest_sys_y);

        for l in &placed_lyrics {
            hit_targets.push(HitTarget {
                target_id: l.lyric_id,
                kind: HitTargetKind::Lyric,
                part_id: l.part_id,
                bar_index: l.bar_index,
                page_index: current_page_index,
                system_index: plan.system_index,
                rect: l.rect,
            });
            if let Some(m) = engraved_measures
                .iter_mut()
                .find(|m| m.bar_index == l.bar_index && m.part_id == l.part_id)
            {
                m.lyrics.push(l.clone());
            }
        }
        for c in &placed_chords {
            hit_targets.push(HitTarget {
                target_id: c.chord_id,
                kind: HitTargetKind::ChordSymbol,
                part_id: 0,
                bar_index: c.bar_index,
                page_index: current_page_index,
                system_index: plan.system_index,
                rect: c.rect,
            });
            if let Some(m) = engraved_measures
                .iter_mut()
                .find(|m| m.bar_index == c.bar_index)
            {
                m.chords.push(c.clone());
            }
        }

        let sys_rect = LayoutRect::new(
            sys_x,
            highest_sys_y.min(sys_top_staff_y),
            plan.justified_width,
            (lowest_sys_y - highest_sys_y.min(sys_top_staff_y)).max(staff_stack_height),
        );

        current_page_systems.push(plan.system_index);
        systems.push(EngravedSystem {
            system_index: plan.system_index,
            page_index: current_page_index,
            rect: sys_rect,
            bar_indices: sys_bar_indices,
            staff_lines,
            measures: engraved_measures,
            justified_width: plan.justified_width,
            target_width: plan.target_width,
            is_last_system: plan.is_last_system,
        });

        cursor_y += system_height + config.system_gap_sp;
    }

    pages.push(EngravedPage {
        page_index: current_page_index,
        width: config.page_width_sp,
        height: config.page_height_sp,
        system_indices: current_page_systems,
    });

    Ok(EngravedScore {
        pages,
        systems,
        measure_rects,
        hit_targets,
    })
}
