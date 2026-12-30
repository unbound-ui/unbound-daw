pub const UI_COPY_CATALOG: &[(&str, &str)] = &[
    ("title", "同声传译与发言仲裁主控台"),
    ("tab_floor", "原声队列"),
    ("tab_relay", "语种中继矩阵"),
    ("chairman_override", "主席优先打断"),
    ("cough_mute", "咳嗽静音保护"),
    ("handover_timer", "译员交接倒计时"),
    ("open_mics_badge", "当前开麦席位"),
    ("booth_bus_a", "主输出 A"),
    ("booth_bus_b", "辅输出 B"),
    ("booth_bus_c", "备输出 C"),
    ("relay_hop_direct", "直译原声"),
    ("relay_hop_single", "单跳中继"),
    ("relay_hop_double", "双跳中继"),
    ("empty_queue", "当前无排队代表"),
    ("empty_booths", "当前无已注册同传译员间"),
    ("floor_source_label", "原声语言"),
    ("chairman_badge", "主席"),
    ("delegate_badge", "代表"),
    ("state_live", "发言中"),
    ("state_queued", "排队中"),
    ("state_muted", "已静音"),
    ("cough_active", "已咳嗽静音"),
    ("cough_ready", "音频正常"),
    ("handover_alert", "即将轮班"),
    ("col_booth", "译员间"),
    ("col_source", "监听源"),
    ("col_relay", "中继层级"),
    ("col_outputs", "输出总线 A / B / C"),
    ("col_status", "静音与交接"),
    (
        "status_override_on",
        "主席优先已激活：代表席位已全部压制静音",
    ),
    ("status_override_off", "常规发言仲裁模式运行中"),
    ("relay_hop_overflow", "超出跳数"),
    ("selected_booth_prefix", "已选中译员间"),
];

#[must_use]
pub fn lookup_copy(key: &str) -> &'static str {
    for (entry_key, value) in UI_COPY_CATALOG {
        if *entry_key == key {
            return value;
        }
    }
    ""
}

#[must_use]
pub fn format_open_mics_badge(active: usize, limit: usize) -> String {
    format!("{}：{}/{}", lookup_copy("open_mics_badge"), active, limit)
}

#[must_use]
pub fn format_floor_source_badge(floor_label: &str) -> String {
    format!("{}：{}", lookup_copy("floor_source_label"), floor_label)
}

#[must_use]
pub fn format_relay_hop_label(relay_hops: u8) -> &'static str {
    match relay_hops {
        0 => lookup_copy("relay_hop_direct"),
        1 => lookup_copy("relay_hop_single"),
        2 => lookup_copy("relay_hop_double"),
        _ => lookup_copy("relay_hop_overflow"),
    }
}

#[must_use]
pub fn format_countdown_secs(secs: u32) -> String {
    let minutes = secs / 60;
    let seconds = secs % 60;
    format!("{:02}:{:02}", minutes, seconds)
}

#[must_use]
pub fn format_seat_role_badge(is_chairman: bool) -> &'static str {
    if is_chairman {
        lookup_copy("chairman_badge")
    } else {
        lookup_copy("delegate_badge")
    }
}

#[must_use]
pub fn format_seat_state_badge(is_live: bool, overridden: bool) -> &'static str {
    if overridden {
        lookup_copy("state_muted")
    } else if is_live {
        lookup_copy("state_live")
    } else {
        lookup_copy("state_queued")
    }
}

#[must_use]
pub fn format_booth_count_subtitle(booth_count: usize, queue_count: usize) -> String {
    format!("译员间 {} 路 · 排队代表 {} 人", booth_count, queue_count)
}

#[must_use]
pub fn format_footer_status(override_active: bool, selected_booth_id: Option<u8>) -> String {
    let base = if override_active {
        lookup_copy("status_override_on")
    } else {
        lookup_copy("status_override_off")
    };
    match selected_booth_id {
        Some(id) => format!(
            "{} · {} #{}",
            base,
            lookup_copy("selected_booth_prefix"),
            id
        ),
        None => base.to_string(),
    }
}

#[must_use]
pub fn format_handover_text(remaining_secs: u32, alert_threshold_secs: u32) -> String {
    let clock = format_countdown_secs(remaining_secs);
    if remaining_secs <= alert_threshold_secs {
        format!("{} {}", lookup_copy("handover_alert"), clock)
    } else {
        clock
    }
}
