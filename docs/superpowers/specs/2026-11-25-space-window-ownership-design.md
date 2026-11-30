# Sheprd：Space 独占窗口归属

## 目标

让多个 Sheprd 工作窗口能同时显示不同的 Space，而不是为同一批 Space 开镜像。
Space 对应侧栏 Spaces 的 workspace，支持 Herdr 1 与 Sheprd 管理的 herdr-core
workspace。**跨窗移动以 primary Space 及其全部子 Space 为单位**，不能拆组，
也不能移动单个 tab。移动改变的是 Sheprd 的显示归属，不移动目录、主机、daemon、
终端或 agent，不改 Herdr 协议。每个工作窗口有独立的持久逻辑身份与 Spaces 归属，
其 GPUI/native window instance 可被关闭和重建。

第一阶段不做跨窗口拖放；保留窗口内拖动排序及其现有规则。在 GPUI 0.3.10 中，
现有 Space 拖动只在窗口内处理。Windows 可进一步验证由源窗口捕获指针并命中目标
窗口的路线；macOS 与 Wayland 的 GPUI 外部拖动接口只暴露文件载荷，不直接支持
Space。此调研仅代表源码可行性，不代表原生验证通过。

## 方案

- **采用：持久逻辑窗口，关闭时销毁实例，按需重建。** 应用级目录保存 stable
  window ID、标题、几何、连接路线、selected Space 和 Space 归属。`Close Window`
  释放 GPUI/native window；逻辑记录仍可从菜单重建。复用现有新窗口构造路径，按
  原 ID/路线/Spaces 创建新实例。daemon 仍拥有终端与 agent。
- **不采用：保留 native window 并 hide/show。** GPUI 0.3.10 及已核对的 0.3.14
  没有逐窗口 hide/show API；Wayland raw surface 操作绕过 GPUI 帧生命周期，无法作为
  稳妥的跨平台替代。
- **不采用：把连接、会话和所有视图都提升为全局共享运行时。** 虽可减少独立客户端，
  但需要一起重构表面租约、输入、原生页面和终端视图，超出本功能所需。
- **不采用：仅过滤侧栏。** 快捷导航、外部焦点广播、CLI、终端表面仍可绕过过滤，
  同一 Space 仍会被错误显示或接受输入。

## 界面与窗口生命周期

```text
Primary Space 右键 → Move to Window → Main Window / Backend / Docs (Closed)
子 Space 右键 → 不显示 Move to Window

Window → New Window · Rename Window… · Close Window · Destroy Window…
         Main Window (Open) · ✓ Backend (Open) · Docs (Closed)
```

- 首次升级时，第一个工作窗口成为主窗口并接收所有现有 Space。现有几何记录可恢复为
  主窗口和空的辅助窗口，不从旧镜像推测归属。新窗口默认无 Space；窗口内容显示空态，
  不透出 daemon 当前的终端、聊天或浏览器页，也不为填充空态自动创建终端。
- **Move to Window** 仅由 primary Space 发起；没有子 Space 的独立 primary 也能移动。
  列出所有可接收整组的逻辑窗口，排除源窗口，包括已关闭的记录。验证通过后，primary
  和所有子 Space（包括折叠或筛选隐藏的行）一次转移，全成或全不成。目标在内部
  选择该 primary；若目标为 Closed，更新记录但不自动创建实例。操作者留在源窗口。
  若源窗口的当前 Space 随组移走，选下一个仍归它的可用 Space，没有则回到空态。
- **Window** 菜单列出所有逻辑工作窗口（不含 Settings、Logs 等工具窗口），按创建顺序，
  使用可区分的名称，标明当前项和 Open/Closed 状态。选择 Open 项激活该实例；选择
  Closed 项用同一逻辑 ID 和归属创建一个新的 GPUI/native instance 并激活。macOS 原生
  菜单、Windows/Linux 窗口内菜单及 Moonframe 采用同一目录。Closed 项不参加窗口循环。
  原生置前由系统决定，Wayland 合成器可能拒绝没有有效激活令牌的请求。
