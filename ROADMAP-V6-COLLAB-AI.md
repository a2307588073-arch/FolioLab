# Local Paper Vault V6 需求分析与开发拆解文档

> **定位**：将 `local-paper-vault` 从单机科研文献管理器升级为 **「内置阅读批注 + 局域网群组公共论文库 + 多人实时共读聊天室 + 本地 AI 智能整理」** 的课题组级桌面科研工作台。  
> **当前技术栈**：Rust + `eframe`/`egui 0.31` + `rusqlite`（SQLite）+ `WordCraft` / `Microsoft Word` / `EndNote` 联动。  
> **文档用途**：本文档既用于需求与架构评审，也已拆解为可直接派发给 AI 编程助手（如 Gemini）逐步执行的阶段任务包（Phase 0 – Phase 4）。

---

## 一、需求全景与核心架构深度分析

### 1.1 四大核心模块依赖关系

这四个功能不是孤立的，它们存在明确的**底层依赖顺序**：

```mermaid
flowchart LR
    P0["Phase 0: 代码模块化重构<br/>拆分 4600 行 main.rs"] --> P1["Phase 1: 内置 PDF 阅读器<br/>高亮 / 下划线 / 批注 / 坐标归一化"]
    P1 --> P2["Phase 2: 局域网群组公共论文库<br/>Host-Peer 同步 / 多级文件夹 / PDF 按需拉取"]
    P2 --> P3["Phase 3: 论文共读聊天室<br/>邀请成员 / 实时同步批注 / 页码跳转 / 跟随翻页"]
    P0 --> P4["Phase 4: 本地 AI 一键整理<br/>Ollama 接入 / 自动领域归类 / 摘要翻译"]
```

> **为什么必须按这个顺序做？**
> - 没有 **内置 PDF 阅读器与归一化批注坐标（Phase 1）**，多人共读就无法做到“划一下高亮，对方屏幕同一句话立刻亮起来”。
> - 没有 **群组公共论文库与成员身份体系（Phase 2）**，聊天室就没有“邀请群组里某人一起看某篇论文”的数据载体。
> - **本地 AI 智能整理（Phase 4）** 与局域网协作解耦，可在 Phase 0 完成后随时并行推进。

---

### 1.2 重点难点剖析：局域网多人聊天室 & 群组公共论文仓库

这两块是整个 V6 架构复杂度最高、最容易踩坑的地方，必须在动工前定死技术方案：

#### 痛点 1：校园网 / 实验室局域网的连通性（最大现实坑点）
- **问题**：很多高校校园网或路由器会**禁用 UDP 广播 / mDNS 组播**，或者隔离不同 AP 下的客户端；如果只做自动发现，同学之间根本搜不到彼此。
- **方案（双轨连接）**：
  1. **自动发现**：局域网内通过 UDP 广播 / mDNS（`mdns-sd`）自动列出在线群组。
  2. **手动直连兜底（必做）**：群主界面直接展示 **连接地址（如 `192.168.1.42:19876`）+ 6 位邀请码（PIN）**，同学粘贴连接地址 + 邀请码即可直连，完全绕过组播限制。

#### 痛点 2：谁来当“服务器”？（去中心化 vs 群主托管）
- **问题**：纯 P2P（Mesh）在多人同时上传论文、离线再上线、同步文件夹树时，状态一致性与 NAT 穿透复杂度极高，极易出现数据分叉。
- **方案（Host-Peer 轻中心架构，零云端成本）**：
  - 每个群组由创建者（群主）在本地软件内一键开启 **内置轻量服务（`tokio` + `axum` HTTP + WebSocket）**，监听局域网端口。
  - 群主自己既是 Host 也是普通使用者；其他同学作为 Client 连接该群组。
  - **进阶支持**：同一套服务端核心可以编译为无界面 CLI（`paper-vault-hub`），课题组如果有一台常开台式机或树莓派，挂上去就能当 **24 小时实验室论文服务器**。

