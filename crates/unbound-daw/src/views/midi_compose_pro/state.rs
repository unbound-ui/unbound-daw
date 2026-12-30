use std::collections::BTreeSet;

use unbound_daw_core::groove_pool::resolve_clip_groove_template;
use unbound_daw_core::midi_compose_pro::{
    ChordInversionDirection, CleanupConfig, ClipEditRole, ClipKey, ForceScaleDirection,
    ForceToScaleConfig, GlobalMidiNoteView, HumanizeConfig, JointNoteRef, LegatoConfig,
    MultiClipSession, ScaleKind, ScaleLockConfig, ScaleLockMode, StrumConfig, TimeScaleMode,
    plan_humanize, plan_legato, plan_strum,
};
use unbound_daw_core::model::Project;
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use super::copy::{
    COPY_STATUS_CLEANUP_APPLIED, COPY_STATUS_FORCE_SCALE_APPLIED, COPY_STATUS_HUMANIZE_APPLIED,
    COPY_STATUS_JOINT_EDIT_APPLIED, COPY_STATUS_LEGATO_APPLIED, COPY_STATUS_PREVIEW_TOGGLED,
    COPY_STATUS_READY, COPY_STATUS_ROLE_UPDATED, COPY_STATUS_SCALE_UPDATED,
    COPY_STATUS_STRUM_APPLIED,
};

pub const DEFAULT_GHOST_OPACITY: f32 = 0.34;
pub const MIN_GHOST_OPACITY: f32 = 0.14;
pub const MAX_GHOST_OPACITY: f32 = 0.62;
pub const DEFAULT_PIXELS_PER_BEAT: f32 = 128.0;
pub const DEFAULT_ROW_HEIGHT_PX: f32 = 18.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum TransformPreviewMode {
    None,
    #[default]
    Strum,
    Humanize,
    Legato,
}

impl TransformPreviewMode {
    pub const ALL: [Self; 4] = [Self::None, Self::Strum, Self::Humanize, Self::Legato];

