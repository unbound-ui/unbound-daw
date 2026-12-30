use unbound_ui::math::{Rect, Vec2};

use crate::views::studio_theme::ssot::DawThemeId;

pub const FM_CONSOLE_MAX_PRIMITIVES: usize = 1050;
pub const FM_CONSOLE_MSEG_CHANNELS: usize = 8;
pub const FM_CONSOLE_MSEG_MAX_POINTS: usize = 32;
pub const FM_CONSOLE_PRESET_COUNT: usize = 32;
pub const FM_CONSOLE_PRESET_CATEGORIES: usize = 8;
pub const FM_CONSOLE_WAVEFORM_COUNT: usize = 8;
pub const FM_CONSOLE_MSEG_MAX_TIME_SEC: f32 = 4.0;
pub const FM_CONSOLE_RATIO_MIN: f32 = 0.25;
pub const FM_CONSOLE_RATIO_MAX: f32 = 16.0;
pub const FM_CONSOLE_DETUNE_LIMIT_CENTS: f32 = 100.0;
pub const FM_CONSOLE_FEEDBACK_LIMIT: f32 = 4.0;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsoleLoopMode {
    OneShot,
    SustainLoop,
    FreeLoop,
}

impl ConsoleLoopMode {
    pub const ALL: [Self; 3] = [Self::OneShot, Self::SustainLoop, Self::FreeLoop];

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::OneShot => Self::SustainLoop,
            Self::SustainLoop => Self::FreeLoop,
            Self::FreeLoop => Self::OneShot,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsoleModMode {
    PhaseMod,
    ThruZeroLinearFm,
    RingMod,
}

impl ConsoleModMode {
    pub const ALL: [Self; 3] = [Self::PhaseMod, Self::ThruZeroLinearFm, Self::RingMod];
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ConsoleOversample {
    X1,
    X2,
    X4,
}

impl ConsoleOversample {
    pub const ALL: [Self; 3] = [Self::X1, Self::X2, Self::X4];
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConsoleMsegPoint {
    pub time_sec: f32,
    pub level: f32,
    pub tension: f32,
}

impl Default for ConsoleMsegPoint {
    fn default() -> Self {
        Self {
            time_sec: 0.0,
            level: 0.0,
            tension: 0.0,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct ConsoleMsegViewState {
    pub enabled: bool,
    pub loop_mode: ConsoleLoopMode,
    pub tempo_sync: bool,
    pub point_count: u8,
    pub loop_start_idx: u8,
    pub loop_end_idx: u8,
    pub release_idx: u8,
    pub depth: f32,
    pub points: [ConsoleMsegPoint; FM_CONSOLE_MSEG_MAX_POINTS],
}

impl ConsoleMsegViewState {
    #[must_use]
    pub fn default_channel(channel_index: usize) -> Self {
        let mut points = [ConsoleMsegPoint::default(); FM_CONSOLE_MSEG_MAX_POINTS];
        let phase = (channel_index as f32) * 0.06;
        points[0] = ConsoleMsegPoint {
            time_sec: 0.0,
            level: 0.0,
            tension: 0.25,
        };
        points[1] = ConsoleMsegPoint {
            time_sec: 0.35 + phase,
            level: 0.96,
            tension: -0.30,
        };
        points[2] = ConsoleMsegPoint {
            time_sec: 1.15 + phase,
            level: 0.62,
            tension: 0.20,
        };
        points[3] = ConsoleMsegPoint {
            time_sec: 2.35,
            level: 0.74,
            tension: -0.25,
        };
        points[4] = ConsoleMsegPoint {
            time_sec: 3.20,
            level: 0.45,
            tension: -0.40,
        };
        points[5] = ConsoleMsegPoint {
            time_sec: FM_CONSOLE_MSEG_MAX_TIME_SEC,
            level: 0.0,
            tension: 0.0,
        };
        Self {
            enabled: true,
            loop_mode: ConsoleLoopMode::SustainLoop,
            tempo_sync: channel_index.is_multiple_of(2),
            point_count: 6,
            loop_start_idx: 1,
            loop_end_idx: 4,
            release_idx: 4,
            depth: 0.85,
            points,
        }
    }

    #[must_use]
    pub fn full_load_32_points() -> Self {
        let mut points = [ConsoleMsegPoint::default(); FM_CONSOLE_MSEG_MAX_POINTS];
        let last = (FM_CONSOLE_MSEG_MAX_POINTS - 1) as f32;
        for (idx, pt) in points.iter_mut().enumerate() {
            let t_norm = (idx as f32) / last;
            let time_sec = t_norm * FM_CONSOLE_MSEG_MAX_TIME_SEC;
            let level = if idx == 0 || idx == FM_CONSOLE_MSEG_MAX_POINTS - 1 {
                0.0
            } else if idx <= 3 {
                0.35 + 0.21 * (idx as f32)
            } else if idx >= 26 {
                let tail = ((FM_CONSOLE_MSEG_MAX_POINTS - 1 - idx) as f32) / 6.0;
                (tail * 0.55).clamp(0.05, 0.85)
            } else {
                let wave = ((idx as f32) * 0.65).sin() * 0.24 + ((idx as f32) * 0.28).cos() * 0.14;
                (0.58 + wave).clamp(0.14, 0.96)
            };
            let tension = if idx % 3 == 0 {
                0.35
            } else if idx % 3 == 1 {
                -0.30
            } else {
                0.12
            };
            *pt = ConsoleMsegPoint {
                time_sec,
                level,
                tension,
            };
        }
        Self {
            enabled: true,
            loop_mode: ConsoleLoopMode::SustainLoop,
            tempo_sync: true,
            point_count: FM_CONSOLE_MSEG_MAX_POINTS as u8,
            loop_start_idx: 4,
            loop_end_idx: 24,
            release_idx: 25,
            depth: 0.92,
            points,
        }
    }

    #[must_use]
    pub fn clamped_point_count(&self) -> usize {
        (self.point_count as usize).clamp(2, FM_CONSOLE_MSEG_MAX_POINTS)
    }

    #[must_use]
    pub fn max_time_sec(&self) -> f32 {
        let count = self.clamped_point_count();
        let last_time = self.points[count - 1].time_sec;
        if last_time.is_finite() && last_time > 0.25 {
            last_time.max(FM_CONSOLE_MSEG_MAX_TIME_SEC)
        } else {
            FM_CONSOLE_MSEG_MAX_TIME_SEC
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct ConsoleOperatorInspectorState {
    pub operator_index: u8,
    pub enabled: bool,
    pub waveform_index: u8,
    pub mod_mode: ConsoleModMode,
    pub fixed_freq_mode: bool,
    pub ratio: f32,
    pub fixed_hz: f32,
    pub detune_cents: f32,
    pub self_feedback: f32,
    pub feedback_damping: f32,
    pub velocity_sensitivity: f32,
    pub key_tracking: f32,
}

impl Default for ConsoleOperatorInspectorState {
    fn default() -> Self {
        Self {
            operator_index: 0,
            enabled: true,
            waveform_index: 0,
            mod_mode: ConsoleModMode::ThruZeroLinearFm,
            fixed_freq_mode: false,
            ratio: 2.0,
            fixed_hz: 440.0,
            detune_cents: 6.5,
            self_feedback: 1.35,
            feedback_damping: 0.42,
            velocity_sensitivity: 0.78,
            key_tracking: 0.64,
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct FmMsegOperatorConsoleState {
    pub theme_id: DawThemeId,
    pub active_mseg_channel: u8,
    pub selected_mseg_point: Option<u8>,
    pub mseg_channels: [ConsoleMsegViewState; FM_CONSOLE_MSEG_CHANNELS],
    pub operator: ConsoleOperatorInspectorState,
    pub preset_category_index: u8,
    pub preset_index: u8,
    pub morph_position: f32,
    pub oversample: ConsoleOversample,
}

impl FmMsegOperatorConsoleState {
    #[must_use]
    pub fn full_load_showcase(theme_id: DawThemeId) -> Self {
        let mut channels = core::array::from_fn(ConsoleMsegViewState::default_channel);
        channels[0] = ConsoleMsegViewState::full_load_32_points();
        Self {
            theme_id,
            active_mseg_channel: 0,
            selected_mseg_point: Some(12),
            mseg_channels: channels,
            operator: ConsoleOperatorInspectorState::default(),
            preset_category_index: 1,
            preset_index: 4,
            morph_position: 0.62,
            oversample: ConsoleOversample::X4,
        }
    }

    #[must_use]
    pub fn active_channel(&self) -> &ConsoleMsegViewState {
        let idx = (self.active_mseg_channel as usize) % FM_CONSOLE_MSEG_CHANNELS;
        &self.mseg_channels[idx]
    }

    pub fn active_channel_mut(&mut self) -> &mut ConsoleMsegViewState {
        let idx = (self.active_mseg_channel as usize) % FM_CONSOLE_MSEG_CHANNELS;
        &mut self.mseg_channels[idx]
    }
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum FmConsoleIntent {
    SelectMsegChannel(u8),
    SelectMsegPoint(Option<u8>),
    MoveMsegPoint {
        index: u8,
        time_sec: f32,
        level: f32,
    },
    SetMsegTension {
        index: u8,
        tension: f32,
    },
    AddMsegPoint {
        time_sec: f32,
        level: f32,
    },
    RemoveMsegPoint(u8),
    CycleMsegLoopMode,
    ToggleMsegTempoSync,
    CycleOperatorWaveform,
    SetOperatorModMode(ConsoleModMode),
    ToggleOperatorFreqMode,
    SetOperatorRatio(f32),
    SetOperatorDetuneCents(f32),
    SetOperatorFeedback(f32),
    SetOperatorFeedbackDamping(f32),
    SelectPresetCategory(u8),
    StepPreset(i8),
    SetMorphPosition(f32),
    SetOversample(ConsoleOversample),
}

pub fn apply_fm_console_intent(state: &mut FmMsegOperatorConsoleState, intent: FmConsoleIntent) {
    match intent {
        FmConsoleIntent::SelectMsegChannel(ch) => {
            state.active_mseg_channel = ch % (FM_CONSOLE_MSEG_CHANNELS as u8);
            let max_idx = state
                .active_channel()
                .clamped_point_count()
                .saturating_sub(1) as u8;
            if let Some(sel) = state.selected_mseg_point
                && sel > max_idx
            {
                state.selected_mseg_point = Some(max_idx);
            }
        }
        FmConsoleIntent::SelectMsegPoint(pt) => {
            let count = state.active_channel().clamped_point_count() as u8;
            state.selected_mseg_point = pt.filter(|idx| *idx < count);
        }
        FmConsoleIntent::MoveMsegPoint {
            index,
            time_sec,
            level,
        } => {
            let channel = state.active_channel_mut();
            let count = channel.clamped_point_count();
            let idx = index as usize;
            if idx < count {
                let min_t = if idx == 0 {
                    0.0
                } else {
                    channel.points[idx - 1].time_sec + 0.01
                };
                let max_t = if idx + 1 >= count {
                    FM_CONSOLE_MSEG_MAX_TIME_SEC
                } else {
                    (channel.points[idx + 1].time_sec - 0.01).max(min_t)
                };
                let safe_t = if time_sec.is_finite() {
                    time_sec.clamp(min_t, max_t)
                } else {
                    channel.points[idx].time_sec
                };
                let safe_lvl = if level.is_finite() {
                    level.clamp(0.0, 1.0)
                } else {
                    channel.points[idx].level
                };
                channel.points[idx].time_sec = safe_t;
                channel.points[idx].level = safe_lvl;
                state.selected_mseg_point = Some(index);
            }
        }
        FmConsoleIntent::SetMsegTension { index, tension } => {
            let channel = state.active_channel_mut();
            let count = channel.clamped_point_count();
            let idx = index as usize;
            if idx + 1 < count && tension.is_finite() {
                channel.points[idx].tension = tension.clamp(-1.0, 1.0);
            }
        }
        FmConsoleIntent::AddMsegPoint { time_sec, level } => {
            let channel = state.active_channel_mut();
            let count = channel.clamped_point_count();
            if count < FM_CONSOLE_MSEG_MAX_POINTS {
                let safe_t = if time_sec.is_finite() {
                    time_sec.clamp(0.01, FM_CONSOLE_MSEG_MAX_TIME_SEC - 0.01)
                } else {
                    FM_CONSOLE_MSEG_MAX_TIME_SEC * 0.5
                };
                let safe_lvl = if level.is_finite() {
                    level.clamp(0.0, 1.0)
                } else {
                    0.5
                };
                let mut insert_at = count;
                for (idx, pt) in channel.points.iter().enumerate().take(count) {
                    if pt.time_sec > safe_t {
                        insert_at = idx;
                        break;
                    }
                }
                for idx in (insert_at..count).rev() {
                    channel.points[idx + 1] = channel.points[idx];
                }
                channel.points[insert_at] = ConsoleMsegPoint {
                    time_sec: safe_t,
                    level: safe_lvl,
                    tension: 0.0,
                };
                channel.point_count = (count + 1) as u8;
                state.selected_mseg_point = Some(insert_at as u8);
            }
        }
        FmConsoleIntent::RemoveMsegPoint(index) => {
            let channel = state.active_channel_mut();
            let count = channel.clamped_point_count();
            let idx = index as usize;
            if count > 2 && idx > 0 && idx + 1 < count {
                for i in idx..(count - 1) {
                    channel.points[i] = channel.points[i + 1];
                }
                channel.point_count = (count - 1) as u8;
                let max_valid = (count - 2) as u8;
                if channel.loop_end_idx > max_valid {
                    channel.loop_end_idx = max_valid;
                }
                if channel.loop_start_idx >= channel.loop_end_idx {
                    channel.loop_start_idx = channel.loop_end_idx.saturating_sub(1);
                }
                if channel.release_idx > max_valid {
                    channel.release_idx = max_valid;
                }
                state.selected_mseg_point = Some((idx.saturating_sub(1)) as u8);
            }
        }
        FmConsoleIntent::CycleMsegLoopMode => {
            let channel = state.active_channel_mut();
            channel.loop_mode = channel.loop_mode.next();
        }
        FmConsoleIntent::ToggleMsegTempoSync => {
            let channel = state.active_channel_mut();
            channel.tempo_sync = !channel.tempo_sync;
        }
        FmConsoleIntent::CycleOperatorWaveform => {
            state.operator.waveform_index =
                (state.operator.waveform_index + 1) % (FM_CONSOLE_WAVEFORM_COUNT as u8);
        }
        FmConsoleIntent::SetOperatorModMode(mode) => {
            state.operator.mod_mode = mode;
        }
        FmConsoleIntent::ToggleOperatorFreqMode => {
            state.operator.fixed_freq_mode = !state.operator.fixed_freq_mode;
        }
        FmConsoleIntent::SetOperatorRatio(ratio) => {
            if ratio.is_finite() {
                state.operator.ratio = ratio.clamp(FM_CONSOLE_RATIO_MIN, FM_CONSOLE_RATIO_MAX);
            }
        }
        FmConsoleIntent::SetOperatorDetuneCents(cents) => {
            if cents.is_finite() {
                state.operator.detune_cents = cents.clamp(
                    -FM_CONSOLE_DETUNE_LIMIT_CENTS,
                    FM_CONSOLE_DETUNE_LIMIT_CENTS,
                );
            }
        }
        FmConsoleIntent::SetOperatorFeedback(fb) => {
            if fb.is_finite() {
                state.operator.self_feedback =
                    fb.clamp(-FM_CONSOLE_FEEDBACK_LIMIT, FM_CONSOLE_FEEDBACK_LIMIT);
            }
        }
        FmConsoleIntent::SetOperatorFeedbackDamping(damp) => {
            if damp.is_finite() {
                state.operator.feedback_damping = damp.clamp(0.0, 1.0);
            }
        }
        FmConsoleIntent::SelectPresetCategory(cat) => {
            let clamped = cat % (FM_CONSOLE_PRESET_CATEGORIES as u8);
            state.preset_category_index = clamped;
            state.preset_index = clamped * 4;
        }
        FmConsoleIntent::StepPreset(delta) => {
            let total = FM_CONSOLE_PRESET_COUNT as i32;
            let next = (i32::from(state.preset_index) + i32::from(delta)).rem_euclid(total) as u8;
            state.preset_index = next;
            state.preset_category_index = next / 4;
        }
        FmConsoleIntent::SetMorphPosition(pos) => {
            if pos.is_finite() {
                state.morph_position = pos.clamp(0.0, 1.0);
            }
        }
        FmConsoleIntent::SetOversample(factor) => {
            state.oversample = factor;
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FmConsoleLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub preset_bar_rect: Rect,
    pub category_pills: [Rect; FM_CONSOLE_PRESET_CATEGORIES],
    pub oversample_pills: [Rect; 3],
    pub preset_prev_btn: Rect,
    pub preset_readout_rect: Rect,
    pub preset_next_btn: Rect,
    pub morph_track_rect: Rect,
    pub mseg_panel_rect: Rect,
    pub mseg_channel_pills: [Rect; FM_CONSOLE_MSEG_CHANNELS],
    pub mseg_loop_btn: Rect,
    pub mseg_sync_btn: Rect,
    pub mseg_add_btn: Rect,
    pub mseg_remove_btn: Rect,
    pub mseg_plot_rect: Rect,
    pub mseg_status_rect: Rect,
    pub operator_panel_rect: Rect,
    pub op_waveform_btn: Rect,
    pub op_mod_mode_pills: [Rect; 3],
    pub op_freq_mode_btn: Rect,
    pub op_ratio_track: Rect,
    pub op_detune_track: Rect,
    pub op_feedback_track: Rect,
    pub op_damping_track: Rect,
    pub op_velocity_track: Rect,
    pub op_key_track: Rect,
    pub op_wave_preview_rect: Rect,
}

impl FmConsoleLayout {
    #[must_use]
    pub fn compute(width: f32, height: f32) -> Self {
        let w = width.max(960.0);
        let h = height.max(660.0);
        let pad = 12.0_f32;
        let gap = 10.0_f32;
        let inner_w = w - pad * 2.0;

        let header_h = 54.0_f32;
        let preset_h = 104.0_f32;
        let header_rect = Rect::new(pad, pad, inner_w, header_h);
        let preset_y = pad + header_h + gap;
        let preset_bar_rect = Rect::new(pad, preset_y, inner_w, preset_h);

        let pb_x = preset_bar_rect.origin.x + 12.0;
        let pb_y = preset_bar_rect.origin.y + 32.0;
        let pb_inner_w = preset_bar_rect.size.x - 24.0;

        let os_total_w = 186.0_f32;
        let os_gap = 6.0_f32;
        let os_btn_w = (os_total_w - os_gap * 2.0) / 3.0;
        let os_start_x = preset_bar_rect.origin.x + preset_bar_rect.size.x - 12.0 - os_total_w;
        let oversample_pills = core::array::from_fn(|idx| {
            Rect::new(
                os_start_x + (idx as f32) * (os_btn_w + os_gap),
                pb_y,
                os_btn_w,
                26.0,
            )
        });

        let cat_avail_w = (os_start_x - pb_x - 16.0).max(400.0);
        let cat_gap = 6.0_f32;
        let cat_w = (cat_avail_w - cat_gap * 7.0) / 8.0;
        let category_pills = core::array::from_fn(|idx| {
            Rect::new(pb_x + (idx as f32) * (cat_w + cat_gap), pb_y, cat_w, 26.0)
        });

        let row2_y = pb_y + 34.0;
        let row2_h = 28.0_f32;
        let step_btn_w = 72.0_f32;
        let preset_prev_btn = Rect::new(pb_x, row2_y, step_btn_w, row2_h);
        let readout_w = (pb_inner_w * 0.36).clamp(240.0, 420.0);
        let preset_readout_rect = Rect::new(pb_x + step_btn_w + 6.0, row2_y, readout_w, row2_h);
        let preset_next_btn = Rect::new(
            preset_readout_rect.origin.x + readout_w + 6.0,
            row2_y,
            step_btn_w,
            row2_h,
        );
        let morph_label_x = preset_next_btn.origin.x + step_btn_w + 18.0;
        let morph_track_x = morph_label_x + 76.0;
        let morph_track_w =
            (preset_bar_rect.origin.x + preset_bar_rect.size.x - 16.0 - 54.0 - morph_track_x)
                .max(120.0);
        let morph_track_rect = Rect::new(morph_track_x, row2_y + 9.0, morph_track_w, 10.0);

        let body_y = preset_y + preset_h + gap;
        let body_h = (h - body_y - pad).max(400.0);
        let mseg_w = (inner_w - gap) * 0.63;
        let op_w = inner_w - gap - mseg_w;

        let mseg_panel_rect = Rect::new(pad, body_y, mseg_w, body_h);
        let operator_panel_rect = Rect::new(pad + mseg_w + gap, body_y, op_w, body_h);

        let mx = mseg_panel_rect.origin.x + 12.0;
        let my = mseg_panel_rect.origin.y;
        let m_inner_w = mseg_panel_rect.size.x - 24.0;

        let ch_y = my + 34.0;
        let ch_gap = 5.0_f32;
        let ch_w = (m_inner_w - ch_gap * 7.0) / 8.0;
        let mseg_channel_pills = core::array::from_fn(|idx| {
            Rect::new(mx + (idx as f32) * (ch_w + ch_gap), ch_y, ch_w, 26.0)
        });

        let ctrl_y = ch_y + 34.0;
        let ctrl_h = 26.0_f32;
        let loop_w = 104.0_f32;
        let sync_w = 114.0_f32;
        let pt_btn_w = 82.0_f32;
        let mseg_loop_btn = Rect::new(mx, ctrl_y, loop_w, ctrl_h);
        let mseg_sync_btn = Rect::new(mx + loop_w + 8.0, ctrl_y, sync_w, ctrl_h);
        let mseg_remove_btn = Rect::new(mx + m_inner_w - pt_btn_w, ctrl_y, pt_btn_w, ctrl_h);
        let mseg_add_btn = Rect::new(
            mseg_remove_btn.origin.x - 8.0 - pt_btn_w,
            ctrl_y,
            pt_btn_w,
            ctrl_h,
        );

        let status_h = 34.0_f32;
        let plot_y = ctrl_y + ctrl_h + 10.0;
        let plot_h =
            (mseg_panel_rect.origin.y + mseg_panel_rect.size.y - 12.0 - status_h - 8.0 - plot_y)
                .max(180.0);
        let mseg_plot_rect = Rect::new(mx + 38.0, plot_y, m_inner_w - 46.0, plot_h);
        let mseg_status_rect = Rect::new(mx, plot_y + plot_h + 8.0, m_inner_w, status_h);

        let ox = operator_panel_rect.origin.x + 12.0;
        let oy = operator_panel_rect.origin.y;
        let o_inner_w = operator_panel_rect.size.x - 24.0;

        let op_waveform_btn = Rect::new(ox, oy + 36.0, o_inner_w, 28.0);

        let mod_y = oy + 72.0;
        let mod_gap = 6.0_f32;
        let mod_w = (o_inner_w - mod_gap * 2.0) / 3.0;
        let op_mod_mode_pills = core::array::from_fn(|idx| {
            Rect::new(ox + (idx as f32) * (mod_w + mod_gap), mod_y, mod_w, 26.0)
        });

        let op_freq_mode_btn = Rect::new(ox, mod_y + 34.0, 116.0, 26.0);

        let slider_start_y = mod_y + 70.0;
        let row_step = if body_h >= 540.0 { 44.0 } else { 38.0 };
        let track_h = 10.0_f32;
        let make_track = |row: usize| {
            Rect::new(
                ox,
                slider_start_y + (row as f32) * row_step + 20.0,
                o_inner_w,
                track_h,
            )
        };
        let op_ratio_track = make_track(0);
        let op_detune_track = make_track(1);
        let op_feedback_track = make_track(2);
        let op_damping_track = make_track(3);
        let op_velocity_track = make_track(4);
        let op_key_track = make_track(5);

        let preview_y = slider_start_y + 6.0 * row_step + 6.0;
        let preview_h =
            (operator_panel_rect.origin.y + operator_panel_rect.size.y - 12.0 - preview_y)
                .max(52.0);
        let op_wave_preview_rect = Rect::new(ox, preview_y, o_inner_w, preview_h);

        Self {
            root_rect: Rect::new(0.0, 0.0, w, h),
            header_rect,
            preset_bar_rect,
            category_pills,
            oversample_pills,
            preset_prev_btn,
            preset_readout_rect,
            preset_next_btn,
            morph_track_rect,
            mseg_panel_rect,
            mseg_channel_pills,
            mseg_loop_btn,
            mseg_sync_btn,
            mseg_add_btn,
            mseg_remove_btn,
            mseg_plot_rect,
            mseg_status_rect,
            operator_panel_rect,
            op_waveform_btn,
            op_mod_mode_pills,
            op_freq_mode_btn,
            op_ratio_track,
            op_detune_track,
            op_feedback_track,
            op_damping_track,
            op_velocity_track,
            op_key_track,
            op_wave_preview_rect,
        }
    }

    #[must_use]
    pub fn rect_contains(rect: Rect, pos: Vec2) -> bool {
        pos.x >= rect.origin.x
            && pos.x <= rect.origin.x + rect.size.x
            && pos.y >= rect.origin.y
            && pos.y <= rect.origin.y + rect.size.y
    }

    #[must_use]
    pub fn expand_rect(rect: Rect, pad_x: f32, pad_y: f32) -> Rect {
        Rect::new(
            rect.origin.x - pad_x,
            rect.origin.y - pad_y,
            rect.size.x + pad_x * 2.0,
            rect.size.y + pad_y * 2.0,
        )
    }

    #[must_use]
    pub fn norm_x(rect: Rect, x: f32) -> f32 {
        if rect.size.x <= 1.0 {
            0.0
        } else {
            ((x - rect.origin.x) / rect.size.x).clamp(0.0, 1.0)
        }
    }
}
