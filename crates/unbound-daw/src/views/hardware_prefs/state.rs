use unbound_app::prelude::{AppRuntime, Application};
use unbound_daw_audio::hardware_prefs::{
    AudioDeviceInventory, HardwarePrefsConfig, HardwarePrefsManager, HardwarePrefsSnapshot,
    TransportStateSnapshot, compute_latency_breakdown,
};
use unbound_ui::theme::ThemeKind;

use crate::views::hardware_prefs::a11y::HardwarePrefsFocusRing;
use crate::views::hardware_prefs::copy::{
    COPY_HW_RECOVERY_NOTICE, COPY_HW_ROLLBACK_PREFIX, COPY_HW_STATUS_READY,
    COPY_HW_STATUS_REFRESHED, COPY_HW_STATUS_RESET, COPY_HW_STATUS_SAVED, COPY_HW_STATUS_TONE_DONE,
};
use crate::views::hardware_prefs::types::{
    HardwarePrefsNavKey, HardwarePrefsViewAction, HardwarePrefsViewEvent, KEY_HW_PREFS_REFRESH_BTN,
    KEY_HW_PREFS_RESET_BTN, KEY_HW_PREFS_SAVE_BTN, KEY_HW_PREFS_TONE_TRIGGER_BTN,
};

#[derive(Debug, Clone)]
pub struct HardwarePrefsViewState {
    pub theme: ThemeKind,
    pub snapshot: HardwarePrefsSnapshot,
    pub focus_ring: HardwarePrefsFocusRing,
    pub status_message: String,
    pub revision: u64,
    pending_events: Vec<HardwarePrefsViewEvent>,
}

impl Default for HardwarePrefsViewState {
    fn default() -> Self {
        let snapshot = HardwarePrefsManager::new_virtual(None)
            .map(|manager| manager.snapshot(0))
            .unwrap_or_else(|_| {
                let config = HardwarePrefsConfig::default();
                let latency = compute_latency_breakdown(
                    config.audio.sample_rate,
                    config.audio.buffer_frames,
                    0,
                    0,
                );
                HardwarePrefsSnapshot {
                    config,
                    inventory: AudioDeviceInventory::default(),
                    latency,
                    midi_ports: Vec::new(),
                    test_tone_active: false,
                    test_tone_last_peak_linear: 0.0,
                    last_measurement: None,
                    last_rollback: None,
                    startup_recovery: None,
                    transport: TransportStateSnapshot::default(),
                }
            });
        Self::from_snapshot(ThemeKind::Dark, snapshot)
    }
}

impl HardwarePrefsViewState {
    pub fn from_snapshot(theme: ThemeKind, snapshot: HardwarePrefsSnapshot) -> Self {
        let status_message = if snapshot.last_rollback.is_some() {
            COPY_HW_ROLLBACK_PREFIX.to_owned()
        } else if snapshot.startup_recovery.is_some() {
            COPY_HW_RECOVERY_NOTICE.to_owned()
        } else {
            COPY_HW_STATUS_READY.to_owned()
        };
        Self {
            theme,
            snapshot,
            focus_ring: HardwarePrefsFocusRing::default(),
            status_message,
            revision: 0,
            pending_events: Vec::new(),
        }
    }

    pub fn sync_snapshot(&mut self, snapshot: HardwarePrefsSnapshot) {
        if snapshot.last_rollback.is_some() {
            self.status_message = COPY_HW_ROLLBACK_PREFIX.to_owned();
        }
        self.snapshot = snapshot;
        self.revision = self.revision.saturating_add(1);
    }

    pub fn drain_events(&mut self) -> Vec<HardwarePrefsViewEvent> {
        std::mem::take(&mut self.pending_events)
    }

