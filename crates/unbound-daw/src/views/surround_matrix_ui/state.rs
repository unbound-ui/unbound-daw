use std::collections::BTreeMap;

use crate::views::studio_theme::ssot::DawThemeId;

pub const MAX_SPEAKER_MATRIX_PRIMITIVES: usize = 420;
pub const MAX_BINAURAL_PANEL_PRIMITIVES: usize = 360;
pub const MAX_LFE_PANEL_PRIMITIVES: usize = 140;
pub const SURROUND_MATRIX_MAX_PRIMITIVES: usize = 1000;
pub const SPATIAL_W4_BUDGET_RESERVE: usize = 1350;
pub const SPATIAL_STUDIO_COMBINED_MAX_PRIMITIVES: usize = 2400;

pub const SPEAKER_CHANNEL_COUNT: usize = 12;
pub const HEAD_RADIUS_METERS: f32 = 0.0875;
pub const SPEED_OF_SOUND_MPS: f32 = 343.0;
pub const LFE_MIN_SEND_GAIN_DB: f32 = -12.0;
pub const LFE_MAX_SEND_GAIN_DB: f32 = 10.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum BedLayoutMode {
    Stereo20,
    Surround51,
    Atmos714,
}

impl BedLayoutMode {
    pub const ALL: [Self; 3] = [Self::Stereo20, Self::Surround51, Self::Atmos714];

    #[must_use]
    pub const fn channel_count(self) -> usize {
        match self {
            Self::Stereo20 => 2,
            Self::Surround51 => 6,
            Self::Atmos714 => 12,
        }
    }

