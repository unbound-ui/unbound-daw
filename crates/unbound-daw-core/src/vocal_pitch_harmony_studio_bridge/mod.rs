use crate::harmony_assistant::{KeyMode, load_harmony_assistant_state};
use crate::id::TrackId;
use crate::model::Project;
use crate::timebase::SampleFrame;
use crate::vocal_harmony_align_planner::{
    BlobSegmentConfig, HarmonyArrangementPlan, HarmonyVoicePlanRule, MultitrackAlignPlan,
    MultitrackAlignRule, PitchAnalysisConfig, PlannedPitchBlob, PlannerError, ScalePlanConfig,
    VocalTrackAnalysis, extract_pitch_contour_yin_mpm, plan_multitrack_vocal_alignment,
    plan_scale_and_harmony, segment_pitch_blobs,
};
use crate::vocal_harmony_model::{
    HarmonyDriveMode, MAJOR_SCALE_MASK_12, MAX_HARMONY_VOICES, NATURAL_MINOR_SCALE_MASK_12,
    VOCAL_HARMONY_SCHEMA_KEY, VocalHarmonyError, VocalHarmonyStudioState, VoiceRole,
    load_vocal_harmony_from_project, save_vocal_harmony_to_project, vocal_harmony_fingerprint,
};
use crate::vocal_pitch_blob_model::{
    BreathSibilanceMask, HarmonyVoiceSlotConfig, MAX_Q12, ScaleCorrectionMacro, TimeAlignWarpPoint,
    VOCAL_HARMONY_VOICE_COUNT, VOCAL_PITCH_HARMONY_SCHEMA_KEY, VocalPitchBlob,
    VocalPitchBlobModelError, VocalPitchHarmonyDocument, load_from_project,
};
use crate::vocal_voice_leading::{
    VoiceLeadingError, VoiceLeadingRequest, VoiceLeadingSolution, VoicePart, solve_voice_leading,
};

pub const DEFAULT_VOCAL_STUDIO_SAMPLE_RATE_HZ: u32 = 48_000;
pub const DEFAULT_VOCAL_HISTORY_CAPACITY: usize = 64;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VocalPitchHarmonyEdit {
    UpdateMacro(ScaleCorrectionMacro),
    UpdateVoiceSlot {
        voice_index: usize,
        config: HarmonyVoiceSlotConfig,
    },
    AdjustBlobPitchCents {
        track_id: TrackId,
        blob_id: u64,
        target_midi_cents: i32,
    },
    AdjustBlobDriftCents {
        track_id: TrackId,
        blob_id: u64,
        pitch_drift_cents: i16,
    },
    AdjustBlobVibratoDepthPct {
        track_id: TrackId,
        blob_id: u64,
        vibrato_depth_pct: u16,
    },
    AdjustBlobFormantCents {
        track_id: TrackId,
        blob_id: u64,
        formant_shift_cents: i16,
    },
    SetBlobLocked {
        track_id: TrackId,
        blob_id: u64,
        locked: bool,
    },
    ReplaceTrackBlobs {
        track_id: TrackId,
        blobs: Vec<VocalPitchBlob>,
    },
    SetAlignmentAnchors {
        guide_track_id: TrackId,
        follow_track_id: TrackId,
        anchors: Vec<TimeAlignWarpPoint>,
    },
    SnapTrackBlobsToScale {
        track_id: TrackId,
    },
    UpdateChoirHarmonyState(VocalHarmonyStudioState),
    ApplySatbVoiceLeading {
        request: VoiceLeadingRequest,
        lead_reference_midi: u8,
    },
}

#[derive(Debug, Clone, PartialEq, Eq)]
struct VocalStudioHistorySnapshot {
    doc: VocalPitchHarmonyDocument,
    choir: VocalHarmonyStudioState,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VocalPitchHarmonyHistory {
    undo_stack: Vec<VocalStudioHistorySnapshot>,
    redo_stack: Vec<VocalStudioHistorySnapshot>,
    max_depth: usize,
}

impl Default for VocalPitchHarmonyHistory {
    fn default() -> Self {
        Self::new(DEFAULT_VOCAL_HISTORY_CAPACITY)
    }
}

impl VocalPitchHarmonyHistory {
    #[must_use]
    pub fn new(max_depth: usize) -> Self {
        Self {
            undo_stack: Vec::new(),
            redo_stack: Vec::new(),
            max_depth: max_depth.max(1),
        }
    }

