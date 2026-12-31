use std::collections::{BTreeMap, BTreeSet};

use super::types::{
    COLLAB_WIRE_VERSION, CausalStamp, CollabEventPayload, CollabProtocolError, CollabWireEnvelope,
    MAX_ACTIVE_PEERS, MAX_COMMENTS_PER_THREAD, MAX_REVIEW_THREADS, PeerPresenceState, PeerRole,
    ReviewAnnotationThread, ReviewComment, ReviewThreadStatus, VectorClock,
};
use super::wire_codec::compute_envelope_crc32c;

pub fn is_valid_status_transition(from: ReviewThreadStatus, to: ReviewThreadStatus) -> bool {
    if from == to {
        return true;
    }
    match from {
        ReviewThreadStatus::Open => matches!(
            to,
            ReviewThreadStatus::ChangesRequested
                | ReviewThreadStatus::Approved
                | ReviewThreadStatus::Resolved
                | ReviewThreadStatus::Archived
        ),
        ReviewThreadStatus::ChangesRequested => matches!(
            to,
            ReviewThreadStatus::Open
                | ReviewThreadStatus::Approved
                | ReviewThreadStatus::Resolved
                | ReviewThreadStatus::Archived
        ),
        ReviewThreadStatus::Approved => matches!(
            to,
            ReviewThreadStatus::Open
                | ReviewThreadStatus::ChangesRequested
                | ReviewThreadStatus::Resolved
                | ReviewThreadStatus::Archived
        ),
        ReviewThreadStatus::Resolved => matches!(
            to,
            ReviewThreadStatus::Open
                | ReviewThreadStatus::ChangesRequested
                | ReviewThreadStatus::Approved
                | ReviewThreadStatus::Archived
        ),
        ReviewThreadStatus::Archived => false,
    }
}