- **Rename Window…** 为当前工作窗口设置自定义标题（包括主窗口），不改 application
  名称、Space 名称或 ID。使用现有重命名交互，提供恢复默认标题的操作。命名后原生
  窗口标题只显示自定义标题，不再随 Space 或 daemon 推送的 `client.window_title.set`
  变化；重置后恢复原有动态标题优先级。自定义标题也用于 Window / Move to Window
  的列表；允许重名，列表遇重复显示稳定编号用于区分，选择与路由仍按 ID。
- OS 关闭按钮、自绘关闭和 **Close Window** 统一关闭当前 GPUI/native instance；
  关闭前先持久化当前几何、标题、selected Space 和完整归属，取消未发出的 undo-close
  动作，随后释放实例及客户端连接。它不关闭 daemon 的 Spaces、terminal 或 agent。
  逻辑窗口记录变为 Closed，仍显示在其他实例的 Window 菜单中。
- **Destroy Window…** 永久删除 Open 或 Closed 的辅助逻辑窗口记录。确认后将该逻辑
  窗口整组 primary/children 一次性归还主窗口，再释放仍打开的实例并删记录。不关闭
  Space、tab 或 terminal。主窗口不能销毁；关闭主窗口只关闭实例并保留记录。
- 若关闭的是最后一个工作窗口，沿用当前 `app.rs` 的行为：Sheprd 退出。下次启动时，
  重建上次 Quit 时仍为 Open 的逻辑窗口；如果没有 Open 记录，至少重建主窗口，辅助
  Closed 记录仍可从菜单打开。明确执行 **Quit** 时，仍为 Open 的记录在下一次启动恢复；
  单独 **Close Window** 的记录不自动重开。首次从旧几何文件升级时，保留几何记录个数：
  第一个记录作为主窗口，其余成为空的辅助逻辑窗口；所有当前 Spaces 只归主窗口。
- 销毁实例会丢弃它的 GPUI entities、native WebViews、IME composition、未保存的本地
  页面运行时状态和其他 per-instance 临时状态。Herdr/herdr-core daemon 持有的进程、
  pane ID 与终端状态不关闭；已有 editor-group 布局及 browser tab 元数据仍按共享存储
  恢复，原生浏览器页会从已保存的位置重新载入，不保证 JS/history/scroll 状态。

### 原生销毁的实施门槛

所选方案使用 GPUI 现有窗口释放路径，因此不要求逐窗口 hide/show API。必须先处理
已知的 macOS teardown 风险：`docs/macos-window-close.md` 记录 GPUI 0.3.10 的
`accesskit_macos` 0.26.3 subclass adapter 在关闭窗口时可能触发 AppKit KVO 异常；
Cargo.lock 中 Sheprd 直接依赖的 0.27.2 与 GPUI 使用的 0.26.3 是两个版本，不能互相
替代。GPUI 0.3.14 仍依赖兼容的 0.26 系列，升级不能先验地视为修复。

当前兼容修复方案是把 AccessKit #835 的 observer-lifetime 修复以 AccessKit 0.26
兼容形式提供给 GPUI；优先采用 GPUI/AccessKit 已发布的兼容版本，否则在 Sheprd 的依赖
patch 中维护该 backport 和对应 adapter tests。实施必须先完成修复、通过 upstream adapter
tests 与原生 macOS open/close 验证；若无法做到，暂停销毁生命周期实现，不得把风险留给
发布后处理。
不能通过泄漏/保留 GPUI window、关闭 Accessibility、跳过 `remove_window` 或把 close
换成 minimize 来绕过。所有平台都运行 native create/close/reopen 场景，headless 测试
只能证明逻辑记录与路由，不能证明原生资源释放正确。

## 归属、投影与恢复

