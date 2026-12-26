# 0008：DAW 对数电平表、自适应工作区布局、视觉打磨与 60fps 零阻塞渲染策略

**Status**: accepted

我们决定在 Epoch 2 对 `crates/unbound-daw/` 的工作区布局、电平表标尺、白盒参数控件、顶栏状态密度、跨平台窗口边缘对齐与 60fps 渲染管线进行系统化升级，完整吸收 Epoch 1 Independent Judge（`#1#issuecomment-8105002642`）全部 4 项轻量视觉打磨注记与 5 项 UI/UX 优先建议，同时严守音频回调零阻塞、纯 Rust + `unbound-ui` 原生与 `gate.toml [ui_copy]` 零内部词泄露红线。

## 核心架构与视觉决策

### 1. 对数 dBFS 三色分段电平表与峰值保持（吸收注记 #4 与建议 #1）

- **对数标尺映射**：淘汰 Epoch 1 的线性振幅百分比映射（避免 `-16.6 dBFS` 正常乐音挤在底部 `8%` 区间），统一采用分段对数 dBFS 映射（范围 `-60.0 dBFS` 至 `0.0 dBFS`，静音底噪阈值 `<= -60.0 dBFS` 归零）：
  - 刻度标尺固定标注 `-60`、`-24`、`-12`、`-6`、`0 dBFS` 基准线；
  - 颜色严格采用语义 `Token` 三色分段：`[-60, -12)` 使用 `Token::SUCCESS`（安全绿）、`[-12, -3)` 使用 `Token::WARNING`（警示黄）、`[-3, 0]` 及削波指示灯使用 `Token::ERROR`（过载红），零硬编码 RGB。
- **峰值保持（Peak Hold）与 RMS 叠加**：UI 侧维护轻量视觉状态 `MeterHoldState`（仅作用于显示层，不回写引擎），峰值横线保持 `1200 ms` 后按 `24 dB/s` 平滑回落，并在电平条顶部/底部显示精确 `dB` 读数（如 `-16.6 dB` 或 `-∞ dB`）与削波锁存指示（点击复位）；叠加立体声 RMS 亮条以区分瞬态与响度。
- **消费主线 `#6` `AudioEngineSnapshot` 契约**：主总线继续消费双声道峰值/RMS，同时向主线 `#6` 明确提出定长零分配快照扩展字段：`track_meters: [TrackMeterSlot; MAX_METER_TRACKS]`（含 `track_id`, `peak_l`, `peak_r`, `rms_l`, `rms_r`, `clipped`）、`bus_meters: [BusMeterSlot; MAX_METER_BUSES]` 与 `dsp_load_percent: f32`。Wave 1 独立施工期及快照未填充时诚实回退为 `-∞ dB` / `0%`，绝不伪造动画。

### 2. 自适应铺满工作区、可拖拽分栏与底部折叠抽屉（吸收注记 #2 与建议 #2）

- **全视口自适应铺满**：主工作区根容器与多轨时间轴画布全部使用 `flex_grow` + 百分比宽高铺满整个应用视口，彻底消除 Epoch 1 卡片内右侧 15%–20% 空白与底部状态栏上方的大块死白。
- **可拖拽分栏（SplitPane）与底部折叠抽屉**：
  - 上半主区为多轨编曲时间轴（左侧可调宽轨道头 + 右侧铺满编曲画布）与右侧紧凑主总线电平表；
  - 下半区引入可拖拽调整高度且支持一键折叠/展开的底部抽屉，提供三个互斥切换页签：**「钢琴卷帘」**、**「混音台」**、**「白盒参数」**；折叠后编曲时间轴自动扩展占满剩余垂直空间。

### 3. 精简白盒参数控件与紧凑微调交互（吸收注记 #1 与建议 #3）

- **消除重复标签**：移除白盒合成器滑块上方重复渲染的中文参数名，每个参数采用“单行紧凑头（参数名 + 右对齐实时数值胶囊）+ 无重复标题滑块/紧凑旋钮”的布局，显著提升垂直信息密度，为 Epoch 2 扩展多段 EQ/滤波/压缩/延迟/混响 FX 机架留足空间。
- **紧凑旋钮与精细微调交互**：支持双击复位默认值、滚轮与按住 `Shift` 键 `0.1x` 精细微调、以及点击数值胶囊内联编辑目标值；所有调节在释放或回车确认时经 `TransactionBus` 提交单笔原子事务。

### 4. 顶栏信息密度、轻量 Toast 与合规中文协同入口（吸收建议 #5 与 `gate.toml [ui_copy]`）