pub fn check_role_permission(
    role: PeerRole,
    payload: &CollabEventPayload,
) -> Result<(), CollabProtocolError> {
    match (role, payload) {
        (PeerRole::Observer, CollabEventPayload::OpenThread { .. }) => {
            Err(CollabProtocolError::PermissionDenied {
                role,
                action: "open_thread",
            })
        }
        (PeerRole::Observer, CollabEventPayload::AppendReply { .. }) => {
            Err(CollabProtocolError::PermissionDenied {
                role,
                action: "append_reply",
            })
        }
        (PeerRole::Observer, CollabEventPayload::SetThreadStatus { .. }) => {
            Err(CollabProtocolError::PermissionDenied {
                role,
                action: "set_thread_status",
            })
        }
        (
            PeerRole::Reviewer,
            CollabEventPayload::SetThreadStatus {
                status: ReviewThreadStatus::Archived,
                ..
            },
        ) => Err(CollabProtocolError::PermissionDenied {
            role,
            action: "archive_thread",
        }),
        _ => Ok(()),
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CollabReviewSessionFsm {
    local_peer_id: String,
    lamport: u64,
    vector_clock: VectorClock,
    seen_stamps: BTreeSet<CausalStamp>,
    peers: BTreeMap<String, PeerPresenceState>,
    threads: BTreeMap<String, ReviewAnnotationThread>,
    status_stamps: BTreeMap<String, CausalStamp>,
    deferred_by_thread: BTreeMap<String, BTreeMap<CausalStamp, CollabWireEnvelope>>,
}

impl CollabReviewSessionFsm {
    pub fn new(local_peer_id: impl Into<String>) -> Self {
        Self {
            local_peer_id: local_peer_id.into(),
            lamport: 0,
            vector_clock: VectorClock::new(),
            seen_stamps: BTreeSet::new(),
            peers: BTreeMap::new(),
            threads: BTreeMap::new(),
            status_stamps: BTreeMap::new(),
            deferred_by_thread: BTreeMap::new(),
        }
    }

    pub(crate) fn from_parts(
        local_peer_id: String,
        lamport: u64,
        vector_clock: VectorClock,
        seen_stamps: BTreeSet<CausalStamp>,
        peers: BTreeMap<String, PeerPresenceState>,
        threads: BTreeMap<String, ReviewAnnotationThread>,
        status_stamps: BTreeMap<String, CausalStamp>,
    ) -> Self {
        Self {
            local_peer_id,
            lamport,
            vector_clock,
            seen_stamps,
            peers,
            threads,
            status_stamps,
            deferred_by_thread: BTreeMap::new(),
        }
    }

    pub fn local_peer_id(&self) -> &str {
        &self.local_peer_id
    }

    pub fn lamport(&self) -> u64 {
        self.lamport
    }

    pub fn vector_clock(&self) -> &VectorClock {
        &self.vector_clock
    }

    pub fn seen_stamps(&self) -> &BTreeSet<CausalStamp> {
        &self.seen_stamps
    }

    pub fn peers(&self) -> &BTreeMap<String, PeerPresenceState> {
        &self.peers
    }

    pub fn threads(&self) -> &BTreeMap<String, ReviewAnnotationThread> {
        &self.threads
    }

    pub fn status_stamps(&self) -> &BTreeMap<String, CausalStamp> {
        &self.status_stamps
    }

    pub fn thread(&self, thread_id: &str) -> Option<&ReviewAnnotationThread> {
        self.threads.get(thread_id)
    }

    pub fn register_peer(&mut self, peer: PeerPresenceState) -> Result<(), CollabProtocolError> {
        if !self.peers.contains_key(&peer.peer_id) && self.peers.len() >= MAX_ACTIVE_PEERS {
            return Err(CollabProtocolError::CapacityExceeded {
                kind: "active_peers",
                max: MAX_ACTIVE_PEERS,
            });
        }
        self.peers.insert(peer.peer_id.clone(), peer);
        Ok(())
    }

    pub fn evict_stale_peers(&mut self, now_unix_ms: u64, timeout_ms: u64) -> Vec<String> {
        let stale: Vec<String> = self
            .peers
            .iter()
            .filter(|(_, state)| now_unix_ms.saturating_sub(state.last_heartbeat_ms) > timeout_ms)
            .map(|(peer_id, _)| peer_id.clone())
            .collect();

        if stale.is_empty() {
            return stale;
        }

        let stale_set: BTreeSet<&str> = stale.iter().map(String::as_str).collect();
        for peer_id in &stale {
            self.peers.remove(peer_id);
        }
        for state in self.peers.values_mut() {
            if let Some(target) = &state.follow_target_peer_id
                && stale_set.contains(target.as_str())
            {
                state.follow_target_peer_id = None;
            }
        }
        stale
    }

    pub fn produce_envelope(
        &mut self,
        timestamp_unix_ms: u64,
        payload: CollabEventPayload,
    ) -> Result<CollabWireEnvelope, CollabProtocolError> {
        let role = self
            .peers
            .get(&self.local_peer_id)
            .map(|p| p.role)
            .unwrap_or(PeerRole::Owner);
        check_role_permission(role, &payload)?;

        let next_lamport = self.lamport.saturating_add(1);
        let mut next_vc = self.vector_clock.clone();
        next_vc.tick(&self.local_peer_id);

        let mut env = CollabWireEnvelope {
            protocol_version: COLLAB_WIRE_VERSION,
            sender_id: self.local_peer_id.clone(),
            causal: CausalStamp {
                lamport: next_lamport,
                peer_id: self.local_peer_id.clone(),
            },
            vector_clock: next_vc,
            timestamp_unix_ms,
            payload,
            crc32c: 0,
        };
        env.crc32c = compute_envelope_crc32c(&env)?;
        self.apply_envelope(&env)?;
        Ok(env)
    }

    pub fn apply_envelope(&mut self, env: &CollabWireEnvelope) -> Result<(), CollabProtocolError> {
        self.apply_envelope_inner(env, false)
    }

    pub fn apply_envelope_buffered(
        &mut self,
        env: &CollabWireEnvelope,
    ) -> Result<bool, CollabProtocolError> {
        match self.apply_envelope_inner(env, true) {
            Ok(()) => Ok(true),
            Err(CollabProtocolError::DuplicateEventIgnored) => Ok(false),
            Err(err) => Err(err),
        }
    }

    pub fn ingest_batch_sorted(
        &mut self,
        envelopes: &[CollabWireEnvelope],
    ) -> Result<usize, CollabProtocolError> {
        let mut ordered: Vec<&CollabWireEnvelope> = envelopes.iter().collect();
        ordered.sort_by(|a, b| a.causal.cmp(&b.causal));
        let mut applied = 0usize;
        for env in ordered {
            match self.apply_envelope_inner(env, true) {
                Ok(()) => applied = applied.saturating_add(1),
                Err(CollabProtocolError::DuplicateEventIgnored) => {}
                Err(err) => return Err(err),
            }
        }
        Ok(applied)
    }

    fn apply_envelope_inner(
        &mut self,
        env: &CollabWireEnvelope,
        buffer_missing_thread: bool,
    ) -> Result<(), CollabProtocolError> {
        if env.protocol_version != COLLAB_WIRE_VERSION {
            return Err(CollabProtocolError::UnsupportedVersion(
                env.protocol_version,
            ));
        }

        if self.seen_stamps.contains(&env.causal) {
            return Err(CollabProtocolError::DuplicateEventIgnored);
        }

        let sender_role = self
            .peers
            .get(&env.sender_id)
            .map(|p| p.role)
            .unwrap_or(PeerRole::Reviewer);
        check_role_permission(sender_role, &env.payload)?;

        match &env.payload {
            CollabEventPayload::OpenThread {
                thread_id,
                timecode_sample,
                track_id,
                title,
                initial_body,
            } => {
                if !self.threads.contains_key(thread_id) && self.threads.len() >= MAX_REVIEW_THREADS
                {
                    return Err(CollabProtocolError::CapacityExceeded {
                        kind: "review_threads",
                        max: MAX_REVIEW_THREADS,
                    });
                }

                let initial_comment = ReviewComment {
                    comment_id: format!("open:{}:{}", env.causal.peer_id, env.causal.lamport),
                    author_id: env.sender_id.clone(),
                    body_text: initial_body.clone(),
                    created_unix_ms: env.timestamp_unix_ms,
                    causal: env.causal.clone(),
                };

                let entry = self.threads.entry(thread_id.clone()).or_insert_with(|| {
                    ReviewAnnotationThread {
                        thread_id: thread_id.clone(),
                        timecode_sample: *timecode_sample,
                        track_id: track_id.clone(),
                        title: title.clone(),
                        status: ReviewThreadStatus::Open,
                        comments: Vec::new(),
                        last_causal: env.causal.clone(),
                    }
                });

                insert_comment_sorted(&mut entry.comments, initial_comment)?;
                if env.causal > entry.last_causal {
                    entry.last_causal = env.causal.clone();
                }

                self.record_causal(env);
                self.drain_deferred(thread_id)?;
            }
            CollabEventPayload::AppendReply {
                thread_id,
                comment_id,
                body_text,
            } => {
                if let Some(thread) = self.threads.get_mut(thread_id) {
                    let comment = ReviewComment {
                        comment_id: comment_id.clone(),
                        author_id: env.sender_id.clone(),
                        body_text: body_text.clone(),
                        created_unix_ms: env.timestamp_unix_ms,
                        causal: env.causal.clone(),
                    };
                    insert_comment_sorted(&mut thread.comments, comment)?;
                    if env.causal > thread.last_causal {
                        thread.last_causal = env.causal.clone();
                    }
                    self.record_causal(env);
                } else if buffer_missing_thread {
                    self.buffer_deferred(thread_id, env);
                } else {
                    return Err(CollabProtocolError::ThreadNotFound(thread_id.clone()));
                }
            }
            CollabEventPayload::SetThreadStatus { thread_id, status } => {
                if let Some(thread) = self.threads.get_mut(thread_id) {
                    let should_apply = match self.status_stamps.get(thread_id) {
                        Some(prev) => env.causal >= *prev,
                        None => true,
                    };
                    if should_apply {
                        if !is_valid_status_transition(thread.status, *status) {
                            return Err(CollabProtocolError::InvalidTransition {
                                from: thread.status,
                                to: *status,
                            });
                        }
                        thread.status = *status;
                        self.status_stamps
                            .insert(thread_id.clone(), env.causal.clone());
                    }
                    if env.causal > thread.last_causal {
                        thread.last_causal = env.causal.clone();
                    }
                    self.record_causal(env);
                } else if buffer_missing_thread {
                    self.buffer_deferred(thread_id, env);
                } else {
                    return Err(CollabProtocolError::ThreadNotFound(thread_id.clone()));
                }
            }
            CollabEventPayload::UpdatePresence {
                playhead_sample,
                is_playing,
                follow_target_peer_id,
            } => {
                if let Some(peer) = self.peers.get_mut(&env.sender_id) {
                    peer.playhead_sample = *playhead_sample;
                    peer.is_playing = *is_playing;
                    peer.follow_target_peer_id = follow_target_peer_id.clone();
                    if env.timestamp_unix_ms >= peer.last_heartbeat_ms {
                        peer.last_heartbeat_ms = env.timestamp_unix_ms;
                    }
                } else {
                    if self.peers.len() >= MAX_ACTIVE_PEERS {
                        return Err(CollabProtocolError::CapacityExceeded {
                            kind: "active_peers",
                            max: MAX_ACTIVE_PEERS,
                        });
                    }
                    self.peers.insert(
                        env.sender_id.clone(),
                        PeerPresenceState {
                            peer_id: env.sender_id.clone(),
                            display_name: env.sender_id.clone(),
                            role: PeerRole::Reviewer,
                            playhead_sample: *playhead_sample,
                            is_playing: *is_playing,
                            follow_target_peer_id: follow_target_peer_id.clone(),
                            last_heartbeat_ms: env.timestamp_unix_ms,
                        },
                    );
                }
                self.record_causal(env);
            }
        }

        Ok(())
    }

    fn record_causal(&mut self, env: &CollabWireEnvelope) {
        self.lamport = self.lamport.max(env.causal.lamport);
        self.vector_clock.merge(&env.vector_clock);
        self.seen_stamps.insert(env.causal.clone());
    }

    fn buffer_deferred(&mut self, thread_id: &str, env: &CollabWireEnvelope) {
        self.deferred_by_thread
            .entry(thread_id.to_owned())
            .or_default()
            .insert(env.causal.clone(), env.clone());
    }

    fn drain_deferred(&mut self, thread_id: &str) -> Result<(), CollabProtocolError> {
        let Some(pending) = self.deferred_by_thread.remove(thread_id) else {
            return Ok(());
        };
        for (_, env) in pending {
            match self.apply_envelope_inner(&env, false) {
                Ok(()) | Err(CollabProtocolError::DuplicateEventIgnored) => {}
                Err(err) => return Err(err),
            }
        }
        Ok(())
    }
}

fn insert_comment_sorted(
    comments: &mut Vec<ReviewComment>,
    comment: ReviewComment,
) -> Result<(), CollabProtocolError> {
    if comments.iter().any(|existing| {
        existing.causal == comment.causal && existing.comment_id == comment.comment_id
    }) {
        return Ok(());
    }
    if comments.len() >= MAX_COMMENTS_PER_THREAD {
        return Err(CollabProtocolError::CapacityExceeded {
            kind: "comments_per_thread",
            max: MAX_COMMENTS_PER_THREAD,
        });
    }
    comments.push(comment);
    comments.sort_by(|a, b| {
        a.causal
            .cmp(&b.causal)
            .then_with(|| a.comment_id.cmp(&b.comment_id))
    });
    Ok(())
}
