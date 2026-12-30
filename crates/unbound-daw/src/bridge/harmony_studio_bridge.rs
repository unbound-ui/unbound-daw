use thiserror::Error;
use unbound_daw_core::harmony_assistant::{
    default_pad_bank_for_key, format_roman_numeral, load_harmony_assistant_state,
    render_pad_to_midi_notes, render_timeline_to_midi_notes, solve_voice_leading,
    suggest_next_chords, validate_harmony_chord, ChordPadSlot, ChordQuality, ChordSuggestion,
    HarmonicFunction, HarmonyAssistantState, HarmonyChord, HarmonyCommand, HarmonyError,
    HarmonyEventId, HarmonyHistory, HarmonyTimelineEvent, KeyMode, KeySignature, PadPlayMode,
    VoiceLeadingResult, CHORD_PAD_COUNT,
};
use unbound_daw_core::midi_fx::PitchClass;
use unbound_daw_core::model::{MidiNote, MidiVelocity, Project};
use unbound_daw_core::timebase::{Tick, TickDuration};
use unbound_daw_dsp::audio_to_harmony::{
    ChordLabel, EstimatedKey, HarmonyAnalysisResult, RecognizedChordQuality,
};

use crate::views::harmony_studio_ui::state::{
    ChordPadItem, ChordQuality as UiChordQuality, HarmonicFunction as UiHarmonicFunction,
    HarmonyChordSpec, HarmonyStudioState, KeyMode as UiKeyMode, KeySignature as UiKeySignature,
    PadPlayMode as UiPadPlayMode, PitchClass as UiPitchClass, VoiceLeadingLink,
    VoiceLeadingSummary,
};

#[derive(Debug, Error, Clone, PartialEq)]
pub enum HarmonyBridgeError {
    #[error(transparent)]
    Core(#[from] HarmonyError),
    #[error("scale lock is active for {locked_key:?}; cannot switch to {attempted_key:?}")]
    ScaleLocked {
        locked_key: KeySignature,
        attempted_key: KeySignature,
    },
    #[error("invalid pad index {index}; expected 0..{max}")]
    InvalidPadIndex { index: u8, max: usize },
    #[error("invalid ticks_per_second {0}; must be finite and positive")]
    InvalidTicksPerSecond(f64),
    #[error("invalid chord suggestion")]
    EmptySuggestion,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HarmonyBridgeSnapshot {
    pub key: KeySignature,
    pub scale_lock_enabled: bool,
    pub timeline_event_count: usize,
    pub undo_len: usize,
    pub redo_len: usize,
}

pub struct HarmonyStudioBridge {
    history: HarmonyHistory,
    scale_lock_enabled: bool,
    locked_key: KeySignature,
}

impl Default for HarmonyStudioBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl HarmonyStudioBridge {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            history: HarmonyHistory::new(),
            scale_lock_enabled: false,
            locked_key: KeySignature::new(PitchClass::C, KeyMode::Major),
        }
    }

    #[must_use]
    pub const fn is_scale_locked(&self) -> bool {
        self.scale_lock_enabled
    }

    #[must_use]
    pub const fn locked_key(&self) -> KeySignature {
        self.locked_key
    }

    #[must_use]
    pub fn history_status(&self) -> (usize, usize) {
        (self.history.undo_len(), self.history.redo_len())
    }

    pub fn snapshot(&self, project: &Project) -> Result<HarmonyBridgeSnapshot, HarmonyBridgeError> {
        let state = load_harmony_assistant_state(project)?;
        Ok(HarmonyBridgeSnapshot {
            key: state.key,
            scale_lock_enabled: self.scale_lock_enabled,
            timeline_event_count: state.timeline_chords.len(),
            undo_len: self.history.undo_len(),
            redo_len: self.history.redo_len(),
        })
    }

    pub fn load_from_project(
        &mut self,
        project: &Project,
        ui_state: &mut HarmonyStudioState,
    ) -> Result<(), HarmonyBridgeError> {
        let state = load_harmony_assistant_state(project)?;
        self.locked_key = state.key;
        apply_core_state_to_ui(&state, ui_state);
        Ok(())
    }

    pub fn set_scale_lock(
        &mut self,
        enabled: bool,
        project: &Project,
    ) -> Result<KeySignature, HarmonyBridgeError> {
        if enabled {
            let state = load_harmony_assistant_state(project)?;
            self.locked_key = state.key;
        }
        self.scale_lock_enabled = enabled;
        Ok(self.locked_key)
    }

    pub fn set_key(
        &mut self,
        project: &mut Project,
        ui_state: &mut HarmonyStudioState,
        key: KeySignature,
        repopulate_pads: bool,
    ) -> Result<(), HarmonyBridgeError> {
        if self.scale_lock_enabled && key != self.locked_key {
            return Err(HarmonyBridgeError::ScaleLocked {
                locked_key: self.locked_key,
                attempted_key: key,
            });
        }
        let command = HarmonyCommand::SetKey {
            key,
            repopulate_pads,
        };
        let record = self.history.apply(project, &command)?;
        self.locked_key = record.after_state.key;
        apply_core_state_to_ui(&record.after_state, ui_state);
        Ok(())
    }

