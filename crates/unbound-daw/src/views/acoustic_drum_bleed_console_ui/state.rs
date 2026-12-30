use unbound_ui::math::{Rect, Vec2};

pub const ACDRUM_CONSOLE_CATEGORY_COUNT: usize = 6;
pub const ACDRUM_CONSOLE_PRESET_COUNT: usize = 24;
pub const ACDRUM_CONSOLE_MATERIAL_COUNT: usize = 5;
pub const ACDRUM_CONSOLE_MIC_COUNT: usize = 8;
pub const ACDRUM_CONSOLE_ROOM_COUNT: usize = 4;
pub const ACDRUM_CONSOLE_KNOB_COUNT: usize = 6;
pub const ACDRUM_W5_MAX_PRIMITIVES: usize = 1050;
pub const ACDRUM_W4_W5_COMBINED_BUDGET: usize = 2350;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ConsoleAbSlot {
    #[default]
    SlotA,
    SlotB,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DrumShellMaterial {
    #[default]
    Maple,
    Birch,
    Mahogany,
    Brass,
    Steel,
}

impl DrumShellMaterial {
    pub const ALL: [Self; ACDRUM_CONSOLE_MATERIAL_COUNT] = [
        Self::Maple,
        Self::Birch,
        Self::Mahogany,
        Self::Brass,
        Self::Steel,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::Maple => 0,
            Self::Birch => 1,
            Self::Mahogany => 2,
            Self::Brass => 3,
            Self::Steel => 4,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DrumRoomProfile {
    DryBooth,
    #[default]
    WoodStudio,
    StoneLiveRoom,
    ConcertHall,
}

impl DrumRoomProfile {
    pub const ALL: [Self; ACDRUM_CONSOLE_ROOM_COUNT] = [
        Self::DryBooth,
        Self::WoodStudio,
        Self::StoneLiveRoom,
        Self::ConcertHall,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::DryBooth => 0,
            Self::WoodStudio => 1,
            Self::StoneLiveRoom => 2,
            Self::ConcertHall => 3,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DrumKnobId {
    PitchTuneHz,
    HeadDamping,
    SnareTension,
    SnareSympathy,
    GlobalBleed,
    BusDriveDb,
}

impl DrumKnobId {
    pub const ALL: [Self; ACDRUM_CONSOLE_KNOB_COUNT] = [
        Self::PitchTuneHz,
        Self::HeadDamping,
        Self::SnareTension,
        Self::SnareSympathy,
        Self::GlobalBleed,
        Self::BusDriveDb,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::PitchTuneHz => 0,
            Self::HeadDamping => 1,
            Self::SnareTension => 2,
            Self::SnareSympathy => 3,
            Self::GlobalBleed => 4,
            Self::BusDriveDb => 5,
        }
    }

    #[must_use]
    pub const fn is_bipolar(self) -> bool {
        matches!(self, Self::PitchTuneHz)
    }

    #[must_use]
    pub const fn default_normalized(self) -> f32 {
        match self {
            Self::PitchTuneHz => 0.5,
            Self::HeadDamping => 0.35,
            Self::SnareTension => 0.68,
            Self::SnareSympathy => 0.48,
            Self::GlobalBleed => 0.55,
            Self::BusDriveDb => 0.30,
        }
    }

    #[must_use]
    pub fn sanitize_normalized(self, value: f32) -> f32 {
        if value.is_finite() {
            value.clamp(0.0, 1.0)
        } else {
            self.default_normalized()
        }
    }

    #[must_use]
    pub fn display_value(self, normalized: f32) -> f32 {
        let n = self.sanitize_normalized(normalized);
        match self {
            Self::PitchTuneHz => (n - 0.5) * 48.0,
            Self::HeadDamping | Self::SnareTension | Self::SnareSympathy | Self::GlobalBleed => {
                n * 100.0
            }
            Self::BusDriveDb => n * 18.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MicChannelState {
    pub fader_level: f32,
    pub bleed_amount: f32,
    pub phase_inverted: bool,
    pub muted: bool,
    pub soloed: bool,
}

impl Default for MicChannelState {
    fn default() -> Self {
        Self {
            fader_level: 0.75,
            bleed_amount: 0.35,
            phase_inverted: false,
            muted: false,
            soloed: false,
        }
    }
}

impl MicChannelState {
    #[must_use]
    pub fn sanitized_fader(self) -> f32 {
        sanitize_unit(self.fader_level, 0.75)
    }

    #[must_use]
    pub fn sanitized_bleed(self) -> f32 {
        sanitize_unit(self.bleed_amount, 0.35)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConsoleSlotSnapshot {
    pub active_category_index: u8,
    pub active_preset_id: usize,
    pub shell_material: DrumShellMaterial,
    pub room_profile: DrumRoomProfile,
    pub mic_channels: [MicChannelState; ACDRUM_CONSOLE_MIC_COUNT],
    pub knob_normalized: [f32; ACDRUM_CONSOLE_KNOB_COUNT],
}

impl Default for ConsoleSlotSnapshot {
    fn default() -> Self {
        Self {
            active_category_index: 0,
            active_preset_id: 0,
            shell_material: DrumShellMaterial::Maple,
            room_profile: DrumRoomProfile::WoodStudio,
            mic_channels: [MicChannelState::default(); ACDRUM_CONSOLE_MIC_COUNT],
            knob_normalized: [
                DrumKnobId::PitchTuneHz.default_normalized(),
                DrumKnobId::HeadDamping.default_normalized(),
                DrumKnobId::SnareTension.default_normalized(),
                DrumKnobId::SnareSympathy.default_normalized(),
                DrumKnobId::GlobalBleed.default_normalized(),
                DrumKnobId::BusDriveDb.default_normalized(),
            ],
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct AcousticDrumConsoleViewState {
    pub active_category_index: u8,
    pub active_preset_id: usize,
    pub active_slot: ConsoleAbSlot,
    pub slot_a: ConsoleSlotSnapshot,
    pub slot_b: ConsoleSlotSnapshot,
    pub shell_material: DrumShellMaterial,
    pub room_profile: DrumRoomProfile,
    pub mic_channels: [MicChannelState; ACDRUM_CONSOLE_MIC_COUNT],
    pub knob_normalized: [f32; ACDRUM_CONSOLE_KNOB_COUNT],
}

impl Default for AcousticDrumConsoleViewState {
    fn default() -> Self {
        let snap_a = ConsoleSlotSnapshot::default();
        let snap_b = ConsoleSlotSnapshot {
            active_category_index: 1,
            active_preset_id: 4,
            shell_material: DrumShellMaterial::Birch,
            room_profile: DrumRoomProfile::StoneLiveRoom,
            ..ConsoleSlotSnapshot::default()
        };
        Self {
            active_category_index: snap_a.active_category_index,
            active_preset_id: snap_a.active_preset_id,
            active_slot: ConsoleAbSlot::SlotA,
            slot_a: snap_a.clone(),
            slot_b: snap_b,
            shell_material: snap_a.shell_material,
            room_profile: snap_a.room_profile,
            mic_channels: snap_a.mic_channels,
            knob_normalized: snap_a.knob_normalized,
        }
    }
}

impl AcousticDrumConsoleViewState {
    #[must_use]
    pub fn full_load_showcase() -> Self {
        let mic_channels = [
            MicChannelState {
                fader_level: 0.88,
                bleed_amount: 0.24,
                phase_inverted: false,
                muted: false,
                soloed: false,
            },
            MicChannelState {
                fader_level: 0.84,
                bleed_amount: 0.46,
                phase_inverted: false,
                muted: false,
                soloed: true,
            },
            MicChannelState {
                fader_level: 0.72,
                bleed_amount: 0.62,
                phase_inverted: true,
                muted: false,
                soloed: false,
            },
            MicChannelState {
                fader_level: 0.64,
                bleed_amount: 0.52,
                phase_inverted: false,
                muted: false,
                soloed: false,
            },
            MicChannelState {
                fader_level: 0.76,
                bleed_amount: 0.38,
                phase_inverted: false,
                muted: false,
                soloed: false,
            },
            MicChannelState {
                fader_level: 0.58,
                bleed_amount: 0.44,
                phase_inverted: false,
                muted: true,
                soloed: false,
            },
            MicChannelState {
                fader_level: 0.82,
                bleed_amount: 0.78,
                phase_inverted: false,
                muted: false,
                soloed: false,
            },
            MicChannelState {
                fader_level: 0.70,
                bleed_amount: 0.86,
                phase_inverted: false,
                muted: false,
                soloed: false,
            },
        ];
        let knob_normalized = [0.64, 0.42, 0.74, 0.58, 0.66, 0.48];
        let snap_a = ConsoleSlotSnapshot {
            active_category_index: 0,
            active_preset_id: 1,
            shell_material: DrumShellMaterial::Brass,
            room_profile: DrumRoomProfile::StoneLiveRoom,
            mic_channels,
            knob_normalized,
        };
        let snap_b = ConsoleSlotSnapshot {
            active_category_index: 2,
            active_preset_id: 9,
            shell_material: DrumShellMaterial::Birch,
            room_profile: DrumRoomProfile::DryBooth,
            mic_channels,
            knob_normalized: [0.46, 0.55, 0.62, 0.32, 0.40, 0.34],
        };
        Self {
            active_category_index: snap_a.active_category_index,
            active_preset_id: snap_a.active_preset_id,
            active_slot: ConsoleAbSlot::SlotA,
            slot_a: snap_a.clone(),
            slot_b: snap_b,
            shell_material: snap_a.shell_material,
            room_profile: snap_a.room_profile,
            mic_channels: snap_a.mic_channels,
            knob_normalized: snap_a.knob_normalized,
        }
    }

    #[must_use]
    pub fn knob_norm(&self, knob: DrumKnobId) -> f32 {
        knob.sanitize_normalized(self.knob_normalized[knob.index()])
    }

    pub fn set_knob_norm(&mut self, knob: DrumKnobId, value: f32) {
        self.knob_normalized[knob.index()] = knob.sanitize_normalized(value);
        self.sync_active_slot();
    }

    fn current_snapshot(&self) -> ConsoleSlotSnapshot {
        ConsoleSlotSnapshot {
            active_category_index: self.active_category_index,
            active_preset_id: self.active_preset_id,
            shell_material: self.shell_material,
            room_profile: self.room_profile,
            mic_channels: self.mic_channels,
            knob_normalized: self.knob_normalized,
        }
    }

    fn apply_snapshot(&mut self, snap: &ConsoleSlotSnapshot) {
        self.active_category_index = snap.active_category_index;
        self.active_preset_id = snap.active_preset_id;
        self.shell_material = snap.shell_material;
        self.room_profile = snap.room_profile;
        self.mic_channels = snap.mic_channels;
        self.knob_normalized = snap.knob_normalized;
    }

    fn sync_active_slot(&mut self) {
        let snap = self.current_snapshot();
        match self.active_slot {
            ConsoleAbSlot::SlotA => self.slot_a = snap,
            ConsoleAbSlot::SlotB => self.slot_b = snap,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AcousticDrumConsoleHit {
    SelectCategory(u8),
    PrevPreset,
    NextPreset,
    SwitchAbSlot(ConsoleAbSlot),
    CopyActiveSlotToOther,
    SelectShellMaterial(DrumShellMaterial),
    SelectRoomProfile(DrumRoomProfile),
    AdjustMicFader { mic_index: usize, ratio: f32 },
    ToggleMicPhase(usize),
    ToggleMicMute(usize),
    ToggleMicSolo(usize),
    SelectKnob(DrumKnobId),
}

pub fn apply_acoustic_drum_console_hit(
    state: &mut AcousticDrumConsoleViewState,
    hit: AcousticDrumConsoleHit,
) {
    match hit {
        AcousticDrumConsoleHit::SelectCategory(cat) => {
            let idx = (cat as usize) % ACDRUM_CONSOLE_CATEGORY_COUNT;
            state.active_category_index = idx as u8;
            state.active_preset_id = idx * 4;
            state.sync_active_slot();
        }
        AcousticDrumConsoleHit::PrevPreset => {
            state.active_preset_id = (state.active_preset_id + ACDRUM_CONSOLE_PRESET_COUNT - 1)
                % ACDRUM_CONSOLE_PRESET_COUNT;
            state.active_category_index = (state.active_preset_id / 4) as u8;
            state.sync_active_slot();
        }
        AcousticDrumConsoleHit::NextPreset => {
            state.active_preset_id = (state.active_preset_id + 1) % ACDRUM_CONSOLE_PRESET_COUNT;
            state.active_category_index = (state.active_preset_id / 4) as u8;
            state.sync_active_slot();
        }
        AcousticDrumConsoleHit::SwitchAbSlot(target) => {
            if state.active_slot != target {
                state.sync_active_slot();
                state.active_slot = target;
                let snap = match target {
                    ConsoleAbSlot::SlotA => state.slot_a.clone(),
                    ConsoleAbSlot::SlotB => state.slot_b.clone(),
                };
                state.apply_snapshot(&snap);
            }
        }
        AcousticDrumConsoleHit::CopyActiveSlotToOther => {
            let snap = state.current_snapshot();
            match state.active_slot {
                ConsoleAbSlot::SlotA => {
                    state.slot_a = snap.clone();
                    state.slot_b = snap;
                }
                ConsoleAbSlot::SlotB => {
                    state.slot_b = snap.clone();
                    state.slot_a = snap;
                }
            }
        }
        AcousticDrumConsoleHit::SelectShellMaterial(material) => {
            state.shell_material = material;
            state.sync_active_slot();
        }
        AcousticDrumConsoleHit::SelectRoomProfile(room) => {
            state.room_profile = room;
            state.sync_active_slot();
        }
        AcousticDrumConsoleHit::AdjustMicFader { mic_index, ratio } => {
            if let Some(ch) = state.mic_channels.get_mut(mic_index) {
                ch.fader_level = sanitize_unit(ratio, ch.fader_level);
                state.sync_active_slot();
            }
        }
        AcousticDrumConsoleHit::ToggleMicPhase(mic_index) => {
            if let Some(ch) = state.mic_channels.get_mut(mic_index) {
                ch.phase_inverted = !ch.phase_inverted;
                state.sync_active_slot();
            }
        }
        AcousticDrumConsoleHit::ToggleMicMute(mic_index) => {
            if let Some(ch) = state.mic_channels.get_mut(mic_index) {
                ch.muted = !ch.muted;
                state.sync_active_slot();
            }
        }
        AcousticDrumConsoleHit::ToggleMicSolo(mic_index) => {
            if let Some(ch) = state.mic_channels.get_mut(mic_index) {
                ch.soloed = !ch.soloed;
                state.sync_active_slot();
            }
        }
        AcousticDrumConsoleHit::SelectKnob(_) => {}
    }
}

#[derive(Debug, Clone, Copy)]
pub struct AcousticDrumConsoleLayout {
    pub root_rect: Rect,
    pub preset_bar_rect: Rect,
    pub title_rect: Rect,
    pub category_pills: [Rect; ACDRUM_CONSOLE_CATEGORY_COUNT],
    pub theme_badge_rect: Rect,
    pub prev_preset_btn: Rect,
    pub preset_lcd_rect: Rect,
    pub next_preset_btn: Rect,
    pub slot_a_btn: Rect,
    pub slot_b_btn: Rect,
    pub copy_slot_btn: Rect,
    pub material_label_rect: Rect,
    pub material_pills: [Rect; ACDRUM_CONSOLE_MATERIAL_COUNT],
    pub bleed_panel_rect: Rect,
    pub mixer_title_rect: Rect,
    pub room_label_rect: Rect,
    pub room_btns: [Rect; ACDRUM_CONSOLE_ROOM_COUNT],
    pub mic_strips: [Rect; ACDRUM_CONSOLE_MIC_COUNT],
    pub mic_fader_tracks: [Rect; ACDRUM_CONSOLE_MIC_COUNT],
    pub mic_phase_btns: [Rect; ACDRUM_CONSOLE_MIC_COUNT],
    pub mic_mute_btns: [Rect; ACDRUM_CONSOLE_MIC_COUNT],
    pub mic_solo_btns: [Rect; ACDRUM_CONSOLE_MIC_COUNT],
    pub knob_panel_rect: Rect,
    pub knobs_title_rect: Rect,
    pub knob_cards: [Rect; ACDRUM_CONSOLE_KNOB_COUNT],
    pub knob_dial_rects: [Rect; ACDRUM_CONSOLE_KNOB_COUNT],
}

impl AcousticDrumConsoleLayout {
    #[must_use]
    pub fn compute(bounds: Rect) -> Self {
        let ox = if bounds.origin.x.is_finite() {
            bounds.origin.x
        } else {
            0.0
        };
        let oy = if bounds.origin.y.is_finite() {
            bounds.origin.y
        } else {
            0.0
        };
        let width = if bounds.size.x.is_finite() {
            bounds.size.x.max(960.0)
        } else {
            1280.0
        };
        let height = if bounds.size.y.is_finite() {
            bounds.size.y.max(600.0)
        } else {
            720.0
        };
        let root_rect = Rect::new(ox, oy, width, height);

        let pad = 12.0_f32;
        let section_gap = 10.0_f32;
        let inner_x = ox + pad;
        let inner_w = (width - pad * 2.0).max(936.0);
        let usable_h = (height - pad * 2.0 - section_gap * 2.0).max(556.0);

        let top_h = (usable_h * 0.205).clamp(124.0, 146.0);
        let mid_h = (usable_h * 0.455).clamp(256.0, 336.0);
        let bot_h = (usable_h - top_h - mid_h).max(176.0);

        let preset_bar_rect = Rect::new(inner_x, oy + pad, inner_w, top_h);
        let bleed_panel_rect = Rect::new(
            inner_x,
            preset_bar_rect.origin.y + top_h + section_gap,
            inner_w,
            mid_h,
        );
        let knob_panel_rect = Rect::new(
            inner_x,
            bleed_panel_rect.origin.y + mid_h + section_gap,
            inner_w,
            bot_h,
        );

        let top_pad = 8.0_f32;
        let row_gap = 6.0_f32;
        let row1_h = 28.0_f32;
        let row2_h = 28.0_f32;
        let row3_h = (top_h - top_pad * 2.0 - row_gap * 2.0 - row1_h - row2_h).max(30.0);
        let rx = preset_bar_rect.origin.x + top_pad;
        let rw = (preset_bar_rect.size.x - top_pad * 2.0).max(900.0);

        let r1_y = preset_bar_rect.origin.y + top_pad;
        let title_w = 184.0_f32;
        let theme_w = 76.0_f32;
        let title_rect = Rect::new(rx, r1_y, title_w, row1_h);
        let theme_badge_rect = Rect::new(rx + rw - theme_w, r1_y, theme_w, row1_h);

        let cat_start_x = rx + title_w + 10.0;
        let cat_avail_w = (theme_badge_rect.origin.x - 10.0 - cat_start_x).max(480.0);
        let cat_gap = 6.0_f32;
        let cat_w = (cat_avail_w - cat_gap * (ACDRUM_CONSOLE_CATEGORY_COUNT as f32 - 1.0))
            / ACDRUM_CONSOLE_CATEGORY_COUNT as f32;
        let mut category_pills = [Rect::ZERO; ACDRUM_CONSOLE_CATEGORY_COUNT];
        for (idx, slot) in category_pills.iter_mut().enumerate() {
            *slot = Rect::new(
                cat_start_x + idx as f32 * (cat_w + cat_gap),
                r1_y,
                cat_w,
                row1_h,
            );
        }

        let r2_y = r1_y + row1_h + row_gap;
        let nav_w = 62.0_f32;
        let slot_w = 68.0_f32;
        let copy_w = 96.0_f32;
        let r2_gap = 6.0_f32;
        let ab_total_w = slot_w * 2.0 + copy_w + r2_gap * 2.0;
        let lcd_w = (rw - nav_w * 2.0 - ab_total_w - r2_gap * 3.0).max(260.0);

        let prev_preset_btn = Rect::new(rx, r2_y, nav_w, row2_h);
        let preset_lcd_rect = Rect::new(rx + nav_w + r2_gap, r2_y, lcd_w, row2_h);
        let next_preset_btn = Rect::new(
            preset_lcd_rect.origin.x + lcd_w + r2_gap,
            r2_y,
            nav_w,
            row2_h,
        );
        let slot_a_btn = Rect::new(rx + rw - ab_total_w, r2_y, slot_w, row2_h);
        let slot_b_btn = Rect::new(slot_a_btn.origin.x + slot_w + r2_gap, r2_y, slot_w, row2_h);
        let copy_slot_btn = Rect::new(slot_b_btn.origin.x + slot_w + r2_gap, r2_y, copy_w, row2_h);

        let r3_y = r2_y + row2_h + row_gap;
        let mat_label_w = 76.0_f32;
        let material_label_rect = Rect::new(rx, r3_y, mat_label_w, row3_h);
        let mat_start_x = rx + mat_label_w + 8.0;
        let mat_avail_w = (rx + rw - mat_start_x).max(600.0);
        let mat_gap = 8.0_f32;
        let mat_w = (mat_avail_w - mat_gap * (ACDRUM_CONSOLE_MATERIAL_COUNT as f32 - 1.0))
            / ACDRUM_CONSOLE_MATERIAL_COUNT as f32;
        let mut material_pills = [Rect::ZERO; ACDRUM_CONSOLE_MATERIAL_COUNT];
        for (idx, slot) in material_pills.iter_mut().enumerate() {
            *slot = Rect::new(
                mat_start_x + idx as f32 * (mat_w + mat_gap),
                r3_y,
                mat_w,
                row3_h,
            );
        }

        let mid_pad = 10.0_f32;
        let mid_hdr_h = 28.0_f32;
        let mid_x = bleed_panel_rect.origin.x + mid_pad;
        let mid_y = bleed_panel_rect.origin.y + mid_pad;
        let mid_w = (bleed_panel_rect.size.x - mid_pad * 2.0).max(900.0);

        let mixer_title_rect = Rect::new(mid_x, mid_y, 180.0, mid_hdr_h);
        let room_btn_w = 96.0_f32;
        let room_gap = 6.0_f32;
        let room_btns_w = room_btn_w * ACDRUM_CONSOLE_ROOM_COUNT as f32
            + room_gap * (ACDRUM_CONSOLE_ROOM_COUNT as f32 - 1.0);
        let room_label_w = 68.0_f32;
        let room_start_x = mid_x + mid_w - room_btns_w;
        let room_label_rect = Rect::new(
            room_start_x - room_label_w - 6.0,
            mid_y,
            room_label_w,
            mid_hdr_h,
        );
        let mut room_btns = [Rect::ZERO; ACDRUM_CONSOLE_ROOM_COUNT];
        for (idx, slot) in room_btns.iter_mut().enumerate() {
            *slot = Rect::new(
                room_start_x + idx as f32 * (room_btn_w + room_gap),
                mid_y,
                room_btn_w,
                mid_hdr_h,
            );
        }

        let strips_y = mid_y + mid_hdr_h + 8.0;
        let strips_h = (bleed_panel_rect.origin.y + mid_h - mid_pad - strips_y).max(180.0);
        let strip_gap = 8.0_f32;
        let strip_w = (mid_w - strip_gap * (ACDRUM_CONSOLE_MIC_COUNT as f32 - 1.0))
            / ACDRUM_CONSOLE_MIC_COUNT as f32;

        let mut mic_strips = [Rect::ZERO; ACDRUM_CONSOLE_MIC_COUNT];
        let mut mic_fader_tracks = [Rect::ZERO; ACDRUM_CONSOLE_MIC_COUNT];
        let mut mic_phase_btns = [Rect::ZERO; ACDRUM_CONSOLE_MIC_COUNT];
        let mut mic_mute_btns = [Rect::ZERO; ACDRUM_CONSOLE_MIC_COUNT];
        let mut mic_solo_btns = [Rect::ZERO; ACDRUM_CONSOLE_MIC_COUNT];

        for idx in 0..ACDRUM_CONSOLE_MIC_COUNT {
            let sx = mid_x + idx as f32 * (strip_w + strip_gap);
            let strip = Rect::new(sx, strips_y, strip_w, strips_h);
            mic_strips[idx] = strip;

            let btn_h = 24.0_f32;
            let btn_gap = 4.0_f32;
            let btn_pad = 6.0_f32;
            let btn_w = ((strip_w - btn_pad * 2.0 - btn_gap * 2.0) / 3.0).max(24.0);
            let btn_y = strip.origin.y + strip.size.y - btn_pad - btn_h;

            mic_phase_btns[idx] = Rect::new(strip.origin.x + btn_pad, btn_y, btn_w, btn_h);
            mic_mute_btns[idx] = Rect::new(
                strip.origin.x + btn_pad + btn_w + btn_gap,
                btn_y,
                btn_w,
                btn_h,
            );
            mic_solo_btns[idx] = Rect::new(
                strip.origin.x + btn_pad + (btn_w + btn_gap) * 2.0,
                btn_y,
                btn_w,
                btn_h,
            );

            let track_top = strip.origin.y + 30.0;
            let track_bot = btn_y - 24.0;
            let track_h = (track_bot - track_top).max(60.0);
            let track_w = (strip_w * 0.34).clamp(24.0, 40.0);
            let track_x = strip.origin.x + (strip_w - track_w) * 0.5;
            mic_fader_tracks[idx] = Rect::new(track_x, track_top, track_w, track_h);
        }

        let bot_pad = 10.0_f32;
        let bot_hdr_h = 22.0_f32;
        let bot_x = knob_panel_rect.origin.x + bot_pad;
        let bot_y = knob_panel_rect.origin.y + bot_pad;
        let bot_w = (knob_panel_rect.size.x - bot_pad * 2.0).max(900.0);
        let knobs_title_rect = Rect::new(bot_x, bot_y, 240.0, bot_hdr_h);

        let cards_y = bot_y + bot_hdr_h + 6.0;
        let cards_h = (knob_panel_rect.origin.y + bot_h - bot_pad - cards_y).max(126.0);
        let card_gap = 10.0_f32;
        let card_w = (bot_w - card_gap * (ACDRUM_CONSOLE_KNOB_COUNT as f32 - 1.0))
            / ACDRUM_CONSOLE_KNOB_COUNT as f32;

        let mut knob_cards = [Rect::ZERO; ACDRUM_CONSOLE_KNOB_COUNT];
        let mut knob_dial_rects = [Rect::ZERO; ACDRUM_CONSOLE_KNOB_COUNT];
        for idx in 0..ACDRUM_CONSOLE_KNOB_COUNT {
            let cx = bot_x + idx as f32 * (card_w + card_gap);
            let card = Rect::new(cx, cards_y, card_w, cards_h);
            knob_cards[idx] = card;

            let dial_top = card.origin.y + 26.0;
            let dial_bot = card.origin.y + card.size.y - 32.0;
            let dial_h = (dial_bot - dial_top).max(60.0);
            let dial_w = (card.size.x - 20.0).max(60.0);
            let dial_x = card.origin.x + (card.size.x - dial_w) * 0.5;
            knob_dial_rects[idx] = Rect::new(dial_x, dial_top, dial_w, dial_h);
        }

        Self {
            root_rect,
            preset_bar_rect,
            title_rect,
            category_pills,
            theme_badge_rect,
            prev_preset_btn,
            preset_lcd_rect,
            next_preset_btn,
            slot_a_btn,
            slot_b_btn,
            copy_slot_btn,
            material_label_rect,
            material_pills,
            bleed_panel_rect,
            mixer_title_rect,
            room_label_rect,
            room_btns,
            mic_strips,
            mic_fader_tracks,
            mic_phase_btns,
            mic_mute_btns,
            mic_solo_btns,
            knob_panel_rect,
            knobs_title_rect,
            knob_cards,
            knob_dial_rects,
        }
    }
}

#[must_use]
pub fn rect_contains(rect: Rect, pt: Vec2) -> bool {
    pt.x >= rect.origin.x
        && pt.x <= rect.origin.x + rect.size.x
        && pt.y >= rect.origin.y
        && pt.y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn sanitize_unit(value: f32, fallback: f32) -> f32 {
    if value.is_finite() {
        value.clamp(0.0, 1.0)
    } else {
        fallback.clamp(0.0, 1.0)
    }
}
