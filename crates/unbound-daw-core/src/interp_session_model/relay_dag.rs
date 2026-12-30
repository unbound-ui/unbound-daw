use super::types::{InputSourceRef, InterpSessionError, InterpSessionModel, MAX_LANGUAGE_CHANNELS};
use std::collections::{BTreeMap, BTreeSet};

fn build_channel_source_map(
    model: &InterpSessionModel,
) -> Result<BTreeMap<u8, InputSourceRef>, InterpSessionError> {
    if model.languages.len() > MAX_LANGUAGE_CHANNELS {
        return Err(InterpSessionError::LanguageCapacityExceeded(
            model.languages.len(),
        ));
    }

    let mut channel_to_booth: BTreeMap<u8, u8> = BTreeMap::new();
    for (booth_id, booth) in &model.booths {
        for ch in booth.output_channels.values() {
            if *ch == 0 || usize::from(*ch) > MAX_LANGUAGE_CHANNELS {
                return Err(InterpSessionError::ChannelIndexOutOfRange(*ch));
            }
            channel_to_booth.entry(*ch).or_insert(*booth_id);
        }
    }

    let mut sources: BTreeMap<u8, InputSourceRef> = BTreeMap::new();
    for (ch, lang) in &model.languages {
        if *ch == 0 || usize::from(*ch) > MAX_LANGUAGE_CHANNELS {
            return Err(InterpSessionError::ChannelIndexOutOfRange(*ch));
        }
        let assigned_booth = match lang.active_booth_id {
            Some(bid) => {
                if !model.booths.contains_key(&bid) {
                    return Err(InterpSessionError::BoothNotFound(bid));
                }
                Some(bid)
            }
            None => channel_to_booth.get(ch).copied(),
        };
        let src = match assigned_booth {
            Some(bid) => model
                .booths
                .get(&bid)
                .map(|b| b.listening_source)
                .ok_or(InterpSessionError::BoothNotFound(bid))?,
            None => InputSourceRef::Floor,
        };
        sources.insert(*ch, src);
    }

    for (ch, booth_id) in &channel_to_booth {
        if !sources.contains_key(ch)
            && let Some(booth) = model.booths.get(booth_id)
        {
            sources.insert(*ch, booth.listening_source);
        }
    }

    Ok(sources)
}

fn compute_channel_hops(
    channel: u8,
    sources: &BTreeMap<u8, InputSourceRef>,
    visiting: &mut Vec<u8>,
    visited: &mut BTreeSet<u8>,
    memo: &mut BTreeMap<u8, usize>,
) -> Result<usize, InterpSessionError> {
    if channel == 0 || usize::from(channel) > MAX_LANGUAGE_CHANNELS {
        return Err(InterpSessionError::ChannelIndexOutOfRange(channel));
    }
    if let Some(hops) = memo.get(&channel) {
        return Ok(*hops);
    }
    if let Some(pos) = visiting.iter().position(|c| *c == channel) {
        let mut cycle_path = visiting[pos..].to_vec();
        cycle_path.push(channel);
        return Err(InterpSessionError::RelayCycleDetected(cycle_path));
    }

    visiting.push(channel);
    let hops = match sources.get(&channel).copied() {
        None | Some(InputSourceRef::Floor) => 0usize,
        Some(InputSourceRef::LanguageChannel(upstream_ch)) => {
            if upstream_ch == 0 || usize::from(upstream_ch) > MAX_LANGUAGE_CHANNELS {
                visiting.pop();
                return Err(InterpSessionError::ChannelIndexOutOfRange(upstream_ch));
            }
            let upstream_hops =
                compute_channel_hops(upstream_ch, sources, visiting, visited, memo)?;
            upstream_hops.saturating_add(1)
        }
    };
    visiting.pop();
    visited.insert(channel);
    memo.insert(channel, hops);
    Ok(hops)
}

pub fn validate_relay_dag_impl(
    model: &InterpSessionModel,
    max_hops: usize,
) -> Result<BTreeMap<u8, usize>, InterpSessionError> {
    let sources = build_channel_source_map(model)?;
    let mut visiting = Vec::new();
    let mut visited = BTreeSet::new();
    let mut memo: BTreeMap<u8, usize> = BTreeMap::new();

    let channels: Vec<u8> = sources.keys().copied().collect();
    for ch in channels {
        let hops = compute_channel_hops(ch, &sources, &mut visiting, &mut visited, &mut memo)?;
        if hops > max_hops {
            return Err(InterpSessionError::RelayHopLimitExceeded {
                channel: ch,
                hops,
                max_hops,
            });
        }
    }

    Ok(memo)
}
