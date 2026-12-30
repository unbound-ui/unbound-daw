use std::collections::{BTreeMap, BTreeSet};

use unbound_daw_core::id::{ClipId, NoteId};
use unbound_daw_core::model::{MidiClip, MidiNote, MidiPitch, MidiVelocity};
use unbound_daw_core::mpe_expression::{
    ClipMpeExpressionStore, ExpressionCurveMode, ExpressionLaneKind, MpeChannelAllocator,
    MpeExpressionHistory, MpeExpressionUndoRecord, MpeZoneConfig, MpeZoneKind, NoteExpression,
    VelocityBrushInterpolation, VelocityBrushStroke, VelocityDynamicsSpec, VelocityEditTarget,
    VelocityRampCurve, VelocityRampSpec, VelocityRandomizeSpec, VelocityStrokePoint,
    apply_velocity_brush, apply_velocity_dynamics, apply_velocity_ramp, apply_velocity_randomize,
};
use unbound_daw_core::patch::NonEmptyString;
use unbound_daw_core::timebase::{PPQ, Tick, TickDuration};
use unbound_ui::theme::ThemeKind;

use crate::views::mpe_expression::copy::{
    COPY_BTN_APPLY_BRUSH, COPY_BTN_APPLY_COMPRESS, COPY_BTN_APPLY_CRESCENDO,
    COPY_BTN_APPLY_DECRESCENDO, COPY_BTN_APPLY_EXPAND, COPY_BTN_APPLY_RANDOMIZE,
    COPY_STATUS_BRUSH_APPLIED, COPY_STATUS_COMPRESS_APPLIED, COPY_STATUS_CRESCENDO_APPLIED,
    COPY_STATUS_DECRESCENDO_APPLIED, COPY_STATUS_EXPAND_APPLIED, COPY_STATUS_NOTHING_TO_REDO,
    COPY_STATUS_NOTHING_TO_UNDO, COPY_STATUS_RANDOMIZE_APPLIED, COPY_STATUS_READY,
    COPY_STATUS_REDONE, COPY_STATUS_UNDONE, COPY_STATUS_ZONE_UPDATED,
};
use crate::views::mpe_expression::types::{MpeWorkbenchAction, MpeWorkbenchTool};

#[derive(Debug, Clone)]
pub struct MpeWorkbenchState {
    pub theme: ThemeKind,
    pub clip: MidiClip,
    pub store: ClipMpeExpressionStore,
    pub allocator: MpeChannelAllocator,
    pub history: MpeExpressionHistory,
    pub selected_note_id: Option<NoteId>,
    pub selected_notes: BTreeSet<NoteId>,
    pub active_tool: MpeWorkbenchTool,
    pub active_lane: ExpressionLaneKind,
    pub show_inline_pitch_overlay: bool,
    pub ramp_curve: VelocityRampCurve,
    pub dynamics_spec: VelocityDynamicsSpec,
    pub randomize_spec: VelocityRandomizeSpec,
    pub brush_preview_points: Vec<VelocityStrokePoint>,
    pub status_message: String,
}

