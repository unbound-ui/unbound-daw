use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use unbound_daw_core::harmony_assistant::{
    AccidentalPreference, CHORD_PAD_COUNT, ChordQuality, HarmonicFunction, HarmonyAssistantState,
    HarmonyChord, HarmonyEventId, HarmonyTimelineEvent, KeyMode, KeySignature, PadPlayMode,
    format_chord_symbol, format_chord_zh, format_key_zh,
};
use unbound_daw_core::harmony_studio_bridge::render_pad_audition_notes;
use unbound_daw_core::midi_fx::PitchClass;
use unbound_daw_core::model::MidiVelocity;
use unbound_daw_core::timebase::{PPQ, Tick, TickDuration};
use unbound_daw_dsp::audio_to_harmony::{
    BeatGridInput, ChordLabel, HarmonyAnalysisResult, HarmonyAnalyzer, HarmonyRecognitionConfig,
    RecognizedChordQuality,
};
use unbound_daw_dsp::audio_to_midi::{
    AudioToMidiConfig, AudioToMidiMode, AudioToMidiResult, DrumHitKind as DspDrumHitKind,
    extract_audio_to_midi,
};

use crate::bridge::UiEngineCommand;
use crate::views::audio_to_midi_preview_ui::{
    AnalysisStatus, AudioToMidiPreviewState, ChordHarmonicRole, ConversionMode,
    DetectedTransientDto, DrumHitKind as UiDrumHitKind, MAX_CHORD_SEGMENTS, MAX_PREVIEW_NOTES,
    MAX_WAVEFORM_COLUMNS, PreviewMidiNoteDto, RecognizedChordSegmentDto, WaveformEnvelopeColumn,
    WorkbenchChordPadSummary, WorkbenchPadPlayBadge,
};
use crate::views::harmony_studio_ui::state::{
    ChordQuality as W4ChordQuality, HarmonicFunction as W4HarmonicFunction, HarmonyChordSpec,
    HarmonyStudioState, KeyMode as W4KeyMode, KeySignature as W4KeySignature,
    PadPlayMode as W4PadPlayMode, PitchClass as W4PitchClass,
};

#[derive(Debug, Clone)]
pub struct HarmonyAnalysisRequest {
    pub clip_name: String,
    pub samples_mono: Vec<f32>,
    pub sample_rate_hz: u32,
    pub midi_config: AudioToMidiConfig,
    pub harmony_config: HarmonyRecognitionConfig,
    pub run_chord_recognition: bool,
}

#[derive(Debug, Clone)]
pub struct HarmonyAnalysisSnapshot {
    pub generation: u64,
    pub clip_name: String,
    pub sample_rate_hz: u32,
    pub midi_result: Option<AudioToMidiResult>,
    pub harmony_result: Option<HarmonyAnalysisResult>,
    pub waveform_columns: Vec<WaveformEnvelopeColumn>,
    pub error_message: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingHarmonyPadTrigger {
    pub pad_index: u8,
    pub velocity_u7: u8,
    pub track_index: u16,
}

#[derive(Debug)]
pub struct HarmonyPadAuditionRouter {
    pending_packed: AtomicU64,
    trigger_count: AtomicU64,
}

impl Default for HarmonyPadAuditionRouter {
    fn default() -> Self {
        Self::new()
    }
}

impl HarmonyPadAuditionRouter {
    pub const fn new() -> Self {
        Self {
            pending_packed: AtomicU64::new(0),
            trigger_count: AtomicU64::new(0),
        }
    }

    pub fn post_pad_trigger(&self, trigger: PendingHarmonyPadTrigger) {
        let pad = u64::from(trigger.pad_index.min((CHORD_PAD_COUNT - 1) as u8));
        let vel = u64::from(trigger.velocity_u7.clamp(1, 127));
        let track = u64::from(trigger.track_index);
        let packed = (1_u64 << 63) | (track << 16) | (vel << 8) | pad;
        self.pending_packed.store(packed, Ordering::Release);
        let _ = self.trigger_count.fetch_add(1, Ordering::AcqRel);
    }

    pub fn take_pad_trigger(&self) -> Option<PendingHarmonyPadTrigger> {
        let packed = self.pending_packed.swap(0, Ordering::AcqRel);
        if (packed & (1_u64 << 63)) == 0 {
            return None;
        }
        Some(PendingHarmonyPadTrigger {
            pad_index: (packed & 0xFF) as u8,
            velocity_u7: ((packed >> 8) & 0xFF) as u8,
            track_index: ((packed >> 16) & 0xFFFF) as u16,
        })
    }