    pub const fn next(self) -> Self {
        match self {
            Self::None => Self::Strum,
            Self::Strum => Self::Humanize,
            Self::Humanize => Self::Legato,
            Self::Legato => Self::None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PreviewNoteGhost {
    pub note_ref: JointNoteRef,
    pub original_start_tick: u64,
    pub preview_start_tick: u64,
    pub preview_duration_ticks: u64,
    pub pitch: u8,
    pub preview_velocity: u8,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MidiComposeProViewportMetrics {
    pub viewport_width: f32,
    pub viewport_height: f32,
    pub scale_factor: f32,
    pub canvas_size: Vec2,
    pub inspector_width: f32,
    pub compact_stacked: bool,
}

impl MidiComposeProViewportMetrics {
    pub fn from_viewport(width: f32, height: f32, scale_factor: f32) -> Self {
        let w = if width.is_finite() {
            width.max(640.0)
        } else {
            1_280.0
        };
        let h = if height.is_finite() {
            height.max(480.0)
        } else {
            800.0
        };
        let scale = if scale_factor.is_finite() {
            scale_factor.clamp(1.0, 4.0)
        } else {
            1.0
        };
        let compact_stacked = w < 1_120.0;
        let inspector_width = if compact_stacked {
            (w - 24.0).max(320.0)
        } else {
            320.0
        };
        let canvas_w = if compact_stacked {
            (w - 24.0).max(480.0)
        } else {
            (w - inspector_width - 36.0).max(480.0)
        };
        let canvas_h = if compact_stacked {
            (h * 0.48).clamp(240.0, 380.0)
        } else {
            (h - 178.0).clamp(320.0, 620.0)
        };
        Self {
            viewport_width: w,
            viewport_height: h,
            scale_factor: scale,
            canvas_size: Vec2::new(canvas_w, canvas_h),
            inspector_width,
            compact_stacked,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum MidiComposeProAction {
    CycleRoot,
    SetRoot(u8),
    NextScale,
    PrevScale,
    SetScale(ScaleKind),
    CycleScaleLockMode,
    SetScaleLockMode(ScaleLockMode),
    CycleForceDirection,
    SetPreviewMode(TransformPreviewMode),
    CycleStrumDirection,
    CycleStrumCurve,
    AdjustStrumStep(i64),
    AdjustVelocitySlope(i8),
    AdjustHumanizeSeed(u64),
    AdjustTimingJitter(i16),
    AdjustVelocityJitter(i16),
    AdjustGhostOpacity(f32),
    CycleClipRole(ClipKey),
    SetClipRole { key: ClipKey, role: ClipEditRole },
    TriggerForceToScale,
    TriggerHumanize,
    TriggerStrum,
    TriggerLegato,
    TriggerCleanup,
    TriggerTimeScale(TimeScaleMode),
    TriggerReverse,
    TriggerChordInversion(ChordInversionDirection),
    TriggerJointTranspose(i16),
    SetTheme(ThemeKind),
}

#[derive(Debug, Clone)]
pub struct MidiComposeProViewState {
    pub theme: ThemeKind,
    pub scale_lock: ScaleLockConfig,
    pub force_direction: ForceScaleDirection,
    pub humanize: HumanizeConfig,
    pub strum: StrumConfig,
    pub legato: LegatoConfig,
    pub cleanup: CleanupConfig,
    pub preview_mode: TransformPreviewMode,
    pub ghost_opacity: f32,
    pub pixels_per_beat: f32,
    pub row_height_px: f32,
    pub focus_min_pitch: u8,
    pub focus_max_pitch: u8,
    pub session: Option<MultiClipSession>,
    pub status_message: String,
    pub revision: u64,
}

impl Default for MidiComposeProViewState {
    fn default() -> Self {
        Self::new(ThemeKind::Dark)
    }
}

impl MidiComposeProViewState {
    pub fn new(theme: ThemeKind) -> Self {
        Self {
            theme,
            scale_lock: ScaleLockConfig::new(0, ScaleKind::Major, ScaleLockMode::SnapToScale),
            force_direction: ForceScaleDirection::Nearest,
            humanize: HumanizeConfig::default(),
            strum: StrumConfig::default(),
            legato: LegatoConfig::default(),
            cleanup: CleanupConfig::default(),
            preview_mode: TransformPreviewMode::Strum,
            ghost_opacity: DEFAULT_GHOST_OPACITY,
            pixels_per_beat: DEFAULT_PIXELS_PER_BEAT,
            row_height_px: DEFAULT_ROW_HEIGHT_PX,
            focus_min_pitch: 52,
            focus_max_pitch: 76,
            session: None,
            status_message: COPY_STATUS_READY.to_string(),
            revision: 0,
        }
    }

    pub fn bind_session(&mut self, session: MultiClipSession) {
        self.session = Some(session);
        self.revision = self.revision.saturating_add(1);
    }

    pub fn effective_ghost_opacity(&self) -> f32 {
        if self.ghost_opacity.is_finite() {
            self.ghost_opacity
                .clamp(MIN_GHOST_OPACITY, MAX_GHOST_OPACITY)
        } else {
            DEFAULT_GHOST_OPACITY
        }
    }

    pub fn force_to_scale_config(&self) -> ForceToScaleConfig {
        ForceToScaleConfig {
            scale_lock: self.scale_lock,
            direction: self.force_direction,
        }
    }

    pub fn apply_action(&mut self, action: MidiComposeProAction) -> bool {
        let mut changed = true;
        match action {
            MidiComposeProAction::CycleRoot => {
                self.scale_lock.root_pc = (self.scale_lock.root_pc + 1) % 12;
                self.status_message = COPY_STATUS_SCALE_UPDATED.to_string();
            }
            MidiComposeProAction::SetRoot(root) => {
                let norm = root % 12;
                changed = self.scale_lock.root_pc != norm;
                self.scale_lock.root_pc = norm;
                if changed {
                    self.status_message = COPY_STATUS_SCALE_UPDATED.to_string();
                }
            }
            MidiComposeProAction::NextScale => {
                self.scale_lock.scale = self.scale_lock.scale.next_builtin();
                self.status_message = COPY_STATUS_SCALE_UPDATED.to_string();
            }
            MidiComposeProAction::PrevScale => {
                self.scale_lock.scale = self.scale_lock.scale.prev_builtin();
                self.status_message = COPY_STATUS_SCALE_UPDATED.to_string();
            }
            MidiComposeProAction::SetScale(scale) => {
                changed = self.scale_lock.scale != scale;
                self.scale_lock.scale = scale;
                if changed {
                    self.status_message = COPY_STATUS_SCALE_UPDATED.to_string();
                }
            }
            MidiComposeProAction::CycleScaleLockMode => {
                self.scale_lock.mode = self.scale_lock.mode.next();
                self.status_message = COPY_STATUS_SCALE_UPDATED.to_string();
            }
            MidiComposeProAction::SetScaleLockMode(mode) => {
                changed = self.scale_lock.mode != mode;
                self.scale_lock.mode = mode;
                if changed {
                    self.status_message = COPY_STATUS_SCALE_UPDATED.to_string();
                }
            }
            MidiComposeProAction::CycleForceDirection => {
                self.force_direction = self.force_direction.next();
                self.status_message = COPY_STATUS_SCALE_UPDATED.to_string();
            }
            MidiComposeProAction::SetPreviewMode(mode) => {
                changed = self.preview_mode != mode;
                self.preview_mode = mode;
                if changed {
                    self.status_message = COPY_STATUS_PREVIEW_TOGGLED.to_string();
                }
            }
            MidiComposeProAction::CycleStrumDirection => {
                self.strum.direction = self.strum.direction.next();
                self.status_message = COPY_STATUS_PREVIEW_TOGGLED.to_string();
            }
            MidiComposeProAction::CycleStrumCurve => {
                self.strum.curve = self.strum.curve.next();
                self.status_message = COPY_STATUS_PREVIEW_TOGGLED.to_string();
            }
            MidiComposeProAction::AdjustStrumStep(delta) => {
                let raw = (self.strum.step_ticks as i64).saturating_add(delta).max(1) as u64;
                let next = StrumConfig {
                    step_ticks: raw,
                    ..self.strum
                }
                .clamped();
                changed = next != self.strum;
                self.strum = next;
                if changed {
                    self.status_message = COPY_STATUS_PREVIEW_TOGGLED.to_string();
                }
            }
            MidiComposeProAction::AdjustVelocitySlope(delta) => {
                let raw = i16::from(self.strum.velocity_slope_pct) + i16::from(delta);
                let next = StrumConfig {
                    velocity_slope_pct: raw.clamp(-80, 80) as i8,
                    ..self.strum
                }
                .clamped();
                changed = next != self.strum;
                self.strum = next;
                if changed {
                    self.status_message = COPY_STATUS_PREVIEW_TOGGLED.to_string();
                }
            }
            MidiComposeProAction::AdjustHumanizeSeed(seed) => {
                changed = self.humanize.seed != seed;
                self.humanize.seed = seed;
                if changed {
                    self.status_message = COPY_STATUS_PREVIEW_TOGGLED.to_string();
                }
            }
            MidiComposeProAction::AdjustTimingJitter(delta) => {
                let raw = (i32::from(self.humanize.timing_jitter_ticks) + i32::from(delta))
                    .clamp(0, 60) as u16;
                changed = self.humanize.timing_jitter_ticks != raw;
                self.humanize.timing_jitter_ticks = raw;
                if changed {
                    self.status_message = COPY_STATUS_PREVIEW_TOGGLED.to_string();
                }
            }
            MidiComposeProAction::AdjustVelocityJitter(delta) => {
                let raw = (i32::from(self.humanize.velocity_jitter) + i32::from(delta)).clamp(0, 40)
                    as u8;
                changed = self.humanize.velocity_jitter != raw;
                self.humanize.velocity_jitter = raw;
                if changed {
                    self.status_message = COPY_STATUS_PREVIEW_TOGGLED.to_string();
                }
            }
            MidiComposeProAction::AdjustGhostOpacity(delta) => {
                let next = (self.effective_ghost_opacity() + delta)
                    .clamp(MIN_GHOST_OPACITY, MAX_GHOST_OPACITY);
                changed = (next - self.ghost_opacity).abs() > 1e-4;
                self.ghost_opacity = next;
            }
            MidiComposeProAction::CycleClipRole(key) => {
                if let Some(session) = self.session.as_mut()
                    && let Some(slot) = session.slots.get(&key)
                {
                    let next_role = slot.role.next();
                    changed = session.set_clip_role(key, next_role);
                    if changed {
                        self.status_message = COPY_STATUS_ROLE_UPDATED.to_string();
                    }
                } else {
                    changed = false;
                }
            }
            MidiComposeProAction::SetClipRole { key, role } => {
                if let Some(session) = self.session.as_mut() {
                    changed = session.set_clip_role(key, role);
                    if changed {
                        self.status_message = COPY_STATUS_ROLE_UPDATED.to_string();
                    }
                } else {
                    changed = false;
                }
            }
            MidiComposeProAction::TriggerForceToScale => {
                self.status_message = COPY_STATUS_FORCE_SCALE_APPLIED.to_string();
            }
            MidiComposeProAction::TriggerHumanize => {
                self.status_message = COPY_STATUS_HUMANIZE_APPLIED.to_string();
            }
            MidiComposeProAction::TriggerStrum => {
                self.status_message = COPY_STATUS_STRUM_APPLIED.to_string();
            }
            MidiComposeProAction::TriggerLegato => {
                self.status_message = COPY_STATUS_LEGATO_APPLIED.to_string();
            }
            MidiComposeProAction::TriggerCleanup => {
                self.status_message = COPY_STATUS_CLEANUP_APPLIED.to_string();
            }
            MidiComposeProAction::TriggerTimeScale(_)
            | MidiComposeProAction::TriggerReverse
            | MidiComposeProAction::TriggerChordInversion(_)
            | MidiComposeProAction::TriggerJointTranspose(_) => {
                self.status_message = COPY_STATUS_JOINT_EDIT_APPLIED.to_string();
            }
            MidiComposeProAction::SetTheme(theme) => {
                changed = self.theme != theme;
                self.theme = theme;
            }
        }
        if changed {
            self.revision = self.revision.saturating_add(1);
        }
        changed
    }

    pub fn collect_preview_ghosts(&self, project: &Project) -> Vec<PreviewNoteGhost> {
        if matches!(self.preview_mode, TransformPreviewMode::None) {
            return Vec::new();
        }
        let Some(session) = &self.session else {
            return Vec::new();
        };
        let mut out = Vec::new();
        let has_selection = !session.selection.is_empty();

        for key in session.editable_keys() {
            let Some(track) = project.tracks.get(&key.track_id) else {
                continue;
            };
            let Some(clip) = track.clips.get(&key.clip_id) else {
                continue;
            };
            let selected_ids: BTreeSet<_> = session
                .selection
                .iter()
                .filter(|r| r.track_id == key.track_id && r.clip_id == key.clip_id)
                .map(|r| r.note_id)
                .collect();
            if has_selection && selected_ids.is_empty() {
                continue;
            }

            let plan = match self.preview_mode {
                TransformPreviewMode::None => continue,
                TransformPreviewMode::Strum => plan_strum(clip, &selected_ids, self.strum),
                TransformPreviewMode::Humanize => {
                    let groove = resolve_clip_groove_template(project, key.clip_id)
                        .ok()
                        .flatten()
                        .map(|(_, t)| t);
                    plan_humanize(clip, &selected_ids, self.humanize, groove.as_ref())
                }
                TransformPreviewMode::Legato => plan_legato(clip, &selected_ids, self.legato),
            };

            let clip_start = clip.start.get();
            for updated in plan.updated_notes {
                let orig_start = clip
                    .notes
                    .get(&updated.id)
                    .map(|n| clip_start.saturating_add(n.start_offset.get()))
                    .unwrap_or(clip_start);
                out.push(PreviewNoteGhost {
                    note_ref: JointNoteRef {
                        track_id: key.track_id,
                        clip_id: key.clip_id,
                        note_id: updated.id,
                    },
                    original_start_tick: orig_start,
                    preview_start_tick: clip_start.saturating_add(updated.start_offset.get()),
                    preview_duration_ticks: updated.duration.get(),
                    pitch: updated.pitch.get(),
                    preview_velocity: updated.velocity.get(),
                });
            }
        }
        out
    }

    pub fn collect_visible_notes(&self, project: &Project) -> Vec<GlobalMidiNoteView> {
        let Some(session) = &self.session else {
            return Vec::new();
        };
        session.collect_global_notes(project)
    }
}
