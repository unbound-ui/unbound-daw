use std::collections::BTreeMap;

use crate::ifb_tally_cue_policy_model::serialize::compute_ifb_checksum;
use crate::ifb_tally_cue_policy_model::types::{
    IfbAlertSeverity, IfbArbitrationDecision, IfbChannelConfig, IfbInterruptSource,
    IfbPolicyError, IfbTallyAlert, IfbTallyPolicyPlan, InterlockPolicyKind, InterruptPriority,
    MAX_DUCK_DB_X10, MAX_IFB_CHANNELS, MIN_DUCK_DB_X10, StudioTallyState,
};

fn validate_duck_depth(duck_db_x10: i16) -> Result<(), IfbPolicyError> {
    if !(MIN_DUCK_DB_X10..=MAX_DUCK_DB_X10).contains(&duck_db_x10) {
        return Err(IfbPolicyError::InvalidDuckDepth { duck_db_x10 });
    }
    Ok(())
}

fn is_speaker_muted(channel: &IfbChannelConfig) -> bool {
    let muted_policy = matches!(
        channel.interlock_policy,
        InterlockPolicyKind::MuteSpeakerOnAir | InterlockPolicyKind::BlockNonEmergencyOnAir
    );
    muted_policy && (channel.active_tally == StudioTallyState::OnAirRed || channel.mic_live)
}

fn decide_channel(
    channel: &IfbChannelConfig,
    sources: &BTreeMap<String, IfbInterruptSource>,
) -> IfbArbitrationDecision {
    let on_air = channel.active_tally == StudioTallyState::OnAirRed;
    let block_non_emergency =
        on_air && channel.interlock_policy == InterlockPolicyKind::BlockNonEmergencyOnAir;
    let speaker_muted_by_tally = is_speaker_muted(channel);

    let mut winner: Option<&IfbInterruptSource> = None;
    let mut blocked_any = false;

    for source_id in &channel.allowed_interrupters {
        if let Some(source) = sources.get(source_id) {
            if !source.talk_pressed {
                continue;
            }
            if block_non_emergency && source.priority != InterruptPriority::EmergencyOverride {
                blocked_any = true;
                continue;
            }
            let replace = match winner {
                None => true,
                Some(current) => source.priority > current.priority,
            };
            if replace {
                winner = Some(source);
            }
        }
    }

    match winner {
        Some(source) => {
            let program_duck_db_x10 = if source.duck_depth_db_x10 < 0 {
                source.duck_depth_db_x10
            } else {
                channel.default_duck_db_x10
            };
            IfbArbitrationDecision {
                channel_id: channel.channel_id.clone(),
                winning_source_id: Some(source.source_id.clone()),
                winning_priority: source.priority,
                program_duck_db_x10,
                speaker_muted_by_tally,
                blocked_by_on_air_interlock: false,
            }
        }
        None => {
            let program_duck_db_x10 =
                if on_air && channel.interlock_policy == InterlockPolicyKind::DimSpeakerOnAir {
                    channel.default_duck_db_x10
                } else {
                    0
                };
            IfbArbitrationDecision {
                channel_id: channel.channel_id.clone(),
                winning_source_id: None,
                winning_priority: InterruptPriority::BackgroundProgram,
                program_duck_db_x10,
                speaker_muted_by_tally,
                blocked_by_on_air_interlock: blocked_any,
            }
        }
    }
}

fn tally_code(state: StudioTallyState) -> &'static str {
    match state {
        StudioTallyState::OffAir => "OffAir",
        StudioTallyState::PreviewGreen => "PreviewGreen",
        StudioTallyState::OnAirRed => "OnAirRed",
        StudioTallyState::RehearsalAmber => "RehearsalAmber",
    }
}

fn policy_code(policy: InterlockPolicyKind) -> &'static str {
    match policy {
        InterlockPolicyKind::AllowAll => "AllowAll",
        InterlockPolicyKind::MuteSpeakerOnAir => "MuteSpeakerOnAir",
        InterlockPolicyKind::DimSpeakerOnAir => "DimSpeakerOnAir",
        InterlockPolicyKind::BlockNonEmergencyOnAir => "BlockNonEmergencyOnAir",
    }
}

fn priority_code(priority: InterruptPriority) -> &'static str {
    match priority {
        InterruptPriority::BackgroundProgram => "BackgroundProgram",
        InterruptPriority::AssistantProducer => "AssistantProducer",
        InterruptPriority::FloorManager => "FloorManager",
        InterruptPriority::MainDirector => "MainDirector",
        InterruptPriority::EmergencyOverride => "EmergencyOverride",
    }
}

fn csv_escape(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        let escaped = field.replace('"', "\"\"");
        format!("\"{escaped}\"")
    } else {
        field.to_string()
    }
}

pub fn register_ifb_channel(
    plan: &mut IfbTallyPolicyPlan,
    channel: IfbChannelConfig,
) -> Result<(), IfbPolicyError> {
    if plan.channels.contains_key(&channel.channel_id) {
        return Err(IfbPolicyError::DuplicateChannel {
            channel_id: channel.channel_id,
        });
    }
    if plan.channels.len() >= MAX_IFB_CHANNELS {
        return Err(IfbPolicyError::ChannelLimitExceeded {
            limit: MAX_IFB_CHANNELS,
        });
    }
    validate_duck_depth(channel.default_duck_db_x10)?;
    for source_id in &channel.allowed_interrupters {
        if !plan.sources.contains_key(source_id) {
            return Err(IfbPolicyError::UnknownSource {
                source_id: source_id.clone(),
            });
        }
    }
    let key = channel.channel_id.clone();
    plan.channels.insert(key, channel);
    plan.checksum_fnv1a_64 = compute_ifb_checksum(plan);
    Ok(())
}

