use std::collections::BTreeMap;

use unbound_ui::math::Rect;

use crate::views::studio_theme::ssot::DawThemeId;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum RecordingPhaseUi {
    #[default]
    Idle,
    Armed,
    CountIn,
    PreRoll,
    PunchWait,
    Recording,
    PostRoll,
    Finalizing,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MonitorModeUi {
    Off,
    In,
    #[default]
    Auto,
    HardwareDirectBypass,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, PartialOrd, Ord)]
pub enum CompAlternativeSlot {
    #[default]
    A,
    B,
    C,
}

impl CompAlternativeSlot {
    pub const ALL: [Self; 3] = [Self::A, Self::B, Self::C];
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CompSeamCurveUi {
    #[default]
    EqualPower,
    Linear,
    SCurve,
    Logarithmic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum MetronomePresetUi {
    #[default]
    Woodblock,
    DigitalClick,
    Rimshot,
}

#[derive(Debug, Clone, PartialEq)]
pub struct PunchBarState {
    pub phase: RecordingPhaseUi,
    pub auto_punch_in: bool,
    pub auto_punch_out: bool,
    pub punch_in_ratio: f32,
    pub punch_out_ratio: f32,
    pub pre_roll_bars: u8,
    pub post_roll_bars: u8,
    pub count_in_bars: u8,
    pub metronome_preset: MetronomePresetUi,
    pub metronome_volume: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TunerMonitorState {
    pub monitor_mode: MonitorModeUi,
    pub note_label: String,
    pub freq_hz: f32,
    pub cents_offset: f32,
    pub locked: bool,
    pub input_peak_dbfs: f32,
    pub clipped: bool,
    pub hpf_enabled: bool,
    pub soft_clip_enabled: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompLanePreview {
    pub take_number: u32,
    pub label: String,
    pub peak_dbfs: f32,
    pub waveform_peaks: Vec<f32>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CompRegionPreview {
    pub take_index: usize,
    pub start_ratio: f32,
    pub end_ratio: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct TakePoolItemUi {
    pub asset_id: u64,
    pub label: String,
    pub peak_dbfs: f32,
    pub clipped: bool,
    pub ref_count: u32,
    pub trashed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RecordingStudioState {
    pub theme_id: DawThemeId,
    pub punch: PunchBarState,
    pub tuner: TunerMonitorState,
    pub active_comp: CompAlternativeSlot,
    pub comp_lanes: Vec<CompLanePreview>,
    pub comp_alternatives: BTreeMap<CompAlternativeSlot, Vec<CompRegionPreview>>,
    pub zero_cross_snap: bool,
    pub seam_duration_ms: f32,
    pub seam_curve: CompSeamCurveUi,
    pub take_pool: Vec<TakePoolItemUi>,
    pub purge_confirm_armed: bool,
}

#[derive(Debug, Clone, PartialEq)]
pub enum RecordingStudioAction {
    SetTheme(DawThemeId),
    ToggleAutoPunchIn,
    ToggleAutoPunchOut,
    SetMonitorMode(MonitorModeUi),
    ToggleHpf,
    ToggleSoftClip,
    SwitchCompAlternative(CompAlternativeSlot),
    SlidePrimarySeam { new_ratio: f32 },
    ToggleZeroCrossSnap,
    SetSeamDurationMs(f32),
    SetSeamCurve(CompSeamCurveUi),
    UndoLastTakeToTrash,
    RestorePoolAsset(u64),
    ArmOrConfirmPurgeTrash,
}

impl Default for RecordingStudioState {
    fn default() -> Self {
        Self::showcase(DawThemeId::Dark)
    }
}

impl RecordingStudioState {
    #[must_use]
    pub fn showcase(theme_id: DawThemeId) -> Self {
        let mut comp_alternatives = BTreeMap::new();
        comp_alternatives.insert(
            CompAlternativeSlot::A,
            vec![
                CompRegionPreview {
                    take_index: 0,
                    start_ratio: 0.0,
                    end_ratio: 0.45,
                },
                CompRegionPreview {
                    take_index: 1,
                    start_ratio: 0.45,
                    end_ratio: 0.78,
                },
                CompRegionPreview {
                    take_index: 2,
                    start_ratio: 0.78,
                    end_ratio: 1.0,
                },
            ],
        );
        comp_alternatives.insert(
            CompAlternativeSlot::B,
            vec![
                CompRegionPreview {
                    take_index: 1,
                    start_ratio: 0.0,
                    end_ratio: 0.60,
                },
                CompRegionPreview {
                    take_index: 2,
                    start_ratio: 0.60,
                    end_ratio: 1.0,
                },
            ],
        );
        comp_alternatives.insert(
            CompAlternativeSlot::C,
            vec![CompRegionPreview {
                take_index: 0,
                start_ratio: 0.0,
                end_ratio: 1.0,
            }],
        );

        Self {
            theme_id,
            punch: PunchBarState {
                phase: RecordingPhaseUi::Armed,
                auto_punch_in: true,
                auto_punch_out: true,
                punch_in_ratio: 0.20,
                punch_out_ratio: 0.80,
                pre_roll_bars: 1,
                post_roll_bars: 1,
                count_in_bars: 2,
                metronome_preset: MetronomePresetUi::Woodblock,
                metronome_volume: 0.75,
            },
            tuner: TunerMonitorState {
                monitor_mode: MonitorModeUi::Auto,
                note_label: "A4".to_string(),
                freq_hz: 440.2,
                cents_offset: 0.8,
                locked: true,
                input_peak_dbfs: -4.2,
                clipped: false,
                hpf_enabled: true,
                soft_clip_enabled: true,
            },
            active_comp: CompAlternativeSlot::A,
            comp_lanes: vec![
                CompLanePreview {
                    take_number: 1,
                    label: "第 1 遍录音".to_string(),
                    peak_dbfs: -3.8,
                    waveform_peaks: vec![
                        0.3, 0.7, 0.5, 0.8, 0.6, 0.4, 0.7, 0.5, 0.3, 0.6, 0.5, 0.4,
                    ],
                },
                CompLanePreview {
                    take_number: 2,
                    label: "第 2 遍录音".to_string(),
                    peak_dbfs: -2.4,
                    waveform_peaks: vec![
                        0.4, 0.6, 0.9, 0.7, 0.5, 0.8, 0.6, 0.7, 0.4, 0.5, 0.6, 0.3,
                    ],
                },
                CompLanePreview {
                    take_number: 3,
                    label: "第 3 遍录音".to_string(),
                    peak_dbfs: -4.6,
                    waveform_peaks: vec![
                        0.2, 0.5, 0.6, 0.5, 0.7, 0.6, 0.8, 0.9, 0.5, 0.4, 0.5, 0.2,
                    ],
                },
            ],
            comp_alternatives,
            zero_cross_snap: true,
            seam_duration_ms: 12.0,
            seam_curve: CompSeamCurveUi::EqualPower,
            take_pool: vec![
                TakePoolItemUi {
                    asset_id: 101,
                    label: "主唱第 1 遍".to_string(),
                    peak_dbfs: -3.8,
                    clipped: false,
                    ref_count: 2,
                    trashed: false,
                },
                TakePoolItemUi {
                    asset_id: 102,
                    label: "主唱第 2 遍".to_string(),
                    peak_dbfs: -2.4,
                    clipped: false,
                    ref_count: 1,
                    trashed: false,
                },
                TakePoolItemUi {
                    asset_id: 103,
                    label: "主唱第 3 遍".to_string(),
                    peak_dbfs: -0.2,
                    clipped: true,
                    ref_count: 0,
                    trashed: false,
                },
            ],
            purge_confirm_armed: false,
        }
    }

    pub fn apply_action(&mut self, action: RecordingStudioAction) {
        match action {
            RecordingStudioAction::SetTheme(theme) => self.theme_id = theme,
            RecordingStudioAction::ToggleAutoPunchIn => {
                self.punch.auto_punch_in = !self.punch.auto_punch_in;
            }
            RecordingStudioAction::ToggleAutoPunchOut => {
                self.punch.auto_punch_out = !self.punch.auto_punch_out;
            }
            RecordingStudioAction::SetMonitorMode(mode) => {
                self.tuner.monitor_mode = mode;
            }
            RecordingStudioAction::ToggleHpf => {
                self.tuner.hpf_enabled = !self.tuner.hpf_enabled;
            }
            RecordingStudioAction::ToggleSoftClip => {
                self.tuner.soft_clip_enabled = !self.tuner.soft_clip_enabled;
            }
            RecordingStudioAction::SwitchCompAlternative(slot) => {
                self.active_comp = slot;
            }
            RecordingStudioAction::SlidePrimarySeam { new_ratio } => {
                if let Some(regions) = self.comp_alternatives.get_mut(&self.active_comp)
                    && regions.len() >= 2
                {
                    let min_r = regions[0].start_ratio + 0.05;
                    let max_r = regions[1].end_ratio - 0.05;
                    if min_r < max_r && new_ratio.is_finite() {
                        let clamped = new_ratio.clamp(min_r, max_r);
                        regions[0].end_ratio = clamped;
                        regions[1].start_ratio = clamped;
                    }
                }
            }
            RecordingStudioAction::ToggleZeroCrossSnap => {
                self.zero_cross_snap = !self.zero_cross_snap;
            }
            RecordingStudioAction::SetSeamDurationMs(ms) => {
                if ms.is_finite() {
                    self.seam_duration_ms = ms.clamp(0.0, 100.0);
                }
            }
            RecordingStudioAction::SetSeamCurve(curve) => {
                self.seam_curve = curve;
            }
            RecordingStudioAction::UndoLastTakeToTrash => {
                if let Some(item) = self
                    .take_pool
                    .iter_mut()
                    .rev()
                    .find(|i| i.ref_count == 0 && !i.trashed)
                {
                    item.trashed = true;
                }
            }
            RecordingStudioAction::RestorePoolAsset(asset_id) => {
                if let Some(item) = self.take_pool.iter_mut().find(|i| i.asset_id == asset_id) {
                    item.trashed = false;
                }
            }
            RecordingStudioAction::ArmOrConfirmPurgeTrash => {
                if self.purge_confirm_armed {
                    self.take_pool.retain(|i| !(i.trashed && i.ref_count == 0));
                    self.purge_confirm_armed = false;
                } else {
                    self.purge_confirm_armed = true;
                }
            }
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RecordingStudioLayout {
    pub bounds: Rect,
    pub punch_bar_rect: Rect,
    pub comping_rect: Rect,
    pub tuner_rect: Rect,
    pub take_pool_rect: Rect,
}

impl RecordingStudioLayout {
    #[must_use]
    pub fn compute(bounds: Rect) -> Self {
        let pad = 12.0_f32;
        let gap = 10.0_f32;
        let inner_x = bounds.origin.x + pad;
        let inner_y = bounds.origin.y + pad;
        let inner_w = (bounds.size.x - pad * 2.0).max(200.0);
        let inner_h = (bounds.size.y - pad * 2.0).max(200.0);

        let punch_h = 84.0_f32.min(inner_h * 0.22);
        let punch_bar_rect = Rect::new(inner_x, inner_y, inner_w, punch_h);

        let body_y = inner_y + punch_h + gap;
        let body_h = (inner_h - punch_h - gap).max(120.0);
        let right_w = (inner_w * 0.30).clamp(240.0, 380.0);
        let left_w = (inner_w - right_w - gap).max(160.0);

        let comping_rect = Rect::new(inner_x, body_y, left_w, body_h);
        let tuner_h = (body_h * 0.46).max(100.0);
        let tuner_rect = Rect::new(inner_x + left_w + gap, body_y, right_w, tuner_h);
        let pool_y = body_y + tuner_h + gap;
        let pool_h = (body_h - tuner_h - gap).max(80.0);
        let take_pool_rect = Rect::new(inner_x + left_w + gap, pool_y, right_w, pool_h);

        Self {
            bounds,
            punch_bar_rect,
            comping_rect,
            tuner_rect,
            take_pool_rect,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct RecordingStudioRenderStats {
    pub total_primitives: usize,
    pub punch_primitives: usize,
    pub tuner_primitives: usize,
    pub comping_primitives: usize,
    pub pool_primitives: usize,
}
