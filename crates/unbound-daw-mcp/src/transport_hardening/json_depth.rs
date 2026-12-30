use super::TransportHardeningError;

pub const DEFAULT_MAX_JSON_DEPTH: usize = 48;
pub const DEFAULT_MAX_STRING_BYTES: usize = 1024 * 1024;
pub const DEFAULT_MAX_COLLECTION_ITEMS: usize = 4_096;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JsonScanConfig {
    pub max_depth: usize,
    pub max_string_bytes: usize,
    pub max_collection_items: usize,
}

impl Default for JsonScanConfig {
    fn default() -> Self {
        Self {
            max_depth: DEFAULT_MAX_JSON_DEPTH,
            max_string_bytes: DEFAULT_MAX_STRING_BYTES,
            max_collection_items: DEFAULT_MAX_COLLECTION_ITEMS,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct JsonScanSummary {
    pub max_observed_depth: usize,
    pub max_observed_string_bytes: usize,
    pub max_observed_collection_items: usize,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ContainerKind {
    Object,
    Array,
}

#[derive(Debug, Clone, Copy)]
struct FrameState {
    kind: ContainerKind,
    item_count: usize,
    has_content: bool,
}

pub struct JsonDepthScanner {
    config: JsonScanConfig,
}

impl Default for JsonDepthScanner {
    fn default() -> Self {
        Self::new(JsonScanConfig::default())
    }
}

impl JsonDepthScanner {
    pub const fn new(config: JsonScanConfig) -> Self {
        Self { config }
    }

    pub fn scan(&self, input: &str) -> Result<JsonScanSummary, TransportHardeningError> {
        let bytes = input.as_bytes();
        let mut stack: Vec<FrameState> = Vec::with_capacity(self.config.max_depth.min(64));
        let mut in_string = false;
        let mut escaped = false;
        let mut current_string_bytes = 0usize;

        let mut max_observed_depth = 0usize;
        let mut max_observed_string_bytes = 0usize;
        let mut max_observed_collection_items = 0usize;

        for (offset, &byte) in bytes.iter().enumerate() {
            if in_string {
                if escaped {
                    escaped = false;
                    current_string_bytes += 1;
                    if current_string_bytes > self.config.max_string_bytes {
                        return Err(TransportHardeningError::StringTooLong {
                            max_string_bytes: self.config.max_string_bytes,
                        });
                    }
                    continue;
                }
                match byte {
                    b'\\' => {
                        escaped = true;
                        current_string_bytes += 1;
                    }
                    b'"' => {
                        in_string = false;
                        if current_string_bytes > max_observed_string_bytes {
                            max_observed_string_bytes = current_string_bytes;
                        }
                        current_string_bytes = 0;
                    }
                    _ => {
                        current_string_bytes += 1;
                    }
                }
                if current_string_bytes > self.config.max_string_bytes {
                    return Err(TransportHardeningError::StringTooLong {
                        max_string_bytes: self.config.max_string_bytes,
                    });
                }
                continue;
            }

            match byte {
                b' ' | b'\t' | b'\r' | b'\n' => {}
                b'"' => {
                    if let Some(top) = stack.last_mut()
                        && !top.has_content
                    {
                        top.has_content = true;
                        top.item_count = 1;
                        if top.item_count > self.config.max_collection_items {
                            return Err(TransportHardeningError::CollectionTooLarge {
                                max_collection_items: self.config.max_collection_items,
                            });
                        }
                        if top.item_count > max_observed_collection_items {
                            max_observed_collection_items = top.item_count;
                        }
                    }
                    in_string = true;
                    escaped = false;
                    current_string_bytes = 0;
                }
                b'{' | b'[' => {
                    if let Some(top) = stack.last_mut()
                        && !top.has_content
                    {
                        top.has_content = true;
                        top.item_count = 1;
                        if top.item_count > self.config.max_collection_items {
                            return Err(TransportHardeningError::CollectionTooLarge {
                                max_collection_items: self.config.max_collection_items,
                            });
                        }
                        if top.item_count > max_observed_collection_items {
                            max_observed_collection_items = top.item_count;
                        }
                    }
                    let next_depth = stack.len() + 1;
                    if next_depth > self.config.max_depth {
                        return Err(TransportHardeningError::MaxDepthExceeded {
                            max_depth: self.config.max_depth,
                        });
                    }
                    if next_depth > max_observed_depth {
                        max_observed_depth = next_depth;
                    }
                    let kind = if byte == b'{' {
                        ContainerKind::Object
                    } else {
                        ContainerKind::Array
                    };
                    stack.push(FrameState {
                        kind,
                        item_count: 0,
                        has_content: false,
                    });
                }
                b'}' | b']' => {
                    let expected = if byte == b'}' {
                        ContainerKind::Object
                    } else {
                        ContainerKind::Array
                    };
                    let Some(popped) = stack.pop() else {
                        return Err(TransportHardeningError::MalformedJson {
                            offset,
                            reason: "unexpected closing delimiter".to_string(),
                        });
                    };
                    if popped.kind != expected {
                        return Err(TransportHardeningError::MalformedJson {
                            offset,
                            reason: "mismatched closing delimiter".to_string(),
                        });
                    }
                }
                b',' => {
                    let Some(top) = stack.last_mut() else {
                        return Err(TransportHardeningError::MalformedJson {
                            offset,
                            reason: "comma outside container".to_string(),
                        });
                    };
                    top.has_content = true;
                    top.item_count += 1;
                    if top.item_count > self.config.max_collection_items {
                        return Err(TransportHardeningError::CollectionTooLarge {
                            max_collection_items: self.config.max_collection_items,
                        });
                    }
                    if top.item_count > max_observed_collection_items {
                        max_observed_collection_items = top.item_count;
                    }
                }
                _ => {
                    if let Some(top) = stack.last_mut()
                        && !top.has_content
                    {
                        top.has_content = true;
                        top.item_count = 1;
                        if top.item_count > self.config.max_collection_items {
                            return Err(TransportHardeningError::CollectionTooLarge {
                                max_collection_items: self.config.max_collection_items,
                            });
                        }
                        if top.item_count > max_observed_collection_items {
                            max_observed_collection_items = top.item_count;
                        }
                    }
                }
            }
        }

        if in_string {
            return Err(TransportHardeningError::MalformedJson {
                offset: bytes.len(),
                reason: "unterminated string literal".to_string(),
            });
        }
        if !stack.is_empty() {
            return Err(TransportHardeningError::MalformedJson {
                offset: bytes.len(),
                reason: "unclosed json container".to_string(),
            });
        }

        Ok(JsonScanSummary {
            max_observed_depth,
            max_observed_string_bytes,
            max_observed_collection_items,
        })
    }
}