    #[must_use]
    pub fn is_chord_diatonic(&self, chord: &HarmonyChord) -> bool {
        let scale = scale_pitch_class_mask(self.locked_key);
        let pcs = chord.pitch_classes();
        if pcs.is_empty() {
            return false;
        }
        pcs.iter()
            .take(3)
            .all(|pc| (scale & (1u16 << u16::from(core_pc_to_semitone(*pc)))) != 0)
    }

    #[must_use]
    pub fn clamp_chord_to_locked_key(&self, chord: &HarmonyChord) -> HarmonyChord {
        if !self.scale_lock_enabled || self.is_chord_diatonic(chord) {
            return chord.clone();
        }
        let snapped_root = snap_pitch_class_to_key(chord.root, self.locked_key);
        let quality = diatonic_quality_for_root(snapped_root, self.locked_key, chord.quality);
        let mut out = HarmonyChord::new(snapped_root, quality);
        out.inversion = chord.inversion;
        out.slash_bass = chord
            .slash_bass
            .map(|bass| snap_pitch_class_to_key(bass, self.locked_key));
        out.canonicalize();
        out
    }

    pub fn sync_timeline_from_analysis(
        &mut self,
        project: &mut Project,
        ui_state: &mut HarmonyStudioState,
        analysis: &HarmonyAnalysisResult,
        ticks_per_second: f64,
        next_event_id_start: u64,
    ) -> Result<usize, HarmonyBridgeError> {
        if !ticks_per_second.is_finite() || ticks_per_second <= 0.0 {
            return Err(HarmonyBridgeError::InvalidTicksPerSecond(ticks_per_second));
        }

        let mut events = Vec::new();
        let mut next_id = next_event_id_start.max(1);
        for segment in &analysis.segments {
            let Some(raw_chord) = chord_label_to_core_chord(segment.chord) else {
                continue;
            };
            let chord = self.clamp_chord_to_locked_key(&raw_chord);
            validate_harmony_chord(&chord)?;

            let start_sec = if segment.start_sec.is_finite() {
                segment.start_sec.max(0.0)
            } else {
                0.0
            };
            let end_sec = if segment.end_sec.is_finite() {
                segment.end_sec.max(start_sec)
            } else {
                start_sec
            };
            let start_ticks = (start_sec * ticks_per_second).round().max(0.0) as u64;
            let end_ticks = (end_sec * ticks_per_second).round().max(start_ticks as f64) as u64;
            let dur_ticks = end_ticks.saturating_sub(start_ticks).max(1);

            events.push(HarmonyTimelineEvent {
                id: HarmonyEventId::new(next_id),
                start_tick: Tick::new(start_ticks),
                duration: TickDuration::new(dur_ticks),
                chord,
                voicing_override: None,
            });
            next_id = next_id.saturating_add(1);
        }

        let count = events.len();
        let replace_cmd = HarmonyCommand::ReplaceTimelineChords { events };
        let mut last_state = self.history.apply(project, &replace_cmd)?.after_state;

        if !self.scale_lock_enabled && analysis.estimated_key.correlation.is_finite() {
            let detected_key = estimated_key_to_core(analysis.estimated_key);
            if detected_key != last_state.key {
                let key_cmd = HarmonyCommand::SetKey {
                    key: detected_key,
                    repopulate_pads: false,
                };
                last_state = self.history.apply(project, &key_cmd)?.after_state;
                self.locked_key = detected_key;
            }
        }

        apply_core_state_to_ui(&last_state, ui_state);
        Ok(count)
    }

    pub fn upsert_timeline_chord(
        &mut self,
        project: &mut Project,
        mut event: HarmonyTimelineEvent,
    ) -> Result<HarmonyEventId, HarmonyBridgeError> {
        event.chord = self.clamp_chord_to_locked_key(&event.chord);
        validate_harmony_chord(&event.chord)?;
        let id = event.id;
        let command = HarmonyCommand::UpsertTimelineChord { event };
        self.history.apply(project, &command)?;
        Ok(id)
    }

    pub fn remove_timeline_chord(
        &mut self,
        project: &mut Project,
        event_id: HarmonyEventId,
    ) -> Result<(), HarmonyBridgeError> {
        let command = HarmonyCommand::RemoveTimelineChord { event_id };
        self.history.apply(project, &command)?;
        Ok(())
    }

    pub fn export_timeline_midi_notes(
        &self,
        project: &Project,
        velocity: MidiVelocity,
    ) -> Result<Vec<MidiNote>, HarmonyBridgeError> {
        let state = load_harmony_assistant_state(project)?;
        Ok(render_timeline_to_midi_notes(
            &state.timeline_chords,
            &state.voice_leading,
            velocity,
        ))
    }

    pub fn sync_pad_bank_to_ui(
        &self,
        project: &Project,
        ui_state: &mut HarmonyStudioState,
    ) -> Result<(), HarmonyBridgeError> {
        let state = load_harmony_assistant_state(project)?;
        apply_core_state_to_ui(&state, ui_state);
        Ok(())
    }

