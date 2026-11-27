# 便携版独立启动器

## 目标

通过项目根目录的 `launcher-portable.cmd` 启动 `dist\sheprd-portable\sheprd.exe`，让便携版拥有独立的应用数据、Windows 控制管道和 Herdr session。直接运行便携目录里的 `sheprd.exe` 不设置隔离环境，继续使用生产环境的默认数据与 session。

## 方案

- **采用：启动器限定子进程环境。** 启动器按自身位置解析便携目录和数据目录，设置独立的 `XDG_STATE_HOME`、`XDG_CONFIG_HOME`、`XDG_DATA_HOME`、`XDG_CACHE_HOME`、`APPDATA`、`LOCALAPPDATA`，并以前置便携目录的 `PATH` 启动 `sheprd.exe --session portable`。独立状态目录产生独立控制管道；独立配置根和明确命名的 session 让 Herdr 使用便携版配置空间。数据放在稳定的 `dist\sheprd-portable-data`，不放在构建脚本会删除并重建的 bundle 目录内。
- **不采用：只指定 `--session`。** session 名称不能隔离 Sheprd 的偏好设置、状态和控制管道。
- **不采用：单独 Windows 用户。** 能隔离更多系统级资源，但超出本次确认范围，且使用成本更高。

## 范围与约束

- 仅启动器启动的进程树继承隔离环境；直接运行 `sheprd.exe` 保持生产环境行为，不改二进制默认值或系统环境。
- 启动器只启动 GUI，不接受 CLI 命令；CLI 命令解析优先于 session 选项，并固定使用 Local 目标，转发它们会绕过本启动器的隔离。
- Windows Credential Manager 和 Task Scheduler 不纳入隔离；仍由当前 Windows 用户共享。
- `build-portable.cmd` 的默认输出目录已经是固定的 `dist\sheprd-portable`。沿用该路径，并将当前带日期后缀的 bundle 转为此稳定路径；数据目录与 bundle 分离，以免重建 bundle 清除便携版状态。
- 启动器使用相对自身位置的路径和引号，不依赖机器固定盘符。

## 验收

- 从 `launcher-portable.cmd` 启动时，Sheprd 的状态目录、控制管道、配置和 Herdr session 与生产环境不同；可重复启动并保留便携版数据。
- 直接运行 `dist\sheprd-portable\sheprd.exe` 不经过隔离启动器，不改变现有生产环境连接行为。
- bundle 位于稳定路径 `dist\sheprd-portable`，重建 bundle 不删除 `dist\sheprd-portable-data`。
