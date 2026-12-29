use unbound_ui::theme::ThemeKind;

use crate::app::DawAppState;
use crate::bridge::{EngineStatus, LOOP_LENGTH_TICKS, TransportState};
use crate::views::meters::WorkspaceTelemetry;
use crate::views::studio_transport::metronome::{CountInBars, MetronomeState};
use crate::views::studio_transport::tap_tempo::{
    TAP_TEMPO_MAX_BPM_MILLI, TAP_TEMPO_MIN_BPM_MILLI, TapTempoEngine,
};
use crate::views::studio_transport::timecode::{
    DualTimecodeReadout, MusicalTimecode, TimebaseDisplayPriority,
};

pub const STUDIO_NARROW_VIEWPORT_PX: f32 = 1080.0;
pub const DEFAULT_STUDIO_BUFFER_FRAMES: u32 = 256;
pub const LOAD_WARNING_THRESHOLD_PERCENT: f32 = 60.0;
pub const LOAD_CRITICAL_THRESHOLD_PERCENT: f32 = 85.0;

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

pub const KEY_STUDIO_TRANSPORT_BAR: u64 = studio_transport_key("studio_transport_bar");
pub const KEY_STUDIO_PLAYBACK_GROUP: u64 = studio_transport_key("studio_playback_group");
pub const KEY_STUDIO_LCD_GROUP: u64 = studio_transport_key("studio_lcd_group");
pub const KEY_STUDIO_LCD_CANVAS: u64 = studio_transport_key("studio_lcd_canvas");
pub const KEY_STUDIO_LCD_TOGGLE_BTN: u64 = studio_transport_key("studio_lcd_toggle_btn");
pub const KEY_STUDIO_TEMPO_GROUP: u64 = studio_transport_key("studio_tempo_group");
pub const KEY_STUDIO_METRONOME_GROUP: u64 = studio_transport_key("studio_metronome_group");

pub const KEY_STUDIO_RETURN_ZERO_BTN: u64 = studio_transport_key("studio_return_zero_btn");
pub const KEY_STUDIO_PLAY_BTN: u64 = studio_transport_key("studio_play_btn");
pub const KEY_STUDIO_STOP_BTN: u64 = studio_transport_key("studio_stop_btn");
pub const KEY_STUDIO_RECORD_BTN: u64 = studio_transport_key("studio_record_btn");
pub const KEY_STUDIO_LOOP_BTN: u64 = studio_transport_key("studio_loop_btn");

pub const KEY_STUDIO_BPM_DOWN_BTN: u64 = studio_transport_key("studio_bpm_down_btn");
pub const KEY_STUDIO_BPM_UP_BTN: u64 = studio_transport_key("studio_bpm_up_btn");
pub const KEY_STUDIO_TAP_TEMPO_BTN: u64 = studio_transport_key("studio_tap_tempo_btn");
pub const KEY_STUDIO_TAP_APPLY_BTN: u64 = studio_transport_key("studio_tap_apply_btn");
pub const KEY_STUDIO_TAP_RESET_BTN: u64 = studio_transport_key("studio_tap_reset_btn");

pub const KEY_STUDIO_METRONOME_TOGGLE_BTN: u64 =
    studio_transport_key("studio_metronome_toggle_btn");
pub const KEY_STUDIO_COUNT_IN_BTN: u64 = studio_transport_key("studio_count_in_btn");
pub const KEY_STUDIO_METRONOME_LED_CANVAS: u64 =
    studio_transport_key("studio_metronome_led_canvas");
pub const KEY_STUDIO_METRONOME_VOL_DOWN_BTN: u64 =
    studio_transport_key("studio_metronome_vol_down_btn");
pub const KEY_STUDIO_METRONOME_VOL_UP_BTN: u64 =
    studio_transport_key("studio_metronome_vol_up_btn");
pub const KEY_STUDIO_METRONOME_VOL_SLIDER: u64 =
    studio_transport_key("studio_metronome_vol_slider");

