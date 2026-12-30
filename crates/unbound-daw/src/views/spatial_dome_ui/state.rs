use unbound_ui::math::Rect;
use unbound_ui::widgets::Draw2dCommand;

use crate::views::spatial_dome_ui::projection::{
    DomeViewMode, interpolate_azimuth_deg, interpolate_scalar, wrap_azimuth_deg,
};

pub type Draw2dContext = Vec<Draw2dCommand>;
pub type Draw2dRect = Rect;

pub const MAX_SPATIAL_OBJECTS: usize = 32;
pub const SPATIAL_DOME_MAX_PRIMITIVES: usize = 1350;
pub const MAX_DOME_GRID_AND_ANCHORS_PRIMITIVES: usize = 320;
pub const MAX_OBJECTS_AND_DROPS_PRIMITIVES: usize = 580;
pub const MAX_TRAJECTORY_AND_TIMELINE_PRIMITIVES: usize = 340;
pub const DEFAULT_TIMELINE_END_TICK: u64 = 7680;
pub const MAX_KEYFRAMES_PER_OBJECT: usize = 24;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum BedLayoutKind {
    Stereo20,
    Surround51,
    #[default]
    Atmos714,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpeakerAnchor {
    pub label: &'static str,
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub is_lfe: bool,
}

const SPEAKERS_20: [SpeakerAnchor; 2] = [
    SpeakerAnchor {
        label: "L",
        azimuth_deg: 30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "R",
        azimuth_deg: -30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
];

const SPEAKERS_51: [SpeakerAnchor; 6] = [
    SpeakerAnchor {
        label: "L",
        azimuth_deg: 30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "R",
        azimuth_deg: -30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "C",
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "LFE",
        azimuth_deg: 0.0,
        elevation_deg: -35.0,
        is_lfe: true,
    },
    SpeakerAnchor {
        label: "Ls",
        azimuth_deg: 110.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "Rs",
        azimuth_deg: -110.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
];

const SPEAKERS_714: [SpeakerAnchor; 12] = [
    SpeakerAnchor {
        label: "L",
        azimuth_deg: 30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "R",
        azimuth_deg: -30.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "C",
        azimuth_deg: 0.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "LFE",
        azimuth_deg: 0.0,
        elevation_deg: -35.0,
        is_lfe: true,
    },
    SpeakerAnchor {
        label: "Lss",
        azimuth_deg: 90.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "Rss",
        azimuth_deg: -90.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "Lrs",
        azimuth_deg: 135.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "Rrs",
        azimuth_deg: -135.0,
        elevation_deg: 0.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "Ltf",
        azimuth_deg: 45.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "Rtf",
        azimuth_deg: -45.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "Ltr",
        azimuth_deg: 135.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
    SpeakerAnchor {
        label: "Rtr",
        azimuth_deg: -135.0,
        elevation_deg: 45.0,
        is_lfe: false,
    },
];

impl BedLayoutKind {
    pub const ALL: [Self; 3] = [Self::Stereo20, Self::Surround51, Self::Atmos714];

    #[must_use]
    pub const fn speakers(self) -> &'static [SpeakerAnchor] {
        match self {
            Self::Stereo20 => &SPEAKERS_20,
            Self::Surround51 => &SPEAKERS_51,
            Self::Atmos714 => &SPEAKERS_714,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum SpatialNodeKind {
    Bed,
    #[default]
    DynamicObject,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SphericalPosition {
    pub azimuth_deg: f64,
    pub elevation_deg: f64,
    pub distance_m: f64,
}

impl SphericalPosition {
    #[must_use]
    pub fn clamped(azimuth_deg: f64, elevation_deg: f64, distance_m: f64) -> Self {
        let az = wrap_azimuth_deg(azimuth_deg);
        let el = if elevation_deg.is_finite() {
            elevation_deg.clamp(-90.0, 90.0)
        } else {
            0.0
        };
        let dist = if distance_m.is_finite() {
            distance_m.clamp(0.25, 30.0)
        } else {
            1.0
        };
        Self {
            azimuth_deg: az,
            elevation_deg: el,
            distance_m: dist,
        }
    }

    #[must_use]
    pub fn norm_radius(self) -> f64 {
        (self.distance_m / 12.0).clamp(0.18, 0.98)
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum TrajectoryInterpMode {
    Step,
    Linear,
    #[default]
    CatmullRom,
}

impl TrajectoryInterpMode {
    pub const ALL: [Self; 3] = [Self::Step, Self::Linear, Self::CatmullRom];
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TrajectoryKeyframe {
    pub tick: u64,
    pub position: SphericalPosition,
    pub spread: f32,
    pub interp: TrajectoryInterpMode,
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpatialDomeObject {
    pub id: u32,
    pub name: String,
    pub kind: SpatialNodeKind,
    pub position: SphericalPosition,
    pub spread: f32,
    pub color_slot: usize,
    pub muted: bool,
    pub solo: bool,
    pub lfe_send: f32,
    pub trajectory: Vec<TrajectoryKeyframe>,
}

impl SpatialDomeObject {
    #[must_use]
    pub fn sample_at_tick(&self, tick: u64) -> (SphericalPosition, f32) {
        let frames = &self.trajectory;
        if frames.is_empty() {
            return (self.position, self.spread);
        }
        if frames.len() == 1 || tick <= frames[0].tick {
            return (frames[0].position, frames[0].spread);
        }
        let last_idx = frames.len() - 1;
        if tick >= frames[last_idx].tick {
            return (frames[last_idx].position, frames[last_idx].spread);
        }

        let mut seg = 0usize;
        for i in 0..last_idx {
            if tick >= frames[i].tick && tick <= frames[i + 1].tick {
                seg = i;
                break;
            }
        }

        let k1 = frames[seg];
        let k2 = frames[seg + 1];
        let k0 = if seg > 0 { frames[seg - 1] } else { k1 };
        let k3 = if seg + 2 < frames.len() {
            frames[seg + 2]
        } else {
            k2
        };

        let span = k2.tick.saturating_sub(k1.tick).max(1) as f64;
        let t = (tick.saturating_sub(k1.tick) as f64 / span).clamp(0.0, 1.0);
        let mode = k1.interp;

        let az = interpolate_azimuth_deg(
            k0.position.azimuth_deg,
            k1.position.azimuth_deg,
            k2.position.azimuth_deg,
            k3.position.azimuth_deg,
            t,
            mode,
        );
        let el = interpolate_scalar(
            k0.position.elevation_deg,
            k1.position.elevation_deg,
            k2.position.elevation_deg,
            k3.position.elevation_deg,
            t,
            mode,
        );
        let dist = interpolate_scalar(
            k0.position.distance_m,
            k1.position.distance_m,
            k2.position.distance_m,
            k3.position.distance_m,
            t,
            mode,
        );
        let spread = interpolate_scalar(
            f64::from(k0.spread),
            f64::from(k1.spread),
            f64::from(k2.spread),
            f64::from(k3.spread),
            t,
            mode,
        )
        .clamp(0.0, 1.0) as f32;

        (SphericalPosition::clamped(az, el, dist), spread)
    }

    #[must_use]
    pub fn active_interp_mode(&self) -> TrajectoryInterpMode {
        self.trajectory
            .first()
            .map_or(TrajectoryInterpMode::CatmullRom, |kf| kf.interp)
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum SpatialDomeEvent {
    SelectViewMode(DomeViewMode),
    SelectLayout(BedLayoutKind),
    SelectObject(u32),
    DragObjectPosition {
        id: u32,
        azimuth_deg: f64,
        elevation_deg: f64,
    },
    AdjustObjectSpread {
        id: u32,
        spread: f32,
    },
    ToggleObjectMute(u32),
    AddKeyframe {
        object_id: u32,
        tick: u64,
    },
    RemoveKeyframe {
        object_id: u32,
        keyframe_index: usize,
    },
    SetInterpMode {
        object_id: u32,
        mode: TrajectoryInterpMode,
    },
    SeekPlayhead(u64),
    ToggleTrajectoryOverlay(bool),
    ToggleSpeakerAnchors(bool),
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpatialDomeUiState {
    pub view_mode: DomeViewMode,
    pub layout_kind: BedLayoutKind,
    pub selected_object_id: Option<u32>,
    pub hovered_object_id: Option<u32>,
    pub dragging_object_id: Option<u32>,
    pub show_trajectories: bool,
    pub show_speaker_anchors: bool,
    pub playhead_tick: u64,
    pub timeline_end_tick: u64,
    pub objects: Vec<SpatialDomeObject>,
}

impl Default for SpatialDomeUiState {
    fn default() -> Self {
        Self::default_demo()
    }
}

impl SpatialDomeUiState {
    #[must_use]
    pub fn selected_object(&self) -> Option<&SpatialDomeObject> {
        let id = self.selected_object_id?;
        self.objects.iter().find(|obj| obj.id == id)
    }

    #[must_use]
    pub fn default_demo() -> Self {
        let objects = vec![
            make_demo_object(
                1,
                "主唱",
                SpatialNodeKind::DynamicObject,
                0.0,
                12.0,
                6.5,
                0.24,
                0,
                vec![
                    kf(0, 18.0, 8.0, 6.0, 0.20, TrajectoryInterpMode::CatmullRom),
                    kf(2400, 0.0, 18.0, 6.8, 0.28, TrajectoryInterpMode::CatmullRom),
                    kf(
                        4800,
                        -22.0,
                        12.0,
                        6.2,
                        0.24,
                        TrajectoryInterpMode::CatmullRom,
                    ),
                    kf(
                        7680,
                        12.0,
                        10.0,
                        6.0,
                        0.20,
                        TrajectoryInterpMode::CatmullRom,
                    ),
                ],
            ),
            make_demo_object(
                2,
                "弦乐群",
                SpatialNodeKind::Bed,
                42.0,
                22.0,
                9.2,
                0.55,
                3,
                vec![
                    kf(0, 35.0, 18.0, 9.0, 0.50, TrajectoryInterpMode::Linear),
                    kf(3840, 75.0, 30.0, 9.6, 0.62, TrajectoryInterpMode::Linear),
                    kf(7680, 42.0, 22.0, 9.2, 0.55, TrajectoryInterpMode::Linear),
                ],
            ),
            make_demo_object(
                3,
                "飞越音效",
                SpatialNodeKind::DynamicObject,
                -155.0,
                42.0,
                10.4,
                0.32,
                5,
                vec![
                    kf(
                        0,
                        -155.0,
                        38.0,
                        10.5,
                        0.25,
                        TrajectoryInterpMode::CatmullRom,
                    ),
                    kf(
                        2560,
                        168.0,
                        56.0,
                        9.8,
                        0.38,
                        TrajectoryInterpMode::CatmullRom,
                    ),
                    kf(
                        5120,
                        92.0,
                        48.0,
                        9.2,
                        0.35,
                        TrajectoryInterpMode::CatmullRom,
                    ),
                    kf(
                        7680,
                        -42.0,
                        24.0,
                        10.2,
                        0.28,
                        TrajectoryInterpMode::CatmullRom,
                    ),
                ],
            ),
            make_demo_object(
                4,
                "低音铺底",
                SpatialNodeKind::Bed,
                -110.0,
                0.0,
                8.5,
                0.62,
                7,
                vec![
                    kf(0, -110.0, 0.0, 8.5, 0.62, TrajectoryInterpMode::Step),
                    kf(7680, -110.0, 0.0, 8.5, 0.62, TrajectoryInterpMode::Step),
                ],
            ),
            make_demo_object(
                5,
                "雨声环境",
                SpatialNodeKind::DynamicObject,
                88.0,
                58.0,
                10.8,
                0.72,
                9,
                vec![
                    kf(0, 88.0, 58.0, 10.8, 0.72, TrajectoryInterpMode::CatmullRom),
                    kf(
                        3840,
                        -76.0,
                        64.0,
                        10.6,
                        0.68,
                        TrajectoryInterpMode::CatmullRom,
                    ),
                    kf(
                        7680,
                        88.0,
                        58.0,
                        10.8,
                        0.72,
                        TrajectoryInterpMode::CatmullRom,
                    ),
                ],
            ),
            make_demo_object(
                6,
                "打击点缀",
                SpatialNodeKind::DynamicObject,
                -48.0,
                16.0,
                7.6,
                0.18,
                1,
                vec![
                    kf(0, -48.0, 16.0, 7.6, 0.18, TrajectoryInterpMode::Linear),
                    kf(3840, 52.0, 20.0, 7.8, 0.22, TrajectoryInterpMode::Linear),
                    kf(7680, -48.0, 16.0, 7.6, 0.18, TrajectoryInterpMode::Linear),
                ],
            ),
        ];

        Self {
            view_mode: DomeViewMode::Isometric,
            layout_kind: BedLayoutKind::Atmos714,
            selected_object_id: Some(1),
            hovered_object_id: None,
            dragging_object_id: None,
            show_trajectories: true,
            show_speaker_anchors: true,
            playhead_tick: 2400,
            timeline_end_tick: DEFAULT_TIMELINE_END_TICK,
            objects,
        }
    }

    #[must_use]
    pub fn full_load_demo() -> Self {
        let mut objects = Vec::with_capacity(MAX_SPATIAL_OBJECTS);
        for idx in 0..MAX_SPATIAL_OBJECTS {
            let id = (idx + 1) as u32;
            let ring = (idx % 4) as f64;
            let az = wrap_azimuth_deg((idx as f64) * 28.5 - 160.0);
            let el = 6.0 + ring * 18.0;
            let dist = 5.2 + ring * 1.9;
            let spread = (0.14 + (ring as f32) * 0.16).clamp(0.1, 0.85);
            let kind = if idx < 4 {
                SpatialNodeKind::Bed
            } else {
                SpatialNodeKind::DynamicObject
            };
            let az2 = wrap_azimuth_deg(az + 64.0);
            let az3 = wrap_azimuth_deg(az + 132.0);
            let mode = match idx % 3 {
                0 => TrajectoryInterpMode::CatmullRom,
                1 => TrajectoryInterpMode::Linear,
                _ => TrajectoryInterpMode::Step,
            };
            objects.push(make_demo_object(
                id,
                &format!("对象 {id:02}"),
                kind,
                az,
                el,
                dist,
                spread,
                idx % 12,
                vec![
                    kf(0, az, el, dist, spread, mode),
                    kf(2560, az2, (el + 14.0).min(85.0), dist, spread, mode),
                    kf(5120, az3, (el - 8.0).max(-15.0), dist, spread, mode),
                    kf(7680, az, el, dist, spread, mode),
                ],
            ));
        }

        Self {
            view_mode: DomeViewMode::Isometric,
            layout_kind: BedLayoutKind::Atmos714,
            selected_object_id: Some(1),
            hovered_object_id: None,
            dragging_object_id: None,
            show_trajectories: true,
            show_speaker_anchors: true,
            playhead_tick: 2560,
            timeline_end_tick: DEFAULT_TIMELINE_END_TICK,
            objects,
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn make_demo_object(
    id: u32,
    name: &str,
    kind: SpatialNodeKind,
    azimuth_deg: f64,
    elevation_deg: f64,
    distance_m: f64,
    spread: f32,
    color_slot: usize,
    trajectory: Vec<TrajectoryKeyframe>,
) -> SpatialDomeObject {
    SpatialDomeObject {
        id,
        name: name.to_string(),
        kind,
        position: SphericalPosition::clamped(azimuth_deg, elevation_deg, distance_m),
        spread: spread.clamp(0.0, 1.0),
        color_slot,
        muted: false,
        solo: false,
        lfe_send: 0.0,
        trajectory,
    }
}

fn kf(
    tick: u64,
    azimuth_deg: f64,
    elevation_deg: f64,
    distance_m: f64,
    spread: f32,
    interp: TrajectoryInterpMode,
) -> TrajectoryKeyframe {
    TrajectoryKeyframe {
        tick,
        position: SphericalPosition::clamped(azimuth_deg, elevation_deg, distance_m),
        spread: spread.clamp(0.0, 1.0),
        interp,
    }
}

pub fn apply_dome_event(state: &mut SpatialDomeUiState, event: &SpatialDomeEvent) {
    match event {
        SpatialDomeEvent::SelectViewMode(mode) => {
            state.view_mode = *mode;
        }
        SpatialDomeEvent::SelectLayout(layout) => {
            state.layout_kind = *layout;
        }
        SpatialDomeEvent::SelectObject(id) => {
            if state.objects.iter().any(|obj| obj.id == *id) {
                state.selected_object_id = Some(*id);
            }
        }
        SpatialDomeEvent::DragObjectPosition {
            id,
            azimuth_deg,
            elevation_deg,
        } => {
            if let Some(obj) = state.objects.iter_mut().find(|o| o.id == *id) {
                obj.position = SphericalPosition::clamped(
                    *azimuth_deg,
                    *elevation_deg,
                    obj.position.distance_m,
                );
                state.selected_object_id = Some(*id);
            }
        }
        SpatialDomeEvent::AdjustObjectSpread { id, spread } => {
            if let Some(obj) = state.objects.iter_mut().find(|o| o.id == *id)
                && spread.is_finite()
            {
                obj.spread = spread.clamp(0.0, 1.0);
            }
        }
        SpatialDomeEvent::ToggleObjectMute(id) => {
            if let Some(obj) = state.objects.iter_mut().find(|o| o.id == *id) {
                obj.muted = !obj.muted;
            }
        }
        SpatialDomeEvent::AddKeyframe { object_id, tick } => {
            if let Some(obj) = state.objects.iter_mut().find(|o| o.id == *object_id) {
                if obj.trajectory.len() >= MAX_KEYFRAMES_PER_OBJECT {
                    return;
                }
                let clamped_tick = (*tick).min(state.timeline_end_tick);
                let interp = obj.active_interp_mode();
                let new_kf = TrajectoryKeyframe {
                    tick: clamped_tick,
                    position: obj.position,
                    spread: obj.spread,
                    interp,
                };
                if let Some(existing) = obj.trajectory.iter_mut().find(|k| k.tick == clamped_tick) {
                    *existing = new_kf;
                } else {
                    obj.trajectory.push(new_kf);
                    obj.trajectory.sort_by_key(|k| k.tick);
                }
            }
        }
        SpatialDomeEvent::RemoveKeyframe {
            object_id,
            keyframe_index,
        } => {
            if let Some(obj) = state.objects.iter_mut().find(|o| o.id == *object_id)
                && *keyframe_index < obj.trajectory.len()
            {
                obj.trajectory.remove(*keyframe_index);
            }
        }
        SpatialDomeEvent::SetInterpMode { object_id, mode } => {
            if let Some(obj) = state.objects.iter_mut().find(|o| o.id == *object_id) {
                for frame in &mut obj.trajectory {
                    frame.interp = *mode;
                }
            }
        }
        SpatialDomeEvent::SeekPlayhead(tick) => {
            let clamped = (*tick).min(state.timeline_end_tick);
            state.playhead_tick = clamped;
            for obj in &mut state.objects {
                if !obj.trajectory.is_empty() {
                    let (pos, spread) = obj.sample_at_tick(clamped);
                    obj.position = pos;
                    obj.spread = spread;
                }
            }
        }
        SpatialDomeEvent::ToggleTrajectoryOverlay(show) => {
            state.show_trajectories = *show;
        }
        SpatialDomeEvent::ToggleSpeakerAnchors(show) => {
            state.show_speaker_anchors = *show;
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SpatialDomeRenderStats {
    pub total_primitives: usize,
    pub dome_grid_and_anchors_primitives: usize,
    pub objects_and_drops_primitives: usize,
    pub trajectory_and_timeline_primitives: usize,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SpatialDomeLayoutMetrics {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub view_mode_btn_rects: [Rect; 3],
    pub layout_btn_rects: [Rect; 3],
    pub trajectory_toggle_rect: Rect,
    pub anchor_toggle_rect: Rect,
    pub count_badge_rect: Rect,
    pub dome_panel_rect: Rect,
    pub dome_plot_rect: Rect,
    pub inspector_rect: Rect,
    pub spread_slider_rect: Rect,
    pub mute_btn_rect: Rect,
    pub interp_btn_rects: [Rect; 3],
    pub timeline_panel_rect: Rect,
    pub timeline_track_rect: Rect,
    pub add_keyframe_btn_rect: Rect,
    pub remove_keyframe_btn_rect: Rect,
}

impl SpatialDomeLayoutMetrics {
    #[must_use]
    pub fn compute(rect: Rect) -> Self {
        let pad = 12.0_f32;
        let gap = 10.0_f32;
        let header_h = 46.0_f32;
        let timeline_h = (rect.size.y * 0.21).clamp(118.0, 152.0);
        let inspector_w = (rect.size.x * 0.24).clamp(220.0, 290.0);

        let header_rect = Rect::new(
            rect.origin.x + pad,
            rect.origin.y + pad,
            (rect.size.x - pad * 2.0).max(320.0),
            header_h,
        );

        let btn_y = header_rect.origin.y + 9.0;
        let btn_h = 28.0_f32;
        let right_edge = header_rect.origin.x + header_rect.size.x - 10.0;

        let count_w = 88.0_f32;
        let count_badge_rect = Rect::new(right_edge - count_w, btn_y, count_w, btn_h);
        let anchor_w = 54.0_f32;
        let anchor_toggle_rect = Rect::new(
            count_badge_rect.origin.x - 8.0 - anchor_w,
            btn_y,
            anchor_w,
            btn_h,
        );
        let traj_w = 54.0_f32;
        let trajectory_toggle_rect = Rect::new(
            anchor_toggle_rect.origin.x - 6.0 - traj_w,
            btn_y,
            traj_w,
            btn_h,
        );

        let layout_w = 78.0_f32;
        let layout_gap = 6.0_f32;
        let layout_start =
            trajectory_toggle_rect.origin.x - 12.0 - (layout_w * 3.0 + layout_gap * 2.0);
        let layout_btn_rects = [
            Rect::new(layout_start, btn_y, layout_w, btn_h),
            Rect::new(layout_start + layout_w + layout_gap, btn_y, layout_w, btn_h),
            Rect::new(
                layout_start + (layout_w + layout_gap) * 2.0,
                btn_y,
                layout_w,
                btn_h,
            ),
        ];

        let mode_w = 60.0_f32;
        let mode_start = layout_start - 14.0 - (mode_w * 3.0 + layout_gap * 2.0);
        let view_mode_btn_rects = [
            Rect::new(mode_start, btn_y, mode_w, btn_h),
            Rect::new(mode_start + mode_w + layout_gap, btn_y, mode_w, btn_h),
            Rect::new(
                mode_start + (mode_w + layout_gap) * 2.0,
                btn_y,
                mode_w,
                btn_h,
            ),
        ];

        let body_y = header_rect.origin.y + header_rect.size.y + gap;
        let body_h = (rect.size.y - pad * 2.0 - header_h - timeline_h - gap * 2.0).max(200.0);
        let dome_w = (rect.size.x - pad * 2.0 - inspector_w - gap).max(300.0);

        let dome_panel_rect = Rect::new(rect.origin.x + pad, body_y, dome_w, body_h);
        let dome_plot_rect = Rect::new(
            dome_panel_rect.origin.x + 12.0,
            dome_panel_rect.origin.y + 30.0,
            (dome_panel_rect.size.x - 24.0).max(240.0),
            (dome_panel_rect.size.y - 54.0).max(160.0),
        );

        let inspector_rect = Rect::new(
            dome_panel_rect.origin.x + dome_panel_rect.size.x + gap,
            body_y,
            inspector_w,
            body_h,
        );

        let ins_x = inspector_rect.origin.x + 14.0;
        let ins_w = (inspector_rect.size.x - 28.0).max(120.0);
        let spread_slider_rect = Rect::new(ins_x, inspector_rect.origin.y + 206.0, ins_w, 22.0);
        let mute_btn_rect = Rect::new(ins_x, inspector_rect.origin.y + 244.0, ins_w, 28.0);

        let interp_gap = 6.0_f32;
        let interp_w = ((ins_w - interp_gap * 2.0) / 3.0).max(40.0);
        let interp_y = inspector_rect.origin.y + 304.0;
        let interp_btn_rects = [
            Rect::new(ins_x, interp_y, interp_w, 26.0),
            Rect::new(ins_x + interp_w + interp_gap, interp_y, interp_w, 26.0),
            Rect::new(
                ins_x + (interp_w + interp_gap) * 2.0,
                interp_y,
                interp_w,
                26.0,
            ),
        ];

        let timeline_y = body_y + body_h + gap;
        let timeline_panel_rect = Rect::new(
            rect.origin.x + pad,
            timeline_y,
            (rect.size.x - pad * 2.0).max(320.0),
            timeline_h,
        );
        let tl_btn_y = timeline_panel_rect.origin.y + 8.0;
        let remove_w = 78.0_f32;
        let add_w = 88.0_f32;
        let tl_right = timeline_panel_rect.origin.x + timeline_panel_rect.size.x - 12.0;
        let remove_keyframe_btn_rect = Rect::new(tl_right - remove_w, tl_btn_y, remove_w, 24.0);
        let add_keyframe_btn_rect = Rect::new(
            remove_keyframe_btn_rect.origin.x - 8.0 - add_w,
            tl_btn_y,
            add_w,
            24.0,
        );
        let timeline_track_rect = Rect::new(
            timeline_panel_rect.origin.x + 14.0,
            timeline_panel_rect.origin.y + 42.0,
            (timeline_panel_rect.size.x - 28.0).max(200.0),
            (timeline_panel_rect.size.y - 54.0).max(48.0),
        );

        Self {
            root_rect: rect,
            header_rect,
            view_mode_btn_rects,
            layout_btn_rects,
            trajectory_toggle_rect,
            anchor_toggle_rect,
            count_badge_rect,
            dome_panel_rect,
            dome_plot_rect,
            inspector_rect,
            spread_slider_rect,
            mute_btn_rect,
            interp_btn_rects,
            timeline_panel_rect,
            timeline_track_rect,
            add_keyframe_btn_rect,
            remove_keyframe_btn_rect,
        }
    }
}