    pub fn sync_ui_to_pad_bank(
        &mut self,
        project: &mut Project,
        ui_state: &HarmonyStudioState,
    ) -> Result<(), HarmonyBridgeError> {
        let state = load_harmony_assistant_state(project)?;
        let mut chords = Vec::with_capacity(CHORD_PAD_COUNT);
        for pad in &ui_state.pads {
            let core_chord = ui_spec_to_core_chord(&pad.chord);
            chords.push(self.clamp_chord_to_locked_key(&core_chord));
        }
        let command = HarmonyCommand::ApplyProgressionToPads {
            chords,
            start_pad_index: 0,
        };
        let record = self.history.apply(project, &command)?;
        if !self.scale_lock_enabled {
            let ui_key = ui_key_to_core(ui_state.key);
            if ui_key != state.key {
                let key_cmd = HarmonyCommand::SetKey {
                    key: ui_key,
                    repopulate_pads: false,
                };
                self.history.apply(project, &key_cmd)?;
                self.locked_key = ui_key;
            }
        }
        let _ = record;
        Ok(())
    }

    pub fn suggest_next(
        &self,
        project: &Project,
        prev_chord: Option<&HarmonyChord>,
    ) -> Result<Vec<ChordSuggestion>, HarmonyBridgeError> {
        let state = load_harmony_assistant_state(project)?;
        let effective_key = if self.scale_lock_enabled {
            self.locked_key
        } else {
            state.key
        };
        let prev_voicing = if state.last_voicing.is_empty() {
            None
        } else {
            Some(state.last_voicing.as_slice())
        };
        let mut suggestions = suggest_next_chords(
            effective_key,
            prev_chord,
            prev_voicing,
            &state.voice_leading,
        );
        if self.scale_lock_enabled {
            suggestions.retain(|s| self.is_chord_diatonic(&s.chord));
        }
        Ok(suggestions)
    }

    pub fn apply_suggestion_to_pad(
        &mut self,
        project: &mut Project,
        ui_state: &mut HarmonyStudioState,
        suggestion: &ChordSuggestion,
        pad_index: u8,
    ) -> Result<VoiceLeadingResult, HarmonyBridgeError> {
        let idx = usize::from(pad_index);
        if idx >= CHORD_PAD_COUNT {
            return Err(HarmonyBridgeError::InvalidPadIndex {
                index: pad_index,
                max: CHORD_PAD_COUNT,
            });
        }
        let state = load_harmony_assistant_state(project)?;
        let target_chord = self.clamp_chord_to_locked_key(&suggestion.chord);
        validate_harmony_chord(&target_chord)?;

        let vl = solve_voice_leading(&state.last_voicing, &target_chord, &state.voice_leading);
        let existing_slot = &state.pad_bank.slots[idx];
        let mut new_slot = ChordPadSlot::new(pad_index, target_chord.clone(), suggestion.function);
        new_slot.octave_shift = existing_slot.octave_shift;
        new_slot.play_mode = existing_slot.play_mode;
        new_slot.voicing_override = Some(vl.voicing.clone());

        let command = HarmonyCommand::AssignPad {
            pad_index,
            slot: new_slot,
        };
        let record = self.history.apply(project, &command)?;
        apply_core_state_to_ui(&record.after_state, ui_state);
        ui_state.active_pad_index = Some(idx);
        ui_state.pads[idx].last_semitone_distance = Some(vl.total_semitone_distance);
        ui_state.last_voice_leading = core_vl_to_ui_summary(&state.last_voicing, &vl);
        Ok(vl)
    }

    #[allow(clippy::too_many_arguments)]
    pub fn apply_suggestion_to_timeline(
        &mut self,
        project: &mut Project,
        ui_state: &mut HarmonyStudioState,
        suggestion: &ChordSuggestion,
        event_id: HarmonyEventId,
        start_tick: Tick,
        duration: TickDuration,
    ) -> Result<VoiceLeadingResult, HarmonyBridgeError> {
        let state = load_harmony_assistant_state(project)?;
        let target_chord = self.clamp_chord_to_locked_key(&suggestion.chord);
        validate_harmony_chord(&target_chord)?;

        let vl = solve_voice_leading(&state.last_voicing, &target_chord, &state.voice_leading);
        let event = HarmonyTimelineEvent {
            id: event_id,
            start_tick,
            duration,
            chord: target_chord,
            voicing_override: Some(vl.voicing.clone()),
        };
        let command = HarmonyCommand::UpsertTimelineChord { event };
        let record = self.history.apply(project, &command)?;
        apply_core_state_to_ui(&record.after_state, ui_state);
        ui_state.last_voice_leading = core_vl_to_ui_summary(&state.last_voicing, &vl);
        Ok(vl)
    }

    pub fn render_pad_notes(
        &self,
        project: &Project,
        pad_index: u8,
        start_tick: Tick,
        duration: TickDuration,
        velocity: MidiVelocity,
    ) -> Result<(Vec<MidiNote>, Vec<u8>), HarmonyBridgeError> {
        let idx = usize::from(pad_index);
        if idx >= CHORD_PAD_COUNT {
            return Err(HarmonyBridgeError::InvalidPadIndex {
                index: pad_index,
                max: CHORD_PAD_COUNT,
            });
        }
        let state = load_harmony_assistant_state(project)?;
        let prev = if state.last_voicing.is_empty() {
            None
        } else {
            Some(state.last_voicing.as_slice())
        };
        Ok(render_pad_to_midi_notes(
            &state.pad_bank.slots[idx],
            prev,
            &state.voice_leading,
            start_tick,
            duration,
            velocity,
        ))
    }

