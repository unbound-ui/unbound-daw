use crate::MAX_COLLAB_RECIPIENTS;
use crate::error::CloudStemSessionError;
use crate::types::{
    CloudStemSession, CollabRole, SessionAuditEvent, StemAccessAction, StemKeyEnvelope,
    StemRenderState,
};
use crate::validator::is_valid_lowercase_hex;

fn append_audit_event(
    session: &mut CloudStemSession,
    actor_id: &str,
    summary_zh: String,
    now_unix_sec: u64,
) -> Result<(), CloudStemSessionError> {
    let last_seq = match session.audit_log.last() {
        Some(ev) => ev.sequence,
        None => 0,
    };
    let next_seq = last_seq
        .checked_add(1)
        .ok_or(CloudStemSessionError::NumericOverflow("audit_sequence"))?;
    session.session_revision = session
        .session_revision
        .checked_add(1)
        .ok_or(CloudStemSessionError::NumericOverflow("session_revision"))?;
    session.updated_at_unix_sec = now_unix_sec;
    session.audit_log.push(SessionAuditEvent {
        sequence: next_seq,
        timestamp_unix_sec: now_unix_sec,
        actor_id: actor_id.to_owned(),
        summary_zh,
    });
    Ok(())
}

pub fn authorize_recipient<'a>(
    session: &'a CloudStemSession,
    recipient_id: &str,
    key_id: &str,
    action: StemAccessAction,
    now_unix_sec: u64,
) -> Result<&'a StemKeyEnvelope, CloudStemSessionError> {
    if session.state == StemRenderState::Revoked {
        return Err(CloudStemSessionError::SessionRevoked);
    }
    let envelope = session
        .recipients
        .get(recipient_id)
        .ok_or_else(|| CloudStemSessionError::RecipientNotFound(recipient_id.to_owned()))?;
    if envelope.key_id != key_id {
        return Err(CloudStemSessionError::RecipientKeyMismatch {
            recipient_id: recipient_id.to_owned(),
        });
    }
    if envelope.expires_at_unix_sec <= now_unix_sec {
        return Err(CloudStemSessionError::EnvelopeExpired {
            recipient_id: recipient_id.to_owned(),
            expires_at: envelope.expires_at_unix_sec,
            now: now_unix_sec,
        });
    }

    let allowed = match action {
        StemAccessAction::ViewMetadata => true,
        StemAccessAction::DownloadRawStem => {
            envelope.allow_download_raw && envelope.role != CollabRole::ReadOnlyGuest
        }
        StemAccessAction::ExportReviewBundle => envelope.allow_export_review_bundle,
        StemAccessAction::RotateKeys => envelope.role.can_manage_keys(),
        StemAccessAction::TransitionState => envelope.role.can_transition_state(),
    };

    if !allowed {
        return Err(CloudStemSessionError::PermissionDenied {
            recipient_id: recipient_id.to_owned(),
            role: envelope.role.label_zh(),
            action: action.label_zh(),
        });
    }

    Ok(envelope)
}

pub fn grant_recipient_envelope(
    session: &mut CloudStemSession,
    actor_id: &str,
    envelope: StemKeyEnvelope,
    now_unix_sec: u64,
) -> Result<(), CloudStemSessionError> {
    if session.state == StemRenderState::Revoked {
        return Err(CloudStemSessionError::SessionRevoked);
    }
    let actor = session
        .recipients
        .get(actor_id)
        .ok_or_else(|| CloudStemSessionError::RecipientNotFound(actor_id.to_owned()))?;
    if actor.expires_at_unix_sec <= now_unix_sec {
        return Err(CloudStemSessionError::EnvelopeExpired {
            recipient_id: actor_id.to_owned(),
            expires_at: actor.expires_at_unix_sec,
            now: now_unix_sec,
        });
    }
    if !actor.role.can_manage_keys() {
        return Err(CloudStemSessionError::PermissionDenied {
            recipient_id: actor_id.to_owned(),
            role: actor.role.label_zh(),
            action: "授予协作者密钥信封",
        });
    }
    if envelope.recipient_id.trim().is_empty() {
        return Err(CloudStemSessionError::EmptyField("recipient_id"));
    }
    if envelope.key_id.trim().is_empty() {
        return Err(CloudStemSessionError::EmptyField("key_id"));
    }
    if !is_valid_lowercase_hex(&envelope.wrapped_key_hex, 16) {
        return Err(CloudStemSessionError::InvalidHex {
            field: "wrapped_key_hex",
            value: envelope.wrapped_key_hex,
        });
    }
    if session.recipients.contains_key(&envelope.recipient_id) {
        return Err(CloudStemSessionError::RecipientAlreadyExists(
            envelope.recipient_id,
        ));
    }
    if session.recipients.len() >= MAX_COLLAB_RECIPIENTS {
        return Err(CloudStemSessionError::TooManyRecipients {
            count: session.recipients.len() + 1,
            max: MAX_COLLAB_RECIPIENTS,
        });
    }

    let summary_zh = format!(
        "授予协作者 {}（{}）密钥信封 {}",
        envelope.recipient_id,
        envelope.role.label_zh(),
        envelope.key_id
    );
    session
        .recipients
        .insert(envelope.recipient_id.clone(), envelope);
    append_audit_event(session, actor_id, summary_zh, now_unix_sec)
}

