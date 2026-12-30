# OmniBCI MATLAB SDK

通过 Rust SDK 和 MEX 在 MATLAB 中配置 ADS1299 采集设备，读取脑电样本，发送串口触发码并接收 EEG-8 / EEG-32 硬件事件。当前 `omnibci-matlab` `0.4.0` 对齐 `omnibci-sdk` `0.6.1`（`38558d100ac550a181976be91709f7323db38bfe`）。

| 设备类型 | MATLAB 支持的连接方式 | 采样率 |
| --- | --- | --- |
| `"esp32"` / `"eeg8"`（默认） | EEG-8 V0/V1/V2，固件 0.x/2.x 及统一 3.x（ODDP/ODCP 2.0）；USB CDC（`serial://`）或 BLE（`ble://`，V5/V6 可选硬件事件） | 250 / 500 / 1000 Hz（V2 USB 在 3.x 固件下最高支持 2000 Hz；实际可用采样率通过 `board.capabilities()` 查询） |
| `"stm32"` / `"eeg32"` | EEG-32 V1/V1.2，H563 Control V1 及 ODDP/ODCP 2.0（32.11.0）；板端 USB CDC（`serial://`）、E73 BLE（`ble://`）或搜索模式 ESB USB Dongle（`esb://PORT?board=<16-hex-id>`） | BLE 为 250 Hz；板端 USB CDC 和 ESB Dongle 支持 250 / 500 / 1000 Hz（实际可用采样率通过 `board.capabilities()` 查询） |

MATLAB 绑定接受 `serial://`、`ble://` 和 `esb://`（用于 EEG-32 ESB USB Dongle）端点。本绑定不暴露 `bridge64`、`emg-ch585` 及在线固件升级（live firmware update）接口。长时稳定性、掉线恢复、LOFF 关闭及 Linux/macOS 实机表现仍需单独验证。各次测试的适用范围见[验证记录](VALIDATION.md)。

## 安装

