use std::sync::atomic::{AtomicU8, AtomicU32, AtomicU64, Ordering};

use unbound_daw_core::broadcast_loudness_spec::{
    BroadcastLoudnessConfig, BroadcastLoudnessError, LoudnessMeasurement,
    LoudnessStandardId as CoreLoudnessStandardId,
};
use unbound_daw_core::broadcast_loudness_studio_bridge::save_project_broadcast_loudness_config;
use unbound_daw_core::model::Project;
use unbound_daw_dsp::nodes::broadcast_loudness_qc::BroadcastLoudnessTelemetrySnapshot;

use crate::views::delivery_qc_checklist_ui::{
    DeliveryQcAction, DeliveryQcChecklistState, LoudnessStandardId as UiLoudnessStandardId,
    apply_delivery_qc_action,
};
use crate::views::loudness_radar_canvas_ui::{
    LoudnessRadarCanvasAction, LoudnessRadarCanvasState, LoudnessTargetPreset, apply_radar_action,
};

#[must_use]
pub const fn map_standard_core_to_ui(std_id: CoreLoudnessStandardId) -> UiLoudnessStandardId {
    match std_id {
        CoreLoudnessStandardId::EbuR128 => UiLoudnessStandardId::EbuR128,
        CoreLoudnessStandardId::AtscA85 => UiLoudnessStandardId::AtscA85,
        CoreLoudnessStandardId::AribTrB32 => UiLoudnessStandardId::AribTrB32,
        CoreLoudnessStandardId::Spotify => UiLoudnessStandardId::Spotify,
        CoreLoudnessStandardId::AppleMusic => UiLoudnessStandardId::AppleMusic,
        CoreLoudnessStandardId::YouTube => UiLoudnessStandardId::YouTube,
        CoreLoudnessStandardId::Netflix => UiLoudnessStandardId::Netflix,
        CoreLoudnessStandardId::Douyin => UiLoudnessStandardId::Douyin,
        CoreLoudnessStandardId::Bilibili => UiLoudnessStandardId::Bilibili,
    }
}

#[must_use]
pub const fn map_standard_ui_to_core(std_id: UiLoudnessStandardId) -> CoreLoudnessStandardId {
    match std_id {
        UiLoudnessStandardId::EbuR128 => CoreLoudnessStandardId::EbuR128,
        UiLoudnessStandardId::AtscA85 => CoreLoudnessStandardId::AtscA85,
        UiLoudnessStandardId::AribTrB32 => CoreLoudnessStandardId::AribTrB32,
        UiLoudnessStandardId::Spotify => CoreLoudnessStandardId::Spotify,
        UiLoudnessStandardId::AppleMusic => CoreLoudnessStandardId::AppleMusic,
        UiLoudnessStandardId::YouTube => CoreLoudnessStandardId::YouTube,
        UiLoudnessStandardId::Netflix => CoreLoudnessStandardId::Netflix,
        UiLoudnessStandardId::Douyin => CoreLoudnessStandardId::Douyin,
        UiLoudnessStandardId::Bilibili => CoreLoudnessStandardId::Bilibili,
    }
}

#[must_use]
pub const fn map_standard_to_radar_preset(std_id: CoreLoudnessStandardId) -> LoudnessTargetPreset {
    match std_id {
        CoreLoudnessStandardId::EbuR128 => LoudnessTargetPreset::Broadcast,
        CoreLoudnessStandardId::AtscA85
        | CoreLoudnessStandardId::AribTrB32
        | CoreLoudnessStandardId::Netflix => LoudnessTargetPreset::Television,
        CoreLoudnessStandardId::Spotify
        | CoreLoudnessStandardId::YouTube
        | CoreLoudnessStandardId::Douyin => LoudnessTargetPreset::Streaming,
        CoreLoudnessStandardId::AppleMusic | CoreLoudnessStandardId::Bilibili => {
            LoudnessTargetPreset::Mastering
        }
    }
}