    pub fn reset_pad_bank_to_key(
        &mut self,
        project: &mut Project,
        ui_state: &mut HarmonyStudioState,
    ) -> Result<(), HarmonyBridgeError> {
        let state = load_harmony_assistant_state(project)?;
        let bank = default_pad_bank_for_key(state.key);
        let chords: Vec<HarmonyChord> = bank.slots.iter().map(|s| s.chord.clone()).collect();
        let command = HarmonyCommand::ApplyProgressionToPads {
            chords,
            start_pad_index: 0,
        };
        let record = self.history.apply(project, &command)?;
        apply_core_state_to_ui(&record.after_state, ui_state);
        Ok(())
    }

    pub fn undo(
        &mut self,
        project: &mut Project,
        ui_state: &mut HarmonyStudioState,
    ) -> Result<bool, HarmonyBridgeError> {
        let Some(record) = self.history.undo(project)? else {
            return Ok(false);
        };
        self.locked_key = record.before_state.key;
        apply_core_state_to_ui(&record.before_state, ui_state);
        Ok(true)
    }

    pub fn redo(
        &mut self,
        project: &mut Project,
        ui_state: &mut HarmonyStudioState,
    ) -> Result<bool, HarmonyBridgeError> {
        let Some(record) = self.history.redo(project)? else {
            return Ok(false);
        };
        self.locked_key = record.after_state.key;
        apply_core_state_to_ui(&record.after_state, ui_state);
        Ok(true)
    }
}

pub const fn core_pc_to_semitone(pc: PitchClass) -> u8 {
    match pc {
        PitchClass::C => 0,
        PitchClass::CSharp => 1,
        PitchClass::D => 2,
        PitchClass::DSharp => 3,
        PitchClass::E => 4,
        PitchClass::F => 5,
        PitchClass::FSharp => 6,
        PitchClass::G => 7,
        PitchClass::GSharp => 8,
        PitchClass::A => 9,
        PitchClass::ASharp => 10,
        PitchClass::B => 11,
    }
}

pub const fn semitone_to_core_pc(semi: u8) -> PitchClass {
    match semi % 12 {
        0 => PitchClass::C,
        1 => PitchClass::CSharp,
        2 => PitchClass::D,
        3 => PitchClass::DSharp,
        4 => PitchClass::E,
        5 => PitchClass::F,
        6 => PitchClass::FSharp,
        7 => PitchClass::G,
        8 => PitchClass::GSharp,
        9 => PitchClass::A,
        10 => PitchClass::ASharp,
        _ => PitchClass::B,
    }
}

pub const fn core_pc_to_ui(pc: PitchClass) -> UiPitchClass {
    match pc {
        PitchClass::C => UiPitchClass::C,
        PitchClass::CSharp => UiPitchClass::Cs,
        PitchClass::D => UiPitchClass::D,
        PitchClass::DSharp => UiPitchClass::Ds,
        PitchClass::E => UiPitchClass::E,
        PitchClass::F => UiPitchClass::F,
        PitchClass::FSharp => UiPitchClass::Fs,
        PitchClass::G => UiPitchClass::G,
        PitchClass::GSharp => UiPitchClass::Gs,
        PitchClass::A => UiPitchClass::A,
        PitchClass::ASharp => UiPitchClass::As,
        PitchClass::B => UiPitchClass::B,
    }
}

pub const fn ui_pc_to_core(pc: UiPitchClass) -> PitchClass {
    match pc {
        UiPitchClass::C => PitchClass::C,
        UiPitchClass::Cs => PitchClass::CSharp,
        UiPitchClass::D => PitchClass::D,
        UiPitchClass::Ds => PitchClass::DSharp,
        UiPitchClass::E => PitchClass::E,
        UiPitchClass::F => PitchClass::F,
        UiPitchClass::Fs => PitchClass::FSharp,
        UiPitchClass::G => PitchClass::G,
        UiPitchClass::Gs => PitchClass::GSharp,
        UiPitchClass::A => PitchClass::A,
        UiPitchClass::As => PitchClass::ASharp,
        UiPitchClass::B => PitchClass::B,
    }
}

pub const fn core_key_mode_to_ui(mode: KeyMode) -> UiKeyMode {
    match mode {
        KeyMode::Major | KeyMode::Mixolydian => UiKeyMode::Major,
        KeyMode::NaturalMinor | KeyMode::HarmonicMinor | KeyMode::Dorian => UiKeyMode::Minor,
    }
}

pub const fn ui_key_mode_to_core(mode: UiKeyMode) -> KeyMode {
    match mode {
        UiKeyMode::Major => KeyMode::Major,
        UiKeyMode::Minor => KeyMode::NaturalMinor,
    }
}

pub const fn core_key_to_ui(key: KeySignature) -> UiKeySignature {
    UiKeySignature::new(core_pc_to_ui(key.tonic), core_key_mode_to_ui(key.mode))
}

pub const fn ui_key_to_core(key: UiKeySignature) -> KeySignature {
    KeySignature::new(ui_pc_to_core(key.tonic), ui_key_mode_to_core(key.mode))
}

