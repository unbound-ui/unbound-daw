use std::collections::{BTreeMap, BTreeSet};

use crate::model::MidiClip;
use crate::tempo_map::TempoMap;
use crate::timebase::{BeatUnit, PPQ, Tick, TimeSignature};

use super::ast::{
    BarlineStyle, ChordSymbolEvent, ClefPolicy, DurationKind, InstrumentProfile, JianpuMode,
    KeySignature, NotationDocument, NotationEvent, NotationEventKind, NotationMeasure,
    NotationModelError, PartId, ScorePart, StaffIndex, TupletGroup, VoiceLane,
};
use super::spelling::spell_sequence_viterbi;
use super::transpose::{sounding_to_written, transpose_key_signature};
use super::voice_split::{RawQuantizedSpan, VoiceSplitConfig, split_voices_and_staves};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum GridKind {
    Binary,
    Triplet,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct GridSnapResult {
    pub snapped_tick: u64,
    pub grid_kind: GridKind,
    pub error_ticks: u64,
    pub score: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct QuantizerConfig {
    pub binary_step_ticks: u64,
    pub triplet_step_ticks: u64,
    pub triplet_complexity_penalty: i64,
    pub allow_triplets: bool,
    pub split_strong_beats: bool,
    pub jianpu_mode: JianpuMode,
    pub concert_key: KeySignature,
    pub clef_policy: ClefPolicy,
    pub voice_split: VoiceSplitConfig,
}

impl Default for QuantizerConfig {
    fn default() -> Self {
        Self {
            binary_step_ticks: 120,
            triplet_step_ticks: 80,
            triplet_complexity_penalty: 18,
            allow_triplets: true,
            split_strong_beats: true,
            jianpu_mode: JianpuMode::MovableDo,
            concert_key: KeySignature::c_major(),
            clef_policy: ClefPolicy::Treble,
            voice_split: VoiceSplitConfig::default(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecomposedDuration {
    pub kind: DurationKind,
    pub dots: u8,
    pub tuplet: Option<TupletGroup>,
    pub ticks: u64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputMidiNote {
    pub id: u64,
    pub start_tick: u64,
    pub duration_ticks: u64,
    pub midi: u8,
    pub velocity: u8,
}

fn nearest_on_step(tick: u64, step: u64) -> (u64, u64) {
    if step == 0 {
        return (tick, 0);
    }
    let rem = tick % step;
    let down = tick - rem;
    let up = down.saturating_add(step);
    let err_down = rem;
    let err_up = step - rem;
    if err_down <= err_up {
        (down, err_down)
    } else {
        (up, err_up)
    }
}

fn binary_complexity_penalty(step: u64) -> i64 {
    if step.is_multiple_of(960) {
        0
    } else if step.is_multiple_of(480) {
        4
    } else if step.is_multiple_of(240) {
        8
    } else {
        14
    }
}

fn triplet_step_penalty(snapped: u64, base_penalty: i64) -> i64 {
    if snapped.is_multiple_of(960) {
        0
    } else if snapped.is_multiple_of(320) {
        base_penalty
    } else if snapped.is_multiple_of(160) {
        base_penalty + 6
    } else {
        base_penalty + 12
    }
}

pub fn snap_dual_grid(tick: u64, config: QuantizerConfig) -> GridSnapResult {
    let bin_step = config.binary_step_ticks.max(120);
    let (bin_tick, bin_err) = nearest_on_step(tick, bin_step);
    let bin_score = (bin_err as i64) + binary_complexity_penalty(bin_tick);
    let best_binary = GridSnapResult {
        snapped_tick: bin_tick,
        grid_kind: GridKind::Binary,
        error_ticks: bin_err,
        score: bin_score,
    };

    if !config.allow_triplets {
        return best_binary;
    }

    let tri_step = config.triplet_step_ticks.max(80);
    let (tri_tick, tri_err) = nearest_on_step(tick, tri_step);
    let tri_score =
        (tri_err as i64) + triplet_step_penalty(tri_tick, config.triplet_complexity_penalty);
    if tri_score < best_binary.score {
        GridSnapResult {
            snapped_tick: tri_tick,
            grid_kind: GridKind::Triplet,
            error_ticks: tri_err,
            score: tri_score,
        }
    } else {
        best_binary
    }
}

pub fn decompose_duration(ticks: u64) -> Vec<DecomposedDuration> {
    let mut rem = ticks;
    let mut out = Vec::new();
    let triplets: [(u64, DurationKind); 3] = [
        (640, DurationKind::Quarter),
        (320, DurationKind::Eighth),
        (160, DurationKind::Sixteenth),
    ];

    while rem > 0 {
        if let Some((_, kind)) = triplets.iter().find(|&&(t, _)| t == rem) {
            out.push(DecomposedDuration {
                kind: *kind,
                dots: 0,
                tuplet: Some(TupletGroup {
                    actual_notes: 3,
                    normal_notes: 2,
                    unit: *kind,
                }),
                ticks: rem,
            });
            break;
        }

        if rem == 80 {
            out.push(DecomposedDuration {
                kind: DurationKind::ThirtySecond,
                dots: 0,
                tuplet: Some(TupletGroup {
                    actual_notes: 3,
                    normal_notes: 2,
                    unit: DurationKind::ThirtySecond,
                }),
                ticks: 80,
            });
            break;
        }

        let mut matched = false;
        for kind in DurationKind::ALL_DESC {
            for dots in [2_u8, 1, 0] {
                let candidate = kind.ticks_with_dots(dots);
                if candidate == rem {
                    out.push(DecomposedDuration {
                        kind,
                        dots,
                        tuplet: None,
                        ticks: candidate,
                    });
                    rem = 0;
                    matched = true;
                    break;
                }
            }
            if matched {
                break;
            }
        }
        if matched {
            break;
        }

        let mut picked = None;
        for kind in DurationKind::ALL_DESC {
            for dots in [2_u8, 1, 0] {
                let candidate = kind.ticks_with_dots(dots);
                if candidate <= rem {
                    picked = Some((kind, dots, candidate));
                    break;
                }
            }
            if picked.is_some() {
                break;
            }
        }

        if let Some((kind, dots, candidate)) = picked {
            out.push(DecomposedDuration {
                kind,
                dots,
                tuplet: None,
                ticks: candidate,
            });
            rem -= candidate;
        } else {
            out.push(DecomposedDuration {
                kind: DurationKind::ThirtySecond,
                dots: 0,
                tuplet: None,
                ticks: rem,
            });
            break;
        }
    }

    out
}

pub fn strong_beat_boundaries(time_signature: TimeSignature) -> Vec<u64> {
    let num = time_signature.numerator();
    let unit = time_signature.beat_unit();
    let beat_ticks = time_signature.ticks_per_beat();
    match (num, unit) {
        (4, BeatUnit::Quarter) => vec![2 * beat_ticks],
        (6, BeatUnit::Eighth) => vec![3 * beat_ticks],
        (5, BeatUnit::Quarter) => vec![3 * beat_ticks],
        (7, BeatUnit::Eighth) => vec![4 * beat_ticks],
        _ => Vec::new(),
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MeasureWindow {
    bar_index: u32,
    start_tick: u64,
    end_tick: u64,
    time_signature: TimeSignature,
    tempo_bpm_milli: Option<u32>,
}

fn build_measure_windows(tempo_map: &TempoMap, total_end_tick: u64) -> Vec<MeasureWindow> {
    let mut windows = Vec::new();
    let mut cursor = 0_u64;
    let mut bar_index = 0_u32;
    let mut last_bpm: Option<u32> = None;
    let target_end = total_end_tick.max(PPQ * 4);

    while cursor < target_end {
        let ts = tempo_map.time_signature_at(Tick::new(cursor));
        let bar_ticks = ts.ticks_per_bar().max(1);
        let bpm_milli = (tempo_map.bpm_at(Tick::new(cursor)) * 1000.0).round() as u32;
        let tempo_change = if last_bpm == Some(bpm_milli) {
            None
        } else {
            last_bpm = Some(bpm_milli);
            Some(bpm_milli)
        };
        let end_tick = cursor.saturating_add(bar_ticks);
        windows.push(MeasureWindow {
            bar_index,
            start_tick: cursor,
            end_tick,
            time_signature: ts,
            tempo_bpm_milli: tempo_change,
        });
        cursor = end_tick;
        bar_index = bar_index.saturating_add(1);
    }

    windows
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MeasurePiece {
    note_id: u64,
    start_tick: u64,
    end_tick: u64,
    midi: u8,
    velocity: u8,
    staff: StaffIndex,
    voice: VoiceLane,
    tie_start: bool,
    tie_stop: bool,
}

fn split_piece_across_strong_beats(
    piece: MeasurePiece,
    window: MeasureWindow,
    split_enabled: bool,
) -> Vec<MeasurePiece> {
    if !split_enabled {
        return vec![piece];
    }
    let rel_start = piece.start_tick - window.start_tick;
    let rel_end = piece.end_tick - window.start_tick;
    let bar_len = window.end_tick - window.start_tick;
    if rel_start == 0 && rel_end == bar_len {
        return vec![piece];
    }

    let boundaries = strong_beat_boundaries(window.time_signature);
    if boundaries.is_empty() {
        return vec![piece];
    }

    let mut cut_points = Vec::new();
    for b in boundaries {
        if rel_start < b && rel_end > b {
            cut_points.push(window.start_tick + b);
        }
    }
    if cut_points.is_empty() {
        return vec![piece];
    }

    let mut points = Vec::with_capacity(cut_points.len() + 2);
    points.push(piece.start_tick);
    points.extend(cut_points);
    points.push(piece.end_tick);

    let mut out = Vec::with_capacity(points.len() - 1);
    for idx in 0..points.len() - 1 {
        let is_first = idx == 0;
        let is_last = idx + 2 == points.len();
        out.push(MeasurePiece {
            start_tick: points[idx],
            end_tick: points[idx + 1],
            tie_start: if is_last { piece.tie_start } else { true },
            tie_stop: if is_first { piece.tie_stop } else { true },
            ..piece
        });
    }
    out
}

pub fn quantize_notes_to_part(
    part_id: PartId,
    part_name: &str,
    instrument: InstrumentProfile,
    notes: &[InputMidiNote],
    tempo_map: &TempoMap,
    chord_symbols: &BTreeMap<Tick, ChordSymbolEvent>,
    config: QuantizerConfig,
) -> Result<ScorePart, NotationModelError> {
    tempo_map
        .validate()
        .map_err(|e| NotationModelError::InvalidTempoMap(e.to_string()))?;

    let mut snapped_spans = Vec::with_capacity(notes.len());
    let mut max_end = 0_u64;
    for note in notes {
        if note.midi > 127 {
            return Err(NotationModelError::InvalidMidiPitch(note.midi));
        }
        if note.duration_ticks == 0 {
            return Err(NotationModelError::InvalidDuration(0));
        }
        let s = snap_dual_grid(note.start_tick, config).snapped_tick;
        let raw_end = note.start_tick.saturating_add(note.duration_ticks);
        let snapped_end = snap_dual_grid(raw_end, config).snapped_tick;
        let min_step = if config.allow_triplets {
            config
                .triplet_step_ticks
                .min(config.binary_step_ticks)
                .max(80)
        } else {
            config.binary_step_ticks.max(120)
        };
        let e = snapped_end.max(s.saturating_add(min_step));
        max_end = max_end.max(e);
        snapped_spans.push(RawQuantizedSpan {
            note_id: note.id,
            start_tick: s,
            end_tick: e,
            midi: note.midi,
            velocity: note.velocity,
        });
    }

    let written_key = transpose_key_signature(config.concert_key, instrument.transposition);
    let assigned = split_voices_and_staves(&snapped_spans, config.clef_policy, config.voice_split);
    let windows = build_measure_windows(tempo_map, max_end);

    let mut by_bar: BTreeMap<u32, Vec<MeasurePiece>> = BTreeMap::new();
    for item in assigned {
        let span = item.span;
        let mut overlapping = Vec::new();
        for w in &windows {
            if span.start_tick < w.end_tick && span.end_tick > w.start_tick {
                overlapping.push(*w);
            }
        }
        for (idx, w) in overlapping.iter().enumerate() {
            let p_start = span.start_tick.max(w.start_tick);
            let p_end = span.end_tick.min(w.end_tick);
            let is_first = idx == 0;
            let is_last = idx + 1 == overlapping.len();
            let raw_piece = MeasurePiece {
                note_id: span.note_id,
                start_tick: p_start,
                end_tick: p_end,
                midi: span.midi,
                velocity: span.velocity,
                staff: item.staff,
                voice: item.voice,
                tie_start: !is_last,
                tie_stop: !is_first,
            };
            let split_pieces =
                split_piece_across_strong_beats(raw_piece, *w, config.split_strong_beats);
            by_bar.entry(w.bar_index).or_default().extend(split_pieces);
        }
    }

    let mut measures = Vec::with_capacity(windows.len());
    for (w_idx, w) in windows.iter().enumerate() {
        let bar_pieces = by_bar.remove(&w.bar_index).unwrap_or_default();
        let mut by_voice: BTreeMap<VoiceLane, Vec<MeasurePiece>> = BTreeMap::new();
        for p in bar_pieces {
            by_voice.entry(p.voice).or_default().push(p);
        }

        let mut voices: BTreeMap<VoiceLane, Vec<NotationEvent>> = BTreeMap::new();
        if by_voice.is_empty() {
            let rest_decomps = decompose_duration(w.end_tick - w.start_tick);
            let mut r_cursor = w.start_tick;
            let mut rest_events = Vec::with_capacity(rest_decomps.len());
            for dec in rest_decomps {
                rest_events.push(NotationEvent {
                    start_tick: Tick::new(r_cursor),
                    duration_ticks: dec.ticks,
                    kind: NotationEventKind::Rest,
                    duration_kind: dec.kind,
                    dots: dec.dots,
                    tuplet: dec.tuplet,
                    tie_start: false,
                    tie_stop: false,
                    staff: StaffIndex::Upper,
                    articulations: BTreeSet::new(),
                    dynamic: None,
                    source_note_ids: BTreeSet::new(),
                });
                r_cursor = r_cursor.saturating_add(dec.ticks);
            }
            voices.insert(VoiceLane::Voice1, rest_events);
        } else {
            for (voice, mut pieces) in by_voice {
                pieces.sort_by_key(|p| (p.start_tick, p.midi, p.note_id));

                let mut grouped: BTreeMap<(u64, u64), Vec<MeasurePiece>> = BTreeMap::new();
                for p in pieces {
                    grouped
                        .entry((p.start_tick, p.end_tick))
                        .or_default()
                        .push(p);
                }

                let mut flat_sounding = Vec::new();
                let mut flat_written = Vec::new();
                let mut flat_chords = Vec::new();
                let mut flat_durs = Vec::new();
                let mut group_meta = Vec::new();

                for ((g_start, g_end), members) in grouped {
                    let decomps = decompose_duration(g_end.saturating_sub(g_start));
                    let first_dec = decomps.first().copied().unwrap_or(DecomposedDuration {
                        kind: DurationKind::Quarter,
                        dots: 0,
                        tuplet: None,
                        ticks: 960,
                    });
                    let chord_ref = chord_symbols
                        .range(..=Tick::new(g_start))
                        .next_back()
                        .map(|(_, c)| c);
                    let start_idx = flat_written.len();
                    for m in &members {
                        let w_midi = sounding_to_written(m.midi, instrument.transposition)?;
                        flat_sounding.push(m.midi);
                        flat_written.push(w_midi);
                        flat_chords.push(chord_ref);
                        flat_durs.push((first_dec.kind, first_dec.dots));
                    }
                    let end_idx = flat_written.len();
                    group_meta.push((g_start, g_end, decomps, members, start_idx, end_idx));
                }

                let spelled = spell_sequence_viterbi(
                    &flat_written,
                    &flat_sounding,
                    written_key,
                    &flat_chords,
                    config.jianpu_mode,
                    &flat_durs,
                )?;

                let mut events = Vec::new();
                let mut cursor = w.start_tick;
                for (g_start, g_end, decomps, members, start_idx, end_idx) in group_meta {
                    if g_start > cursor {
                        for r_dec in decompose_duration(g_start - cursor) {
                            events.push(NotationEvent {
                                start_tick: Tick::new(cursor),
                                duration_ticks: r_dec.ticks,
                                kind: NotationEventKind::Rest,
                                duration_kind: r_dec.kind,
                                dots: r_dec.dots,
                                tuplet: r_dec.tuplet,
                                tie_start: false,
                                tie_stop: false,
                                staff: StaffIndex::Upper,
                                articulations: BTreeSet::new(),
                                dynamic: None,
                                source_note_ids: BTreeSet::new(),
                            });
                            cursor = cursor.saturating_add(r_dec.ticks);
                        }
                    }

                    let velocity = members.iter().map(|m| m.velocity).max().unwrap_or(100);
                    let staff = members
                        .first()
                        .map(|m| m.staff)
                        .unwrap_or(StaffIndex::Upper);
                    let ids: BTreeSet<u64> = members.iter().map(|m| m.note_id).collect();
                    let tie_start_last = members.iter().any(|m| m.tie_start);
                    let tie_stop_first = members.iter().any(|m| m.tie_stop);
                    let group_pitches = spelled[start_idx..end_idx].to_vec();

                    let mut seg_cursor = g_start;
                    for (d_idx, dec) in decomps.iter().enumerate() {
                        let is_first_seg = d_idx == 0;
                        let is_last_seg = d_idx + 1 == decomps.len();
                        let kind = if group_pitches.len() == 1 {
                            NotationEventKind::Note {
                                pitch: group_pitches[0],
                                velocity,
                            }
                        } else {
                            NotationEventKind::Chord {
                                pitches: group_pitches.clone(),
                                velocity,
                            }
                        };
                        events.push(NotationEvent {
                            start_tick: Tick::new(seg_cursor),
                            duration_ticks: dec.ticks,
                            kind,
                            duration_kind: dec.kind,
                            dots: dec.dots,
                            tuplet: dec.tuplet,
                            tie_start: if is_last_seg { tie_start_last } else { true },
                            tie_stop: if is_first_seg { tie_stop_first } else { true },
                            staff,
                            articulations: BTreeSet::new(),
                            dynamic: None,
                            source_note_ids: ids.clone(),
                        });
                        seg_cursor = seg_cursor.saturating_add(dec.ticks);
                    }
                    cursor = cursor.max(g_end);
                }

                if cursor < w.end_tick {
                    for r_dec in decompose_duration(w.end_tick - cursor) {
                        events.push(NotationEvent {
                            start_tick: Tick::new(cursor),
                            duration_ticks: r_dec.ticks,
                            kind: NotationEventKind::Rest,
                            duration_kind: r_dec.kind,
                            dots: r_dec.dots,
                            tuplet: r_dec.tuplet,
                            tie_start: false,
                            tie_stop: false,
                            staff: StaffIndex::Upper,
                            articulations: BTreeSet::new(),
                            dynamic: None,
                            source_note_ids: BTreeSet::new(),
                        });
                        cursor = cursor.saturating_add(r_dec.ticks);
                    }
                }

                voices.insert(voice, events);
            }
        }

        let barline_right = if w_idx + 1 == windows.len() {
            BarlineStyle::Final
        } else {
            BarlineStyle::Normal
        };

        measures.push(NotationMeasure {
            bar_index: w.bar_index,
            start_tick: Tick::new(w.start_tick),
            length_ticks: w.end_tick - w.start_tick,
            time_signature: w.time_signature,
            key_signature: written_key,
            tempo_bpm_milli: w.tempo_bpm_milli,
            barline_left: BarlineStyle::Normal,
            barline_right,
            voices,
        });
    }

    Ok(ScorePart {
        id: part_id,
        name: String::from(part_name),
        instrument,
        clef_policy: config.clef_policy,
        measures,
    })
}

pub fn quantize_clip_to_document(
    clip: &MidiClip,
    part_id: PartId,
    instrument: InstrumentProfile,
    tempo_map: &TempoMap,
    config: QuantizerConfig,
) -> Result<NotationDocument, NotationModelError> {
    let mut notes = Vec::with_capacity(clip.notes.len());
    for (note_id, note) in &clip.notes {
        notes.push(InputMidiNote {
            id: note_id.get(),
            start_tick: clip.start.get().saturating_add(note.start_offset.get()),
            duration_ticks: note.duration.get(),
            midi: note.pitch.get(),
            velocity: note.velocity.get(),
        });
    }
    let chord_symbols = BTreeMap::new();
    let part = quantize_notes_to_part(
        part_id,
        clip.name.as_str(),
        instrument,
        &notes,
        tempo_map,
        &chord_symbols,
        config,
    )?;
    let mut doc = NotationDocument {
        title: clip.name.as_str().to_owned(),
        ..NotationDocument::default()
    };
    doc.parts.insert(part_id, part);
    Ok(doc)
}