#[must_use]
pub const fn map_radar_preset_to_standard(preset: LoudnessTargetPreset) -> CoreLoudnessStandardId {
    match preset {
        LoudnessTargetPreset::Broadcast => CoreLoudnessStandardId::EbuR128,
        LoudnessTargetPreset::Television => CoreLoudnessStandardId::AtscA85,
        LoudnessTargetPreset::Streaming => CoreLoudnessStandardId::Spotify,
        LoudnessTargetPreset::Mastering => CoreLoudnessStandardId::AppleMusic,
    }
}

pub struct BroadcastLoudnessLockFreeBridge {
    param_revision: AtomicU64,
    telemetry_sequence: AtomicU64,
    momentary_lufs_bits: AtomicU32,
    short_term_lufs_bits: AtomicU32,
    integrated_lufs_bits: AtomicU32,
    lra_lu_bits: AtomicU32,
    true_peak_dbtp_bits: AtomicU32,
    phase_correlation_bits: AtomicU32,
    gain_reduction_db_bits: AtomicU32,
    peak_gr_db_bits: AtomicU32,
    exceed_mask: AtomicU8,
}

impl Default for BroadcastLoudnessLockFreeBridge {
    fn default() -> Self {
        Self::new()
    }
}

impl BroadcastLoudnessLockFreeBridge {
    #[must_use]
    pub const fn new() -> Self {
        Self {
            param_revision: AtomicU64::new(0),
            telemetry_sequence: AtomicU64::new(0),
            momentary_lufs_bits: AtomicU32::new((-70.0_f32).to_bits()),
            short_term_lufs_bits: AtomicU32::new((-70.0_f32).to_bits()),
            integrated_lufs_bits: AtomicU32::new((-70.0_f32).to_bits()),
            lra_lu_bits: AtomicU32::new((0.0_f32).to_bits()),
            true_peak_dbtp_bits: AtomicU32::new((-70.0_f32).to_bits()),
            phase_correlation_bits: AtomicU32::new((1.0_f32).to_bits()),
            gain_reduction_db_bits: AtomicU32::new((0.0_f32).to_bits()),
            peak_gr_db_bits: AtomicU32::new((0.0_f32).to_bits()),
            exceed_mask: AtomicU8::new(0),
        }
    }

    pub fn notify_param_change(&self) -> u64 {
        self.param_revision.fetch_add(1, Ordering::Release) + 1
    }

    #[must_use]
    pub fn param_revision(&self) -> u64 {
        self.param_revision.load(Ordering::Acquire)
    }

    pub fn publish_telemetry_rt(&self, snapshot: &BroadcastLoudnessTelemetrySnapshot) {
        self.momentary_lufs_bits.store(
            (snapshot.meter.momentary_lufs as f32).to_bits(),
            Ordering::Relaxed,
        );
        self.short_term_lufs_bits.store(
            (snapshot.meter.short_term_lufs as f32).to_bits(),
            Ordering::Relaxed,
        );
        self.integrated_lufs_bits.store(
            (snapshot.meter.integrated_lufs as f32).to_bits(),
            Ordering::Relaxed,
        );
        self.lra_lu_bits
            .store((snapshot.meter.lra_lu as f32).to_bits(), Ordering::Relaxed);
        self.true_peak_dbtp_bits.store(
            (snapshot.meter.true_peak_dbtp as f32).to_bits(),
            Ordering::Relaxed,
        );
        self.phase_correlation_bits.store(
            (snapshot.meter.phase_correlation as f32).to_bits(),
            Ordering::Relaxed,
        );
        self.gain_reduction_db_bits.store(
            (snapshot.limiter.gain_reduction_db as f32).to_bits(),
            Ordering::Relaxed,
        );
        self.peak_gr_db_bits.store(
            (snapshot.limiter.peak_gain_reduction_db as f32).to_bits(),
            Ordering::Relaxed,
        );
        let mut mask = 0u8;
        if snapshot.meter.exceed_flags.true_peak_exceeded {
            mask |= 1;
        }
        if snapshot.meter.exceed_flags.integrated_exceeded {
            mask |= 2;
        }
        if snapshot.meter.exceed_flags.short_term_exceeded {
            mask |= 4;
        }
        self.exceed_mask.store(mask, Ordering::Relaxed);
        self.telemetry_sequence.fetch_add(1, Ordering::Release);
    }