pub const fn core_quality_to_ui(quality: ChordQuality) -> UiChordQuality {
    match quality {
        ChordQuality::Major => UiChordQuality::Major,
        ChordQuality::Minor => UiChordQuality::Minor,
        ChordQuality::Augmented => UiChordQuality::Augmented,
        ChordQuality::Diminished => UiChordQuality::Diminished,
        ChordQuality::Sus2 => UiChordQuality::Sus2,
        ChordQuality::Sus4 => UiChordQuality::Sus4,
        ChordQuality::Major7 => UiChordQuality::Major7,
        ChordQuality::Minor7 => UiChordQuality::Minor7,
        ChordQuality::Dominant7 => UiChordQuality::Dominant7,
        ChordQuality::HalfDiminished7 => UiChordQuality::HalfDiminished7,
        ChordQuality::Ninth => UiChordQuality::Ninth,
    }
}

pub const fn ui_quality_to_core(quality: UiChordQuality) -> ChordQuality {
    match quality {
        UiChordQuality::Major => ChordQuality::Major,
        UiChordQuality::Minor => ChordQuality::Minor,
        UiChordQuality::Augmented => ChordQuality::Augmented,
        UiChordQuality::Diminished => ChordQuality::Diminished,
        UiChordQuality::Sus2 => ChordQuality::Sus2,
        UiChordQuality::Sus4 => ChordQuality::Sus4,
        UiChordQuality::Major7 => ChordQuality::Major7,
        UiChordQuality::Minor7 => ChordQuality::Minor7,
        UiChordQuality::Dominant7 => ChordQuality::Dominant7,
        UiChordQuality::HalfDiminished7 => ChordQuality::HalfDiminished7,
        UiChordQuality::Ninth => ChordQuality::Ninth,
    }
}

pub const fn core_function_to_ui(func: HarmonicFunction) -> UiHarmonicFunction {
    match func {
        HarmonicFunction::Tonic => UiHarmonicFunction::Tonic,
        HarmonicFunction::Subdominant => UiHarmonicFunction::Subdominant,
        HarmonicFunction::Dominant => UiHarmonicFunction::Dominant,
        HarmonicFunction::Borrowed => UiHarmonicFunction::Borrowed,
        HarmonicFunction::SecondaryDominant => UiHarmonicFunction::SecondaryDominant,
    }
}

pub const fn ui_function_to_core(func: UiHarmonicFunction) -> HarmonicFunction {
    match func {
        UiHarmonicFunction::Tonic => HarmonicFunction::Tonic,
        UiHarmonicFunction::Subdominant => HarmonicFunction::Subdominant,
        UiHarmonicFunction::Dominant => HarmonicFunction::Dominant,
        UiHarmonicFunction::Borrowed => HarmonicFunction::Borrowed,
        UiHarmonicFunction::SecondaryDominant => HarmonicFunction::SecondaryDominant,
    }
}

pub const fn core_play_mode_to_ui(mode: PadPlayMode) -> UiPadPlayMode {
    match mode {
        PadPlayMode::BlockChord { .. } => UiPadPlayMode::BlockChord,
        PadPlayMode::Arpeggio { .. } => UiPadPlayMode::Arpeggio,
        PadPlayMode::Strum { .. } => UiPadPlayMode::Strum,
        PadPlayMode::RhythmPattern { .. } => UiPadPlayMode::RhythmPattern,
    }
}

pub const fn recognized_quality_to_core(quality: RecognizedChordQuality) -> ChordQuality {
    match quality {
        RecognizedChordQuality::Major => ChordQuality::Major,
        RecognizedChordQuality::Minor => ChordQuality::Minor,
        RecognizedChordQuality::Major7 => ChordQuality::Major7,
        RecognizedChordQuality::Minor7 => ChordQuality::Minor7,
        RecognizedChordQuality::Dominant7 => ChordQuality::Dominant7,
        RecognizedChordQuality::HalfDiminished7 => ChordQuality::HalfDiminished7,
    }
}

pub fn chord_label_to_core_chord(label: ChordLabel) -> Option<HarmonyChord> {
    match label {
        ChordLabel::NoChord => None,
        ChordLabel::Chord { root, quality } => Some(HarmonyChord::new(
            semitone_to_core_pc(root),
            recognized_quality_to_core(quality),
        )),
    }
}

pub const fn estimated_key_to_core(estimated: EstimatedKey) -> KeySignature {
    let mode = if estimated.is_minor {
        KeyMode::NaturalMinor
    } else {
        KeyMode::Major
    };
    KeySignature::new(semitone_to_core_pc(estimated.tonic), mode)
}

pub const fn core_chord_to_ui_spec(chord: &HarmonyChord) -> HarmonyChordSpec {
    let slash_bass = match chord.slash_bass {
        Some(pc) => Some(core_pc_to_ui(pc)),
        None => None,
    };
    HarmonyChordSpec {
        root: core_pc_to_ui(chord.root),
        quality: core_quality_to_ui(chord.quality),
        inversion: chord.inversion,
        slash_bass,
    }
}

pub fn ui_spec_to_core_chord(spec: &HarmonyChordSpec) -> HarmonyChord {
    let mut chord = HarmonyChord::new(ui_pc_to_core(spec.root), ui_quality_to_core(spec.quality));
    chord.inversion = spec.inversion;
    chord.slash_bass = spec.slash_bass.map(ui_pc_to_core);
    chord.canonicalize();
    chord
}

