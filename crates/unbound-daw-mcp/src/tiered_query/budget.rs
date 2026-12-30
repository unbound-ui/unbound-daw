use serde::{Deserialize, Serialize};

use super::types::TieredQueryError;

pub const MIN_RESPONSE_BUDGET_BYTES: usize = 4_096;
pub const DEFAULT_RESPONSE_BUDGET_BYTES: usize = 32_768;
pub const MAX_RESPONSE_BUDGET_BYTES: usize = 262_144;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ResponseByteBudget {
    pub max_bytes: usize,
}

impl Default for ResponseByteBudget {
    fn default() -> Self {
        Self {
            max_bytes: DEFAULT_RESPONSE_BUDGET_BYTES,
        }
    }
}

impl ResponseByteBudget {
    pub fn new(max_bytes: usize) -> Result<Self, TieredQueryError> {
        if !(MIN_RESPONSE_BUDGET_BYTES..=MAX_RESPONSE_BUDGET_BYTES).contains(&max_bytes) {
            return Err(TieredQueryError::BudgetOutOfRange {
                actual: max_bytes,
                min: MIN_RESPONSE_BUDGET_BYTES,
                max: MAX_RESPONSE_BUDGET_BYTES,
            });
        }
        Ok(Self { max_bytes })
    }

    pub fn from_option(max_bytes: Option<usize>) -> Result<Self, TieredQueryError> {
        match max_bytes {
            Some(bytes) => Self::new(bytes),
            None => Ok(Self::default()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BudgetedPage<T> {
    pub items: Vec<T>,
    pub returned_count: usize,
    pub total_count: usize,
    pub truncated_by_budget: bool,
    pub budget_bytes: usize,
    pub actual_bytes: usize,
    pub estimated_tokens: usize,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub next_cursor: Option<String>,
}

pub(crate) fn parse_offset_cursor(cursor: Option<&str>) -> Result<usize, TieredQueryError> {
    match cursor {
        None => Ok(0),
        Some(raw) => {
            let digits = raw
                .strip_prefix("offset:")
                .ok_or_else(|| TieredQueryError::InvalidCursor(raw.to_string()))?;
            digits
                .parse::<usize>()
                .map_err(|_| TieredQueryError::InvalidCursor(raw.to_string()))
        }
    }
}

pub(crate) fn encode_offset_cursor(offset: usize) -> String {
    format!("offset:{offset}")
}

pub fn paginate_with_budget<T>(
    all_items: &[T],
    offset: usize,
    limit: usize,
    budget: ResponseByteBudget,
) -> Result<BudgetedPage<T>, TieredQueryError>
where
    T: Serialize + Clone,
{
    let total_count = all_items.len();
    let start = offset.min(total_count);
    let max_end = start.saturating_add(limit).min(total_count);

    let mut page_items: Vec<T> = Vec::new();
    let mut truncated_by_budget = false;

    for (rel_idx, item) in all_items[start..max_end].iter().enumerate() {
        page_items.push(item.clone());
        let next_index = start + rel_idx + 1;
        let has_more_after = next_index < total_count;
        let probe_cursor = has_more_after.then(|| encode_offset_cursor(next_index));
        let probe = BudgetedPage {
            items: page_items.clone(),
            returned_count: page_items.len(),
            total_count,
            truncated_by_budget: false,
            budget_bytes: budget.max_bytes,
            actual_bytes: budget.max_bytes,
            estimated_tokens: budget.max_bytes / 4,
            next_cursor: probe_cursor,
        };
        let encoded_len = serde_json::to_string(&probe)
            .map_err(|err| TieredQueryError::Serialization(err.to_string()))?
            .len();

        if encoded_len > budget.max_bytes {
            page_items.pop();
            truncated_by_budget = true;
            break;
        }
    }

    let returned_count = page_items.len();
    let next_offset = start + returned_count;
    let next_cursor = if next_offset < total_count {
        Some(encode_offset_cursor(next_offset))
    } else {
        None
    };

    let mut final_page = BudgetedPage {
        items: page_items.clone(),
        returned_count,
        total_count,
        truncated_by_budget,
        budget_bytes: budget.max_bytes,
        actual_bytes: 0,
        estimated_tokens: 0,
        next_cursor,
    };

    for _ in 0..3 {
        let len = serde_json::to_string(&final_page)
            .map_err(|err| TieredQueryError::Serialization(err.to_string()))?
            .len();
        final_page.actual_bytes = len;
        final_page.estimated_tokens = len.div_ceil(4);
    }

    if final_page.actual_bytes > budget.max_bytes && !final_page.items.is_empty() {
        final_page.items.pop();
        final_page.returned_count = final_page.items.len();
        final_page.truncated_by_budget = true;
        final_page.next_cursor = Some(encode_offset_cursor(start + final_page.returned_count));
        for _ in 0..3 {
            let len = serde_json::to_string(&final_page)
                .map_err(|err| TieredQueryError::Serialization(err.to_string()))?
                .len();
            final_page.actual_bytes = len;
            final_page.estimated_tokens = len.div_ceil(4);
        }
    }

    Ok(final_page)
}