impl MpeWorkbenchState {
    pub fn demo_showcase(theme: ThemeKind) -> Self {
        let step = PPQ / 2;
        let specs: [(u64, u64, u8, u8); 10] = [
            (0, step * 2, 60, 52),
            (step * 2, step * 2, 64, 66),
            (step * 4, step * 2, 67, 78),
            (step * 6, step * 2, 71, 92),
            (step * 8, step * 3, 72, 108),
            (step * 11, step, 71, 96),
            (step * 12, step * 2, 69, 88),
            (step * 14, step * 2, 67, 102),
            (step * 16, step * 3, 74, 118),
            (step * 19, step * 3, 72, 84),
        ];

        let mut notes = BTreeMap::new();
        let mut store = ClipMpeExpressionStore::new(MpeZoneConfig::default());
        let mut allocator =
            MpeChannelAllocator::new(MpeZoneConfig::default()).unwrap_or_else(|_| unreachable!());

        for (idx, (start, dur, pitch, vel)) in specs.into_iter().enumerate() {
            let note_id = NoteId::new((idx + 1) as u64);
            let midi_note = MidiNote {
                id: note_id,
                start_offset: Tick::new(start),
                duration: TickDuration::new(dur).unwrap_or_else(|_| unreachable!()),
                pitch: MidiPitch::new(pitch).unwrap_or_else(|_| unreachable!()),
                velocity: MidiVelocity::new(vel).unwrap_or_else(|_| unreachable!()),
                extra_fields: BTreeMap::new(),
            };
            notes.insert(note_id, midi_note);
            let _ = allocator.note_on(MpeZoneKind::Lower, note_id);

            let mut expr = NoteExpression::new(note_id);
            let bend_peak = match idx % 4 {
                0 => 2.5,
                1 => -3.0,
                2 => 7.0,
                _ => -1.5,
            };
            let _ = expr
                .pitch_bend
                .upsert_keyframe(0.0, 0.0, ExpressionCurveMode::SCurve);
            let _ = expr.pitch_bend.upsert_keyframe(
                0.35,
                bend_peak,
                ExpressionCurveMode::Exponential { curvature: 1.4 },
            );
            let _ = expr.pitch_bend.upsert_keyframe(
                0.75,
                bend_peak * 0.45,
                ExpressionCurveMode::SCurve,
            );
            let _ = expr
                .pitch_bend
                .upsert_keyframe(1.0, 0.0, ExpressionCurveMode::Linear);

            let slide_low = 0.22 + (idx as f64 * 0.04).min(0.25);
            let slide_hi = (0.72 + (idx % 3) as f64 * 0.1).min(0.96);
            let _ = expr
                .slide
                .upsert_keyframe(0.0, slide_low, ExpressionCurveMode::SCurve);
            let _ = expr
                .slide
                .upsert_keyframe(0.55, slide_hi, ExpressionCurveMode::Linear);
            let _ = expr.slide.upsert_keyframe(
                1.0,
                (slide_hi - 0.18).max(0.1),
                ExpressionCurveMode::Linear,
            );

            let press_peak = 0.58 + (idx % 4) as f64 * 0.11;
            let _ = expr.pressure.upsert_keyframe(
                0.0,
                0.12,
                ExpressionCurveMode::Exponential { curvature: 1.8 },
            );
            let _ = expr.pressure.upsert_keyframe(
                0.45,
                press_peak.min(0.98),
                ExpressionCurveMode::SCurve,
            );
            let _ = expr
                .pressure
                .upsert_keyframe(1.0, 0.18, ExpressionCurveMode::Linear);

            let _ = expr.set_release_velocity(58 + (idx as u8 * 4));
            let _ = expr.set_chance_percent(96.0 - (idx % 3) as f64 * 4.0);
            let _ = expr.set_velocity_range(6 + (idx as u8 % 5) * 2);
            store.notes.insert(note_id, expr);
        }

        let total_ticks = step * 22;
        let clip = MidiClip {
            id: ClipId::new(1),
            name: NonEmptyString::new("daw_mpe_demo_clip").unwrap_or_else(|_| unreachable!()),
            start: Tick::new(0),
            duration: TickDuration::new(total_ticks).unwrap_or_else(|_| unreachable!()),
            notes,
            extra_fields: BTreeMap::new(),
        };

        let brush_preview_points = vec![
            VelocityStrokePoint {
                tick: Tick::new(0),
                velocity_norm: 0.38,
            },
            VelocityStrokePoint {
                tick: Tick::new(step * 6),
                velocity_norm: 0.72,
            },
            VelocityStrokePoint {
                tick: Tick::new(step * 12),
                velocity_norm: 0.64,
            },
            VelocityStrokePoint {
                tick: Tick::new(step * 16),
                velocity_norm: 0.92,
            },
            VelocityStrokePoint {
                tick: Tick::new(step * 21),
                velocity_norm: 0.68,
            },
        ];

        let first_note = NoteId::new(5);
        let mut selected_notes = BTreeSet::new();
        selected_notes.insert(first_note);

        Self {
            theme,
            clip,
            store,
            allocator,
            history: MpeExpressionHistory::default(),
            selected_note_id: Some(first_note),
            selected_notes,
            active_tool: MpeWorkbenchTool::PitchCurve,
            active_lane: ExpressionLaneKind::PitchBend,
            show_inline_pitch_overlay: true,
            ramp_curve: VelocityRampCurve::Exponential { exponent: 1.6 },
            dynamics_spec: VelocityDynamicsSpec {
                ratio: 0.75,
                pivot: 76,
                offset: 0,
                min_clamp: 28,
                max_clamp: 122,
            },
            randomize_spec: VelocityRandomizeSpec {
                amount: 10,
                seed: 2026_0435,
                min_clamp: 24,
                max_clamp: 124,
            },
            brush_preview_points,
            status_message: COPY_STATUS_READY.to_owned(),
        }
    }