pub fn core_vl_to_ui_summary(
    prev_voicing: &[u8],
    result: &VoiceLeadingResult,
) -> VoiceLeadingSummary {
    let mut links = Vec::with_capacity(result.voicing.len());
    for (idx, &to_midi) in result.voicing.iter().enumerate() {
        let from_midi = prev_voicing.get(idx).copied().unwrap_or(to_midi);
        let semitone_delta = result.per_voice_deltas.get(idx).copied().unwrap_or(0);
        links.push(VoiceLeadingLink {
            from_midi,
            to_midi,
            semitone_delta,
            is_common_tone: semitone_delta == 0 && prev_voicing.contains(&to_midi),
        });
    }
    VoiceLeadingSummary {
        prev_voicing: prev_voicing.to_vec(),
        curr_voicing: result.voicing.clone(),
        links,
        total_semitone_distance: result.total_semitone_distance,
        common_tones: result.common_tones,
        avoided_parallels: result.avoided_parallels,
    }
}

fn apply_core_state_to_ui(state: &HarmonyAssistantState, ui_state: &mut HarmonyStudioState) {
    ui_state.key = core_key_to_ui(state.key);
    for (idx, slot) in state.pad_bank.slots.iter().enumerate() {
        if idx >= CHORD_PAD_COUNT {
            break;
        }
        let roman = format_roman_numeral(&slot.chord, state.key);
        ui_state.pads[idx] = ChordPadItem {
            index: idx,
            chord: core_chord_to_ui_spec(&slot.chord),
            function: core_function_to_ui(slot.function),
            roman_numeral: roman,
            play_mode: core_play_mode_to_ui(slot.play_mode),
            last_semitone_distance: ui_state.pads[idx].last_semitone_distance,
        };
    }
    if !state.last_voicing.is_empty() {
        let prev = ui_state.last_voice_leading.curr_voicing.clone();
        let active_chord = ui_state
            .active_pad_index
            .and_then(|i| state.pad_bank.slots.get(i))
            .map(|s| &s.chord)
            .unwrap_or(&state.pad_bank.slots[0].chord);
        let vl = solve_voice_leading(&prev, active_chord, &state.voice_leading);
        ui_state.last_voice_leading = core_vl_to_ui_summary(&prev, &vl);
    }
}

fn scale_pitch_class_mask(key: KeySignature) -> u16 {
    let tonic = core_pc_to_semitone(key.tonic);
    let mut mask = 0u16;
    for interval in key.mode.scale_intervals() {
        let pc = (tonic + interval) % 12;
        mask |= 1u16 << u16::from(pc);
    }
    mask
}

fn snap_pitch_class_to_key(pc: PitchClass, key: KeySignature) -> PitchClass {
    let target = core_pc_to_semitone(pc);
    let mask = scale_pitch_class_mask(key);
    if (mask & (1u16 << u16::from(target))) != 0 {
        return pc;
    }
    for delta in 1u8..=6u8 {
        let down = (target + 12 - delta) % 12;
        if (mask & (1u16 << u16::from(down))) != 0 {
            return semitone_to_core_pc(down);
        }
        let up = (target + delta) % 12;
        if (mask & (1u16 << u16::from(up))) != 0 {
            return semitone_to_core_pc(up);
        }
    }
    key.tonic
}

fn diatonic_quality_for_root(
    root: PitchClass,
    key: KeySignature,
    preferred: ChordQuality,
) -> ChordQuality {
    let mask = scale_pitch_class_mask(key);
    let root_semi = core_pc_to_semitone(root);
    let third_major = (root_semi + 4) % 12;
    let third_minor = (root_semi + 3) % 12;
    let fifth_perf = (root_semi + 7) % 12;
    let fifth_dim = (root_semi + 6) % 12;
    let has_maj3 = (mask & (1u16 << u16::from(third_major))) != 0;
    let has_min3 = (mask & (1u16 << u16::from(third_minor))) != 0;
    let has_p5 = (mask & (1u16 << u16::from(fifth_perf))) != 0;
    let has_dim5 = (mask & (1u16 << u16::from(fifth_dim))) != 0;

    if has_maj3 && has_p5 {
        return if matches!(preferred, ChordQuality::Major7 | ChordQuality::Dominant7) {
            preferred
        } else {
            ChordQuality::Major
        };
    }
    if has_min3 && has_p5 {
        return if matches!(preferred, ChordQuality::Minor7) {
            ChordQuality::Minor7
        } else {
            ChordQuality::Minor
        };
    }
    if has_min3 && has_dim5 {
        return if matches!(preferred, ChordQuality::HalfDiminished7) {
            ChordQuality::HalfDiminished7
        } else {
            ChordQuality::Diminished
        };
    }
    preferred
}

#[cfg(test)]
mod tests {
    use super::*;
    use unbound_daw_core::model::NonEmptyString;
    use unbound_daw_core::timebase::Timebase;
    use unbound_daw_dsp::audio_to_harmony::HarmonyChordSegment;
    use unbound_ui::studio_theme::StudioThemeId;

    fn make_project() -> Project {
        let name = NonEmptyString::new("Harmony Bridge Test".to_string())
            .unwrap_or_else(|_| unreachable!());
        Project::new(name, Timebase::default())
    }

    fn make_ui() -> HarmonyStudioState {
        HarmonyStudioState::new(StudioThemeId::MidnightStudio)
    }

    fn make_velocity(val: u8) -> MidiVelocity {
        MidiVelocity::new(val).unwrap_or_else(|_| unreachable!())
    }

