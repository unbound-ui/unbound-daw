# 0023：视图层前瞻拆分治理与 Judge 四项双平台视觉精修

**Status**: accepted

我们决定在 Epoch 4（Milestone `#12`：`E4-views-modular-automation-polish`，关联 Spec `#97` 与 Codebase Map `#104`）对 `crates/unbound-daw/src` 中体量进入临界区（`>= 550` LOC）的四个核心前端文件——`views/timeline.rs`（`696` LOC）、`views/piano_roll.rs`（`631` LOC）、`views/mixer.rs`（`577` LOC）与 `app.rs`（`650` LOC）——按 Wave 1C 与 Wave 2 严格互斥的文件围栏分阶段拆分为高内聚目录模块（全部子文件 `< 550` LOC），并同步一次性根治 Epoch 3 Independent Visual & Acoustic Judge（`#1#issuecomment-8115610980`）移交的全部 4 项双平台视觉精修（**J1–J4**）。全链路严守纯 Rust + 原生 `unbound-ui`（Vulkan 1.3）、全仓零 `unsafe` / 零 `.rs` 解释性注释、零 `[ui_copy]` 内部词泄露与零 `[skip-visual]` 豁免。

## Context

截至 Epoch 3 合龙基线（`main` @ `39087926cf4097e90ae085b1222bb69e273f29df`），此前在 `ADR-0018` 中拆分的 `views/viewmodel/`、`bridge/` 与 `control/` 均保持 `< 550` LOC 健康体量，但仍有 4 个视图与壳层文件处于 `577–696` LOC 临界区间：

1. `crates/unbound-daw/src/views/timeline.rs`（`696` LOC）：同时承载工具栏、小节标尺、Loop Brace、轨道槽与 MIDI 片段渲染、变更对比幽灵层以及指针命中检测；Epoch 4 若直接叠加时间轴自动化曲线与节点交互，单文件将突破 `1,000` LOC。
2. `crates/unbound-daw/src/views/piano_roll.rs`（`631` LOC）：同时承载工具栏、琴键与网格、音符块与力度轨绘制、音符变更对比幽灵层与命中检测。
3. `crates/unbound-daw/src/views/mixer.rs`（`577` LOC）：同时承载对数推子换算、FX 槽位提取与渲染、Send/声像控件行、立体声电平条与通道条主布局。
4. `crates/unbound-daw/src/app.rs`（`650` LOC）：同时承载 `DawApp`/`DawAppState` 生命周期、动作分发、智能协同预览/回滚协调及键盘/帧时钟事件路由；Epoch 4 Wave 2 还需接入 `.mid`、自动保存恢复与音色匹配会话接线。

同时，Epoch 3 双平台真机实拍（Linux Lavapipe `1280×800` 与 Windows WinVDD `1296×840`）中 Independent Judge 记录了 4 项面向制作人观感的非阻断精修项（J1–J4）：

- **J1（Windows 导出文件名末尾 `.wa` 裁切）**：`views/layout.rs` 的 `build_toast_capsule` 与 `build_collab_strip_with_diff` 共享 `daw_ws_collab_row` 水平空间。Windows 字体字宽略宽于 Linux，导致 `导出完成：unbound-daw-mixdown.wav`（29 字符，未达 `DEFAULT_TOAST_MAX_CHARS = 44`）在右侧详情徽标（`375 KB · -20.4 LUFS · -5.9 dB`）挤压下末尾 `v` 被截断为 `.wa`。
- **J2（混音台含 FX 槽位通道条发送胶囊右缘溢出与贴底）**：`views/mixer.rs` 通道条列宽 `132px`（卡片内部可用宽度约 `108px`），`daw_mix_knobs` 单行并排 `声像 C` 与 `发送量 -∞` / `发送 -10` 时右缘溢出卡片边界；且含 FX 槽位的通道条叠加固定 `92px` 推子画布后贴近抽屉底边。
- **J3（白盒参数抽屉底排滑块留白偏紧）**：`views/whitebox.rs` 在 `1280×800` 默认底部抽屉高度（`240px`）下，扣除 `32px` 页签栏与标题行后，2×3 参数网格最底排「起音时间 / 释音时间」滑块手柄距窗口底边仅约 `2px`。
- **J4（Windows 深色 `Pad` 色值偏蓝）**：`views/viewmodel/mod.rs` 的 `track_color_token(3)` 映射为 `Token::ACCENT`（标签「强调青」），在 Windows 深色主题下解析为饱和中蓝，与 Linux 浅青观感不一致且接近 `Drums` 主色蓝。

## Decision

### 1. 视图与壳层前瞻拆分治理（A2 · 全员 `< 550` LOC）

所有目录拆分严格通过各目录 `mod.rs` 的 `pub use` 维持既有对外 `pub` API 向后兼容，严禁产生模块间循环依赖。

