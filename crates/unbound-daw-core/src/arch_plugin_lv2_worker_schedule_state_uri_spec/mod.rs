use core::fmt;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicU32, AtomicU64, AtomicUsize, Ordering};

#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Urid(u32);

impl Urid {
    pub fn try_new(raw: u32) -> Result<Self, Lv2SpecError> {
        if raw == 0 {
            return Err(Lv2SpecError::InvalidZeroUrid);
        }
        Ok(Self(raw))
    }

    pub fn get(self) -> u32 {
        self.0
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Lv2SpecError {
    InvalidZeroUrid,
    InvalidUriFormat(String),
    UridExhausted,
    UridAlreadyAssigned {
        urid: u32,
        existing_uri: String,
        requested_uri: String,
    },
    UriImmutableConflict {
        uri: String,
        existing_urid: u32,
        requested_urid: u32,
    },
    UridMapBijectionBroken(String),
    InvalidQueueCapacity(usize),
    InvalidPayloadLimit(usize),
    PayloadTooLarge {
        len: usize,
        max_len: usize,
    },
    OutputBufferTooSmall {
        needed: usize,
        available: usize,
    },
    QueueFull,
    InvalidProtocolPhase {
        expected: String,
        actual: String,
    },
    MissingUrid(u32),
    InvalidStateProperty {
        key_urid: u32,
        reason: String,
    },
    NonPortableState(String),
    StagedCommitNotFound(u64),
    NoPreviousRevision,
    ChecksumMismatch {
        revision: u64,
        expected: u64,
        actual: u64,
    },
}

impl fmt::Display for Lv2SpecError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::InvalidZeroUrid => write!(f, "非法 URID：0 为 LV2 保留无效值"),
            Self::InvalidUriFormat(uri) => write!(f, "非法 URI 格式：{}", uri),
            Self::UridExhausted => write!(f, "URID 空间已耗尽，无法继续递增分配"),
            Self::UridAlreadyAssigned {
                urid,
                existing_uri,
                requested_uri,
            } => write!(
                f,
                "URID 冲突：{} 已绑定至 {}，禁止重复分配给 {}",
                urid, existing_uri, requested_uri
            ),
            Self::UriImmutableConflict {
                uri,
                existing_urid,
                requested_urid,
            } => write!(
                f,
                "URI 不可变冲突：{} 已绑定至 {}，禁止改绑为 {}",
                uri, existing_urid, requested_urid
            ),
            Self::UridMapBijectionBroken(detail) => {
                write!(f, "URID 双向映射完整性校验失败：{}", detail)
            }
            Self::InvalidQueueCapacity(cap) => {
                write!(f, "非法无锁环形队列容量：{}，必须至少为 2 且为 2 的幂", cap)
            }
            Self::InvalidPayloadLimit(limit) => {
                write!(f, "非法载荷上限：{}，必须大于 0 且不超过 4096 字节", limit)
            }
            Self::PayloadTooLarge { len, max_len } => {
                write!(
                    f,
                    "Worker 消息载荷过长：{} 字节超过上限 {} 字节",
                    len, max_len
                )
            }
            Self::OutputBufferTooSmall { needed, available } => write!(
                f,
                "输出缓冲区不足：需要 {} 字节，当前仅 {} 字节",
                needed, available
            ),
            Self::QueueFull => write!(f, "无锁环形队列已满，提交请求被拒绝"),
            Self::InvalidProtocolPhase { expected, actual } => write!(
                f,
                "Worker 协议阶段非法：期望 {}，实际为 {}",
                expected, actual
            ),
            Self::MissingUrid(raw) => write!(f, "未找到对应的 URID 记录：{}", raw),
            Self::InvalidStateProperty { key_urid, reason } => {
                write!(f, "状态属性（键 URID={}）非法：{}", key_urid, reason)
            }
            Self::NonPortableState(detail) => write!(f, "状态不可跨工程移植：{}", detail),
            Self::StagedCommitNotFound(id) => write!(f, "未找到待提交的暂存事务：{}", id),
            Self::NoPreviousRevision => write!(f, "不存在可回滚的历史已提交版本"),
            Self::ChecksumMismatch {
                revision,
                expected,
                actual,
            } => write!(
                f,
                "状态版本 {} 校验和不匹配：期望 {:#018x}，实际 {:#018x}",
                revision, expected, actual
            ),
        }
    }
}

impl std::error::Error for Lv2SpecError {}

pub struct Lv2WellKnownUris;