    pub fn edit_target(&self) -> VelocityEditTarget {
        if self.selected_notes.len() > 1 {
            VelocityEditTarget::SelectedNotes(self.selected_notes.clone())
        } else {
            VelocityEditTarget::AllNotes
        }
    }

    pub fn clip_span_ticks(&self) -> (Tick, Tick) {
        let mut min_t = u64::MAX;
        let mut max_t = 0_u64;
        for note in self.clip.notes.values() {
            min_t = min_t.min(note.start_offset.get());
            max_t = max_t.max(note.start_offset.get());
        }
        if min_t == u64::MAX {
            (Tick::new(0), Tick::new(self.clip.duration.get()))
        } else {
            (Tick::new(min_t), Tick::new(max_t))
        }
    }

    pub fn apply_action(&mut self, action: MpeWorkbenchAction) -> bool {
        match action {
            MpeWorkbenchAction::SelectTool(tool) => {
                self.active_tool = tool;
                match tool {
                    MpeWorkbenchTool::PitchCurve => {
                        self.active_lane = ExpressionLaneKind::PitchBend;
                    }
                    MpeWorkbenchTool::SlideCurve => {
                        self.active_lane = ExpressionLaneKind::Slide;
                    }
                    MpeWorkbenchTool::PressureCurve => {
                        self.active_lane = ExpressionLaneKind::Pressure;
                    }
                    MpeWorkbenchTool::VelocityBrush
                    | MpeWorkbenchTool::VelocityRamp
                    | MpeWorkbenchTool::VelocityDynamics => {}
                }
                true
            }
            MpeWorkbenchAction::SelectActiveLane(lane) => {
                self.active_lane = lane;
                true
            }
            MpeWorkbenchAction::SelectNote(note_id) => {
                if self.clip.notes.contains_key(&note_id) {
                    self.selected_note_id = Some(note_id);
                    self.selected_notes.clear();
                    self.selected_notes.insert(note_id);
                    true
                } else {
                    false
                }
            }
            MpeWorkbenchAction::ToggleInlinePitchOverlay => {
                self.show_inline_pitch_overlay = !self.show_inline_pitch_overlay;
                true
            }
            MpeWorkbenchAction::SetRampCurve(curve) => {
                if curve.validate().is_ok() {
                    self.ramp_curve = curve;
                    true
                } else {
                    false
                }
            }
            MpeWorkbenchAction::ApplyCrescendoRamp => {
                let (start_tick, end_tick) = self.clip_span_ticks();
                let spec = VelocityRampSpec {
                    start_tick,
                    end_tick,
                    start_velocity: 36,
                    end_velocity: 122,
                    curve: self.ramp_curve,
                };
                let target = self.edit_target();
                if let Ok(batch) = apply_velocity_ramp(&mut self.clip, &target, &spec) {
                    if !batch.is_empty() {
                        self.history
                            .push(MpeExpressionUndoRecord::from_velocity_batch(
                                COPY_BTN_APPLY_CRESCENDO,
                                batch,
                            ));
                    }
                    self.status_message = COPY_STATUS_CRESCENDO_APPLIED.to_owned();
                    true
                } else {
                    false
                }
            }
            MpeWorkbenchAction::ApplyDecrescendoRamp => {
                let (start_tick, end_tick) = self.clip_span_ticks();
                let spec = VelocityRampSpec {
                    start_tick,
                    end_tick,
                    start_velocity: 118,
                    end_velocity: 34,
                    curve: self.ramp_curve,
                };
                let target = self.edit_target();
                if let Ok(batch) = apply_velocity_ramp(&mut self.clip, &target, &spec) {
                    if !batch.is_empty() {
                        self.history
                            .push(MpeExpressionUndoRecord::from_velocity_batch(
                                COPY_BTN_APPLY_DECRESCENDO,
                                batch,
                            ));
                    }
                    self.status_message = COPY_STATUS_DECRESCENDO_APPLIED.to_owned();
                    true
                } else {
                    false
                }
            }
            MpeWorkbenchAction::ApplyPreviewBrushStroke => {
                let stroke = VelocityBrushStroke {
                    points: self.brush_preview_points.clone(),
                    interpolation: VelocityBrushInterpolation::Smooth,
                    blend: 1.0,
                };
                let target = self.edit_target();
                if let Ok(batch) = apply_velocity_brush(&mut self.clip, &target, &stroke) {
                    if !batch.is_empty() {
                        self.history
                            .push(MpeExpressionUndoRecord::from_velocity_batch(
                                COPY_BTN_APPLY_BRUSH,
                                batch,
                            ));
                    }
                    self.status_message = COPY_STATUS_BRUSH_APPLIED.to_owned();
                    true
                } else {
                    false
                }
            }
            MpeWorkbenchAction::ApplyVelocityCompression => {
                let spec = VelocityDynamicsSpec {
                    ratio: 0.65,
                    ..self.dynamics_spec
                };
                self.dynamics_spec = spec;
                let target = self.edit_target();
                if let Ok(batch) = apply_velocity_dynamics(&mut self.clip, &target, &spec) {
                    if !batch.is_empty() {
                        self.history
                            .push(MpeExpressionUndoRecord::from_velocity_batch(
                                COPY_BTN_APPLY_COMPRESS,
                                batch,
                            ));
                    }
                    self.status_message = COPY_STATUS_COMPRESS_APPLIED.to_owned();
                    true
                } else {
                    false
                }
            }
            MpeWorkbenchAction::ApplyVelocityExpansion => {
                let spec = VelocityDynamicsSpec {
                    ratio: 1.35,
                    ..self.dynamics_spec
                };
                self.dynamics_spec = spec;
                let target = self.edit_target();
                if let Ok(batch) = apply_velocity_dynamics(&mut self.clip, &target, &spec) {
                    if !batch.is_empty() {
                        self.history
                            .push(MpeExpressionUndoRecord::from_velocity_batch(
                                COPY_BTN_APPLY_EXPAND,
                                batch,
                            ));
                    }
                    self.status_message = COPY_STATUS_EXPAND_APPLIED.to_owned();
                    true
                } else {
                    false
                }
            }
            MpeWorkbenchAction::ApplyVelocityRandomize => {
                let spec = self.randomize_spec;
                let target = self.edit_target();
                if let Ok(batch) = apply_velocity_randomize(&mut self.clip, &target, &spec) {
                    if !batch.is_empty() {
                        self.history
                            .push(MpeExpressionUndoRecord::from_velocity_batch(
                                COPY_BTN_APPLY_RANDOMIZE,
                                batch,
                            ));
                    }
                    self.status_message = COPY_STATUS_RANDOMIZE_APPLIED.to_owned();
                    true
                } else {
                    false
                }
            }
            MpeWorkbenchAction::SetZoneConfig(config) => {
                if self.allocator.reconfigure(config).is_ok() {
                    self.store.zone_config = config;
                    for &note_id in self.clip.notes.keys() {
                        let zone = if config.lower_member_channels > 0 {
                            MpeZoneKind::Lower
                        } else {
                            MpeZoneKind::Upper
                        };
                        let _ = self.allocator.note_on(zone, note_id);
                    }
                    self.status_message = COPY_STATUS_ZONE_UPDATED.to_owned();
                    true
                } else {
                    false
                }
            }
            MpeWorkbenchAction::Undo => {
                if self.history.undo(&mut self.clip, &mut self.store).is_ok() {
                    self.status_message = COPY_STATUS_UNDONE.to_owned();
                    true
                } else {
                    self.status_message = COPY_STATUS_NOTHING_TO_UNDO.to_owned();
                    false
                }
            }
            MpeWorkbenchAction::Redo => {
                if self.history.redo(&mut self.clip, &mut self.store).is_ok() {
                    self.status_message = COPY_STATUS_REDONE.to_owned();
                    true
                } else {
                    self.status_message = COPY_STATUS_NOTHING_TO_REDO.to_owned();
                    false
                }
            }
            MpeWorkbenchAction::SetTheme(theme) => {
                self.theme = theme;
                true
            }
        }
    }
}