从 [GitHub Releases](https://github.com/Omni-Intel/omnibci-matlab/releases) 下载与 MATLAB 架构匹配的 ZIP。STM32 采集、`Board.readTriggers` 和 `TriggerController` 需要 [v0.3.0](https://github.com/Omni-Intel/omnibci-matlab/releases/tag/v0.3.0) 或支持这些接口的后续发布包。用 `computer('arch')` 和 `mexext` 核对平台。

| ZIP 后缀 | MEX 扩展名 | 构建及最低 MATLAB 版本 |
| --- | --- | --- |
| `windows-x64` | `mexw64` | R2023a |
| `linux-x64` | `mexa64` | R2023a |
| `macos-x64` | `mexmaci64` | R2025a |
| `macos-arm64` | `mexmaca64` | R2025a |

Apple Silicon 上的 Intel MATLAB 使用 `macos-x64`，原生 MATLAB 使用 `macos-arm64`。需要已安装并有许可证的 MATLAB；最低版本以上的 MATLAB 和操作系统组合未逐一验证。

解压后进入包含 `matlab` 和 `examples` 的目录，运行以下命令。

```matlab
addpath(fullfile(pwd, 'matlab'))
info = omnibci.selftest();
disp(info.binding)
disp(info.sdk_revision)
```

`addpath` 仅对当前会话生效。`selftest` 检查 MEX 加载、版本查询和八导离线解码，不连接硬件。也可以用 `omnibci.Board.version()` 查询已加载的绑定和 SDK 版本。

### 安装诊断

| 异常标识 | 处理方法 |
| --- | --- |
| `omnibci:PlatformMismatch` | 按当前 MATLAB 的 `computer('arch')` 和 `mexext` 重新下载 |
| `omnibci:MissingBinary` | 缺少 MEX；重新下载并完整解压 ZIP |
| `omnibci:NotBuilt` | 源码仓库尚未构建；按开发文档构建或使用匹配的预编译 ZIP |
| `omnibci:NativeLoadFailed` | 检查最低 MATLAB 版本和运行库；异常中保留了原始加载错误 |

### Linux 依赖

Linux x64 包在 Ubuntu 22.04 上构建。目标系统须满足 MATLAB 的操作系统要求及 MEX 的动态库、glibc 符号版本要求。

MEX 依赖 MATLAB 提供的 `libmx.so`，以及系统提供的 `libudev.so.1`、`libdbus-1.so.3`、`libgcc_s.so.1`、`libm.so.6`、`libc.so.6` 和 `ld-linux-x86-64.so.2`。Ubuntu/Debian 运行依赖：

```sh
sudo apt-get update
sudo apt-get install libudev1 libdbus-1-3 libgcc-s1 libc6
```

遇到 `Invalid MEX-file`，对 `matlab/+omnibci/private/omnibci_mex.mexa64` 运行 `ldd` 检查缺失库。终端中的 `ldd` 可能找不到 MATLAB 私有目录内的 `libmx.so`，须结合 MATLAB 加载结果判断；该库应由本机 MATLAB 提供。遇到 `GLIBC_x.y not found`，换用兼容系统或在目标环境重新构建。

USB 连接需要串口访问权限；BLE 需要蓝牙适配器、BlueZ 服务和 D-Bus 访问权限。

## 连接和采集

设备类型通过第三个位置参数显式选择：`connect(endpoint, timeout, deviceType)` 和 `discover(transport, timeout, deviceType)`；`deviceType` 支持 `"esp32"` / `"eeg8"`（默认）或 `"stm32"` / `"eeg32"`。省略第三个参数时选择 EEG-8（`"esp32"`）。连接后 `board.DeviceType` 以只读属性返回所选后端。

```matlab
% EEG-8 八导（默认 esp32 / eeg8）
ports = omnibci.Board.discover("serial")            % serial://... 字符串
ble = omnibci.Board.discover("ble", 10)             % BLE 结构，含 endpoint/peripheral_uuid/display_address
board = omnibci.Board.connect("serial://COM5");     % 替换为设备端口
cleanup = onCleanup(@() delete(board));
caps = board.capabilities();                        % 查询固件能力与可用采样率
board.enableTriggers(true);                         % V1/V2 需要接收硬件触发事件时在 start 前启用
board.start();
batch = board.read(2);     % 等待一批数据，超时 2 秒；不是采集 2 秒
events = board.readTriggers();                      % 非阻塞读取硬件触发事件
size(batch.eeg_uv)         % N x 8，微伏，single
board.stop();
board.close();
```

```matlab
% EEG-32 32 导：板端 USB CDC 使用 serial://；BLE 使用 E73 扫描结果；ESB 使用 Dongle 搜索结果
dongles = omnibci.Board.listDongles();              % 列出已连接的 ESB USB Dongle
esbBoards = omnibci.Board.discover("esb", 5, "stm32"); % 或 omnibci.Board.discoverDongles(...)
devices = omnibci.Board.discover("ble", 10, "stm32");
if isempty(devices)
    error("未发现 STM32/E73 BLE 设备");
end
board = omnibci.Board.connect(string(devices(1).endpoint), 20, "stm32");
cleanup = onCleanup(@() delete(board));
assert(board.DeviceType == "stm32");
config = board.getConfig();        % mode/enabled_mask/bias_mask/loff_mask/gains
config.gains = repmat(12, 1, 32);
board.configure(config);           % 默认超时 12 秒（适配 ODCP 2.0 配置事务）
config = board.getConfig();
assert(config.verified);
status = board.sessionStatus();    % 查询当前会话状态与元数据
board.start();
batch = board.read(2);
size(batch.eeg_uv)         % N x 32，微伏，single
size(batch.status)         % N x 12，四个原始 ADS1299 状态字
board.stop();
board.close();
```

BLE 发现结果包含 `endpoint`、`peripheral_uuid` 和 `display_address` 等字段；连接时请使用 `endpoint`。当前 STM32/E73 固件广播名为 `OmniBCI-32CH`，SDK 也兼容旧名称 `OmniBCI32-BLE`。ESP32 和 STM32 使用不同 BLE 服务，`deviceType` 必须与发现时一致，不要把 MAC 地址当作 key。设备只允许一个控制进程连接。`connect` 等待配置确认，`configure` 默认超时为 12 秒以适配 ODCP 2.0。ESP32 的 `start` 等待进入流式采集；STM32 的 `start` 等待固件 START 确认（SDK 的 `Stm32Started` 结果），成功返回时首个样本不一定已经到达，随后用 `read` 取数据。连续采集时须循环 `read`，避免 SDK 队列溢出。超时、断线和缓冲溢出抛出 `omnibci:Device`。

### 能力查询、触发、阻抗与 ESB Dongle

- `board.capabilities()`：查询已连接设备的采样率列表、通道数、触发及协议能力。
- `board.sessionStatus()`：查询当前会话的运行状态、计数器和组件元数据。
- `board.enableTriggers(enable)` 与 `board.readTriggers()`：EEG-8（V1/V2 USB 与 BLE V6/V4）在 `start()` 前调用 `enableTriggers(true)` 后即可通过 `readTriggers()` 接收硬件触发事件；EEG-32 同样使用 `readTriggers()`。详见 [TRIGGER.md](TRIGGER.md)。
- `board.setLeadOff(...)` 与 `board.scanImpedanceEsp32(...)`：控制导联脱落激励并支持 ESP32 阻抗扫描。扫描通道掩码为 1–255，串联电阻补偿为 0–1000 kΩ，传入 `[]` 使用设备配置对应的默认值。
- `omnibci.Board.listDongles()`、`omnibci.Board.discoverDongles(...)` 与 `omnibci.Board.discover("esb", ...)`：枚举 ESB USB Dongle 并发现搜索模式下的 EEG-32 设备，返回 `esb://PORT?board=<16-hex-id>` 端点。每次发现或连接调用共用一个超时预算，超时后请求取消并拒绝迟到的探测结果。系统 USB 枚举和阻塞 I/O 可能延迟返回。
- `omnibci.TriggerController.connect(port, timeout, baudRate)`：可选指定波特率；默认 `DEFAULT_BAUD_RATE`（`10000`，用于 STM32 / EEG-8-V2），EEG-8-V1 使用 `EEG8_V1_BAUD_RATE` / `ESP32_8CH_BAUD_RATE`（`1200`）。

STM32 的 E73 BLE 路径要求实际 TX/RX 均为 2M、MTU 至少 153，并运行 E73 SPI 桥接固件；链路自检镜像不能完成 STM32 配置。STM32 固件须支持 32.0.5 系列的 AE/BE 完整配置事务，32.0.4 不兼容。

`stop` 保留尾部样本；需要这些数据时，在 `close` 或再次 `start` 前用 `read` 取出。队列读空后抛出超时异常。STM32 接口不自动重连；断线后需重新连接。

### ESP32 配置

`reference` 为 0（SRB1）或 1（SRB2）；`mode` 为 0–4（both_bias、eeg、no_bias、shorted、test）；三个通道掩码的 bit 0 对应第 1 通道，`bias_mask` 和 `srb2_mask` 必须是 `enabled_mask` 的子集；`gains` 允许 1、2、4、6、8、12、24。

### STM32 配置

字段为数值 `mode`（0 both_bias、1 eeg、2 no_bias、3 shorted、4 test）、`enabled_mask`、`bias_mask`、`loff_mask` 和 32 个 `gains`，以及可选的 `sample_rate_hz`（250、500 或 1000，默认 250）。三个掩码均为 0–4294967295 的 JSON 整数，bit 0 对应 CH1；`bias_mask` 和 `loff_mask` 必须是 `enabled_mask` 的子集，`loff_mask` 只允许在模式 0–2 下非零。增益允许 1、2、4、6、8、12、24。本绑定对 STM32 使用固定 SRB1，不提供 SRB2 字段；传错设备类型的配置会抛出 `omnibci:Configuration`。

只在停采时配置并等待 STM32 执行回执。`loff_mask` 是导联脱落激励配置，不是阻抗数值 API。关闭设备时，若 `loff_mask` 非零，`close` 会先停采并提交 `loff_mask=0`，只有 SDK 确认后才成功返回；若停止或关闭 LOFF 无法确认，会抛出 `omnibci:Device`，此时不得假定电极激励已关闭。Disconnect 停止失败时会在有限宽限期后升级为 Shutdown 尽力清理，清理失败同样会报告。`delete` 会抑制这些清理错误，需要观察时请显式调用 `close`。

`help omnibci.Board.read` 列出批次字段、类型和单位。`channel_count` 为 8（ESP32）或 32（STM32），`status_bytes` 为 3（ESP32）或 12（STM32，四个原始 ADS1299 状态字）。STM32 的 `status` 直接传递 V3 帧字节 12–23，不做重新解释；空批次仍保留 32 列通道和 12 列状态。`received_age_s` 表示本批数据从 SDK 主机接收到处理读取请求时的经过时间，不是硬件采样时间。

快照的 `metadata.stm32` / `metadata.e73` 分别给出组件的 `version`、`revision`、`dirty`、`state` 和 `protocol`；不可用时为空（JSON null）。顶层字段包括 `firmware`、`hardware`、`protocol`。`state` 使用 `Connecting`、`Ready`、`Starting`、`Streaming`、`Stopping`、`Closed`、`Faulted` 等 PascalCase 名称，计数器以十进制字符串返回以保留 uint64 精度。STM32 不提供 BLE 传输计数，快照的 `ble` 字段为空对象（不可用），而不是伪造的零值。

离线帧与触发事件解码使用 `omnibci.decodeFrames(uint8(bytes), gains, DeviceType=..., Transport=...)` 和 `omnibci.decodeTriggers(uint8(bytes), DeviceType=..., Transport=...)`，支持通过 Name-Value 参数指定 `DeviceType`（如 `"esp32"`/`"eeg8"`、`"stm32"`/`"eeg32"`）和 `Transport`（`"serial"`、`"ble"`、`"esb"`）；不完整尾帧不跨调用保留。EEG-32 的 `crc_errors` 统计 CRC 校验失败次数，`sync_drop` 统计重新同步时跳过的字节数。E73 BLE 包含外层封包及内层记录的校验失败，外层校验失败后会逐字节重新同步。

## 电极导联映射（Montage）

支持离线查询、解析与会话级导联映射（所有 MATLAB 列索引均为 1-based，同时保留 0-based `Index0` 字段）：

```matlab
% 离线解析 EasyCap 32 导电极映射
montages = omnibci.listMontages();
m = omnibci.resolveMontage("easycap-32ch-a71-20261125", "stm32");
ioCol = m.channelIndex("IO");          % 18（1-based）
eogCols = m.indicesByKind("EOG");      % [18]

% 在线会话（Ready 状态切换，Streaming 期间拒绝修改）
board.setMontage("easycap-32ch-a71-20261125");
board.start();
batch = board.read(2);
ioSignal = batch.eeg_uv(:, batch.montage.channelIndex("IO"));
```

`resolveMontage` 的设备类型可用 `eeg32`（`stm32`）或 `eeg8`（`esp32`）。`resolveMontage` 和 `Board.setMontage` 接受非空的单个 ID 或标量结构体。缺失值、字符串数组和空白 ID 会触发 `omnibci:Montage`。

`Board` 和 `Montage` 的 `indicesByKind` 忽略大小写和首尾空白。支持 `EEG`、`EOG`、`EMG`、`ECG`、`AUX`、`BIPOLAR`、`NC`、`UNKNOWN`。合法类型没有匹配通道时返回空数组，未支持的类型触发 `omnibci:Montage`。每个 `m.markers` 元素都含 `pos` 和 `note` 字段，未提供的字段取值为 `[]`。

`resolveMontage` 的拓扑、`getMontage` 的 ID、`parseMontageToml` 的文本，以及 `Board.channelIndex` 和 `Montage.channelIndex` 的通道名传入 `missing` 或 `string(missing)` 时，均抛出 `omnibci:Montage`。

## API 帮助

```matlab
help omnibci
help omnibci.Board
help omnibci.Board.connect
help omnibci.Board.configure
help omnibci.Board.capabilities
help omnibci.Board.sessionStatus
help omnibci.Board.enableTriggers
help omnibci.Board.read
help omnibci.Board.readTriggers
help omnibci.Board.setMontage
help omnibci.Montage
help omnibci.listMontages
help omnibci.resolveMontage
help omnibci.Board.setLeadOff
help omnibci.Board.scanImpedanceEsp32
help omnibci.Board.listDongles
help omnibci.Board.discoverDongles
help omnibci.TriggerController
help omnibci.TriggerController.connect
help omnibci.decodeFrames
help omnibci.decodeTriggers
help omnibci.selftest
```

`examples/acquire.m` 展示 ESP32 采集；`examples/acquire_stm32.m` 是一个函数，使用显式 `"stm32"` 设备类型和 `onCleanup` 展示 32 导采集。传入 serial 或 ble endpoint，例如 `acquire_stm32("serial://COM5")`；不传参数时扫描 E73 BLE。函数作用域保证出错展开时 `onCleanup` 会销毁并关闭板卡。

## 文档

发布 ZIP 包含示例和 README。下列开发及验证文档可在 [源码仓库](https://github.com/Omni-Intel/omnibci-matlab) 中查看，复现实验时请选择对应标签。

- [源码构建与开发验证](DEVELOPMENT.md)：工具链、MEX 构建和软件/硬件检查边界。
- [触发发送与接收](TRIGGER.md)：独立事件队列、精确整数时间、双队列轮询。
- [SDK 兼容性判断](https://github.com/Omni-Intel/omnibci-sdk/blob/master/docs/compatibility.md)：设备、固件与调用方基线；发布复现应核对实际 SDK pin。

Windows 上连接设备或扫描 BLE 后，MEX 将驻留至 MATLAB 退出，以保护尚未完成的后台清理。更新或重建 MEX 前请重启 MATLAB；`clear mex` 不会释放该模块。设备仍需显式 `close()`，详见 [开发说明](DEVELOPMENT.md#windows-mex-lifetime)。
