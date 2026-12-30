use crate::ifb_tally_cue_policy_model::types::{
    IfbPolicyError, IfbTallyPolicyPlan, InterlockPolicyKind, InterruptPriority, StudioTallyState,
};

const FNV_OFFSET_BASIS: u64 = 0xcbf29ce484222325;
const FNV_PRIME: u64 = 0x100000001b3;

fn hash_bytes(state: &mut u64, bytes: &[u8]) {
    for &byte in bytes {
        *state ^= u64::from(byte);
        *state = state.wrapping_mul(FNV_PRIME);
    }
}

fn hash_str(state: &mut u64, value: &str) {
    hash_bytes(state, &(value.len() as u64).to_le_bytes());
    hash_bytes(state, value.as_bytes());
}

fn hash_bool(state: &mut u64, value: bool) {
    hash_bytes(state, &[u8::from(value)]);
}

fn priority_tag(priority: InterruptPriority) -> u8 {
    match priority {
        InterruptPriority::BackgroundProgram => 0,
        InterruptPriority::AssistantProducer => 1,
        InterruptPriority::FloorManager => 2,
        InterruptPriority::MainDirector => 3,
        InterruptPriority::EmergencyOverride => 4,
    }
}

fn tally_tag(tally: StudioTallyState) -> u8 {
    match tally {
        StudioTallyState::OffAir => 0,
        StudioTallyState::PreviewGreen => 1,
        StudioTallyState::OnAirRed => 2,
        StudioTallyState::RehearsalAmber => 3,
    }
}

fn policy_tag(policy: InterlockPolicyKind) -> u8 {
    match policy {
        InterlockPolicyKind::AllowAll => 0,
        InterlockPolicyKind::MuteSpeakerOnAir => 1,
        InterlockPolicyKind::DimSpeakerOnAir => 2,
        InterlockPolicyKind::BlockNonEmergencyOnAir => 3,
    }
}

pub fn compute_ifb_checksum(plan: &IfbTallyPolicyPlan) -> u64 {
    let mut state = FNV_OFFSET_BASIS;
    hash_bytes(&mut state, &plan.schema_version.to_le_bytes());
    hash_str(&mut state, &plan.show_name);

    hash_bytes(&mut state, &(plan.sources.len() as u64).to_le_bytes());
    for (source_id, source) in &plan.sources {
        hash_str(&mut state, source_id);
        hash_str(&mut state, &source.source_id);
        hash_str(&mut state, &source.label);
        hash_bytes(&mut state, &[priority_tag(source.priority)]);
        hash_bool(&mut state, source.talk_pressed);
        hash_bytes(&mut state, &source.duck_depth_db_x10.to_le_bytes());
    }

    hash_bytes(&mut state, &(plan.channels.len() as u64).to_le_bytes());
    for (channel_id, channel) in &plan.channels {
        hash_str(&mut state, channel_id);
        hash_str(&mut state, &channel.channel_id);
        hash_str(&mut state, &channel.talent_name);
        hash_str(&mut state, &channel.studio_room);
        hash_str(&mut state, &channel.program_source_id);
        hash_bytes(&mut state, &channel.default_duck_db_x10.to_le_bytes());
        hash_bytes(
            &mut state,
            &(channel.allowed_interrupters.len() as u64).to_le_bytes(),
        );
        for allowed in &channel.allowed_interrupters {
            hash_str(&mut state, allowed);
        }
        hash_bytes(&mut state, &[tally_tag(channel.active_tally)]);
        hash_bytes(&mut state, &[policy_tag(channel.interlock_policy)]);
        hash_bool(&mut state, channel.mic_live);
    }

    state
}

pub fn serialize_ifb_policy(plan: &IfbTallyPolicyPlan) -> Result<String, IfbPolicyError> {
    let mut canonical = plan.clone();
    canonical.checksum_fnv1a_64 = compute_ifb_checksum(&canonical);
    serde_json::to_string(&canonical).map_err(|err| IfbPolicyError::DeserializeFailed {
        detail: err.to_string(),
    })
}

pub fn deserialize_ifb_policy(raw: &str) -> Result<IfbTallyPolicyPlan, IfbPolicyError> {
    let plan: IfbTallyPolicyPlan =
        serde_json::from_str(raw).map_err(|err| IfbPolicyError::DeserializeFailed {
            detail: err.to_string(),
        })?;
    let expected = compute_ifb_checksum(&plan);
    if plan.checksum_fnv1a_64 != expected {
        return Err(IfbPolicyError::ChecksumMismatch {
            expected,
            actual: plan.checksum_fnv1a_64,
        });
    }
    Ok(plan)
}
