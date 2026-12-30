use unbound_ui::math::{Rect, Vec2};

use crate::views::drum_trigger_waveform_ui::copy::{
    COPY_MODE_AUTO, COPY_MODE_DISABLED, COPY_MODE_MANUAL, COPY_PHASE_BYPASSED,
    COPY_PHASE_INVERTED_WARN, COPY_PHASE_LOCKED, COPY_PHASE_TRACKING, COPY_PIECE_FLOOR_TOM,
    COPY_PIECE_KICK, COPY_PIECE_OVERHEAD, COPY_PIECE_RACK_TOM, COPY_PIECE_SNARE_BOTTOM,
    COPY_PIECE_SNARE_TOP,
};
use crate::views::studio_theme::ssot::DawThemeId;

pub const DRUM_TRIGGER_WAVEFORM_MAX_PRIMITIVES: usize = 1300;
pub const WAVEFORM_CANVAS_MAX_PRIMITIVES: usize = 640;
pub const THRESHOLD_OVERLAY_MAX_PRIMITIVES: usize = 260;
pub const BLEED_PHASE_METERS_MAX_PRIMITIVES: usize = 320;

pub const MAX_WAVEFORM_BUCKETS: usize = 96;
pub const MAX_VISIBLE_TRIGGER_MARKERS: usize = 28;
pub const MAX_VISIBLE_GHOST_MARKERS: usize = 24;

pub const MIN_DB_FLOOR: f32 = -60.0;
pub const MAX_DB_CEIL: f32 = 0.0;
pub const MIN_HYSTERESIS_DB: f32 = 1.0;
pub const MAX_HYSTERESIS_DB: f32 = 18.0;
pub const MIN_RETRIGGER_GUARD_MS: f32 = 5.0;
pub const MAX_RETRIGGER_GUARD_MS: f32 = 80.0;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DrumPieceLabelKind {
    Kick,
    #[default]
    SnareTop,
    SnareBottom,
    RackTom,
    FloorTom,
    Overhead,
}

