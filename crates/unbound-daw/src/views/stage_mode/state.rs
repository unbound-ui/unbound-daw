use crate::views::stage_mode::copy::{
    COPY_LOCK_BLOCKED_NOTICE, COPY_LOCKED_NOTICE, COPY_PANIC_EXECUTED_NOTICE, COPY_UNLOCKED_NOTICE,
};
use crate::views::stage_mode::lock_guard::StageLockGuard;
use crate::views::stage_mode::setlist::SetlistState;
use crate::views::stage_mode::types::{
    DestructiveStageCommand, STAGE_MACRO_COUNT, StageCommandOutcome, StageCpuAlertLevel,
    StageMacroSlot, StageMeterSnapshot, StageModeAction, StageTransportReadout, StageVisualTheme,
};

#[derive(Debug, Clone, PartialEq)]
pub struct StageModeState {
    pub visual_theme: StageVisualTheme,
    pub setlist: SetlistState,
    pub lock_guard: StageLockGuard,
    pub transport: StageTransportReadout,
    pub meter: StageMeterSnapshot,
    pub macros: [StageMacroSlot; STAGE_MACRO_COUNT],
    pub master_muted: bool,
    pub master_limiter_enabled: bool,
    pub all_notes_off_count: u32,
    pub status_notice: String,
}

impl Default for StageModeState {
    fn default() -> Self {
        Self::new(StageVisualTheme::DarkStage)
    }
}

impl StageModeState {
    pub fn new(visual_theme: StageVisualTheme) -> Self {
        let setlist = SetlistState::default_stage_setlist();
        let mut transport = StageTransportReadout::default();
        if let Some(song) = setlist.current_song() {
            transport.bpm_milli = song.bpm_milli;
            transport.time_sig_num = song.time_sig_num;
            transport.time_sig_den = song.time_sig_den;
        }
        Self {
            visual_theme,
            setlist,
            lock_guard: StageLockGuard::default(),
            transport,
            meter: StageMeterSnapshot::default(),
            macros: default_stage_macros(),
            master_muted: false,
            master_limiter_enabled: true,
            all_notes_off_count: 0,
            status_notice: COPY_LOCKED_NOTICE.to_string(),
        }
    }

    pub fn cpu_alert_level(&self) -> StageCpuAlertLevel {
        StageCpuAlertLevel::from_percent(self.meter.cpu_load_percent)
    }

    pub fn sync_transport_from_current_song(&mut self) {
        if let Some(song) = self.setlist.current_song() {
            self.transport.bpm_milli = song.bpm_milli;
            self.transport.time_sig_num = song.time_sig_num;
            self.transport.time_sig_den = song.time_sig_den;
            self.transport.bar = 1;
            self.transport.beat = 1;
            self.transport.sixteenth = 1;
            self.transport.elapsed_secs = 0.0;
            self.transport.next_transition_beats = song
                .scenes
                .get(self.setlist.active_scene_index)
                .map_or(16, |scene| {
                    u32::from(scene.bars) * u32::from(song.time_sig_num)
                });
            self.transport.total_transition_beats = self.transport.next_transition_beats.max(4);
        }
    }

    pub fn ingest_telemetry(&mut self, incoming: StageMeterSnapshot) {
        let prev_l_hold = self.meter.left_hold_db;
        let prev_r_hold = self.meter.right_hold_db;
        let prev_l_clip = self.meter.left_clipped;
        let prev_r_clip = self.meter.right_clipped;

        self.meter = StageMeterSnapshot {
            left_peak_db: incoming.left_peak_db.clamp(-96.0, 6.0),
            right_peak_db: incoming.right_peak_db.clamp(-96.0, 6.0),
            left_rms_db: incoming.left_rms_db.clamp(-96.0, 6.0),
            right_rms_db: incoming.right_rms_db.clamp(-96.0, 6.0),
            left_hold_db: prev_l_hold.max(incoming.left_peak_db).clamp(-96.0, 6.0),
            right_hold_db: prev_r_hold.max(incoming.right_peak_db).clamp(-96.0, 6.0),
            left_clipped: prev_l_clip || incoming.left_clipped || incoming.left_peak_db >= 0.0,
            right_clipped: prev_r_clip || incoming.right_clipped || incoming.right_peak_db >= 0.0,
            cpu_load_percent: incoming.cpu_load_percent.clamp(0.0, 100.0),
            xrun_count: incoming.xrun_count,
        };
    }

