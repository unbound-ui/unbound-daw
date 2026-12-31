use serde::{Deserialize, Serialize};
use thiserror::Error;

use crate::guitar_fingering_tab::{
    self as tab, FingeringCostWeights, FingeringStylePreset, GuitarFingeringTabError,
    MidiFingeringInputEvent, NoteDuration, OptimizedFingeringSolution, StrumDirection, TabBeat,
    TabDocument, TabMeasure, TabNoteEvent, decode_gp_style_tab, encode_gp_style_tab,
    export_ascii_tab, optimize_midi_fingering, parse_ascii_tab,
};
use crate::guitar_fretboard_model::{
    self as fm, FretboardMatrix, GuitarChordVoicing, GuitarModelError, GuitarTabStudioProjectState,
    factory_chord_voicings, find_voicings_by_symbol, find_voicings_for_string_count,
    load_guitar_tab_state, save_guitar_tab_state,
};
use crate::model::Project;

pub const MAX_BRIDGE_STRINGS: usize = 8;

#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum GuitarRigBridgeError {
    #[error("吉他指板模型错误：{0}")]
    Model(#[from] GuitarModelError),
    #[error("指法与六线谱错误：{0}")]
    Tab(#[from] GuitarFingeringTabError),
    #[error("参数 {name} 非法或超出有效范围")]
    InvalidParameter { name: &'static str },
    #[error("轨道键名不能为空")]
    EmptyTrackKey,
    #[error("未找到和弦 {symbol} 的匹配指型")]
    ChordNotFound { symbol: String },
    #[error("和弦指型 {voicing_id} 弦数 {voicing_strings} 与当前调弦弦数 {tuning_strings} 不一致")]
    VoicingStringCountMismatch {
        voicing_id: String,
        voicing_strings: usize,
        tuning_strings: usize,
    },
    #[error("节奏速度 {bpm} BPM 超出有效范围 20..=400")]
    InvalidTempoBpm { bpm: u16 },
    #[error("六线谱标题不能为空")]
    EmptyDocumentTitle,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub enum BridgePickDirection {
    Down,
    Up,
    Alternate,
    Fingerstyle,
}

impl BridgePickDirection {
    pub const fn display_name_zh(self) -> &'static str {
        match self {
            Self::Down => "下扫",
            Self::Up => "上扫",
            Self::Alternate => "交替拨弦",
            Self::Fingerstyle => "指弹",
        }
    }

    pub const fn to_tab_strum(self) -> StrumDirection {
        match self {
            Self::Down => StrumDirection::Down,
            Self::Up => StrumDirection::Up,
            Self::Alternate => StrumDirection::BrushDown,
            Self::Fingerstyle => StrumDirection::ArpeggioDown,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GuitarStrumDspSnapshot {
    pub string_count: u8,
    pub open_string_freqs_hz: [f32; MAX_BRIDGE_STRINGS],
    pub frets: [Option<u8>; MAX_BRIDGE_STRINGS],
    pub direction: BridgePickDirection,
    pub base_velocity: f32,
    pub spread_ms: f32,
    pub pick_angle_brightness: f32,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct GuitarArticulationDspSnapshot {
    pub sympathetic_resonance_mix: f32,
    pub sympathetic_decay_seconds: f32,
    pub palm_mute_depth: f32,
    pub bend_semitones: f32,
    pub vibrato_depth_cents: f32,
    pub vibrato_rate_hz: f32,
    pub slide_glide_ms: f32,
}

impl Default for GuitarArticulationDspSnapshot {
    fn default() -> Self {
        Self {
            sympathetic_resonance_mix: 0.18,
            sympathetic_decay_seconds: 1.8,
            palm_mute_depth: 0.0,
            bend_semitones: 0.0,
            vibrato_depth_cents: 0.0,
            vibrato_rate_hz: 5.5,
            slide_glide_ms: 45.0,
        }
    }
}

impl GuitarArticulationDspSnapshot {
    pub fn validate(&self) -> Result<(), GuitarRigBridgeError> {
        if !self.sympathetic_resonance_mix.is_finite()
            || !(0.0..=1.0).contains(&self.sympathetic_resonance_mix)
        {
            return Err(GuitarRigBridgeError::InvalidParameter {
                name: "开放弦交感共鸣混合度",
            });
        }
        if !self.sympathetic_decay_seconds.is_finite()
            || !(0.05..=10.0).contains(&self.sympathetic_decay_seconds)
        {
            return Err(GuitarRigBridgeError::InvalidParameter {
                name: "开放弦交感共鸣衰减时间",
            });
        }
        if !self.palm_mute_depth.is_finite() || !(0.0..=1.0).contains(&self.palm_mute_depth) {
            return Err(GuitarRigBridgeError::InvalidParameter {
                name: "护弦闷音深度",
            });
        }
        if !self.bend_semitones.is_finite()
            || !(fm::MIN_BEND_SEMITONES..=fm::MAX_BEND_SEMITONES).contains(&self.bend_semitones)
        {
            return Err(GuitarRigBridgeError::InvalidParameter {
                name: "推弦半音偏移",
            });
        }
        if !self.vibrato_depth_cents.is_finite()
            || !(0.0..=fm::MAX_VIBRATO_DEPTH_CENTS).contains(&self.vibrato_depth_cents)
        {
            return Err(GuitarRigBridgeError::InvalidParameter {
                name: "揉弦深度"
            });
        }
        if !self.vibrato_rate_hz.is_finite()
            || !(fm::MIN_VIBRATO_RATE_HZ..=fm::MAX_VIBRATO_RATE_HZ).contains(&self.vibrato_rate_hz)
        {
            return Err(GuitarRigBridgeError::InvalidParameter {
                name: "揉弦速率"
            });
        }
        if !self.slide_glide_ms.is_finite() || !(0.0..=1000.0).contains(&self.slide_glide_ms) {
            return Err(GuitarRigBridgeError::InvalidParameter {
                name: "滑音时长"
            });
        }
        Ok(())
    }
}

pub fn midi_to_hz(midi_pitch: u8) -> f32 {
    let clamped = f32::from(midi_pitch.min(fm::MAX_MIDI_PITCH));
    440.0 * ((clamped - 69.0) / 12.0).exp2()
}

pub const fn model_kind_to_tab(kind: fm::InstrumentStringKind) -> tab::InstrumentStringKind {
    match kind {
        fm::InstrumentStringKind::GuitarSix => tab::InstrumentStringKind::GuitarSix,
        fm::InstrumentStringKind::GuitarSeven => tab::InstrumentStringKind::GuitarSeven,
        fm::InstrumentStringKind::GuitarEight => tab::InstrumentStringKind::GuitarEight,
        fm::InstrumentStringKind::BassFour => tab::InstrumentStringKind::BassFour,
        fm::InstrumentStringKind::BassFive => tab::InstrumentStringKind::BassFive,
        fm::InstrumentStringKind::BassSix => tab::InstrumentStringKind::BassSix,
    }
}

pub const fn tab_kind_to_model(kind: tab::InstrumentStringKind) -> fm::InstrumentStringKind {
    match kind {
        tab::InstrumentStringKind::GuitarSix => fm::InstrumentStringKind::GuitarSix,
        tab::InstrumentStringKind::GuitarSeven => fm::InstrumentStringKind::GuitarSeven,
        tab::InstrumentStringKind::GuitarEight => fm::InstrumentStringKind::GuitarEight,
        tab::InstrumentStringKind::BassFour => fm::InstrumentStringKind::BassFour,
        tab::InstrumentStringKind::BassFive => fm::InstrumentStringKind::BassFive,
        tab::InstrumentStringKind::BassSix => fm::InstrumentStringKind::BassSix,
    }
}

pub const fn model_preset_to_tab(preset: fm::GuitarTuningPreset) -> tab::GuitarTuningPreset {
    match preset {
        fm::GuitarTuningPreset::StandardSix => tab::GuitarTuningPreset::StandardSix,
        fm::GuitarTuningPreset::DropD => tab::GuitarTuningPreset::DropD,
        fm::GuitarTuningPreset::Dadgad => tab::GuitarTuningPreset::Dadgad,
        fm::GuitarTuningPreset::OpenG => tab::GuitarTuningPreset::OpenG,
        fm::GuitarTuningPreset::OpenD => tab::GuitarTuningPreset::OpenD,
        fm::GuitarTuningPreset::HalfStepDown => tab::GuitarTuningPreset::HalfStepDown,
        fm::GuitarTuningPreset::SevenStringStandard => tab::GuitarTuningPreset::SevenStringStandard,
        fm::GuitarTuningPreset::SevenStringDropA => tab::GuitarTuningPreset::SevenStringDropA,
        fm::GuitarTuningPreset::EightStringStandard => tab::GuitarTuningPreset::EightStringStandard,
        fm::GuitarTuningPreset::BassFourStandard => tab::GuitarTuningPreset::BassFourStandard,
        fm::GuitarTuningPreset::BassFiveStandard => tab::GuitarTuningPreset::BassFiveStandard,
        fm::GuitarTuningPreset::BassSixStandard => tab::GuitarTuningPreset::BassSixStandard,
    }
}

pub const fn tab_preset_to_model(preset: tab::GuitarTuningPreset) -> fm::GuitarTuningPreset {
    match preset {
        tab::GuitarTuningPreset::StandardSix => fm::GuitarTuningPreset::StandardSix,
        tab::GuitarTuningPreset::DropD => fm::GuitarTuningPreset::DropD,
        tab::GuitarTuningPreset::Dadgad => fm::GuitarTuningPreset::Dadgad,
        tab::GuitarTuningPreset::OpenG => fm::GuitarTuningPreset::OpenG,
        tab::GuitarTuningPreset::OpenD => fm::GuitarTuningPreset::OpenD,
        tab::GuitarTuningPreset::HalfStepDown => fm::GuitarTuningPreset::HalfStepDown,
        tab::GuitarTuningPreset::SevenStringStandard => fm::GuitarTuningPreset::SevenStringStandard,
        tab::GuitarTuningPreset::SevenStringDropA => fm::GuitarTuningPreset::SevenStringDropA,
        tab::GuitarTuningPreset::EightStringStandard => fm::GuitarTuningPreset::EightStringStandard,
        tab::GuitarTuningPreset::BassFourStandard => fm::GuitarTuningPreset::BassFourStandard,
        tab::GuitarTuningPreset::BassFiveStandard => fm::GuitarTuningPreset::BassFiveStandard,
        tab::GuitarTuningPreset::BassSixStandard => fm::GuitarTuningPreset::BassSixStandard,
    }
}

pub fn model_tuning_to_tab(
    profile: &fm::StringTuningProfile,
) -> Result<tab::StringTuningProfile, GuitarRigBridgeError> {
    profile.validate()?;
    let converted = tab::StringTuningProfile {
        kind: model_kind_to_tab(profile.kind),
        preset: profile.preset.map(model_preset_to_tab),
        name_zh: profile.name_zh.clone(),
        open_midi_pitches: profile.open_midi_pitches.clone(),
        fret_count: profile.fret_count,
        capo_fret: profile.capo_fret,
    };
    converted.validate()?;
    Ok(converted)
}

pub fn tab_tuning_to_model(
    profile: &tab::StringTuningProfile,
) -> Result<fm::StringTuningProfile, GuitarRigBridgeError> {
    profile.validate()?;
    let converted = fm::StringTuningProfile {
        kind: tab_kind_to_model(profile.kind),
        preset: profile.preset.map(tab_preset_to_model),
        name_zh: profile.name_zh.clone(),
        open_midi_pitches: profile.open_midi_pitches.clone(),
        fret_count: profile.fret_count,
        capo_fret: profile.capo_fret,
    };
    converted.validate()?;
    Ok(converted)
}

pub const fn model_pos_to_tab(pos: fm::FretPosition) -> tab::FretPosition {
    tab::FretPosition {
        string_index: pos.string_index,
        fret: pos.fret,
    }
}

pub const fn tab_pos_to_model(pos: tab::FretPosition) -> fm::FretPosition {
    fm::FretPosition {
        string_index: pos.string_index,
        fret: pos.fret,
    }
}

pub fn model_technique_to_tab(
    tech: &fm::GuitarTechnique,
) -> Result<tab::GuitarTechnique, GuitarRigBridgeError> {
    tech.validate()?;
    let converted = match tech {
        fm::GuitarTechnique::HammerOn => tab::GuitarTechnique::HammerOn,
        fm::GuitarTechnique::PullOff => tab::GuitarTechnique::PullOff,
        fm::GuitarTechnique::Slide(kind) => tab::GuitarTechnique::Slide(match kind {
            fm::SlideKind::LegatoUp => tab::SlideKind::LegatoUp,
            fm::SlideKind::LegatoDown => tab::SlideKind::LegatoDown,
            fm::SlideKind::ShiftUp => tab::SlideKind::ShiftUp,
            fm::SlideKind::ShiftDown => tab::SlideKind::ShiftDown,
            fm::SlideKind::IntoFromBelow => tab::SlideKind::IntoFromBelow,
            fm::SlideKind::OutDownward => tab::SlideKind::OutDownward,
        }),
        fm::GuitarTechnique::Bend { points, pre_bend } => tab::GuitarTechnique::Bend {
            points: points
                .iter()
                .map(|p| tab::BendPoint {
                    normalized_time: p.normalized_time,
                    semitone_offset: p.semitone_offset,
                })
                .collect(),
            pre_bend: *pre_bend,
        },
        fm::GuitarTechnique::Vibrato {
            depth_cents,
            rate_hz,
        } => tab::GuitarTechnique::Vibrato {
            depth_cents: *depth_cents,
            rate_hz: *rate_hz,
        },
        fm::GuitarTechnique::PalmMute { depth } => tab::GuitarTechnique::PalmMute { depth: *depth },
        fm::GuitarTechnique::Harmonic { kind, touch_fret } => tab::GuitarTechnique::Harmonic {
            kind: match kind {
                fm::HarmonicKind::Natural => tab::HarmonicKind::Natural,
                fm::HarmonicKind::Artificial => tab::HarmonicKind::Artificial,
                fm::HarmonicKind::Pinch => tab::HarmonicKind::Pinch,
            },
            touch_fret: *touch_fret,
        },
        fm::GuitarTechnique::Tap => tab::GuitarTechnique::Tap,
        fm::GuitarTechnique::LetRing => tab::GuitarTechnique::LetRing,
    };
    converted.validate(fm::MAX_GUITAR_FRETS)?;
    Ok(converted)
}

pub fn tab_technique_to_model(
    tech: &tab::GuitarTechnique,
) -> Result<fm::GuitarTechnique, GuitarRigBridgeError> {
    tech.validate(fm::MAX_GUITAR_FRETS)?;
    let converted = match tech {
        tab::GuitarTechnique::HammerOn => fm::GuitarTechnique::HammerOn,
        tab::GuitarTechnique::PullOff => fm::GuitarTechnique::PullOff,
        tab::GuitarTechnique::Slide(kind) => fm::GuitarTechnique::Slide(match kind {
            tab::SlideKind::LegatoUp => fm::SlideKind::LegatoUp,
            tab::SlideKind::LegatoDown => fm::SlideKind::LegatoDown,
            tab::SlideKind::ShiftUp => fm::SlideKind::ShiftUp,
            tab::SlideKind::ShiftDown => fm::SlideKind::ShiftDown,
            tab::SlideKind::IntoFromBelow => fm::SlideKind::IntoFromBelow,
            tab::SlideKind::OutDownward => fm::SlideKind::OutDownward,
        }),
        tab::GuitarTechnique::Bend { points, pre_bend } => fm::GuitarTechnique::Bend {
            points: points
                .iter()
                .map(|p| fm::BendPoint {
                    normalized_time: p.normalized_time,
                    semitone_offset: p.semitone_offset,
                })
                .collect(),
            pre_bend: *pre_bend,
        },
        tab::GuitarTechnique::Vibrato {
            depth_cents,
            rate_hz,
        } => fm::GuitarTechnique::Vibrato {
            depth_cents: *depth_cents,
            rate_hz: *rate_hz,
        },
        tab::GuitarTechnique::PalmMute { depth } => fm::GuitarTechnique::PalmMute { depth: *depth },
        tab::GuitarTechnique::Harmonic { kind, touch_fret } => fm::GuitarTechnique::Harmonic {
            kind: match kind {
                tab::HarmonicKind::Natural => fm::HarmonicKind::Natural,
                tab::HarmonicKind::Artificial => fm::HarmonicKind::Artificial,
                tab::HarmonicKind::Pinch => fm::HarmonicKind::Pinch,
            },
            touch_fret: *touch_fret,
        },
        tab::GuitarTechnique::Tap => fm::GuitarTechnique::Tap,
        tab::GuitarTechnique::LetRing => fm::GuitarTechnique::LetRing,
    };
    converted.validate()?;
    Ok(converted)
}

#[derive(Debug, Clone)]
pub struct GuitarRigBridge {
    tuning: fm::StringTuningProfile,
    articulation_dsp: GuitarArticulationDspSnapshot,
    default_style: FingeringStylePreset,
}

impl GuitarRigBridge {
    pub fn from_preset(preset: fm::GuitarTuningPreset) -> Self {
        Self {
            tuning: fm::StringTuningProfile::from_preset(preset),
            articulation_dsp: GuitarArticulationDspSnapshot::default(),
            default_style: FingeringStylePreset::Balanced,
        }
    }

    pub fn new(tuning: fm::StringTuningProfile) -> Result<Self, GuitarRigBridgeError> {
        tuning.validate()?;
        Ok(Self {
            tuning,
            articulation_dsp: GuitarArticulationDspSnapshot::default(),
            default_style: FingeringStylePreset::Balanced,
        })
    }

    pub fn tuning(&self) -> &fm::StringTuningProfile {
        &self.tuning
    }

    pub fn tab_tuning(&self) -> Result<tab::StringTuningProfile, GuitarRigBridgeError> {
        model_tuning_to_tab(&self.tuning)
    }

    pub fn articulation_dsp(&self) -> GuitarArticulationDspSnapshot {
        self.articulation_dsp
    }

    pub fn default_style(&self) -> FingeringStylePreset {
        self.default_style
    }

    pub fn set_capo(&mut self, capo_fret: u8) -> Result<(), GuitarRigBridgeError> {
        self.tuning = self.tuning.with_capo(capo_fret)?;
        Ok(())
    }

    pub fn set_default_style(&mut self, style: FingeringStylePreset) {
        self.default_style = style;
    }

    pub fn set_articulation_dsp(
        &mut self,
        params: GuitarArticulationDspSnapshot,
    ) -> Result<(), GuitarRigBridgeError> {
        params.validate()?;
        self.articulation_dsp = params;
        Ok(())
    }

    pub fn open_string_freqs_hz(&self) -> [f32; MAX_BRIDGE_STRINGS] {
        let mut freqs = [0.0_f32; MAX_BRIDGE_STRINGS];
        for (idx, slot) in freqs.iter_mut().enumerate() {
            if let Some(pitch) = self.tuning.effective_open_pitch(idx) {
                *slot = midi_to_hz(pitch);
            }
        }
        freqs
    }

    pub fn build_fretboard_matrix(
        &self,
        root_pitch_class: u8,
        scale_mask: u16,
    ) -> Result<FretboardMatrix, GuitarRigBridgeError> {
        Ok(FretboardMatrix::build(
            &self.tuning,
            root_pitch_class,
            scale_mask,
        )?)
    }

    pub fn compatible_voicings(&self) -> Vec<GuitarChordVoicing> {
        find_voicings_for_string_count(self.tuning.string_count())
    }

    pub fn factory_voicing_count(&self) -> usize {
        factory_chord_voicings().len()
    }

    pub fn voicings_for_symbol(&self, symbol: &str) -> Vec<GuitarChordVoicing> {
        let count = self.tuning.string_count();
        find_voicings_by_symbol(symbol)
            .into_iter()
            .filter(|v| v.frets.len() == count)
            .collect()
    }

    pub fn voicing_to_strum_snapshot(
        &self,
        voicing: &GuitarChordVoicing,
        direction: BridgePickDirection,
        base_velocity: f32,
        spread_ms: f32,
        pick_angle_brightness: f32,
    ) -> Result<GuitarStrumDspSnapshot, GuitarRigBridgeError> {
        voicing.validate()?;
        let tuning_strings = self.tuning.string_count();
        if voicing.frets.len() != tuning_strings {
            return Err(GuitarRigBridgeError::VoicingStringCountMismatch {
                voicing_id: voicing.id.clone(),
                voicing_strings: voicing.frets.len(),
                tuning_strings,
            });
        }
        if !base_velocity.is_finite() || !(0.0..=1.0).contains(&base_velocity) {
            return Err(GuitarRigBridgeError::InvalidParameter {
                name: "扫弦基础力度",
            });
        }
        if !spread_ms.is_finite() || !(0.0..=250.0).contains(&spread_ms) {
            return Err(GuitarRigBridgeError::InvalidParameter {
                name: "扫弦展开时长",
            });
        }
        if !pick_angle_brightness.is_finite() || !(0.0..=1.0).contains(&pick_angle_brightness) {
            return Err(GuitarRigBridgeError::InvalidParameter {
                name: "拨片角度明亮度",
            });
        }

        let mut frets = [None; MAX_BRIDGE_STRINGS];
        for (idx, fret) in voicing.frets.iter().copied().enumerate() {
            if let Some(slot) = frets.get_mut(idx) {
                *slot = fret;
            }
        }
        let string_count = u8::try_from(tuning_strings)
            .map_err(|_| GuitarRigBridgeError::InvalidParameter { name: "弦数" })?;
        Ok(GuitarStrumDspSnapshot {
            string_count,
            open_string_freqs_hz: self.open_string_freqs_hz(),
            frets,
            direction,
            base_velocity,
            spread_ms,
            pick_angle_brightness,
        })
    }

    pub fn symbol_to_strum_snapshot(
        &self,
        symbol: &str,
        direction: BridgePickDirection,
        base_velocity: f32,
    ) -> Result<GuitarStrumDspSnapshot, GuitarRigBridgeError> {
        let matches = self.voicings_for_symbol(symbol);
        let first = matches
            .first()
            .ok_or_else(|| GuitarRigBridgeError::ChordNotFound {
                symbol: symbol.to_string(),
            })?;
        self.voicing_to_strum_snapshot(first, direction, base_velocity, 22.0, 0.5)
    }

    pub fn optimize_fingering(
        &self,
        events: &[MidiFingeringInputEvent],
    ) -> Result<OptimizedFingeringSolution, GuitarRigBridgeError> {
        self.optimize_with_weights(events, self.default_style.weights())
    }

    pub fn optimize_with_weights(
        &self,
        events: &[MidiFingeringInputEvent],
        weights: FingeringCostWeights,
    ) -> Result<OptimizedFingeringSolution, GuitarRigBridgeError> {
        let tab_tuning = self.tab_tuning()?;
        Ok(optimize_midi_fingering(events, &tab_tuning, weights)?)
    }

    pub fn build_tab_document_from_midi(
        &self,
        title: &str,
        tempo_bpm: u16,
        events: &[MidiFingeringInputEvent],
        default_duration: NoteDuration,
    ) -> Result<TabDocument, GuitarRigBridgeError> {
        if title.trim().is_empty() {
            return Err(GuitarRigBridgeError::EmptyDocumentTitle);
        }
        if !(20..=400).contains(&tempo_bpm) {
            return Err(GuitarRigBridgeError::InvalidTempoBpm { bpm: tempo_bpm });
        }
        let tab_tuning = self.tab_tuning()?;
        let solution = optimize_midi_fingering(events, &tab_tuning, self.default_style.weights())?;
        let mut doc = TabDocument::new(title.trim(), tab_tuning, tempo_bpm);
        let mut measure = TabMeasure::new(1, 4, 4);
        let mut next_note_id: u64 = 1;

        for (idx, positions) in solution.assigned_positions.iter().enumerate() {
            let notes: Vec<TabNoteEvent> = positions
                .iter()
                .map(|pos| {
                    let note = TabNoteEvent::new(next_note_id, pos.string_index, pos.fret);
                    next_note_id = next_note_id.saturating_add(1);
                    note
                })
                .collect();
            let beat_index = u16::try_from(idx).unwrap_or(u16::MAX);
            measure
                .beats
                .push(TabBeat::new(beat_index, default_duration, notes));
        }

        if !measure.beats.is_empty() {
            doc.measures.push(measure);
        }
        doc.validate()?;
        Ok(doc)
    }

    pub fn export_ascii(&self, doc: &TabDocument, columns_per_line: usize) -> String {
        export_ascii_tab(doc, columns_per_line)
    }

    pub fn parse_ascii(
        &self,
        input: &str,
        title: &str,
        tempo_bpm: u16,
    ) -> Result<TabDocument, GuitarRigBridgeError> {
        if title.trim().is_empty() {
            return Err(GuitarRigBridgeError::EmptyDocumentTitle);
        }
        if !(20..=400).contains(&tempo_bpm) {
            return Err(GuitarRigBridgeError::InvalidTempoBpm { bpm: tempo_bpm });
        }
        let tab_tuning = self.tab_tuning()?;
        let mut doc = parse_ascii_tab(input, &tab_tuning)?;
        doc.title = title.trim().to_string();
        doc.tempo_bpm = tempo_bpm;
        doc.validate()?;
        Ok(doc)
    }

    pub fn encode_gp(&self, doc: &TabDocument) -> Result<String, GuitarRigBridgeError> {
        Ok(encode_gp_style_tab(doc)?)
    }

    pub fn decode_gp(&self, payload: &str) -> Result<TabDocument, GuitarRigBridgeError> {
        Ok(decode_gp_style_tab(payload)?)
    }

    pub fn load_project_state(
        &self,
        project: &Project,
    ) -> Result<GuitarTabStudioProjectState, GuitarRigBridgeError> {
        Ok(load_guitar_tab_state(project)?)
    }

    pub fn save_track_tuning(
        &self,
        project: &mut Project,
        track_key: &str,
    ) -> Result<u64, GuitarRigBridgeError> {
        if track_key.trim().is_empty() {
            return Err(GuitarRigBridgeError::EmptyTrackKey);
        }
        let mut state = load_guitar_tab_state(project)?;
        state
            .track_configs
            .insert(track_key.trim().to_string(), self.tuning.clone());
        save_guitar_tab_state(project, &state)?;
        Ok(state.canonical_fnv1a_64()?)
    }

    pub fn load_track_tuning(
        &mut self,
        project: &Project,
        track_key: &str,
    ) -> Result<Option<fm::StringTuningProfile>, GuitarRigBridgeError> {
        if track_key.trim().is_empty() {
            return Err(GuitarRigBridgeError::EmptyTrackKey);
        }
        let state = load_guitar_tab_state(project)?;
        let Some(profile) = state.track_configs.get(track_key.trim()).cloned() else {
            return Ok(None);
        };
        profile.validate()?;
        self.tuning = profile.clone();
        Ok(Some(profile))
    }

    pub fn save_custom_voicing(
        &self,
        project: &mut Project,
        voicing: GuitarChordVoicing,
    ) -> Result<u64, GuitarRigBridgeError> {
        voicing.validate()?;
        let mut state = load_guitar_tab_state(project)?;
        state.custom_voicings.insert(voicing.id.clone(), voicing);
        save_guitar_tab_state(project, &state)?;
        Ok(state.canonical_fnv1a_64()?)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::guitar_fretboard_model::GUITAR_TAB_STUDIO_EXTRA_KEY;

    #[test]
    fn preset_and_tuning_roundtrip_all_twelve() {
        for preset in fm::GuitarTuningPreset::ALL {
            let tab_preset = model_preset_to_tab(preset);
            assert_eq!(tab_preset_to_model(tab_preset), preset);

            let bridge = GuitarRigBridge::from_preset(preset);
            let tab_profile = bridge.tab_tuning().unwrap();
            let roundtrip = tab_tuning_to_model(&tab_profile).unwrap();
            assert_eq!(
                roundtrip.open_midi_pitches,
                bridge.tuning().open_midi_pitches
            );
            assert_eq!(roundtrip.kind, bridge.tuning().kind);
            assert_eq!(roundtrip.fret_count, bridge.tuning().fret_count);
        }
    }

    #[test]
    fn technique_conversion_roundtrip_all_nine() {
        let samples = vec![
            fm::GuitarTechnique::HammerOn,
            fm::GuitarTechnique::PullOff,
            fm::GuitarTechnique::Slide(fm::SlideKind::LegatoUp),
            fm::GuitarTechnique::Bend {
                points: vec![
                    fm::BendPoint {
                        normalized_time: 0.0,
                        semitone_offset: 0.0,
                    },
                    fm::BendPoint {
                        normalized_time: 1.0,
                        semitone_offset: 2.0,
                    },
                ],
                pre_bend: false,
            },
            fm::GuitarTechnique::Vibrato {
                depth_cents: 45.0,
                rate_hz: 5.5,
            },
            fm::GuitarTechnique::PalmMute { depth: 0.7 },
            fm::GuitarTechnique::Harmonic {
                kind: fm::HarmonicKind::Natural,
                touch_fret: 12,
            },
            fm::GuitarTechnique::Tap,
            fm::GuitarTechnique::LetRing,
        ];

        for tech in &samples {
            let tab_tech = model_technique_to_tab(tech).unwrap();
            let back = tab_technique_to_model(&tab_tech).unwrap();
            assert_eq!(&back, tech);
        }
    }

    #[test]
    fn fretboard_matrix_and_chord_strum_snapshot() {
        let mut bridge = GuitarRigBridge::from_preset(fm::GuitarTuningPreset::StandardSix);
        bridge.set_capo(2).unwrap();
        let matrix = bridge
            .build_fretboard_matrix(0, fm::ScaleType::Major.pitch_class_mask(0))
            .unwrap();
        assert!(!matrix.cells.is_empty());

        let freqs = bridge.open_string_freqs_hz();
        assert!(freqs[0] > 82.0);
        assert!(freqs[6] == 0.0);
        assert!(freqs[7] == 0.0);

        let base_bridge = GuitarRigBridge::from_preset(fm::GuitarTuningPreset::StandardSix);
        assert!(base_bridge.factory_voicing_count() >= 150);
        let snap = base_bridge
            .symbol_to_strum_snapshot("C", BridgePickDirection::Down, 0.85)
            .unwrap();
        assert_eq!(snap.string_count, 6);
        assert!((snap.base_velocity - 0.85).abs() < 1e-6);
    }

    #[test]
    fn midi_to_tab_ascii_and_gp_roundtrip() {
        let bridge = GuitarRigBridge::from_preset(fm::GuitarTuningPreset::StandardSix);
        let events = vec![
            MidiFingeringInputEvent {
                event_id: 1,
                start_tick: 0,
                duration_ticks: 480,
                pitches: vec![40, 47, 52],
                prefer_legato_from_prev: false,
            },
            MidiFingeringInputEvent {
                event_id: 2,
                start_tick: 480,
                duration_ticks: 480,
                pitches: vec![55],
                prefer_legato_from_prev: true,
            },
        ];

        let doc = bridge
            .build_tab_document_from_midi("测试乐句", 120, &events, NoteDuration::Quarter)
            .unwrap();
        assert_eq!(doc.measures.len(), 1);
        assert_eq!(doc.measures[0].beats.len(), 2);

        let gp = bridge.encode_gp(&doc).unwrap();
        let decoded_gp = bridge.decode_gp(&gp).unwrap();
        assert_eq!(decoded_gp.title, "测试乐句");
        assert_eq!(decoded_gp.measures.len(), 1);

        let ascii = bridge.export_ascii(&doc, 32);
        let parsed = bridge.parse_ascii(&ascii, "解析乐句", 110).unwrap();
        assert_eq!(parsed.title, "解析乐句");
        assert_eq!(parsed.tempo_bpm, 110);
        assert!(!parsed.measures.is_empty());
    }

    #[test]
    fn project_persistence_determinism_and_corrupt_rejection() {
        let name = crate::NonEmptyString::new("吉他桥接测试工程").unwrap();
        let timebase = crate::timebase::Timebase::new(
            crate::timebase::BpmMilli::new(120_000).unwrap(),
            crate::timebase::TimeSignature::new(4, crate::timebase::BeatUnit::Quarter).unwrap(),
        );
        let mut project = Project::new(name, timebase);
        let bridge = GuitarRigBridge::from_preset(fm::GuitarTuningPreset::DropD);
        let hash_a = bridge.save_track_tuning(&mut project, "rhythm").unwrap();
        let hash_b = bridge.save_track_tuning(&mut project, "rhythm").unwrap();
        assert_eq!(hash_a, hash_b);

        let mut reader = GuitarRigBridge::from_preset(fm::GuitarTuningPreset::StandardSix);
        let loaded = reader.load_track_tuning(&project, "rhythm").unwrap();
        assert!(loaded.is_some());
        assert_eq!(
            reader.tuning().open_midi_pitches,
            fm::GuitarTuningPreset::DropD.open_midi_pitches()
        );

        let err_empty = bridge.save_track_tuning(&mut project, "   ");
        assert!(matches!(
            err_empty,
            Err(GuitarRigBridgeError::EmptyTrackKey)
        ));

        project.extra_fields.insert(
            GUITAR_TAB_STUDIO_EXTRA_KEY.to_string(),
            serde_json::json!({ "broken": true }),
        );
        let corrupt = bridge.load_project_state(&project);
        assert!(corrupt.is_err());
    }

    #[test]
    fn articulation_dsp_validation_guards() {
        let mut bridge = GuitarRigBridge::from_preset(fm::GuitarTuningPreset::StandardSix);
        let mut bad = GuitarArticulationDspSnapshot::default();
        bad.palm_mute_depth = f32::NAN;
        assert!(bridge.set_articulation_dsp(bad).is_err());

        let mut good = GuitarArticulationDspSnapshot::default();
        good.palm_mute_depth = 0.65;
        good.bend_semitones = 1.5;
        bridge.set_articulation_dsp(good).unwrap();
        assert!((bridge.articulation_dsp().palm_mute_depth - 0.65).abs() < 1e-6);
    }

    #[test]
    fn source_hygiene_guard() {
        let src = include_str!("guitar_rig_bridge.rs");
        let slash_slash = concat!("/", "/");
        let slash_star = concat!("/", "*");
        let unsafe_kw = concat!("un", "safe ");
        let extern_kw = concat!("ext", "ern ");
        let hash_map = concat!("Hash", "Map");
        let hash_set = concat!("Hash", "Set");
        assert!(!src.contains(slash_slash));
        assert!(!src.contains(slash_star));
        assert!(!src.contains(unsafe_kw));
        assert!(!src.contains(extern_kw));
        assert!(!src.contains(hash_map));
        assert!(!src.contains(hash_set));

        let test_marker = concat!("#[cfg(", "test)]");
        let prod = src.split(test_marker).next().unwrap_or(src);
        let unwrap_call = concat!(".un", "wrap(");
        let expect_call = concat!(".ex", "pect(");
        let panic_macro = concat!("pan", "ic!");
        let todo_macro = concat!("to", "do!");
        let unimpl_macro = concat!("unimple", "mented!");
        assert!(!prod.contains(unwrap_call));
        assert!(!prod.contains(expect_call));
        assert!(!prod.contains(panic_macro));
        assert!(!prod.contains(todo_macro));
        assert!(!prod.contains(unimpl_macro));
    }
}
