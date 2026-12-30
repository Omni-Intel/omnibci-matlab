# MATLAB 验证记录

各项结果仅适用于列出的构建和测试条件。核对已安装的绑定与 SDK 提交时，运行 `omnibci.Board.version()`。

## 构建与离线检查

2026-12-30，Windows x64、MATLAB R2023a，绑定 `0.4.0`、SDK `0.6.1`（`38558d1`）。精简 Montage 测试后按[开发指南](DEVELOPMENT.md#验证)复验，未连接硬件。

- 26 项 Rust 测试、格式检查、默认和 MEX 两组严格 Clippy、发布版 MEX 构建均通过。Rust 仍逐列检查 EasyCap 的 32 个电极，并与 MATLAB 共用同一份 8 导 TOML。
- 6 个离线脚本及独立进程中的 `test_montage_board`、`test_impedance_scan`、`test_installation` 均通过。离线测试集中检查非法输入、设备别名、名称冲突和标记字段。模拟设备验证入口校验、物理通道查询及切换导联后的旧批次快照。
- 在缓存副本中分别让在线和离线单列索引返回 `uint32`、让离线 EEG 返回列向量或倒序结果、让原始计数返回等值 `double`。五次均触发预期断言，正常实现全部通过。

2026-12-30，Windows x64、MATLAB R2023a，绑定 `0.4.0`、SDK `0.6.1`（`38558d1`）。Montage 索引回归通过。按[开发指南](DEVELOPMENT.md#验证)运行，未连接硬件。

- 正常实现通过 26 项 Rust 测试、发布版 MEX 构建、6 个 MATLAB 离线脚本和独立进程的 `test_montage_board`。在线模拟与离线解析均验证 EMG、EOG、EEG 分别返回 1×0、1×1、1×31 的 `double`，EEG 索引按列号排列并跳过第 18 列。
- 仅在隔离副本中注入故障。让 `Board.indicesByKind` 或 `Montage.indicesByKind` 将标量 18 转为 `uint32`，两个测试分别以 `test:IndexType` 失败。将离线 EEG 结果改为 31×1 列向量或反转索引顺序，分别触发 `test:IndexShape` 和 `test:IndexValues`。四种故障均被捕获。

2026-12-30，Windows x64、MATLAB R2023a，绑定 `0.4.0`、SDK `0.6.1`（`38558d1`）。Montage 缺失值与通道索引回归验证通过，未连接硬件。复现步骤见 [开发指南](DEVELOPMENT.md#验证)。

- 在 `a51cd9c` 上运行新增用例，`resolveMontage("raw", missing)` 和模拟设备的 `board.channelIndex(missing)` 都因异常标识不符而失败。修复后，拓扑、导联 ID、TOML 文本和在线、离线通道名传入 `missing` 或 `string(missing)` 均抛出 `omnibci:Montage`。
- `test_montage_board` 验证 `EMG` 返回 1×0 double，`EOG` 返回第 18 列，`EEG` 返回按原顺序排列的其余 31 列。空字符串、纯空白、缺失值、未知类型和非 ASCII 混淆字符均被拒绝。
- 26 项 Rust 测试、格式检查、默认及 MEX 严格 Clippy、发布版 MEX 构建、下文列出的 6 个离线脚本和 3 个独立进程测试均通过。Windows x64 ZIP 解压后通过自检、版本核对、EasyCap 映射及四个离线入口的缺失值检查。

2026-12-30，Windows x64、MATLAB R2023a，绑定 `0.4.0`、SDK `0.6.1`（`38558d1`）。Montage 复验通过，未连接硬件。

- Rust 26 项测试、格式检查、默认及 MEX 两组严格 Clippy 通过，发布版 MEX 构建成功。
- 真实 MEX 通过 `test_montage_offline`、`test_stm32_offline`、`test_offline`、`test_trigger_controller`、`test_trigger_timing` 和 `test_sdk_061_sync`。新增用例覆盖 `eeg8` / `eeg32` 别名、非法选择值、未知类型与合法空结果的区别，以及单个和多个标记缺少可选字段时的返回结构。
- 独立进程运行 `test_montage_board`、`test_impedance_scan` 和 `test_installation` 均通过。模拟网关验证切换到 `raw` 后旧批次仍将 `IO` 映射到第 18 列，原始计数及样本序号 `9007199254740993` 保持精确。
- Windows x64 ZIP 解压后通过 `omnibci.selftest()`，绑定版本和 SDK 提交与预期一致。用 `eeg32` 解析 EasyCap，`EOG` 和 `IO` 均指向第 18 列。

2026-12-30，Windows x64、MATLAB R2023a，绑定 `0.4.0`、SDK `0.6.1`（`2d815de`）审查修复后复验。重新构建 MEX，21 项 Rust 测试、格式检查、默认及 MEX 两组严格 Clippy 均通过。下列原有 MATLAB 离线测试和新增的独立进程 `test_impedance_scan` 均通过，Windows ZIP 解压自检与版本核对通过。回归测试覆盖 STM32 串口和 ESB 的噪声与坏帧统计、E73 BLE 内外层 CRC、模拟阻抗扫描的参数边界和零值保留，以及 ESB 探测取消。未连接硬件，未测量操作系统阻塞时的返回延迟。

2026-12-30，Windows MATLAB R2023a，`omnibci-matlab` `0.4.0` 与 `omnibci-sdk` `0.6.1`（`2d815deee8029e26843a583b4406c66606439e8f`）。本条记录为纯软件/离线构建与验证（未连接物理硬件）：Windows MATLAB R2023a MEX 重新构建成功；18 项 Rust 单元测试、`cargo fmt --check` 与严格 Clippy（含 `--features mex`）均通过；MATLAB `test_offline`、`test_stm32_offline`、`test_trigger_controller`、`test_trigger_timing`、`test_sdk_061_sync`、独立进程 `test_installation` 以及 `windows-x64` 发布 ZIP 解压后的 `omnibci.selftest()` 与版本核对均通过。

[发布包 v0.3.0](https://github.com/Omni-Intel/omnibci-matlab/releases/tag/v0.3.0) 覆盖 Windows x64、Linux x64、macOS x64 和 macOS arm64 的 MEX 构建。以下离线检查仅覆盖 Windows。

SDK 0.5.1（`c5be885d801611ca82d093ea43baaf47e5790910`）的 MEX 已针对 Windows MATLAB R2023a 重新构建。9 项 Rust 单元测试、严格 Clippy 以及 MATLAB 的 `test_offline`、`test_stm32_offline`、`test_trigger_controller` 和 `test_trigger_timing` 均通过。本轮验证未连接设备。

## USB 与 BLE 短时采集

2026-10-29，Windows MATLAB R2023a，绑定源码版本 0.2.1，SDK 0.3.1（`54fbad405c05bfef813f7acb323e5f0c73153092`）。以下结果来自该源码构建，不能据此推断同版本预编译包提供 STM32 接口。

Windows R2023a MEX 重新构建成功；27 个原生 Rust 测试、`cargo fmt --check` 与严格 Clippy 通过。重新构建后 `test_offline`、`test_stm32_offline`、`test_trigger_controller` 和 `test_trigger_timing` 通过，运行时版本为 SDK 0.3.1，revision 与子模块一致。独立进程的 `test_installation` 通过；Windows ZIP 构建后解压到独立目录，包内 MEX 的 selftest 与版本核对通过。固定 SDK 的 176 个单元测试和 10 个集成测试通过。

SDK 0.3.1 的 MEX 在 STM32 32.3.0 USB 32 导与 ESP32 dual-stack_v0.25.4 USB 8 导分别完成连接、配置确认、至少 250 个样本读取、通道形状检查、停止和关闭；STM32 同时检查每样本 12 字节状态。另外，ESP32 0.26.1 和 STM32 32.3.0 / E73 0.6.0 的 BLE 采集与立即清除 MEX 测试通过，进程正常退出。该短时验证不覆盖阻抗激励、触发器、掉线恢复或长时稳定性，也不代表 Linux/macOS 验收。

## Windows BLE 连接与退出

此记录未注明 SDK 提交。复验中出现一次 Windows ESP32 Not connected 连接错误；该进程正常以错误码退出。随后在新进程中重跑 ESP32 与 E73 的采集和立即清除 MEX 测试均通过，并确认进程退出码为 0。该记录保留连接瞬态限制，不将单次重试通过视为长时稳定性验收。

## STM32 触发验收

2026-10-21，STM32 32.2.3、E73 0.5.1、SDK `aa9ab512ecf6243646fbbb23e9432e3c79eac1ec`。USB 和 BLE 各收到 1,000/1,000 个事件，EEG 缺口、CRC 错误和源时间与锚点不匹配次数均为零。

| 链路 | MATLAB 发送耗时 | 实际平均发送速率 |
| --- | --- | --- |
| USB | 3.917 秒 | 约 255 次/秒 |
| BLE | 3.351 秒 | 约 298 次/秒 |

目标为每秒 300 次，结果不构成 MATLAB 硬实时调度保证。未测 ESB Dongle 或 Linux/macOS 实机。上述 SDK 0.3.1 和 0.5.1 验证均未重跑物理触发测试。[固件验证索引](https://github.com/Omni-Intel/omnibci-fw-eeg32/blob/a20876d6131ecbf51e4eda595f92f866303d99cf/docs/validation/README.md) 记录了设备侧测试的版本与范围。