impl Lv2WellKnownUris {
    pub fn urid_map() -> &'static str {
        "urn:lv2:urid#map"
    }

    pub fn urid_unmap() -> &'static str {
        "urn:lv2:urid#unmap"
    }

    pub fn worker_schedule() -> &'static str {
        "urn:lv2:worker#schedule"
    }

    pub fn worker_interface() -> &'static str {
        "urn:lv2:worker#interface"
    }

    pub fn state_interface() -> &'static str {
        "urn:lv2:state#interface"
    }

    pub fn state_path() -> &'static str {
        "urn:lv2:state#Path"
    }

    pub fn state_abstract_path() -> &'static str {
        "urn:lv2:state#AbstractPath"
    }

    pub fn atom_int() -> &'static str {
        "urn:lv2:atom#Int"
    }

    pub fn atom_float() -> &'static str {
        "urn:lv2:atom#Float"
    }

    pub fn atom_string() -> &'static str {
        "urn:lv2:atom#String"
    }

    pub fn atom_chunk() -> &'static str {
        "urn:lv2:atom#Chunk"
    }

    pub fn atom_sequence() -> &'static str {
        "urn:lv2:atom#Sequence"
    }
}

fn validate_uri(uri: &str) -> Result<(), Lv2SpecError> {
    if uri.is_empty() || uri.len() > 512 {
        return Err(Lv2SpecError::InvalidUriFormat(uri.to_string()));
    }
    if !uri.is_ascii() {
        return Err(Lv2SpecError::InvalidUriFormat(uri.to_string()));
    }
    if !uri.contains(':') {
        return Err(Lv2SpecError::InvalidUriFormat(uri.to_string()));
    }
    if uri.bytes().any(|b| b <= 0x20 || b == 0x7f) {
        return Err(Lv2SpecError::InvalidUriFormat(uri.to_string()));
    }
    Ok(())
}

#[derive(Debug, Clone)]
pub struct UridMap {
    uri_to_id: BTreeMap<String, Urid>,
    id_to_uri: BTreeMap<Urid, String>,
    next_id: u64,
}

impl Default for UridMap {
    fn default() -> Self {
        Self::new()
    }
}

impl UridMap {
    pub fn new() -> Self {
        Self {
            uri_to_id: BTreeMap::new(),
            id_to_uri: BTreeMap::new(),
            next_id: 1,
        }
    }

    pub fn len(&self) -> usize {
        self.uri_to_id.len()
    }

    pub fn is_empty(&self) -> bool {
        self.uri_to_id.is_empty()
    }

    pub fn next_candidate_raw(&self) -> Option<u32> {
        u32::try_from(self.next_id).ok().filter(|v| *v >= 1)
    }

    pub fn set_next_cursor_for_limit(&mut self, next_raw: u32) -> Result<(), Lv2SpecError> {
        if next_raw == 0 {
            return Err(Lv2SpecError::InvalidZeroUrid);
        }
        if let Some((&last_id, _)) = self.id_to_uri.last_key_value()
            && next_raw <= last_id.get()
        {
            return Err(Lv2SpecError::UridAlreadyAssigned {
                urid: next_raw,
                existing_uri: self.id_to_uri.get(&last_id).cloned().unwrap_or_default(),
                requested_uri: String::from("<cursor>"),
            });
        }
        self.next_id = u64::from(next_raw);
        Ok(())
    }

    pub fn map_or_register(&mut self, uri: &str) -> Result<Urid, Lv2SpecError> {
        validate_uri(uri)?;
        if let Some(&existing) = self.uri_to_id.get(uri) {
            return Ok(existing);
        }
        if self.next_id > u64::from(u32::MAX) {
            return Err(Lv2SpecError::UridExhausted);
        }
        let raw = u32::try_from(self.next_id).map_err(|_| Lv2SpecError::UridExhausted)?;
        let urid = Urid::try_new(raw)?;
        if let Some(existing_uri) = self.id_to_uri.get(&urid) {
            return Err(Lv2SpecError::UridAlreadyAssigned {
                urid: raw,
                existing_uri: existing_uri.clone(),
                requested_uri: uri.to_string(),
            });
        }
        self.uri_to_id.insert(uri.to_string(), urid);
        self.id_to_uri.insert(urid, uri.to_string());
        self.next_id = self.next_id.saturating_add(1);
        Ok(urid)
    }