#### A. Wave 1C 独占拆分（仅触碰 `crates/unbound-daw/src/views/**`）

1. **`crates/unbound-daw/src/views/timeline/`**（替代原 `timeline.rs`，696 LOC）：
   - `timeline/mod.rs`（~170 LOC）：公开常量（`TIMELINE_RULER_HEIGHT_PX`、`TIMELINE_LOOP_LANE_HEIGHT_PX`、`LOOP_BRACE_HANDLE_PX`、`CLIP_RESIZE_HANDLE_PX`、`KEY_TIMELINE_*`）、工具栏（含自动化曲线开关与参数目标选择）、顶层容器与 `pub use` 重导出；
   - `timeline/canvas.rs`（~260 LOC）：小节标尺、拍线、Loop Brace、轨道槽、MIDI 片段、`push_clip_ghost_overlays` 与播放头绘制；
   - `timeline/automation.rs`（~250 LOC）：时间轴自动化曲线与关键帧叠加渲染（详见 `ADR-0024`）；
   - `timeline/hit_test.rs`（~130 LOC）：`hit_test_loop_brace`、`hit_test_timeline_clip` 及自动化关键帧/曲线段命中检测。
2. **`crates/unbound-daw/src/views/piano_roll/`**（替代原 `piano_roll.rs`，631 LOC）：
   - `piano_roll/mod.rs`（~175 LOC）：公开常量、`is_black_key`、`format_pitch_name`、工具栏与容器布局及重导出；
   - `piano_roll/canvas.rs`（~260 LOC）：琴键、网格、音符块、力度轨、框选与播放头绘制；
   - `piano_roll/ghost.rs`（~130 LOC）：`push_note_ghost_overlays` 音符变更对比幽灵层绘制；
   - `piano_roll/hit_test.rs`（~70 LOC）：`hit_test_piano_key`、`hit_test_piano_note`。
3. **`crates/unbound-daw/src/views/mixer/`**（替代原 `mixer.rs`，577 LOC）：
   - `mixer/mod.rs`（~120 LOC）：公开常量、`build_mixer_panel`、`build_mixer_panel_with_diff`、主总线卡片与重导出；
   - `mixer/fader_math.rs`（~120 LOC）：对数推子换算、微调步进与增益差异徽标；
   - `mixer/fx_sends.rs`（~130 LOC）：`FxSlotSummary`、FX 节点简称、紧凑 FX 插入槽位与 Send/声像控件行；
   - `mixer/strip.rs`（~220 LOC）：通道条主布局、推子与立体声电平表绘制及高度自适应。
4. **`views/viewmodel/` 防膨胀保护**：
   - `views/viewmodel/actions.rs` 现状已达 `523` LOC，新增自动化曲线与音色匹配动作编译时必须抽离至 `views/viewmodel/automation.rs`（~180 LOC），确保 `views/viewmodel/` 全部子文件维持 `< 550` LOC。

#### B. Wave 2 Consolidator 拆分规划（`crates/unbound-daw/src/app/`，替代原 `app.rs`，650 LOC）

为保障 Wave 1 三轨零冲突，`app.rs` 保持 Wave 1 禁区，由 Wave 2 Consolidator 统一拆分为 4 个子文件（全员 `< 550` LOC）：
- `app/mod.rs`（~160 LOC）：`DawApp`、`DawAppState`、`new`/`with_bridge`、`sync_workspace_from_bridge`、`inspect_summary` 与 `Application` trait 入口；
- `app/actions.rs`（~280 LOC）：`apply_action`、`apply_workspace_action`（含自动化、音色匹配、自动保存恢复与 `.mid` 分发）；
- `app/collab.rs`（~150 LOC）：智能协同预览、A/B 试听、一键回滚与音色匹配候选试听协调；
- `app/events.rs`（~110 LOC）：`reduce`（`Tick`/`Theme`/`Key` 快捷键与交互路由）及 `on_after_layout`。

### 2. Judge 四项双平台视觉精修（J1–J4 · Wave 1C 落地）

1. **J1：导出文件名自适应宽度防 `.wa` 裁切（`views/layout.rs`）**
   - 协作行收紧组件间距（`gap(3.0)`），`build_toast_capsule` 内边距收敛至 `Edges::ltrb(6.0, 2.0, 6.0, 2.0)`，消息文本容器启用弹性宽度分配；
   - 新增 `compute_toast_max_chars(available_width_px: f32) -> usize`，按 Windows 较宽字宽保守系数（ASCII `7.8px/char`、CJK `12.5px/char`）动态计算字符预算；在 `1280×800` / `1296×840` 下为默认 `导出完成：unbound-daw-mixdown.wav` 保留充足宽度实现零裁切；
   - 超长自定义文件名通过 `elide_middle_preserving_extension` 执行中间省略并强制保留 `.wav`/`.mid` 扩展名；当协同行同时展示差异幽灵层徽标导致横向剩余宽度低于阈值（`< 360px`）时，自动将 Toast 胶囊切换至独立紧凑通知行渲染，避免任何平台出现尾部 1 字符裁切。

