use std::f64::consts::PI;

use crate::views::headphone_cue_ui::copy::{
    COPY_PRESET_LIGHT, COPY_PRESET_OFF, COPY_PRESET_STANDARD, COPY_PRESET_WIDE, COPY_SIM_CONSUMER,
    COPY_SIM_DESC_CONSUMER, COPY_SIM_DESC_MAIN_CONSOLE, COPY_SIM_DESC_MONO_CUBE,
    COPY_SIM_DESC_NEARFIELD, COPY_SIM_MAIN_CONSOLE, COPY_SIM_MONO_CUBE, COPY_SIM_NEARFIELD,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const CUE_BUS_COUNT: usize = 4;
pub const FREQ_RESPONSE_POINT_COUNT: usize = 64;
pub const FREQ_MIN_HZ: f32 = 20.0;
pub const FREQ_MAX_HZ: f32 = 20_000.0;
pub const GAIN_MIN_DB: f32 = -18.0;
pub const GAIN_MAX_DB: f32 = 12.0;
pub const CUE_LEVEL_MIN_DB: f32 = -60.0;
pub const CUE_LEVEL_MAX_DB: f32 = 6.0;
pub const CROSSFEED_DEPTH_MIN_DB: f32 = -12.0;
pub const CROSSFEED_DEPTH_MAX_DB: f32 = -3.0;
pub const CROSSFEED_CUTOFF_MIN_HZ: f32 = 650.0;
pub const CROSSFEED_CUTOFF_MAX_HZ: f32 = 900.0;
pub const CROSSFEED_DELAY_MIN_US: f32 = 150.0;
pub const CROSSFEED_DELAY_MAX_US: f32 = 450.0;

const RESPONSE_SAMPLE_RATE_HZ: f64 = 48_000.0;

fn sanitize_clamp(value: f32, min: f32, max: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(min, max)
    } else {
        fallback.clamp(min, max)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CueMixStripState {
    pub cue_index: usize,
    pub enabled: bool,
    pub send_level_db: f32,
    pub pan: f32,
    pub pre_fader: bool,
    pub solo: bool,
    pub mute: bool,
    pub wet_mix: f32,
    pub click_enabled: bool,
    pub click_level_db: f32,
    pub receive_talkback: bool,
    pub meter_l: f32,
    pub meter_r: f32,
}

impl CueMixStripState {
    #[must_use]
    pub const fn default_for_index(cue_index: usize) -> Self {
        let (
            enabled,
            send_level_db,
            pan,
            pre_fader,
            wet_mix,
            click_enabled,
            receive_talkback,
            ml,
            mr,
        ) = match cue_index {
            0 => (true, -3.5, 0.0, true, 0.65, true, true, 0.72, 0.68),
            1 => (true, -6.0, -0.18, true, 0.45, false, true, 0.58, 0.54),
            2 => (true, -9.5, 0.22, false, 0.30, true, true, 0.46, 0.49),
            _ => (false, -14.0, 0.0, false, 0.20, false, false, 0.18, 0.16),
        };
        Self {
            cue_index,
            enabled,
            send_level_db,
            pan,
            pre_fader,
            solo: false,
            mute: false,
            wet_mix,
            click_enabled,
            click_level_db: -12.0,
            receive_talkback,
            meter_l: ml,
            meter_r: mr,
        }
    }

    #[must_use]
    pub fn normalized_fader(&self) -> f32 {
        let db = sanitize_clamp(self.send_level_db, CUE_LEVEL_MIN_DB, CUE_LEVEL_MAX_DB, -6.0);
        (db - CUE_LEVEL_MIN_DB) / (CUE_LEVEL_MAX_DB - CUE_LEVEL_MIN_DB)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum CrossfeedPreset {
    Off,
    LightNearfield,
    #[default]
    StandardStudio,
    WideNatural,
}

impl CrossfeedPreset {
    pub const ALL: [Self; 4] = [
        Self::Off,
        Self::LightNearfield,
        Self::StandardStudio,
        Self::WideNatural,
    ];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Off => COPY_PRESET_OFF,
            Self::LightNearfield => COPY_PRESET_LIGHT,
            Self::StandardStudio => COPY_PRESET_STANDARD,
            Self::WideNatural => COPY_PRESET_WIDE,
        }
    }

    #[must_use]
    pub const fn default_params(self) -> (bool, f32, f32, f32, f32, f32) {
        match self {
            Self::Off => (false, -12.0, 0.0, 700.0, 200.0, 1.0),
            Self::LightNearfield => (true, -9.0, 0.35, 760.0, 200.0, 0.85),
            Self::StandardStudio => (true, -6.0, 0.65, 700.0, 280.0, 0.72),
            Self::WideNatural => (true, -4.5, 0.85, 660.0, 360.0, 0.60),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CrossfeedControlState {
    pub enabled: bool,
    pub preset: CrossfeedPreset,
    pub feed_depth_db: f32,
    pub feed_amount: f32,
    pub cutoff_hz: f32,
    pub binaural_delay_us: f32,
    pub stereo_width: f32,
    pub left_energy: f32,
    pub right_energy: f32,
    pub correlation: f32,
}

impl Default for CrossfeedControlState {
    fn default() -> Self {
        let (enabled, feed_depth_db, feed_amount, cutoff_hz, binaural_delay_us, stereo_width) =
            CrossfeedPreset::StandardStudio.default_params();
        Self {
            enabled,
            preset: CrossfeedPreset::StandardStudio,
            feed_depth_db,
            feed_amount,
            cutoff_hz,
            binaural_delay_us,
            stereo_width,
            left_energy: 0.76,
            right_energy: 0.71,
            correlation: 0.62,
        }
    }
}

impl CrossfeedControlState {
    #[must_use]
    pub fn effective_head_shadow_db(&self) -> f32 {
        if !self.enabled || self.feed_amount <= 0.01 {
            return 0.0;
        }
        let cutoff_factor = (900.0 - self.cutoff_hz.clamp(650.0, 900.0)) / 250.0;
        (5.5 + cutoff_factor * 4.5 + self.feed_amount.clamp(0.0, 1.0) * 2.5).clamp(3.0, 14.0)
    }

    pub fn apply_preset(&mut self, preset: CrossfeedPreset) {
        let (enabled, depth_db, amount, cutoff_hz, delay_us, width) = preset.default_params();
        self.preset = preset;
        self.enabled = enabled;
        self.feed_depth_db = depth_db;
        self.feed_amount = amount;
        self.cutoff_hz = cutoff_hz;
        self.binaural_delay_us = delay_us;
        self.stereo_width = width;
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum MonitorSimMode {
    #[default]
    Nearfield,
    MainConsole,
    MonoCube,
    ConsumerDevice,
}

impl MonitorSimMode {
    pub const ALL: [Self; 4] = [
        Self::Nearfield,
        Self::MainConsole,
        Self::MonoCube,
        Self::ConsumerDevice,
    ];

    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Nearfield => COPY_SIM_NEARFIELD,
            Self::MainConsole => COPY_SIM_MAIN_CONSOLE,
            Self::MonoCube => COPY_SIM_MONO_CUBE,
            Self::ConsumerDevice => COPY_SIM_CONSUMER,
        }
    }

    #[must_use]
    pub const fn description_zh(self) -> &'static str {
        match self {
            Self::Nearfield => COPY_SIM_DESC_NEARFIELD,
            Self::MainConsole => COPY_SIM_DESC_MAIN_CONSOLE,
            Self::MonoCube => COPY_SIM_DESC_MONO_CUBE,
            Self::ConsumerDevice => COPY_SIM_DESC_CONSUMER,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct BiquadCoeffs {
    b0: f64,
    b1: f64,
    b2: f64,
    a1: f64,
    a2: f64,
}

impl BiquadCoeffs {
    const fn identity() -> Self {
        Self {
            b0: 1.0,
            b1: 0.0,
            b2: 0.0,
            a1: 0.0,
            a2: 0.0,
        }
    }

    fn lowpass(freq_hz: f64, q: f64) -> Self {
        let w0 = 2.0 * PI * freq_hz / RESPONSE_SAMPLE_RATE_HZ;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 - cos_w0) * 0.5) / a0,
            b1: (1.0 - cos_w0) / a0,
            b2: ((1.0 - cos_w0) * 0.5) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
        }
    }

    fn highpass(freq_hz: f64, q: f64) -> Self {
        let w0 = 2.0 * PI * freq_hz / RESPONSE_SAMPLE_RATE_HZ;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha;
        Self {
            b0: ((1.0 + cos_w0) * 0.5) / a0,
            b1: -(1.0 + cos_w0) / a0,
            b2: ((1.0 + cos_w0) * 0.5) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha) / a0,
        }
    }

    fn peaking(freq_hz: f64, q: f64, gain_db: f64) -> Self {
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz / RESPONSE_SAMPLE_RATE_HZ;
        let cos_w0 = w0.cos();
        let alpha = w0.sin() / (2.0 * q.max(0.1));
        let a0 = 1.0 + alpha / a;
        Self {
            b0: (1.0 + alpha * a) / a0,
            b1: (-2.0 * cos_w0) / a0,
            b2: (1.0 - alpha * a) / a0,
            a1: (-2.0 * cos_w0) / a0,
            a2: (1.0 - alpha / a) / a0,
        }
    }

    fn low_shelf(freq_hz: f64, gain_db: f64) -> Self {
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz / RESPONSE_SAMPLE_RATE_HZ;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 * 0.5 * 2.0_f64.sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        let a0 = (a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        Self {
            b0: (a * ((a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha)) / a0,
            b1: (2.0 * a * ((a - 1.0) - (a + 1.0) * cos_w0)) / a0,
            b2: (a * ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha)) / a0,
            a1: (-2.0 * ((a - 1.0) + (a + 1.0) * cos_w0)) / a0,
            a2: ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha) / a0,
        }
    }

    fn high_shelf(freq_hz: f64, gain_db: f64) -> Self {
        let a = 10.0_f64.powf(gain_db / 40.0);
        let w0 = 2.0 * PI * freq_hz / RESPONSE_SAMPLE_RATE_HZ;
        let cos_w0 = w0.cos();
        let sin_w0 = w0.sin();
        let alpha = sin_w0 * 0.5 * 2.0_f64.sqrt();
        let two_sqrt_a_alpha = 2.0 * a.sqrt() * alpha;
        let a0 = (a + 1.0) - (a - 1.0) * cos_w0 + two_sqrt_a_alpha;
        Self {
            b0: (a * ((a + 1.0) + (a - 1.0) * cos_w0 + two_sqrt_a_alpha)) / a0,
            b1: (-2.0 * a * ((a - 1.0) + (a + 1.0) * cos_w0)) / a0,
            b2: (a * ((a + 1.0) + (a - 1.0) * cos_w0 - two_sqrt_a_alpha)) / a0,
            a1: (2.0 * ((a - 1.0) - (a + 1.0) * cos_w0)) / a0,
            a2: ((a + 1.0) - (a - 1.0) * cos_w0 - two_sqrt_a_alpha) / a0,
        }
    }

    fn magnitude_sq(&self, freq_hz: f64) -> f64 {
        let w = 2.0 * PI * freq_hz / RESPONSE_SAMPLE_RATE_HZ;
        let cos_w = w.cos();
        let sin_w = w.sin();
        let cos_2w = (2.0 * w).cos();
        let sin_2w = (2.0 * w).sin();
        let num_re = self.b0 + self.b1 * cos_w + self.b2 * cos_2w;
        let num_im = -self.b1 * sin_w - self.b2 * sin_2w;
        let den_re = 1.0 + self.a1 * cos_w + self.a2 * cos_2w;
        let den_im = -self.a1 * sin_w - self.a2 * sin_2w;
        let den = (den_re * den_re + den_im * den_im).max(1e-18);
        (num_re * num_re + num_im * num_im) / den
    }
}

fn monitor_sim_sections(mode: MonitorSimMode) -> [BiquadCoeffs; 4] {
    match mode {
        MonitorSimMode::Nearfield => [
            BiquadCoeffs::highpass(48.0, 0.707),
            BiquadCoeffs::peaking(3200.0, 1.1, 0.6),
            BiquadCoeffs::high_shelf(14_000.0, -0.5),
            BiquadCoeffs::identity(),
        ],
        MonitorSimMode::MainConsole => [
            BiquadCoeffs::highpass(30.0, 0.707),
            BiquadCoeffs::low_shelf(72.0, 2.8),
            BiquadCoeffs::peaking(260.0, 1.0, -1.2),
            BiquadCoeffs::high_shelf(10_500.0, 1.0),
        ],
        MonitorSimMode::MonoCube => [
            BiquadCoeffs::highpass(165.0, 0.75),
            BiquadCoeffs::peaking(1100.0, 0.9, 3.2),
            BiquadCoeffs::lowpass(6800.0, 0.72),
            BiquadCoeffs::peaking(2800.0, 1.2, 1.8),
        ],
        MonitorSimMode::ConsumerDevice => [
            BiquadCoeffs::highpass(260.0, 0.8),
            BiquadCoeffs::peaking(1850.0, 1.15, 4.5),
            BiquadCoeffs::peaking(420.0, 1.0, -2.0),
            BiquadCoeffs::lowpass(8500.0, 0.72),
        ],
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct FreqResponseCurve {
    pub freqs_hz: [f32; FREQ_RESPONSE_POINT_COUNT],
    pub direct_db: [f32; FREQ_RESPONSE_POINT_COUNT],
    pub crossfeed_db: [f32; FREQ_RESPONSE_POINT_COUNT],
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum HeadphoneCueAction {
    SetTheme(DawThemeId),
    ToggleCueEnabled(usize),
    SetCueSendLevelDb {
        cue_index: usize,
        level_db: f32,
    },
    SetCuePan {
        cue_index: usize,
        pan: f32,
    },
    ToggleCuePreFader(usize),
    ToggleCueSolo(usize),
    ToggleCueMute(usize),
    SetCueWetMix {
        cue_index: usize,
        wet_mix: f32,
    },
    ToggleCueClick(usize),
    ToggleCueTalkbackReceive(usize),
    SetGlobalTalkbackLive(bool),
    ToggleCrossfeedEnabled,
    SelectCrossfeedPreset(CrossfeedPreset),
    SetCrossfeedDepthDb(f32),
    SetCrossfeedCutoffHz(f32),
    SetCrossfeedDelayUs(f32),
    SetCrossfeedStereoWidth(f32),
    SelectMonitorSimMode(MonitorSimMode),
    ToggleMonitorSimEnabled,
    UpdateStageTelemetry {
        left_energy: f32,
        right_energy: f32,
        correlation: f32,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct HeadphoneCueState {
    pub theme_id: DawThemeId,
    pub cues: [CueMixStripState; CUE_BUS_COUNT],
    pub global_talkback_live: bool,
    pub crossfeed: CrossfeedControlState,
    pub monitor_sim_enabled: bool,
    pub monitor_sim_mode: MonitorSimMode,
}

impl Default for HeadphoneCueState {
    fn default() -> Self {
        Self::new(DawThemeId::Dark)
    }
}

impl HeadphoneCueState {
    #[must_use]
    pub fn new(theme_id: DawThemeId) -> Self {
        Self {
            theme_id,
            cues: [
                CueMixStripState::default_for_index(0),
                CueMixStripState::default_for_index(1),
                CueMixStripState::default_for_index(2),
                CueMixStripState::default_for_index(3),
            ],
            global_talkback_live: false,
            crossfeed: CrossfeedControlState::default(),
            monitor_sim_enabled: true,
            monitor_sim_mode: MonitorSimMode::Nearfield,
        }
    }

    #[must_use]
    pub fn any_cue_solo(&self) -> bool {
        self.cues.iter().any(|c| c.solo)
    }

    #[must_use]
    pub fn active_cue_count(&self) -> usize {
        self.cues.iter().filter(|c| c.enabled && !c.mute).count()
    }

    #[must_use]
    pub fn talkback_target_mask(&self) -> u8 {
        let mut mask = 0u8;
        for (idx, cue) in self.cues.iter().enumerate() {
            if cue.receive_talkback {
                mask |= 1u8 << idx;
            }
        }
        mask
    }

    pub fn apply_action(&mut self, action: HeadphoneCueAction) {
        match action {
            HeadphoneCueAction::SetTheme(theme_id) => {
                self.theme_id = theme_id;
            }
            HeadphoneCueAction::ToggleCueEnabled(idx) => {
                if let Some(cue) = self.cues.get_mut(idx) {
                    cue.enabled = !cue.enabled;
                }
            }
            HeadphoneCueAction::SetCueSendLevelDb {
                cue_index,
                level_db,
            } => {
                if let Some(cue) = self.cues.get_mut(cue_index) {
                    cue.send_level_db =
                        sanitize_clamp(level_db, CUE_LEVEL_MIN_DB, CUE_LEVEL_MAX_DB, -6.0);
                }
            }
            HeadphoneCueAction::SetCuePan { cue_index, pan } => {
                if let Some(cue) = self.cues.get_mut(cue_index) {
                    cue.pan = sanitize_clamp(pan, -1.0, 1.0, 0.0);
                }
            }
            HeadphoneCueAction::ToggleCuePreFader(idx) => {
                if let Some(cue) = self.cues.get_mut(idx) {
                    cue.pre_fader = !cue.pre_fader;
                }
            }
            HeadphoneCueAction::ToggleCueSolo(idx) => {
                if let Some(cue) = self.cues.get_mut(idx) {
                    cue.solo = !cue.solo;
                }
            }
            HeadphoneCueAction::ToggleCueMute(idx) => {
                if let Some(cue) = self.cues.get_mut(idx) {
                    cue.mute = !cue.mute;
                }
            }
            HeadphoneCueAction::SetCueWetMix { cue_index, wet_mix } => {
                if let Some(cue) = self.cues.get_mut(cue_index) {
                    cue.wet_mix = sanitize_clamp(wet_mix, 0.0, 1.0, 0.5);
                }
            }
            HeadphoneCueAction::ToggleCueClick(idx) => {
                if let Some(cue) = self.cues.get_mut(idx) {
                    cue.click_enabled = !cue.click_enabled;
                }
            }
            HeadphoneCueAction::ToggleCueTalkbackReceive(idx) => {
                if let Some(cue) = self.cues.get_mut(idx) {
                    cue.receive_talkback = !cue.receive_talkback;
                }
            }
            HeadphoneCueAction::SetGlobalTalkbackLive(live) => {
                self.global_talkback_live = live;
            }
            HeadphoneCueAction::ToggleCrossfeedEnabled => {
                self.crossfeed.enabled = !self.crossfeed.enabled;
                if self.crossfeed.enabled && self.crossfeed.preset == CrossfeedPreset::Off {
                    self.crossfeed.apply_preset(CrossfeedPreset::StandardStudio);
                }
            }
            HeadphoneCueAction::SelectCrossfeedPreset(preset) => {
                self.crossfeed.apply_preset(preset);
            }
            HeadphoneCueAction::SetCrossfeedDepthDb(depth_db) => {
                let clamped = sanitize_clamp(
                    depth_db,
                    CROSSFEED_DEPTH_MIN_DB,
                    CROSSFEED_DEPTH_MAX_DB,
                    -6.0,
                );
                self.crossfeed.feed_depth_db = clamped;
                self.crossfeed.feed_amount = ((clamped - CROSSFEED_DEPTH_MIN_DB)
                    / (CROSSFEED_DEPTH_MAX_DB - CROSSFEED_DEPTH_MIN_DB))
                    .clamp(0.0, 1.0);
                self.crossfeed.enabled = true;
            }
            HeadphoneCueAction::SetCrossfeedCutoffHz(cutoff_hz) => {
                self.crossfeed.cutoff_hz = sanitize_clamp(
                    cutoff_hz,
                    CROSSFEED_CUTOFF_MIN_HZ,
                    CROSSFEED_CUTOFF_MAX_HZ,
                    700.0,
                );
            }
            HeadphoneCueAction::SetCrossfeedDelayUs(delay_us) => {
                self.crossfeed.binaural_delay_us = sanitize_clamp(
                    delay_us,
                    CROSSFEED_DELAY_MIN_US,
                    CROSSFEED_DELAY_MAX_US,
                    280.0,
                );
            }
            HeadphoneCueAction::SetCrossfeedStereoWidth(width) => {
                self.crossfeed.stereo_width = sanitize_clamp(width, 0.0, 1.0, 0.72);
            }
            HeadphoneCueAction::SelectMonitorSimMode(mode) => {
                self.monitor_sim_mode = mode;
                self.monitor_sim_enabled = true;
            }
            HeadphoneCueAction::ToggleMonitorSimEnabled => {
                self.monitor_sim_enabled = !self.monitor_sim_enabled;
            }
            HeadphoneCueAction::UpdateStageTelemetry {
                left_energy,
                right_energy,
                correlation,
            } => {
                self.crossfeed.left_energy = sanitize_clamp(left_energy, 0.0, 1.0, 0.5);
                self.crossfeed.right_energy = sanitize_clamp(right_energy, 0.0, 1.0, 0.5);
                self.crossfeed.correlation = sanitize_clamp(correlation, -1.0, 1.0, 0.5);
            }
        }
    }

    #[must_use]
    pub fn compute_freq_response(&self) -> FreqResponseCurve {
        let mut freqs_hz = [FREQ_MIN_HZ; FREQ_RESPONSE_POINT_COUNT];
        let mut direct_db = [0.0f32; FREQ_RESPONSE_POINT_COUNT];
        let mut crossfeed_db = [GAIN_MIN_DB; FREQ_RESPONSE_POINT_COUNT];

        let sim_sections = monitor_sim_sections(self.monitor_sim_mode);
        let log_min = (FREQ_MIN_HZ as f64).ln();
        let log_max = (FREQ_MAX_HZ as f64).ln();
        let cf_cutoff = f64::from(sanitize_clamp(
            self.crossfeed.cutoff_hz,
            CROSSFEED_CUTOFF_MIN_HZ,
            CROSSFEED_CUTOFF_MAX_HZ,
            700.0,
        ));
        let cf_depth_db = f64::from(sanitize_clamp(
            self.crossfeed.feed_depth_db,
            CROSSFEED_DEPTH_MIN_DB,
            CROSSFEED_DEPTH_MAX_DB,
            -6.0,
        ));

        for idx in 0..FREQ_RESPONSE_POINT_COUNT {
            let t = idx as f64 / (FREQ_RESPONSE_POINT_COUNT - 1) as f64;
            let f = (log_min + t * (log_max - log_min)).exp();
            freqs_hz[idx] = f as f32;

            let sim_db = if self.monitor_sim_enabled {
                let mut mag_sq = 1.0_f64;
                for sec in &sim_sections {
                    mag_sq *= sec.magnitude_sq(f);
                }
                10.0 * mag_sq.max(1e-12).log10()
            } else {
                0.0
            };

            let direct_comp_db = if self.crossfeed.enabled && self.crossfeed.feed_amount > 0.01 {
                let ratio = f / cf_cutoff;
                let shelf = 1.2 * f64::from(self.crossfeed.feed_amount) * (ratio * ratio)
                    / (1.0 + ratio * ratio);
                shelf - 0.6 * f64::from(self.crossfeed.feed_amount)
            } else {
                0.0
            };

            direct_db[idx] = ((sim_db + direct_comp_db) as f32).clamp(GAIN_MIN_DB, GAIN_MAX_DB);

            let cf_db = if self.crossfeed.enabled && self.crossfeed.feed_amount > 0.01 {
                let ratio = f / cf_cutoff;
                let lp_db = -10.0 * (1.0 + ratio * ratio).log10();
                let total = sim_db + cf_depth_db + lp_db;
                (total as f32).clamp(GAIN_MIN_DB, GAIN_MAX_DB)
            } else {
                GAIN_MIN_DB
            };
            crossfeed_db[idx] = cf_db;
        }

        FreqResponseCurve {
            freqs_hz,
            direct_db,
            crossfeed_db,
        }
    }
}