#### 痛点 3：几百篇 PDF 怎么同步才不会把硬盘和局域网打爆？
- **问题**：如果加入一个 500 篇论文（共 5GB）的群组就全量下载所有 PDF，新人加入会卡死半小时。
- **方案（元数据实时同步 + PDF 按需拉取 + SHA-256 去重）**：
  - **轻量元数据**（论文标题、作者、年份、摘要、多级文件夹树、共享批注）：通过 WebSocket 实时全量/增量同步，几千篇也只有几 MB，毫秒级同步。
  - **PDF 文件本体**：按 `SHA-256` 哈希命名存储（群内同一篇 PDF 绝不重复存两份）。成员端默认只同步列表；**当点击阅读或点击「缓存离线」时，再通过 HTTP `GET /api/files/{sha256}`（支持 Range 断点续传）按需拉取到本地缓存**。

#### 痛点 4：不同电脑屏幕、不同缩放比例下，怎么保证高亮/下划线对得准？
- **问题**：A 同学是 4K 屏 150% 缩放，B 同学是 1080P 屏 100% 缩放；如果存像素坐标，高亮到了 B 同学屏幕上全歪了。
- **方案（PDF 页面归一化坐标 `0.0 ~ 1.0`）**：
  - 每条高亮/下划线存储：`page_index` + 一组归一化矩形 `rects: Vec<{x, y, w, h}>`（均为相对页面宽高的 `0.0..=1.0` 浮点比例）+ `selected_text`（选中文本快照）。
  - 渲染时按当前视图的实际页面宽高乘以比例即可，任何屏幕、任何缩放下 100% 精确重合。

#### 痛点 5：多人同时批注、断线重连与并发冲突
- **方案（不可变事件流 + UUID 软删除）**：
  - 每条批注使用全局唯一 `uuid`（`annotation_id`）、`author_id`、`author_name`、`author_color`、`version`（单调递增）和 `deleted_at`（软删除）。
  - 所有群组变更（新增论文、移动文件夹、新增/编辑/删除批注、聊天消息）都分配 Hub 全局单调递增序号 `seq`。
  - 成员断线重连后，只需发送 `sync_since(last_seq)`，Hub 立刻补发期间所有遗漏的事件，绝不丢批注、不丢消息。

#### 痛点 6：个人库 vs 群组库的边界与防误删
- **方案**：
  - 左侧边栏清晰划分为 **「我的文库」**（纯本地私密）和 **「课题组 / 群组」**（局域网共享）。
  - 支持右键把个人论文 **「分享到群组」**，或把群组论文 **「复制到我的文库」**。
  - 群组内论文删除先进入 **群组回收站**，只有**上传者本人或群主**可以彻底删除；每个人只能编辑/删除**自己的批注**（群主可清理违规批注）。

#### 痛点 7：安全与身份（无需注册账号）
- **方案**：
  - 首次使用自动生成本地身份：`user_id`（UUID）+ 可修改的昵称（如“张三”）+ 专属批注颜色。
  - 群主创建群组时自动生成 **6 位加入口令（PIN）**，请求头/WebSocket 握手校验通过后下发群组访问 Token，防止同局域网陌生人乱看课题组未发表论文。

---

### 1.3 内置 PDF 阅读器技术选型（Rust + egui）

| 维度 | 方案 A：`pdfium-render`（强烈推荐） | 方案 B：外部 `pdftoppm` 渲染图片 |
| --- | --- | --- |
| 渲染清晰度与速度 | 极快（Google Chrome 同款内核），支持高 DPI 缩放 | 慢，每翻一页都要起子进程写临时 PNG |
| **文字选区与高亮坐标** | **原生 API 直接返回每个字符的精确 PDF 坐标，完美支持划词高亮/下划线** | 无法精确划词，只能框选矩形区域 |
| 打包方式 | 随 `.exe` 同目录附带一个 `pdfium.dll`（Windows 预编译版约 5MB） | 依赖用户安装 Poppler |