- 应用注册表是唯一归属来源。`LogicalWindowId(u64)` 是持久窗口身份：首次迁移时主窗口
  分配 1，后续由持久化递增计数器分配，销毁后不复用；GPUI 运行时 `WindowId` 继续仅作
  已挂载实例的句柄，二者不可互换。既有 `WindowInfo.id` 和 `--window` 保持运行时 ID
  语义；窗口目录及新增归属操作使用 `LogicalWindowId`，Open 项可附带运行时 ID。
  Space 键按设备、会话、后端和 workspace 的稳定 ID 区分：
  本地 Herdr 1 用规范的客户端 socket，远端 Herdr 1 用设备及实际会话，herdr-core
  用其所在 host/core 及应用保存的 workspace ID。现有浏览器 `Scope` 里的远端设备
  ID 单独使用不足以区分会话。不要用显示名、目录、序号或 daemon boot ID 代替身份。
  tab/布局读取亦须按该会话限定；无法确定会话的旧远端布局不得复制到多个会话。
  Herdr 正常恢复会保留 workspace ID，但会话被重建或遗漏删除后 ID 可能被复用；
  现有协议无法区分所有同 ID 的重建情形。保证覆盖正常恢复，不覆盖无法区分的会话替换；
  若已有证据表明路线或 Space 被替换，不复用旧归属。
- 从同一设备、会话、后端的完整工作区模型解析层次，不从 UI 缩进或可见行反推。
  `sheprd_session::Workspace.worktree` 可选；其 `Worktree.key` 和 `linked` 表示 repo 组
  与 linked 状态，不给每个子 Space 一个父 ID。`worktree == None` 的 Workspace 是独立
  primary，可单独移动；非-linked 且有 key 的 primary 若没有 linked 成员，也单独移动。
  若同一路线/key 下恰有一个非-linked primary 和一个或多个 linked workspaces，则它们
  一起移动。linked Space 永不单独移动；分组缺少完整快照、key 无效、无 primary 或有
  多个 primary 时拒绝移动并解释原因；不猜父级，也不带走别的 primary。
- 主窗口是外部新发现 Space 的默认归属；由 Sheprd 在某窗口发起的新建独立 primary
  归创建者窗口，新建子 Space 继承其 primary 所在窗口。已分配组在断线、折叠或筛选时
  不能拆散。离线/禁用主机的登记
  不消失；明确关闭的 Space 或明确销毁的窗口会清掉相关登记。首次快照、
  断线和重启不作为删除证据。移动先检查源归属与目的地能力；连接未就绪但可连接的目标
  可以接收并等快照。无法接入的目标（如显式 socket 隔离范围外）不能接收；失败不改归属。
  主窗口需要能接回进程内所有合法路线的 Space，即使它启动时未选该会话。
  每个 Space 保留自己的已解析会话路线；同一设备多个已归属会话不能在切换会话时
  被当作同一个工作区重绑定。不能用未解析的 `ConnectTarget::Local` 恢复归属，让
  新环境变量把窗口接到另一会话。保留原本的启动权限，不把显式 socket 升级成可启动
  daemon 的目标；独立的显式 socket 启动不能恢复或连接该作用域外的窗口。
- 不裁剪、不重写原始协议快照。侧栏、Agents、状态页、标题、命令目标及终端/聊天/
  浏览器展示使用归属约束；Go To 是全局索引，可检索其他窗口的 Space，包括子 Space。
  跨窗 move 只变归属，不调用 daemon 的 `workspace.move_block` 改全局顺序；
  窗口内排序和折叠沿用当前层次规则。
  窗口保存自己的期望选择；daemon 表面属于其他 Space 时保留本窗口选择，不绘制、
  不向非归属 Space 发输入，在原有 boot、revision、surface 栅栏内重新取得正确表面。
  表面控制与输入授权是两道门：Herdr 端只允许有活动 surface 的连接发送私有
  `workspace.focus`，不能先永久禁掉该控制通道再等它修复；复位时先封锁旧表面的
  绘制、用户输入及客户端主动 resize，只有目标与匹配投影到齐才解锁。
- 移动/归还时，保存并交接最新的 Space 级状态：tab 与 pane 身份、应用 tab、editor
  group 布局与选中 tab，以及可恢复的聊天和页面状态。复用共享 tab 存储和布局存储；
  不能拿目标窗口启动时复制的过期布局覆盖源窗口。解绑旧窗口的 surface/输入，过期
  的导航、调整尺寸和异步回调不能重新取得已移走 Space 的控制。原生 WebView 等视图
  可以在另一窗口重新挂载；不保证迁移浏览器进程内 JavaScript、IME 草稿等瞬时状态。
