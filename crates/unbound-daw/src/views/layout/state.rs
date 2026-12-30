use crate::views::layout::{
    BOTTOM_DRAWER_RESIZE_HANDLE_PX, BottomDrawerTab, DEFAULT_BOTTOM_DRAWER_HEIGHT_PX,
    DEFAULT_RIGHT_METER_WIDTH_PX, DEFAULT_TRACK_HEADER_WIDTH_PX, MAX_BOTTOM_DRAWER_HEIGHT_PX,
    MAX_TRACK_HEADER_WIDTH_PX, MIN_BOTTOM_DRAWER_HEIGHT_PX, MIN_TRACK_HEADER_WIDTH_PX, ToastNotice,
};

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HiDpiLayoutMetrics {
    pub scale_factor: f32,
    pub progress_bar_width_px: f32,
    pub spectrum_canvas_width_px: f32,
    pub recovery_button_gap_px: f32,
    pub compact_padding_x_px: f32,
    pub compact_padding_y_px: f32,
}

impl HiDpiLayoutMetrics {
    pub fn for_scale(scale_factor: f32) -> Self {
        let clamped_scale = if scale_factor.is_finite() && scale_factor > 0.0 {
            scale_factor.clamp(1.0, 2.0)
        } else {
            1.0
        };
        let density_ratio = 1.0 / clamped_scale.sqrt();
        Self {
            scale_factor: clamped_scale,
            progress_bar_width_px: (240.0 * density_ratio).clamp(140.0, 240.0),
            spectrum_canvas_width_px: (420.0 * density_ratio).clamp(280.0, 420.0),
            recovery_button_gap_px: if clamped_scale >= 1.25 { 8.0 } else { 6.0 },
            compact_padding_x_px: if clamped_scale >= 1.25 { 6.0 } else { 8.0 },
            compact_padding_y_px: if clamped_scale >= 1.25 { 4.0 } else { 3.0 },
        }
    }