**结论**：采用 **`pdfium-render` + `pdfium.dll`**（并保留「用系统默认程序打开 PDF」作为备选按钮）。阅读页渲染为 `egui::TextureHandle` 缓存（LRU 缓存当前页及前后 2 页），叠加矢量高亮/下划线/批注图层。

---

### 1.4 本地 AI 智能整理技术选型

- **统一 OpenAI-Compatible HTTP 接口**：
  - 默认预设 **Ollama**（`http://127.0.0.1:11434/v1/chat/completions`，推荐轻量中文模型 `qwen2.5:7b` / `deepseek-r1:7b` / `llama3.1:8b`）。
  - 同时兼容 **LM Studio**（`http://127.0.0.1:1234/v1`）、**vLLM** 以及任意云端 OpenAI 格式 API（用户可在「设置 → AI 模型」切换 Base URL、Model 名称和可选 API Key）。
- **“先预览、再应用”的安全整理流程**：
  1. 用户点击 **「AI 一键整理」**（可选「整理全部未分类文献」或「整理当前勾选文献」）。
  2. 后台线程分批将文献的 `(id, title, abstract, journal, tags)` 发送给本地模型，要求返回严格 JSON 分组方案：
     `{"groups": [{"folder": "事件相机与脉冲视觉", "reason": "...", "paper_ids": [1, 4, 7]}]}`。
  3. 弹出 **「AI 整理预览窗口」**：展示建议的文件夹名称、归入论文列表和归类理由，支持用户改名、取消勾选或调整。
  4. 点击 **「确认应用」** 后，批量创建集合并将论文归类，并支持一键撤销本次整理。

---

## 二、核心数据模型与协议设计

### 2.1 新增 SQLite 数据表（本地 + 群组统一存储）

```sql
-- 1. 增强版 PDF 批注表（支持高亮、下划线、删除线、区域框选、多作者共享）
CREATE TABLE IF NOT EXISTS pdf_annotations (
    id TEXT PRIMARY KEY,                 -- 全局 UUID
    paper_sha256 TEXT NOT NULL,          -- 按文件哈希关联，个人库与群组库通用
    group_id TEXT,                       -- NULL 表示个人私有批注，非空表示群组共享批注
    page_index INTEGER NOT NULL,         -- 0-based 页码
    kind TEXT NOT NULL,                  -- 'highlight' | 'underline' | 'strikeout' | 'area' | 'note'
    color TEXT NOT NULL,                 -- Hex 颜色，如 '#FDE047'
    rects_json TEXT NOT NULL,            -- 归一化矩形数组 [{"x":0.1,"y":0.2,"w":0.5,"h":0.02}]
    selected_text TEXT NOT NULL DEFAULT '',
    comment TEXT NOT NULL DEFAULT '',
    author_id TEXT NOT NULL,
    author_name TEXT NOT NULL,
    version INTEGER NOT NULL DEFAULT 1,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
);

-- 2. 群组表
CREATE TABLE IF NOT EXISTS groups (
    id TEXT PRIMARY KEY,                 -- 群组 UUID
    name TEXT NOT NULL,
    role TEXT NOT NULL,                  -- 'host' | 'member'
    host_addr TEXT NOT NULL,             -- 如 '192.168.1.42:19876'
    access_token TEXT NOT NULL,
    last_seq INTEGER NOT NULL DEFAULT 0,
    created_at TEXT NOT NULL
);

-- 3. 群组多级文件夹表
CREATE TABLE IF NOT EXISTS group_folders (
    id TEXT PRIMARY KEY,
    group_id TEXT NOT NULL,
    parent_id TEXT,                      -- NULL 表示根目录
    name TEXT NOT NULL,
    sort_order INTEGER NOT NULL DEFAULT 0,
    updated_at TEXT NOT NULL,
    deleted_at TEXT
);

-- 4. 群组论文映射表
CREATE TABLE IF NOT EXISTS group_papers (
    id TEXT PRIMARY KEY,
    group_id TEXT NOT NULL,
    folder_id TEXT,
    sha256 TEXT NOT NULL,
    title TEXT NOT NULL,
    authors TEXT NOT NULL DEFAULT '',
    year TEXT NOT NULL DEFAULT '',
    journal TEXT NOT NULL DEFAULT '',
    doi TEXT NOT NULL DEFAULT '',
    abstract_text TEXT NOT NULL DEFAULT '',
    uploaded_by_id TEXT NOT NULL,
    uploaded_by_name TEXT NOT NULL,
    local_cached_path TEXT NOT NULL DEFAULT '',
    updated_at TEXT NOT NULL,
    deleted_at TEXT
);

-- 5. 共读房间与聊天消息表
CREATE TABLE IF NOT EXISTS chat_messages (
    id TEXT PRIMARY KEY,
    group_id TEXT NOT NULL,
    room_id TEXT NOT NULL,               -- 论文共读房间 ID（通常绑定 group_paper_id）
    seq INTEGER NOT NULL,
    author_id TEXT NOT NULL,
    author_name TEXT NOT NULL,
    author_color TEXT NOT NULL,
    content TEXT NOT NULL,
    ref_page INTEGER,                    -- 可选：引用某页码，点击可跳转
    ref_annotation_id TEXT,              -- 可选：引用某条批注，点击可高亮定位
    created_at TEXT NOT NULL
);
```

