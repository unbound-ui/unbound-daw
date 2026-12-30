use std::time::Instant;

use crate::driver_self_heal::types::{
    AudioDriverCandidate, DriverFallbackPlan, DriverHealAttemptStatus, DriverHealStepRecord,
    DriverHealTier, NULL_CLOCK_BUFFER_FRAMES, NULL_CLOCK_SAMPLE_RATE_HZ, PreferredDriverProfile,
    RtDriverEvent, RtHealTransitionState, SAFE_RELAXED_BUFFER_FRAMES, SAFE_RELAXED_SAMPLE_RATES,
};

pub struct DriverSelfHealPlanner;

impl DriverSelfHealPlanner {
    #[must_use]
    pub fn plan_startup_heal(
        profile: &PreferredDriverProfile,
        candidates: &[AudioDriverCandidate],
    ) -> DriverFallbackPlan {
        let start = Instant::now();
        let mut attempts = Vec::with_capacity(4);

        if let Some(pref_id) = &profile.preferred_device_id {
            if let Some(dev) = candidates.iter().find(|c| &c.device_id == pref_id) {
                if !dev.available {
                    attempts.push(DriverHealStepRecord {
                        tier: DriverHealTier::Tier1PreferredHardware,
                        device_id: Some(dev.device_id.clone()),
                        sample_rate_hz: profile.sample_rate_hz,
                        buffer_frames: profile.buffer_frames,
                        status: DriverHealAttemptStatus::FailedDeviceUnavailable,
                    });
                } else if !dev.exclusive_conflict
                    && dev.supported_sample_rates.contains(&profile.sample_rate_hz)
                    && dev.supported_buffer_sizes.contains(&profile.buffer_frames)
                {
                    attempts.push(DriverHealStepRecord {
                        tier: DriverHealTier::Tier1PreferredHardware,
                        device_id: Some(dev.device_id.clone()),
                        sample_rate_hz: profile.sample_rate_hz,
                        buffer_frames: profile.buffer_frames,
                        status: DriverHealAttemptStatus::Succeeded,
                    });
                    return DriverFallbackPlan {
                        selected_tier: DriverHealTier::Tier1PreferredHardware,
                        active_device_id: Some(dev.device_id.clone()),
                        active_display_name: Some(dev.display_name.clone()),
                        sample_rate_hz: profile.sample_rate_hz,
                        buffer_frames: profile.buffer_frames,
                        using_null_clock: false,
                        attempts,
                        decision_elapsed_us: elapsed_us(start),
                    };
                } else {
                    let status = if dev.exclusive_conflict {
                        DriverHealAttemptStatus::FailedExclusiveMode
                    } else {
                        DriverHealAttemptStatus::FailedSampleRateUnsupported
                    };
                    attempts.push(DriverHealStepRecord {
                        tier: DriverHealTier::Tier1PreferredHardware,
                        device_id: Some(dev.device_id.clone()),
                        sample_rate_hz: profile.sample_rate_hz,
                        buffer_frames: profile.buffer_frames,
                        status,
                    });

                    if let Some((rate, buf)) = pick_relaxed_params(dev) {
                        attempts.push(DriverHealStepRecord {
                            tier: DriverHealTier::Tier2RelaxedSampleRateBuffer,
                            device_id: Some(dev.device_id.clone()),
                            sample_rate_hz: rate,
                            buffer_frames: buf,
                            status: DriverHealAttemptStatus::Succeeded,
                        });
                        return DriverFallbackPlan {
                            selected_tier: DriverHealTier::Tier2RelaxedSampleRateBuffer,
                            active_device_id: Some(dev.device_id.clone()),
                            active_display_name: Some(dev.display_name.clone()),
                            sample_rate_hz: rate,
                            buffer_frames: buf,
                            using_null_clock: false,
                            attempts,
                            decision_elapsed_us: elapsed_us(start),
                        };
                    }
                    attempts.push(DriverHealStepRecord {
                        tier: DriverHealTier::Tier2RelaxedSampleRateBuffer,
                        device_id: Some(dev.device_id.clone()),
                        sample_rate_hz: SAFE_RELAXED_SAMPLE_RATES[0],
                        buffer_frames: SAFE_RELAXED_BUFFER_FRAMES,
                        status: DriverHealAttemptStatus::FailedSampleRateUnsupported,
                    });
                }
            } else {
                attempts.push(DriverHealStepRecord {
                    tier: DriverHealTier::Tier1PreferredHardware,
                    device_id: Some(pref_id.clone()),
                    sample_rate_hz: profile.sample_rate_hz,
                    buffer_frames: profile.buffer_frames,
                    status: DriverHealAttemptStatus::FailedDeviceUnavailable,
                });
            }
        }

        if let Some(default_dev) = candidates
            .iter()
            .find(|c| c.available && c.is_default)
            .or_else(|| candidates.iter().find(|c| c.available))
        {
            if let Some((rate, buf)) = pick_relaxed_params(default_dev) {
                attempts.push(DriverHealStepRecord {
                    tier: DriverHealTier::Tier3SystemDefaultDevice,
                    device_id: Some(default_dev.device_id.clone()),
                    sample_rate_hz: rate,
                    buffer_frames: buf,
                    status: DriverHealAttemptStatus::Succeeded,
                });
                return DriverFallbackPlan {
                    selected_tier: DriverHealTier::Tier3SystemDefaultDevice,
                    active_device_id: Some(default_dev.device_id.clone()),
                    active_display_name: Some(default_dev.display_name.clone()),
                    sample_rate_hz: rate,
                    buffer_frames: buf,
                    using_null_clock: false,
                    attempts,
                    decision_elapsed_us: elapsed_us(start),
                };
            }
            attempts.push(DriverHealStepRecord {
                tier: DriverHealTier::Tier3SystemDefaultDevice,
                device_id: Some(default_dev.device_id.clone()),
                sample_rate_hz: SAFE_RELAXED_SAMPLE_RATES[0],
                buffer_frames: SAFE_RELAXED_BUFFER_FRAMES,
                status: DriverHealAttemptStatus::FailedStreamError,
            });
        } else {
            attempts.push(DriverHealStepRecord {
                tier: DriverHealTier::Tier3SystemDefaultDevice,
                device_id: None,
                sample_rate_hz: SAFE_RELAXED_SAMPLE_RATES[0],
                buffer_frames: SAFE_RELAXED_BUFFER_FRAMES,
                status: DriverHealAttemptStatus::FailedDeviceUnavailable,
            });
        }

        attempts.push(DriverHealStepRecord {
            tier: DriverHealTier::Tier4SafeNullClock,
            device_id: None,
            sample_rate_hz: NULL_CLOCK_SAMPLE_RATE_HZ,
            buffer_frames: NULL_CLOCK_BUFFER_FRAMES,
            status: DriverHealAttemptStatus::Succeeded,
        });

        DriverFallbackPlan {
            selected_tier: DriverHealTier::Tier4SafeNullClock,
            active_device_id: None,
            active_display_name: None,
            sample_rate_hz: NULL_CLOCK_SAMPLE_RATE_HZ,
            buffer_frames: NULL_CLOCK_BUFFER_FRAMES,
            using_null_clock: true,
            attempts,
            decision_elapsed_us: elapsed_us(start),
        }
    }