    pub fn trigger_count(&self) -> u64 {
        self.trigger_count.load(Ordering::Acquire)
    }

    pub fn build_live_audition_commands(
        state: &HarmonyAssistantState,
        trigger: PendingHarmonyPadTrigger,
    ) -> Vec<UiEngineCommand> {
        let Ok(velocity) = MidiVelocity::new(trigger.velocity_u7.clamp(1, 127)) else {
            return Vec::new();
        };
        let Ok(dur) = TickDuration::new(PPQ) else {
            return Vec::new();
        };
        let Ok((notes, _voicing)) =
            render_pad_audition_notes(state, trigger.pad_index, Tick::new(0), dur, velocity, None)
        else {
            return Vec::new();
        };
        notes
            .into_iter()
            .map(|n| UiEngineCommand::LiveNoteOn {
                track_index: usize::from(trigger.track_index),
                pitch: n.pitch.get(),
                velocity: n.velocity.get(),
            })
            .collect()
    }
}

#[derive(Debug, Clone)]
pub struct HarmonyOfflineAnalysisBridge {
    next_generation: Arc<AtomicU64>,
    latest_completed_generation: Arc<AtomicU64>,
    latest_snapshot: Arc<Mutex<Option<HarmonyAnalysisSnapshot>>>,
}

impl Default for HarmonyOfflineAnalysisBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl HarmonyOfflineAnalysisBridge {
    pub fn new() -> Self {
        Self {
            next_generation: Arc::new(AtomicU64::new(0)),
            latest_completed_generation: Arc::new(AtomicU64::new(0)),
            latest_snapshot: Arc::new(Mutex::new(None)),
        }
    }

    pub fn analyze_sync(&self, request: HarmonyAnalysisRequest) -> HarmonyAnalysisSnapshot {
        let generation = self.next_generation.fetch_add(1, Ordering::AcqRel) + 1;
        let snapshot = run_analysis_request(generation, &request);
        if let Ok(mut guard) = self.latest_snapshot.lock() {
            *guard = Some(snapshot.clone());
        }
        self.latest_completed_generation
            .store(generation, Ordering::Release);
        snapshot
    }

    pub fn submit_async(&self, request: HarmonyAnalysisRequest) -> u64 {
        let generation = self.next_generation.fetch_add(1, Ordering::AcqRel) + 1;
        let completed = Arc::clone(&self.latest_completed_generation);
        let slot = Arc::clone(&self.latest_snapshot);
        let _ = std::thread::Builder::new()
            .name("harmony-offline-analysis".to_string())
            .spawn(move || {
                let snapshot = run_analysis_request(generation, &request);
                if let Ok(mut guard) = slot.lock() {
                    let should_write = guard
                        .as_ref()
                        .is_none_or(|prev| generation >= prev.generation);
                    if should_write {
                        *guard = Some(snapshot);
                    }
                }
                completed.fetch_max(generation, Ordering::AcqRel);
            });
        generation
    }

    pub fn latest_completed_generation(&self) -> u64 {
        self.latest_completed_generation.load(Ordering::Acquire)
    }