pub fn update_studio_tally(
    plan: &mut IfbTallyPolicyPlan,
    channel_id: &str,
    tally: StudioTallyState,
    mic_live: bool,
) -> Result<(), IfbPolicyError> {
    let channel = plan
        .channels
        .get_mut(channel_id)
        .ok_or_else(|| IfbPolicyError::UnknownChannel {
            channel_id: channel_id.to_string(),
        })?;
    channel.active_tally = tally;
    channel.mic_live = mic_live;
    plan.checksum_fnv1a_64 = compute_ifb_checksum(plan);
    Ok(())
}

pub fn arbitrate_ifb_channels(
    plan: &IfbTallyPolicyPlan,
) -> Result<BTreeMap<String, IfbArbitrationDecision>, IfbPolicyError> {
    for source in plan.sources.values() {
        validate_duck_depth(source.duck_depth_db_x10)?;
    }

    let mut decisions = BTreeMap::new();
    for (channel_id, channel) in &plan.channels {
        validate_duck_depth(channel.default_duck_db_x10)?;
        for source_id in &channel.allowed_interrupters {
            if !plan.sources.contains_key(source_id) {
                return Err(IfbPolicyError::UnknownSource {
                    source_id: source_id.clone(),
                });
            }
        }
        decisions.insert(channel_id.clone(), decide_channel(channel, &plan.sources));
    }
    Ok(decisions)
}

pub fn evaluate_ifb_tally_alerts(plan: &IfbTallyPolicyPlan) -> Vec<IfbTallyAlert> {
    let mut alerts = Vec::new();
    for channel in plan.channels.values() {
        let on_air = channel.active_tally == StudioTallyState::OnAirRed;
        if on_air && channel.interlock_policy == InterlockPolicyKind::AllowAll {
            if channel.mic_live {
                alerts.push(IfbTallyAlert {
                    channel_id: channel.channel_id.clone(),
                    severity: IfbAlertSeverity::Critical,
                    summary_zh: "直播红灯且麦克风开启，但未启用播控联锁静音，存在串音风险"
                        .to_string(),
                });
            } else {
                alerts.push(IfbTallyAlert {
                    channel_id: channel.channel_id.clone(),
                    severity: IfbAlertSeverity::Warning,
                    summary_zh: "直播红灯期间未启用播控联锁策略，建议切换为静音或拦截模式"
                        .to_string(),
                });
            }
        }

        let mut pressed_count = 0usize;
        let mut has_emergency = false;
        let mut has_non_emergency = false;
        let mut missing_source = false;

        for source_id in &channel.allowed_interrupters {
            match plan.sources.get(source_id) {
                Some(source) => {
                    if source.talk_pressed {
                        pressed_count += 1;
                        if source.priority == InterruptPriority::EmergencyOverride {
                            has_emergency = true;
                        } else {
                            has_non_emergency = true;
                        }
                    }
                }
                None => {
                    missing_source = true;
                }
            }
        }

        if missing_source {
            alerts.push(IfbTallyAlert {
                channel_id: channel.channel_id.clone(),
                severity: IfbAlertSeverity::Critical,
                summary_zh: "返送通道引用了不存在的插话源编号".to_string(),
            });
        }

        if has_emergency {
            alerts.push(IfbTallyAlert {
                channel_id: channel.channel_id.clone(),
                severity: IfbAlertSeverity::Critical,
                summary_zh: "紧急总控覆盖插话正在生效".to_string(),
            });
        } else if pressed_count >= 2 {
            alerts.push(IfbTallyAlert {
                channel_id: channel.channel_id.clone(),
                severity: IfbAlertSeverity::Warning,
                summary_zh: "多个插话源同时请求返送通道，已按优先级自动仲裁".to_string(),
            });
        }

        if on_air
            && channel.interlock_policy == InterlockPolicyKind::BlockNonEmergencyOnAir
            && has_non_emergency
        {
            alerts.push(IfbTallyAlert {
                channel_id: channel.channel_id.clone(),
                severity: IfbAlertSeverity::Warning,
                summary_zh: "直播红灯联锁已拦截非紧急插话请求".to_string(),
            });
        }
    }
    alerts
}

pub fn export_ifb_routing_csv(plan: &IfbTallyPolicyPlan) -> String {
    let mut csv = String::from(
        "channel_id,talent_name,studio_room,program_source_id,active_tally,interlock_policy,mic_live,winning_source_id,winning_priority,program_duck_db_x10,speaker_muted_by_tally,blocked_by_on_air_interlock\n",
    );
    for channel in plan.channels.values() {
        let decision = decide_channel(channel, &plan.sources);
        let winning_source = decision.winning_source_id.as_deref().unwrap_or("");
        let line = format!(
            "{},{},{},{},{},{},{},{},{},{},{},{}\n",
            csv_escape(&channel.channel_id),
            csv_escape(&channel.talent_name),
            csv_escape(&channel.studio_room),
            csv_escape(&channel.program_source_id),
            tally_code(channel.active_tally),
            policy_code(channel.interlock_policy),
            channel.mic_live,
            csv_escape(winning_source),
            priority_code(decision.winning_priority),
            decision.program_duck_db_x10,
            decision.speaker_muted_by_tally,
            decision.blocked_by_on_air_interlock,
        );
        csv.push_str(&line);
    }
    csv
}
