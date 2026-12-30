use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU16, AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::model::Project;
use unbound_daw_core::spatial_bed_model::{
    BedLayoutKind as CoreBedLayoutKind, SpatialBedError, SpatialNodeKind as CoreSpatialNodeKind,
    SpatialStudioProjectState,
};
use unbound_daw_core::spatial_studio_bridge::save_project_spatial_studio_state;
use unbound_daw_dsp::nodes::spatial_studio_processor::SpatialStudioTelemetrySnapshot;

use crate::views::spatial_dome_ui::{
    BedLayoutKind as DomeBedLayoutKind, SpatialDomeEvent, SpatialDomeObject, SpatialDomeUiState,
    SpatialNodeKind as DomeSpatialNodeKind, SphericalPosition as DomeSphericalPosition,
    TrajectoryInterpMode, TrajectoryKeyframe as DomeTrajectoryKeyframe, apply_dome_event,
};
use crate::views::surround_matrix_ui::{
    BedLayoutMode, LfeCrossoverHz, MonitorOutputMode, SPEAKER_CHANNEL_COUNT, SpeakerSlotId,
    SurroundMatrixAction, SurroundMatrixState,
};

#[derive(Debug, Default)]
pub struct SpatialStudioLockFreeBridge {
    param_revision: AtomicU64,
    telemetry_sequence: AtomicU64,
    bed_layout_u8: AtomicU8,
    monitor_mode_u8: AtomicU8,
    lfe_cutoff_hz: AtomicU16,
    lfe_enabled: AtomicBool,
    source_azimuth_bits: AtomicU32,
    source_elevation_bits: AtomicU32,
    source_spread_bits: AtomicU32,
    itd_us_bits: AtomicU32,
    ild_4khz_db_bits: AtomicU32,
    pinna_notch_hz_bits: AtomicU32,
    binaural_rms_l_bits: AtomicU32,
    binaural_rms_r_bits: AtomicU32,
    phase_correlation_bits: AtomicU32,
    lfe_rms_bits: AtomicU32,
    speaker_rms_bits: [AtomicU32; SPEAKER_CHANNEL_COUNT],
}

impl SpatialStudioLockFreeBridge {
    #[must_use]
    pub fn new() -> Self {
        Self {
            param_revision: AtomicU64::new(0),
            telemetry_sequence: AtomicU64::new(0),
            bed_layout_u8: AtomicU8::new(2),
            monitor_mode_u8: AtomicU8::new(0),
            lfe_cutoff_hz: AtomicU16::new(80),
            lfe_enabled: AtomicBool::new(true),
            source_azimuth_bits: AtomicU32::new(0.0_f32.to_bits()),
            source_elevation_bits: AtomicU32::new(12.0_f32.to_bits()),
            source_spread_bits: AtomicU32::new(0.24_f32.to_bits()),
            itd_us_bits: AtomicU32::new(0.0_f32.to_bits()),
            ild_4khz_db_bits: AtomicU32::new(0.0_f32.to_bits()),
            pinna_notch_hz_bits: AtomicU32::new(7_000.0_f32.to_bits()),
            binaural_rms_l_bits: AtomicU32::new(0.0_f32.to_bits()),
            binaural_rms_r_bits: AtomicU32::new(0.0_f32.to_bits()),
            phase_correlation_bits: AtomicU32::new(0.0_f32.to_bits()),
            lfe_rms_bits: AtomicU32::new(0.0_f32.to_bits()),
            speaker_rms_bits: std::array::from_fn(|_| AtomicU32::new(0.0_f32.to_bits())),
        }
    }

    #[must_use]
    pub fn param_revision(&self) -> u64 {
        self.param_revision.load(Ordering::Acquire)
    }

    #[must_use]
    pub fn telemetry_sequence(&self) -> u64 {
        self.telemetry_sequence.load(Ordering::Acquire)
    }

    pub fn push_params_from_core(&self, state: &SpatialStudioProjectState) {
        let layout_u8 = match state.master_bed_layout {
            CoreBedLayoutKind::Stereo20 => 0,
            CoreBedLayoutKind::Surround51 => 1,
            CoreBedLayoutKind::Atmos714 => 2,
        };
        self.bed_layout_u8.store(layout_u8, Ordering::Relaxed);
        self.lfe_enabled
            .store(state.lfe_management.enabled, Ordering::Relaxed);
        self.lfe_cutoff_hz
            .store(state.lfe_management.cutoff_hz as u16, Ordering::Relaxed);
        if let Some(obj) = state.objects.values().next() {
            self.source_azimuth_bits.store(
                (obj.default_position.azimuth_deg as f32).to_bits(),
                Ordering::Relaxed,
            );
            self.source_elevation_bits.store(
                (obj.default_position.elevation_deg as f32).to_bits(),
                Ordering::Relaxed,
            );
            self.source_spread_bits
                .store((obj.default_spread as f32).to_bits(), Ordering::Relaxed);
        }
        self.param_revision.fetch_add(1, Ordering::Release);
    }