    pub fn poll_latest_snapshot(&self) -> Option<HarmonyAnalysisSnapshot> {
        let Ok(mut guard) = self.latest_snapshot.lock() else {
            return None;
        };
        guard.take()
    }
}

pub fn downsample_waveform_columns(
    samples: &[f32],
    max_columns: usize,
) -> Vec<WaveformEnvelopeColumn> {
    let target = max_columns.clamp(1, MAX_WAVEFORM_COLUMNS);
    if samples.is_empty() {
        return Vec::new();
    }
    let chunk = (samples.len() / target).max(1);
    let mut cols = Vec::with_capacity(target);
    for slice in samples.chunks(chunk).take(target) {
        let mut min_amp = 0.0_f32;
        let mut max_amp = 0.0_f32;
        let mut sq_sum = 0.0_f32;
        let mut count = 0usize;
        for &raw in slice {
            let s = if raw.is_finite() {
                raw.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            if s < min_amp {
                min_amp = s;
            }
            if s > max_amp {
                max_amp = s;
            }
            sq_sum += s * s;
            count += 1;
        }
        let rms = if count > 0 {
            (sq_sum / count as f32).sqrt().clamp(0.0, 1.0)
        } else {
            0.0
        };
        cols.push(WaveformEnvelopeColumn {
            min_amp,
            max_amp,
            rms,
        });
    }
    cols
}

fn run_analysis_request(
    generation: u64,
    request: &HarmonyAnalysisRequest,
) -> HarmonyAnalysisSnapshot {
    let waveform_columns = downsample_waveform_columns(&request.samples_mono, MAX_WAVEFORM_COLUMNS);
    let mut error_message: Option<String> = None;

    let midi_result = match extract_audio_to_midi(
        &request.samples_mono,
        request.sample_rate_hz,
        &request.midi_config,
    ) {
        Ok(res) => Some(res),
        Err(err) => {
            error_message = Some(err.to_string());
            None
        }
    };

    let harmony_result = if request.run_chord_recognition {
        match HarmonyAnalyzer::new(request.harmony_config.clone()) {
            Ok(analyzer) => {
                match analyzer.analyze_mono(&request.samples_mono, BeatGridInput::AutoEstimate) {
                    Ok(res) => Some(res),
                    Err(err) => {
                        if error_message.is_none() {
                            error_message = Some(err.to_string());
                        }
                        None
                    }
                }
            }
            Err(err) => {
                if error_message.is_none() {
                    error_message = Some(err.to_string());
                }
                None
            }
        }
    } else {
        None
    };

    HarmonyAnalysisSnapshot {
        generation,
        clip_name: request.clip_name.clone(),
        sample_rate_hz: request.sample_rate_hz,
        midi_result,
        harmony_result,
        waveform_columns,
        error_message,
    }
}

fn map_recognized_quality(quality: RecognizedChordQuality) -> ChordQuality {
    match quality {
        RecognizedChordQuality::Major => ChordQuality::Major,
        RecognizedChordQuality::Minor => ChordQuality::Minor,
        RecognizedChordQuality::Major7 => ChordQuality::Major7,
        RecognizedChordQuality::Minor7 => ChordQuality::Minor7,
        RecognizedChordQuality::Dominant7 => ChordQuality::Dominant7,
        RecognizedChordQuality::HalfDiminished7 => ChordQuality::HalfDiminished7,
    }
}

fn map_w4_quality(quality: ChordQuality) -> W4ChordQuality {
    match quality {
        ChordQuality::Major => W4ChordQuality::Major,
        ChordQuality::Minor => W4ChordQuality::Minor,
        ChordQuality::Diminished => W4ChordQuality::Diminished,
        ChordQuality::Augmented => W4ChordQuality::Augmented,
        ChordQuality::Sus2 => W4ChordQuality::Sus2,
        ChordQuality::Sus4 => W4ChordQuality::Sus4,
        ChordQuality::Major7 => W4ChordQuality::Major7,
        ChordQuality::Minor7 => W4ChordQuality::Minor7,
        ChordQuality::Dominant7 => W4ChordQuality::Dominant7,
        ChordQuality::HalfDiminished7 => W4ChordQuality::HalfDiminished7,
        ChordQuality::Ninth => W4ChordQuality::Ninth,
    }
}

fn map_w4_function(function: HarmonicFunction) -> W4HarmonicFunction {
    match function {
        HarmonicFunction::Tonic => W4HarmonicFunction::Tonic,
        HarmonicFunction::Subdominant => W4HarmonicFunction::Subdominant,
        HarmonicFunction::Dominant => W4HarmonicFunction::Dominant,
        HarmonicFunction::Borrowed => W4HarmonicFunction::Borrowed,
        HarmonicFunction::SecondaryDominant => W4HarmonicFunction::SecondaryDominant,
    }
}

fn map_preview_role(function: HarmonicFunction) -> ChordHarmonicRole {
    match function {
        HarmonicFunction::Tonic => ChordHarmonicRole::Tonic,
        HarmonicFunction::Subdominant => ChordHarmonicRole::Subdominant,
        HarmonicFunction::Dominant | HarmonicFunction::SecondaryDominant => {
            ChordHarmonicRole::Dominant
        }
        HarmonicFunction::Borrowed => ChordHarmonicRole::Borrowed,
    }
}

fn map_w4_play_mode(mode: PadPlayMode) -> W4PadPlayMode {
    match mode {
        PadPlayMode::BlockChord { .. } => W4PadPlayMode::BlockChord,
        PadPlayMode::Arpeggio { .. } => W4PadPlayMode::Arpeggio,
        PadPlayMode::Strum { .. } => W4PadPlayMode::Strum,
        PadPlayMode::RhythmPattern { .. } => W4PadPlayMode::RhythmPattern,
    }
}

fn map_preview_play_badge(mode: PadPlayMode) -> WorkbenchPadPlayBadge {
    match mode {
        PadPlayMode::BlockChord { .. } => WorkbenchPadPlayBadge::Block,
        PadPlayMode::Arpeggio { .. } => WorkbenchPadPlayBadge::Arp,
        PadPlayMode::Strum { .. } => WorkbenchPadPlayBadge::Strum,
        PadPlayMode::RhythmPattern { .. } => WorkbenchPadPlayBadge::Rhythm,
    }
}

fn map_ui_drum_kind(kind: DspDrumHitKind) -> UiDrumHitKind {
    match kind {
        DspDrumHitKind::Kick => UiDrumHitKind::Kick,
        DspDrumHitKind::Snare => UiDrumHitKind::Snare,
        DspDrumHitKind::ClosedHiHat => UiDrumHitKind::ClosedHiHat,
        DspDrumHitKind::OpenHiHat => UiDrumHitKind::OpenHiHat,
        DspDrumHitKind::MidTom => UiDrumHitKind::MidTom,
    }
}

pub fn map_dsp_mode_to_preview(mode: AudioToMidiMode) -> ConversionMode {
    match mode {
        AudioToMidiMode::Drums => ConversionMode::Drums,
        AudioToMidiMode::Melody => ConversionMode::Melody,
        AudioToMidiMode::Harmony => ConversionMode::Harmony,
    }
}

pub fn apply_analysis_snapshot_to_states(
    snapshot: &HarmonyAnalysisSnapshot,
    core_state: &mut HarmonyAssistantState,
    preview_state: &mut AudioToMidiPreviewState,
) {
    preview_state.source_clip_name = snapshot.clip_name.clone();
    if !snapshot.waveform_columns.is_empty() {
        preview_state.waveform = snapshot.waveform_columns.clone();
    }
    preview_state.analysis_revision = preview_state.analysis_revision.saturating_add(1);
    preview_state.status = AnalysisStatus::Ready;

    if let Some(midi_res) = &snapshot.midi_result {
        let total_ticks = midi_res.clip.duration.get().max(PPQ) as f32;
        preview_state.transients = midi_res
            .transients
            .iter()
            .enumerate()
            .take(MAX_PREVIEW_NOTES)
            .map(|(idx, tr)| {
                let tick = tr.tick;
                DetectedTransientDto {
                    id: (idx + 1) as u32,
                    position_ratio: (tick as f32 / total_ticks).clamp(0.0, 1.0),
                    strength: (tr.strength as f32).clamp(0.0, 1.0),
                    drum_kind: tr
                        .drum_kind
                        .map(map_ui_drum_kind)
                        .unwrap_or(UiDrumHitKind::Kick),
                    velocity: ((tr.strength.clamp(0.0, 1.0) * 127.0).round() as u8).max(1),
                    tick,
                }
            })
            .collect();

        preview_state.preview_notes = midi_res
            .clip
            .notes
            .iter()
            .enumerate()
            .take(MAX_PREVIEW_NOTES)
            .map(|(idx, (_id, note))| PreviewMidiNoteDto {
                id: (idx + 1) as u32,
                pitch: note.pitch.get(),
                start_ratio: (note.start_offset.get() as f32 / total_ticks).clamp(0.0, 1.0),
                duration_ratio: (note.duration.get() as f32 / total_ticks).clamp(0.01, 1.0),
                velocity: note.velocity.get(),
                voice_index: (idx % 4) as u8,
                selected: idx == 0,
            })
            .collect();
    }

    if let Some(harm_res) = &snapshot.harmony_result {
        let key_mode = if harm_res.estimated_key.is_minor {
            KeyMode::NaturalMinor
        } else {
            KeyMode::Major
        };
        let key = KeySignature::new(
            PitchClass::from_semitone(harm_res.estimated_key.tonic),
            key_mode,
        );
        core_state.key = key;
        preview_state.key_signature_label = format_key_zh(key, AccidentalPreference::Auto);

        let total_sec = harm_res
            .segments
            .iter()
            .map(|s| s.end_sec)
            .fold(0.0_f64, f64::max)
            .max(0.25);

        let mut new_events = Vec::new();
        let mut new_segments = Vec::new();
        let bpm = f64::from(preview_state.bpm_milli.max(40_000)) / 1000.0;
        let ticks_per_sec = (bpm / 60.0) * (PPQ as f64);

        for (idx, seg) in harm_res
            .segments
            .iter()
            .take(MAX_CHORD_SEGMENTS)
            .enumerate()
        {
            if let ChordLabel::Chord { root, quality } = seg.chord {
                let pc = PitchClass::from_semitone(root);
                let q = map_recognized_quality(quality);
                let chord = HarmonyChord::new(pc, q);
                let start_tick = (seg.start_sec.max(0.0) * ticks_per_sec).round() as u64;
                let end_tick =
                    (seg.end_sec.max(seg.start_sec + 0.05) * ticks_per_sec).round() as u64;
                let dur_ticks = end_tick.saturating_sub(start_tick).max(1);
                let symbol = format_chord_symbol(&chord, AccidentalPreference::Flat);
                let zh_label = format_chord_zh(&chord, AccidentalPreference::Flat);
                let role = if pc == key.tonic {
                    HarmonicFunction::Tonic
                } else {
                    HarmonicFunction::Dominant
                };

                if let Ok(duration) = TickDuration::new(dur_ticks) {
                    new_events.push(HarmonyTimelineEvent {
                        id: HarmonyEventId::new((idx + 1) as u64),
                        start_tick: Tick::new(start_tick),
                        duration,
                        chord: chord.clone(),
                        voicing_override: Some(vec![60 + root, 64 + root, 67 + root]),
                    });
                }

                new_segments.push(RecognizedChordSegmentDto {
                    id: (idx + 1) as u32,
                    start_ratio: (seg.start_sec / total_sec).clamp(0.0, 1.0) as f32,
                    end_ratio: (seg.end_sec / total_sec).clamp(0.0, 1.0) as f32,
                    symbol,
                    zh_label,
                    roman_numeral: "I".to_string(),
                    confidence: (seg.confidence as f32).clamp(0.0, 1.0),
                    harmonic_role: map_preview_role(role),
                });
            }
        }
        if !new_events.is_empty() {
            core_state.timeline_chords = new_events;
        }
        if !new_segments.is_empty() {
            preview_state.chord_segments = new_segments;
        }
    }
}

pub fn sync_harmony_views_from_core(
    core_state: &HarmonyAssistantState,
    harmony_studio: &mut HarmonyStudioState,
    preview_state: &mut AudioToMidiPreviewState,
) {
    let w4_key = W4KeySignature::new(
        W4PitchClass::from_semitone(core_state.key.tonic.semitone()),
        match core_state.key.mode {
            KeyMode::Major | KeyMode::Dorian | KeyMode::Mixolydian => W4KeyMode::Major,
            KeyMode::NaturalMinor | KeyMode::HarmonicMinor => W4KeyMode::Minor,
        },
    );
    harmony_studio.key = w4_key;
    preview_state.key_signature_label = format_key_zh(core_state.key, AccidentalPreference::Auto);
    preview_state.active_key_fifths_index = w4_key.tonic.fifth_index();

    for (idx, slot) in core_state
        .pad_bank
        .slots
        .iter()
        .enumerate()
        .take(CHORD_PAD_COUNT)
    {
        if let Some(pad) = harmony_studio.pads.get_mut(idx) {
            let mut spec = HarmonyChordSpec::new(
                W4PitchClass::from_semitone(slot.chord.root.semitone()),
                map_w4_quality(slot.chord.quality),
            );
            spec.inversion = slot.chord.inversion;
            spec.slash_bass = slot
                .chord
                .slash_bass
                .map(|b| W4PitchClass::from_semitone(b.semitone()));
            pad.chord = spec;
            pad.function = map_w4_function(slot.function);
            pad.play_mode = map_w4_play_mode(slot.play_mode.clone());
        }
    }

    let mut summaries = Vec::with_capacity(CHORD_PAD_COUNT);
    for (idx, slot) in core_state
        .pad_bank
        .slots
        .iter()
        .enumerate()
        .take(CHORD_PAD_COUNT)
    {
        let symbol = format_chord_symbol(&slot.chord, AccidentalPreference::Flat);
        summaries.push(WorkbenchChordPadSummary {
            slot_index: idx,
            symbol,
            roman_numeral: harmony_studio
                .pads
                .get(idx)
                .map(|p| p.roman_numeral.clone())
                .unwrap_or_else(|| "I".to_string()),
            role: map_preview_role(slot.function),
            play_badge: map_preview_play_badge(slot.play_mode.clone()),
            semitone_shift: slot.chord.root.semitone(),
        });
    }
    preview_state.workbench_pads = summaries;
}