### 2.2 局域网同步通信协议（HTTP + WebSocket）

- **HTTP REST（文件与大块同步）**：
  - `POST /api/join`：提交 `{pin, user_id, user_name, user_color}` → 返回 `{token, group_info}`
  - `POST /api/files/upload`：流式上传 PDF（携带 `X-SHA256`，已存在则秒传返回 200）
  - `GET /api/files/{sha256}`：支持 `Range` 断点续传按需下载 PDF
  - `GET /api/sync?since={seq}`：断线重连增量拉取自 `seq` 以来的全部事件
- **WebSocket（`/ws?token=...` 实时广播）**：
  - `PresenceUpdate`：成员在线状态 / 当前正在阅读的论文与页码
  - `RoomInvite`：邀请指定成员（单人/多人）加入某篇论文的共读聊天室
  - `AnnotationUpsert` / `AnnotationDelete`：实时广播高亮/下划线/批注变更
  - `ChatMessage`：实时广播聊天消息（支持携带页码与批注引用）
  - `FollowPage`：可选「跟随主讲人视角」，主讲人翻页时广播 `{room_id, page_index, scroll_y}`
  - `GroupPaperUpsert` / `GroupFolderUpsert`：群组论文上传与文件夹分类实时更新

---

## 三、分阶段拆解与 Gemini 派活任务书

> **派活使用说明**：以下 5 个 Phase 已按依赖顺序拆分完毕，每个 Phase 规模适中、边界清晰、验收标准明确。**每次只需把对应 Phase 的整段内容直接复制发给 Gemini 执行，并在该 Phase 编译通过、验收无误后再派发下一个 Phase。**

---

### Phase 0：代码模块化重构（前置必做）

**背景与目标**：当前 `src/main.rs` 超过 4600 行，直接叠加 PDF 阅读器、网络模块和 AI 模块极易产生维护灾难。先做无功能回退的结构拆分。

**任务清单**：
1. 将 `src/main.rs` 拆分为清晰的模块：
   - `src/app.rs`：`PaperApp` 状态定义与数据库读写操作
   - `src/ui/toolbar.rs`：顶部工具栏与模式切换
   - `src/ui/sidebar.rs`：左侧导航、集合、标签与设置入口
   - `src/ui/paper_list.rs`：中间文献列表、批量操作栏与右键菜单
   - `src/ui/details_panel.rs`：右侧文献详情、插入引用、EndNote 面板
   - `src/ui/modals.rs`：设置弹窗、备份恢复确认与删除确认弹窗
