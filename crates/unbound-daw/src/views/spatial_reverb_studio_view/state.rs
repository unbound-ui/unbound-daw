use std::collections::BTreeMap;

use unbound_daw_audio::SpatialReverbEngineTelemetry;
use unbound_daw_core::acoustic_ir_synthesizer::{Iso3382Metrics, WaterfallSlice};
use unbound_daw_core::convolution_reverb_studio::ConvolutionReverbProjectState;
use unbound_daw_core::spatial_reverb_model::{
    AcousticPlacementSpec, DEFAULT_EAR_SPACING_M, EarlyReflectionSpec, FdnTailSpec,
    RoomGeometrySpec, SPATIAL_REVERB_SCHEMA_VERSION_V1, SpatialReverbProjectState,
    WallMaterialPreset as CoreWallMaterialPreset, WallMaterialSpec,
    sync_room_geometry_to_conv_spec, synthesize_conv_ir_and_iso3382,
    synthesize_spatial_reverb_ir_package,
};
use unbound_daw_dsp::partitioned_ir_reverb_dsp::ReverbTelemetrySnapshot as DspConvTelemetrySnapshot;
use unbound_daw_dsp::{SpatialReverbEngineMode, SpatialReverbRtParams};

use crate::views::acoustic_room_floorplan_ui::{
    AcousticRoomFloorplanIntent, AcousticRoomFloorplanState, DECAY_SPECTRUM_BANDS,
    DecaySpectrumSliceMirror, MAX_DECAY_SPECTRUM_SLICES, MAX_EARLY_REFLECTION_RAYS,
    ReflectionRayMirror, WallMaterialPreset as UiWallMaterialPreset,
};
use crate::views::ir_envelope_waterfall_ui::{
    IrCanvasEvent, IrEnvelopeWaterfallViewState,
    ReverbTelemetrySnapshot as UiConvTelemetrySnapshot, apply_canvas_event,
    extract_ir_preview_peaks,
};
use crate::views::reverb_decay_console_ui::{
    ConsoleFaderId, ReverbDecayConsoleAction, ReverbDecayConsoleState,
    SPATIALREV_COMBINED_MAX_PRIMITIVES, apply_reverb_decay_console_action,
};
use crate::views::reverb_room_designer_ui::{
    ReverbRoomDesignerUiState, RoomDesignerEvent, apply_room_designer_event,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const SPATIAL_REVERB_STUDIO_COMBINED_BUDGET: usize = 2350;
pub const SPATIAL_REVERB_STUDIO_HARD_CAP: usize = SPATIALREV_COMBINED_MAX_PRIMITIVES;

const CONV_WATERFALL_SLICE_COUNT: usize = 16;
const CONV_IR_PREVIEW_BINS: usize = 96;
const CONV_UI_SYNTH_DURATION_S: f64 = 1.6;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpatialReverbEngineTab {
    #[default]
    HybridSpatialRoom,
    TrueStereoConvIr,
}

impl SpatialReverbEngineTab {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::HybridSpatialRoom => "混合空间厅堂",
            Self::TrueStereoConvIr => "真立体声卷积与 IR 设计",
        }
    }

    #[must_use]
    pub const fn to_dsp_mode(self) -> SpatialReverbEngineMode {
        match self {
            Self::HybridSpatialRoom => SpatialReverbEngineMode::HybridSpatialRoom,
            Self::TrueStereoConvIr => SpatialReverbEngineMode::TrueStereoConvIr,
        }
    }

    #[must_use]
    pub const fn from_dsp_mode(mode: SpatialReverbEngineMode) -> Self {
        match mode {
            SpatialReverbEngineMode::HybridSpatialRoom => Self::HybridSpatialRoom,
            SpatialReverbEngineMode::TrueStereoConvIr => Self::TrueStereoConvIr,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpatialReverbStudioState {
    pub theme_id: DawThemeId,
    pub active_tab: SpatialReverbEngineTab,
    pub floorplan: AcousticRoomFloorplanState,
    pub decay_console: ReverbDecayConsoleState,
    pub conv_state: ConvolutionReverbProjectState,
    pub conv_waterfall_ui: IrEnvelopeWaterfallViewState,
    pub conv_room_designer_ui: ReverbRoomDesignerUiState,
    pub conv_waterfall_slices: Vec<WaterfallSlice>,
    pub conv_ir_preview_peaks: Vec<(f32, f32)>,
    pub conv_iso3382: Iso3382Metrics,
    pub conv_telemetry: DspConvTelemetrySnapshot,
    pub last_telemetry: SpatialReverbEngineTelemetry,
    pub status_message: String,
    pub seed: u64,
}

impl Default for SpatialReverbStudioState {
    fn default() -> Self {
        Self::new(DawThemeId::Dark)
    }
}

impl SpatialReverbStudioState {
    #[must_use]
    pub fn new(theme_id: DawThemeId) -> Self {
        let mut studio = Self {
            theme_id,
            active_tab: SpatialReverbEngineTab::HybridSpatialRoom,
            floorplan: AcousticRoomFloorplanState::demo_full_load(),
            decay_console: ReverbDecayConsoleState::demo_full_load(theme_id),
            conv_state: ConvolutionReverbProjectState::default_concert_hall(),
            conv_waterfall_ui: IrEnvelopeWaterfallViewState::default(),
            conv_room_designer_ui: ReverbRoomDesignerUiState::default(),
            conv_waterfall_slices: Vec::new(),
            conv_ir_preview_peaks: Vec::new(),
            conv_iso3382: Iso3382Metrics {
                rt60_t20_s: 1.95,
                rt60_t30_s: 2.02,
                edt_s: 1.84,
                clarity_c80_db: 1.2,
                definition_d50_pct: 52.0,
                center_time_ts_ms: 118.0,
                band_rt60_s: [2.25, 2.15, 2.05, 1.98, 1.82, 1.56],
            },
            conv_telemetry: DspConvTelemetrySnapshot {
                wet_peak_l_db: -12.4,
                wet_peak_r_db: -13.1,
                ducking_gain_reduction_db: 2.8,
                active_crossfade_norm: 0.0,
                active_ir_frames: 76_800,
                cpu_load_pct: 3.6,
            },
            last_telemetry: SpatialReverbEngineTelemetry::initial(),
            status_message: String::from("空间混响声学工作室已就绪"),
            seed: 0x0788_2026,
        };
        studio.refresh_synthesized_acoustics(48_000);
        studio.sync_conv_room_from_floorplan();
        studio.refresh_conv_acoustics(48_000);
        studio
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        self.decay_console.theme_id = theme_id;
    }

    pub fn set_active_tab(&mut self, tab: SpatialReverbEngineTab) {
        self.active_tab = tab;
        self.status_message = match tab {
            SpatialReverbEngineTab::HybridSpatialRoom => String::from("已切换至混合空间厅堂模式"),
            SpatialReverbEngineTab::TrueStereoConvIr => {
                String::from("已切换至真立体声卷积与 IR 设计模式")
            }
        };
    }

    #[must_use]
    pub fn ui_conv_telemetry(&self) -> UiConvTelemetrySnapshot {
        UiConvTelemetrySnapshot {
            wet_peak_l_db: self.conv_telemetry.wet_peak_l_db,
            wet_peak_r_db: self.conv_telemetry.wet_peak_r_db,
            ducking_gain_reduction_db: self.conv_telemetry.ducking_gain_reduction_db,
            active_crossfade_norm: self.conv_telemetry.active_crossfade_norm,
            active_ir_frames: self.conv_telemetry.active_ir_frames,
            cpu_load_pct: self.conv_telemetry.cpu_load_pct,
        }
    }

    pub fn sync_conv_room_from_floorplan(&mut self) {
        let core_state = self.build_core_state();
        self.conv_state.room = sync_room_geometry_to_conv_spec(&core_state);
        self.conv_state.sculpt.pre_delay_ms = core_state.early.pre_delay_ms;
        let _ = self.conv_state.validate_and_clamp();
    }

    pub fn apply_floorplan_intent(&mut self, intent: &AcousticRoomFloorplanIntent) {
        self.floorplan.apply_intent(intent);
        self.refresh_synthesized_acoustics(48_000);
        self.sync_conv_room_from_floorplan();
        self.refresh_conv_acoustics(48_000);
        self.status_message = self.floorplan.status_message.clone();
    }

    pub fn apply_console_action(&mut self, action: &ReverbDecayConsoleAction) {
        apply_reverb_decay_console_action(&mut self.decay_console, action);
        self.refresh_synthesized_acoustics(48_000);
        self.status_message = self.decay_console.status_message.clone();
    }

    pub fn apply_conv_canvas_event(&mut self, event: &IrCanvasEvent) {
        apply_canvas_event(&mut self.conv_state, &mut self.conv_waterfall_ui, event);
        self.refresh_conv_acoustics(48_000);
        self.status_message = String::from("已更新真立体声脉冲包络与塑形参数");
    }

    pub fn apply_conv_room_event(&mut self, event: &RoomDesignerEvent) {
        apply_room_designer_event(&mut self.conv_state, &mut self.conv_room_designer_ui, event);
        self.refresh_conv_acoustics(48_000);
        self.status_message = String::from("已更新真立体声厅堂声学与材质配置");
    }

    pub fn sync_telemetry(&mut self, telemetry: SpatialReverbEngineTelemetry) {
        self.last_telemetry = telemetry;
        if telemetry.active {
            self.floorplan.telemetry.early_rms_db = telemetry.early_rms_db;
            self.floorplan.telemetry.late_rms_db = telemetry.late_rms_db;
            self.floorplan.telemetry.early_peak_db = telemetry.wet_peak_l_db;
            self.floorplan.telemetry.late_peak_db = telemetry.wet_peak_r_db;
            self.floorplan.telemetry.effective_rt60_mid_s = telemetry.effective_rt60_mid_s;
            if telemetry.conv_active {
                self.conv_telemetry = DspConvTelemetrySnapshot {
                    wet_peak_l_db: telemetry.wet_peak_l_db,
                    wet_peak_r_db: telemetry.wet_peak_r_db,
                    ducking_gain_reduction_db: telemetry.conv_ducking_gr_db,
                    active_crossfade_norm: (1.0 - telemetry.mode_crossfade_norm).clamp(0.0, 1.0),
                    active_ir_frames: telemetry.conv_ir_frames as usize,
                    cpu_load_pct: telemetry.conv_cpu_load_pct,
                };
            }
        }
    }

    pub fn refresh_synthesized_acoustics(&mut self, sample_rate: u32) {
        let core_state = self.build_core_state();
        if let Ok(pkg) = synthesize_spatial_reverb_ir_package(
            &core_state,
            sample_rate,
            MAX_DECAY_SPECTRUM_SLICES,
        ) {
            let mut rays = Vec::with_capacity(pkg.ir.rays.len().min(MAX_EARLY_REFLECTION_RAYS));
            for ray in pkg.ir.rays.iter().take(MAX_EARLY_REFLECTION_RAYS) {
                rays.push(ReflectionRayMirror {
                    order: ray.order,
                    bounce_points_m: ray.bounce_points_m.clone(),
                    delay_ms: ray.delay_ms,
                    gain_linear: ray.gain_linear,
                    wall_mask: ray.wall_mask,
                });
            }
            let mut slices =
                Vec::with_capacity(pkg.decay_slices.len().min(MAX_DECAY_SPECTRUM_SLICES));
            for slice in pkg.decay_slices.iter().take(MAX_DECAY_SPECTRUM_SLICES) {
                let mut band_db = [-90.0_f32; DECAY_SPECTRUM_BANDS];
                band_db.copy_from_slice(&slice.band_db);
                slices.push(DecaySpectrumSliceMirror {
                    time_ms: slice.time_ms,
                    band_db,
                });
            }
            if !rays.is_empty() {
                self.floorplan.telemetry.active_ray_count = rays.len();
                self.floorplan.rays = rays;
            }
            if !slices.is_empty() {
                self.floorplan.decay_slices = slices;
            }
            self.floorplan.telemetry.effective_rt60_mid_s =
                self.decay_console.active_snapshot().params.rt60_mid_s;
        }
    }

    pub fn refresh_conv_acoustics(&mut self, sample_rate: u32) {
        if let Ok(pkg) = synthesize_conv_ir_and_iso3382(
            &self.conv_state,
            sample_rate,
            CONV_UI_SYNTH_DURATION_S,
            CONV_WATERFALL_SLICE_COUNT,
        ) {
            self.conv_iso3382 = pkg.iso3382;
            self.conv_waterfall_slices = pkg.waterfall_slices;
            self.conv_ir_preview_peaks = extract_ir_preview_peaks(&pkg.ir, CONV_IR_PREVIEW_BINS);
            self.conv_telemetry.active_ir_frames = pkg.ir.frame_count;
        }
    }

    #[must_use]
    pub fn build_rt_params(&self) -> SpatialReverbRtParams {
        let core_state = self.build_core_state();
        SpatialReverbRtParams::from_core_with_conv(
            &core_state.early,
            &core_state.tail,
            self.active_tab.to_dsp_mode(),
            &self.conv_state.modulation,
        )
    }

    #[must_use]
    pub fn build_core_state(&self) -> SpatialReverbProjectState {
        let mut wall_materials =
            [WallMaterialSpec::from_preset(CoreWallMaterialPreset::WoodPaneling); 6];
        for (dst, src) in wall_materials
            .iter_mut()
            .zip(self.floorplan.room.wall_materials.iter())
        {
            *dst = WallMaterialSpec::from_preset(map_ui_material_to_core(*src));
        }

        let room = RoomGeometrySpec {
            length_m: self.floorplan.room.length_m,
            width_m: self.floorplan.room.width_m,
            height_m: self.floorplan.room.height_m,
            wall_splay_deg: 2.0,
            wall_materials,
        };

        let placement = AcousticPlacementSpec {
            source_pos_m: self.floorplan.placement.source_pos_m,
            listener_pos_m: self.floorplan.placement.listener_pos_m,
            listener_yaw_deg: self.floorplan.placement.listener_yaw_deg,
            ear_spacing_m: DEFAULT_EAR_SPACING_M,
            binaural_mode: self.decay_console.binaural_monitor,
        };

        let params = self.decay_console.active_snapshot().params;
        let balance_db = f64::from(params.fader_value(ConsoleFaderId::EarlyLateBalance));
        let early_level_db = (balance_db * 0.5).clamp(-12.0, 12.0);
        let late_level_db = (-balance_db * 0.5).clamp(-12.0, 12.0);

        let early = EarlyReflectionSpec {
            max_order: 4,
            early_window_ms: 160.0,
            pre_delay_ms: f64::from(params.pre_delay_ms()),
            air_absorption_scale: 1.0
                + f64::from(params.fader_value(ConsoleFaderId::HighDamping)) * 0.015,
            early_level_db,
        };

        let tail = FdnTailSpec {
            rt60_low_s: f64::from(params.rt60_low_s),
            rt60_mid_s: f64::from(params.rt60_mid_s),
            rt60_high_s: f64::from(params.rt60_high_s),
            low_crossover_hz: f64::from(params.low_crossover_hz),
            high_crossover_hz: f64::from(params.high_crossover_hz),
            diffusion_pct: f64::from(params.fader_value(ConsoleFaderId::Diffusion)),
            mod_rate_hz: f64::from(params.fader_value(ConsoleFaderId::ModRate)),
            mod_depth_cents: f64::from(params.fader_value(ConsoleFaderId::ModDepth)),
            late_level_db,
            stereo_width_pct: f64::from(params.fader_value(ConsoleFaderId::StereoWidth)),
            dry_wet_pct: f64::from(params.dry_wet_pct()),
        };

        let active_preset_id = self.decay_console.active_preset().id.to_string();
        let slot_b_id = self.decay_console.slot_b.preset_index;
        let compare_slot_b_preset_id = Some(format!("slot_b_{slot_b_id}"));

        let mut state = SpatialReverbProjectState {
            schema_version: SPATIAL_REVERB_SCHEMA_VERSION_V1,
            active_preset_id,
            compare_slot_b_preset_id,
            room,
            placement,
            early,
            tail,
            seed: self.seed,
            custom_presets: BTreeMap::new(),
            checksum_fnv1a: 0,
        };
        let _ = state.validate_and_clamp();
        state.checksum_fnv1a = state.compute_state_fnv1a();
        state
    }

    pub fn load_from_core_state(&mut self, state: &SpatialReverbProjectState) {
        self.floorplan.room.length_m = state.room.length_m;
        self.floorplan.room.width_m = state.room.width_m;
        self.floorplan.room.height_m = state.room.height_m;
        for (dst, src) in self
            .floorplan
            .room
            .wall_materials
            .iter_mut()
            .zip(state.room.wall_materials.iter())
        {
            *dst = map_core_material_to_ui(src.preset);
        }
        self.floorplan.placement.source_pos_m = state.placement.source_pos_m;
        self.floorplan.placement.listener_pos_m = state.placement.listener_pos_m;
        self.floorplan.placement.listener_yaw_deg = state.placement.listener_yaw_deg;
        self.decay_console.binaural_monitor = state.placement.binaural_mode;
        self.seed = state.seed;

        let active = self.decay_console.active_snapshot_mut();
        active.params.rt60_low_s = state.tail.rt60_low_s as f32;
        active.params.rt60_mid_s = state.tail.rt60_mid_s as f32;
        active.params.rt60_high_s = state.tail.rt60_high_s as f32;
        active.params.low_crossover_hz = state.tail.low_crossover_hz as f32;
        active.params.high_crossover_hz = state.tail.high_crossover_hz as f32;
        active
            .params
            .set_fader_value(ConsoleFaderId::PreDelay, state.early.pre_delay_ms as f32);
        active.params.set_fader_value(
            ConsoleFaderId::EarlyLateBalance,
            (state.early.early_level_db - state.tail.late_level_db) as f32,
        );
        active
            .params
            .set_fader_value(ConsoleFaderId::Diffusion, state.tail.diffusion_pct as f32);
        active
            .params
            .set_fader_value(ConsoleFaderId::ModRate, state.tail.mod_rate_hz as f32);
        active
            .params
            .set_fader_value(ConsoleFaderId::ModDepth, state.tail.mod_depth_cents as f32);
        active.params.set_fader_value(
            ConsoleFaderId::StereoWidth,
            state.tail.stereo_width_pct as f32,
        );
        active
            .params
            .set_fader_value(ConsoleFaderId::DryWet, state.tail.dry_wet_pct as f32);
        active.params.validate_and_clamp();
        self.refresh_synthesized_acoustics(48_000);
        self.sync_conv_room_from_floorplan();
        self.refresh_conv_acoustics(48_000);
    }

    pub fn load_conv_state(&mut self, conv: &ConvolutionReverbProjectState) {
        self.conv_state = conv.clone();
        let _ = self.conv_state.validate_and_clamp();
        self.refresh_conv_acoustics(48_000);
    }
}

fn map_ui_material_to_core(preset: UiWallMaterialPreset) -> CoreWallMaterialPreset {
    match preset {
        UiWallMaterialPreset::AcousticFoam => CoreWallMaterialPreset::AcousticFoam,
        UiWallMaterialPreset::HeavyVelvet => CoreWallMaterialPreset::HeavyVelvet,
        UiWallMaterialPreset::WoodPaneling => CoreWallMaterialPreset::WoodPaneling,
        UiWallMaterialPreset::PlasterWall => CoreWallMaterialPreset::PlasterWall,
        UiWallMaterialPreset::PaintedConcrete => CoreWallMaterialPreset::PaintedConcrete,
        UiWallMaterialPreset::GlassWindow => CoreWallMaterialPreset::GlassWindow,
        UiWallMaterialPreset::MarbleStone => CoreWallMaterialPreset::MarbleStone,
        UiWallMaterialPreset::CarpetFloor => CoreWallMaterialPreset::CarpetFloor,
    }
}

fn map_core_material_to_ui(preset: CoreWallMaterialPreset) -> UiWallMaterialPreset {
    match preset {
        CoreWallMaterialPreset::AcousticFoam => UiWallMaterialPreset::AcousticFoam,
        CoreWallMaterialPreset::HeavyVelvet => UiWallMaterialPreset::HeavyVelvet,
        CoreWallMaterialPreset::WoodPaneling => UiWallMaterialPreset::WoodPaneling,
        CoreWallMaterialPreset::PlasterWall => UiWallMaterialPreset::PlasterWall,
        CoreWallMaterialPreset::PaintedConcrete => UiWallMaterialPreset::PaintedConcrete,
        CoreWallMaterialPreset::GlassWindow => UiWallMaterialPreset::GlassWindow,
        CoreWallMaterialPreset::MarbleStone => UiWallMaterialPreset::MarbleStone,
        CoreWallMaterialPreset::CarpetFloor => UiWallMaterialPreset::CarpetFloor,
    }
}