    #[must_use]
    pub fn telemetry_sequence(&self) -> u64 {
        self.telemetry_sequence.load(Ordering::Acquire)
    }

    pub fn apply_atomic_telemetry_to_views(
        &self,
        radar: &mut LoudnessRadarCanvasState,
        checklist: &mut DeliveryQcChecklistState,
    ) {
        let _seq = self.telemetry_sequence.load(Ordering::Acquire);
        let m = sanitize_lufs(f32::from_bits(
            self.momentary_lufs_bits.load(Ordering::Relaxed),
        ));
        let s = sanitize_lufs(f32::from_bits(
            self.short_term_lufs_bits.load(Ordering::Relaxed),
        ));
        let i = sanitize_lufs(f32::from_bits(
            self.integrated_lufs_bits.load(Ordering::Relaxed),
        ));
        let lra = sanitize_range(
            f32::from_bits(self.lra_lu_bits.load(Ordering::Relaxed)),
            0.0,
            40.0,
            0.0,
        );
        let tp = sanitize_range(
            f32::from_bits(self.true_peak_dbtp_bits.load(Ordering::Relaxed)),
            -70.0,
            6.0,
            -70.0,
        );
        let corr = sanitize_range(
            f32::from_bits(self.phase_correlation_bits.load(Ordering::Relaxed)),
            -1.0,
            1.0,
            1.0,
        );
        let gr = sanitize_range(
            f32::from_bits(self.gain_reduction_db_bits.load(Ordering::Relaxed)).abs(),
            0.0,
            24.0,
            0.0,
        );
        let peak_gr = sanitize_range(
            f32::from_bits(self.peak_gr_db_bits.load(Ordering::Relaxed)).abs(),
            0.0,
            24.0,
            0.0,
        );
        let mask = self.exceed_mask.load(Ordering::Relaxed);

        apply_radar_action(
            radar,
            &LoudnessRadarCanvasAction::PushSample {
                momentary_lufs: m,
                short_term_lufs: s,
                integrated_lufs: i,
                loudness_range_lu: lra,
                true_peak_dbtp: tp,
                phase_correlation: corr,
            },
        );
        if (mask & 1) != 0 {
            radar.readout.true_peak_latched = true;
        }
        if (mask & 2) != 0 {
            radar.readout.loudness_over_latched = true;
        }

        checklist.measured_integrated_lufs = i;
        checklist.measured_true_peak_dbtp = tp;
        checklist.measured_lra_lu = lra;
        checklist.measured_plr_lu = (tp - i).clamp(0.0, 40.0);
        checklist.limiter.gain_reduction_db = gr;
        checklist.limiter.peak_gr_db = peak_gr;
        checklist.recompute_penalties();
        checklist.recompute_checksum();
    }
}

fn sanitize_lufs(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(-70.0, 0.0)
    } else {
        -70.0
    }
}

fn sanitize_range(v: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if v.is_finite() {
        v.clamp(min, max)
    } else {
        fallback
    }
}