    pub fn apply_action(&mut self, action: StageModeAction) -> StageCommandOutcome {
        match action {
            StageModeAction::TogglePlay => {
                self.transport.playing = !self.transport.playing;
                StageCommandOutcome::Executed
            }
            StageModeAction::Stop => {
                self.transport.playing = false;
                self.transport.bar = 1;
                self.transport.beat = 1;
                self.transport.sixteenth = 1;
                self.transport.elapsed_secs = 0.0;
                StageCommandOutcome::Executed
            }
            StageModeAction::PrevSong => {
                if self.setlist.step_prev() {
                    self.sync_transport_from_current_song();
                    StageCommandOutcome::Executed
                } else {
                    StageCommandOutcome::Ignored
                }
            }
            StageModeAction::NextSong => {
                if self.setlist.advance_next() {
                    self.sync_transport_from_current_song();
                    StageCommandOutcome::Executed
                } else {
                    StageCommandOutcome::Ignored
                }
            }
            StageModeAction::SelectSong(idx) => {
                if self.setlist.select_index(idx) {
                    self.sync_transport_from_current_song();
                    StageCommandOutcome::Executed
                } else {
                    StageCommandOutcome::Ignored
                }
            }
            StageModeAction::ToggleSkipSong(idx) => {
                if !self
                    .lock_guard
                    .guard_destructive(DestructiveStageCommand::ReorderSetlist)
                {
                    self.status_notice = COPY_LOCK_BLOCKED_NOTICE.to_string();
                    return StageCommandOutcome::BlockedByStageLock(
                        DestructiveStageCommand::ReorderSetlist,
                    );
                }
                if self.setlist.toggle_skip(idx) {
                    StageCommandOutcome::Executed
                } else {
                    StageCommandOutcome::Ignored
                }
            }
            StageModeAction::ReorderSong { from, to } => {
                if !self
                    .lock_guard
                    .guard_destructive(DestructiveStageCommand::ReorderSetlist)
                {
                    self.status_notice = COPY_LOCK_BLOCKED_NOTICE.to_string();
                    return StageCommandOutcome::BlockedByStageLock(
                        DestructiveStageCommand::ReorderSetlist,
                    );
                }
                if self.setlist.reorder(from, to) {
                    StageCommandOutcome::Executed
                } else {
                    StageCommandOutcome::Ignored
                }
            }
            StageModeAction::TriggerScene(scene_idx) => {
                if self.setlist.trigger_scene(scene_idx) {
                    if let Some(song) = self.setlist.current_song()
                        && let Some(scene) = song.scenes.get(scene_idx)
                    {
                        let beats = u32::from(scene.bars) * u32::from(song.time_sig_num);
                        self.transport.next_transition_beats = beats;
                        self.transport.total_transition_beats = beats.max(4);
                    }
                    StageCommandOutcome::Executed
                } else {
                    StageCommandOutcome::Ignored
                }
            }
            StageModeAction::SetMacroNorm { slot, value } => {
                if let Some(macro_slot) = self.macros.get_mut(slot)
                    && macro_slot.set_norm(value)
                {
                    StageCommandOutcome::Executed
                } else {
                    StageCommandOutcome::Ignored
                }
            }
            StageModeAction::NudgeMacro { slot, delta } => {
                if let Some(macro_slot) = self.macros.get_mut(slot)
                    && macro_slot.nudge(delta)
                {
                    StageCommandOutcome::Executed
                } else {
                    StageCommandOutcome::Ignored
                }
            }
            StageModeAction::ResetMacro(slot) => {
                if let Some(macro_slot) = self.macros.get_mut(slot)
                    && macro_slot.reset()
                {
                    StageCommandOutcome::Executed
                } else {
                    StageCommandOutcome::Ignored
                }
            }
            StageModeAction::ToggleMasterMute => {
                self.master_muted = !self.master_muted;
                StageCommandOutcome::Executed
            }
            StageModeAction::ToggleMasterLimiter => {
                self.master_limiter_enabled = !self.master_limiter_enabled;
                StageCommandOutcome::Executed
            }
            StageModeAction::TriggerAllNotesOff => {
                self.all_notes_off_count = self.all_notes_off_count.saturating_add(1);
                self.status_notice = COPY_PANIC_EXECUTED_NOTICE.to_string();
                StageCommandOutcome::Executed
            }
            StageModeAction::ClearMeterClips => {
                self.meter.left_clipped = false;
                self.meter.right_clipped = false;
                self.meter.left_hold_db = self.meter.left_peak_db;
                self.meter.right_hold_db = self.meter.right_peak_db;
                StageCommandOutcome::Executed
            }
            StageModeAction::EngageStageLock => {
                if self.lock_guard.engage() {
                    self.status_notice = COPY_LOCKED_NOTICE.to_string();
                    StageCommandOutcome::Executed
                } else {
                    StageCommandOutcome::Ignored
                }
            }
            StageModeAction::BeginUnlockHold => {
                if self.lock_guard.begin_hold() {
                    StageCommandOutcome::Executed
                } else {
                    StageCommandOutcome::Ignored
                }
            }
            StageModeAction::TickUnlockHold { delta_ms } => {
                if self.lock_guard.tick_hold(delta_ms) {
                    self.status_notice = COPY_UNLOCKED_NOTICE.to_string();
                    StageCommandOutcome::Executed
                } else {
                    StageCommandOutcome::Ignored
                }
            }
            StageModeAction::CancelUnlockHold => {
                if self.lock_guard.cancel_hold() {
                    StageCommandOutcome::Executed
                } else {
                    StageCommandOutcome::Ignored
                }
            }
            StageModeAction::ForceUnlockShortcut => {
                if self.lock_guard.force_unlock_shortcut() {
                    self.status_notice = COPY_UNLOCKED_NOTICE.to_string();
                    StageCommandOutcome::Executed
                } else {
                    StageCommandOutcome::Ignored
                }
            }
            StageModeAction::RequestDestructive(cmd) => {
                if self.lock_guard.guard_destructive(cmd) {
                    StageCommandOutcome::Executed
                } else {
                    self.status_notice = COPY_LOCK_BLOCKED_NOTICE.to_string();
                    StageCommandOutcome::BlockedByStageLock(cmd)
                }
            }
            StageModeAction::SetVisualTheme(theme) => {
                if self.visual_theme == theme {
                    StageCommandOutcome::Ignored
                } else {
                    self.visual_theme = theme;
                    StageCommandOutcome::Executed
                }
            }
            StageModeAction::CycleVisualTheme => {
                self.visual_theme = self.visual_theme.next();
                StageCommandOutcome::Executed
            }
        }
    }
}

pub fn default_stage_macros() -> [StageMacroSlot; STAGE_MACRO_COUNT] {
    [
        StageMacroSlot::new(0, "滤波明度", "主合成器", 0.72, 0.50),
        StageMacroSlot::new(1, "混响空间", "发送总线", 0.44, 0.35),
        StageMacroSlot::new(2, "延迟反馈", "主音轨道", 0.32, 0.25),
        StageMacroSlot::new(3, "主音激励", "主旋律组", 0.64, 0.50),
        StageMacroSlot::new(4, "低频冲击", "鼓组贝斯", 0.78, 0.65),
        StageMacroSlot::new(5, "副歌宽度", "立体声场", 0.58, 0.50),
        StageMacroSlot::new(6, "人声空气", "人声高频", 0.62, 0.50),
        StageMacroSlot::new(7, "过渡扫频", "效果总线", 0.18, 0.00),
    ]
}