- 在现有 `window-state.json` 读取纯几何旧版本的同时，引入有版本的窗口记录：持久 ID、
  主窗口标记、边界/显示器、连接路线、Open/Closed 状态、自定义标题、每个窗口最后选择和归属、
  下一逻辑 ID。目录列表包含 Open/Closed 项及稳定 logical ID；当前实例 ID 仅对 Open 项存在。
  归属和窗口表同一份原子快照写入；复用 `state_file` 的后台写入与退出 flush，
  限定条目及字节上界，无法确认合法关联时不跨会话猜测归属。不保存凭证或临时连接信息。
- 重启恢复归属、选择和 Open/Closed 状态；只为上次退出时 Open 的记录创建原生窗口，
  关闭的辅助窗口保持 Closed，可从菜单按原持久 ID 重建。若没有任何 Open 记录，
  启动主窗口。OS 最小化状态仍是已打开原生窗口的状态，不等同于逻辑 Closed。

### 单 tab 拖出窗口

当前 `window/tab_tear.rs` 靠第二个窗口显示同一 Space 的部分 tab 实现撕出，
违反独占归属。本阶段不实现跨窗口 Space 拖动，也不保留这种镜像例外：
单 tab 拖出窗口不再承诺新建窗口，窗口内 tab 排序和 editor-group 拖动照旧。
清除仅服务于旧跨窗镜像的占位和归还路径；不影响正常的 tab 关闭与撤销。

## 导航、焦点与 CLI

| 意图 | Space 归属窗口 | 系统窗口 |
| --- | --- | --- |
| Sheprd 全局 Go To、显式定位 Space 的 Sheprd CLI | 选中目标（也适用于目标 tab/pane 所属的 Space） | Closed owner 按持久 ID 新建实例；随后请求激活 |
| Herdr 公共焦点广播 | 仅归属窗口更新内部选择，其他窗口不跳转 | 不创建 Closed owner，不恢复最小化，不置前 |
| 下一/上一个 Space、窗口内快捷导航 | 在当前窗口拥有的 Space 内选择 | 不变 |
| 后台读状态、普通隐式 CLI 路由 | 使用归属定位，不改变选择 | 不变 |

- Herdr 1 的公共 `workspace.focus` 可以改写同一 daemon 上多个客户端连接的焦点，
  而 Sheprd 连接上的导航请求可只改变该连接。现有 `endpoint/follow.rs` 是按主机
  消化快照差异，不能用于跨窗口归属选择。新逻辑把可观察的 daemon 焦点变化投递给
  一个 owner，禁止用未经归属检查的 `focused_workspace_id` 切窗口内容。后台或最小化
  的 Open owner 都可更新内部选择。Closed owner 没有自己的连接或观察器；其 Herdr
  焦点变化不更新最后选择。菜单重开时恢复上次保存的选择；显式 Go To / `focus-space`
  则创建 owner 实例并选择指定 Space。Closed 记录本身不因 Herdr 焦点变化创建窗口。
  保证的输入是已连接会话的可观察变化；断线期间不推测焦点来源、不重放。
- daemon 快照不提供调用者身份，也不保证暴露被合并的瞬间状态。承诺处理观察到的
  焦点变化，不承诺识别「一定由 CLI 发出」或重放每条 CLI 命令。保留首帧、daemon
  重启、陈旧快照、关闭/新建导致的 fallback、正在输入/IME、对话框的保护；同一 boot
  中已存在 Space 的变更不能只检查 tab ID，因为 Space 可以没有可显示的 tab。
  实施计划先验证用每会话一个不导航的二进制投影作为被动证据，复用已有观察连接；
  不拿不同客户端的 revision 互相比较。若公共命令重发观察连接已经选中的目标，
  该连接可能没有新变化；不能把它当成逐命令观察器。公共 JSON `workspace.focused` 也可能源于
  私有操作，不能单独作为证据。无观察连接时，不能通过会启动 daemon 的远端 bridge
  假装只读 attach；仅由 Closed 窗口记录持有的路线，需验证安全的观测路径，否则
  在连接可用前保留窗口原选择。首次连接的基线不是一次导航。本地导航及非归属窗口
  恢复自己表面的应答不是新的公共焦点，不得反馈成跨窗跳转。
