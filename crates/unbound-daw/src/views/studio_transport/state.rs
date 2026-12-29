use unbound_app::prelude::{AppRuntime, Application};
use unbound_ui::math::Vec2;
use unbound_ui::theme::ThemeKind;

use crate::bridge::{DEFAULT_BPM_MILLI, DEFAULT_SAMPLE_RATE_HZ, EngineStatus, TransportState};
use crate::views::studio_transport::copy::{
    COPY_STATUS_COMMAND_PALETTE, COPY_STATUS_PERF_DETAIL, COPY_STATUS_PLAYING, COPY_STATUS_READY,
    COPY_STATUS_RECORDING, COPY_STATUS_STOPPED, COPY_STATUS_TAP_APPLIED, COPY_STATUS_TAP_RESET,
    COPY_STATUS_TAP_SAMPLING, COPY_STATUS_TIMEBASE_MUSICAL, COPY_STATUS_TIMEBASE_PHYSICAL,
    format_bpm, format_tap_candidate,
};
use crate::views::studio_transport::metronome::{CountInBars, MetronomeState};
use crate::views::studio_transport::tap_tempo::{
    TAP_MAX_BPM_MILLI, TAP_MIN_BPM_MILLI, TapTempoEngine,
};
use crate::views::studio_transport::timecode::{PrimaryTimebase, TimeSignatureSpec};

pub const fn studio_transport_key(name: &str) -> u64 {
    let bytes = name.as_bytes();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    let mut i = 0;
    while i < bytes.len() {
        hash ^= bytes[i] as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
        i += 1;
    }
    hash
}

pub const KEY_STUDIO_WORKSPACE_PREVIEW: u64 = studio_transport_key("studio_workspace_preview");
pub const KEY_STUDIO_TRANSPORT_BAR: u64 = studio_transport_key("studio_transport_bar");
pub const KEY_STUDIO_PLAY_BTN: u64 = studio_transport_key("studio_play_btn");
pub const KEY_STUDIO_STOP_BTN: u64 = studio_transport_key("studio_stop_btn");
pub const KEY_STUDIO_RECORD_BTN: u64 = studio_transport_key("studio_record_btn");
pub const KEY_STUDIO_LOOP_BTN: u64 = studio_transport_key("studio_loop_btn");
pub const KEY_STUDIO_UNDO_BTN: u64 = studio_transport_key("studio_undo_btn");
pub const KEY_STUDIO_REDO_BTN: u64 = studio_transport_key("studio_redo_btn");
pub const KEY_STUDIO_LCD_CANVAS: u64 = studio_transport_key("studio_lcd_canvas");
pub const KEY_STUDIO_LCD_TOGGLE_BTN: u64 = studio_transport_key("studio_lcd_toggle_btn");
pub const KEY_STUDIO_BPM_DOWN_BTN: u64 = studio_transport_key("studio_bpm_down_btn");
pub const KEY_STUDIO_BPM_UP_BTN: u64 = studio_transport_key("studio_bpm_up_btn");
pub const KEY_STUDIO_TAP_TEMPO_BTN: u64 = studio_transport_key("studio_tap_tempo_btn");
pub const KEY_STUDIO_TAP_COMMIT_BTN: u64 = studio_transport_key("studio_tap_commit_btn");
pub const KEY_STUDIO_TAP_RESET_BTN: u64 = studio_transport_key("studio_tap_reset_btn");
pub const KEY_STUDIO_METRONOME_BTN: u64 = studio_transport_key("studio_metronome_btn");
pub const KEY_STUDIO_COUNT_IN_BTN: u64 = studio_transport_key("studio_count_in_btn");
pub const KEY_STUDIO_METRONOME_LED_CANVAS: u64 =
    studio_transport_key("studio_metronome_led_canvas");
pub const KEY_STUDIO_METRONOME_VOL_SLIDER: u64 =
    studio_transport_key("studio_metronome_vol_slider");
pub const KEY_STUDIO_STATUS_BAR: u64 = studio_transport_key("studio_status_bar");
pub const KEY_STUDIO_LOAD_CANVAS: u64 = studio_transport_key("studio_load_canvas");
pub const KEY_STUDIO_CMD_PALETTE_BTN: u64 = studio_transport_key("studio_cmd_palette_btn");
pub const KEY_STUDIO_PERF_DETAIL_BTN: u64 = studio_transport_key("studio_perf_detail_btn");

