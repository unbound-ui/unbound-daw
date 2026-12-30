use unbound_app::prelude::DirtyFlags;
use unbound_daw_core::audio_to_patch::AudioToPatchPreviewMode;
use unbound_daw_core::bus::{Actor, BusError};

use crate::app::{DawApp, DawAppState};
use crate::bridge::{BridgeError, UiEngineCommand};
use crate::views::DawAction;
use crate::views::layout::{BottomDrawerTab, ToastNotice};
use crate::views::viewmodel::{WorkspaceAction, compile_workspace_action};
use crate::views::whitebox::default_synth_param;

impl DawApp {
    pub fn apply_workspace_action(
        &mut self,
        state: &mut DawAppState,
        action: WorkspaceAction,
    ) -> DirtyFlags {
        state.notice_message = None;
        match action {
            WorkspaceAction::SetBottomDrawerTab(tab) => {
                self.workspace.layout.select_bottom_tab(tab);
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectSoundMatchTab => {
                self.workspace.layout.select_sound_match_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectAutoMixTab => {
                self.workspace.layout.select_automix_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectStemTelemetryTab => {
                self.workspace.layout.select_stem_telemetry_tab();
                if self.workspace.freeze_ui.stem_reports.is_empty() {
                    let reports = self.bridge.analyze_track_stems_recommended();
                    self.workspace.freeze_ui.set_stem_reports(reports);
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectMidiExprTab => {
                self.workspace.layout.select_expr_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectTimelineElasticTab => {
                self.workspace.layout.select_elastic_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectSamplerMatrixTab => {
                self.workspace.layout.select_sampler_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectMasteringRackTab => {
                self.workspace.layout.select_mastering_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectTapeConsoleStudioTab => {
                self.workspace.layout.select_tape_console_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectGranularMorphStudioTab => {
                self.workspace.layout.select_granular_morph_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectSpectralDynamicsStudioTab => {
                self.workspace.layout.select_spectral_dynamics_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectPhysicalModelStudioTab => {
                self.workspace.layout.select_physical_model_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectModFxStudioTab => {
                self.workspace.layout.select_modfx_studio_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectFmAdditiveStudioTab => {
                self.workspace.layout.select_fm_additive_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectVocalPitchHarmonyStudioTab => {
                self.workspace.layout.select_vocal_pitch_harmony_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectDrumTriggerStudioTab => {
                self.workspace.layout.select_drum_trigger_studio_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectDjStemStudioTab => {
                self.workspace.layout.select_dj_stem_studio_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectMultibandSaturatorStudioTab => {
                self.workspace.layout.select_multiband_saturator_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectVocoderStudioTab => {
                self.workspace.layout.select_vocoder_studio_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectElectricPianoStudioTab => {
                self.workspace.layout.select_electric_piano_studio_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectTonewheelOrganStudioTab => {
                self.workspace.layout.select_tonewheel_organ_studio_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectAnalogFilterbankStudioTab => {
                self.workspace.layout.select_analog_filterbank_studio_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectAcousticDrumStudioTab => {
                self.workspace.layout.select_acoustic_drum_studio_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectControlSurfaceStudioTab => {
                self.workspace.layout.select_control_surface_studio_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectBroadcastLoudnessStudioTab => {
                self.workspace.layout.select_broadcast_loudness_studio_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectSessionStudioTab => {
                self.workspace.layout.select_session_studio_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectGuitarTabStudioTab => {
                self.workspace.layout.select_guitar_tab_studio_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectControlRoomStudioTab => {
                self.workspace.layout.select_control_room_studio_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectSoundLibraryStudioTab => {
                self.workspace.layout.select_sound_library_studio_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectExpressionMapStudioTab => {
                self.workspace.layout.select_expression_map_studio_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectFilmScoringStudioTab => {
                self.workspace.layout.select_film_scoring_studio_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectHarmonyWorkbenchTab => {
                self.workspace.layout.select_harmony_workbench_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::TriggerHarmonyPadAudition {
                pad_index,
                velocity_u7,
                track_index,
            } => {
                let _ =
                    self.bridge
                        .harmony_studio_audition_pad(pad_index, velocity_u7, track_index);
                DirtyFlags::PAINT
            }
            WorkspaceAction::ConvertAudioClipToMidi { mode, .. } => {
                self.workspace.harmony_workbench.preview_state.params.mode =
                    crate::bridge::harmony_studio_bridge::map_dsp_mode_to_preview(mode);
                self.workspace.layout.select_harmony_workbench_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::AnalyzeAudioClipHarmony { .. } => {
                self.workspace.harmony_workbench.preview_state.params.mode =
                    crate::views::audio_to_midi_preview_ui::ConversionMode::Harmony;
                self.workspace.layout.select_harmony_workbench_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectPresetLibraryTab => {
                self.workspace.layout.select_presets_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectPerfExportHudTab => {
                self.workspace.layout.select_perf_export_tab();
                self.bridge
                    .m4_sample_telemetry(&mut self.workspace.perf_export_hud);
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectModularStudioTab => self.select_modular_studio_tab(),
            WorkspaceAction::SelectPolyrhythmStudioTab => {
                self.workspace.layout.select_polyrhythm_studio_tab();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::ModularPatchbayIntent(intent) => {
                self.handle_modular_patchbay_intent(state, intent)
            }
            WorkspaceAction::ModularMacroBrowserAction(action) => {
                self.handle_modular_macro_browser_action(state, action)
            }
            WorkspaceAction::ModularCommitPatch => self.handle_modular_commit_patch(state),
            WorkspaceAction::SelectSpatialReverbStudioTab => {
                self.select_spatial_reverb_studio_tab()
            }
            WorkspaceAction::SpatialReverbSelectEngineTab(tab) => {
                self.handle_spatial_reverb_select_engine_tab(state, tab)
            }
            WorkspaceAction::SpatialReverbFloorplanIntent(intent) => {
                self.handle_spatial_reverb_floorplan_intent(state, intent)
            }
            WorkspaceAction::SpatialReverbConsoleAction(action) => {
                self.handle_spatial_reverb_console_action(state, action)
            }
            WorkspaceAction::SpatialReverbConvCanvasEvent(event) => {
                self.handle_spatial_reverb_conv_canvas_event(state, event)
            }
            WorkspaceAction::SpatialReverbConvRoomEvent(event) => {
                self.handle_spatial_reverb_conv_room_event(state, event)
            }
            WorkspaceAction::SpatialReverbCommitState => {
                self.handle_spatial_reverb_commit_state(state)
            }
            WorkspaceAction::SelectM6DrawerTab(tab) => self.select_m6_drawer_tab(state, tab),
            WorkspaceAction::ToggleWorkspaceViewMode => self.toggle_workspace_view_mode(state),
            WorkspaceAction::LoadM3Preset(preset_id) => {
                let dirty = self.apply_m3_preset_load(state, &preset_id);
                for row in &mut self.workspace.perf_export_hud.preset_rows {
                    row.is_loaded = row.preset_id == preset_id;
                }
                dirty
            }
            WorkspaceAction::FreezePanel(panel_action) => {
                self.apply_freeze_panel_action(state, panel_action)
            }
            WorkspaceAction::ToggleBottomDrawer => {
                self.workspace.layout.toggle_bottom_drawer();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SetBottomDrawerHeight(height) => {
                self.workspace.layout.resize_bottom_drawer(height);
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::ToggleRightInspector => {
                self.workspace.layout.toggle_right_inspector();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SetTimelineQuantize(grid) => {
                self.workspace.timeline.quantize_grid = grid;
                DirtyFlags::PAINT
            }
            WorkspaceAction::SetPianoRollQuantize(grid) => {
                self.workspace.piano_roll.quantize_grid = grid;
                DirtyFlags::PAINT
            }
            WorkspaceAction::SelectTrack { track_id } => {
                self.workspace.timeline.selected_track_id = Some(track_id);
                let project = self.bridge.active_project();
                if let Some(track) = project.tracks.get(&track_id) {
                    self.workspace.timeline.selected_clip_id = track.clips.keys().next().copied();
                }
                if let Some(idx) = project.tracks.keys().position(|id| *id == track_id) {
                    let _ = self.dispatch_bridge(state, UiEngineCommand::SelectTrack(idx));
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectClip { track_id, clip_id } => {
                self.workspace.timeline.selected_track_id = Some(track_id);
                self.workspace.timeline.selected_clip_id = Some(clip_id);
                DirtyFlags::PAINT
            }
            WorkspaceAction::SeekTick(tick) => {
                let _ = self.dispatch_bridge(state, UiEngineCommand::SeekTick(tick));
                DirtyFlags::PAINT
            }
            WorkspaceAction::LiveNoteOn {
                track_id,
                pitch,
                velocity,
            } => {
                let project = self.bridge.active_project();
                if let Some(idx) = project.tracks.keys().position(|id| *id == track_id) {
                    let _ = self.dispatch_bridge(
                        state,
                        UiEngineCommand::LiveNoteOn {
                            track_index: idx,
                            pitch,
                            velocity,
                        },
                    );
                }
                DirtyFlags::PAINT
            }
            WorkspaceAction::LiveNoteOff { track_id, pitch } => {
                let project = self.bridge.active_project();
                if let Some(idx) = project.tracks.keys().position(|id| *id == track_id) {
                    let _ = self.dispatch_bridge(
                        state,
                        UiEngineCommand::LiveNoteOff {
                            track_index: idx,
                            pitch,
                        },
                    );
                }
                DirtyFlags::PAINT
            }
            WorkspaceAction::SetSynthParamFine { key, value } => {
                self.apply_action(state, DawAction::SetSynthParam { key, value })
            }
            WorkspaceAction::ResetSynthParam { key } => {
                let value = default_synth_param(key);
                self.apply_action(state, DawAction::SetSynthParam { key, value })
            }
            WorkspaceAction::InspectFxNode { track_id, .. } => {
                self.workspace.timeline.selected_track_id = Some(track_id);
                let project = self.bridge.active_project();
                if let Some(idx) = project.tracks.keys().position(|id| *id == track_id) {
                    let _ = self.dispatch_bridge(state, UiEngineCommand::SelectTrack(idx));
                }
                self.workspace
                    .layout
                    .select_bottom_tab(BottomDrawerTab::Whitebox);
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::ToggleDiffGhostOverlay => {
                self.diff_ghost_hidden = !self.diff_ghost_hidden;
                self.sync_workspace_from_bridge();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::OpenCollabDiff => self.handle_open_collab_diff(state),
            WorkspaceAction::ToggleCollabAbPreview => self.handle_toggle_collab_ab_preview(state),
            WorkspaceAction::RollbackLastCollab => self.handle_rollback_last_collab(state),
            WorkspaceAction::ToggleAutomationOverlay => {
                self.workspace.timeline.automation.toggle_visible();
                if self.workspace.timeline.automation.visible
                    && self
                        .workspace
                        .timeline
                        .automation
                        .selected_lane_id
                        .is_none()
                {
                    let project = self.bridge.active_project();
                    self.workspace.timeline.automation.selected_lane_id =
                        project.automation_lanes.keys().next().copied();
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SelectAutomationLane { lane_id } => {
                if lane_id.is_some() {
                    self.workspace.timeline.automation.visible = true;
                }
                self.workspace.timeline.automation.select_lane(lane_id);
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::ImportReferenceAudio => self.handle_import_reference_audio(state),
            WorkspaceAction::StartAudioToPatch { track_id } => {
                self.handle_start_audio_to_patch(state, track_id)
            }
            WorkspaceAction::StopAudioToPatch => self.handle_rollback_audio_to_patch(state),
            WorkspaceAction::SelectAudioToPatchCandidate { candidate_index } => self
                .handle_preview_audio_to_patch(
                    state,
                    AudioToPatchPreviewMode::CandidatePatch,
                    Some(candidate_index),
                ),
            WorkspaceAction::SetAudioToPatchPreviewMode(mode) => {
                self.handle_preview_audio_to_patch(state, mode, None)
            }
            WorkspaceAction::ApplyAudioToPatchCandidate { candidate_index } => {
                self.handle_apply_audio_to_patch(state, Some(candidate_index))
            }
            WorkspaceAction::RollbackAudioToPatch => self.handle_rollback_audio_to_patch(state),
            WorkspaceAction::StartAutoMix => self.handle_start_automix(state),
            WorkspaceAction::SetAutoMixPreviewSlot {
                slot,
                candidate_index,
            } => self.handle_preview_automix(state, slot, candidate_index),
            WorkspaceAction::ApplyAutoMixCandidate { candidate_index } => {
                self.handle_apply_automix(state, candidate_index)
            }
            WorkspaceAction::RollbackAutoMix => self.handle_rollback_automix(state),
            WorkspaceAction::TriggerRecoveryAction(action) => {
                self.handle_recovery_action(state, action)
            }
            WorkspaceAction::ToggleMidiRecord => {
                let project = self.bridge.active_project();
                let track_id = self
                    .workspace
                    .timeline
                    .selected_track_id
                    .or_else(|| project.tracks.keys().next().copied());
                if let Some(tid) = track_id {
                    match self.bridge.toggle_midi_record(tid) {
                        Ok(snap) => {
                            self.workspace.midi_recording = Some(snap);
                            state.snapshot = self.bridge.snapshot();
                            self.sync_workspace_from_bridge();
                        }
                        Err(err) => {
                            state.notice_message = Some(err.to_string());
                        }
                    }
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            WorkspaceAction::SetMidiRecordMode(mode) => {
                self.workspace.midi_recording = Some(self.bridge.set_midi_record_mode(mode));
                DirtyFlags::PAINT
            }
            WorkspaceAction::CycleMidiInputPort => {
                self.workspace.midi_recording = Some(self.bridge.cycle_midi_input_port());
                DirtyFlags::PAINT
            }
            WorkspaceAction::RequestOpenProject => self.handle_request_open_project(state),
            WorkspaceAction::RequestSaveProject => self.handle_request_save_project(state),
            WorkspaceAction::CycleAudioInputDevice => self.handle_cycle_audio_input_device(),
            WorkspaceAction::SetTextInputFocus { widget_key, kind } => {
                self.handle_set_text_input_focus(widget_key, kind)
            }
            WorkspaceAction::OpenHardwarePrefs => self.open_hardware_prefs_modal(),
            WorkspaceAction::OpenProjectArchive => self.open_project_archive_modal(
                crate::views::project_archive::ArchiveDialogTab::ArchiveConfirm,
            ),
            WorkspaceAction::OpenAssetRelocator => self.open_project_archive_modal(
                crate::views::project_archive::ArchiveDialogTab::MissingAssetRelocator,
            ),
            WorkspaceAction::OpenStreamingDelivery => self.open_streaming_delivery_modal(),
            WorkspaceAction::OpenCollabProposalReview => self.open_collab_proposal_review_modal(),
            WorkspaceAction::CloseM8Overlays => {
                self.workspace.layout.close_all_m8_modals();
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
            ref tx_action => {
                let is_ensure_lane =
                    matches!(tx_action, WorkspaceAction::EnsureTrackAutomationLane { .. });
                let project = self.bridge.active_project();
                match compile_workspace_action(&project, tx_action, Actor::Human) {
                    Ok(Some(tx)) => match self.bridge.dispatch_transaction(tx) {
                        Ok(snapshot) => {
                            state.snapshot = snapshot;
                            self.workspace.project_bundle.mark_dirty();
                            if is_ensure_lane {
                                self.workspace.timeline.automation.visible = true;
                                let updated = self.bridge.active_project();
                                self.workspace.timeline.automation.selected_lane_id =
                                    updated.automation_lanes.keys().last().copied();
                            }
                            self.sync_workspace_from_bridge();
                        }
                        Err(err) => {
                            if let BridgeError::Bus(BusError::TrackFrozenWriteProtected {
                                track_id,
                            }) = &err
                            {
                                let msg = "当前音轨已冻结，请先解冻后再编辑".to_string();
                                self.workspace.freeze_ui.write_guard_track_id = Some(*track_id);
                                self.workspace.layout.toast_notice = Some(ToastNotice {
                                    message: msg.clone(),
                                    detail: None,
                                    is_error: true,
                                });
                                state.notice_message = Some(msg);
                            } else {
                                state.notice_message = Some(err.to_string());
                            }
                        }
                    },
                    Ok(None) => {
                        if is_ensure_lane {
                            self.workspace.timeline.automation.visible = true;
                        }
                    }
                    Err(err) => {
                        state.notice_message = Some(err.to_string());
                    }
                }
                DirtyFlags::PAINT | DirtyFlags::LAYOUT
            }
        }
    }
}