    #[must_use]
    pub fn can_undo(&self) -> bool {
        !self.undo_stack.is_empty()
    }

    #[must_use]
    pub fn can_redo(&self) -> bool {
        !self.redo_stack.is_empty()
    }

    #[must_use]
    pub fn undo_depth(&self) -> usize {
        self.undo_stack.len()
    }

    #[must_use]
    pub fn redo_depth(&self) -> usize {
        self.redo_stack.len()
    }

    pub fn apply_edit(
        &mut self,
        doc: &mut VocalPitchHarmonyDocument,
        edit: VocalPitchHarmonyEdit,
    ) -> Result<bool, VocalPitchBlobModelError> {
        let mut choir = VocalHarmonyStudioState::default();
        self.apply_studio_edit(doc, &mut choir, edit)
    }

    pub fn apply_studio_edit(
        &mut self,
        doc: &mut VocalPitchHarmonyDocument,
        choir: &mut VocalHarmonyStudioState,
        edit: VocalPitchHarmonyEdit,
    ) -> Result<bool, VocalPitchBlobModelError> {
        let before_doc = doc.clone();
        let before_choir = choir.clone();
        let before_doc_fp = before_doc.canonical_fingerprint();
        let before_choir_fp = before_choir.fingerprint_fnv1a_64().unwrap_or(0);
        let mut next = before_doc.clone();
        let mut next_choir = before_choir.clone();

        match edit {
            VocalPitchHarmonyEdit::UpdateMacro(macro_ctrl) => {
                next.macro_ctrl = macro_ctrl;
            }
            VocalPitchHarmonyEdit::UpdateVoiceSlot {
                voice_index,
                config,
            } => {
                if let Some(slot) = next.voices.get_mut(voice_index) {
                    *slot = config;
                }
            }
            VocalPitchHarmonyEdit::AdjustBlobPitchCents {
                track_id,
                blob_id,
                target_midi_cents,
            } => {
                if let Some(blobs) = next.blobs_by_track.get_mut(&track_id)
                    && let Some(blob) = blobs.iter_mut().find(|b| b.blob_id == blob_id)
                    && !blob.locked
                {
                    blob.target_midi_cents = target_midi_cents;
                }
            }
            VocalPitchHarmonyEdit::AdjustBlobDriftCents {
                track_id,
                blob_id,
                pitch_drift_cents,
            } => {
                if let Some(blobs) = next.blobs_by_track.get_mut(&track_id)
                    && let Some(blob) = blobs.iter_mut().find(|b| b.blob_id == blob_id)
                    && !blob.locked
                {
                    blob.pitch_drift_cents = pitch_drift_cents;
                }
            }
            VocalPitchHarmonyEdit::AdjustBlobVibratoDepthPct {
                track_id,
                blob_id,
                vibrato_depth_pct,
            } => {
                if let Some(blobs) = next.blobs_by_track.get_mut(&track_id)
                    && let Some(blob) = blobs.iter_mut().find(|b| b.blob_id == blob_id)
                    && !blob.locked
                {
                    blob.vibrato_depth_pct = vibrato_depth_pct;
                }
            }
            VocalPitchHarmonyEdit::AdjustBlobFormantCents {
                track_id,
                blob_id,
                formant_shift_cents,
            } => {
                if let Some(blobs) = next.blobs_by_track.get_mut(&track_id)
                    && let Some(blob) = blobs.iter_mut().find(|b| b.blob_id == blob_id)
                    && !blob.locked
                {
                    blob.formant_shift_cents = formant_shift_cents;
                }
            }
            VocalPitchHarmonyEdit::SetBlobLocked {
                track_id,
                blob_id,
                locked,
            } => {
                if let Some(blobs) = next.blobs_by_track.get_mut(&track_id)
                    && let Some(blob) = blobs.iter_mut().find(|b| b.blob_id == blob_id)
                {
                    blob.locked = locked;
                }
            }
            VocalPitchHarmonyEdit::ReplaceTrackBlobs { track_id, blobs } => {
                next.blobs_by_track.insert(track_id, blobs);
            }
            VocalPitchHarmonyEdit::SetAlignmentAnchors {
                guide_track_id,
                follow_track_id,
                anchors,
            } => {
                next.align_cfg.guide_track_id = Some(guide_track_id);
                next.align_cfg.follow_track_ids.insert(follow_track_id);
                next.align_cfg
                    .warp_anchors_by_track
                    .insert(follow_track_id, anchors);
            }
            VocalPitchHarmonyEdit::SnapTrackBlobsToScale { track_id } => {
                apply_scale_snap_to_document(&mut next, track_id);
            }
            VocalPitchHarmonyEdit::UpdateChoirHarmonyState(state) => {
                next_choir = state;
            }
            VocalPitchHarmonyEdit::ApplySatbVoiceLeading {
                request,
                lead_reference_midi,
            } => {
                apply_satb_voice_leading_to_choir_state(
                    &mut next_choir,
                    &request,
                    lead_reference_midi,
                )
                .map_err(|err| VocalPitchBlobModelError::InvalidJson {
                    reason: format!("satb voice leading failed: {err:?}"),
                })?;
            }
        }

        next.clamp_valid();
        next.validate()?;
        next_choir.clamp_valid();
        let after_doc_fp = next.canonical_fingerprint();
        let after_choir_fp = next_choir.fingerprint_fnv1a_64().unwrap_or(0);
        if after_doc_fp == before_doc_fp && after_choir_fp == before_choir_fp {
            return Ok(false);
        }

        if self.undo_stack.len() >= self.max_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(VocalStudioHistorySnapshot {
            doc: before_doc,
            choir: before_choir,
        });
        self.redo_stack.clear();
        *doc = next;
        *choir = next_choir;
        Ok(true)
    }

