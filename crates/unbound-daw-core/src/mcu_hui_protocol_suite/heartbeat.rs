use super::types::ConnectionHeartbeatState;

fn saturating_rtt_ms(now_ms: u64, since_ms: u64) -> u32 {
    let elapsed = now_ms.saturating_sub(since_ms);
    match u32::try_from(elapsed) {
        Ok(value) => value,
        Err(_) => u32::MAX,
    }
}

pub fn step_heartbeat(
    state: ConnectionHeartbeatState,
    now_ms: u64,
    received_ack: bool,
    timeout_ms: u64,
    max_missed: u8,
) -> ConnectionHeartbeatState {
    match state {
        ConnectionHeartbeatState::Disconnected => {
            if received_ack {
                ConnectionHeartbeatState::Connected {
                    last_ack_ms: now_ms,
                    rtt_ms: 0,
                }
            } else {
                ConnectionHeartbeatState::AwaitingAck {
                    last_ping_ms: now_ms,
                    missed_count: 0,
                }
            }
        }
        ConnectionHeartbeatState::AwaitingAck {
            last_ping_ms,
            missed_count,
        } => {
            if received_ack {
                ConnectionHeartbeatState::Connected {
                    last_ack_ms: now_ms,
                    rtt_ms: saturating_rtt_ms(now_ms, last_ping_ms),
                }
            } else if now_ms.saturating_sub(last_ping_ms) >= timeout_ms {
                let next_missed = missed_count.saturating_add(1);
                if next_missed >= max_missed {
                    ConnectionHeartbeatState::TimedOut {
                        last_ack_ms: last_ping_ms,
                    }
                } else {
                    ConnectionHeartbeatState::AwaitingAck {
                        last_ping_ms: now_ms,
                        missed_count: next_missed,
                    }
                }
            } else {
                ConnectionHeartbeatState::AwaitingAck {
                    last_ping_ms,
                    missed_count,
                }
            }
        }
        ConnectionHeartbeatState::Connected {
            last_ack_ms,
            rtt_ms,
        } => {
            if received_ack {
                ConnectionHeartbeatState::Connected {
                    last_ack_ms: now_ms,
                    rtt_ms,
                }
            } else if now_ms.saturating_sub(last_ack_ms) >= timeout_ms {
                if max_missed == 0 {
                    ConnectionHeartbeatState::TimedOut { last_ack_ms }
                } else {
                    ConnectionHeartbeatState::AwaitingAck {
                        last_ping_ms: now_ms,
                        missed_count: 1,
                    }
                }
            } else {
                ConnectionHeartbeatState::Connected {
                    last_ack_ms,
                    rtt_ms,
                }
            }
        }
        ConnectionHeartbeatState::TimedOut { last_ack_ms } => {
            if received_ack {
                ConnectionHeartbeatState::Connected {
                    last_ack_ms: now_ms,
                    rtt_ms: 0,
                }
            } else {
                ConnectionHeartbeatState::TimedOut { last_ack_ms }
            }
        }
    }
}