    #[test]
    fn dto_round_trip_conversions() {
        for semi in 0u8..12u8 {
            let core_pc = semitone_to_core_pc(semi);
            assert_eq!(core_pc_to_semitone(core_pc), semi);
            assert_eq!(ui_pc_to_core(core_pc_to_ui(core_pc)), core_pc);
        }
        for quality in ChordQuality::ALL {
            assert_eq!(ui_quality_to_core(core_quality_to_ui(quality)), quality);
        }
        for func in HarmonicFunction::ALL {
            assert_eq!(ui_function_to_core(core_function_to_ui(func)), func);
        }
        assert_eq!(
            ui_key_mode_to_core(core_key_mode_to_ui(KeyMode::Major)),
            KeyMode::Major
        );
        assert_eq!(
            ui_key_mode_to_core(core_key_mode_to_ui(KeyMode::NaturalMinor)),
            KeyMode::NaturalMinor
        );
    }

    #[test]
    fn load_and_sync_pad_bank_with_ui_state() {
        let mut bridge = HarmonyStudioBridge::new();
        let mut project = make_project();
        let mut ui = make_ui();

        assert!(bridge.load_from_project(&project, &mut ui).is_ok());
        assert_eq!(
            ui.key,
            UiKeySignature::new(UiPitchClass::C, UiKeyMode::Major)
        );
        assert_eq!(ui.pads.len(), CHORD_PAD_COUNT);

        let g_major = KeySignature::new(PitchClass::G, KeyMode::Major);
        assert!(bridge.set_key(&mut project, &mut ui, g_major, true).is_ok());
        assert_eq!(
            ui.key,
            UiKeySignature::new(UiPitchClass::G, UiKeyMode::Major)
        );
        assert_eq!(ui.pads[0].chord.root, UiPitchClass::G);
    }

    #[test]
    fn scale_lock_blocks_key_change_and_allows_when_unlocked() {
        let mut bridge = HarmonyStudioBridge::new();
        let mut project = make_project();
        let mut ui = make_ui();

        let locked = bridge.set_scale_lock(true, &project);
        assert_eq!(locked, Ok(KeySignature::new(PitchClass::C, KeyMode::Major)));
        assert!(bridge.is_scale_locked());

        let d_major = KeySignature::new(PitchClass::D, KeyMode::Major);
        let err = bridge.set_key(&mut project, &mut ui, d_major, true);
        assert!(matches!(err, Err(HarmonyBridgeError::ScaleLocked { .. })));

        assert!(bridge.set_scale_lock(false, &project).is_ok());
        assert!(bridge.set_key(&mut project, &mut ui, d_major, true).is_ok());
        assert_eq!(bridge.locked_key(), d_major);
    }

    #[test]
    fn scale_lock_clamps_non_diatonic_chord_to_key() {
        let mut bridge = HarmonyStudioBridge::new();
        let project = make_project();
        assert!(bridge.set_scale_lock(true, &project).is_ok());

        let c_maj = HarmonyChord::new(PitchClass::C, ChordQuality::Major);
        assert!(bridge.is_chord_diatonic(&c_maj));
        assert_eq!(bridge.clamp_chord_to_locked_key(&c_maj), c_maj);

        let cs_maj = HarmonyChord::new(PitchClass::CSharp, ChordQuality::Major);
        assert!(!bridge.is_chord_diatonic(&cs_maj));
        let clamped = bridge.clamp_chord_to_locked_key(&cs_maj);
        assert!(bridge.is_chord_diatonic(&clamped));
    }

    #[test]
    fn sync_timeline_from_audio_analysis_with_and_without_scale_lock() {
        let mut bridge = HarmonyStudioBridge::new();
        let mut project = make_project();
        let mut ui = make_ui();

        let analysis = HarmonyAnalysisResult {
            sample_rate_hz: 48_000,
            estimated_tuning_cents: 0.0,
            estimated_bpm: 120.0,
            estimated_key: EstimatedKey {
                tonic: 7,
                is_minor: false,
                correlation: 0.9,
            },
            beat_chords: Vec::new(),
            segments: vec![
                HarmonyChordSegment {
                    chord: ChordLabel::NoChord,
                    start_beat: 0,
                    end_beat: 1,
                    start_sample: 0,
                    end_sample: 24_000,
                    start_sec: 0.0,
                    end_sec: 0.5,
                    confidence: 0.5,
                },
                HarmonyChordSegment {
                    chord: ChordLabel::chord(7, RecognizedChordQuality::Major),
                    start_beat: 1,
                    end_beat: 5,
                    start_sample: 24_000,
                    end_sample: 120_000,
                    start_sec: 0.5,
                    end_sec: 2.5,
                    confidence: 0.95,
                },
                HarmonyChordSegment {
                    chord: ChordLabel::chord(4, RecognizedChordQuality::Minor),
                    start_beat: 5,
                    end_beat: 9,
                    start_sample: 120_000,
                    end_sample: 216_000,
                    start_sec: 2.5,
                    end_sec: 4.5,
                    confidence: 0.92,
                },
            ],
        };

        assert!(matches!(
            bridge.sync_timeline_from_analysis(&mut project, &mut ui, &analysis, 0.0, 1),
            Err(HarmonyBridgeError::InvalidTicksPerSecond(_))
        ));

        let inserted = bridge
            .sync_timeline_from_analysis(&mut project, &mut ui, &analysis, 1920.0, 1)
            .unwrap_or(0);
        assert_eq!(inserted, 2);
        assert_eq!(
            ui.key,
            UiKeySignature::new(UiPitchClass::G, UiKeyMode::Major)
        );

        assert!(bridge.set_scale_lock(true, &project).is_ok());
        let snap = bridge.snapshot(&project);
        assert!(matches!(snap, Ok(s) if s.timeline_event_count == 2 && s.scale_lock_enabled));
    }

