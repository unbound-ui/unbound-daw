use unbound_ui::math::Rect;

use crate::views::studio_theme::ssot::DawThemeId;

pub const MODFX_CONSOLE_MAX_PRIMITIVES: usize = 1050;
pub const MODFX_COMBINED_BUDGET_CAP: usize = 2350;
pub const MODFX_CONSOLE_MOD_STAGES: usize = 2;
pub const MODFX_CONSOLE_PRESET_COUNT: usize = 24;
pub const MODFX_CONSOLE_PRESET_CATEGORIES: usize = 6;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsoleColorMode {
    CleanDigital,
    VintageBbd,
    AnalogTape,
    TubeDrive,
}

impl ConsoleColorMode {
    pub const ALL: [Self; 4] = [
        Self::CleanDigital,
        Self::VintageBbd,
        Self::AnalogTape,
        Self::TubeDrive,
    ];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::CleanDigital => 0,
            Self::VintageBbd => 1,
            Self::AnalogTape => 2,
            Self::TubeDrive => 3,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsoleModKind {
    Bypass,
    PhaserAllpass,
    BbdChorusDimension,
    StereoFlanger,
}

impl ConsoleModKind {
    pub const ALL: [Self; 4] = [
        Self::Bypass,
        Self::PhaserAllpass,
        Self::BbdChorusDimension,
        Self::StereoFlanger,
    ];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsoleModInsertion {
    PreDelay,
    InFeedback,
    PostDelay,
}

impl ConsoleModInsertion {
    pub const ALL: [Self; 3] = [Self::PreDelay, Self::InFeedback, Self::PostDelay];