2. **J2：混音台含 FX 槽位通道条紧凑排版与零溢出（`views/mixer/{fx_sends.rs, strip.rs}`）**
   - 通道条列宽从 `132.0px` 微调至 `138.0px`，内部垂直 `gap` 统一为 `3.0px`；
   - 统一 `daw_mix_knobs` 行紧凑简写：**声像**显示 `像 C` / `像 L20` / `像 R20`，**发送**显示 `送 -10`（启用）/ `送 关`（禁用）/ `送 -∞`（未挂载发送），无障碍 `accessible_name` 保持完整自然中文（「复位 轨道 声像」「切换 轨道 发送量」），确保按钮与徽标 100% 落在卡片内部边界内；
   - 推子+立体声电平画布高度按该轨 FX 槽位数量自适应缩放：`0` 个槽位 `88.0px`、`1–2` 个槽位 `72.0px`、`3–4` 个槽位 `60.0px`，同时通道条底部预留 `>= 8px` 呼吸留白，彻底消除贴近窗口底边的问题。

3. **J3：白盒参数抽屉底排滑块 `>= 12px` 安全留白与内滚（`views/whitebox.rs`）**
   - 保持 `WHITEBOX_DRAWER_PADDING_BOTTOM_PX >= 16.0`（测试硬断言 `>= 12.0`）；
   - 将抽屉标题字号微调至 `12.0px`、列内滑块行间距收紧至 `gap(2.0)`，保证在 `1280×800` 默认 `240px` 底部抽屉高度下，2×3 参数网格最底排「起音时间 / 释音时间」滑块手柄下方保有实测 `>= 12px` 安全留白；
   - 当变更对比 Diff 幽灵条激活或扩展物理建模参数使内容高度超出可用抽屉高度时，容器启用内部垂直滚动或视口高度自适应，杜绝任何底边裁切。

4. **J4：Windows 深色 `Pad` 轨色对齐 Linux 浅青（`views/tracks.rs`、`views/viewmodel/mod.rs`、`views/timeline/canvas.rs`、`views/mixer/strip.rs`）**
   - 保留 `track_color_token(color_index)` 供语义回退与旧测试兼容；
   - 新增双平台一致的绘图色解析函数 `track_color_draw(color_index: u8, is_dark: bool) -> Draw2dColor` 与 `track_accent_bar_draw(color_index: u8, is_dark: bool) -> Draw2dColor`；
   - 对 `color_index == 3`（`Pad` / 强调青），在深色模式固定高辨识度浅青色值（主填充 `rgba(0.22, 0.78, 0.84, 1.0)`、顶边高亮 `rgba(0.45, 0.90, 0.94, 1.0)`），在浅色模式固定高对比深青（主填充 `rgba(0.06, 0.56, 0.64, 1.0)`），确保 Windows WinVDD 与 Linux Lavapipe 深浅双主题下 `Pad` 色彩观感一致，并与 `Drums` 主色蓝明确分离。

## Considered Options

- **暂缓拆分，待单文件超过 1,000 LOC 再治理**：Epoch 4 需向 `timeline.rs` 新增自动化曲线渲染与节点交互、向 `app.rs` 接入跨轨会话与自动保存，推迟拆分将直接触发体量失控并导致 Wave 1C 与 Wave 2 合并冲突。
- **在 Wave 1C 直接拆分 `app.rs`**：越界破坏 Wave 1 互斥文件围栏，与 Wave 2 整合 Track A/B/C 跨轨接线发生剧烈冲突。
- **仅靠缩短导出默认文件名规避 J1**：治标不治本，无法覆盖用户自定义长文件名或协同徽标同时激活的场景；弹性宽度 + 保守字宽预算 + 保留扩展名中间省略可彻底根治。
- **通过修改 `unbound-ui` 全局 `Token::ACCENT` 修复 J4**：会连带改变全局所有使用 `Token::ACCENT` 的按钮与高亮组件，波及面不可控；在轨色绘图层对 `Pad`（`color_index == 3`）定向校准最为安全可控。

## Consequences

- `crates/unbound-daw/src` 中原 4 个临界体量文件全部拆分收敛至 `< 550` LOC，为 Epoch 4 及后续音频/可视化特性演进提供清晰的高内聚边界。
- Epoch 3 Judge 移交的 4 项双平台视觉精修（J1–J4）全部具备源码级确定方案与可自动化的无头/双平台实拍验收断言。
- Wave 1C 与 Wave 2 文件围栏完全互斥，保障 Epoch 4 三轨并行施工零冲突。