    pub fn apply_action(&mut self, action: HardwarePrefsViewAction) -> bool {
        match action {
            HardwarePrefsViewAction::RefreshDevices => {
                self.status_message = COPY_HW_STATUS_REFRESHED.to_owned();
                self.pending_events
                    .push(HardwarePrefsViewEvent::RefreshDevicesRequested);
            }
            HardwarePrefsViewAction::SelectOutputDevice(device_id) => {
                self.pending_events
                    .push(HardwarePrefsViewEvent::OutputDeviceSelected(device_id));
            }
            HardwarePrefsViewAction::SelectInputDevice(device_id) => {
                self.pending_events
                    .push(HardwarePrefsViewEvent::InputDeviceSelected(device_id));
            }
            HardwarePrefsViewAction::SelectSampleRate(rate) => {
                self.pending_events
                    .push(HardwarePrefsViewEvent::SampleRateSelected(rate.as_hz()));
            }
            HardwarePrefsViewAction::SelectBufferFrames(frames) => {
                self.pending_events
                    .push(HardwarePrefsViewEvent::BufferFramesSelected(
                        frames.as_frames(),
                    ));
            }
            HardwarePrefsViewAction::ToggleMidiPort(port_id) => {
                let current_enabled = self
                    .snapshot
                    .midi_ports
                    .iter()
                    .find(|p| p.port_id == port_id)
                    .is_some_and(|p| p.enabled);
                self.pending_events
                    .push(HardwarePrefsViewEvent::MidiPortToggled {
                        port_id,
                        enabled: !current_enabled,
                    });
            }
            HardwarePrefsViewAction::TriggerCalibrationTone => {
                self.status_message = COPY_HW_STATUS_TONE_DONE.to_owned();
                self.pending_events
                    .push(HardwarePrefsViewEvent::CalibrationToneTriggered);
            }
            HardwarePrefsViewAction::SavePreferences => {
                self.status_message = COPY_HW_STATUS_SAVED.to_owned();
                self.pending_events
                    .push(HardwarePrefsViewEvent::SaveRequested);
            }
            HardwarePrefsViewAction::ResetPreferences => {
                self.status_message = COPY_HW_STATUS_RESET.to_owned();
                self.pending_events
                    .push(HardwarePrefsViewEvent::ResetRequested);
            }
            HardwarePrefsViewAction::FocusWidget(widget_key) => {
                if !self.focus_ring.focus_widget(widget_key) {
                    return false;
                }
            }
            HardwarePrefsViewAction::NavigateFocus(nav) => {
                let active = self.focus_ring.navigate(nav);
                if matches!(nav, HardwarePrefsNavKey::Enter | HardwarePrefsNavKey::Space)
                    && let Some(key) = active
                {
                    match key {
                        KEY_HW_PREFS_REFRESH_BTN => {
                            self.status_message = COPY_HW_STATUS_REFRESHED.to_owned();
                            self.pending_events
                                .push(HardwarePrefsViewEvent::RefreshDevicesRequested);
                        }
                        KEY_HW_PREFS_TONE_TRIGGER_BTN => {
                            self.status_message = COPY_HW_STATUS_TONE_DONE.to_owned();
                            self.pending_events
                                .push(HardwarePrefsViewEvent::CalibrationToneTriggered);
                        }
                        KEY_HW_PREFS_SAVE_BTN => {
                            self.status_message = COPY_HW_STATUS_SAVED.to_owned();
                            self.pending_events
                                .push(HardwarePrefsViewEvent::SaveRequested);
                        }
                        KEY_HW_PREFS_RESET_BTN => {
                            self.status_message = COPY_HW_STATUS_RESET.to_owned();
                            self.pending_events
                                .push(HardwarePrefsViewEvent::ResetRequested);
                        }
                        _ => {}
                    }
                }
            }
        }
        self.revision = self.revision.saturating_add(1);
        true
    }
}

pub fn apply_hardware_prefs_action<A: Application>(
    state: &mut HardwarePrefsViewState,
    runtime: &mut AppRuntime<A>,
    action: HardwarePrefsViewAction,
) -> bool {
    let changed = state.apply_action(action);
    if changed {
        runtime.invalidate();
    }
    changed
}