2. 清理 `src/main.rs` 中残留的未用辅助函数与编译警告，确保 `src/main.rs` 仅保留程序入口、字体加载与 `eframe::run_native`。
3. 保持所有现有功能（Claude 暖纸风 UI、WordCraft/Word/EndNote 联动、在线补全元数据）100% 行为不变。

**验收标准**：
- `cargo test` 全部通过（7/7），`cargo build --release` 零警告。
- 每个拆分后的文件不超过 800 行。
- 启动软件测试点击文献、编辑保存、插入引用与联网补全全部正常。

**可直接复制给 Gemini 的派活 Prompt**：
```text
请阅读 f:\Codex\Rea\local-paper-vault 项目代码，执行 ROADMAP-V6-COLLAB-AI.md 中的 Phase 0（代码模块化重构）：
1. 将 src/main.rs 拆分为 src/app.rs 以及 src/ui/{mod.rs, toolbar.rs, sidebar.rs, paper_list.rs, details_panel.rs, modals.rs}，保持现有所有 UI 样式与功能 100% 不变。
2. 清理所有未使用的函数与编译警告。
3. 运行 cargo test 与 cargo build --release 验证零警告且全部测试通过。
```

---

### Phase 1：内置 PDF 阅读器与完整批注系统

**目标**：实现软件内直接阅读 PDF（不再强制跳第三方浏览器），提供完整学术批注工具（多色高亮、下划线、删除线、区域框选、便利贴批注），并采用归一化坐标存储为多人共享批注打好基础。

**任务清单**：
1. 在 `Cargo.toml` 引入 `pdfium-render`（动态加载同目录 `pdfium.dll`），若未找到 `pdfium.dll` 则优雅降级提示并提供「用外部程序打开」。
2. 在 `src/database.rs` 新增 `pdf_annotations` 表及迁移逻辑（含归一化矩形 `rects_json`、类型 `kind`、颜色、作者信息、软删除字段）。
3. 新增 `src/reader/` 模块：
   - `src/reader/pdf_engine.rs`：封装 PDFium 页面渲染（带 LRU 纹理缓存，缓存当前页 ±2 页）、页面文字字符级 bounding box 提取、页数与目录（Outline/TOC）读取。
   - `src/reader/view.rs`：独立阅读模式界面（支持在主界面切换「阅读标签页」或弹出独立阅读窗口；保留「用外部程序打开」按钮）：
     - 顶部阅读工具栏：返回文库、页码跳转、缩放（50%–250% / 适应宽度）、工具切换（选择文本 / 高亮 / 下划线 / 删除线 / 框选区域 / 便利贴）、5 种护眼标注色、外部打开。
     - 中间 PDF 画布：支持鼠标滚轮翻页/缩放、划词选中文字并生成归一化矩形 `rects`、实时绘制半透明高亮/下划线/删除线/框选框、点击已有批注弹出编辑/删除浮窗。
     - 左侧可选大纲/缩略图栏，右侧「批注列表」侧栏（按页码分组，点击任意批注平滑跳转并闪烁定位）。
4. 在文献列表双击文献（或点击详情栏「阅读 PDF」）默认进入内置阅读器，右键菜单保留「用系统默认程序打开」。

**验收标准**：
- 打开本地任意学术 PDF 可流畅渲染、缩放、翻页，不卡顿。
- 划词高亮、下划线、删除线、区域框选和文字批注均可创建、编辑、删除，重启软件后持久保留。
- 缩放比例从 100% 改为 175% 时，高亮与下划线位置仍与文字 100% 精准对齐。
- 编写针对归一化坐标转换与 `pdf_annotations` 增删改查的单元测试并通过。