- **顶栏走带增强**：在保持主命令栏顶层预算紧凑（`Compact` 密度）的前提下，增补拍号显示（如 `4/4`）、轻量化 CPU 负载与 XRun 状态胶囊（正常隐性中性态，出现 `xrun_count > 0` 或过载时高亮警示）、以及播放中 BPM 微调的即时视觉反馈。
- **轻量 Toast / 状态胶囊**：WAV 导出与工程保存/加载结果通过统一非阻塞轻量通知层（`NoticeHost` / 底部状态胶囊）呈现，包含文件大小与路径快捷提示，绝不以页内条件横幅下推主工作区。
- **Agent 协同入口零内部词泄露**：面向主线 `#5` 预留的桌面协同入口（状态胶囊与审查面板）严格遵守 `.pengj-templates/gate.toml` `[ui_copy]` 禁词表，所有用户态文案仅使用自然中文——**「智能协同」**、**「变更对比」**、**「A/B 试听」**、**「一键回滚」**，严禁出现 `MCP`、`PatchGraph`、`EngineSnapshot`、`BpmMilli`、`PPQ`、`ViewBuilder` 等内部标识。

### 5. Linux Xvfb 顶边留白与底边亮线修复（吸收注记 #3）

- **顶边安全内边距与底边无缝收口**：在桌面壳根容器与 `TitleBar` 区域统一增加顶部 `2–4px` 安全留白（确保 Linux `1280x800` 无头 Xvfb 实拍中标题与窗口控制按钮不紧贴上边缘），同时将根容器背景 `Token::SURFACE` 严格铺满 `100%` 视口并消除底部状态栏外侧多余描边/圆角溢出，根治 Linux Xvfb 实拍底边 `1px` 亮线问题。

### 6. 高密度 60fps 渲染与音频线程零阻塞隔离策略

- **视口裁剪与局部脏区更新**：
  - 时间轴与钢琴卷帘仅针对当前可见 Tick 区间与可见音高/轨道区间生成 `Draw2dCommand`（视口外 Clip、音符与网格线全部裁剪，单帧图元数受视口面积而非工程总长度约束）；
  - 播放推进与电平跳动在 `AppEvent::Tick` 中仅返回 `DirtyFlags::PAINT`（绝不触发 `DirtyFlags::LAYOUT` 全树重排），仅在分栏拖拽、抽屉折展、缩放或轨道增删时才触发 `DirtyFlags::LAYOUT`；
  - 静止态且峰值回落归零后返回 `DirtyFlags::NONE`，避免空闲空转消耗 CPU/GPU。
- **音频线程严格单向异步隔离**：
  - UI 线程通过 `AudioEngineController::latest_snapshot()` 以无锁原子/三缓冲方式读取降采样后的 `AudioEngineSnapshot`，永不持锁等待音频线程；
  - 在 Linux Lavapipe 软渲染或超高密度画布导致 UI 帧率下降时，音频回调线程仍以固定 `BLOCK_FRAMES` 节奏零分配运行，仅自然丢弃过期的视觉中间帧，确保 UI 波动绝不反向阻塞音频输出或诱发 XRun。
- **延续 Living Fog of War 基线**：`crates/unbound-daw/src/main.rs` 严守 `.with_desktop_startup_warmup(false)`；Linux 实拍环境保持 `fonts-noto-cjk`；控制面启动继续显式携带 `--ctl --ctl-http --ctl-no-auth`；全流程保持零 `[skip-visual]` 豁免。

## Considered Options

- **保留线性百分比电平表仅放大显示增益**：无法真实反映人耳对响度的对数感知，且难以区分 `-12 dBFS` 正常动态与 `-3 dBFS` 削波预警边界。
- **在每帧 `AppEvent::Tick` 触发 `DirtyFlags::LAYOUT | DirtyFlags::PAINT`**：编码最省事，但在多轨时间轴 + 钢琴卷帘高图元密度下会导致 60fps 帧耗时飙升，在 Lavapipe 软件渲染下严重掉帧。
- **为了追求极致电平响应让 UI 线程直接锁住音频环形缓冲读原始 PCM**：直接违背音频回调零阻塞锁宪法红线，极易在 UI 卡顿时造成音频爆音与 XRun。
- **在 UI 侧按内部协议名直接命名「MCP 面板」「PatchGraph 编辑器」**：直接触发 `gate.toml [ui_copy]` 门禁拦截且损害面向音乐人的产品品味。

## Consequences

- Epoch 1 Independent Judge 提出的全部 4 项轻量视觉打磨与 5 项 UI 优先建议一次性形成可验收、可回归测试的工程规范，彻底升级桌面工作台的专业 DAW 手感。
- 通过视口裁剪、`DirtyFlags::PAINT` 局部刷新与无锁快照隔离，确保高密度时间轴/钢琴卷帘在硬件 Vulkan 与 Linux Lavapipe 环境下均可平稳运行且对音频线程零反压。
- 面向 Wave 2 `Consolidator` 明确了 `AudioEngineSnapshot` 消费契约与双平台无豁免实拍验收基准（更新 `.github/visual-manifest.toml` 与场景覆盖编曲/钢琴卷帘/混音台/白盒抽屉/对数电平表）。