- `sheprd window list` 包含 Open/Closed 窗口和稳定逻辑 ID，并标明主窗口及状态；Open 项
  另列运行时 ID。保留现有 `WindowInfo.id` / `--window` 的运行时语义；新增窗口目录以
  `logical_id` 区分持久身份。现有 `window focus ID` 继续只激活 Open 实例；新增
  `window open LOGICAL_ID` 用稳定 ID 创建 Closed 实例。
- 新增 Sheprd 独有的窗口归属操作：`sheprd window focus-space SPACE [--host HOST]`、
  `sheprd window move-space PRIMARY --to LOGICAL_ID [--host HOST]`、`sheprd window close`、
  `sheprd window destroy LOGICAL_ID`、`sheprd window rename TITLE` 和
  `sheprd window rename --reset`。
  重命名和重置不打开 Closed 窗口，也不激活窗口。标题支持 Unicode，去掉首尾空白，拒绝
  空值、控制字符和过长值；清除名称明确用重置。SPACE / PRIMARY 用 workspace ID，host 用于
  消歧；仍有歧义时拒绝，不按当前窗口顺序碰运气。`open DIR` 命中已有 Space 时
  也走同一主动路由。定位允许选中子 Space；移动请求如果传入子 Space，明确拒绝，
  不隐式提升成移动整组。
- 所有新增 CLI 遵守 `--window`、`--json`、有界请求和退出码约定。显式 `--window`
  对 Space 操作限定源/所属窗口，与归属冲突则拒绝并告知 owner；移动目标用 `--to`。
  销毁从 CLI 打开确认，不因 CLI 而恢复待销毁窗口，确认显示在现有可交互窗口。
  没有可交互窗口时拒绝并提示用 `window focus` 恢复后重试。无目标的 CLI 调用偏向
  前台工作窗口；带 daemon/workspace/pane/terminal 的调用必须正确限定作用域，
  不得落到同一 daemon 的另一个窗口接收本应属于 owner 的操作。

## 验收

1. 两个窗口连同一 daemon：新窗口空；从 primary 移动时折叠/筛选下的子 Space 也
   一次迁移；子 Space 不显示移动菜单且 CLI 拒绝；移动后新建子 Space 继承归属，
   另一个仓库或会话不受影响。Space 及其 tabs/agents/终端交互只在 owner 显示，
   运行中的进程、pane ID 不变。
2. 关闭并重建、原生最小化、销毁、关闭全部辅助窗口等路径分别验收。关闭后逻辑 ID、
   Space 归属及可持久化布局不掉；销毁让包括离线 Space 的归属一次性回主窗口；退出不停止 daemon。
3. 重启恢复显示器边界、Open/Closed 状态、选中 Space，验证旧格式、缺失设备或窗口、
   同名会话及相同 workspace ID 的隔离。
4. Go To 和聚焦 CLI 激活 owner；Herdr CLI 切到属于另一个后台/最小化/Closed 窗口的
   Space 后，仅该窗口内部更新，其他窗口仍可操作自己原先的 Space。恢复后看到最新
   内部选择；重放旧快照、过期回调、相互交错的主动/被动焦点均不得把输入发错。
5. 验收 Windows、macOS、Linux X11/Wayland 原生关闭、最小化和恢复；使用 headless /
   双连接模拟测试验证归属、存储、CLI 和焦点栅栏，但不用它们声称原生生命周期通过。
   更新 GUI/CLI 文档与命令帮助，沿用 Fluent 文案、现有窗口控制和隔离测试夹具。
6. 两个窗口可独立更名；更名立即更新系统标题、列表和 CLI，跨 Space、关闭、重启后保留；
   daemon 推送标题不覆盖自定义值，重置恢复动态标题，重名仍能准确选中两个窗口。