    pub fn set_monitor_mode_ui(&self, mode: MonitorOutputMode) {
        let code = match mode {
            MonitorOutputMode::BinauralHrtf => 0,
            MonitorOutputMode::DownmixReference => 1,
        };
        self.monitor_mode_u8.store(code, Ordering::Relaxed);
        self.param_revision.fetch_add(1, Ordering::Release);
    }

    pub fn publish_telemetry_rt(&self, snap: &SpatialStudioTelemetrySnapshot) {
        self.bed_layout_u8
            .store(snap.bed_layout_u8, Ordering::Relaxed);
        self.monitor_mode_u8
            .store(snap.monitor_mode_u8, Ordering::Relaxed);
        self.lfe_cutoff_hz
            .store(snap.lfe_cutoff_hz, Ordering::Relaxed);
        self.itd_us_bits
            .store(snap.itd_us.to_bits(), Ordering::Relaxed);
        self.ild_4khz_db_bits
            .store(snap.ild_4khz_db.to_bits(), Ordering::Relaxed);
        self.pinna_notch_hz_bits
            .store(snap.pinna_notch_hz.to_bits(), Ordering::Relaxed);
        self.binaural_rms_l_bits
            .store(snap.binaural_rms_l.to_bits(), Ordering::Relaxed);
        self.binaural_rms_r_bits
            .store(snap.binaural_rms_r.to_bits(), Ordering::Relaxed);
        self.phase_correlation_bits
            .store(snap.phase_correlation.to_bits(), Ordering::Relaxed);
        self.lfe_rms_bits
            .store(snap.lfe_rms.to_bits(), Ordering::Relaxed);
        for (dst, &rms) in self.speaker_rms_bits.iter().zip(snap.speaker_rms.iter()) {
            dst.store(rms.to_bits(), Ordering::Relaxed);
        }
        self.telemetry_sequence.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn read_latest_telemetry(&self) -> SpatialStudioTelemetrySnapshot {
        let mut speaker_rms = [0.0_f32; SPEAKER_CHANNEL_COUNT];
        for (dst, src) in speaker_rms.iter_mut().zip(self.speaker_rms_bits.iter()) {
            *dst = f32::from_bits(src.load(Ordering::Relaxed));
        }
        SpatialStudioTelemetrySnapshot {
            bed_layout_u8: self.bed_layout_u8.load(Ordering::Relaxed),
            hoa_order_u8: 3,
            monitor_mode_u8: self.monitor_mode_u8.load(Ordering::Relaxed),
            lfe_cutoff_hz: self.lfe_cutoff_hz.load(Ordering::Relaxed),
            speaker_rms,
            itd_us: f32::from_bits(self.itd_us_bits.load(Ordering::Relaxed)),
            ild_4khz_db: f32::from_bits(self.ild_4khz_db_bits.load(Ordering::Relaxed)),
            pinna_notch_hz: f32::from_bits(self.pinna_notch_hz_bits.load(Ordering::Relaxed)),
            binaural_rms_l: f32::from_bits(self.binaural_rms_l_bits.load(Ordering::Relaxed)),
            binaural_rms_r: f32::from_bits(self.binaural_rms_r_bits.load(Ordering::Relaxed)),
            downmix_rms_l: 0.0,
            downmix_rms_r: 0.0,
            phase_correlation: f32::from_bits(self.phase_correlation_bits.load(Ordering::Relaxed)),
            lfe_rms: f32::from_bits(self.lfe_rms_bits.load(Ordering::Relaxed)),
            total_hoa_energy: 0.0,
            processed_frames: self.telemetry_sequence.load(Ordering::Acquire),
        }
    }
}

const fn map_core_layout_to_dome(layout: CoreBedLayoutKind) -> DomeBedLayoutKind {
    match layout {
        CoreBedLayoutKind::Stereo20 => DomeBedLayoutKind::Stereo20,
        CoreBedLayoutKind::Surround51 => DomeBedLayoutKind::Surround51,
        CoreBedLayoutKind::Atmos714 => DomeBedLayoutKind::Atmos714,
    }
}

const fn map_dome_layout_to_core(layout: DomeBedLayoutKind) -> CoreBedLayoutKind {
    match layout {
        DomeBedLayoutKind::Stereo20 => CoreBedLayoutKind::Stereo20,
        DomeBedLayoutKind::Surround51 => CoreBedLayoutKind::Surround51,
        DomeBedLayoutKind::Atmos714 => CoreBedLayoutKind::Atmos714,
    }
}

const fn map_core_layout_to_matrix(layout: CoreBedLayoutKind) -> BedLayoutMode {
    match layout {
        CoreBedLayoutKind::Stereo20 => BedLayoutMode::Stereo20,
        CoreBedLayoutKind::Surround51 => BedLayoutMode::Surround51,
        CoreBedLayoutKind::Atmos714 => BedLayoutMode::Atmos714,
    }
}

const fn map_matrix_layout_to_core(layout: BedLayoutMode) -> CoreBedLayoutKind {
    match layout {
        BedLayoutMode::Stereo20 => CoreBedLayoutKind::Stereo20,
        BedLayoutMode::Surround51 => CoreBedLayoutKind::Surround51,
        BedLayoutMode::Atmos714 => CoreBedLayoutKind::Atmos714,
    }
}

const fn map_lfe_hz_to_ui(hz: u32) -> LfeCrossoverHz {
    match hz {
        60 => LfeCrossoverHz::Hz60,
        100 => LfeCrossoverHz::Hz100,
        120 => LfeCrossoverHz::Hz120,
        _ => LfeCrossoverHz::Hz80,
    }
}

const fn map_lfe_ui_to_hz(hz: LfeCrossoverHz) -> u32 {
    match hz {
        LfeCrossoverHz::Hz60 => 60,
        LfeCrossoverHz::Hz80 => 80,
        LfeCrossoverHz::Hz100 => 100,
        LfeCrossoverHz::Hz120 => 120,
    }
}

fn rms_to_dbfs(rms: f32) -> f32 {
    if !rms.is_finite() || rms <= 1e-6 {
        -60.0
    } else {
        (20.0 * rms.log10()).clamp(-60.0, 0.0)
    }
}

pub fn sync_views_from_core_state(
    core_state: &SpatialStudioProjectState,
    dome_state: &mut SpatialDomeUiState,
    matrix_state: &mut SurroundMatrixState,
) {
    dome_state.layout_kind = map_core_layout_to_dome(core_state.master_bed_layout);
    matrix_state.bed_layout = map_core_layout_to_matrix(core_state.master_bed_layout);
    matrix_state.lfe.crossover = map_lfe_hz_to_ui(core_state.lfe_management.cutoff_hz);
    matrix_state.lfe.send_gain_db = core_state.lfe_management.lfe_gain_db as f32;
    matrix_state.lfe.bypassed = !core_state.lfe_management.enabled;

    if !core_state.objects.is_empty() {
        let mut objects = Vec::with_capacity(core_state.objects.len());
        for (idx, obj) in core_state.objects.values().enumerate() {
            let kind = match obj.node_kind {
                CoreSpatialNodeKind::Bed => DomeSpatialNodeKind::Bed,
                CoreSpatialNodeKind::DynamicObject => DomeSpatialNodeKind::DynamicObject,
            };
            let trajectory = obj
                .keyframes
                .iter()
                .map(|kf| DomeTrajectoryKeyframe {
                    tick: kf.tick.get(),
                    position: DomeSphericalPosition::clamped(
                        kf.position.azimuth_deg,
                        kf.position.elevation_deg,
                        kf.position.distance_m,
                    ),
                    spread: kf.spread as f32,
                    interp: match kf.interpolation {
                        unbound_daw_core::spatial_bed_model::TrajectoryInterpolation::Step => {
                            TrajectoryInterpMode::Step
                        }
                        unbound_daw_core::spatial_bed_model::TrajectoryInterpolation::Linear => {
                            TrajectoryInterpMode::Linear
                        }
                        unbound_daw_core::spatial_bed_model::TrajectoryInterpolation::CatmullRom => {
                            TrajectoryInterpMode::CatmullRom
                        }
                    },
                })
                .collect();
            objects.push(SpatialDomeObject {
                id: (idx + 1) as u32,
                name: obj.name.clone(),
                kind,
                position: DomeSphericalPosition::clamped(
                    obj.default_position.azimuth_deg,
                    obj.default_position.elevation_deg,
                    obj.default_position.distance_m,
                ),
                spread: obj.default_spread as f32,
                color_slot: idx % 8,
                muted: obj.mute,
                solo: false,
                lfe_send: obj.lfe_send_gain as f32,
                trajectory,
            });
        }
        dome_state.objects = objects;
        if dome_state.selected_object_id.is_none() {
            dome_state.selected_object_id = Some(1);
        }
    }

    if let Some(first) = core_state.objects.values().next() {
        matrix_state.binaural.focus_azimuth_deg = first
            .default_position
            .azimuth_deg
            .round()
            .clamp(-180.0, 180.0) as i16;
        matrix_state.binaural.focus_elevation_deg = first
            .default_position
            .elevation_deg
            .round()
            .clamp(-90.0, 90.0) as i16;
    }
}

pub fn dispatch_dome_event_bridged(
    project: &mut Project,
    core_state: &mut SpatialStudioProjectState,
    dome_state: &mut SpatialDomeUiState,
    matrix_state: &mut SurroundMatrixState,
    bridge: &SpatialStudioLockFreeBridge,
    event: &SpatialDomeEvent,
) -> Result<u64, SpatialBedError> {
    apply_dome_event(dome_state, event);
    match event {
        SpatialDomeEvent::SelectLayout(layout) => {
            core_state.master_bed_layout = map_dome_layout_to_core(*layout);
            core_state.programme.reference_layout = core_state.master_bed_layout;
        }
        SpatialDomeEvent::DragObjectPosition {
            id,
            azimuth_deg,
            elevation_deg,
        } => {
            let target_idx = id.saturating_sub(1) as usize;
            if let Some(obj) = core_state.objects.values_mut().nth(target_idx) {
                obj.default_position.azimuth_deg = azimuth_deg.clamp(-180.0, 180.0);
                obj.default_position.elevation_deg = elevation_deg.clamp(-90.0, 90.0);
            }
        }
        SpatialDomeEvent::AdjustObjectSpread { id, spread } => {
            let target_idx = id.saturating_sub(1) as usize;
            if let Some(obj) = core_state.objects.values_mut().nth(target_idx) {
                obj.default_spread = f64::from(spread.clamp(0.0, 1.0));
            }
        }
        SpatialDomeEvent::ToggleObjectMute(id) => {
            let target_idx = id.saturating_sub(1) as usize;
            if let Some(obj) = core_state.objects.values_mut().nth(target_idx) {
                obj.mute = !obj.mute;
            }
        }
        _ => {}
    }
    let checksum = save_project_spatial_studio_state(project, core_state)?;
    sync_views_from_core_state(core_state, dome_state, matrix_state);
    bridge.push_params_from_core(core_state);
    Ok(checksum)
}

pub fn dispatch_surround_action_bridged(
    project: &mut Project,
    core_state: &mut SpatialStudioProjectState,
    dome_state: &mut SpatialDomeUiState,
    matrix_state: &mut SurroundMatrixState,
    bridge: &SpatialStudioLockFreeBridge,
    action: &SurroundMatrixAction,
) -> Result<u64, SpatialBedError> {
    *matrix_state = matrix_state.apply_action(action);
    match action {
        SurroundMatrixAction::SelectBedLayout(layout) => {
            core_state.master_bed_layout = map_matrix_layout_to_core(*layout);
            core_state.programme.reference_layout = core_state.master_bed_layout;
        }
        SurroundMatrixAction::SetMonitorMode(mode) => {
            bridge.set_monitor_mode_ui(*mode);
        }
        SurroundMatrixAction::SetLfeCrossover(hz) => {
            core_state.lfe_management.cutoff_hz = map_lfe_ui_to_hz(*hz);
        }
        SurroundMatrixAction::SetLfeSendGainDb(db) => {
            core_state.lfe_management.lfe_gain_db = f64::from(db.clamp(-12.0, 10.0));
        }
        SurroundMatrixAction::ToggleLfeBypass => {
            core_state.lfe_management.enabled = !matrix_state.lfe.bypassed;
        }
        _ => {}
    }
    let checksum = save_project_spatial_studio_state(project, core_state)?;
    sync_views_from_core_state(core_state, dome_state, matrix_state);
    bridge.push_params_from_core(core_state);
    Ok(checksum)
}

pub fn feed_telemetry_snapshot_to_views(
    snap: &SpatialStudioTelemetrySnapshot,
    matrix_state: &mut SurroundMatrixState,
) {
    let slots = [
        SpeakerSlotId::L,
        SpeakerSlotId::R,
        SpeakerSlotId::C,
        SpeakerSlotId::Lfe,
        SpeakerSlotId::Lss,
        SpeakerSlotId::Rss,
        SpeakerSlotId::Lrs,
        SpeakerSlotId::Rrs,
        SpeakerSlotId::Ltf,
        SpeakerSlotId::Rtf,
        SpeakerSlotId::Ltr,
        SpeakerSlotId::Rtr,
    ];
    for (idx, slot) in slots.into_iter().enumerate() {
        let rms = snap.speaker_rms[idx];
        let rms_db = rms_to_dbfs(rms);
        if let Some(ch) = matrix_state.channels.get_mut(&slot) {
            ch.rms_db = rms_db;
            ch.peak_db = (rms_db + 3.0).min(0.0);
            ch.peak_hold_db = ch.peak_hold_db.max(ch.peak_db);
            ch.energy_norm = ((rms_db + 60.0) / 60.0).clamp(0.0, 1.0);
            ch.clipped = rms >= 0.999;
        }
    }
    matrix_state.binaural.phase_correlation = snap.phase_correlation.clamp(-1.0, 1.0);
    matrix_state.lfe.lfe_peak_db = rms_to_dbfs(snap.lfe_rms);
}