    pub const fn step_rt_self_heal(
        state: &mut RtHealTransitionState,
        event: RtDriverEvent,
    ) -> DriverHealTier {
        match event {
            RtDriverEvent::StreamHealthy => {
                state.fault_streak = 0;
            }
            RtDriverEvent::SampleRateConflict | RtDriverEvent::ExclusiveBlocked => {
                state.fault_streak = state.fault_streak.saturating_add(1);
                state.fallback_count = state.fallback_count.saturating_add(1);
                match state.current_tier {
                    DriverHealTier::Tier1PreferredHardware => {
                        state.current_tier = DriverHealTier::Tier2RelaxedSampleRateBuffer;
                        state.active_sample_rate_hz = SAFE_RELAXED_SAMPLE_RATES[0];
                        state.active_buffer_frames = SAFE_RELAXED_BUFFER_FRAMES;
                        state.null_clock_active = false;
                    }
                    DriverHealTier::Tier2RelaxedSampleRateBuffer => {
                        state.current_tier = DriverHealTier::Tier3SystemDefaultDevice;
                        state.active_sample_rate_hz = SAFE_RELAXED_SAMPLE_RATES[0];
                        state.active_buffer_frames = SAFE_RELAXED_BUFFER_FRAMES;
                        state.null_clock_active = false;
                    }
                    DriverHealTier::Tier3SystemDefaultDevice
                    | DriverHealTier::Tier4SafeNullClock => {
                        state.current_tier = DriverHealTier::Tier4SafeNullClock;
                        state.active_sample_rate_hz = NULL_CLOCK_SAMPLE_RATE_HZ;
                        state.active_buffer_frames = NULL_CLOCK_BUFFER_FRAMES;
                        state.null_clock_active = true;
                    }
                }
            }
            RtDriverEvent::DeviceRemoved => {
                state.hotplug_count = state.hotplug_count.saturating_add(1);
                state.fault_streak = state.fault_streak.saturating_add(1);
                state.fallback_count = state.fallback_count.saturating_add(1);
                match state.current_tier {
                    DriverHealTier::Tier1PreferredHardware
                    | DriverHealTier::Tier2RelaxedSampleRateBuffer => {
                        state.current_tier = DriverHealTier::Tier3SystemDefaultDevice;
                        state.active_sample_rate_hz = SAFE_RELAXED_SAMPLE_RATES[0];
                        state.active_buffer_frames = SAFE_RELAXED_BUFFER_FRAMES;
                        state.null_clock_active = false;
                    }
                    DriverHealTier::Tier3SystemDefaultDevice
                    | DriverHealTier::Tier4SafeNullClock => {
                        state.current_tier = DriverHealTier::Tier4SafeNullClock;
                        state.active_sample_rate_hz = NULL_CLOCK_SAMPLE_RATE_HZ;
                        state.active_buffer_frames = NULL_CLOCK_BUFFER_FRAMES;
                        state.null_clock_active = true;
                    }
                }
            }
            RtDriverEvent::DefaultDeviceReady {
                sample_rate_hz,
                buffer_frames,
            } => {
                state.hotplug_count = state.hotplug_count.saturating_add(1);
                state.current_tier = DriverHealTier::Tier3SystemDefaultDevice;
                state.active_sample_rate_hz = sample_rate_hz;
                state.active_buffer_frames = buffer_frames;
                state.null_clock_active = false;
                state.fault_streak = 0;
            }
            RtDriverEvent::PreferredDeviceRestored {
                sample_rate_hz,
                buffer_frames,
            } => {
                state.hotplug_count = state.hotplug_count.saturating_add(1);
                state.current_tier = DriverHealTier::Tier1PreferredHardware;
                state.active_sample_rate_hz = sample_rate_hz;
                state.active_buffer_frames = buffer_frames;
                state.null_clock_active = false;
                state.fault_streak = 0;
            }
        }
        state.current_tier
    }
}

fn pick_relaxed_params(dev: &AudioDriverCandidate) -> Option<(u32, u32)> {
    let rate = SAFE_RELAXED_SAMPLE_RATES
        .iter()
        .copied()
        .find(|r| dev.supported_sample_rates.contains(r))
        .or_else(|| dev.supported_sample_rates.first().copied())?;
    let buf = if dev
        .supported_buffer_sizes
        .contains(&SAFE_RELAXED_BUFFER_FRAMES)
    {
        SAFE_RELAXED_BUFFER_FRAMES
    } else {
        dev.supported_buffer_sizes
            .iter()
            .copied()
            .max()
            .unwrap_or(SAFE_RELAXED_BUFFER_FRAMES)
    };
    Some((rate, buf))
}

fn elapsed_us(start: Instant) -> u64 {
    u64::try_from(start.elapsed().as_micros()).unwrap_or(u64::MAX)
}
