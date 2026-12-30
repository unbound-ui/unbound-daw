use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};

use crate::guitar_fingering_tab::{
    self as tab, FingeringStylePreset, GuitarFingeringTabError, MidiFingeringInputEvent,
    NoteDuration, OptimizedFingeringSolution, StrumDirection, TabBeat, TabDocument, TabMeasure,
    TabNoteEvent, optimize_midi_fingering,
};
use crate::guitar_fretboard_model::{
    self as model, GUITAR_TAB_STUDIO_EXTRA_KEY, GUITAR_TAB_STUDIO_SCHEMA_VERSION, GuitarModelError,
    GuitarTabStudioProjectState, load_guitar_tab_state, save_guitar_tab_state,
};
use crate::id::NoteId;
use crate::model::{MidiClip, MidiNote, MidiPitch, MidiVelocity, Project};
use crate::notation_model::NotationDocument;
use crate::timebase::{PPQ, Tick, TickDuration};

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct GuitarTabExtensionHealth {
    pub extension_key: String,
    pub schema_version: u32,
    pub present: bool,
    pub checksum_valid: bool,
    pub track_count: usize,
    pub custom_voicing_count: usize,
    pub checksum_fnv1a: u64,
    pub coexisting_other_keys: Vec<String>,
    pub diagnostic: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TabNotationSyncSummary {
    pub title: String,
    pub capo_fret: u8,
    pub measure_count: usize,
    pub synced_chord_symbols: usize,
}

pub fn validate_guitar_tab_studio_state(
    state: &GuitarTabStudioProjectState,
) -> Result<(), GuitarModelError> {
    state.validate()
}

pub fn load_project_guitar_tab_optional(
    project: &Project,
) -> Result<Option<GuitarTabStudioProjectState>, GuitarModelError> {
    if !project
        .extra_fields
        .contains_key(GUITAR_TAB_STUDIO_EXTRA_KEY)
    {
        return Ok(None);
    }
    load_guitar_tab_state(project).map(Some)
}

pub fn store_project_guitar_tab_optional(
    project: &mut Project,
    state: Option<&GuitarTabStudioProjectState>,
) -> Result<(), GuitarModelError> {
    match state {
        Some(value) => save_guitar_tab_state(project, value),
        None => {
            project.extra_fields.remove(GUITAR_TAB_STUDIO_EXTRA_KEY);
            Ok(())
        }
    }
}

#[must_use]
pub fn guitar_tab_health_check(project: &Project) -> GuitarTabExtensionHealth {
    let coexisting_other_keys: Vec<String> = project
        .extra_fields
        .keys()
        .filter(|key| key.as_str() != GUITAR_TAB_STUDIO_EXTRA_KEY)
        .cloned()
        .collect();

    if !project
        .extra_fields
        .contains_key(GUITAR_TAB_STUDIO_EXTRA_KEY)
    {
        return GuitarTabExtensionHealth {
            extension_key: GUITAR_TAB_STUDIO_EXTRA_KEY.to_string(),
            schema_version: GUITAR_TAB_STUDIO_SCHEMA_VERSION,
            present: false,
            checksum_valid: true,
            track_count: 0,
            custom_voicing_count: 0,
            checksum_fnv1a: 0,
            coexisting_other_keys,
            diagnostic: None,
        };
    }

    match load_guitar_tab_state(project) {
        Ok(state) => match state.canonical_fnv1a_64() {
            Ok(checksum) => GuitarTabExtensionHealth {
                extension_key: GUITAR_TAB_STUDIO_EXTRA_KEY.to_string(),
                schema_version: state.schema_version,
                present: true,
                checksum_valid: true,
                track_count: state.track_configs.len(),
                custom_voicing_count: state.custom_voicings.len(),
                checksum_fnv1a: checksum,
                coexisting_other_keys,
                diagnostic: None,
            },
            Err(err) => GuitarTabExtensionHealth {
                extension_key: GUITAR_TAB_STUDIO_EXTRA_KEY.to_string(),
                schema_version: state.schema_version,
                present: true,
                checksum_valid: false,
                track_count: state.track_configs.len(),
                custom_voicing_count: state.custom_voicings.len(),
                checksum_fnv1a: 0,
                coexisting_other_keys,
                diagnostic: Some(err.to_string()),
            },
        },
        Err(err) => GuitarTabExtensionHealth {
            extension_key: GUITAR_TAB_STUDIO_EXTRA_KEY.to_string(),
            schema_version: GUITAR_TAB_STUDIO_SCHEMA_VERSION,
            present: true,
            checksum_valid: false,
            track_count: 0,
            custom_voicing_count: 0,
            checksum_fnv1a: 0,
            coexisting_other_keys,
            diagnostic: Some(err.to_string()),
        },
    }
}

#[must_use]
pub fn to_tab_instrument_kind(kind: model::InstrumentStringKind) -> tab::InstrumentStringKind {
    match kind {
        model::InstrumentStringKind::GuitarSix => tab::InstrumentStringKind::GuitarSix,
        model::InstrumentStringKind::GuitarSeven => tab::InstrumentStringKind::GuitarSeven,
        model::InstrumentStringKind::GuitarEight => tab::InstrumentStringKind::GuitarEight,
        model::InstrumentStringKind::BassFour => tab::InstrumentStringKind::BassFour,
        model::InstrumentStringKind::BassFive => tab::InstrumentStringKind::BassFive,
        model::InstrumentStringKind::BassSix => tab::InstrumentStringKind::BassSix,
    }
}

#[must_use]
pub fn from_tab_instrument_kind(kind: tab::InstrumentStringKind) -> model::InstrumentStringKind {
    match kind {
        tab::InstrumentStringKind::GuitarSix => model::InstrumentStringKind::GuitarSix,
        tab::InstrumentStringKind::GuitarSeven => model::InstrumentStringKind::GuitarSeven,
        tab::InstrumentStringKind::GuitarEight => model::InstrumentStringKind::GuitarEight,
        tab::InstrumentStringKind::BassFour => model::InstrumentStringKind::BassFour,
        tab::InstrumentStringKind::BassFive => model::InstrumentStringKind::BassFive,
        tab::InstrumentStringKind::BassSix => model::InstrumentStringKind::BassSix,
    }
}

#[must_use]
pub fn to_tab_tuning_preset(preset: model::GuitarTuningPreset) -> tab::GuitarTuningPreset {
    match preset {
        model::GuitarTuningPreset::StandardSix => tab::GuitarTuningPreset::StandardSix,
        model::GuitarTuningPreset::DropD => tab::GuitarTuningPreset::DropD,
        model::GuitarTuningPreset::Dadgad => tab::GuitarTuningPreset::Dadgad,
        model::GuitarTuningPreset::OpenG => tab::GuitarTuningPreset::OpenG,
        model::GuitarTuningPreset::OpenD => tab::GuitarTuningPreset::OpenD,
        model::GuitarTuningPreset::HalfStepDown => tab::GuitarTuningPreset::HalfStepDown,
        model::GuitarTuningPreset::SevenStringStandard => {
            tab::GuitarTuningPreset::SevenStringStandard
        }
        model::GuitarTuningPreset::SevenStringDropA => tab::GuitarTuningPreset::SevenStringDropA,
        model::GuitarTuningPreset::EightStringStandard => {
            tab::GuitarTuningPreset::EightStringStandard
        }
        model::GuitarTuningPreset::BassFourStandard => tab::GuitarTuningPreset::BassFourStandard,
        model::GuitarTuningPreset::BassFiveStandard => tab::GuitarTuningPreset::BassFiveStandard,
        model::GuitarTuningPreset::BassSixStandard => tab::GuitarTuningPreset::BassSixStandard,
    }
}

#[must_use]
pub fn from_tab_tuning_preset(preset: tab::GuitarTuningPreset) -> model::GuitarTuningPreset {
    match preset {
        tab::GuitarTuningPreset::StandardSix => model::GuitarTuningPreset::StandardSix,
        tab::GuitarTuningPreset::DropD => model::GuitarTuningPreset::DropD,
        tab::GuitarTuningPreset::Dadgad => model::GuitarTuningPreset::Dadgad,
        tab::GuitarTuningPreset::OpenG => model::GuitarTuningPreset::OpenG,
        tab::GuitarTuningPreset::OpenD => model::GuitarTuningPreset::OpenD,
        tab::GuitarTuningPreset::HalfStepDown => model::GuitarTuningPreset::HalfStepDown,
        tab::GuitarTuningPreset::SevenStringStandard => {
            model::GuitarTuningPreset::SevenStringStandard
        }
        tab::GuitarTuningPreset::SevenStringDropA => model::GuitarTuningPreset::SevenStringDropA,
        tab::GuitarTuningPreset::EightStringStandard => {
            model::GuitarTuningPreset::EightStringStandard
        }
        tab::GuitarTuningPreset::BassFourStandard => model::GuitarTuningPreset::BassFourStandard,
        tab::GuitarTuningPreset::BassFiveStandard => model::GuitarTuningPreset::BassFiveStandard,
        tab::GuitarTuningPreset::BassSixStandard => model::GuitarTuningPreset::BassSixStandard,
    }
}

#[must_use]
pub fn to_tab_tuning_profile(profile: &model::StringTuningProfile) -> tab::StringTuningProfile {
    tab::StringTuningProfile {
        kind: to_tab_instrument_kind(profile.kind),
        preset: profile.preset.map(to_tab_tuning_preset),
        name_zh: profile.name_zh.clone(),
        open_midi_pitches: profile.open_midi_pitches.clone(),
        fret_count: profile.fret_count,
        capo_fret: profile.capo_fret,
    }
}

#[must_use]
pub fn from_tab_tuning_profile(profile: &tab::StringTuningProfile) -> model::StringTuningProfile {
    model::StringTuningProfile {
        kind: from_tab_instrument_kind(profile.kind),
        preset: profile.preset.map(from_tab_tuning_preset),
        name_zh: profile.name_zh.clone(),
        open_midi_pitches: profile.open_midi_pitches.clone(),
        fret_count: profile.fret_count,
        capo_fret: profile.capo_fret,
    }
}

#[must_use]
pub fn open_string_frequencies_hz(profile: &model::StringTuningProfile) -> (u8, [f32; 8]) {
    let mut freqs = [82.406_89_f32; 8];
    let count = profile.open_midi_pitches.len().min(8);
    for (idx, &open_midi) in profile.open_midi_pitches.iter().take(count).enumerate() {
        let effective_midi = open_midi.saturating_add(profile.capo_fret).min(127);
        let hz = 440.0_f64 * 2.0_f64.powf((f64::from(effective_midi) - 69.0) / 12.0);
        freqs[idx] = hz as f32;
    }
    (count as u8, freqs)
}

#[must_use]
pub fn midi_clip_to_fingering_inputs(clip: &MidiClip) -> Vec<MidiFingeringInputEvent> {
    let mut grouped: BTreeMap<u64, (u64, u64, Vec<u8>)> = BTreeMap::new();
    for note in clip.notes.values() {
        let start = note.start_offset.get();
        let dur = note.duration.get();
        let pitch = note.pitch.get();
        let note_id = note.id.get();
        let entry = grouped
            .entry(start)
            .or_insert_with(|| (note_id, dur, Vec::new()));
        if note_id < entry.0 {
            entry.0 = note_id;
        }
        if dur > entry.1 {
            entry.1 = dur;
        }
        if !entry.2.contains(&pitch) {
            entry.2.push(pitch);
        }
    }
    let mut out = Vec::with_capacity(grouped.len());
    for (start_tick, (event_id, duration_ticks, mut pitches)) in grouped {
        pitches.sort_unstable();
        out.push(MidiFingeringInputEvent {
            event_id,
            start_tick,
            duration_ticks,
            pitches,
            prefer_legato_from_prev: false,
        });
    }
    out
}

fn duration_from_ticks(ticks: u64) -> NoteDuration {
    let q = PPQ;
    if ticks >= q.saturating_mul(3) {
        NoteDuration::Whole
    } else if ticks >= q.saturating_mul(3) / 2 {
        NoteDuration::Half
    } else if ticks >= (q.saturating_mul(3)) / 4 {
        NoteDuration::Quarter
    } else if ticks >= (q.saturating_mul(3)) / 8 {
        NoteDuration::Eighth
    } else if ticks >= (q.saturating_mul(3)) / 16 {
        NoteDuration::Sixteenth
    } else {
        NoteDuration::ThirtySecond
    }
}

fn ticks_from_duration(duration: NoteDuration, dotted: bool) -> u64 {
    let q = PPQ;
    let base = match duration {
        NoteDuration::Whole => q.saturating_mul(4),
        NoteDuration::Half => q.saturating_mul(2),
        NoteDuration::Quarter => q,
        NoteDuration::Eighth => (q / 2).max(1),
        NoteDuration::Sixteenth => (q / 4).max(1),
        NoteDuration::ThirtySecond => (q / 8).max(1),
    };
    if dotted {
        base.saturating_add(base / 2).max(1)
    } else {
        base.max(1)
    }
}

pub fn optimize_midi_clip_to_tab(
    clip: &MidiClip,
    tuning: &model::StringTuningProfile,
    style: FingeringStylePreset,
    tempo_bpm: u16,
    title: &str,
) -> Result<(OptimizedFingeringSolution, TabDocument), GuitarFingeringTabError> {
    let tab_tuning = to_tab_tuning_profile(tuning);
    let inputs = midi_clip_to_fingering_inputs(clip);
    let solution = optimize_midi_fingering(&inputs, &tab_tuning, style.weights())?;

    let safe_tempo = tempo_bpm.clamp(20, 400);
    let mut doc = TabDocument::new(
        if title.trim().is_empty() {
            "吉他六线谱乐句"
        } else {
            title
        },
        tab_tuning,
        safe_tempo,
    );

    let ticks_per_measure = PPQ.saturating_mul(4);
    let mut measures_map: BTreeMap<u32, Vec<TabBeat>> = BTreeMap::new();
    let mut next_note_id = 1_u64;

    for (idx, input) in inputs.iter().enumerate() {
        let measure_number = (input.start_tick / ticks_per_measure) as u32 + 1;
        let beat_list = measures_map.entry(measure_number).or_default();
        let beat_index = beat_list.len() as u16;
        let positions = solution
            .assigned_positions
            .get(idx)
            .cloned()
            .unwrap_or_default();
        let mut tab_notes = Vec::with_capacity(positions.len());
        for pos in positions {
            let note = TabNoteEvent::new(next_note_id, pos.string_index, pos.fret);
            next_note_id = next_note_id.saturating_add(1);
            tab_notes.push(note);
        }
        let mut beat = TabBeat::new(
            beat_index,
            duration_from_ticks(input.duration_ticks),
            tab_notes,
        );
        if beat.notes.len() >= 3 {
            beat.strum = StrumDirection::Down;
        }
        beat_list.push(beat);
    }

    if measures_map.is_empty() {
        measures_map.insert(1, Vec::new());
    }

    for (measure_number, beats) in measures_map {
        let mut measure = TabMeasure::new(measure_number, 4, 4);
        measure.beats = beats;
        doc.measures.push(measure);
    }

    doc.validate()?;
    Ok((solution, doc))
}

#[must_use]
pub fn tab_document_to_midi_notes(
    doc: &TabDocument,
    tuning: &model::StringTuningProfile,
) -> Vec<MidiNote> {
    let mut out = Vec::new();
    let mut cursor_ticks = 0_u64;
    let mut next_id = 1_u64;

    for measure in &doc.measures {
        for beat in &measure.beats {
            let dur_ticks = ticks_from_duration(beat.duration, beat.dotted);
            let Ok(duration) = TickDuration::new(dur_ticks) else {
                continue;
            };
            for note in &beat.notes {
                if note.dead_note {
                    continue;
                }
                let pos = model::FretPosition {
                    string_index: note.position.string_index,
                    fret: note.position.fret,
                };
                let Some(midi_val) = tuning.pitch_at(pos) else {
                    continue;
                };
                let Ok(pitch) = MidiPitch::new(midi_val) else {
                    continue;
                };
                let Ok(velocity) = MidiVelocity::new(note.velocity.clamp(1, 127)) else {
                    continue;
                };
                out.push(MidiNote {
                    id: NoteId::new(next_id),
                    start_offset: Tick::new(cursor_ticks),
                    duration,
                    pitch,
                    velocity,
                    extra_fields: BTreeMap::new(),
                });
                next_id = next_id.saturating_add(1);
            }
            cursor_ticks = cursor_ticks.saturating_add(dur_ticks);
        }
    }

    out
}

pub fn sync_tab_metadata_with_notation(
    tab_doc: &mut TabDocument,
    notation_doc: &NotationDocument,
) -> TabNotationSyncSummary {
    if !notation_doc.title.trim().is_empty() && tab_doc.title.trim().is_empty() {
        tab_doc.title = notation_doc.title.clone();
    }
    let synced_chord_symbols = notation_doc.chord_symbols.len();
    tab_doc
        .metadata
        .insert("notation_title".to_string(), notation_doc.title.clone());
    tab_doc.metadata.insert(
        "notation_chord_count".to_string(),
        synced_chord_symbols.to_string(),
    );
    tab_doc.metadata.insert(
        "capo_fret".to_string(),
        tab_doc.tuning.capo_fret.to_string(),
    );

    TabNotationSyncSummary {
        title: tab_doc.title.clone(),
        capo_fret: tab_doc.tuning.capo_fret,
        measure_count: tab_doc.measures.len(),
        synced_chord_symbols,
    }
}