    pub fn undo(&mut self, doc: &mut VocalPitchHarmonyDocument) -> bool {
        let mut choir = VocalHarmonyStudioState::default();
        self.undo_studio(doc, &mut choir)
    }

    pub fn redo(&mut self, doc: &mut VocalPitchHarmonyDocument) -> bool {
        let mut choir = VocalHarmonyStudioState::default();
        self.redo_studio(doc, &mut choir)
    }

    pub fn undo_studio(
        &mut self,
        doc: &mut VocalPitchHarmonyDocument,
        choir: &mut VocalHarmonyStudioState,
    ) -> bool {
        let Some(previous) = self.undo_stack.pop() else {
            return false;
        };
        let current_doc = std::mem::replace(doc, previous.doc);
        let current_choir = std::mem::replace(choir, previous.choir);
        if self.redo_stack.len() >= self.max_depth {
            self.redo_stack.remove(0);
        }
        self.redo_stack.push(VocalStudioHistorySnapshot {
            doc: current_doc,
            choir: current_choir,
        });
        true
    }

    pub fn redo_studio(
        &mut self,
        doc: &mut VocalPitchHarmonyDocument,
        choir: &mut VocalHarmonyStudioState,
    ) -> bool {
        let Some(next) = self.redo_stack.pop() else {
            return false;
        };
        let current_doc = std::mem::replace(doc, next.doc);
        let current_choir = std::mem::replace(choir, next.choir);
        if self.undo_stack.len() >= self.max_depth {
            self.undo_stack.remove(0);
        }
        self.undo_stack.push(VocalStudioHistorySnapshot {
            doc: current_doc,
            choir: current_choir,
        });
        true
    }
}

const fn voice_part_to_role(part: VoicePart, slot: u8) -> VoiceRole {
    match part {
        VoicePart::SopranoHigh => VoiceRole::DoubleHigh,
        VoicePart::Soprano => VoiceRole::Soprano,
        VoicePart::Alto => VoiceRole::Alto,
        VoicePart::AltoLow => VoiceRole::Custom(slot),
        VoicePart::Tenor => VoiceRole::Tenor,
        VoicePart::TenorLow => VoiceRole::Custom(slot),
        VoicePart::Bass => VoiceRole::Bass,
        VoicePart::BassLow => VoiceRole::DoubleLow,
    }
}

pub fn apply_satb_voice_leading_to_choir_state(
    choir: &mut VocalHarmonyStudioState,
    request: &VoiceLeadingRequest,
    lead_reference_midi: u8,
) -> Result<VoiceLeadingSolution, VoiceLeadingError> {
    let solution = solve_voice_leading(request)?;
    choir.drive_mode = HarmonyDriveMode::AutoSatbSolver;
    if let Some(key) = request.key {
        choir.scale.root_pc = key.tonic_pc % 12;
        choir.scale.scale_mask_12 = if key.is_minor {
            NATURAL_MINOR_SCALE_MASK_12
        } else {
            MAJOR_SCALE_MASK_12
        };
        choir.scale.clamp_valid();
    }
    if let Some(first_voicing) = solution.voicings.first() {
        for slot in 0..MAX_HARMONY_VOICES {
            let slot_u8 = slot as u8;
            if let Some(voice) = choir.voices.get_mut(&slot_u8) {
                if slot < first_voicing.midi_notes.len() && slot < solution.voice_parts.len() {
                    let midi = first_voicing.midi_notes[slot];
                    let delta = (i16::from(midi) - i16::from(lead_reference_midi)).clamp(-24, 24);
                    voice.enabled = true;
                    voice.mute = false;
                    voice.role = voice_part_to_role(solution.voice_parts[slot], slot_u8);
                    voice.interval_semitones = delta as i8;
                } else {
                    voice.enabled = false;
                }
            }
        }
    }
    choir.clamp_valid();
    Ok(solution)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct VocalStudioDualDigest {
    pub pitch_harmony_fnv1a: u64,
    pub choir_harmony_fnv1a: u64,
}

#[must_use]
pub fn project_has_vocal_harmony_studio_extension(project: &Project) -> bool {
    project.extra_fields.contains_key(VOCAL_HARMONY_SCHEMA_KEY)
}

pub fn save_and_verify_vocal_harmony_choir_project(
    project: &mut Project,
    choir: &VocalHarmonyStudioState,
) -> Result<u64, VocalHarmonyError> {
    let expected = vocal_harmony_fingerprint(choir)?;
    let saved = save_vocal_harmony_to_project(project, choir)?;
    let reloaded = load_vocal_harmony_from_project(project)?;
    let actual = vocal_harmony_fingerprint(&reloaded)?;
    if expected != saved || expected != actual {
        return Err(VocalHarmonyError::SerializationFailed {
            reason: format!(
                "choir fingerprint mismatch after roundtrip: {expected:#x} != {actual:#x}"
            ),
        });
    }
    Ok(actual)
}

pub fn save_and_verify_vocal_studio_dual_keys(
    project: &mut Project,
    doc: &VocalPitchHarmonyDocument,
    choir: &VocalHarmonyStudioState,
) -> Result<VocalStudioDualDigest, VocalPitchBlobModelError> {
    let pitch_harmony_fnv1a = save_and_verify_vocal_pitch_harmony_project(project, doc)?;
    let choir_harmony_fnv1a =
        save_and_verify_vocal_harmony_choir_project(project, choir).map_err(|err| {
            VocalPitchBlobModelError::InvalidJson {
                reason: format!("vocal_harmony_studio_v1 roundtrip failed: {err:?}"),
            }
        })?;
    Ok(VocalStudioDualDigest {
        pitch_harmony_fnv1a,
        choir_harmony_fnv1a,
    })
}

pub fn load_vocal_studio_dual_keys(
    project: &Project,
) -> Result<(VocalPitchHarmonyDocument, VocalHarmonyStudioState), VocalPitchBlobModelError> {
    let doc = load_or_default_vocal_pitch_harmony_project(project)?;
    let choir = load_vocal_harmony_from_project(project).map_err(|err| {
        VocalPitchBlobModelError::InvalidJson {
            reason: format!("vocal_harmony_studio_v1 load failed: {err:?}"),
        }
    })?;
    Ok((doc, choir))
}

pub fn save_and_verify_vocal_pitch_harmony_project(
    project: &mut Project,
    doc: &VocalPitchHarmonyDocument,
) -> Result<u64, VocalPitchBlobModelError> {
    doc.validate()?;
    let expected = doc.canonical_fingerprint();
    doc.save_to_project(project)?;
    let reloaded =
        load_from_project(project)?.ok_or_else(|| VocalPitchBlobModelError::InvalidJson {
            reason: "saved vocal_pitch_harmony_v1 payload missing on reload".to_owned(),
        })?;
    let actual = reloaded.canonical_fingerprint();
    if expected != actual {
        return Err(VocalPitchBlobModelError::InvalidJson {
            reason: format!("fingerprint mismatch after roundtrip: {expected:#x} != {actual:#x}"),
        });
    }
    Ok(actual)
}

pub fn load_or_default_vocal_pitch_harmony_project(
    project: &Project,
) -> Result<VocalPitchHarmonyDocument, VocalPitchBlobModelError> {
    Ok(load_from_project(project)?.unwrap_or_default())
}

#[must_use]
pub fn project_has_vocal_pitch_harmony_extension(project: &Project) -> bool {
    project
        .extra_fields
        .contains_key(VOCAL_PITCH_HARMONY_SCHEMA_KEY)
}

#[must_use]
pub fn key_mode_to_scale_mask_12(mode: KeyMode) -> u16 {
    let mut mask = 0_u16;
    for interval in mode.scale_intervals() {
        if interval < 12 {
            mask |= 1_u16 << interval;
        }
    }
    if mask == 0 { 0x0AB5 } else { mask }
}

#[must_use]
pub fn read_scale_reference_from_harmony_assistant(project: &Project) -> Option<(u8, u16)> {
    let state = load_harmony_assistant_state(project).ok()?;
    let root_pc = state.key.tonic.semitone() % 12;
    let scale_mask_12 = key_mode_to_scale_mask_12(state.key.mode);
    Some((root_pc, scale_mask_12))
}

#[must_use]
pub fn planned_blobs_to_model_blobs(
    track_id: TrackId,
    planned: &[PlannedPitchBlob],
    first_blob_id: u64,
) -> Vec<VocalPitchBlob> {
    let mut out = Vec::with_capacity(planned.len());
    for (idx, item) in planned.iter().enumerate() {
        let mut blob = VocalPitchBlob {
            blob_id: first_blob_id.saturating_add(idx as u64),
            track_id,
            start_frame: SampleFrame::new(item.start_frame),
            end_frame: SampleFrame::new(item.end_frame.max(item.start_frame)),
            detected_midi_cents: item.center_midi_cents,
            target_midi_cents: item.center_midi_cents,
            pitch_drift_cents: item.drift_slope_cents,
            vibrato_depth_pct: item.vibrato_depth_cents.min(200),
            vibrato_rate_mhz: item.vibrato_rate_mhz,
            formant_shift_cents: 0,
            gain_db_q8: 0,
            breath_sibilance_split: BreathSibilanceMask {
                leading_unvoiced_frames: item.leading_unvoiced_frames,
                trailing_breath_frames: item.trailing_breath_frames,
                passthrough_weight_u8: 224,
            },
            locked: false,
        };
        blob.clamp_valid();
        out.push(blob);
    }
    out
}

pub fn analyze_track_pcm_to_blobs(
    track_id: TrackId,
    mono_pcm: &[f32],
    sample_rate: u32,
    analysis_cfg: &PitchAnalysisConfig,
    segment_cfg: &BlobSegmentConfig,
    first_blob_id: u64,
) -> Result<Vec<VocalPitchBlob>, PlannerError> {
    let contour = extract_pitch_contour_yin_mpm(mono_pcm, sample_rate, analysis_cfg)?;
    let planned = segment_pitch_blobs(&contour, segment_cfg);
    Ok(planned_blobs_to_model_blobs(
        track_id,
        &planned,
        first_blob_id,
    ))
}

#[must_use]
pub fn document_scale_plan_config(doc: &VocalPitchHarmonyDocument) -> ScalePlanConfig {
    let max_q = f32::from(MAX_Q12);
    ScalePlanConfig {
        root_pc: doc.macro_ctrl.root_pc % 12,
        scale_mask_12: doc.macro_ctrl.scale_mask_12 & 0x0FFF,
        correction_strength: (f32::from(doc.macro_ctrl.correction_strength_q12) / max_q)
            .clamp(0.0, 1.0),
        retune_speed_ms: f32::from(doc.macro_ctrl.retune_speed_ms),
        vibrato_preserve: (f32::from(doc.macro_ctrl.vibrato_preserve_q12) / max_q).clamp(0.0, 1.0),
    }
}

#[must_use]
pub fn document_voice_plan_rules(
    doc: &VocalPitchHarmonyDocument,
) -> [HarmonyVoicePlanRule; VOCAL_HARMONY_VOICE_COUNT] {
    let mut rules = [HarmonyVoicePlanRule::default(); VOCAL_HARMONY_VOICE_COUNT];
    for (idx, slot) in doc.voices.iter().enumerate() {
        rules[idx] = HarmonyVoicePlanRule {
            enabled: doc.effective_voice_audible(idx),
            scale_degree_offset: slot.scale_degree_offset,
            fallback_semitones: slot.interval_semitones,
            min_midi_note: 36,
            max_midi_note: 96,
        };
    }
    rules
}

#[must_use]
pub fn plan_document_scale_and_harmony(
    doc: &VocalPitchHarmonyDocument,
    track_id: TrackId,
) -> HarmonyArrangementPlan {
    let Some(blobs) = doc.blobs_by_track.get(&track_id) else {
        return HarmonyArrangementPlan {
            lead_corrected_cents: Vec::new(),
            voice_tracks: [Vec::new(), Vec::new(), Vec::new(), Vec::new()],
        };
    };
    let planned: Vec<PlannedPitchBlob> = blobs
        .iter()
        .enumerate()
        .map(|(idx, blob)| PlannedPitchBlob {
            blob_index: idx as u32,
            start_frame: blob.start_frame.get(),
            end_frame: blob.end_frame.get(),
            center_midi_cents: blob.detected_midi_cents,
            drift_slope_cents: blob.pitch_drift_cents,
            vibrato_depth_cents: blob.vibrato_depth_pct,
            vibrato_rate_mhz: blob.vibrato_rate_mhz,
            leading_unvoiced_frames: blob.breath_sibilance_split.leading_unvoiced_frames,
            trailing_breath_frames: blob.breath_sibilance_split.trailing_breath_frames,
            mean_confidence: 0.92,
        })
        .collect();
    let scale_cfg = document_scale_plan_config(doc);
    let voice_rules = document_voice_plan_rules(doc);
    plan_scale_and_harmony(&planned, &scale_cfg, &voice_rules)
}

pub fn apply_scale_snap_to_document(
    doc: &mut VocalPitchHarmonyDocument,
    track_id: TrackId,
) -> usize {
    let plan = plan_document_scale_and_harmony(doc, track_id);
    let Some(blobs) = doc.blobs_by_track.get_mut(&track_id) else {
        return 0;
    };
    let mut updated = 0usize;
    for (blob, &target_cents) in blobs.iter_mut().zip(plan.lead_corrected_cents.iter()) {
        if !blob.locked && blob.target_midi_cents != target_cents {
            blob.target_midi_cents = target_cents;
            blob.clamp_valid();
            updated += 1;
        }
    }
    updated
}

pub fn run_multitrack_vocal_alignment_into_document(
    doc: &mut VocalPitchHarmonyDocument,
    guide_track_id: TrackId,
    guide_pcm: &[f32],
    dub_track_id: TrackId,
    dub_pcm: &[f32],
    sample_rate: u32,
    analysis_cfg: &PitchAnalysisConfig,
) -> Result<MultitrackAlignPlan, PlannerError> {
    let guide_contour = extract_pitch_contour_yin_mpm(guide_pcm, sample_rate, analysis_cfg)?;
    let dub_contour = extract_pitch_contour_yin_mpm(dub_pcm, sample_rate, analysis_cfg)?;

    let guide_analysis = VocalTrackAnalysis {
        sample_rate: guide_contour.sample_rate,
        hop_frames: guide_contour.hop_frames,
        energy_env: guide_contour.frames.iter().map(|f| f.rms_energy).collect(),
        midi_cents: guide_contour.frames.iter().map(|f| f.midi_cents).collect(),
        is_voiced: guide_contour.frames.iter().map(|f| f.is_voiced).collect(),
    };
    let dub_analysis = VocalTrackAnalysis {
        sample_rate: dub_contour.sample_rate,
        hop_frames: dub_contour.hop_frames,
        energy_env: dub_contour.frames.iter().map(|f| f.rms_energy).collect(),
        midi_cents: dub_contour.frames.iter().map(|f| f.midi_cents).collect(),
        is_voiced: dub_contour.frames.iter().map(|f| f.is_voiced).collect(),
    };

    let max_q = f32::from(MAX_Q12);
    let rule = MultitrackAlignRule {
        max_warp_ms: doc.align_cfg.max_warp_ms.max(20),
        time_tightness: (f32::from(doc.align_cfg.time_tightness_q12) / max_q).clamp(0.0, 1.0),
        pitch_tightness: (f32::from(doc.align_cfg.pitch_tightness_q12) / max_q).clamp(0.0, 1.0),
        anchor_step_ms: 10,
    };

    let plan = plan_multitrack_vocal_alignment(&guide_analysis, &dub_analysis, &rule)?;
    let anchors: Vec<TimeAlignWarpPoint> = plan
        .anchors
        .iter()
        .map(|a| TimeAlignWarpPoint {
            source_frame: SampleFrame::new(a.dub_frame),
            target_frame: SampleFrame::new(a.guide_frame),
            pitch_offset_cents: a.pitch_delta_cents,
        })
        .collect();

    doc.align_cfg.guide_track_id = Some(guide_track_id);
    doc.align_cfg.follow_track_ids.insert(dub_track_id);
    doc.align_cfg
        .warp_anchors_by_track
        .insert(dub_track_id, anchors);
    doc.align_cfg.clamp_valid();
    Ok(plan)
}