    #[test]
    fn upsert_remove_and_export_timeline_midi_notes() {
        let mut bridge = HarmonyStudioBridge::new();
        let mut project = make_project();

        let id = HarmonyEventId::new(42);
        let event = HarmonyTimelineEvent {
            id,
            start_tick: Tick::new(0),
            duration: TickDuration::new(1920),
            chord: HarmonyChord::new(PitchClass::C, ChordQuality::Major),
            voicing_override: None,
        };
        assert_eq!(bridge.upsert_timeline_chord(&mut project, event), Ok(id));

        let notes = bridge
            .export_timeline_midi_notes(&project, make_velocity(100))
            .unwrap_or_default();
        assert!(notes.len() >= 3);

        assert!(bridge.remove_timeline_chord(&mut project, id).is_ok());
        let after_remove = bridge
            .export_timeline_midi_notes(&project, make_velocity(100))
            .unwrap_or_default();
        assert!(after_remove.is_empty());
    }

    #[test]
    fn suggest_next_respects_scale_lock_filter() {
        let mut bridge = HarmonyStudioBridge::new();
        let project = make_project();
        let prev = HarmonyChord::new(PitchClass::C, ChordQuality::Major);

        let unlocked = bridge
            .suggest_next(&project, Some(&prev))
            .unwrap_or_default();
        assert!(!unlocked.is_empty());

        assert!(bridge.set_scale_lock(true, &project).is_ok());
        let locked = bridge
            .suggest_next(&project, Some(&prev))
            .unwrap_or_default();
        assert!(!locked.is_empty());
        assert!(locked.iter().all(|s| bridge.is_chord_diatonic(&s.chord)));
        assert!(locked.len() <= unlocked.len());
    }

    #[test]
    fn apply_suggestion_to_pad_updates_core_and_ui_voice_leading() {
        let mut bridge = HarmonyStudioBridge::new();
        let mut project = make_project();
        let mut ui = make_ui();

        let prev = HarmonyChord::new(PitchClass::C, ChordQuality::Major);
        let suggestions = bridge
            .suggest_next(&project, Some(&prev))
            .unwrap_or_default();
        assert!(!suggestions.is_empty());

        let invalid = bridge.apply_suggestion_to_pad(&mut project, &mut ui, &suggestions[0], 16);
        assert!(matches!(
            invalid,
            Err(HarmonyBridgeError::InvalidPadIndex { .. })
        ));

        let vl = bridge.apply_suggestion_to_pad(&mut project, &mut ui, &suggestions[0], 3);
        assert!(vl.is_ok());
        assert_eq!(ui.active_pad_index, Some(3));
        assert!(ui.pads[3].last_semitone_distance.is_some());
    }

    #[test]
    fn apply_suggestion_to_timeline_and_render_pad_notes() {
        let mut bridge = HarmonyStudioBridge::new();
        let mut project = make_project();
        let mut ui = make_ui();

        let suggestions = bridge.suggest_next(&project, None).unwrap_or_default();
        assert!(!suggestions.is_empty());

        let vl = bridge.apply_suggestion_to_timeline(
            &mut project,
            &mut ui,
            &suggestions[0],
            HarmonyEventId::new(100),
            Tick::new(0),
            TickDuration::new(960),
        );
        assert!(vl.is_ok());

        let (notes, voicing) = bridge
            .render_pad_notes(
                &project,
                0,
                Tick::new(0),
                TickDuration::new(960),
                make_velocity(96),
            )
            .unwrap_or_default();
        assert!(!notes.is_empty());
        assert!(!voicing.is_empty());
    }

    #[test]
    fn atomic_undo_redo_across_bridge_operations() {
        let mut bridge = HarmonyStudioBridge::new();
        let mut project = make_project();
        let mut ui = make_ui();

        let d_major = KeySignature::new(PitchClass::D, KeyMode::Major);
        assert!(bridge.set_key(&mut project, &mut ui, d_major, true).is_ok());
        assert_eq!(
            ui.key,
            UiKeySignature::new(UiPitchClass::D, UiKeyMode::Major)
        );
        assert_eq!(bridge.history_status(), (1, 0));

        assert_eq!(bridge.undo(&mut project, &mut ui), Ok(true));
        assert_eq!(
            ui.key,
            UiKeySignature::new(UiPitchClass::C, UiKeyMode::Major)
        );
        assert_eq!(bridge.history_status(), (0, 1));

        assert_eq!(bridge.redo(&mut project, &mut ui), Ok(true));
        assert_eq!(
            ui.key,
            UiKeySignature::new(UiPitchClass::D, UiKeyMode::Major)
        );
        assert_eq!(bridge.history_status(), (1, 0));

        assert_eq!(bridge.undo(&mut project, &mut ui), Ok(true));
        assert_eq!(bridge.undo(&mut project, &mut ui), Ok(false));
    }
}
