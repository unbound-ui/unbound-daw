use super::model::{CourseSnapshot, StepAssertion};

pub fn evaluate_assertion(assertion: &StepAssertion, snapshot: &CourseSnapshot) -> Option<String> {
    match assertion {
        StepAssertion::TrackCountAtLeast { min_tracks } => {
            if snapshot.track_count >= *min_tracks {
                None
            } else {
                Some(format!(
                    "音轨数量不足：当前 {}，要求至少 {}",
                    snapshot.track_count, min_tracks
                ))
            }
        }
        StepAssertion::TrackCountEquals { expected } => {
            if snapshot.track_count == *expected {
                None
            } else {
                Some(format!(
                    "音轨数量不匹配：当前 {}，要求等于 {}",
                    snapshot.track_count, expected
                ))
            }
        }
        StepAssertion::TempoWithin { min_bpm, max_bpm } => {
            if snapshot.bpm >= *min_bpm && snapshot.bpm <= *max_bpm {
                None
            } else {
                Some(format!(
                    "工程速度超出范围：当前 {}，要求区间 {} 至 {}",
                    snapshot.bpm, min_bpm, max_bpm
                ))
            }
        }
        StepAssertion::SampleRateEquals { expected_hz } => {
            if snapshot.sample_rate_hz == *expected_hz {
                None
            } else {
                Some(format!(
                    "采样率不匹配：当前 {} 赫兹，要求 {} 赫兹",
                    snapshot.sample_rate_hz, expected_hz
                ))
            }
        }
        StepAssertion::BusGainWithinDb {
            bus_id,
            min_db_milli,
            max_db_milli,
        } => match snapshot.bus_gains_db_milli.get(bus_id) {
            Some(actual) if *actual >= *min_db_milli && *actual <= *max_db_milli => None,
            Some(actual) => Some(format!(
                "总线 {bus_id} 增益超出范围：当前 {actual} 毫分贝，要求区间 {min_db_milli} 至 {max_db_milli} 毫分贝"
            )),
            None => Some(format!("未找到目标总线：{bus_id}")),
        },
        StepAssertion::PluginInserted {
            track_id,
            plugin_id,
        } => {
            let inserted = snapshot
                .inserted_plugins
                .get(track_id)
                .is_some_and(|set| set.contains(plugin_id));
            if inserted {
                None
            } else {
                Some(format!("音轨 {track_id} 未挂载插件：{plugin_id}"))
            }
        }
        StepAssertion::FlagEnabled { key } => {
            if snapshot.flags.contains(key) {
                None
            } else {
                Some(format!("状态开关未启用：{key}"))
            }
        }
        StepAssertion::ParameterWithin {
            target,
            min_milli,
            max_milli,
        } => match snapshot.params_milli.get(target) {
            Some(actual) if *actual >= *min_milli && *actual <= *max_milli => None,
            Some(actual) => Some(format!(
                "参数 {target} 超出范围：当前 {actual}，要求区间 {min_milli} 至 {max_milli}"
            )),
            None => Some(format!("未找到目标参数：{target}")),
        },
    }
}