    pub fn register_fixed(&mut self, uri: &str, urid: Urid) -> Result<(), Lv2SpecError> {
        validate_uri(uri)?;
        if let Some(&existing_id) = self.uri_to_id.get(uri) {
            if existing_id == urid {
                return Ok(());
            }
            return Err(Lv2SpecError::UriImmutableConflict {
                uri: uri.to_string(),
                existing_urid: existing_id.get(),
                requested_urid: urid.get(),
            });
        }
        if let Some(existing_uri) = self.id_to_uri.get(&urid) {
            return Err(Lv2SpecError::UridAlreadyAssigned {
                urid: urid.get(),
                existing_uri: existing_uri.clone(),
                requested_uri: uri.to_string(),
            });
        }
        self.uri_to_id.insert(uri.to_string(), urid);
        self.id_to_uri.insert(urid, uri.to_string());
        let after = u64::from(urid.get()).saturating_add(1);
        if after > self.next_id {
            self.next_id = after;
        }
        Ok(())
    }

    pub fn lookup(&self, uri: &str) -> Option<Urid> {
        self.uri_to_id.get(uri).copied()
    }

    pub fn unmap(&self, urid: Urid) -> Option<&str> {
        self.id_to_uri.get(&urid).map(String::as_str)
    }

    pub fn unmap_raw(&self, raw: u32) -> Result<&str, Lv2SpecError> {
        let urid = Urid::try_new(raw)?;
        self.id_to_uri
            .get(&urid)
            .map(String::as_str)
            .ok_or(Lv2SpecError::MissingUrid(raw))
    }

    pub fn verify_bijection(&self) -> Result<(), Lv2SpecError> {
        if self.uri_to_id.len() != self.id_to_uri.len() {
            return Err(Lv2SpecError::UridMapBijectionBroken(String::from(
                "正反向映射条目数量不一致",
            )));
        }
        for (uri, &urid) in &self.uri_to_id {
            if urid.get() == 0 {
                return Err(Lv2SpecError::InvalidZeroUrid);
            }
            match self.id_to_uri.get(&urid) {
                Some(back_uri) if back_uri == uri => {}
                Some(back_uri) => {
                    return Err(Lv2SpecError::UridMapBijectionBroken(format!(
                        "URI {} 指向 URID {}，但反向指向 {}",
                        uri,
                        urid.get(),
                        back_uri
                    )));
                }
                None => {
                    return Err(Lv2SpecError::UridMapBijectionBroken(format!(
                        "URID {} 缺少反向映射项",
                        urid.get()
                    )));
                }
            }
        }
        Ok(())
    }