pub const KEY_STUDIO_STATUS_BAR: u64 = studio_transport_key("studio_status_bar");
pub const KEY_STUDIO_STATUS_AUDIO_CAPSULE: u64 =
    studio_transport_key("studio_status_audio_capsule");
pub const KEY_STUDIO_STATUS_SR_CAPSULE: u64 = studio_transport_key("studio_status_sr_capsule");
pub const KEY_STUDIO_STATUS_LOAD_CANVAS: u64 = studio_transport_key("studio_status_load_canvas");
pub const KEY_STUDIO_STATUS_VOICE_CAPSULE: u64 =
    studio_transport_key("studio_status_voice_capsule");
pub const KEY_STUDIO_STATUS_CMD_PALETTE_BTN: u64 =
    studio_transport_key("studio_status_cmd_palette_btn");
pub const KEY_STUDIO_STATUS_PERF_BTN: u64 = studio_transport_key("studio_status_perf_btn");

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LoadAlertTier {
    Normal,
    Warning,
    Critical,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StudioTransportAction {
    TogglePlay,
    Stop,
    ReturnToZero,
    ToggleLoop,
    ToggleRecord,
    AdjustBpmMilli(i32),
    SetBpmMilli(u32),
    ToggleTimebasePriority,
    TapTempo { now_ms: u64 },
    ApplyTapTempo,
    ResetTapTempo,
    ToggleMetronome,
    CycleCountIn,
    SetCountIn(CountInBars),
    SetMetronomeVolumePercent(u8),
    StepMetronomeVolume(i8),
    OpenCommandPalette,
    OpenPerformanceDetails,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct StudioTransportState {
    pub timebase_priority: TimebaseDisplayPriority,
    pub tap_tempo: TapTempoEngine,
    pub metronome: MetronomeState,
    pub last_applied_bpm_milli: Option<u32>,
    pub monotonic_clock_ms: u64,
}

impl StudioTransportState {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn advance_clock(&mut self, delta_ms: u64) {
        self.monotonic_clock_ms = self.monotonic_clock_ms.saturating_add(delta_ms);
        self.tap_tempo
            .tick_decay(self.monotonic_clock_ms, delta_ms as f32 / 1_000.0);
    }

    pub fn sync_metronome_from_tick(
        &mut self,
        playhead_tick: u64,
        numerator: u8,
        denominator: u8,
        is_playing: bool,
    ) {
        let pos = MusicalTimecode::from_tick(playhead_tick, numerator, denominator);
        self.metronome.sync_from_musical_position(&pos, is_playing);
    }

    pub fn apply_action(&mut self, action: StudioTransportAction) -> Option<StudioTransportAction> {
        match action {
            StudioTransportAction::ToggleTimebasePriority => {
                self.timebase_priority = self.timebase_priority.toggled();
                None
            }
            StudioTransportAction::TapTempo { now_ms } => {
                let effective_ms = if now_ms == 0 {
                    self.monotonic_clock_ms
                } else {
                    self.monotonic_clock_ms = now_ms;
                    now_ms
                };
                self.tap_tempo.register_tap(effective_ms);
                None
            }
            StudioTransportAction::ApplyTapTempo => {
                let bpm = self.tap_tempo.confirm_candidate()?;
                let clamped = bpm.clamp(TAP_TEMPO_MIN_BPM_MILLI, TAP_TEMPO_MAX_BPM_MILLI);
                self.last_applied_bpm_milli = Some(clamped);
                Some(StudioTransportAction::SetBpmMilli(clamped))
            }
            StudioTransportAction::ResetTapTempo => {
                self.tap_tempo.reset();
                None
            }
            StudioTransportAction::ToggleMetronome => {
                self.metronome.toggle_enabled();
                None
            }
            StudioTransportAction::CycleCountIn => {
                self.metronome.cycle_count_in();
                None
            }
            StudioTransportAction::SetCountIn(bars) => {
                self.metronome.set_count_in(bars);
                None
            }
            StudioTransportAction::SetMetronomeVolumePercent(pct) => {
                self.metronome.set_volume_percent(pct);
                None
            }
            StudioTransportAction::StepMetronomeVolume(delta) => {
                self.metronome.step_volume(delta);
                None
            }
            StudioTransportAction::SetBpmMilli(bpm) => {
                let clamped = bpm.clamp(TAP_TEMPO_MIN_BPM_MILLI, TAP_TEMPO_MAX_BPM_MILLI);
                self.last_applied_bpm_milli = Some(clamped);
                Some(StudioTransportAction::SetBpmMilli(clamped))
            }
            forwarded @ (StudioTransportAction::TogglePlay
            | StudioTransportAction::Stop
            | StudioTransportAction::ReturnToZero
            | StudioTransportAction::ToggleLoop
            | StudioTransportAction::ToggleRecord
            | StudioTransportAction::AdjustBpmMilli(_)
            | StudioTransportAction::OpenCommandPalette
            | StudioTransportAction::OpenPerformanceDetails) => Some(forwarded),
        }
    }

    pub fn build_readout(&self, props: &StudioTransportProps<'_>) -> DualTimecodeReadout {
        DualTimecodeReadout::compute(
            props.playhead_tick,
            props.bpm_milli,
            props.sample_rate_hz,
            props.time_sig_numerator,
            props.time_sig_denominator,
            props.loop_start_tick,
            props.loop_end_tick,
            props.loop_enabled,
            self.timebase_priority,
        )
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StudioTransportProps<'a> {
    pub transport: TransportState,
    pub loop_enabled: bool,
    pub is_recording: bool,
    pub playhead_tick: u64,
    pub loop_start_tick: u64,
    pub loop_end_tick: u64,
    pub bpm_milli: u32,
    pub sample_rate_hz: u32,
    pub time_sig_numerator: u8,
    pub time_sig_denominator: u8,
    pub theme: ThemeKind,
    pub viewport_width: f32,
    pub project_title: &'a str,
}

impl<'a> StudioTransportProps<'a> {
    pub fn from_app_state(
        app_state: &'a DawAppState,
        time_sig_numerator: u8,
        time_sig_denominator: u8,
        viewport_width: f32,
    ) -> Self {
        Self {
            transport: app_state.snapshot.transport,
            loop_enabled: app_state.snapshot.loop_enabled,
            is_recording: false,
            playhead_tick: app_state.snapshot.playhead_tick,
            loop_start_tick: 0,
            loop_end_tick: LOOP_LENGTH_TICKS,
            bpm_milli: app_state.snapshot.bpm_milli,
            sample_rate_hz: app_state.snapshot.sample_rate_hz,
            time_sig_numerator,
            time_sig_denominator,
            theme: app_state.theme,
            viewport_width,
            project_title: app_state.snapshot.project_name.as_str(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StudioStatusBarProps<'a> {
    pub engine_status: EngineStatus,
    pub audio_device_name: &'a str,
    pub sample_rate_hz: u32,
    pub buffer_frames: u32,
    pub cpu_load_percent: f32,
    pub xrun_count: u64,
    pub active_voices: u32,
    pub undo_depth: usize,
    pub redo_depth: usize,
    pub status_notice: Option<&'a str>,
    pub theme: ThemeKind,
    pub viewport_width: f32,
}

impl<'a> StudioStatusBarProps<'a> {
    pub fn from_app_state(
        app_state: &'a DawAppState,
        telemetry: Option<&WorkspaceTelemetry>,
        viewport_width: f32,
    ) -> Self {
        Self {
            engine_status: app_state.snapshot.status,
            audio_device_name: "默认音频输出",
            sample_rate_hz: app_state.snapshot.sample_rate_hz,
            buffer_frames: DEFAULT_STUDIO_BUFFER_FRAMES,
            cpu_load_percent: telemetry.map(|t| t.dsp_load_percent).unwrap_or(0.0),
            xrun_count: telemetry.map(|t| t.xrun_count).unwrap_or(0),
            active_voices: 0,
            undo_depth: app_state.snapshot.undo_depth,
            redo_depth: app_state.snapshot.redo_depth,
            status_notice: app_state.notice_message.as_deref(),
            theme: app_state.theme,
            viewport_width,
        }
    }
}
