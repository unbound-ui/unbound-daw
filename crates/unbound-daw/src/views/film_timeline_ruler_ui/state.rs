use std::collections::BTreeMap;

use unbound_daw_core::film_hitpoint_solver::HitPointImportance;
use unbound_daw_core::film_timecode::{
    ALL_FILM_FRAME_RATES, FilmFrameRate, SmpteTimecode, SubframeMode, apply_frame_offset,
    total_frames_to_tc,
};
use unbound_ui::math::Rect;

use crate::views::studio_theme::ssot::DawThemeId;

pub const FILM_TIMELINE_RULER_MAX_PRIMITIVES: usize = 1350;
pub const MAX_VISIBLE_HITPOINTS: usize = 48;
pub const FRAME_RATE_CHIP_COUNT: usize = 9;
pub const DEFAULT_MIN_VIEW_SPAN_FRAMES: u64 = 24;
pub const MIN_CANVAS_WIDTH: f32 = 640.0;
pub const MIN_CANVAS_HEIGHT: f32 = 280.0;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilmHitPointVm {
    pub id: String,
    pub title: String,
    pub frame_index: u64,
    pub importance: HitPointImportance,
    pub locked: bool,
    pub force_downbeat: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamerCueVm {
    pub label: String,
    pub start_frame: u64,
    pub target_frame: u64,
    pub active: bool,
}

impl StreamerCueVm {
    #[must_use]
    pub fn progress_at_frame(&self, playhead_frame: u64) -> f32 {
        if self.target_frame <= self.start_frame {
            return 1.0;
        }
        if playhead_frame <= self.start_frame {
            return 0.0;
        }
        if playhead_frame >= self.target_frame {
            return 1.0;
        }
        let elapsed = (playhead_frame - self.start_frame) as f64;
        let span = (self.target_frame - self.start_frame) as f64;
        ((elapsed / span) as f32).clamp(0.0, 1.0)
    }

    #[must_use]
    pub fn remaining_frames(&self, playhead_frame: u64) -> u64 {
        self.target_frame.saturating_sub(playhead_frame)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PunchFlashState {
    Idle,
    PreRoll { remaining_frames: u64 },
    Flashing { intensity: f32 },
}

#[derive(Debug, Clone, PartialEq)]
pub struct FilmTimelineRulerState {
    pub theme_id: DawThemeId,
    pub frame_rate: FilmFrameRate,
    pub subframe_mode: SubframeMode,
    pub view_start_frame: u64,
    pub view_end_frame: u64,
    pub playhead_frame: u64,
    pub playhead_subframe: u8,
    pub frame_offset: i64,
    pub ltc_locked: bool,
    pub streamer_enabled: bool,
    pub punch_enabled: bool,
    pub streamer_duration_seconds: f32,
    pub hitpoints: Vec<FilmHitPointVm>,
    pub selected_hitpoint_id: Option<String>,
    pub active_streamer: Option<StreamerCueVm>,
    pub punch_state: PunchFlashState,
    pub countdown_beats: u8,
}

impl FilmTimelineRulerState {
    #[must_use]
    pub fn new(theme_id: DawThemeId) -> Self {
        let frame_rate = FilmFrameRate::Fps29_97Drop;
        let view_start_frame = 107_892;
        let view_end_frame = view_start_frame + 1_800;
        let playhead_frame = view_start_frame + 640;

        let hitpoints = vec![
            FilmHitPointVm {
                id: "hp-01".to_string(),
                title: "片头黑场切入".to_string(),
                frame_index: view_start_frame + 120,
                importance: HitPointImportance::Critical,
                locked: true,
                force_downbeat: true,
            },
            FilmHitPointVm {
                id: "hp-02".to_string(),
                title: "远景推镜起幅".to_string(),
                frame_index: view_start_frame + 340,
                importance: HitPointImportance::Major,
                locked: true,
                force_downbeat: false,
            },
            FilmHitPointVm {
                id: "hp-03".to_string(),
                title: "主角回眸定格".to_string(),
                frame_index: view_start_frame + 560,
                importance: HitPointImportance::Minor,
                locked: false,
                force_downbeat: false,
            },
            FilmHitPointVm {
                id: "hp-04".to_string(),
                title: "大门轰然开启".to_string(),
                frame_index: view_start_frame + 720,
                importance: HitPointImportance::Critical,
                locked: true,
                force_downbeat: true,
            },
            FilmHitPointVm {
                id: "hp-05".to_string(),
                title: "人群转向特写".to_string(),
                frame_index: view_start_frame + 1_020,
                importance: HitPointImportance::Major,
                locked: false,
                force_downbeat: false,
            },
            FilmHitPointVm {
                id: "hp-06".to_string(),
                title: "主标题渐显".to_string(),
                frame_index: view_start_frame + 1_290,
                importance: HitPointImportance::Critical,
                locked: true,
                force_downbeat: true,
            },
            FilmHitPointVm {
                id: "hp-07".to_string(),
                title: "字幕淡出转场".to_string(),
                frame_index: view_start_frame + 1_560,
                importance: HitPointImportance::Minor,
                locked: true,
                force_downbeat: false,
            },
        ];

        Self {
            theme_id,
            frame_rate,
            subframe_mode: SubframeMode::Bit80,
            view_start_frame,
            view_end_frame,
            playhead_frame,
            playhead_subframe: 24,
            frame_offset: 0,
            ltc_locked: true,
            streamer_enabled: true,
            punch_enabled: true,
            streamer_duration_seconds: 3.0,
            hitpoints,
            selected_hitpoint_id: Some("hp-04".to_string()),
            active_streamer: Some(StreamerCueVm {
                label: "大门轰然开启".to_string(),
                start_frame: view_start_frame + 630,
                target_frame: view_start_frame + 720,
                active: true,
            }),
            punch_state: PunchFlashState::PreRoll {
                remaining_frames: 80,
            },
            countdown_beats: 3,
        }
    }

    #[must_use]
    pub fn full_load_demo(theme_id: DawThemeId, frame_rate: FilmFrameRate) -> Self {
        let base = u64::from(frame_rate.nominal_fps()) * 3_600;
        let span = u64::from(frame_rate.nominal_fps()) * 96;
        let view_start_frame = base.min(frame_rate.frames_per_day().saturating_sub(span + 1));
        let view_end_frame = view_start_frame + span;
        let playhead_frame = view_start_frame + (span / 2);

        let mut hitpoints = Vec::with_capacity(MAX_VISIBLE_HITPOINTS);
        let step = (span / (MAX_VISIBLE_HITPOINTS as u64 + 1)).max(1);
        for idx in 0..MAX_VISIBLE_HITPOINTS {
            let importance = match idx % 3 {
                0 => HitPointImportance::Critical,
                1 => HitPointImportance::Major,
                _ => HitPointImportance::Minor,
            };
            let locked = idx % 4 != 3;
            let force_downbeat = idx % 3 == 0;
            hitpoints.push(FilmHitPointVm {
                id: format!("hp-{:02}", idx + 1),
                title: format!("切点 {:02}", idx + 1),
                frame_index: (view_start_frame + step * ((idx as u64) + 1))
                    .min(view_end_frame.saturating_sub(1)),
                importance,
                locked,
                force_downbeat,
            });
        }

        let target_frame = playhead_frame + u64::from(frame_rate.nominal_fps()) * 2;
        Self {
            theme_id,
            frame_rate,
            subframe_mode: SubframeMode::Bit80,
            view_start_frame,
            view_end_frame,
            playhead_frame,
            playhead_subframe: 40,
            frame_offset: 12,
            ltc_locked: true,
            streamer_enabled: true,
            punch_enabled: true,
            streamer_duration_seconds: 2.0,
            hitpoints,
            selected_hitpoint_id: Some("hp-24".to_string()),
            active_streamer: Some(StreamerCueVm {
                label: "切点 24 强拍撞击".to_string(),
                start_frame: playhead_frame.saturating_sub(u64::from(frame_rate.nominal_fps())),
                target_frame,
                active: true,
            }),
            punch_state: PunchFlashState::Flashing { intensity: 0.92 },
            countdown_beats: 1,
        }
    }

    #[must_use]
    pub fn clamped_view_range(&self) -> (u64, u64) {
        let max_frame = self.frame_rate.frames_per_day().saturating_sub(1);
        let start = self.view_start_frame.min(max_frame);
        let min_end = start
            .saturating_add(DEFAULT_MIN_VIEW_SPAN_FRAMES)
            .min(max_frame);
        let end = self.view_end_frame.max(min_end).min(max_frame);
        if end <= start {
            (start.saturating_sub(1), end)
        } else {
            (start, end)
        }
    }

    #[must_use]
    pub fn display_playhead_timecode(&self) -> String {
        let max_frame = self.frame_rate.frames_per_day().saturating_sub(1);
        let clamped_frame = self.playhead_frame.min(max_frame);
        let base_tc = total_frames_to_tc(clamped_frame, self.frame_rate, self.subframe_mode)
            .unwrap_or(SmpteTimecode {
                hours: 0,
                minutes: 0,
                seconds: 0,
                frames: 0,
                subframes: 0,
                rate: self.frame_rate,
                subframe_mode: self.subframe_mode,
            });
        let offset_tc = apply_frame_offset(base_tc, self.frame_offset).unwrap_or(base_tc);
        let max_sf = self.subframe_mode.subframes_per_frame().saturating_sub(1);
        let sf = self.playhead_subframe.min(max_sf);
        let with_sf = SmpteTimecode {
            subframes: sf,
            ..offset_tc
        };
        with_sf.format_with_subframes()
    }

    #[must_use]
    pub fn visible_hitpoints_sorted(&self) -> Vec<&FilmHitPointVm> {
        let (start, end) = self.clamped_view_range();
        let mut ordered: BTreeMap<(u64, &str), &FilmHitPointVm> = BTreeMap::new();
        for hp in &self.hitpoints {
            if hp.frame_index >= start && hp.frame_index <= end {
                ordered.insert((hp.frame_index, hp.id.as_str()), hp);
            }
        }
        ordered.into_values().take(MAX_VISIBLE_HITPOINTS).collect()
    }

    pub fn apply_action(&mut self, action: FilmTimelineRulerAction) {
        match action {
            FilmTimelineRulerAction::SelectFrameRate(rate) => {
                self.frame_rate = rate;
                let max_frame = rate.frames_per_day().saturating_sub(1);
                self.view_start_frame = self.view_start_frame.min(max_frame.saturating_sub(1));
                self.view_end_frame = self
                    .view_end_frame
                    .max(
                        self.view_start_frame
                            .saturating_add(DEFAULT_MIN_VIEW_SPAN_FRAMES),
                    )
                    .min(max_frame);
                self.playhead_frame = self
                    .playhead_frame
                    .clamp(self.view_start_frame, self.view_end_frame);
            }
            FilmTimelineRulerAction::CycleFrameRate => {
                let current_idx = ALL_FILM_FRAME_RATES
                    .iter()
                    .position(|&r| r == self.frame_rate)
                    .unwrap_or(0);
                let next_rate =
                    ALL_FILM_FRAME_RATES[(current_idx + 1) % ALL_FILM_FRAME_RATES.len()];
                self.apply_action(FilmTimelineRulerAction::SelectFrameRate(next_rate));
            }
            FilmTimelineRulerAction::ToggleSubframeMode => {
                self.subframe_mode = match self.subframe_mode {
                    SubframeMode::Bit80 => SubframeMode::Hundred,
                    SubframeMode::Hundred => SubframeMode::Bit80,
                };
                let max_sf = self.subframe_mode.subframes_per_frame().saturating_sub(1);
                self.playhead_subframe = self.playhead_subframe.min(max_sf);
            }
            FilmTimelineRulerAction::AdjustFrameOffset(delta) => {
                self.frame_offset = self
                    .frame_offset
                    .saturating_add(delta)
                    .clamp(-99_999, 99_999);
            }
            FilmTimelineRulerAction::SeekPlayheadFrame(frame) => {
                let (start, end) = self.clamped_view_range();
                self.playhead_frame = frame.clamp(start, end);
                if let Some(cue) = &self.active_streamer {
                    let rem = cue.remaining_frames(self.playhead_frame);
                    if rem == 0 {
                        self.punch_state = PunchFlashState::Flashing { intensity: 1.0 };
                        self.countdown_beats = 0;
                    } else if self.playhead_frame >= cue.start_frame {
                        self.punch_state = PunchFlashState::PreRoll {
                            remaining_frames: rem,
                        };
                        let fps = u64::from(self.frame_rate.nominal_fps()).max(1);
                        self.countdown_beats = ((rem / fps) + 1).min(4) as u8;
                    } else {
                        self.punch_state = PunchFlashState::Idle;
                    }
                }
            }
            FilmTimelineRulerAction::SelectHitPoint(id) => {
                if self.hitpoints.iter().any(|hp| hp.id == id) {
                    self.selected_hitpoint_id = Some(id);
                }
            }
            FilmTimelineRulerAction::ToggleHitPointLock(id) => {
                if let Some(hp) = self.hitpoints.iter_mut().find(|hp| hp.id == id) {
                    hp.locked = !hp.locked;
                }
            }
            FilmTimelineRulerAction::ToggleHitPointDownbeat(id) => {
                if let Some(hp) = self.hitpoints.iter_mut().find(|hp| hp.id == id) {
                    hp.force_downbeat = !hp.force_downbeat;
                }
            }
            FilmTimelineRulerAction::DragHitPointFrame { id, frame_index } => {
                let (start, end) = self.clamped_view_range();
                if let Some(hp) = self.hitpoints.iter_mut().find(|hp| hp.id == id)
                    && !hp.locked
                {
                    hp.frame_index = frame_index.clamp(start, end);
                }
            }
            FilmTimelineRulerAction::AddHitPointAtPlayhead => {
                if self.hitpoints.len() < MAX_VISIBLE_HITPOINTS {
                    let next_num = self.hitpoints.len() + 1;
                    let id = format!("hp-new-{next_num:02}");
                    self.hitpoints.push(FilmHitPointVm {
                        id: id.clone(),
                        title: format!("新建切点 {next_num:02}"),
                        frame_index: self.playhead_frame,
                        importance: HitPointImportance::Major,
                        locked: false,
                        force_downbeat: false,
                    });
                    self.selected_hitpoint_id = Some(id);
                }
            }
            FilmTimelineRulerAction::ToggleStreamer(enabled) => {
                self.streamer_enabled = enabled;
            }
            FilmTimelineRulerAction::TogglePunch(enabled) => {
                self.punch_enabled = enabled;
            }
            FilmTimelineRulerAction::ToggleLtcLock(locked) => {
                self.ltc_locked = locked;
            }
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FilmTimelineRulerAction {
    SelectFrameRate(FilmFrameRate),
    CycleFrameRate,
    ToggleSubframeMode,
    AdjustFrameOffset(i64),
    SeekPlayheadFrame(u64),
    SelectHitPoint(String),
    ToggleHitPointLock(String),
    ToggleHitPointDownbeat(String),
    DragHitPointFrame { id: String, frame_index: u64 },
    AddHitPointAtPlayhead,
    ToggleStreamer(bool),
    TogglePunch(bool),
    ToggleLtcLock(bool),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FilmTimelineRenderStats {
    pub total_primitives: usize,
    pub ruler_primitives: usize,
    pub hitpoint_primitives: usize,
    pub streamer_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilmTimelineLayoutMetrics {
    pub width: f32,
    pub height: f32,
    pub header_width: f32,
    pub timeline_x: f32,
    pub timeline_w: f32,
    pub top_bar_rect: Rect,
    pub lcd_rect: Rect,
    pub offset_dec_btn: Rect,
    pub offset_badge_rect: Rect,
    pub offset_inc_btn: Rect,
    pub subframe_btn: Rect,
    pub ltc_btn: Rect,
    pub add_hitpoint_btn: Rect,
    pub rate_strip_rect: Rect,
    pub rate_chip_rects: [Rect; FRAME_RATE_CHIP_COUNT],
    pub ruler_rect: Rect,
    pub hitpoint_lane_rect: Rect,
    pub hitpoint_timeline_rect: Rect,
    pub streamer_bar_rect: Rect,
    pub streamer_toggle_btn: Rect,
    pub punch_toggle_btn: Rect,
    pub streamer_track_rect: Rect,
    pub punch_lamp_rect: Rect,
}

impl FilmTimelineLayoutMetrics {
    #[must_use]
    pub fn compute(width_px: f32, height_px: f32) -> Self {
        let width = sanitize_finite(width_px, 1280.0).max(MIN_CANVAS_WIDTH);
        let height = sanitize_finite(height_px, 420.0).max(MIN_CANVAS_HEIGHT);
        let pad = 12.0;
        let inner_w = (width - pad * 2.0).max(320.0);
        let header_width = (inner_w * 0.165).clamp(168.0, 210.0);
        let timeline_x = pad + header_width + 8.0;
        let timeline_w = (width - pad - timeline_x).max(200.0);

        let top_bar_h = 40.0;
        let top_bar_rect = Rect::new(pad, pad, inner_w, top_bar_h);

        let lcd_w = 166.0;
        let lcd_x = pad + header_width + 8.0;
        let lcd_rect = Rect::new(lcd_x, pad + 6.0, lcd_w, 28.0);

        let offset_dec_btn = Rect::new(lcd_x + lcd_w + 10.0, pad + 8.0, 44.0, 24.0);
        let offset_badge_rect = Rect::new(
            offset_dec_btn.origin.x + offset_dec_btn.size.x + 4.0,
            pad + 8.0,
            104.0,
            24.0,
        );
        let offset_inc_btn = Rect::new(
            offset_badge_rect.origin.x + offset_badge_rect.size.x + 4.0,
            pad + 8.0,
            44.0,
            24.0,
        );

        let add_w = 82.0;
        let add_hitpoint_btn = Rect::new(width - pad - add_w - 6.0, pad + 8.0, add_w, 24.0);
        let ltc_w = 78.0;
        let ltc_btn = Rect::new(
            add_hitpoint_btn.origin.x - ltc_w - 6.0,
            pad + 8.0,
            ltc_w,
            24.0,
        );
        let subframe_w = 74.0;
        let subframe_btn = Rect::new(
            ltc_btn.origin.x - subframe_w - 6.0,
            pad + 8.0,
            subframe_w,
            24.0,
        );

        let rate_strip_y = top_bar_rect.origin.y + top_bar_rect.size.y + 6.0;
        let rate_strip_h = 30.0;
        let rate_strip_rect = Rect::new(pad, rate_strip_y, inner_w, rate_strip_h);

        let chip_gap = 6.0;
        let total_chip_gap = chip_gap * ((FRAME_RATE_CHIP_COUNT - 1) as f32);
        let chip_w = ((timeline_w - total_chip_gap) / (FRAME_RATE_CHIP_COUNT as f32)).max(44.0);
        let mut rate_chip_rects = [Rect::new(0.0, 0.0, 0.0, 0.0); FRAME_RATE_CHIP_COUNT];
        for (idx, slot) in rate_chip_rects.iter_mut().enumerate() {
            let x = timeline_x + (idx as f32) * (chip_w + chip_gap);
            *slot = Rect::new(x, rate_strip_y + 4.0, chip_w, 22.0);
        }

        let ruler_y = rate_strip_y + rate_strip_h + 6.0;
        let ruler_h = 46.0;
        let ruler_rect = Rect::new(pad, ruler_y, inner_w, ruler_h);

        let streamer_h = 68.0;
        let streamer_y = height - pad - streamer_h;
        let streamer_bar_rect = Rect::new(pad, streamer_y, inner_w, streamer_h);

        let hitpoint_y = ruler_y + ruler_h + 6.0;
        let hitpoint_h = (streamer_y - hitpoint_y - 6.0).max(76.0);
        let hitpoint_lane_rect = Rect::new(pad, hitpoint_y, inner_w, hitpoint_h);
        let hitpoint_timeline_rect = Rect::new(timeline_x, hitpoint_y, timeline_w, hitpoint_h);

        let streamer_toggle_btn = Rect::new(pad + 10.0, streamer_y + 34.0, 72.0, 24.0);
        let punch_toggle_btn = Rect::new(
            streamer_toggle_btn.origin.x + streamer_toggle_btn.size.x + 6.0,
            streamer_y + 34.0,
            72.0,
            24.0,
        );

        let punch_area_w = 186.0;
        let punch_lamp_rect = Rect::new(
            width - pad - punch_area_w - 8.0,
            streamer_y + 8.0,
            punch_area_w,
            streamer_h - 16.0,
        );
        let streamer_track_w = (punch_lamp_rect.origin.x - timeline_x - 14.0).max(120.0);
        let streamer_track_rect = Rect::new(timeline_x, streamer_y + 28.0, streamer_track_w, 24.0);

        Self {
            width,
            height,
            header_width,
            timeline_x,
            timeline_w,
            top_bar_rect,
            lcd_rect,
            offset_dec_btn,
            offset_badge_rect,
            offset_inc_btn,
            subframe_btn,
            ltc_btn,
            add_hitpoint_btn,
            rate_strip_rect,
            rate_chip_rects,
            ruler_rect,
            hitpoint_lane_rect,
            hitpoint_timeline_rect,
            streamer_bar_rect,
            streamer_toggle_btn,
            punch_toggle_btn,
            streamer_track_rect,
            punch_lamp_rect,
        }
    }

    #[must_use]
    pub fn frame_to_x(&self, state: &FilmTimelineRulerState, frame: u64) -> f32 {
        let (start, end) = state.clamped_view_range();
        let span = end.saturating_sub(start).max(1) as f64;
        let clamped = frame.clamp(start, end);
        let frac = ((clamped - start) as f64 / span) as f32;
        self.timeline_x + frac.clamp(0.0, 1.0) * self.timeline_w
    }

    #[must_use]
    pub fn x_to_frame(&self, state: &FilmTimelineRulerState, x: f32) -> u64 {
        let (start, end) = state.clamped_view_range();
        let span = end.saturating_sub(start).max(1) as f64;
        let frac = ((sanitize_finite(x, self.timeline_x) - self.timeline_x)
            / self.timeline_w.max(1.0))
        .clamp(0.0, 1.0);
        start.saturating_add((f64::from(frac) * span).round() as u64)
    }
}

#[must_use]
pub fn sanitize_finite(value: f32, fallback: f32) -> f32 {
    if value.is_finite() { value } else { fallback }
}
