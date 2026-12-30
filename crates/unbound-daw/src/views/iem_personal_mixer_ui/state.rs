use crate::views::iem_personal_mixer_ui::copy::copy_text;

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum IemChannelKind {
    ClickTrack,
    VoiceCue,
    BackingTracks,
    LiveVocal,
    LiveDrums,
    LiveInstrument,
    AudienceAmbience,
}

impl IemChannelKind {
    #[must_use]
    pub const fn label_key(self) -> &'static str {
        match self {
            Self::ClickTrack => "src_click",
            Self::VoiceCue => "src_cue",
            Self::BackingTracks => "src_backing",
            Self::LiveVocal => "src_live_vocal",
            Self::LiveDrums => "src_live_drums",
            Self::LiveInstrument => "src_live_instrument",
            Self::AudienceAmbience => "src_audience",
        }
    }

    #[must_use]
    pub fn label_zh(self) -> &'static str {
        copy_text(self.label_key())
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct IemChannelStripState {
    pub source_id: u32,
    pub kind: IemChannelKind,
    pub label_zh: String,
    pub gain_db: f32,
    pub pan: f32,
    pub muted: bool,
    pub solo: bool,
    pub meter_l_dbfs: f32,
    pub meter_r_dbfs: f32,
    pub duck_target: bool,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct IemProtectionHudState {
    pub enabled: bool,
    pub ceiling_dbfs: f32,
    pub limiter_gr_db: f32,
    pub peak_l_dbfs: f32,
    pub peak_r_dbfs: f32,
    pub cue_duck_active: bool,
    pub sustained_warning: bool,
    pub release_ms: f32,
    pub exposure_ratio: f32,
}

impl Default for IemProtectionHudState {
    fn default() -> Self {
        Self {
            enabled: true,
            ceiling_dbfs: -1.0,
            limiter_gr_db: 0.0,
            peak_l_dbfs: -9.5,
            peak_r_dbfs: -10.2,
            cue_duck_active: false,
            sustained_warning: false,
            release_ms: 80.0,
            exposure_ratio: 0.34,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct IemBusSnapshot {
    pub bus_id: String,
    pub musician_name_zh: String,
    pub role_label_zh: String,
    pub stereo_mode: bool,
    pub click_to_left_split: bool,
    pub master_gain_db: f32,
    pub protection: IemProtectionHudState,
    pub channels: Vec<IemChannelStripState>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct IemPersonalMixerViewState {
    pub preset_id: String,
    pub active_bus_index: usize,
    pub scroll_channel_offset: usize,
    pub buses: Vec<IemBusSnapshot>,
}

impl IemPersonalMixerViewState {
    #[must_use]
    pub fn empty() -> Self {
        Self {
            preset_id: String::new(),
            active_bus_index: 0,
            scroll_channel_offset: 0,
            buses: Vec::new(),
        }
    }

    #[must_use]
    pub fn active_bus(&self) -> Option<&IemBusSnapshot> {
        self.buses.get(self.active_bus_index)
    }

    #[must_use]
    pub fn visible_channels<'a>(
        &'a self,
        bus: &'a IemBusSnapshot,
        max_count: usize,
    ) -> &'a [IemChannelStripState] {
        let len = bus.channels.len();
        let start = self.scroll_channel_offset.min(len);
        let end = start.saturating_add(max_count).min(len);
        match bus.channels.get(start..end) {
            Some(slice) => slice,
            None => &[],
        }
    }

    #[must_use]
    pub fn has_any_warning(&self) -> bool {
        self.buses
            .iter()
            .any(|bus| bus.protection.sustained_warning)
    }

    #[must_use]
    pub fn has_solo_channel(bus: &IemBusSnapshot) -> bool {
        bus.channels.iter().any(|ch| ch.solo)
    }
}

impl Default for IemPersonalMixerViewState {
    fn default() -> Self {
        let drummer_channels = vec![
            IemChannelStripState {
                source_id: 1,
                kind: IemChannelKind::ClickTrack,
                label_zh: copy_text("src_click").to_string(),
                gain_db: 1.5,
                pan: -1.0,
                muted: false,
                solo: false,
                meter_l_dbfs: -6.0,
                meter_r_dbfs: -48.0,
                duck_target: false,
            },
            IemChannelStripState {
                source_id: 2,
                kind: IemChannelKind::VoiceCue,
                label_zh: copy_text("src_cue").to_string(),
                gain_db: 0.0,
                pan: -0.6,
                muted: false,
                solo: false,
                meter_l_dbfs: -12.0,
                meter_r_dbfs: -18.0,
                duck_target: false,
            },
            IemChannelStripState {
                source_id: 3,
                kind: IemChannelKind::BackingTracks,
                label_zh: copy_text("src_backing").to_string(),
                gain_db: -3.0,
                pan: 1.0,
                muted: false,
                solo: false,
                meter_l_dbfs: -42.0,
                meter_r_dbfs: -9.5,
                duck_target: true,
            },
            IemChannelStripState {
                source_id: 4,
                kind: IemChannelKind::LiveVocal,
                label_zh: copy_text("src_live_vocal").to_string(),
                gain_db: -4.5,
                pan: 0.0,
                muted: false,
                solo: false,
                meter_l_dbfs: -14.0,
                meter_r_dbfs: -14.0,
                duck_target: false,
            },
            IemChannelStripState {
                source_id: 5,
                kind: IemChannelKind::LiveDrums,
                label_zh: copy_text("src_live_drums").to_string(),
                gain_db: -2.0,
                pan: 0.0,
                muted: false,
                solo: false,
                meter_l_dbfs: -8.0,
                meter_r_dbfs: -7.5,
                duck_target: false,
            },
            IemChannelStripState {
                source_id: 6,
                kind: IemChannelKind::LiveInstrument,
                label_zh: copy_text("src_live_instrument").to_string(),
                gain_db: -6.0,
                pan: 0.25,
                muted: false,
                solo: false,
                meter_l_dbfs: -16.5,
                meter_r_dbfs: -15.0,
                duck_target: true,
            },
            IemChannelStripState {
                source_id: 7,
                kind: IemChannelKind::AudienceAmbience,
                label_zh: copy_text("src_audience").to_string(),
                gain_db: -12.0,
                pan: 0.0,
                muted: true,
                solo: false,
                meter_l_dbfs: -30.0,
                meter_r_dbfs: -31.0,
                duck_target: false,
            },
        ];

        Self {
            preset_id: "现场默认".to_string(),
            active_bus_index: 0,
            scroll_channel_offset: 0,
            buses: vec![
                IemBusSnapshot {
                    bus_id: "iem-1".to_string(),
                    musician_name_zh: "鼓手耳返".to_string(),
                    role_label_zh: "节奏".to_string(),
                    stereo_mode: true,
                    click_to_left_split: true,
                    master_gain_db: 0.0,
                    protection: IemProtectionHudState {
                        enabled: true,
                        ceiling_dbfs: -1.0,
                        limiter_gr_db: -1.8,
                        peak_l_dbfs: -2.4,
                        peak_r_dbfs: -5.6,
                        cue_duck_active: true,
                        sustained_warning: false,
                        release_ms: 85.0,
                        exposure_ratio: 0.42,
                    },
                    channels: drummer_channels.clone(),
                },
                IemBusSnapshot {
                    bus_id: "iem-2".to_string(),
                    musician_name_zh: "主唱耳返".to_string(),
                    role_label_zh: "人声".to_string(),
                    stereo_mode: true,
                    click_to_left_split: false,
                    master_gain_db: -1.5,
                    protection: IemProtectionHudState::default(),
                    channels: drummer_channels,
                },
            ],
        }
    }
}

#[must_use]
pub fn gain_db_to_norm(gain_db: f32) -> f32 {
    if !gain_db.is_finite() {
        return 0.0;
    }
    ((gain_db + 48.0) / 60.0).clamp(0.0, 1.0)
}

#[must_use]
pub fn pan_to_norm(pan: f32) -> f32 {
    if !pan.is_finite() {
        return 0.5;
    }
    ((pan + 1.0) * 0.5).clamp(0.0, 1.0)
}

#[must_use]
pub fn dbfs_to_norm(dbfs: f32) -> f32 {
    if !dbfs.is_finite() {
        return 0.0;
    }
    ((dbfs + 60.0) / 60.0).clamp(0.0, 1.0)
}

#[must_use]
pub fn gr_db_to_norm(gr_db: f32) -> f32 {
    if !gr_db.is_finite() {
        return 0.0;
    }
    (gr_db.abs() / 18.0).clamp(0.0, 1.0)
}