    #[must_use]
    pub const fn is_slot_active(self, slot: SpeakerSlotId) -> bool {
        match self {
            Self::Stereo20 => matches!(slot, SpeakerSlotId::L | SpeakerSlotId::R),
            Self::Surround51 => matches!(
                slot,
                SpeakerSlotId::L
                    | SpeakerSlotId::R
                    | SpeakerSlotId::C
                    | SpeakerSlotId::Lfe
                    | SpeakerSlotId::Lrs
                    | SpeakerSlotId::Rrs
            ),
            Self::Atmos714 => true,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum MonitorOutputMode {
    BinauralHrtf,
    DownmixReference,
}

impl MonitorOutputMode {
    pub const ALL: [Self; 2] = [Self::BinauralHrtf, Self::DownmixReference];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum DownmixTargetMode {
    Stereo20,
    Surround51,
}

impl DownmixTargetMode {
    pub const ALL: [Self; 2] = [Self::Stereo20, Self::Surround51];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum LfeCrossoverHz {
    Hz60,
    Hz80,
    Hz100,
    Hz120,
}

impl LfeCrossoverHz {
    pub const ALL: [Self; 4] = [Self::Hz60, Self::Hz80, Self::Hz100, Self::Hz120];

    #[must_use]
    pub const fn hz(self) -> u16 {
        match self {
            Self::Hz60 => 60,
            Self::Hz80 => 80,
            Self::Hz100 => 100,
            Self::Hz120 => 120,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerGroup {
    Front,
    Lfe,
    Surround,
    Height,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum SpeakerSlotId {
    L,
    R,
    C,
    Lfe,
    Lss,
    Rss,
    Lrs,
    Rrs,
    Ltf,
    Rtf,
    Ltr,
    Rtr,
}

impl SpeakerSlotId {
    pub const ALL: [Self; SPEAKER_CHANNEL_COUNT] = [
        Self::L,
        Self::R,
        Self::C,
        Self::Lfe,
        Self::Lss,
        Self::Rss,
        Self::Lrs,
        Self::Rrs,
        Self::Ltf,
        Self::Rtf,
        Self::Ltr,
        Self::Rtr,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::L => 0,
            Self::R => 1,
            Self::C => 2,
            Self::Lfe => 3,
            Self::Lss => 4,
            Self::Rss => 5,
            Self::Lrs => 6,
            Self::Rrs => 7,
            Self::Ltf => 8,
            Self::Rtf => 9,
            Self::Ltr => 10,
            Self::Rtr => 11,
        }
    }

    #[must_use]
    pub const fn short_label(self) -> &'static str {
        match self {
            Self::L => "L",
            Self::R => "R",
            Self::C => "C",
            Self::Lfe => "LFE",
            Self::Lss => "Lss",
            Self::Rss => "Rss",
            Self::Lrs => "Lrs",
            Self::Rrs => "Rrs",
            Self::Ltf => "Ltf",
            Self::Rtf => "Rtf",
            Self::Ltr => "Ltr",
            Self::Rtr => "Rtr",
        }
    }

    #[must_use]
    pub const fn azimuth_deg(self) -> i16 {
        match self {
            Self::L => 30,
            Self::R => -30,
            Self::C => 0,
            Self::Lfe => 15,
            Self::Lss => 90,
            Self::Rss => -90,
            Self::Lrs => 135,
            Self::Rrs => -135,
            Self::Ltf => 45,
            Self::Rtf => -45,
            Self::Ltr => 135,
            Self::Rtr => -135,
        }
    }

    #[must_use]
    pub const fn elevation_deg(self) -> i16 {
        match self {
            Self::Ltf | Self::Rtf | Self::Ltr | Self::Rtr => 45,
            _ => 0,
        }
    }

    #[must_use]
    pub const fn group(self) -> SpeakerGroup {
        match self {
            Self::L | Self::R | Self::C => SpeakerGroup::Front,
            Self::Lfe => SpeakerGroup::Lfe,
            Self::Lss | Self::Rss | Self::Lrs | Self::Rrs => SpeakerGroup::Surround,
            Self::Ltf | Self::Rtf | Self::Ltr | Self::Rtr => SpeakerGroup::Height,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ChannelMeterState {
    pub slot: SpeakerSlotId,
    pub rms_db: f32,
    pub peak_db: f32,
    pub peak_hold_db: f32,
    pub energy_norm: f32,
    pub muted: bool,
    pub solo: bool,
    pub clipped: bool,
}

impl ChannelMeterState {
    #[must_use]
    pub fn normalized_level(db: f32) -> f32 {
        if !db.is_finite() || db <= -60.0 {
            return 0.0;
        }
        ((db + 60.0) / 60.0).clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BinauralTelemetryState {
    pub monitor_mode: MonitorOutputMode,
    pub downmix_target: DownmixTargetMode,
    pub focus_azimuth_deg: i16,
    pub focus_elevation_deg: i16,
    pub externalization_enabled: bool,
    pub externalization_wetness: f32,
    pub wall_absorption: f32,
    pub phase_correlation: f32,
}

impl BinauralTelemetryState {
    #[must_use]
    pub fn woodworth_itd_us(&self) -> f32 {
        let theta_rad = (self.focus_azimuth_deg as f32)
            .clamp(-180.0, 180.0)
            .to_radians();
        let sin_t = theta_rad.sin();
        let effective_angle = theta_rad.sin().asin().abs();
        let sign = if sin_t >= 0.0 { 1.0 } else { -1.0 };
        let itd_sec =
            (HEAD_RADIUS_METERS / SPEED_OF_SOUND_MPS) * (effective_angle + effective_angle.sin());
        sign * itd_sec * 1_000_000.0
    }

    #[must_use]
    pub fn brown_duda_ild_db(&self, freq_hz: f32) -> f32 {
        let theta_rad = (self.focus_azimuth_deg as f32)
            .clamp(-180.0, 180.0)
            .to_radians();
        let sin_t = theta_rad.sin();
        let f_norm = (freq_hz.max(100.0) / 4000.0).clamp(0.05, 4.0);
        let shadow_factor = (f_norm / (0.35 + f_norm)).clamp(0.0, 1.0);
        sin_t * 9.5 * shadow_factor
    }

    #[must_use]
    pub fn pinna_notch_n1_hz(&self) -> f32 {
        let phi = (self.focus_elevation_deg as f32).clamp(-45.0, 90.0);
        6200.0 + 2400.0 * ((phi + 45.0) / 135.0)
    }

    #[must_use]
    pub fn pinna_response_db(&self, freq_hz: f32, is_left_ear: bool) -> f32 {
        let f = freq_hz.clamp(200.0, 16_000.0);
        let log_f = f.ln();

        let concha_center = 4000.0_f32.ln();
        let concha = 3.5 * (-((log_f - concha_center) / 0.28).powi(2)).exp();

        let n1_hz = self.pinna_notch_n1_hz();
        let n1_center = n1_hz.ln();
        let elev_norm = ((self.focus_elevation_deg as f32 + 45.0) / 135.0).clamp(0.0, 1.0);
        let n1_depth = 6.0 + 5.0 * (1.0 - elev_norm);
        let notch_n1 = -n1_depth * (-((log_f - n1_center) / 0.14).powi(2)).exp();

        let theta_rad = (self.focus_azimuth_deg as f32).to_radians();
        let rear_weight = (-theta_rad.cos()).clamp(0.0, 1.0);
        let n2_center = 8500.0_f32.ln();
        let notch_n2 = -(5.5 * rear_weight) * (-((log_f - n2_center) / 0.16).powi(2)).exp();

        let ild_half = self.brown_duda_ild_db(f) * 0.5;
        let ear_ild = if is_left_ear { ild_half } else { -ild_half };

        let mode_scale = match self.monitor_mode {
            MonitorOutputMode::BinauralHrtf => 1.0,
            MonitorOutputMode::DownmixReference => 0.35,
        };
        ((concha + notch_n1 + notch_n2) * mode_scale + ear_ild).clamp(-15.0, 9.0)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LfeManagementState {
    pub crossover: LfeCrossoverHz,
    pub send_gain_db: f32,
    pub bypassed: bool,
    pub include_in_downmix: bool,
    pub lr4_flatness_db: f32,
    pub lfe_peak_db: f32,
}

impl LfeManagementState {
    #[must_use]
    pub fn send_gain_norm(&self) -> f32 {
        ((self.send_gain_db - LFE_MIN_SEND_GAIN_DB) / (LFE_MAX_SEND_GAIN_DB - LFE_MIN_SEND_GAIN_DB))
            .clamp(0.0, 1.0)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SurroundMatrixAction {
    SelectBedLayout(BedLayoutMode),
    SelectSpeaker(SpeakerSlotId),
    ToggleChannelMute(SpeakerSlotId),
    ToggleChannelSolo(SpeakerSlotId),
    SetMonitorMode(MonitorOutputMode),
    SetDownmixTarget(DownmixTargetMode),
    ToggleExternalization,
    SetLfeCrossover(LfeCrossoverHz),
    SetLfeSendGainDb(f32),
    ToggleLfeBypass,
    ToggleLfeDownmixInclude,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SurroundMatrixRenderStats {
    pub speaker_matrix_primitives: usize,
    pub binaural_panel_primitives: usize,
    pub lfe_panel_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SurroundMatrixState {
    pub theme_id: DawThemeId,
    pub bed_layout: BedLayoutMode,
    pub selected_speaker: SpeakerSlotId,
    pub channels: BTreeMap<SpeakerSlotId, ChannelMeterState>,
    pub binaural: BinauralTelemetryState,
    pub lfe: LfeManagementState,
}

impl SurroundMatrixState {
    #[must_use]
    pub fn default_demo(theme_id: DawThemeId) -> Self {
        let mut channels = BTreeMap::new();
        type DemoLevelRow = (SpeakerSlotId, f32, f32, f32, f32, bool, bool, bool);
        let demo_levels: [DemoLevelRow; SPEAKER_CHANNEL_COUNT] = [
            (
                SpeakerSlotId::L,
                -11.4,
                -7.2,
                -5.8,
                0.84,
                false,
                false,
                false,
            ),
            (
                SpeakerSlotId::R,
                -12.1,
                -8.0,
                -6.5,
                0.80,
                false,
                false,
                false,
            ),
            (
                SpeakerSlotId::C,
                -9.2,
                -5.4,
                -4.1,
                0.90,
                false,
                false,
                false,
            ),
            (
                SpeakerSlotId::Lfe,
                -14.0,
                -8.6,
                -7.0,
                0.76,
                false,
                false,
                false,
            ),
            (
                SpeakerSlotId::Lss,
                -16.8,
                -11.9,
                -9.8,
                0.64,
                false,
                false,
                false,
            ),
            (
                SpeakerSlotId::Rss,
                -15.9,
                -11.2,
                -9.1,
                0.67,
                false,
                false,
                false,
            ),
            (
                SpeakerSlotId::Lrs,
                -18.5,
                -13.4,
                -11.2,
                0.58,
                false,
                false,
                false,
            ),
            (
                SpeakerSlotId::Rrs,
                -19.2,
                -14.0,
                -11.8,
                0.55,
                false,
                false,
                false,
            ),
            (
                SpeakerSlotId::Ltf,
                -14.8,
                -9.6,
                -7.9,
                0.72,
                false,
                false,
                false,
            ),
            (
                SpeakerSlotId::Rtf,
                -15.4,
                -10.2,
                -8.4,
                0.69,
                false,
                false,
                false,
            ),
            (
                SpeakerSlotId::Ltr,
                -21.0,
                -15.8,
                -13.5,
                0.48,
                false,
                false,
                false,
            ),
            (
                SpeakerSlotId::Rtr,
                -20.4,
                -15.1,
                -12.9,
                0.50,
                false,
                false,
                false,
            ),
        ];
        for (slot, rms_db, peak_db, peak_hold_db, energy_norm, muted, solo, clipped) in demo_levels
        {
            channels.insert(
                slot,
                ChannelMeterState {
                    slot,
                    rms_db,
                    peak_db,
                    peak_hold_db,
                    energy_norm,
                    muted,
                    solo,
                    clipped,
                },
            );
        }
        Self {
            theme_id,
            bed_layout: BedLayoutMode::Atmos714,
            selected_speaker: SpeakerSlotId::Ltf,
            channels,
            binaural: BinauralTelemetryState {
                monitor_mode: MonitorOutputMode::BinauralHrtf,
                downmix_target: DownmixTargetMode::Stereo20,
                focus_azimuth_deg: SpeakerSlotId::Ltf.azimuth_deg(),
                focus_elevation_deg: SpeakerSlotId::Ltf.elevation_deg(),
                externalization_enabled: true,
                externalization_wetness: 0.24,
                wall_absorption: 0.62,
                phase_correlation: 0.84,
            },
            lfe: LfeManagementState {
                crossover: LfeCrossoverHz::Hz80,
                send_gain_db: 2.0,
                bypassed: false,
                include_in_downmix: true,
                lr4_flatness_db: 0.02,
                lfe_peak_db: -8.6,
            },
        }
    }

    #[must_use]
    pub fn channel(&self, slot: SpeakerSlotId) -> ChannelMeterState {
        self.channels
            .get(&slot)
            .copied()
            .unwrap_or(ChannelMeterState {
                slot,
                rms_db: -60.0,
                peak_db: -60.0,
                peak_hold_db: -60.0,
                energy_norm: 0.0,
                muted: false,
                solo: false,
                clipped: false,
            })
    }

    #[must_use]
    pub fn has_any_solo(&self) -> bool {
        self.channels.values().any(|ch| ch.solo)
    }

    #[must_use]
    pub fn is_channel_audible(&self, slot: SpeakerSlotId) -> bool {
        if !self.bed_layout.is_slot_active(slot) {
            return false;
        }
        let ch = self.channel(slot);
        if ch.muted {
            return false;
        }
        if self.has_any_solo() {
            return ch.solo;
        }
        true
    }

    #[must_use]
    pub fn active_audible_count(&self) -> usize {
        SpeakerSlotId::ALL
            .iter()
            .filter(|&&slot| self.is_channel_audible(slot))
            .count()
    }

    #[must_use]
    pub fn apply_action(&self, action: &SurroundMatrixAction) -> Self {
        let mut next = self.clone();
        match *action {
            SurroundMatrixAction::SelectBedLayout(layout) => {
                next.bed_layout = layout;
                if !layout.is_slot_active(next.selected_speaker) {
                    next.selected_speaker = SpeakerSlotId::L;
                    next.binaural.focus_azimuth_deg = SpeakerSlotId::L.azimuth_deg();
                    next.binaural.focus_elevation_deg = SpeakerSlotId::L.elevation_deg();
                }
            }
            SurroundMatrixAction::SelectSpeaker(slot) => {
                next.selected_speaker = slot;
                next.binaural.focus_azimuth_deg = slot.azimuth_deg();
                next.binaural.focus_elevation_deg = slot.elevation_deg();
            }
            SurroundMatrixAction::ToggleChannelMute(slot) => {
                if let Some(ch) = next.channels.get_mut(&slot) {
                    ch.muted = !ch.muted;
                }
            }
            SurroundMatrixAction::ToggleChannelSolo(slot) => {
                if let Some(ch) = next.channels.get_mut(&slot) {
                    ch.solo = !ch.solo;
                }
            }
            SurroundMatrixAction::SetMonitorMode(mode) => {
                next.binaural.monitor_mode = mode;
                next.binaural.phase_correlation = match mode {
                    MonitorOutputMode::BinauralHrtf => 0.84,
                    MonitorOutputMode::DownmixReference => 0.91,
                };
            }
            SurroundMatrixAction::SetDownmixTarget(target) => {
                next.binaural.downmix_target = target;
            }
            SurroundMatrixAction::ToggleExternalization => {
                next.binaural.externalization_enabled = !next.binaural.externalization_enabled;
            }
            SurroundMatrixAction::SetLfeCrossover(crossover) => {
                next.lfe.crossover = crossover;
            }
            SurroundMatrixAction::SetLfeSendGainDb(gain_db) => {
                if gain_db.is_finite() {
                    next.lfe.send_gain_db =
                        gain_db.clamp(LFE_MIN_SEND_GAIN_DB, LFE_MAX_SEND_GAIN_DB);
                }
            }
            SurroundMatrixAction::ToggleLfeBypass => {
                next.lfe.bypassed = !next.lfe.bypassed;
            }
            SurroundMatrixAction::ToggleLfeDownmixInclude => {
                next.lfe.include_in_downmix = !next.lfe.include_in_downmix;
            }
        }
        next
    }
}