    pub fn ordered_entries(&self) -> Vec<(Urid, String)> {
        self.id_to_uri
            .iter()
            .map(|(&urid, uri)| (urid, uri.clone()))
            .collect()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkerStatus {
    Success,
    ErrNoSpace,
    ErrUnknown,
    ErrBadArg,
}

impl WorkerStatus {
    fn to_code(self) -> u32 {
        match self {
            Self::Success => 0,
            Self::ErrNoSpace => 1,
            Self::ErrUnknown => 2,
            Self::ErrBadArg => 3,
        }
    }

    fn from_code(code: u32) -> Self {
        match code {
            0 => Self::Success,
            1 => Self::ErrNoSpace,
            2 => Self::ErrUnknown,
            _ => Self::ErrBadArg,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorkerRequestKind {
    Work,
    Free,
    Custom(u32),
}

impl WorkerRequestKind {
    fn to_code(self) -> u32 {
        match self {
            Self::Work => 0,
            Self::Free => 1,
            Self::Custom(v) => v.saturating_add(2),
        }
    }

    fn from_code(code: u32) -> Self {
        match code {
            0 => Self::Work,
            1 => Self::Free,
            v => Self::Custom(v.saturating_sub(2)),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct WorkerSlotMeta {
    pub sequence: u64,
    pub instance_id: u64,
    pub urid: u32,
    pub kind_or_status: u32,
    pub payload_len: usize,
}

struct AtomicRingSlot {
    sequence: AtomicU64,
    instance_id: AtomicU64,
    urid: AtomicU32,
    kind_or_status: AtomicU32,
    payload_len: AtomicUsize,
    words: Vec<AtomicU64>,
}

impl AtomicRingSlot {
    fn new(word_count: usize) -> Self {
        let mut words = Vec::with_capacity(word_count);
        for _ in 0..word_count {
            words.push(AtomicU64::new(0));
        }
        Self {
            sequence: AtomicU64::new(0),
            instance_id: AtomicU64::new(0),
            urid: AtomicU32::new(0),
            kind_or_status: AtomicU32::new(0),
            payload_len: AtomicUsize::new(0),
            words,
        }
    }

    fn store_payload(&self, payload: &[u8]) {
        self.payload_len.store(payload.len(), Ordering::Relaxed);
        let mut offset = 0usize;
        let mut word_idx = 0usize;
        while offset < payload.len() && word_idx < self.words.len() {
            let mut chunk = [0u8; 8];
            let remain = payload.len() - offset;
            let copy_len = remain.min(8);
            chunk[..copy_len].copy_from_slice(&payload[offset..offset + copy_len]);
            self.words[word_idx].store(u64::from_le_bytes(chunk), Ordering::Relaxed);
            offset += copy_len;
            word_idx += 1;
        }
    }

    fn load_payload(&self, out_buf: &mut [u8]) -> Result<usize, Lv2SpecError> {
        let len = self.payload_len.load(Ordering::Relaxed);
        if out_buf.len() < len {
            return Err(Lv2SpecError::OutputBufferTooSmall {
                needed: len,
                available: out_buf.len(),
            });
        }
        let mut offset = 0usize;
        let mut word_idx = 0usize;
        while offset < len && word_idx < self.words.len() {
            let bytes = self.words[word_idx].load(Ordering::Relaxed).to_le_bytes();
            let remain = len - offset;
            let copy_len = remain.min(8);
            out_buf[offset..offset + copy_len].copy_from_slice(&bytes[..copy_len]);
            offset += copy_len;
            word_idx += 1;
        }
        Ok(len)
    }
}

pub struct LockFreeRingQueue {
    slots: Vec<AtomicRingSlot>,
    mask: usize,
    max_payload_bytes: usize,
    head: AtomicUsize,
    tail: AtomicUsize,
    dropped_count: AtomicU64,
}

impl LockFreeRingQueue {
    pub fn new(capacity: usize, max_payload_bytes: usize) -> Result<Self, Lv2SpecError> {
        if capacity < 2 || !capacity.is_power_of_two() {
            return Err(Lv2SpecError::InvalidQueueCapacity(capacity));
        }
        if max_payload_bytes == 0 || max_payload_bytes > 4096 {
            return Err(Lv2SpecError::InvalidPayloadLimit(max_payload_bytes));
        }
        let word_count = max_payload_bytes.div_ceil(8);
        let mut slots = Vec::with_capacity(capacity);
        for _ in 0..capacity {
            slots.push(AtomicRingSlot::new(word_count));
        }
        Ok(Self {
            slots,
            mask: capacity - 1,
            max_payload_bytes,
            head: AtomicUsize::new(0),
            tail: AtomicUsize::new(0),
            dropped_count: AtomicU64::new(0),
        })
    }

    pub fn capacity(&self) -> usize {
        self.slots.len()
    }

    pub fn max_payload_bytes(&self) -> usize {
        self.max_payload_bytes
    }

    pub fn pending(&self) -> usize {
        let head = self.head.load(Ordering::Acquire);
        let tail = self.tail.load(Ordering::Acquire);
        head.wrapping_sub(tail)
    }

    pub fn dropped_count(&self) -> u64 {
        self.dropped_count.load(Ordering::Acquire)
    }

    pub fn push(&self, meta: WorkerSlotMeta, payload: &[u8]) -> Result<(), Lv2SpecError> {
        if payload.len() > self.max_payload_bytes {
            return Err(Lv2SpecError::PayloadTooLarge {
                len: payload.len(),
                max_len: self.max_payload_bytes,
            });
        }
        let head = self.head.load(Ordering::Relaxed);
        let tail = self.tail.load(Ordering::Acquire);
        if head.wrapping_sub(tail) >= self.slots.len() {
            self.dropped_count.fetch_add(1, Ordering::Relaxed);
            return Err(Lv2SpecError::QueueFull);
        }
        let slot = &self.slots[head & self.mask];
        slot.sequence.store(meta.sequence, Ordering::Relaxed);
        slot.instance_id.store(meta.instance_id, Ordering::Relaxed);
        slot.urid.store(meta.urid, Ordering::Relaxed);
        slot.kind_or_status
            .store(meta.kind_or_status, Ordering::Relaxed);
        slot.store_payload(payload);
        self.head.store(head.wrapping_add(1), Ordering::Release);
        Ok(())
    }

    pub fn pop(&self, out_buf: &mut [u8]) -> Result<Option<WorkerSlotMeta>, Lv2SpecError> {
        let tail = self.tail.load(Ordering::Relaxed);
        let head = self.head.load(Ordering::Acquire);
        if tail == head {
            return Ok(None);
        }
        let slot = &self.slots[tail & self.mask];
        let payload_len = slot.load_payload(out_buf)?;
        let meta = WorkerSlotMeta {
            sequence: slot.sequence.load(Ordering::Relaxed),
            instance_id: slot.instance_id.load(Ordering::Relaxed),
            urid: slot.urid.load(Ordering::Relaxed),
            kind_or_status: slot.kind_or_status.load(Ordering::Relaxed),
            payload_len,
        };
        self.tail.store(tail.wrapping_add(1), Ordering::Release);
        Ok(Some(meta))
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CyclePhase {
    Idle,
    ProcessingResponses,
    EndRunCompleted,
}

impl CyclePhase {
    fn label(self) -> String {
        match self {
            Self::Idle => String::from("空闲"),
            Self::ProcessingResponses => String::from("正在回传 work_response"),
            Self::EndRunCompleted => String::from("已完成 end_run"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerResponseRecord {
    pub sequence: u64,
    pub instance_id: u64,
    pub urid: Urid,
    pub status: WorkerStatus,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkerRequestRecord {
    pub sequence: u64,
    pub instance_id: u64,
    pub urid: Urid,
    pub kind: WorkerRequestKind,
    pub payload: Vec<u8>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct EndRunSummary {
    pub block_index: u64,
    pub processed_responses: usize,
    pub remaining_responses: usize,
}

pub struct WorkerScheduler {
    request_queue: LockFreeRingQueue,
    response_queue: LockFreeRingQueue,
    next_sequence: AtomicU64,
    block_index: u64,
    phase: CyclePhase,
    max_responses_per_block: usize,
    processed_in_block: usize,
}

impl WorkerScheduler {
    pub fn new(
        capacity: usize,
        max_payload_bytes: usize,
        max_responses_per_block: usize,
    ) -> Result<Self, Lv2SpecError> {
        let request_queue = LockFreeRingQueue::new(capacity, max_payload_bytes)?;
        let response_queue = LockFreeRingQueue::new(capacity, max_payload_bytes)?;
        Ok(Self {
            request_queue,
            response_queue,
            next_sequence: AtomicU64::new(1),
            block_index: 0,
            phase: CyclePhase::Idle,
            max_responses_per_block: max_responses_per_block.max(1),
            processed_in_block: 0,
        })
    }

    pub fn phase(&self) -> CyclePhase {
        self.phase
    }

    pub fn pending_requests(&self) -> usize {
        self.request_queue.pending()
    }

    pub fn pending_responses(&self) -> usize {
        self.response_queue.pending()
    }

    pub fn dropped_requests(&self) -> u64 {
        self.request_queue.dropped_count()
    }

    pub fn dropped_responses(&self) -> u64 {
        self.response_queue.dropped_count()
    }

    pub fn schedule_work(
        &self,
        instance_id: u64,
        urid: Urid,
        kind: WorkerRequestKind,
        payload: &[u8],
    ) -> Result<u64, Lv2SpecError> {
        let sequence = self.next_sequence.fetch_add(1, Ordering::Relaxed);
        let meta = WorkerSlotMeta {
            sequence,
            instance_id,
            urid: urid.get(),
            kind_or_status: kind.to_code(),
            payload_len: payload.len(),
        };
        self.request_queue.push(meta, payload)?;
        Ok(sequence)
    }

    pub fn take_next_request(&self) -> Result<Option<WorkerRequestRecord>, Lv2SpecError> {
        let mut buf = vec![0u8; self.request_queue.max_payload_bytes()];
        match self.request_queue.pop(&mut buf)? {
            None => Ok(None),
            Some(meta) => {
                let urid = Urid::try_new(meta.urid)?;
                buf.truncate(meta.payload_len);
                Ok(Some(WorkerRequestRecord {
                    sequence: meta.sequence,
                    instance_id: meta.instance_id,
                    urid,
                    kind: WorkerRequestKind::from_code(meta.kind_or_status),
                    payload: buf,
                }))
            }
        }
    }

    pub fn submit_response(
        &self,
        sequence: u64,
        instance_id: u64,
        urid: Urid,
        status: WorkerStatus,
        payload: &[u8],
    ) -> Result<(), Lv2SpecError> {
        let meta = WorkerSlotMeta {
            sequence,
            instance_id,
            urid: urid.get(),
            kind_or_status: status.to_code(),
            payload_len: payload.len(),
        };
        self.response_queue.push(meta, payload)
    }

    pub fn begin_run_cycle(&mut self) {
        self.block_index = self.block_index.saturating_add(1);
        self.phase = CyclePhase::ProcessingResponses;
        self.processed_in_block = 0;
    }

    pub fn deliver_work_responses(&mut self) -> Result<Vec<WorkerResponseRecord>, Lv2SpecError> {
        if self.phase != CyclePhase::ProcessingResponses {
            return Err(Lv2SpecError::InvalidProtocolPhase {
                expected: CyclePhase::ProcessingResponses.label(),
                actual: self.phase.label(),
            });
        }
        let mut delivered = Vec::new();
        let mut buf = vec![0u8; self.response_queue.max_payload_bytes()];
        while self.processed_in_block < self.max_responses_per_block {
            match self.response_queue.pop(&mut buf)? {
                None => break,
                Some(meta) => {
                    let urid = Urid::try_new(meta.urid)?;
                    delivered.push(WorkerResponseRecord {
                        sequence: meta.sequence,
                        instance_id: meta.instance_id,
                        urid,
                        status: WorkerStatus::from_code(meta.kind_or_status),
                        payload: buf[..meta.payload_len].to_vec(),
                    });
                    self.processed_in_block += 1;
                }
            }
        }
        Ok(delivered)
    }

    pub fn finish_end_run(&mut self) -> Result<EndRunSummary, Lv2SpecError> {
        if self.phase != CyclePhase::ProcessingResponses {
            return Err(Lv2SpecError::InvalidProtocolPhase {
                expected: CyclePhase::ProcessingResponses.label(),
                actual: self.phase.label(),
            });
        }
        self.phase = CyclePhase::EndRunCompleted;
        Ok(EndRunSummary {
            block_index: self.block_index,
            processed_responses: self.processed_in_block,
            remaining_responses: self.response_queue.pending(),
        })
    }

    pub fn reset_cycle_to_idle(&mut self) -> Result<(), Lv2SpecError> {
        if self.phase != CyclePhase::EndRunCompleted {
            return Err(Lv2SpecError::InvalidProtocolPhase {
                expected: CyclePhase::EndRunCompleted.label(),
                actual: self.phase.label(),
            });
        }
        self.phase = CyclePhase::Idle;
        Ok(())
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StateFlags(u32);

impl StateFlags {
    pub fn from_bits(bits: u32) -> Self {
        Self(bits)
    }

    pub fn bits(self) -> u32 {
        self.0
    }

    pub fn pod_only() -> Self {
        Self(0x01)
    }

    pub fn portable() -> Self {
        Self(0x02)
    }

    pub fn readable() -> Self {
        Self(0x04)
    }

    pub fn pod_and_portable() -> Self {
        Self(0x01 | 0x02 | 0x04)
    }

    pub fn is_pod(self) -> bool {
        (self.0 & 0x01) != 0
    }

    pub fn is_portable(self) -> bool {
        (self.0 & 0x02) != 0
    }

    pub fn is_readable(self) -> bool {
        (self.0 & 0x04) != 0
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StateValueKind {
    Pod { type_urid: Urid },
    Path,
    AbstractPath,
    StringUtf8,
}

impl StateValueKind {
    fn tag_byte(self) -> u8 {
        match self {
            Self::Pod { .. } => 1,
            Self::Path => 2,
            Self::AbstractPath => 3,
            Self::StringUtf8 => 4,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateProperty {
    pub key_urid: Urid,
    pub kind: StateValueKind,
    pub flags: StateFlags,
    pub data: Vec<u8>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StateSnapshot {
    pub plugin_uri: String,
    pub revision: u64,
    pub properties: BTreeMap<Urid, StateProperty>,
}

impl StateSnapshot {
    pub fn new(plugin_uri: &str, revision: u64) -> Result<Self, Lv2SpecError> {
        validate_uri(plugin_uri)?;
        Ok(Self {
            plugin_uri: plugin_uri.to_string(),
            revision,
            properties: BTreeMap::new(),
        })
    }

    pub fn insert_property(&mut self, prop: StateProperty) -> Result<(), Lv2SpecError> {
        if prop.key_urid.get() == 0 {
            return Err(Lv2SpecError::InvalidZeroUrid);
        }
        self.properties.insert(prop.key_urid, prop);
        Ok(())
    }

    pub fn canonical_checksum(&self) -> u64 {
        let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
        let feed = |h: &mut u64, bytes: &[u8]| {
            for &b in bytes {
                *h ^= u64::from(b);
                *h = h.wrapping_mul(0x0100_0000_01b3);
            }
        };
        feed(&mut hash, self.plugin_uri.as_bytes());
        feed(&mut hash, &self.revision.to_le_bytes());
        for (&key, prop) in &self.properties {
            feed(&mut hash, &key.get().to_le_bytes());
            feed(&mut hash, &[prop.kind.tag_byte()]);
            if let StateValueKind::Pod { type_urid } = prop.kind {
                feed(&mut hash, &type_urid.get().to_le_bytes());
            }
            feed(&mut hash, &prop.flags.bits().to_le_bytes());
            feed(&mut hash, &(prop.data.len() as u64).to_le_bytes());
            feed(&mut hash, &prop.data);
        }
        hash
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortabilityIssue {
    pub key_urid: Urid,
    pub message: String,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PortabilityReport {
    pub portable: bool,
    pub issues: Vec<PortabilityIssue>,
    pub checked_keys: BTreeSet<Urid>,
}

fn is_absolute_os_path(path: &str) -> bool {
    if path.starts_with('/') || path.starts_with('\\') {
        return true;
    }
    let bytes = path.as_bytes();
    if bytes.len() >= 3 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' {
        return bytes[2] == b'\\' || bytes[2] == b'/';
    }
    false
}

fn validate_abstract_path(path: &str) -> Result<(), String> {
    if path.is_empty() {
        return Err(String::from("AbstractPath 不能为空"));
    }
    if path.bytes().any(|b| b == 0) {
        return Err(String::from("AbstractPath 包含非法空字节"));
    }
    if is_absolute_os_path(path) {
        return Err(String::from("AbstractPath 禁止使用绝对路径"));
    }
    if path.contains('\\') {
        return Err(String::from("AbstractPath 必须统一使用正斜杠 '/'"));
    }
    for seg in path.split('/') {
        if seg == ".." {
            return Err(String::from("AbstractPath 禁止包含父目录逃逸段 '..'"));
        }
    }
    Ok(())
}

pub fn validate_state_portability(
    snapshot: &StateSnapshot,
    urid_map: &UridMap,
) -> Result<PortabilityReport, Lv2SpecError> {
    urid_map.verify_bijection()?;
    let mut issues = Vec::new();
    let mut checked_keys = BTreeSet::new();
    for (&key_urid, prop) in &snapshot.properties {
        checked_keys.insert(key_urid);
        if urid_map.unmap(key_urid).is_none() {
            issues.push(PortabilityIssue {
                key_urid,
                message: format!("属性键 URID {} 未在映射表中注册", key_urid.get()),
            });
        }
        match prop.kind {
            StateValueKind::Pod { type_urid } => {
                if !prop.flags.is_pod() {
                    issues.push(PortabilityIssue {
                        key_urid,
                        message: String::from("POD 属性缺少 pod 标记位"),
                    });
                }
                if !prop.flags.is_portable() {
                    issues.push(PortabilityIssue {
                        key_urid,
                        message: String::from("POD 属性缺少 portable 跨工程可移植标记"),
                    });
                }
                if urid_map.unmap(type_urid).is_none() {
                    issues.push(PortabilityIssue {
                        key_urid,
                        message: format!("POD 类型 URID {} 未在映射表中注册", type_urid.get()),
                    });
                }
                if let Some(type_uri) = urid_map.unmap(type_urid)
                    && (type_uri == Lv2WellKnownUris::atom_int()
                        || type_uri == Lv2WellKnownUris::atom_float())
                    && prop.data.len() != 4
                {
                    issues.push(PortabilityIssue {
                        key_urid,
                        message: format!(
                            "POD 标量 {} 字节长度应为 4，实际为 {}",
                            type_uri,
                            prop.data.len()
                        ),
                    });
                }
            }
            StateValueKind::Path => {
                let text = core::str::from_utf8(&prop.data).unwrap_or("");
                if text.is_empty() || text.bytes().any(|b| b == 0) {
                    issues.push(PortabilityIssue {
                        key_urid,
                        message: String::from("Path 属性编码非法或为空"),
                    });
                } else if is_absolute_os_path(text) {
                    issues.push(PortabilityIssue {
                        key_urid,
                        message: format!(
                            "Path 属性包含本机绝对路径 '{}'，需转换为 AbstractPath",
                            text
                        ),
                    });
                }
            }
            StateValueKind::AbstractPath => match core::str::from_utf8(&prop.data) {
                Ok(text) => {
                    if let Err(reason) = validate_abstract_path(text) {
                        issues.push(PortabilityIssue {
                            key_urid,
                            message: reason,
                        });
                    }
                }
                Err(_) => {
                    issues.push(PortabilityIssue {
                        key_urid,
                        message: String::from("AbstractPath 不是合法 UTF-8 编码"),
                    });
                }
            },
            StateValueKind::StringUtf8 => {
                if core::str::from_utf8(&prop.data).is_err() {
                    issues.push(PortabilityIssue {
                        key_urid,
                        message: String::from("UTF-8 字符串属性解码失败"),
                    });
                }
            }
        }
    }
    Ok(PortabilityReport {
        portable: issues.is_empty(),
        issues,
        checked_keys,
    })
}

pub fn convert_local_path_to_abstract(
    absolute_path: &str,
    project_root: &str,
) -> Result<String, Lv2SpecError> {
    let norm_root = project_root
        .trim_end_matches(['/', '\\'])
        .replace('\\', "/");
    let norm_path = absolute_path.replace('\\', "/");
    let prefix = format!("{}/", norm_root);
    let relative = norm_path.strip_prefix(&prefix).ok_or_else(|| {
        Lv2SpecError::NonPortableState(format!(
            "路径 '{}' 不在工程根目录 '{}' 下",
            absolute_path, project_root
        ))
    })?;
    if let Err(reason) = validate_abstract_path(relative) {
        return Err(Lv2SpecError::NonPortableState(reason));
    }
    Ok(relative.to_string())
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StagedCommit {
    pub staged_id: u64,
    pub temp_filename: String,
    pub checksum: u64,
    pub snapshot: StateSnapshot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CommitRecord {
    pub revision: u64,
    pub checksum: u64,
    pub filename: String,
}

#[derive(Debug, Clone)]
pub struct AtomicStateStore {
    namespace_tag: String,
    next_staged_id: u64,
    staged: BTreeMap<u64, StagedCommit>,
    active: Option<(CommitRecord, StateSnapshot)>,
    previous: Option<(CommitRecord, StateSnapshot)>,
}

impl AtomicStateStore {
    pub fn new(namespace_tag: &str) -> Self {
        Self {
            namespace_tag: namespace_tag.to_string(),
            next_staged_id: 1,
            staged: BTreeMap::new(),
            active: None,
            previous: None,
        }
    }

    pub fn active_record(&self) -> Option<&CommitRecord> {
        self.active.as_ref().map(|(rec, _)| rec)
    }

    pub fn active_snapshot(&self) -> Option<&StateSnapshot> {
        self.active.as_ref().map(|(_, snap)| snap)
    }

    pub fn stage_snapshot(
        &mut self,
        snapshot: StateSnapshot,
        urid_map: &UridMap,
    ) -> Result<StagedCommit, Lv2SpecError> {
        let report = validate_state_portability(&snapshot, urid_map)?;
        if !report.portable {
            let summary = report
                .issues
                .iter()
                .map(|i| i.message.as_str())
                .collect::<Vec<&str>>()
                .join("；");
            return Err(Lv2SpecError::NonPortableState(summary));
        }
        let checksum = snapshot.canonical_checksum();
        let staged_id = self.next_staged_id;
        self.next_staged_id = self.next_staged_id.saturating_add(1);
        let temp_filename = format!(
            "{}.rev{}.s{}.tmp",
            self.namespace_tag, snapshot.revision, staged_id
        );
        let entry = StagedCommit {
            staged_id,
            temp_filename,
            checksum,
            snapshot,
        };
        self.staged.insert(staged_id, entry.clone());
        Ok(entry)
    }

    pub fn commit_staged(&mut self, staged_id: u64) -> Result<CommitRecord, Lv2SpecError> {
        let entry = self
            .staged
            .remove(&staged_id)
            .ok_or(Lv2SpecError::StagedCommitNotFound(staged_id))?;
        let actual_checksum = entry.snapshot.canonical_checksum();
        if actual_checksum != entry.checksum {
            return Err(Lv2SpecError::ChecksumMismatch {
                revision: entry.snapshot.revision,
                expected: entry.checksum,
                actual: actual_checksum,
            });
        }
        let record = CommitRecord {
            revision: entry.snapshot.revision,
            checksum: actual_checksum,
            filename: format!(
                "{}.rev{}.state",
                self.namespace_tag, entry.snapshot.revision
            ),
        };
        self.previous = self.active.take();
        self.active = Some((record.clone(), entry.snapshot));
        Ok(record)
    }

    pub fn rollback_to_previous(&mut self) -> Result<CommitRecord, Lv2SpecError> {
        let prev = self
            .previous
            .take()
            .ok_or(Lv2SpecError::NoPreviousRevision)?;
        let record = prev.0.clone();
        self.active = Some(prev);
        Ok(record)
    }

    pub fn verify_active_checksum(&self) -> Result<bool, Lv2SpecError> {
        match &self.active {
            None => Ok(false),
            Some((rec, snap)) => {
                let actual = snap.canonical_checksum();
                if actual != rec.checksum {
                    return Err(Lv2SpecError::ChecksumMismatch {
                        revision: rec.revision,
                        expected: rec.checksum,
                        actual,
                    });
                }
                Ok(true)
            }
        }
    }
}

#[cfg(test)]
mod tests;