**可直接复制给 Gemini 的派活 Prompt**：
```text
请阅读 ROADMAP-V6-COLLAB-AI.md 中的 Phase 1，为 local-paper-vault 实现内置 PDF 阅读器与完整批注系统：
1. 新增 pdf_annotations 数据库表（使用 0.0~1.0 归一化页面坐标存储 rects_json，支持 highlight/underline/strikeout/area/note）。
2. 新建 src/reader/ 模块，使用 pdfium-render 实现页面渲染（带 LRU 纹理缓存）、精确划词选区、多色高亮、下划线、删除线、区域框选、便利贴批注与右侧批注列表点击跳转。
3. 双击文献默认进入内置阅读模式，同时保留「用外部程序打开」选项；若缺少 pdfium.dll 则清晰提示并允许一键外部打开。
4. 编写单元测试并运行 cargo test 与 cargo build --release 验证通过。
```

---

### Phase 2：局域网群组公共论文仓库（Host-Peer）

**目标**：支持创建/加入同一局域网下的课题组公共论文库，支持多级文件夹分类、全员上传论文、按需拉取 PDF 文件、群组回收站与基础权限控制。

**任务清单**：
1. 在 `Cargo.toml` 引入 `tokio`、`axum`（含 `ws` 特性）、`serde`、`serde_json`、`uuid`、`tokio-tungstenite`（客户端 WebSocket）。
2. 在 `src/database.rs` 新增 `groups`、`group_folders`、`group_papers` 表以及本地用户身份配置（`user_id`、`user_name`、`user_color`，可在「设置」中修改）。
3. 新增 `src/collab/` 模块：
   - `src/collab/protocol.rs`：定义 HTTP/WebSocket 消息体与事件枚举（`SyncEvent`、`GroupFolder`、`GroupPaper`、`JoinRequest`）。
   - `src/collab/server.rs`：内置轻量局域网 Hub 服务（群主创建群组后自动在后台 Tokio 运行时启动）：
     - `POST /api/join`（校验 6 位 PIN 口令并签发 Token）
     - `POST /api/files/upload` & `GET /api/files/{sha256}`（SHA-256 去重秒传 + Range 断点续传）
     - `GET /api/sync?since={seq}`（断线增量同步）
     - `WS /ws`（广播群组文件夹、论文上传、批注变更）
   - `src/collab/client.rs`：成员端连接器（支持局域网 UDP 广播自动发现 + **手动输入 `IP:Port` + 6 位 PIN 直连**，含自动重连与 `last_seq` 增量补拉）。
4. UI 集成：
   - 左侧边栏新增 **「我的群组」** 区块：支持「创建群组（显示本机局域网 IP:Port 与 6 位 PIN）」、「加入群组」。
   - 选中某群组后，展示群组专属的 **多级文件夹树**（支持新建子文件夹、重命名、拖拽/移动论文）和群组论文列表。
   - 所有成员可上传 PDF 到指定群组文件夹，支持个人库论文右键「分享到群组」、群组论文右键「收藏到我的文库」。
   - PDF 采用**按需下载**：未缓存时显示下载图标，点击阅读自动拉取并显示进度。

**验收标准**：
- 在本机双开两个实例（或同局域网两台电脑）：实例 A 创建群组，实例 B 通过局域网发现或 `IP:Port + PIN` 加入。
- 实例 B 上传一篇论文并新建子文件夹，实例 A 1 秒内实时看到新文件夹与论文，点击可按需拉取并打开阅读。
- 实例 B 断网重连后，自动补拉离线期间实例 A 新增的论文和文件夹，无重复、无丢失。
- 编写服务端 API 与增量同步单元测试并通过。

**可直接复制给 Gemini 的派活 Prompt**：
```text
请阅读 ROADMAP-V6-COLLAB-AI.md 中的 Phase 2，为 local-paper-vault 实现局域网群组公共论文仓库（Host-Peer 架构）：
1. 新增 groups、group_folders、group_papers 表和本地用户身份（昵称/颜色/UUID）。
2. 新建 src/collab/{mod.rs, protocol.rs, server.rs, client.rs}，使用 tokio + axum 实现群主内置 HTTP/WebSocket Hub（支持 6 位 PIN 校验、SHA-256 去重文件上传/按需下载、seq 增量同步），客户端支持 UDP 自动发现与手动 IP:Port+PIN 直连。
3. 在左侧边栏增加「我的群组」与多级文件夹树，支持全员上传论文、个人库与群组库双向分享、群组回收站与基础权限控制。
4. 编写同步与协议单元测试，运行 cargo test 与 cargo build --release 验证。
```