pub fn revoke_recipient_envelope(
    session: &mut CloudStemSession,
    actor_id: &str,
    target_recipient_id: &str,
    now_unix_sec: u64,
) -> Result<StemKeyEnvelope, CloudStemSessionError> {
    if session.state == StemRenderState::Revoked {
        return Err(CloudStemSessionError::SessionRevoked);
    }
    let actor = session
        .recipients
        .get(actor_id)
        .ok_or_else(|| CloudStemSessionError::RecipientNotFound(actor_id.to_owned()))?;
    if actor.expires_at_unix_sec <= now_unix_sec {
        return Err(CloudStemSessionError::EnvelopeExpired {
            recipient_id: actor_id.to_owned(),
            expires_at: actor.expires_at_unix_sec,
            now: now_unix_sec,
        });
    }
    if !actor.role.can_manage_keys() {
        return Err(CloudStemSessionError::PermissionDenied {
            recipient_id: actor_id.to_owned(),
            role: actor.role.label_zh(),
            action: "撤销协作者访问权限",
        });
    }

    let removed = session
        .recipients
        .remove(target_recipient_id)
        .ok_or_else(|| CloudStemSessionError::RecipientNotFound(target_recipient_id.to_owned()))?;
    let summary_zh = format!(
        "撤销协作者 {}（原密钥标识 {}）的访问权限",
        removed.recipient_id, removed.key_id
    );
    append_audit_event(session, actor_id, summary_zh, now_unix_sec)?;
    Ok(removed)
}

pub fn rotate_recipient_envelope(
    session: &mut CloudStemSession,
    actor_id: &str,
    target_recipient_id: &str,
    new_key_id: &str,
    new_wrapped_key_hex: &str,
    new_expires_at_unix_sec: u64,
    now_unix_sec: u64,
) -> Result<(), CloudStemSessionError> {
    if session.state == StemRenderState::Revoked {
        return Err(CloudStemSessionError::SessionRevoked);
    }
    let actor = session
        .recipients
        .get(actor_id)
        .ok_or_else(|| CloudStemSessionError::RecipientNotFound(actor_id.to_owned()))?;
    if actor.expires_at_unix_sec <= now_unix_sec {
        return Err(CloudStemSessionError::EnvelopeExpired {
            recipient_id: actor_id.to_owned(),
            expires_at: actor.expires_at_unix_sec,
            now: now_unix_sec,
        });
    }
    if !actor.role.can_manage_keys() {
        return Err(CloudStemSessionError::PermissionDenied {
            recipient_id: actor_id.to_owned(),
            role: actor.role.label_zh(),
            action: StemAccessAction::RotateKeys.label_zh(),
        });
    }
    if new_key_id.trim().is_empty() {
        return Err(CloudStemSessionError::EmptyField("new_key_id"));
    }
    if !is_valid_lowercase_hex(new_wrapped_key_hex, 16) {
        return Err(CloudStemSessionError::InvalidHex {
            field: "new_wrapped_key_hex",
            value: new_wrapped_key_hex.to_owned(),
        });
    }

    let old_key_id = {
        let target = session
            .recipients
            .get_mut(target_recipient_id)
            .ok_or_else(|| {
                CloudStemSessionError::RecipientNotFound(target_recipient_id.to_owned())
            })?;
        if target.key_id == new_key_id {
            return Err(CloudStemSessionError::KeyRotationUnchanged {
                recipient_id: target_recipient_id.to_owned(),
            });
        }
        let previous = target.key_id.clone();
        target.key_id = new_key_id.to_owned();
        target.wrapped_key_hex = new_wrapped_key_hex.to_owned();
        target.expires_at_unix_sec = new_expires_at_unix_sec;
        previous
    };

    let summary_zh =
        format!("轮换协作者 {target_recipient_id} 的密钥信封：{old_key_id} -> {new_key_id}");
    append_audit_event(session, actor_id, summary_zh, now_unix_sec)
}

pub fn transition_render_state(
    session: &mut CloudStemSession,
    actor_id: &str,
    next_state: StemRenderState,
    now_unix_sec: u64,
) -> Result<(), CloudStemSessionError> {
    if session.state == StemRenderState::Revoked {
        return Err(CloudStemSessionError::SessionRevoked);
    }
    let actor = session
        .recipients
        .get(actor_id)
        .ok_or_else(|| CloudStemSessionError::RecipientNotFound(actor_id.to_owned()))?;
    if actor.expires_at_unix_sec <= now_unix_sec {
        return Err(CloudStemSessionError::EnvelopeExpired {
            recipient_id: actor_id.to_owned(),
            expires_at: actor.expires_at_unix_sec,
            now: now_unix_sec,
        });
    }
    if !actor.role.can_transition_state() {
        return Err(CloudStemSessionError::PermissionDenied {
            recipient_id: actor_id.to_owned(),
            role: actor.role.label_zh(),
            action: StemAccessAction::TransitionState.label_zh(),
        });
    }
    if !session.state.can_transition_to(next_state) {
        return Err(CloudStemSessionError::InvalidStateTransition {
            from: session.state.label_zh(),
            to: next_state.label_zh(),
        });
    }

    let previous = session.state;
    session.state = next_state;
    let summary_zh = format!(
        "渲染状态流转：{} -> {}",
        previous.label_zh(),
        next_state.label_zh()
    );
    append_audit_event(session, actor_id, summary_zh, now_unix_sec)
}
