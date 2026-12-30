use super::types::{
    DemoGuardMode, DemoPolicyError, DemoProtectionPolicy, GuardEventSegment, MAX_DURATION_MS,
    MAX_INTERVAL_MS, MAX_LEVEL_DBFS, MIN_CUTOFF_LIMIT_MS, MIN_DURATION_MS, MIN_INTERVAL_MS,
    MIN_LEVEL_DBFS, SILENCE_DROP_ATTENUATION_DB,
};

pub fn validate_policy(policy: &DemoProtectionPolicy) -> Result<(), DemoPolicyError> {
    if !policy.window.level_dbfs.is_finite()
        || policy.window.level_dbfs < MIN_LEVEL_DBFS
        || policy.window.level_dbfs > MAX_LEVEL_DBFS
    {
        return Err(DemoPolicyError::LevelOutOfRange);
    }

    if let Some(limit_ms) = policy.cutoff_limit_ms
        && limit_ms < MIN_CUTOFF_LIMIT_MS
    {
        return Err(DemoPolicyError::CutoffTooShort);
    }

    match policy.mode {
        DemoGuardMode::TailFadeCutoff => {
            let Some(limit_ms) = policy.cutoff_limit_ms else {
                return Err(DemoPolicyError::CutoffTooShort);
            };
            if policy.window.duration_ms < MIN_DURATION_MS
                || policy.window.duration_ms > MAX_DURATION_MS
                || policy.window.duration_ms > limit_ms
                || u32::from(policy.window.fade_ms) > policy.window.duration_ms
            {
                return Err(DemoPolicyError::InvalidDurationMs);
            }
            if policy.window.interval_ms != 0
                && (policy.window.interval_ms < MIN_INTERVAL_MS
                    || policy.window.interval_ms > MAX_INTERVAL_MS)
            {
                return Err(DemoPolicyError::InvalidIntervalMs);
            }
        }
        DemoGuardMode::PeriodicBeep
        | DemoGuardMode::PeriodicSilenceDrop
        | DemoGuardMode::WhiteNoiseBurst => {
            if policy.window.interval_ms < MIN_INTERVAL_MS
                || policy.window.interval_ms > MAX_INTERVAL_MS
            {
                return Err(DemoPolicyError::InvalidIntervalMs);
            }
            if policy.window.duration_ms < MIN_DURATION_MS
                || policy.window.duration_ms > MAX_DURATION_MS
                || policy.window.duration_ms >= policy.window.interval_ms
                || u32::from(policy.window.fade_ms) > policy.window.duration_ms
            {
                return Err(DemoPolicyError::InvalidDurationMs);
            }
        }
    }

    Ok(())
}

pub fn build_guard_schedule(
    policy: &DemoProtectionPolicy,
    sample_rate_hz: u32,
    total_samples: u64,
) -> Result<Vec<GuardEventSegment>, DemoPolicyError> {
    validate_policy(policy)?;

    if sample_rate_hz == 0 || total_samples == 0 {
        return Ok(Vec::new());
    }

    let attenuation_db = match policy.mode {
        DemoGuardMode::PeriodicBeep | DemoGuardMode::WhiteNoiseBurst => policy.window.level_dbfs,
        DemoGuardMode::PeriodicSilenceDrop | DemoGuardMode::TailFadeCutoff => {
            SILENCE_DROP_ATTENUATION_DB
        }
    };

    if policy.mode == DemoGuardMode::TailFadeCutoff {
        let Some(limit_ms) = policy.cutoff_limit_ms else {
            return Err(DemoPolicyError::CutoffTooShort);
        };
        let limit_samples = ms_to_samples(u64::from(limit_ms), sample_rate_hz);
        if limit_samples >= total_samples {
            return Ok(Vec::new());
        }
        let fade_samples = ms_to_samples(u64::from(policy.window.duration_ms), sample_rate_hz);
        let start_sample = limit_samples.saturating_sub(fade_samples);
        if start_sample >= total_samples {
            return Ok(Vec::new());
        }
        return Ok(vec![GuardEventSegment {
            start_sample,
            end_sample: total_samples,
            mode: DemoGuardMode::TailFadeCutoff,
            attenuation_db,
        }]);
    }

    let interval_samples = ms_to_samples(u64::from(policy.window.interval_ms), sample_rate_hz);
    let duration_samples = ms_to_samples(u64::from(policy.window.duration_ms), sample_rate_hz);
    if interval_samples == 0 {
        return Err(DemoPolicyError::InvalidIntervalMs);
    }
    if duration_samples == 0 {
        return Err(DemoPolicyError::InvalidDurationMs);
    }

    let active_limit_samples = policy
        .cutoff_limit_ms
        .map(|limit_ms| ms_to_samples(u64::from(limit_ms), sample_rate_hz).min(total_samples))
        .unwrap_or(total_samples);

    let mut segments = Vec::new();
    let mut cursor = interval_samples;
    while cursor < active_limit_samples {
        let end_sample = cursor
            .saturating_add(duration_samples)
            .min(active_limit_samples);
        if end_sample > cursor {
            segments.push(GuardEventSegment {
                start_sample: cursor,
                end_sample,
                mode: policy.mode,
                attenuation_db,
            });
        }
        cursor = match cursor.checked_add(interval_samples) {
            Some(next) => next,
            None => break,
        };
    }

    if let Some(limit_ms) = policy.cutoff_limit_ms {
        let limit_samples = ms_to_samples(u64::from(limit_ms), sample_rate_hz);
        if limit_samples < total_samples {
            segments.push(GuardEventSegment {
                start_sample: limit_samples,
                end_sample: total_samples,
                mode: DemoGuardMode::TailFadeCutoff,
                attenuation_db: SILENCE_DROP_ATTENUATION_DB,
            });
        }
    }

    Ok(segments)
}

pub fn is_isrc_exempt(policy: &DemoProtectionPolicy, isrc: &str) -> bool {
    let target = normalize_isrc(isrc);
    if target.is_empty() {
        return false;
    }
    policy
        .whitelist_isrc
        .iter()
        .any(|entry| normalize_isrc(entry) == target)
}

fn ms_to_samples(ms: u64, sample_rate_hz: u32) -> u64 {
    let scaled = (u128::from(ms) * u128::from(sample_rate_hz)) / 1_000u128;
    scaled.min(u128::from(u64::MAX)) as u64
}

fn normalize_isrc(raw: &str) -> String {
    raw.chars()
        .filter(|ch| !ch.is_whitespace() && *ch != '-')
        .map(|ch| ch.to_ascii_uppercase())
        .collect()
}