---

### Phase 3：多人论文共读聊天室与实时共享批注

**目标**：在 Phase 1（内置阅读器）和 Phase 2（群组网络）基础上，实现类似腾讯文档的「多人共读同一篇论文 + 实时共享批注 + 边看边聊 + 邀请群组成员」。

**任务清单**：
1. 在 `src/database.rs` 新增 `chat_messages` 表。
2. 扩展 `src/collab/protocol.rs`、`server.rs`、`client.rs`：
   - 在线成员列表（显示谁当前在线、正在读哪篇论文哪一页）。
   - `RoomInvite`：在群组论文阅读界面点击 **「邀请共读」**，可勾选群组内 1 位或多位在线成员发送共读邀请；对方顶部/底部弹出非阻塞邀请条（显示「张三 邀请你一起阅读《XXX》」，点「加入」直接打开该论文并进入共读房间）。
   - **实时共享批注同步**：在群组论文阅读模式下，A 同学划高亮/下划线/写批注，毫秒级广播到房间内所有人，画面上直接显示对方专属颜色的高亮与作者姓名标签；支持筛选「显示全部批注 / 仅看我的批注 / 按成员筛选」。
   - **论文内嵌聊天室侧栏**：
     - 展示房间在线成员头像/颜色徽章、实时聊天消息流。
     - 支持 **「引用当前页码」** 或点击某条批注上的 **「发到聊天室讨论」**，在消息中附带可点击卡片（如 `p.4 · “event-to-frame...”`），任何人点击卡片立刻跳转到对应页码并闪烁高亮该批注！
   - **跟随视角模式（可选开关）**：支持「发起跟读 / 跟随某同学翻页」，主讲人翻页时跟随者自动同步翻页，适合组会汇报与结对读论文。

**验收标准**：
- 两台设备（或本机双开）同时打开同一篇群组论文，A 划高亮并添加批注，B 画面 500ms 内实时渲染出完全对齐的高亮与批注内容。
- A 邀请 B 加入共读，B 收到非阻塞通知并一键进入同一论文与聊天室。
- 聊天室消息支持引用页码/批注，点击消息卡片能精准跳转到对应页面与批注位置。
- 开启「跟随翻页」后，主讲人切页，跟随者同步翻页；关闭后互不干扰。

**可直接复制给 Gemini 的派活 Prompt**：
```text
请阅读 ROADMAP-V6-COLLAB-AI.md 中的 Phase 3，基于现有内置 PDF 阅读器与局域网群组模块，实现多人论文共读聊天室与实时共享批注：
1. 新增 chat_messages 表，扩展 WebSocket 协议支持在线状态（Presence）、单人/多人共读邀请（RoomInvite）、实时批注同步（AnnotationUpsert/Delete）、聊天消息（含页码与批注引用卡片）和跟随翻页（FollowPage）。
2. 在内置 PDF 阅读器右侧增加「共读聊天室」与「共享批注」切换标签，支持按作者筛选批注、点击消息引用卡片跳转页码并定位批注、一键邀请群组成员加入共读。
3. 编写消息序列化与房间状态同步单元测试，运行 cargo test 与 cargo build --release 验证。
```

---

### Phase 4：本地 AI 一键智能整理与阅读辅助

**目标**：接入本地 AI（默认 Ollama，兼容 LM Studio / OpenAI API），实现「相同领域文献一键智能分类归档」，并附带摘要速读与选中段落 AI 解释。