    #[must_use]
    pub const fn index(self) -> usize {
        match self {
            Self::PreDelay => 0,
            Self::InFeedback => 1,
            Self::PostDelay => 2,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConsoleModStageState {
    pub enabled: bool,
    pub kind: ConsoleModKind,
    pub insertion: ConsoleModInsertion,
    pub tempo_sync: bool,
    pub rate_hz: f32,
    pub depth: f32,
    pub feedback: f32,
    pub stereo_phase_deg: f32,
    pub phaser_stages: u8,
    pub dimension_cross_mix: f32,
    pub thru_zero_flange: bool,
    pub mix: f32,
}

impl Default for ConsoleModStageState {
    fn default() -> Self {
        Self {
            enabled: true,
            kind: ConsoleModKind::PhaserAllpass,
            insertion: ConsoleModInsertion::InFeedback,
            tempo_sync: true,
            rate_hz: 0.45,
            depth: 0.62,
            feedback: 0.38,
            stereo_phase_deg: 90.0,
            phaser_stages: 8,
            dimension_cross_mix: 0.45,
            thru_zero_flange: false,
            mix: 0.55,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConsoleDuckingState {
    pub enabled: bool,
    pub use_external_sidechain: bool,
    pub threshold_db: f32,
    pub ratio: f32,
    pub max_depth_db: f32,
    pub attack_ms: f32,
    pub release_ms: f32,
    pub live_reduction_db: f32,
}

impl Default for ConsoleDuckingState {
    fn default() -> Self {
        Self {
            enabled: true,
            use_external_sidechain: false,
            threshold_db: -22.0,
            ratio: 4.0,
            max_depth_db: 12.0,
            attack_ms: 14.0,
            release_ms: 210.0,
            live_reduction_db: -6.4,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ModFxRoutingConsoleState {
    pub theme_id: DawThemeId,
    pub active_slot_b: bool,
    pub dry_wet_locked: bool,
    pub bypassed: bool,
    pub preset_category_index: u8,
    pub preset_index: u8,
    pub color_mode: ConsoleColorMode,
    pub drive_db: f32,
    pub bbd_stages: u16,
    pub tape_wow_depth: f32,
    pub tape_flutter_depth: f32,
    pub tape_age_damping: f32,
    pub diffusion_amount: f32,
    pub stereo_width: f32,
    pub dry_wet_mix: f32,
    pub mod_stages: [ConsoleModStageState; MODFX_CONSOLE_MOD_STAGES],
    pub ducking: ConsoleDuckingState,
}

impl Default for ModFxRoutingConsoleState {
    fn default() -> Self {
        Self::full_load_showcase(DawThemeId::Dark)
    }
}

impl ModFxRoutingConsoleState {
    #[must_use]
    pub fn full_load_showcase(theme_id: DawThemeId) -> Self {
        Self {
            theme_id,
            active_slot_b: false,
            dry_wet_locked: true,
            bypassed: false,
            preset_category_index: 1,
            preset_index: 4,
            color_mode: ConsoleColorMode::AnalogTape,
            drive_db: 9.6,
            bbd_stages: 1024,
            tape_wow_depth: 0.36,
            tape_flutter_depth: 0.24,
            tape_age_damping: 0.48,
            diffusion_amount: 0.54,
            stereo_width: 1.32,
            dry_wet_mix: 0.42,
            mod_stages: [
                ConsoleModStageState {
                    enabled: true,
                    kind: ConsoleModKind::PhaserAllpass,
                    insertion: ConsoleModInsertion::InFeedback,
                    tempo_sync: true,
                    rate_hz: 0.42,
                    depth: 0.68,
                    feedback: 0.46,
                    stereo_phase_deg: 110.0,
                    phaser_stages: 8,
                    dimension_cross_mix: 0.32,
                    thru_zero_flange: false,
                    mix: 0.58,
                },
                ConsoleModStageState {
                    enabled: true,
                    kind: ConsoleModKind::StereoFlanger,
                    insertion: ConsoleModInsertion::PostDelay,
                    tempo_sync: false,
                    rate_hz: 0.85,
                    depth: 0.52,
                    feedback: 0.34,
                    stereo_phase_deg: 180.0,
                    phaser_stages: 6,
                    dimension_cross_mix: 0.64,
                    thru_zero_flange: true,
                    mix: 0.48,
                },
            ],
            ducking: ConsoleDuckingState {
                enabled: true,
                use_external_sidechain: true,
                threshold_db: -20.5,
                ratio: 4.5,
                max_depth_db: 14.0,
                attack_ms: 12.0,
                release_ms: 185.0,
                live_reduction_db: -7.8,
            },
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum ModConsoleIntent {
    SelectPresetCategory(u8),
    StepPreset(i8),
    ToggleSlotAb,
    CopySlotAToB,
    ToggleDryWetLock,
    ToggleBypass,
    SetColorMode(ConsoleColorMode),
    SetDriveDb(f32),
    CycleBbdStages,
    SetTapeWowDepth(f32),
    SetTapeFlutterDepth(f32),
    SetTapeAgeDamping(f32),
    SetDiffusionAmount(f32),
    SetStereoWidth(f32),
    SetDryWetMix(f32),
    ToggleModStageEnabled(u8),
    SetModStageKind {
        stage: u8,
        kind: ConsoleModKind,
    },
    SetModStageInsertion {
        stage: u8,
        insertion: ConsoleModInsertion,
    },
    ToggleModStageSync(u8),
    SetModStageDepth {
        stage: u8,
        depth: f32,
    },
    SetModStageFeedback {
        stage: u8,
        feedback: f32,
    },
    CycleModPhaserStages(u8),
    ToggleModThruZero(u8),
    ToggleDuckingEnabled,
    ToggleDuckingExternalSidechain,
    SetDuckingThresholdDb(f32),
    SetDuckingRatio(f32),
    SetDuckingMaxDepthDb(f32),
    SetDuckingAttackMs(f32),
    SetDuckingReleaseMs(f32),
}

pub fn apply_mod_console_intent(state: &mut ModFxRoutingConsoleState, intent: ModConsoleIntent) {
    match intent {
        ModConsoleIntent::SelectPresetCategory(cat) => {
            let clamped = cat % (MODFX_CONSOLE_PRESET_CATEGORIES as u8);
            state.preset_category_index = clamped;
            state.preset_index = clamped.saturating_mul(4);
        }
        ModConsoleIntent::StepPreset(delta) => {
            let total = MODFX_CONSOLE_PRESET_COUNT as i32;
            let next = (i32::from(state.preset_index) + i32::from(delta)).rem_euclid(total) as u8;
            state.preset_index = next;
            state.preset_category_index = (next / 4) % (MODFX_CONSOLE_PRESET_CATEGORIES as u8);
        }
        ModConsoleIntent::ToggleSlotAb => {
            state.active_slot_b = !state.active_slot_b;
        }
        ModConsoleIntent::CopySlotAToB => {
            state.active_slot_b = true;
        }
        ModConsoleIntent::ToggleDryWetLock => {
            state.dry_wet_locked = !state.dry_wet_locked;
        }
        ModConsoleIntent::ToggleBypass => {
            state.bypassed = !state.bypassed;
        }
        ModConsoleIntent::SetColorMode(mode) => {
            state.color_mode = mode;
        }
        ModConsoleIntent::SetDriveDb(db) => {
            state.drive_db = db.clamp(0.0, 24.0);
        }
        ModConsoleIntent::CycleBbdStages => {
            state.bbd_stages = match state.bbd_stages {
                0..=512 => 1024,
                513..=1024 => 2048,
                1025..=2048 => 4096,
                _ => 512,
            };
        }
        ModConsoleIntent::SetTapeWowDepth(v) => {
            state.tape_wow_depth = v.clamp(0.0, 1.0);
        }
        ModConsoleIntent::SetTapeFlutterDepth(v) => {
            state.tape_flutter_depth = v.clamp(0.0, 1.0);
        }
        ModConsoleIntent::SetTapeAgeDamping(v) => {
            state.tape_age_damping = v.clamp(0.0, 1.0);
        }
        ModConsoleIntent::SetDiffusionAmount(v) => {
            state.diffusion_amount = v.clamp(0.0, 1.0);
        }
        ModConsoleIntent::SetStereoWidth(v) => {
            state.stereo_width = v.clamp(0.0, 2.0);
        }
        ModConsoleIntent::SetDryWetMix(v) => {
            if !state.dry_wet_locked {
                state.dry_wet_mix = v.clamp(0.0, 1.0);
            }
        }
        ModConsoleIntent::ToggleModStageEnabled(stage) => {
            if let Some(s) = state.mod_stages.get_mut(stage as usize) {
                s.enabled = !s.enabled;
            }
        }
        ModConsoleIntent::SetModStageKind { stage, kind } => {
            if let Some(s) = state.mod_stages.get_mut(stage as usize) {
                s.kind = kind;
            }
        }
        ModConsoleIntent::SetModStageInsertion { stage, insertion } => {
            if let Some(s) = state.mod_stages.get_mut(stage as usize) {
                s.insertion = insertion;
            }
        }
        ModConsoleIntent::ToggleModStageSync(stage) => {
            if let Some(s) = state.mod_stages.get_mut(stage as usize) {
                s.tempo_sync = !s.tempo_sync;
            }
        }
        ModConsoleIntent::SetModStageDepth { stage, depth } => {
            if let Some(s) = state.mod_stages.get_mut(stage as usize) {
                s.depth = depth.clamp(0.0, 1.0);
            }
        }
        ModConsoleIntent::SetModStageFeedback { stage, feedback } => {
            if let Some(s) = state.mod_stages.get_mut(stage as usize) {
                s.feedback = feedback.clamp(-0.95, 0.95);
            }
        }
        ModConsoleIntent::CycleModPhaserStages(stage) => {
            if let Some(s) = state.mod_stages.get_mut(stage as usize) {
                s.phaser_stages = match s.phaser_stages {
                    0..=4 => 6,
                    5..=6 => 8,
                    7..=8 => 10,
                    9..=10 => 12,
                    _ => 4,
                };
            }
        }
        ModConsoleIntent::ToggleModThruZero(stage) => {
            if let Some(s) = state.mod_stages.get_mut(stage as usize) {
                s.thru_zero_flange = !s.thru_zero_flange;
            }
        }
        ModConsoleIntent::ToggleDuckingEnabled => {
            state.ducking.enabled = !state.ducking.enabled;
        }
        ModConsoleIntent::ToggleDuckingExternalSidechain => {
            state.ducking.use_external_sidechain = !state.ducking.use_external_sidechain;
        }
        ModConsoleIntent::SetDuckingThresholdDb(db) => {
            state.ducking.threshold_db = db.clamp(-48.0, 0.0);
        }
        ModConsoleIntent::SetDuckingRatio(r) => {
            state.ducking.ratio = r.clamp(1.0, 12.0);
        }
        ModConsoleIntent::SetDuckingMaxDepthDb(db) => {
            state.ducking.max_depth_db = db.clamp(0.0, 24.0);
        }
        ModConsoleIntent::SetDuckingAttackMs(ms) => {
            state.ducking.attack_ms = ms.clamp(1.0, 100.0);
        }
        ModConsoleIntent::SetDuckingReleaseMs(ms) => {
            state.ducking.release_ms = ms.clamp(20.0, 1000.0);
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct ModFxConsoleLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub preset_bar_rect: Rect,
    pub color_section_rect: Rect,
    pub mod_matrix_rect: Rect,
    pub ducking_bar_rect: Rect,
    pub category_pills: [Rect; MODFX_CONSOLE_PRESET_CATEGORIES],
    pub prev_preset_btn: Rect,
    pub preset_lcd_rect: Rect,
    pub next_preset_btn: Rect,
    pub slot_ab_btn: Rect,
    pub copy_a_to_b_btn: Rect,
    pub dry_wet_lock_btn: Rect,
    pub bypass_btn: Rect,
    pub color_mode_btns: [Rect; 4],
    pub color_curve_rect: Rect,
    pub bbd_stages_btn: Rect,
    pub color_sliders: [Rect; 7],
    pub flow_diagram_rect: Rect,
    pub stage_cards: [ModStageCardLayout; MODFX_CONSOLE_MOD_STAGES],
    pub duck_enable_btn: Rect,
    pub duck_sidechain_btn: Rect,
    pub duck_sliders: [Rect; 5],
    pub duck_meter_rect: Rect,
}

#[derive(Debug, Clone, Copy)]
pub struct ModStageCardLayout {
    pub card_rect: Rect,
    pub enable_btn: Rect,
    pub sync_btn: Rect,
    pub phaser_stages_btn: Rect,
    pub thru_zero_btn: Rect,
    pub kind_btns: [Rect; 4],
    pub insertion_btns: [Rect; 3],
    pub depth_slider: Rect,
    pub feedback_slider: Rect,
    pub telemetry_rect: Rect,
}

impl ModFxConsoleLayout {
    #[must_use]
    pub fn compute(width: f32, height: f32) -> Self {
        let w = width.max(800.0);
        let h = height.max(600.0);
        let pad = 12.0_f32;
        let gap = 10.0_f32;
        let inner_w = w - pad * 2.0;

        let header_h = 50.0_f32;
        let preset_h = 84.0_f32;
        let ducking_h = 132.0_f32;
        let body_h = (h - pad * 2.0 - header_h - preset_h - ducking_h - gap * 3.0).max(260.0);

        let root_rect = Rect::new(0.0, 0.0, w, h);
        let header_rect = Rect::new(pad, pad, inner_w, header_h);
        let preset_bar_rect = Rect::new(
            pad,
            header_rect.origin.y + header_h + gap,
            inner_w,
            preset_h,
        );

        let body_y = preset_bar_rect.origin.y + preset_h + gap;
        let color_w = (inner_w * 0.42).round();
        let mod_w = inner_w - color_w - gap;
        let color_section_rect = Rect::new(pad, body_y, color_w, body_h);
        let mod_matrix_rect = Rect::new(pad + color_w + gap, body_y, mod_w, body_h);

        let ducking_y = body_y + body_h + gap;
        let ducking_bar_rect = Rect::new(pad, ducking_y, inner_w, ducking_h);

        let p_in_x = preset_bar_rect.origin.x + 12.0;
        let p_in_w = preset_bar_rect.size.x - 24.0;
        let p_row1_y = preset_bar_rect.origin.y + 10.0;
        let p_row2_y = preset_bar_rect.origin.y + 44.0;

        let right_ctrl_w = 340.0_f32.min(p_in_w * 0.36);
        let cat_area_w = (p_in_w - right_ctrl_w - 14.0).max(240.0);
        let cat_gap = 6.0_f32;
        let cat_btn_w = (cat_area_w - cat_gap * 5.0) / 6.0;
        let mut category_pills = [Rect::ZERO; MODFX_CONSOLE_PRESET_CATEGORIES];
        for (i, slot) in category_pills.iter_mut().enumerate() {
            *slot = Rect::new(
                p_in_x + (i as f32) * (cat_btn_w + cat_gap),
                p_row1_y,
                cat_btn_w,
                26.0,
            );
        }

        let ctrl_gap = 6.0_f32;
        let ctrl_w = (right_ctrl_w - ctrl_gap * 3.0) / 4.0;
        let ctrl_x0 = preset_bar_rect.origin.x + preset_bar_rect.size.x - 12.0 - right_ctrl_w;
        let slot_ab_btn = Rect::new(ctrl_x0, p_row1_y, ctrl_w, 26.0);
        let copy_a_to_b_btn = Rect::new(ctrl_x0 + (ctrl_w + ctrl_gap), p_row1_y, ctrl_w, 26.0);
        let dry_wet_lock_btn =
            Rect::new(ctrl_x0 + (ctrl_w + ctrl_gap) * 2.0, p_row1_y, ctrl_w, 26.0);
        let bypass_btn = Rect::new(ctrl_x0 + (ctrl_w + ctrl_gap) * 3.0, p_row1_y, ctrl_w, 26.0);

        let nav_w = 78.0_f32;
        let prev_preset_btn = Rect::new(p_in_x, p_row2_y, nav_w, 28.0);
        let next_preset_btn = Rect::new(p_in_x + p_in_w - nav_w, p_row2_y, nav_w, 28.0);
        let preset_lcd_rect = Rect::new(
            p_in_x + nav_w + 8.0,
            p_row2_y,
            (p_in_w - nav_w * 2.0 - 16.0).max(160.0),
            28.0,
        );

        let c_in_x = color_section_rect.origin.x + 12.0;
        let c_in_w = color_section_rect.size.x - 24.0;
        let mode_y = color_section_rect.origin.y + 34.0;
        let mode_gap = 6.0_f32;
        let mode_w = (c_in_w - mode_gap * 3.0) / 4.0;
        let mut color_mode_btns = [Rect::ZERO; 4];
        for (i, slot) in color_mode_btns.iter_mut().enumerate() {
            *slot = Rect::new(
                c_in_x + (i as f32) * (mode_w + mode_gap),
                mode_y,
                mode_w,
                26.0,
            );
        }

        let curve_y = mode_y + 34.0;
        let curve_h = (body_h * 0.24).clamp(74.0, 108.0);
        let color_curve_rect = Rect::new(c_in_x, curve_y, c_in_w, curve_h);
        let bbd_btn_w = 128.0_f32.min(c_in_w * 0.42);
        let bbd_stages_btn = Rect::new(
            color_curve_rect.origin.x + color_curve_rect.size.x - bbd_btn_w - 8.0,
            color_curve_rect.origin.y + 6.0,
            bbd_btn_w,
            22.0,
        );

        let sliders_top = curve_y + curve_h + 10.0;
        let sliders_avail_h =
            (color_section_rect.origin.y + color_section_rect.size.y - 10.0 - sliders_top)
                .max(140.0);
        let slider_gap = 5.0_f32;
        let slider_h = ((sliders_avail_h - slider_gap * 6.0) / 7.0).clamp(18.0, 32.0);
        let mut color_sliders = [Rect::ZERO; 7];
        for (i, slot) in color_sliders.iter_mut().enumerate() {
            *slot = Rect::new(
                c_in_x,
                sliders_top + (i as f32) * (slider_h + slider_gap),
                c_in_w,
                slider_h,
            );
        }

        let m_in_x = mod_matrix_rect.origin.x + 12.0;
        let m_in_w = mod_matrix_rect.size.x - 24.0;
        let flow_y = mod_matrix_rect.origin.y + 34.0;
        let flow_h = (body_h * 0.19).clamp(62.0, 82.0);
        let flow_diagram_rect = Rect::new(m_in_x, flow_y, m_in_w, flow_h);

        let stages_top = flow_y + flow_h + 10.0;
        let stages_avail_h =
            (mod_matrix_rect.origin.y + mod_matrix_rect.size.y - 10.0 - stages_top).max(180.0);
        let stage_gap = 8.0_f32;
        let stage_h = (stages_avail_h - stage_gap) * 0.5;
        let stage0 = compute_stage_card_layout(Rect::new(m_in_x, stages_top, m_in_w, stage_h));
        let stage1 = compute_stage_card_layout(Rect::new(
            m_in_x,
            stages_top + stage_h + stage_gap,
            m_in_w,
            stage_h,
        ));

        let d_in_x = ducking_bar_rect.origin.x + 12.0;
        let d_in_w = ducking_bar_rect.size.x - 24.0;
        let d_hdr_y = ducking_bar_rect.origin.y + 10.0;
        let duck_enable_btn = Rect::new(d_in_x + 92.0, d_hdr_y, 82.0, 24.0);
        let duck_sidechain_btn = Rect::new(d_in_x + 182.0, d_hdr_y, 88.0, 24.0);

        let d_body_y = d_hdr_y + 32.0;
        let d_body_h =
            (ducking_bar_rect.origin.y + ducking_bar_rect.size.y - 10.0 - d_body_y).max(60.0);
        let meter_w = (d_in_w * 0.28).clamp(210.0, 320.0);
        let sliders_w = d_in_w - meter_w - 12.0;
        let duck_meter_rect = Rect::new(d_in_x + sliders_w + 12.0, d_body_y, meter_w, d_body_h);

        let ds_row_gap = 8.0_f32;
        let ds_row_h = (d_body_h - ds_row_gap) * 0.5;
        let ds_col_gap = 8.0_f32;
        let top_col_w = (sliders_w - ds_col_gap * 2.0) / 3.0;
        let bot_col_w = (sliders_w - ds_col_gap) / 2.0;
        let duck_sliders = [
            Rect::new(d_in_x, d_body_y, top_col_w, ds_row_h),
            Rect::new(
                d_in_x + top_col_w + ds_col_gap,
                d_body_y,
                top_col_w,
                ds_row_h,
            ),
            Rect::new(
                d_in_x + (top_col_w + ds_col_gap) * 2.0,
                d_body_y,
                top_col_w,
                ds_row_h,
            ),
            Rect::new(
                d_in_x,
                d_body_y + ds_row_h + ds_row_gap,
                bot_col_w,
                ds_row_h,
            ),
            Rect::new(
                d_in_x + bot_col_w + ds_col_gap,
                d_body_y + ds_row_h + ds_row_gap,
                bot_col_w,
                ds_row_h,
            ),
        ];

        Self {
            root_rect,
            header_rect,
            preset_bar_rect,
            color_section_rect,
            mod_matrix_rect,
            ducking_bar_rect,
            category_pills,
            prev_preset_btn,
            preset_lcd_rect,
            next_preset_btn,
            slot_ab_btn,
            copy_a_to_b_btn,
            dry_wet_lock_btn,
            bypass_btn,
            color_mode_btns,
            color_curve_rect,
            bbd_stages_btn,
            color_sliders,
            flow_diagram_rect,
            stage_cards: [stage0, stage1],
            duck_enable_btn,
            duck_sidechain_btn,
            duck_sliders,
            duck_meter_rect,
        }
    }
}

fn compute_stage_card_layout(card_rect: Rect) -> ModStageCardLayout {
    let x = card_rect.origin.x + 10.0;
    let w = card_rect.size.x - 20.0;
    let top_y = card_rect.origin.y + 8.0;

    let btn_gap = 6.0_f32;
    let btn_h = 22.0_f32;
    let right_x = card_rect.origin.x + card_rect.size.x - 10.0;
    let thru_w = 64.0_f32;
    let phaser_w = 78.0_f32;
    let sync_w = 76.0_f32;
    let en_w = 56.0_f32;

    let thru_zero_btn = Rect::new(right_x - thru_w, top_y, thru_w, btn_h);
    let phaser_stages_btn = Rect::new(
        thru_zero_btn.origin.x - btn_gap - phaser_w,
        top_y,
        phaser_w,
        btn_h,
    );
    let sync_btn = Rect::new(
        phaser_stages_btn.origin.x - btn_gap - sync_w,
        top_y,
        sync_w,
        btn_h,
    );
    let enable_btn = Rect::new(sync_btn.origin.x - btn_gap - en_w, top_y, en_w, btn_h);

    let row2_y = top_y + btn_h + 6.0;
    let row2_h = 22.0_f32;
    let kind_area_w = (w * 0.56).round();
    let ins_area_w = w - kind_area_w - 8.0;
    let kind_w = (kind_area_w - btn_gap * 3.0) / 4.0;
    let mut kind_btns = [Rect::ZERO; 4];
    for (i, slot) in kind_btns.iter_mut().enumerate() {
        *slot = Rect::new(x + (i as f32) * (kind_w + btn_gap), row2_y, kind_w, row2_h);
    }

    let ins_x0 = x + kind_area_w + 8.0;
    let ins_w = (ins_area_w - btn_gap * 2.0) / 3.0;
    let mut insertion_btns = [Rect::ZERO; 3];
    for (i, slot) in insertion_btns.iter_mut().enumerate() {
        *slot = Rect::new(
            ins_x0 + (i as f32) * (ins_w + btn_gap),
            row2_y,
            ins_w,
            row2_h,
        );
    }

    let row3_y = row2_y + row2_h + 7.0;
    let slider_h = (card_rect.size.y - (row3_y - card_rect.origin.y) - 24.0).clamp(20.0, 28.0);
    let slider_w = (w - 10.0) * 0.5;
    let depth_slider = Rect::new(x, row3_y, slider_w, slider_h);
    let feedback_slider = Rect::new(x + slider_w + 10.0, row3_y, slider_w, slider_h);

    let tele_y = (row3_y + slider_h + 4.0).min(card_rect.origin.y + card_rect.size.y - 18.0);
    let telemetry_rect = Rect::new(x, tele_y, w, 15.0);

    ModStageCardLayout {
        card_rect,
        enable_btn,
        sync_btn,
        phaser_stages_btn,
        thru_zero_btn,
        kind_btns,
        insertion_btns,
        depth_slider,
        feedback_slider,
        telemetry_rect,
    }
}

#[must_use]
pub fn rect_contains(rect: Rect, x: f32, y: f32) -> bool {
    x >= rect.origin.x
        && x <= rect.origin.x + rect.size.x
        && y >= rect.origin.y
        && y <= rect.origin.y + rect.size.y
}

#[must_use]
pub fn normalized_x_in_rect(rect: Rect, x: f32) -> f32 {
    if rect.size.x <= 1.0 {
        return 0.0;
    }
    ((x - rect.origin.x) / rect.size.x).clamp(0.0, 1.0)
}
