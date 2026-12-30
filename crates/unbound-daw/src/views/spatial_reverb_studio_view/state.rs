use std::collections::BTreeMap;

use unbound_daw_audio::SpatialReverbEngineTelemetry;
use unbound_daw_core::spatial_reverb_model::{
    AcousticPlacementSpec, DEFAULT_EAR_SPACING_M, EarlyReflectionSpec, FdnTailSpec,
    RoomGeometrySpec, SPATIAL_REVERB_SCHEMA_VERSION_V1, SpatialReverbProjectState,
    WallMaterialPreset as CoreWallMaterialPreset, WallMaterialSpec,
    synthesize_spatial_reverb_ir_package,
};
use unbound_daw_dsp::SpatialReverbRtParams;

use crate::views::acoustic_room_floorplan_ui::{
    AcousticRoomFloorplanIntent, AcousticRoomFloorplanState, DECAY_SPECTRUM_BANDS,
    DecaySpectrumSliceMirror, MAX_DECAY_SPECTRUM_SLICES, MAX_EARLY_REFLECTION_RAYS,
    ReflectionRayMirror, WallMaterialPreset as UiWallMaterialPreset,
};
use crate::views::reverb_decay_console_ui::{
    ConsoleFaderId, ReverbDecayConsoleAction, ReverbDecayConsoleState,
    SPATIALREV_COMBINED_MAX_PRIMITIVES, apply_reverb_decay_console_action,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const SPATIAL_REVERB_STUDIO_COMBINED_BUDGET: usize = 2350;
pub const SPATIAL_REVERB_STUDIO_HARD_CAP: usize = SPATIALREV_COMBINED_MAX_PRIMITIVES;

#[derive(Debug, Clone, PartialEq)]
pub struct SpatialReverbStudioState {
    pub theme_id: DawThemeId,
    pub floorplan: AcousticRoomFloorplanState,
    pub decay_console: ReverbDecayConsoleState,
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
            floorplan: AcousticRoomFloorplanState::demo_full_load(),
            decay_console: ReverbDecayConsoleState::demo_full_load(theme_id),
            last_telemetry: SpatialReverbEngineTelemetry::initial(),
            status_message: String::from("空间混响声学工作室已就绪"),
            seed: 0x0788_2026,
        };
        studio.refresh_synthesized_acoustics(48_000);
        studio
    }

    pub fn set_theme(&mut self, theme_id: DawThemeId) {
        self.theme_id = theme_id;
        self.decay_console.theme_id = theme_id;
    }

    pub fn apply_floorplan_intent(&mut self, intent: &AcousticRoomFloorplanIntent) {
        self.floorplan.apply_intent(intent);
        self.refresh_synthesized_acoustics(48_000);
        self.status_message = self.floorplan.status_message.clone();
    }

    pub fn apply_console_action(&mut self, action: &ReverbDecayConsoleAction) {
        apply_reverb_decay_console_action(&mut self.decay_console, action);
        self.refresh_synthesized_acoustics(48_000);
        self.status_message = self.decay_console.status_message.clone();
    }

    pub fn sync_telemetry(&mut self, telemetry: SpatialReverbEngineTelemetry) {
        self.last_telemetry = telemetry;
        if telemetry.active {
            self.floorplan.telemetry.early_rms_db = telemetry.early_rms_db;
            self.floorplan.telemetry.late_rms_db = telemetry.late_rms_db;
            self.floorplan.telemetry.early_peak_db = telemetry.wet_peak_l_db;
            self.floorplan.telemetry.late_peak_db = telemetry.wet_peak_r_db;
            self.floorplan.telemetry.effective_rt60_mid_s = telemetry.effective_rt60_mid_s;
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

    #[must_use]
    pub fn build_rt_params(&self) -> SpatialReverbRtParams {
        let core_state = self.build_core_state();
        SpatialReverbRtParams::from_core(&core_state.early, &core_state.tail)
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