pub fn feed_telemetry_snapshot_to_views(
    snapshot: &BroadcastLoudnessTelemetrySnapshot,
    radar: &mut LoudnessRadarCanvasState,
    checklist: &mut DeliveryQcChecklistState,
) {
    let m = sanitize_lufs(snapshot.meter.momentary_lufs as f32);
    let s = sanitize_lufs(snapshot.meter.short_term_lufs as f32);
    let i = sanitize_lufs(snapshot.meter.integrated_lufs as f32);
    let lra = sanitize_range(snapshot.meter.lra_lu as f32, 0.0, 40.0, 0.0);
    let tp = sanitize_range(snapshot.meter.true_peak_dbtp as f32, -70.0, 6.0, -70.0);
    let corr = sanitize_range(snapshot.meter.phase_correlation as f32, -1.0, 1.0, 1.0);
    let plr = sanitize_range(
        snapshot.meter.plr_lu as f32,
        0.0,
        40.0,
        (tp - i).clamp(0.0, 40.0),
    );

    apply_radar_action(
        radar,
        &LoudnessRadarCanvasAction::PushSample {
            momentary_lufs: m,
            short_term_lufs: s,
            integrated_lufs: i,
            loudness_range_lu: lra,
            true_peak_dbtp: tp,
            phase_correlation: corr,
        },
    );
    if snapshot.meter.exceed_flags.true_peak_exceeded {
        radar.readout.true_peak_latched = true;
    }
    if snapshot.meter.exceed_flags.integrated_exceeded {
        radar.readout.loudness_over_latched = true;
    }

    checklist.measured_integrated_lufs = i;
    checklist.measured_true_peak_dbtp = tp;
    checklist.measured_lra_lu = lra;
    checklist.measured_plr_lu = plr;
    checklist.limiter.ceiling_dbtp = sanitize_range(snapshot.ceiling_dbtp as f32, -6.0, -0.1, -1.0);
    checklist.limiter.gain_reduction_db = sanitize_range(
        (snapshot.limiter.gain_reduction_db as f32).abs(),
        0.0,
        24.0,
        0.0,
    );
    checklist.limiter.peak_gr_db = sanitize_range(
        (snapshot.limiter.peak_gain_reduction_db as f32).abs(),
        0.0,
        24.0,
        0.0,
    );
    checklist.limiter.bypass_active = !snapshot.limiter_enabled;
    checklist.limiter.norm_audition_enabled = snapshot.audition.enabled;
    checklist.recompute_penalties();
    checklist.recompute_checksum();
}

pub fn sync_views_from_core_config(
    config: &BroadcastLoudnessConfig,
    radar: &mut LoudnessRadarCanvasState,
    checklist: &mut DeliveryQcChecklistState,
) {
    let clean = config.sanitized();
    let profile = clean.primary_standard.profile();
    let target_lufs = clean.custom_target_lufs.unwrap_or(profile.target_lufs) as f32;
    let ceiling_dbtp = clean.limiter_ceiling_dbtp as f32;

    radar.target_preset = map_standard_to_radar_preset(clean.primary_standard);
    radar.readout.target_lufs = target_lufs;
    radar.readout.true_peak_ceiling_dbtp = ceiling_dbtp;

    checklist.selected_standard = map_standard_core_to_ui(clean.primary_standard);
    checklist.limiter.ceiling_dbtp = ceiling_dbtp.clamp(-6.0, -0.1);
    checklist.limiter.norm_audition_enabled = clean.norm_audition_enabled;

    if let Some(m) = &clean.last_measurement {
        radar.readout.integrated_lufs = sanitize_lufs(m.integrated_lufs as f32);
        radar.readout.true_peak_dbtp = sanitize_range(m.true_peak_dbtp as f32, -70.0, 6.0, -70.0);
        radar.readout.loudness_range_lu = sanitize_range(m.lra_lu as f32, 0.0, 40.0, 0.0);
        checklist.measured_integrated_lufs = sanitize_lufs(m.integrated_lufs as f32);
        checklist.measured_true_peak_dbtp =
            sanitize_range(m.true_peak_dbtp as f32, -70.0, 6.0, -70.0);
        checklist.measured_lra_lu = sanitize_range(m.lra_lu as f32, 0.0, 40.0, 0.0);
        checklist.measured_plr_lu = sanitize_range(m.plr_lu as f32, 0.0, 40.0, 0.0);
    }
    checklist.recompute_penalties();
    checklist.recompute_checksum();
}