    pub fn effective_progress_width(&self, available_width_px: f32) -> f32 {
        let avail = if available_width_px.is_finite() {
            (available_width_px * 0.34).clamp(140.0, 240.0)
        } else {
            self.progress_bar_width_px
        };
        self.progress_bar_width_px.min(avail).clamp(140.0, 240.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WorkspacePanelGeometry {
    pub timeline_width: f32,
    pub timeline_height: f32,
    pub bottom_drawer_height: f32,
    pub right_meter_width: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct WorkspaceLayoutState {
    pub bottom_drawer_open: bool,
    pub bottom_drawer_tab: BottomDrawerTab,
    pub sound_match_drawer_active: bool,
    pub automix_drawer_active: bool,
    pub stem_telemetry_drawer_active: bool,
    pub expr_drawer_active: bool,
    pub elastic_drawer_active: bool,
    pub sampler_drawer_active: bool,
    pub mastering_drawer_active: bool,
    pub tape_console_drawer_active: bool,
    pub granular_morph_drawer_active: bool,
    pub spectral_dynamics_drawer_active: bool,
    pub physical_model_drawer_active: bool,
    pub modfx_studio_drawer_active: bool,
    pub fm_additive_drawer_active: bool,
    pub vocal_pitch_harmony_drawer_active: bool,
    pub drum_trigger_studio_drawer_active: bool,
    pub dj_stem_studio_drawer_active: bool,
    pub multiband_saturator_drawer_active: bool,
    pub vocoder_studio_drawer_active: bool,
    pub electric_piano_studio_drawer_active: bool,
    pub tonewheel_organ_studio_drawer_active: bool,
    pub analog_filterbank_studio_drawer_active: bool,
    pub acoustic_drum_studio_drawer_active: bool,
    pub control_surface_studio_drawer_active: bool,
    pub broadcast_loudness_studio_drawer_active: bool,
    pub session_studio_drawer_active: bool,
    pub guitar_tab_studio_drawer_active: bool,
    pub control_room_studio_drawer_active: bool,
    pub sound_library_studio_drawer_active: bool,
    pub expression_map_studio_drawer_active: bool,
    pub film_scoring_studio_drawer_active: bool,
    pub tuning_studio_drawer_active: bool,
    pub spatial_studio_drawer_active: bool,
    pub instrument_builder_studio_drawer_active: bool,
    pub adaptive_music_studio_drawer_active: bool,
    pub preset_browser_active: bool,
    pub perf_export_drawer_active: bool,
    pub modular_studio_drawer_active: bool,
    pub polyrhythm_studio_drawer_active: bool,
    pub spatial_reverb_studio_drawer_active: bool,
    pub m6_drawer_tab: Option<crate::views::groove_pool::M6DrawerTab>,
    pub hardware_prefs_open: bool,
    pub project_archive_open: bool,
    pub streaming_delivery_open: bool,
    pub collab_proposal_review_open: bool,
    pub bottom_drawer_height_px: f32,
    pub track_header_width_px: f32,
    pub right_inspector_open: bool,
    pub right_meter_width_px: f32,
    pub toast_notice: Option<ToastNotice>,
}

impl Default for WorkspaceLayoutState {
    fn default() -> Self {
        Self {
            bottom_drawer_open: true,
            bottom_drawer_tab: BottomDrawerTab::PianoRoll,
            sound_match_drawer_active: false,
            automix_drawer_active: false,
            stem_telemetry_drawer_active: false,
            expr_drawer_active: false,
            elastic_drawer_active: false,
            sampler_drawer_active: false,
            mastering_drawer_active: false,
            tape_console_drawer_active: false,
            granular_morph_drawer_active: false,
            spectral_dynamics_drawer_active: false,
            physical_model_drawer_active: false,
            modfx_studio_drawer_active: false,
            fm_additive_drawer_active: false,
            vocal_pitch_harmony_drawer_active: false,
            drum_trigger_studio_drawer_active: false,
            dj_stem_studio_drawer_active: false,
            multiband_saturator_drawer_active: false,
            vocoder_studio_drawer_active: false,
            electric_piano_studio_drawer_active: false,
            tonewheel_organ_studio_drawer_active: false,
            analog_filterbank_studio_drawer_active: false,
            acoustic_drum_studio_drawer_active: false,
            control_surface_studio_drawer_active: false,
            broadcast_loudness_studio_drawer_active: false,
            session_studio_drawer_active: false,
            guitar_tab_studio_drawer_active: false,
            control_room_studio_drawer_active: false,
            sound_library_studio_drawer_active: false,
            expression_map_studio_drawer_active: false,
            film_scoring_studio_drawer_active: false,
            tuning_studio_drawer_active: false,
            spatial_studio_drawer_active: false,
            instrument_builder_studio_drawer_active: false,
            adaptive_music_studio_drawer_active: false,
            preset_browser_active: false,
            perf_export_drawer_active: false,
            modular_studio_drawer_active: false,
            polyrhythm_studio_drawer_active: false,
            spatial_reverb_studio_drawer_active: false,
            m6_drawer_tab: None,
            hardware_prefs_open: false,
            project_archive_open: false,
            streaming_delivery_open: false,
            collab_proposal_review_open: false,
            bottom_drawer_height_px: DEFAULT_BOTTOM_DRAWER_HEIGHT_PX,
            track_header_width_px: DEFAULT_TRACK_HEADER_WIDTH_PX,
            right_inspector_open: true,
            right_meter_width_px: DEFAULT_RIGHT_METER_WIDTH_PX,
            toast_notice: None,
        }
    }
}

impl WorkspaceLayoutState {
    pub fn toggle_bottom_drawer(&mut self) {
        self.bottom_drawer_open = !self.bottom_drawer_open;
    }

    pub fn clear_special_drawers(&mut self) {
        self.sound_match_drawer_active = false;
        self.automix_drawer_active = false;
        self.stem_telemetry_drawer_active = false;
        self.expr_drawer_active = false;
        self.elastic_drawer_active = false;
        self.sampler_drawer_active = false;
        self.mastering_drawer_active = false;
        self.tape_console_drawer_active = false;
        self.granular_morph_drawer_active = false;
        self.spectral_dynamics_drawer_active = false;
        self.physical_model_drawer_active = false;
        self.modfx_studio_drawer_active = false;
        self.fm_additive_drawer_active = false;
        self.vocal_pitch_harmony_drawer_active = false;
        self.drum_trigger_studio_drawer_active = false;
        self.dj_stem_studio_drawer_active = false;
        self.multiband_saturator_drawer_active = false;
        self.vocoder_studio_drawer_active = false;
        self.electric_piano_studio_drawer_active = false;
        self.tonewheel_organ_studio_drawer_active = false;
        self.analog_filterbank_studio_drawer_active = false;
        self.acoustic_drum_studio_drawer_active = false;
        self.control_surface_studio_drawer_active = false;
        self.broadcast_loudness_studio_drawer_active = false;
        self.session_studio_drawer_active = false;
        self.guitar_tab_studio_drawer_active = false;
        self.control_room_studio_drawer_active = false;
        self.sound_library_studio_drawer_active = false;
        self.expression_map_studio_drawer_active = false;
        self.film_scoring_studio_drawer_active = false;
        self.tuning_studio_drawer_active = false;
        self.spatial_studio_drawer_active = false;
        self.instrument_builder_studio_drawer_active = false;
        self.adaptive_music_studio_drawer_active = false;
        self.preset_browser_active = false;
        self.perf_export_drawer_active = false;
        self.modular_studio_drawer_active = false;
        self.polyrhythm_studio_drawer_active = false;
        self.spatial_reverb_studio_drawer_active = false;
        self.m6_drawer_tab = None;
    }

    pub fn select_bottom_tab(&mut self, tab: BottomDrawerTab) {
        self.bottom_drawer_tab = tab;
        self.clear_special_drawers();
        self.bottom_drawer_open = true;
    }

    pub fn select_sound_match_tab(&mut self) {
        self.clear_special_drawers();
        self.sound_match_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_automix_tab(&mut self) {
        self.clear_special_drawers();
        self.automix_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_stem_telemetry_tab(&mut self) {
        self.clear_special_drawers();
        self.stem_telemetry_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_expr_tab(&mut self) {
        self.clear_special_drawers();
        self.expr_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_elastic_tab(&mut self) {
        self.clear_special_drawers();
        self.elastic_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_sampler_tab(&mut self) {
        self.clear_special_drawers();
        self.sampler_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_mastering_tab(&mut self) {
        self.clear_special_drawers();
        self.mastering_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_tape_console_tab(&mut self) {
        self.clear_special_drawers();
        self.tape_console_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_granular_morph_tab(&mut self) {
        self.clear_special_drawers();
        self.granular_morph_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_spectral_dynamics_tab(&mut self) {
        self.clear_special_drawers();
        self.spectral_dynamics_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_physical_model_tab(&mut self) {
        self.clear_special_drawers();
        self.physical_model_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_modfx_studio_tab(&mut self) {
        self.clear_special_drawers();
        self.modfx_studio_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_fm_additive_tab(&mut self) {
        self.clear_special_drawers();
        self.fm_additive_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_vocal_pitch_harmony_tab(&mut self) {
        self.clear_special_drawers();
        self.vocal_pitch_harmony_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_drum_trigger_studio_tab(&mut self) {
        self.clear_special_drawers();
        self.drum_trigger_studio_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_dj_stem_studio_tab(&mut self) {
        self.clear_special_drawers();
        self.dj_stem_studio_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_multiband_saturator_tab(&mut self) {
        self.clear_special_drawers();
        self.multiband_saturator_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_vocoder_studio_tab(&mut self) {
        self.clear_special_drawers();
        self.vocoder_studio_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_electric_piano_studio_tab(&mut self) {
        self.clear_special_drawers();
        self.electric_piano_studio_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_tonewheel_organ_studio_tab(&mut self) {
        self.clear_special_drawers();
        self.tonewheel_organ_studio_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_analog_filterbank_studio_tab(&mut self) {
        self.clear_special_drawers();
        self.analog_filterbank_studio_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_acoustic_drum_studio_tab(&mut self) {
        self.clear_special_drawers();
        self.acoustic_drum_studio_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_control_surface_studio_tab(&mut self) {
        self.clear_special_drawers();
        self.control_surface_studio_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_broadcast_loudness_studio_tab(&mut self) {
        self.clear_special_drawers();
        self.broadcast_loudness_studio_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_session_studio_tab(&mut self) {
        self.clear_special_drawers();
        self.session_studio_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_guitar_tab_studio_tab(&mut self) {
        self.clear_special_drawers();
        self.guitar_tab_studio_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_control_room_studio_tab(&mut self) {
        self.clear_special_drawers();
        self.control_room_studio_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_sound_library_studio_tab(&mut self) {
        self.clear_special_drawers();
        self.sound_library_studio_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_expression_map_studio_tab(&mut self) {
        self.clear_special_drawers();
        self.expression_map_studio_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_film_scoring_studio_tab(&mut self) {
        self.clear_special_drawers();
        self.film_scoring_studio_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_tuning_studio_tab(&mut self) {
        self.clear_special_drawers();
        self.tuning_studio_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_spatial_studio_tab(&mut self) {
        self.clear_special_drawers();
        self.spatial_studio_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_instrument_builder_studio_tab(&mut self) {
        self.clear_special_drawers();
        self.instrument_builder_studio_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_adaptive_music_studio_tab(&mut self) {
        self.clear_special_drawers();
        self.adaptive_music_studio_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_presets_tab(&mut self) {
        self.clear_special_drawers();
        self.preset_browser_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_perf_export_tab(&mut self) {
        self.clear_special_drawers();
        self.perf_export_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_modular_studio_tab(&mut self) {
        self.clear_special_drawers();
        self.modular_studio_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_polyrhythm_studio_tab(&mut self) {
        self.clear_special_drawers();
        self.polyrhythm_studio_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_spatial_reverb_studio_tab(&mut self) {
        self.clear_special_drawers();
        self.spatial_reverb_studio_drawer_active = true;
        self.bottom_drawer_open = true;
    }

    pub fn select_m6_tab(&mut self, tab: crate::views::groove_pool::M6DrawerTab) {
        self.clear_special_drawers();
        self.m6_drawer_tab = Some(tab);
        self.bottom_drawer_open = true;
    }

    pub fn close_all_m8_modals(&mut self) {
        self.hardware_prefs_open = false;
        self.project_archive_open = false;
        self.streaming_delivery_open = false;
        self.collab_proposal_review_open = false;
    }

    pub fn has_open_m8_modal(&self) -> bool {
        self.hardware_prefs_open
            || self.project_archive_open
            || self.streaming_delivery_open
            || self.collab_proposal_review_open
    }

    pub fn open_hardware_prefs(&mut self) {
        self.close_all_m8_modals();
        self.hardware_prefs_open = true;
    }

    pub fn open_project_archive(&mut self) {
        self.close_all_m8_modals();
        self.project_archive_open = true;
    }

    pub fn open_streaming_delivery(&mut self) {
        self.close_all_m8_modals();
        self.streaming_delivery_open = true;
    }

    pub fn open_collab_proposal_review(&mut self) {
        self.close_all_m8_modals();
        self.collab_proposal_review_open = true;
    }

    pub fn resize_bottom_drawer(&mut self, next_height_px: f32) {
        if next_height_px.is_finite() {
            self.bottom_drawer_height_px =
                next_height_px.clamp(MIN_BOTTOM_DRAWER_HEIGHT_PX, MAX_BOTTOM_DRAWER_HEIGHT_PX);
        }
    }

    pub fn resize_bottom_drawer_for_viewport(
        &mut self,
        next_height_px: f32,
        viewport_height: f32,
    ) -> bool {
        if !next_height_px.is_finite() {
            return false;
        }
        let usable_h = (viewport_height - 112.0).max(200.0);
        let max_h = MAX_BOTTOM_DRAWER_HEIGHT_PX
            .min(usable_h * 0.55)
            .max(MIN_BOTTOM_DRAWER_HEIGHT_PX);
        let clamped = next_height_px.clamp(MIN_BOTTOM_DRAWER_HEIGHT_PX, max_h);
        if (clamped - self.bottom_drawer_height_px).abs() > 0.5 {
            self.bottom_drawer_height_px = clamped;
            true
        } else {
            false
        }
    }

    pub fn resize_track_header(&mut self, next_width_px: f32) {
        if next_width_px.is_finite() {
            self.track_header_width_px =
                next_width_px.clamp(MIN_TRACK_HEADER_WIDTH_PX, MAX_TRACK_HEADER_WIDTH_PX);
        }
    }

    pub fn toggle_right_inspector(&mut self) {
        self.right_inspector_open = !self.right_inspector_open;
    }

    pub fn compute_panel_rects(
        &self,
        viewport_width: f32,
        viewport_height: f32,
    ) -> WorkspacePanelGeometry {
        let chrome_height = 112.0;
        let usable_h = (viewport_height - chrome_height).max(200.0);
        let right_w = if self.right_inspector_open {
            if viewport_width < 1100.0 {
                self.right_meter_width_px.min(168.0)
            } else {
                self.right_meter_width_px
            }
        } else {
            0.0
        };
        let drawer_h = if self.bottom_drawer_open {
            self.bottom_drawer_height_px.min(usable_h * 0.55)
        } else {
            34.0
        };
        let handle_h = if self.bottom_drawer_open {
            BOTTOM_DRAWER_RESIZE_HANDLE_PX
        } else {
            0.0
        };
        let timeline_h = (usable_h - drawer_h - handle_h).max(120.0);
        let timeline_w = (viewport_width - right_w - 24.0).max(320.0);
        WorkspacePanelGeometry {
            timeline_width: timeline_w,
            timeline_height: timeline_h,
            bottom_drawer_height: drawer_h,
            right_meter_width: right_w,
        }
    }
}