impl DrumPieceLabelKind {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Kick => COPY_PIECE_KICK,
            Self::SnareTop => COPY_PIECE_SNARE_TOP,
            Self::SnareBottom => COPY_PIECE_SNARE_BOTTOM,
            Self::RackTom => COPY_PIECE_RACK_TOM,
            Self::FloorTom => COPY_PIECE_FLOOR_TOM,
            Self::Overhead => COPY_PIECE_OVERHEAD,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PhaseAlignModeVm {
    #[default]
    AutoCrossCorr,
    ManualSamples,
    Disabled,
}

impl PhaseAlignModeVm {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::AutoCrossCorr => COPY_MODE_AUTO,
            Self::ManualSamples => COPY_MODE_MANUAL,
            Self::Disabled => COPY_MODE_DISABLED,
        }
    }

    #[must_use]
    pub const fn next(self) -> Self {
        match self {
            Self::AutoCrossCorr => Self::ManualSamples,
            Self::ManualSamples => Self::Disabled,
            Self::Disabled => Self::AutoCrossCorr,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum PhaseLockStateVm {
    #[default]
    Locked,
    Tracking,
    InvertedWarning,
    Bypassed,
}

impl PhaseLockStateVm {
    #[must_use]
    pub const fn label_zh(self) -> &'static str {
        match self {
            Self::Locked => COPY_PHASE_LOCKED,
            Self::Tracking => COPY_PHASE_TRACKING,
            Self::InvertedWarning => COPY_PHASE_INVERTED_WARN,
            Self::Bypassed => COPY_PHASE_BYPASSED,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct WaveformBucketVm {
    pub dry_peak_db: f32,
    pub dry_rms_db: f32,
    pub replaced_peak_db: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrumTriggerHitMarkerVm {
    pub time_ms: f32,
    pub peak_db: f32,
    pub velocity: u8,
    pub guard_window_ms: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SuppressedBleedMarkerVm {
    pub time_ms: f32,
    pub peak_db: f32,
    pub rejection_db: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BleedBandMeterVm {
    pub energy_db: f32,
    pub bleed_floor_db: f32,
    pub attenuation_db: f32,
}

impl Default for BleedBandMeterVm {
    fn default() -> Self {
        Self {
            energy_db: -48.0,
            bleed_floor_db: -32.0,
            attenuation_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BleedSpectrumTelemetryVm {
    pub enabled: bool,
    pub low_band: BleedBandMeterVm,
    pub mid_band: BleedBandMeterVm,
    pub high_band: BleedBandMeterVm,
    pub sidechain_floor_db: f32,
    pub rejection_confidence: f32,
    pub overall_attenuation_db: f32,
}

impl Default for BleedSpectrumTelemetryVm {
    fn default() -> Self {
        Self {
            enabled: true,
            low_band: BleedBandMeterVm::default(),
            mid_band: BleedBandMeterVm::default(),
            high_band: BleedBandMeterVm::default(),
            sidechain_floor_db: -34.0,
            rejection_confidence: 0.0,
            overall_attenuation_db: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PhaseCorrelationTelemetryVm {
    pub mode: PhaseAlignModeVm,
    pub lock_state: PhaseLockStateVm,
    pub correlation: f32,
    pub delay_ms: f32,
    pub delay_samples: f32,
}

impl Default for PhaseCorrelationTelemetryVm {
    fn default() -> Self {
        Self {
            mode: PhaseAlignModeVm::AutoCrossCorr,
            lock_state: PhaseLockStateVm::Tracking,
            correlation: 0.0,
            delay_ms: 0.0,
            delay_samples: 0.0,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum DragTarget {
    #[default]
    None,
    ThresholdLine,
    RetriggerGuardEdge,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PointerPhase {
    Down,
    Move,
    Up,
}

#[derive(Debug, Clone, PartialEq)]
pub enum DrumTriggerWaveformAction {
    BeginDrag(DragTarget),
    EndDrag,
    SetThresholdDb(f32),
    SetHysteresisDb(f32),
    SetRetriggerGuardMs(f32),
    ToggleBleedGate,
    CyclePhaseAlignMode,
    SelectHitMarker(Option<usize>),
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct DrumTriggerWaveformRenderStats {
    pub chrome_primitives: usize,
    pub waveform_primitives: usize,
    pub threshold_primitives: usize,
    pub meters_primitives: usize,
    pub total_primitives: usize,
}

#[derive(Debug, Clone, PartialEq)]
pub struct DrumTriggerWaveformUiState {
    pub theme_id: DawThemeId,
    pub piece: DrumPieceLabelKind,
    pub window_duration_ms: f32,
    pub threshold_db: f32,
    pub hysteresis_db: f32,
    pub retrigger_guard_ms: f32,
    pub active_drag: DragTarget,
    pub selected_hit_index: Option<usize>,
    pub waveform_buckets: Vec<WaveformBucketVm>,
    pub valid_hits: Vec<DrumTriggerHitMarkerVm>,
    pub suppressed_markers: Vec<SuppressedBleedMarkerVm>,
    pub bleed: BleedSpectrumTelemetryVm,
    pub phase: PhaseCorrelationTelemetryVm,
}

impl DrumTriggerWaveformUiState {
    #[must_use]
    pub fn empty_idle(theme_id: DawThemeId) -> Self {
        Self {
            theme_id,
            piece: DrumPieceLabelKind::SnareTop,
            window_duration_ms: 800.0,
            threshold_db: -18.0,
            hysteresis_db: 4.5,
            retrigger_guard_ms: 24.0,
            active_drag: DragTarget::None,
            selected_hit_index: None,
            waveform_buckets: Vec::new(),
            valid_hits: Vec::new(),
            suppressed_markers: Vec::new(),
            bleed: BleedSpectrumTelemetryVm::default(),
            phase: PhaseCorrelationTelemetryVm::default(),
        }
    }

    #[must_use]
    pub fn snare_bleed_showcase(theme_id: DawThemeId) -> Self {
        let window_ms = 800.0_f32;
        let hit_specs: [(f32, f32, u8); 7] = [
            (72.0, -4.2, 122),
            (184.0, -14.8, 68),
            (272.0, -3.5, 126),
            (396.0, -11.6, 84),
            (492.0, -5.0, 116),
            (614.0, -15.4, 62),
            (704.0, -4.4, 120),
        ];
        let ghost_specs: [(f32, f32, f32); 5] = [
            (126.0, -21.5, -14.2),
            (230.0, -23.0, -16.0),
            (342.0, -19.8, -12.8),
            (552.0, -22.4, -15.5),
            (662.0, -20.6, -13.4),
        ];
        let guard_ms = 26.0_f32;
        let mut buckets = Vec::with_capacity(MAX_WAVEFORM_BUCKETS);
        for i in 0..MAX_WAVEFORM_BUCKETS {
            let t = (i as f32 + 0.5) / (MAX_WAVEFORM_BUCKETS as f32) * window_ms;
            let mut dry_peak = -51.0 + ((i as f32 * 0.43).sin() * 2.2);
            let mut replaced_peak = -58.0;
            for &(ht, hdb, _) in &hit_specs {
                let dt = t - ht;
                if (-4.0..=52.0).contains(&dt) {
                    let env = if dt < 0.0 {
                        (1.0 + dt / 4.0).clamp(0.0, 1.0)
                    } else {
                        (-dt / 18.0).exp()
                    };
                    let val = MIN_DB_FLOOR + (hdb - MIN_DB_FLOOR) * env;
                    if val > dry_peak {
                        dry_peak = val;
                    }
                    let rep_env = if dt < 0.0 {
                        (1.0 + dt / 3.0).clamp(0.0, 1.0)
                    } else {
                        (-dt / 15.0).exp()
                    };
                    let rep_val = MIN_DB_FLOOR + ((hdb + 1.2).min(-1.0) - MIN_DB_FLOOR) * rep_env;
                    if rep_val > replaced_peak {
                        replaced_peak = rep_val;
                    }
                }
            }
            for &(gt, gdb, _) in &ghost_specs {
                let dt = t - gt;
                if (-3.0..=26.0).contains(&dt) {
                    let env = if dt < 0.0 {
                        (1.0 + dt / 3.0).clamp(0.0, 1.0)
                    } else {
                        (-dt / 11.0).exp()
                    };
                    let val = MIN_DB_FLOOR + (gdb - MIN_DB_FLOOR) * env;
                    if val > dry_peak {
                        dry_peak = val;
                    }
                }
            }
            let dry_rms = (dry_peak - 6.5).clamp(MIN_DB_FLOOR, MAX_DB_CEIL);
            buckets.push(WaveformBucketVm {
                dry_peak_db: dry_peak.clamp(MIN_DB_FLOOR, MAX_DB_CEIL),
                dry_rms_db: dry_rms,
                replaced_peak_db: replaced_peak.clamp(MIN_DB_FLOOR, MAX_DB_CEIL),
            });
        }

        let valid_hits = hit_specs
            .iter()
            .map(|&(time_ms, peak_db, velocity)| DrumTriggerHitMarkerVm {
                time_ms,
                peak_db,
                velocity,
                guard_window_ms: guard_ms,
            })
            .collect();
        let suppressed_markers = ghost_specs
            .iter()
            .map(
                |&(time_ms, peak_db, rejection_db)| SuppressedBleedMarkerVm {
                    time_ms,
                    peak_db,
                    rejection_db,
                },
            )
            .collect();

        Self {
            theme_id,
            piece: DrumPieceLabelKind::SnareTop,
            window_duration_ms: window_ms,
            threshold_db: -18.5,
            hysteresis_db: 4.5,
            retrigger_guard_ms: guard_ms,
            active_drag: DragTarget::None,
            selected_hit_index: Some(2),
            waveform_buckets: buckets,
            valid_hits,
            suppressed_markers,
            bleed: BleedSpectrumTelemetryVm {
                enabled: true,
                low_band: BleedBandMeterVm {
                    energy_db: -24.6,
                    bleed_floor_db: -20.0,
                    attenuation_db: -14.8,
                },
                mid_band: BleedBandMeterVm {
                    energy_db: -6.4,
                    bleed_floor_db: -22.5,
                    attenuation_db: -1.2,
                },
                high_band: BleedBandMeterVm {
                    energy_db: -18.2,
                    bleed_floor_db: -16.0,
                    attenuation_db: -11.4,
                },
                sidechain_floor_db: -21.8,
                rejection_confidence: 0.91,
                overall_attenuation_db: -13.6,
            },
            phase: PhaseCorrelationTelemetryVm {
                mode: PhaseAlignModeVm::AutoCrossCorr,
                lock_state: PhaseLockStateVm::Locked,
                correlation: 0.94,
                delay_ms: 0.36,
                delay_samples: 17.35,
            },
        }
    }

    #[must_use]
    pub fn kick_phase_showcase(theme_id: DawThemeId) -> Self {
        let mut state = Self::snare_bleed_showcase(theme_id);
        state.piece = DrumPieceLabelKind::Kick;
        state.threshold_db = -15.0;
        state.hysteresis_db = 5.5;
        state.retrigger_guard_ms = 34.0;
        for hit in &mut state.valid_hits {
            hit.guard_window_ms = 34.0;
        }
        state.bleed = BleedSpectrumTelemetryVm {
            enabled: true,
            low_band: BleedBandMeterVm {
                energy_db: -4.8,
                bleed_floor_db: -26.0,
                attenuation_db: -0.6,
            },
            mid_band: BleedBandMeterVm {
                energy_db: -22.0,
                bleed_floor_db: -19.5,
                attenuation_db: -12.2,
            },
            high_band: BleedBandMeterVm {
                energy_db: -29.4,
                bleed_floor_db: -24.0,
                attenuation_db: -18.5,
            },
            sidechain_floor_db: -24.2,
            rejection_confidence: 0.95,
            overall_attenuation_db: -15.4,
        };
        state.phase = PhaseCorrelationTelemetryVm {
            mode: PhaseAlignModeVm::AutoCrossCorr,
            lock_state: PhaseLockStateVm::Locked,
            correlation: 0.97,
            delay_ms: -0.18,
            delay_samples: -8.64,
        };
        state
    }

    #[must_use]
    pub fn heavy_stress_showcase(theme_id: DawThemeId) -> Self {
        let window_ms = 800.0_f32;
        let mut buckets = Vec::with_capacity(2048);
        for i in 0..2048 {
            let phase = i as f32 * 0.19;
            let dry_peak = -32.0 + phase.sin().abs() * 29.0;
            let dry_rms = (dry_peak - 7.0).clamp(MIN_DB_FLOOR, MAX_DB_CEIL);
            let replaced_peak = -36.0 + (phase * 1.13).cos().abs() * 31.0;
            buckets.push(WaveformBucketVm {
                dry_peak_db: dry_peak.clamp(MIN_DB_FLOOR, MAX_DB_CEIL),
                dry_rms_db: dry_rms,
                replaced_peak_db: replaced_peak.clamp(MIN_DB_FLOOR, MAX_DB_CEIL),
            });
        }
        let mut valid_hits = Vec::with_capacity(120);
        for i in 0..120 {
            valid_hits.push(DrumTriggerHitMarkerVm {
                time_ms: (i as f32 / 120.0) * window_ms,
                peak_db: -4.0 - (i % 10) as f32 * 1.3,
                velocity: (40 + (i * 7) % 88) as u8,
                guard_window_ms: 18.0,
            });
        }
        let mut suppressed_markers = Vec::with_capacity(120);
        for i in 0..120 {
            suppressed_markers.push(SuppressedBleedMarkerVm {
                time_ms: ((i as f32 + 0.5) / 120.0) * window_ms,
                peak_db: -20.0 - (i % 12) as f32 * 1.5,
                rejection_db: -12.0 - (i % 8) as f32,
            });
        }
        Self {
            theme_id,
            piece: DrumPieceLabelKind::SnareTop,
            window_duration_ms: window_ms,
            threshold_db: -17.5,
            hysteresis_db: 4.0,
            retrigger_guard_ms: 18.0,
            active_drag: DragTarget::None,
            selected_hit_index: Some(0),
            waveform_buckets: buckets,
            valid_hits,
            suppressed_markers,
            bleed: BleedSpectrumTelemetryVm {
                enabled: true,
                low_band: BleedBandMeterVm {
                    energy_db: -18.0,
                    bleed_floor_db: -20.0,
                    attenuation_db: -9.5,
                },
                mid_band: BleedBandMeterVm {
                    energy_db: -5.2,
                    bleed_floor_db: -21.0,
                    attenuation_db: -1.5,
                },
                high_band: BleedBandMeterVm {
                    energy_db: -14.8,
                    bleed_floor_db: -17.0,
                    attenuation_db: -10.8,
                },
                sidechain_floor_db: -19.5,
                rejection_confidence: 0.88,
                overall_attenuation_db: -11.2,
            },
            phase: PhaseCorrelationTelemetryVm {
                mode: PhaseAlignModeVm::ManualSamples,
                lock_state: PhaseLockStateVm::InvertedWarning,
                correlation: -0.42,
                delay_ms: 0.64,
                delay_samples: 30.72,
            },
        }
    }

    #[must_use]
    pub fn primary_guard_anchor_ms(&self) -> f32 {
        if let Some(idx) = self.selected_hit_index
            && let Some(hit) = self.valid_hits.get(idx)
        {
            return hit.time_ms;
        }
        self.valid_hits
            .first()
            .map_or(self.window_duration_ms * 0.25, |hit| hit.time_ms)
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DrumTriggerWaveformLayout {
    pub root_rect: Rect,
    pub header_rect: Rect,
    pub bleed_toggle_rect: Rect,
    pub phase_mode_rect: Rect,
    pub waveform_panel_rect: Rect,
    pub waveform_plot_rect: Rect,
    pub waveform_footer_rect: Rect,
    pub bleed_panel_rect: Rect,
    pub phase_panel_rect: Rect,
    pub phase_bar_rect: Rect,
}

impl DrumTriggerWaveformLayout {
    #[must_use]
    pub fn compute(viewport_size: Vec2) -> Self {
        let w = if viewport_size.x.is_finite() {
            viewport_size.x.max(640.0)
        } else {
            1280.0
        };
        let h = if viewport_size.y.is_finite() {
            viewport_size.y.max(420.0)
        } else {
            800.0
        };
        let pad = 14.0;
        let gap = 12.0;
        let header_h = 46.0;

        let root_rect = Rect::new(0.0, 0.0, w, h);
        let header_rect = Rect::new(pad, pad, w - pad * 2.0, header_h);

        let phase_btn_w = 142.0;
        let bleed_btn_w = 136.0;
        let phase_mode_rect = Rect::new(
            header_rect.origin.x + header_rect.size.x - phase_btn_w - 10.0,
            header_rect.origin.y + 11.0,
            phase_btn_w,
            24.0,
        );
        let bleed_toggle_rect = Rect::new(
            phase_mode_rect.origin.x - bleed_btn_w - 8.0,
            header_rect.origin.y + 11.0,
            bleed_btn_w,
            24.0,
        );

        let body_y = header_rect.origin.y + header_rect.size.y + gap;
        let body_h = (h - body_y - pad).max(260.0);
        let content_w = w - pad * 2.0;
        let right_w = (content_w * 0.34).clamp(310.0, 430.0);
        let left_w = (content_w - right_w - gap).max(320.0);

        let waveform_panel_rect = Rect::new(pad, body_y, left_w, body_h);
        let footer_h = 74.0;
        let plot_x = waveform_panel_rect.origin.x + 42.0;
        let plot_y = waveform_panel_rect.origin.y + 62.0;
        let plot_w = (waveform_panel_rect.size.x - 58.0).max(200.0);
        let plot_h = (waveform_panel_rect.size.y - 62.0 - footer_h - 30.0).max(140.0);
        let waveform_plot_rect = Rect::new(plot_x, plot_y, plot_w, plot_h);
        let waveform_footer_rect = Rect::new(
            waveform_panel_rect.origin.x + 12.0,
            waveform_panel_rect.origin.y + waveform_panel_rect.size.y - footer_h - 10.0,
            waveform_panel_rect.size.x - 24.0,
            footer_h,
        );

        let right_x = waveform_panel_rect.origin.x + waveform_panel_rect.size.x + gap;
        let bleed_h = ((body_h - gap) * 0.54).max(140.0);
        let phase_h = (body_h - gap - bleed_h).max(120.0);
        let bleed_panel_rect = Rect::new(right_x, body_y, right_w, bleed_h);
        let phase_panel_rect = Rect::new(right_x, body_y + bleed_h + gap, right_w, phase_h);
        let phase_bar_rect = Rect::new(
            phase_panel_rect.origin.x + 16.0,
            phase_panel_rect.origin.y + 56.0,
            (phase_panel_rect.size.x - 32.0).max(140.0),
            22.0,
        );

        Self {
            root_rect,
            header_rect,
            bleed_toggle_rect,
            phase_mode_rect,
            waveform_panel_rect,
            waveform_plot_rect,
            waveform_footer_rect,
            bleed_panel_rect,
            phase_panel_rect,
            phase_bar_rect,
        }
    }

    #[must_use]
    pub fn db_to_y(&self, db: f32) -> f32 {
        let clamped = if db.is_finite() {
            db.clamp(MIN_DB_FLOOR, MAX_DB_CEIL)
        } else {
            MIN_DB_FLOOR
        };
        let norm = (clamped - MIN_DB_FLOOR) / (MAX_DB_CEIL - MIN_DB_FLOOR);
        self.waveform_plot_rect.origin.y + (1.0 - norm) * self.waveform_plot_rect.size.y
    }

    #[must_use]
    pub fn y_to_db(&self, y: f32) -> f32 {
        let norm = ((y - self.waveform_plot_rect.origin.y) / self.waveform_plot_rect.size.y)
            .clamp(0.0, 1.0);
        (MAX_DB_CEIL - norm * (MAX_DB_CEIL - MIN_DB_FLOOR)).clamp(MIN_DB_FLOOR, MAX_DB_CEIL)
    }

    #[must_use]
    pub fn time_to_x(&self, time_ms: f32, window_duration_ms: f32) -> f32 {
        let dur = if window_duration_ms.is_finite() && window_duration_ms > 1.0 {
            window_duration_ms
        } else {
            800.0
        };
        let t = if time_ms.is_finite() {
            time_ms.clamp(0.0, dur)
        } else {
            0.0
        };
        self.waveform_plot_rect.origin.x + (t / dur) * self.waveform_plot_rect.size.x
    }

    #[must_use]
    pub fn x_to_time(&self, x: f32, window_duration_ms: f32) -> f32 {
        let dur = if window_duration_ms.is_finite() && window_duration_ms > 1.0 {
            window_duration_ms
        } else {
            800.0
        };
        let norm = ((x - self.waveform_plot_rect.origin.x) / self.waveform_plot_rect.size.x)
            .clamp(0.0, 1.0);
        norm * dur
    }

    #[must_use]
    pub fn guard_edge_handle_rect(&self, state: &DrumTriggerWaveformUiState) -> Rect {
        let anchor = state.primary_guard_anchor_ms();
        let edge_x = self.time_to_x(anchor + state.retrigger_guard_ms, state.window_duration_ms);
        let plot = self.waveform_plot_rect;
        Rect::new(
            (edge_x - 6.0).clamp(plot.origin.x, plot.origin.x + plot.size.x - 12.0),
            plot.origin.y + 8.0,
            12.0,
            plot.size.y - 16.0,
        )
    }
}

pub fn apply_waveform_action(
    state: &mut DrumTriggerWaveformUiState,
    action: &DrumTriggerWaveformAction,
) {
    match action {
        DrumTriggerWaveformAction::BeginDrag(target) => {
            state.active_drag = *target;
        }
        DrumTriggerWaveformAction::EndDrag => {
            state.active_drag = DragTarget::None;
        }
        DrumTriggerWaveformAction::SetThresholdDb(db) => {
            if db.is_finite() {
                state.threshold_db = db.clamp(MIN_DB_FLOOR, MAX_DB_CEIL);
            }
        }
        DrumTriggerWaveformAction::SetHysteresisDb(db) => {
            if db.is_finite() {
                state.hysteresis_db = db.clamp(MIN_HYSTERESIS_DB, MAX_HYSTERESIS_DB);
            }
        }
        DrumTriggerWaveformAction::SetRetriggerGuardMs(ms) => {
            if ms.is_finite() {
                let clamped = ms.clamp(MIN_RETRIGGER_GUARD_MS, MAX_RETRIGGER_GUARD_MS);
                state.retrigger_guard_ms = clamped;
                for hit in &mut state.valid_hits {
                    hit.guard_window_ms = clamped;
                }
            }
        }
        DrumTriggerWaveformAction::ToggleBleedGate => {
            state.bleed.enabled = !state.bleed.enabled;
        }
        DrumTriggerWaveformAction::CyclePhaseAlignMode => {
            state.phase.mode = state.phase.mode.next();
            state.phase.lock_state = match state.phase.mode {
                PhaseAlignModeVm::Disabled => PhaseLockStateVm::Bypassed,
                PhaseAlignModeVm::ManualSamples => {
                    if state.phase.correlation < 0.0 {
                        PhaseLockStateVm::InvertedWarning
                    } else {
                        PhaseLockStateVm::Tracking
                    }
                }
                PhaseAlignModeVm::AutoCrossCorr => {
                    if state.phase.correlation >= 0.65 {
                        PhaseLockStateVm::Locked
                    } else if state.phase.correlation < 0.0 {
                        PhaseLockStateVm::InvertedWarning
                    } else {
                        PhaseLockStateVm::Tracking
                    }
                }
            };
        }
        DrumTriggerWaveformAction::SelectHitMarker(idx) => {
            state.selected_hit_index = idx.filter(|&i| i < state.valid_hits.len());
        }
    }
}