pub fn apply_radar_action_to_core(
    config: &mut BroadcastLoudnessConfig,
    radar: &mut LoudnessRadarCanvasState,
    action: &LoudnessRadarCanvasAction,
) {
    apply_radar_action(radar, action);
    match *action {
        LoudnessRadarCanvasAction::SelectTargetPreset(preset) => {
            let std_id = map_radar_preset_to_standard(preset);
            config.primary_standard = std_id;
            config.limiter_ceiling_dbtp = f64::from(preset.true_peak_ceiling_dbtp());
            config.custom_target_lufs = None;
        }
        LoudnessRadarCanvasAction::PushSample {
            momentary_lufs,
            short_term_lufs,
            integrated_lufs,
            loudness_range_lu,
            true_peak_dbtp,
            ..
        } => {
            let plr = f64::from(true_peak_dbtp - integrated_lufs).clamp(0.0, 40.0);
            config.last_measurement = Some(LoudnessMeasurement {
                integrated_lufs: f64::from(integrated_lufs),
                true_peak_dbtp: f64::from(true_peak_dbtp),
                lra_lu: f64::from(loudness_range_lu),
                plr_lu: plr,
                momentary_max_lufs: Some(f64::from(momentary_lufs)),
                short_term_max_lufs: Some(f64::from(short_term_lufs)),
                dialogue_gated_lufs: None,
            });
        }
        LoudnessRadarCanvasAction::SelectSweepSpeed(_)
        | LoudnessRadarCanvasAction::ResetPeakLatch
        | LoudnessRadarCanvasAction::ResetMeasurement => {}
    }
    *config = config.sanitized();
}

pub fn apply_checklist_action_to_core(
    config: &mut BroadcastLoudnessConfig,
    checklist: &mut DeliveryQcChecklistState,
    action: &DeliveryQcAction,
) {
    apply_delivery_qc_action(checklist, action);
    match *action {
        DeliveryQcAction::SelectStandard(_) | DeliveryQcAction::CycleStandard => {
            let std_id = map_standard_ui_to_core(checklist.selected_standard);
            config.primary_standard = std_id;
            config.limiter_ceiling_dbtp = std_id.profile().max_true_peak_dbtp;
            config.custom_target_lufs = None;
        }
        DeliveryQcAction::SetCeilingDbtp(_) | DeliveryQcAction::AdjustCeilingDbtp(_) => {
            config.limiter_ceiling_dbtp = f64::from(checklist.limiter.ceiling_dbtp);
        }
        DeliveryQcAction::ToggleNormAudition => {
            config.norm_audition_enabled = checklist.limiter.norm_audition_enabled;
        }
        DeliveryQcAction::TriggerExportCertificate | DeliveryQcAction::VerifyChecksum => {
            config.last_certificate_checksum_hex =
                Some(format!("{:016x}", checklist.certificate.fnv1a_checksum));
        }
        DeliveryQcAction::SetLookaheadMs(_)
        | DeliveryQcAction::ToggleLimiterBypass
        | DeliveryQcAction::SetCertificateFormat(_) => {}
    }
    *config = config.sanitized();
}

pub fn dispatch_radar_action_bridged(
    project: &mut Project,
    config: &mut BroadcastLoudnessConfig,
    radar: &mut LoudnessRadarCanvasState,
    checklist: &mut DeliveryQcChecklistState,
    bridge: &BroadcastLoudnessLockFreeBridge,
    action: &LoudnessRadarCanvasAction,
) -> Result<u64, BroadcastLoudnessError> {
    apply_radar_action_to_core(config, radar, action);
    sync_views_from_core_config(config, radar, checklist);
    let checksum = save_project_broadcast_loudness_config(project, config)?;
    let _ = bridge.notify_param_change();
    Ok(checksum)
}

pub fn dispatch_checklist_action_bridged(
    project: &mut Project,
    config: &mut BroadcastLoudnessConfig,
    radar: &mut LoudnessRadarCanvasState,
    checklist: &mut DeliveryQcChecklistState,
    bridge: &BroadcastLoudnessLockFreeBridge,
    action: &DeliveryQcAction,
) -> Result<u64, BroadcastLoudnessError> {
    apply_checklist_action_to_core(config, checklist, action);
    sync_views_from_core_config(config, radar, checklist);
    let checksum = save_project_broadcast_loudness_config(project, config)?;
    let _ = bridge.notify_param_change();
    Ok(checksum)
}