**任务清单**：
1. 新增 `src/ai/` 模块：
   - `src/ai/client.rs`：基于 OpenAI-Compatible Chat Completions 接口的异步 HTTP 客户端（支持自定义 `base_url`、`model`、`api_key`，默认 `http://127.0.0.1:11434/v1` + 自动探测 Ollama 本机已安装模型列表 `/api/tags`）。
   - `src/ai/organizer.rs`：分批组织文献元数据（标题、摘要、期刊、已有标签），使用结构化 Prompt 要求输出 JSON 领域分类方案，内置健壮的 JSON 提取与容错解析（处理思考模型 `<think>...</think>` 标签）。
2. 「设置」弹窗新增 **「AI 模型设置」** 分区：
   - 预设切换（Ollama 本地 / LM Studio 本地 / 自定义 OpenAI API）。
   - 一键 **「测试连接 / 获取模型列表」** 按钮（异步不卡界面）。
3. **「AI 一键整理」完整交互**：
   - 在顶部工具栏或左侧「我的集合」旁新增 **「AI 智能整理」** 按钮。
   - 后台异步分析文献领域（底部状态栏显示进度，如 `正在分析 12/30 篇文献…`，支持取消）。
   - 分析完成后弹出 **「整理方案预览弹窗」**：列出 AI 规划的领域文件夹、每组包含的论文与归类理由，允许用户勾选/取消、修改文件夹名；点击 **「确认归类」** 后批量创建集合并关联论文（同时保留原有集合不被破坏）。
4. 扩展辅助（顺手实现）：
   - 文献详情页支持 **「AI 生成中文速读要点」**（3 句话总结：研究问题 / 核心方法 / 实验结论，写入笔记区）。
   - PDF 阅读器划词菜单支持 **「AI 翻译 / 解释」**。

**验收标准**：
- 本机运行 Ollama（或任意 OpenAI 兼容服务）时，点击「测试连接」成功拉取模型列表。
- 对 10 篇以上跨领域论文执行「AI 一键整理」，能稳定解析 JSON 并在预览窗展示合理领域分组，确认后集合与文献数量正确更新。
- 本地 AI 未启动或超时时，给出清晰中文引导提示（如“未检测到 Ollama，请先启动或在设置中修改地址”），绝不卡死 UI。
- 编写 JSON 容错解析（含 `<think>` 块与 Markdown 代码块包裹）单元测试并通过。

**可直接复制给 Gemini 的派活 Prompt**：
```text
请阅读 ROADMAP-V6-COLLAB-AI.md 中的 Phase 4，为 local-paper-vault 接入本地 AI（Ollama / LM Studio / OpenAI 兼容接口）并实现一键智能整理：
1. 新建 src/ai/{mod.rs, client.rs, organizer.rs}，实现异步模型探测、连通性测试与分批文献领域归类（需容错解析带 <think> 标签或 markdown 代码块的 JSON）。
2. 在设置弹窗新增「AI 模型设置」（Base URL、模型下拉/输入、API Key、测试连接）。
3. 实现「AI 一键整理」功能：后台异步分析 -> 弹出「分类方案预览弹窗」（可改名/勾选）-> 用户确认后批量创建集合并归类，不破坏已有分类。
4. 顺带在文献详情页添加「AI 中文速读要点」按钮（写入笔记）。编写 JSON 解析单元测试并运行 cargo test 与 cargo build --release 验证。
```

---

## 四、给项目负责人的落地建议

1. **严格按 `Phase 0 → Phase 1 → Phase 2 → Phase 3` 顺序派活**，`Phase 4`（本地 AI）可以在 `Phase 0` 完成后随时插队先做——它开发周期最短、见效最快。
2. **关于 `pdfium.dll`**：在派发 Phase 1 时，提前从 `bblanchon/pdfium-binaries` 下载 Windows x64 的 `pdfium.dll` 放到项目根目录及 `target/release/` 同级目录即可开箱即用。
3. **关于校园网联机**：Phase 2 验收时务必在真实校园网下同时测试「自动发现」和「手动输入 `IP:Port` + PIN 直连」，确保后者在校园网屏蔽组播时依然 100% 稳定。
