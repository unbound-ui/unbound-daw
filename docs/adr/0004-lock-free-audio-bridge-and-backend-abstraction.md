# 0004：三通道无锁热切换桥接、零音频线程析构与双后端音频抽象

**Status**: accepted

我们决定在 `unbound-daw-audio` 中以三通道纯无锁桥接与双实现 `AudioBackend` 抽象隔离实时音频线程与非实时控制/UI 线程：
1. **三通道无锁架构（严禁音频线程 `Drop`）**：
   - **计划热切换与延迟回收**：采用双向无锁单生产者单消费者队列 `rtrb >= 0.4`（规避 `rtrb < 0.3.5` 的 `RUSTSEC-2026-0274` 漏洞），由 `plan_tx` 将新 `Box<CompiledRenderPlan>` 推入音频线程，旧计划在 64 帧线性交叉淡入淡出完成后经 `retired_tx` 归还非实时线程释放；内核预留 1 个固定旧计划槽位实现零分配淡出，若 `retired_tx` 已满则暂缓切换并递增 `swap_deferred_count`，**绝不在音频线程触发堆释放**。
   - **实时控制与试奏命令**：通过定长 `rtrb` 队列传递 `Copy + 'static` 枚举 `EngineCommand`（含 `Play`、`Pause`、`Stop`、`SeekFrame`、`SetLoop`、`AllNotesOff`、`LiveNoteOn`、`LiveNoteOff`），让桌面壳可直接零延迟试奏而不污染工程事务栈。
   - **只读遥测回传**：通过 `triple_buffer 9.x`（wait-free SPSC）回传纯 `Copy` POD 结构体 `EngineSnapshot`（含 `playhead_frame`、`active_revision`、`is_playing`、`loop_enabled`、`peak_l/r`、`rms_l/r`、`clip_count`、`nan_inf_count`、`xrun_count`、`block_counter`、`swap_deferred_count` 与 3-band 频带能量），供桌面 UI 异步无阻塞渲染。
2. **双实现 `AudioBackend` 与 Feature 边界**：
   - **`NullClockBackend`（始终编译可用、零硬件依赖）**：提供 `ManualStep`（测试逐块极速驱动，用于双路径逐比特一致性与 1000+ 块 `assert_no_alloc` 零分配硬门禁）与 `WallClock`（独立线程按固定采样率节拍实时驱动真实 `process_block` 并刷新 `EngineSnapshot`，供无声卡 CI 验证真出声与 UI 遥测联动）。
   - **`CpalBackend`（可选 feature `cpal-backend`，`default = []`）**：基于纯 Rust `cpal 0.18`（显式调用 `play()`、请求 `f32` 输出并经零分配环形缓冲切块适配 `BLOCK_FRAMES = 128`）；若运行时无可用输出设备，显式返回 `AudioError::NoOutputDevice`，严禁静默降级到 `NullClockBackend`。

## Considered Options

- **使用 `arc-swap` 传递 `Arc<CompiledRenderPlan>`**：读端无锁，但当写端在音频回调持有 guard 期间替换 `Arc` 时，读端释放 guard 会把最后一个强引用 `Drop` 落在音频线程上，直接违反零音频线程堆释放红线。
- **使用 `Mutex` / `try_lock` 保护计划指针**：存在优先级反转与不可控抖动，且 `try_lock` 失败路径难以与安全回收统一建模。
- **将 `cpal` 设为默认强依赖**：在无 ALSA 开发库（`libasound2-dev`）的轻量 Linux 无头 CI 环境下会导致基础测试编译失败；将 `cpal-backend` 设为显式可选 feature 既保证无头 CI 零摩擦，又让桌面壳与带声卡依赖的 CI job 显式启用并编译验证。
- **依赖 `basedrop` 等陈旧垃圾回收 crate**：维护停滞且增加了额外 `unsafe` 信任面；双向 `rtrb` 配合固定旧计划槽位即可用极简安全 Rust 闭环零 `Drop` 回收。

## Consequences

- `unbound-daw-audio` 与 `unbound-ui` 保持严格零依赖；集成测试使用 `assert_no_alloc = "1.1"` 在 `NullClockBackend` 连续运行 1000+ 块（含计划热切换与实时命令注入）期间硬校验 0 次堆分配与 0 次堆释放。
- `E1-ui-shell-visual` 可直接消费纯 `Copy` 的 `EngineSnapshot` 与 `EngineCommand`（含 `LiveNoteOn`/`LiveNoteOff`），无需等待声卡硬件即可在 Linux Lavapipe / Windows VDD 实况视觉验收中驱动真实走带与电平表。
- `cpal 0.18` 在 macOS CoreAudio / Windows WASAPI 下的实际变长回调与 XRun 上报一致性将在对应实施工单中补充真机/桌面环境验证。