pub const STUDIO_NARROW_VIEWPORT_PX: f32 = 1080.0;

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StudioViewportMetrics {
    pub width_logical: f32,
    pub height_logical: f32,
    pub scale_factor: f32,
    pub narrow: bool,
    pub lcd_size: Vec2,
    pub metronome_led_size: Vec2,
    pub status_load_bar_size: Vec2,
}

impl StudioViewportMetrics {
    pub fn from_viewport(width: f32, height: f32, scale_factor: f32) -> Self {
        let safe_w = if width.is_finite() {
            width.max(640.0)
        } else {
            1280.0
        };
        let safe_h = if height.is_finite() {
            height.max(480.0)
        } else {
            800.0
        };
        let safe_scale = if scale_factor.is_finite() && scale_factor > 0.0 {
            scale_factor
        } else {
            1.0
        };
        let narrow = safe_w <= STUDIO_NARROW_VIEWPORT_PX;
        let lcd_size = if narrow {
            Vec2::new(224.0, 44.0)
        } else {
            Vec2::new(296.0, 48.0)
        };
        let metronome_led_size = if narrow {
            Vec2::new(66.0, 22.0)
        } else {
            Vec2::new(82.0, 24.0)
        };
        let status_load_bar_size = if narrow {
            Vec2::new(72.0, 12.0)
        } else {
            Vec2::new(104.0, 14.0)
        };

        Self {
            width_logical: safe_w,
            height_logical: safe_h,
            scale_factor: safe_scale,
            narrow,
            lcd_size,
            metronome_led_size,
            status_load_bar_size,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StudioTransportProps {
    pub transport: TransportState,
    pub recording: bool,
    pub loop_enabled: bool,
    pub can_undo: bool,
    pub can_redo: bool,
    pub playhead_tick: u64,
    pub loop_range_ticks: Option<(u64, u64)>,
    pub bpm_milli: u32,
    pub time_sig: TimeSignatureSpec,
    pub sample_rate_hz: u32,
    pub project_title: String,
    pub dirty: bool,
}

impl Default for StudioTransportProps {
    fn default() -> Self {
        Self {
            transport: TransportState::Stopped,
            recording: false,
            loop_enabled: true,
            can_undo: true,
            can_redo: false,
            playhead_tick: 0,
            loop_range_ticks: Some((0, 4 * 4 * 960)),
            bpm_milli: DEFAULT_BPM_MILLI,
            time_sig: TimeSignatureSpec::four_four(),
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            project_title: "未命名工作室工程".to_string(),
            dirty: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct StudioStatusBarProps {
    pub engine_status: EngineStatus,
    pub device_name: String,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub load_percent: f32,
    pub underrun_count: u32,
    pub active_voices: u32,
    pub max_voices: u32,
    pub history_depth: usize,
    pub max_history_depth: usize,
    pub status_hint: String,
}

impl Default for StudioStatusBarProps {
    fn default() -> Self {
        Self {
            engine_status: EngineStatus::Ready,
            device_name: "系统默认音频输出".to_string(),
            sample_rate_hz: DEFAULT_SAMPLE_RATE_HZ,
            buffer_frames: 256,
            load_percent: 18.0,
            underrun_count: 0,
            active_voices: 8,
            max_voices: 64,
            history_depth: 4,
            max_history_depth: 100,
            status_hint: COPY_STATUS_READY.to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub enum StudioTransportAction {
    TogglePlay,
    Stop,
    ToggleRecord,
    ToggleLoop,
    Undo,
    Redo,
    TogglePrimaryTimebase,
    AdjustBpmMilli(i32),
    SetBpmMilli(u32),
    TapTempoAtMs(u64),
    CommitTapTempo,
    ResetTapTempo,
    ToggleMetronome,
    CycleCountIn,
    SetCountIn(CountInBars),
    SetMetronomeVolume(f32),
    OpenCommandPalette,
    OpenPerfDetail,
    SetTheme(ThemeKind),
}

#[derive(Debug, Clone, PartialEq)]
pub enum StudioTransportEvent {
    PlayToggled(bool),
    Stopped,
    RecordToggled(bool),
    LoopToggled(bool),
    UndoRequested,
    RedoRequested,
    BpmChanged(u32),
    MetronomeChanged {
        enabled: bool,
        count_in: CountInBars,
        volume: f32,
    },
    CommandPaletteRequested,
    PerfDetailRequested,
}

#[derive(Debug, Clone, PartialEq)]
pub struct StudioTransportState {
    pub theme: ThemeKind,
    pub primary_timebase: PrimaryTimebase,
    pub tap_tempo: TapTempoEngine,
    pub metronome: MetronomeState,
    pub transport: StudioTransportProps,
    pub status_bar: StudioStatusBarProps,
    pub command_palette_open_count: u32,
    pub perf_detail_open_count: u32,
    pub tap_clock_ms: u64,
    pub revision: u64,
    pending_events: Vec<StudioTransportEvent>,
}

impl Default for StudioTransportState {
    fn default() -> Self {
        Self::new(ThemeKind::Dark)
    }
}

impl StudioTransportState {
    pub fn new(theme: ThemeKind) -> Self {
        Self {
            theme,
            primary_timebase: PrimaryTimebase::Musical,
            tap_tempo: TapTempoEngine::new(),
            metronome: MetronomeState::default(),
            transport: StudioTransportProps::default(),
            status_bar: StudioStatusBarProps::default(),
            command_palette_open_count: 0,
            perf_detail_open_count: 0,
            tap_clock_ms: 0,
            revision: 0,
            pending_events: Vec::new(),
        }
    }

    pub fn drain_events(&mut self) -> Vec<StudioTransportEvent> {
        std::mem::take(&mut self.pending_events)
    }

    pub fn next_synthetic_tap_ms(&self) -> u64 {
        self.tap_clock_ms.saturating_add(500)
    }

    pub fn apply_action(&mut self, action: StudioTransportAction) -> bool {
        match action {
            StudioTransportAction::TogglePlay => {
                let playing = self.transport.transport != TransportState::Playing;
                self.transport.transport = if playing {
                    TransportState::Playing
                } else {
                    TransportState::Stopped
                };
                if !playing {
                    self.transport.recording = false;
                    self.metronome.cancel_count_in();
                } else if self.metronome.enabled && self.metronome.count_in != CountInBars::Off {
                    self.metronome
                        .begin_count_in(self.transport.time_sig.numerator);
                }
                self.status_bar.status_hint = if playing {
                    COPY_STATUS_PLAYING.to_string()
                } else {
                    COPY_STATUS_STOPPED.to_string()
                };
                self.pending_events
                    .push(StudioTransportEvent::PlayToggled(playing));
            }
            StudioTransportAction::Stop => {
                self.transport.transport = TransportState::Stopped;
                self.transport.recording = false;
                self.transport.playhead_tick = 0;
                self.metronome.cancel_count_in();
                self.status_bar.status_hint = COPY_STATUS_STOPPED.to_string();
                self.pending_events.push(StudioTransportEvent::Stopped);
            }
            StudioTransportAction::ToggleRecord => {
                self.transport.recording = !self.transport.recording;
                if self.transport.recording {
                    self.transport.transport = TransportState::Playing;
                    if self.metronome.count_in != CountInBars::Off {
                        self.metronome
                            .begin_count_in(self.transport.time_sig.numerator);
                    }
                    self.status_bar.status_hint = COPY_STATUS_RECORDING.to_string();
                } else {
                    self.status_bar.status_hint = COPY_STATUS_READY.to_string();
                }
                self.pending_events.push(StudioTransportEvent::RecordToggled(
                    self.transport.recording,
                ));
            }
            StudioTransportAction::ToggleLoop => {
                self.transport.loop_enabled = !self.transport.loop_enabled;
                self.pending_events.push(StudioTransportEvent::LoopToggled(
                    self.transport.loop_enabled,
                ));
            }
            StudioTransportAction::Undo => {
                self.pending_events
                    .push(StudioTransportEvent::UndoRequested);
            }
            StudioTransportAction::Redo => {
                self.pending_events
                    .push(StudioTransportEvent::RedoRequested);
            }
            StudioTransportAction::TogglePrimaryTimebase => {
                self.primary_timebase = self.primary_timebase.toggle();
                self.status_bar.status_hint = match self.primary_timebase {
                    PrimaryTimebase::Musical => COPY_STATUS_TIMEBASE_MUSICAL.to_string(),
                    PrimaryTimebase::Physical => COPY_STATUS_TIMEBASE_PHYSICAL.to_string(),
                };
            }
            StudioTransportAction::AdjustBpmMilli(delta) => {
                let current = i64::from(self.transport.bpm_milli);
                let next = (current + i64::from(delta))
                    .clamp(i64::from(TAP_MIN_BPM_MILLI), i64::from(TAP_MAX_BPM_MILLI))
                    as u32;
                if next == self.transport.bpm_milli {
                    return false;
                }
                self.transport.bpm_milli = next;
                self.status_bar.status_hint = format!("速度已调整至 {}", format_bpm(next));
                self.pending_events
                    .push(StudioTransportEvent::BpmChanged(next));
            }
            StudioTransportAction::SetBpmMilli(bpm_milli) => {
                let clamped = bpm_milli.clamp(TAP_MIN_BPM_MILLI, TAP_MAX_BPM_MILLI);
                if clamped == self.transport.bpm_milli {
                    return false;
                }
                self.transport.bpm_milli = clamped;
                self.status_bar.status_hint = format!("速度已设定为 {}", format_bpm(clamped));
                self.pending_events
                    .push(StudioTransportEvent::BpmChanged(clamped));
            }
            StudioTransportAction::TapTempoAtMs(now_ms) => {
                self.tap_clock_ms = now_ms;
                let update = self.tap_tempo.record_tap(now_ms);
                if let Some(committed) = update.committed_bpm_milli {
                    self.transport.bpm_milli = committed;
                    self.status_bar.status_hint = format!(
                        "{}（{}）",
                        COPY_STATUS_TAP_APPLIED,
                        format_bpm(committed)
                    );
                    self.pending_events
                        .push(StudioTransportEvent::BpmChanged(committed));
                } else if let Some(candidate) = update.candidate_bpm_milli {
                    self.status_bar.status_hint = format_tap_candidate(candidate, update.tap_count);
                } else {
                    self.status_bar.status_hint = COPY_STATUS_TAP_SAMPLING.to_string();
                }
            }
            StudioTransportAction::CommitTapTempo => {
                let Some(committed) = self.tap_tempo.commit_candidate() else {
                    return false;
                };
                self.transport.bpm_milli = committed;
                self.status_bar.status_hint =
                    format!("{}（{}）", COPY_STATUS_TAP_APPLIED, format_bpm(committed));
                self.pending_events
                    .push(StudioTransportEvent::BpmChanged(committed));
            }
            StudioTransportAction::ResetTapTempo => {
                self.tap_tempo.reset();
                self.status_bar.status_hint = COPY_STATUS_TAP_RESET.to_string();
            }
            StudioTransportAction::ToggleMetronome => {
                self.metronome.toggle();
                self.pending_events
                    .push(StudioTransportEvent::MetronomeChanged {
                        enabled: self.metronome.enabled,
                        count_in: self.metronome.count_in,
                        volume: self.metronome.volume,
                    });
            }
            StudioTransportAction::CycleCountIn => {
                self.metronome.cycle_count_in();
                self.pending_events
                    .push(StudioTransportEvent::MetronomeChanged {
                        enabled: self.metronome.enabled,
                        count_in: self.metronome.count_in,
                        volume: self.metronome.volume,
                    });
            }
            StudioTransportAction::SetCountIn(bars) => {
                if self.metronome.count_in == bars {
                    return false;
                }
                self.metronome.set_count_in(bars);
                self.pending_events
                    .push(StudioTransportEvent::MetronomeChanged {
                        enabled: self.metronome.enabled,
                        count_in: self.metronome.count_in,
                        volume: self.metronome.volume,
                    });
            }
            StudioTransportAction::SetMetronomeVolume(volume) => {
                let clamped = if volume.is_finite() {
                    volume.clamp(0.0, 1.0)
                } else {
                    return false;
                };
                if (self.metronome.volume - clamped).abs() < 1e-4 {
                    return false;
                }
                self.metronome.set_volume(clamped);
                self.pending_events
                    .push(StudioTransportEvent::MetronomeChanged {
                        enabled: self.metronome.enabled,
                        count_in: self.metronome.count_in,
                        volume: self.metronome.volume,
                    });
            }
            StudioTransportAction::OpenCommandPalette => {
                self.command_palette_open_count =
                    self.command_palette_open_count.saturating_add(1);
                self.status_bar.status_hint = COPY_STATUS_COMMAND_PALETTE.to_string();
                self.pending_events
                    .push(StudioTransportEvent::CommandPaletteRequested);
            }
            StudioTransportAction::OpenPerfDetail => {
                self.perf_detail_open_count = self.perf_detail_open_count.saturating_add(1);
                self.status_bar.status_hint = COPY_STATUS_PERF_DETAIL.to_string();
                self.pending_events
                    .push(StudioTransportEvent::PerfDetailRequested);
            }
            StudioTransportAction::SetTheme(theme) => {
                if self.theme == theme {
                    return false;
                }
                self.theme = theme;
            }
        }
        self.revision = self.revision.saturating_add(1);
        true
    }
}

pub fn apply_studio_transport_action<A: Application>(
    state: &mut StudioTransportState,
    runtime: &mut AppRuntime<A>,
    action: StudioTransportAction,
) -> bool {
    let changed = state.apply_action(action);
    if changed {
        runtime.invalidate();
    }
    changed
}
