# 源码构建与开发验证

## 构建

需要 MATLAB、Rust stable 和本机编译工具链。Rust 直接链接 MATLAB 的 MEX 库，无需 Python 或单独的 C++ MEX 编译器。用 `git submodule status sdk` 核对源码依赖，构建后用 `omnibci.Board.version()` 核对加载的版本。

```sh
git clone --recurse-submodules https://github.com/Omni-Intel/omnibci-matlab.git
cd omnibci-matlab
git submodule status sdk
cargo fetch --locked
```

`Cargo.lock` 由 Cargo 依据当前 manifest 解析，不应手工编辑。Linux 构建另需 `libudev-dev`、`libdbus-1-dev` 和 `pkg-config`（ESP32 BLE 与 E73 BLE 共用系统 BLE 后端）。各平台构建版本见 [README](README.md#安装)；更早 MATLAB 版本的源码构建未经验证。

在 MATLAB 中切换到仓库根目录，运行：

```matlab
clear mex
build_omnibci
addpath(fullfile(pwd, 'matlab'))
addpath(fullfile(pwd, 'tests'))
test_offline
test_montage_offline
test_stm32_offline
test_trigger_controller
test_trigger_timing
test_sdk_061_sync
```

`build_omnibci` 执行 `cargo build --offline --locked --release --features mex`，支持通过环境变量 `CARGO_TARGET_DIR` 重定向 Cargo 构建目录，并将 MEX 复制到 `matlab/+omnibci/private`。打包脚本 `scripts/package_release.py` 同样支持 `CARGO_TARGET_DIR`，并提供 `--output-dir` 指定发布包输出目录。绑定依赖以 `features = ["esp32", "e73-ble", "trigger", "montage"]` 引入 SDK；`e73-ble` 隐含 `stm32`。修改 Rust 桥接代码后重新构建；Windows 上连接设备或扫描 BLE 后，MEX 会驻留到进程结束，避免后台清理线程执行已卸载代码；替换二进制前必须退出并重启 MATLAB，`clear mex` 不能释放该模块。仅运行离线解码时可使用 `clear mex`。构建产物不纳入 Git。

## 验证

在仓库根目录运行 Rust 检查和构建：

```sh
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
cargo clippy --locked --all-targets --features mex -- -D warnings
```

MATLAB 的 `test_offline` 覆盖 MEX 调用、版本查询、空批次、八导帧 CRC、符号扩展、增益缩放和无效 endpoint 拒绝。`test_stm32_offline` 检查版本和 SDK revision、八导离线解码兼容性以及设备类型/endpoint 拒绝。`test_sdk_061_sync` 覆盖 SDK 0.6.1 同步后的新增接口、设备别名、ESB 端点校验、触发波特率常量及带 `DeviceType`/`Transport` 的离线解码。以上均不打开串口或 BLE，因此不能替代实机验证。Rust 单元测试另外覆盖 STM32 配置与设备类型配对校验、ESP32 配置拒绝 STM32 专有字段、元数据组件字段、32 导批次的 12 个状态字节序列化、批次形状校验，以及 close 清理时 `Stm32Stopped(Err)`/`Event::Error` 的保留、`send_before` 在过期截止时间先尝试非阻塞入队、以及最终 Shutdown 升级等语义。以上均为软件测试，不构成 STM32/E73 实机验证。

`test_montage_offline` 使用真实 MEX 验证设备别名、导联选择、通道类型和标记字段。两个 Montage 测试分别用 `missing` 和 `string(missing)` 检查离线和在线入口的异常标识。`test_montage_board` 模拟 JSON 解码后的空数组、标量和列向量，验证 `indicesByKind` 返回 1×K 的 double 行向量。该测试还在临时目录用模拟网关验证 `Board` 的输入校验，以及切换导联后读取旧批次时的映射、原始计数和大于 2^53 的样本序号。

两个测试共用 `assertMontageIndices`。先用 `isa` 检查 `double`，再核对 1×K 形状、索引值和顺序。仅使用 `isequal` 会漏掉数值相等的整数类型。EasyCap 的 EMG 应返回 1×0，EOG 应返回标量 18，EEG 应返回 `[1:17 19:32]`。离线测试还检查按名称和物理通道查询的标量索引，以及 0 基与 1 基显示顺序的对应关系。

以下测试各自使用独立 MATLAB 进程，避免已加载的 `omnibci.Board` 或网关干扰隔离测试。

```sh
matlab -batch "addpath(fullfile(pwd, 'tests')); test_installation"
matlab -batch "addpath(fullfile(pwd, 'tests')); test_impedance_scan"
matlab -batch "addpath(fullfile(pwd, 'tests')); test_montage_board"
```

硬件测试前关闭占用设备的程序，在已添加 `matlab` 和 `tests` 路径的 MATLAB 中运行：

```matlab
test_hardware("usb")  % COM8；使用其他端口时修改 tests/test_hardware.m
test_hardware("ble")  % 扫描名为 OmniBCI 的 ESP32 设备
```

`test_hardware` 只覆盖原有 ESP32 八导路径，测试回写当前配置、连续读取 3 秒，检查数据形状、数量和停止后的状态。请用 `examples/acquire_stm32.m` 单独检查 32 导采集。各次构建和实测的条件与限制见[验证记录](VALIDATION.md)。

## Serial trigger dispatch

```matlab
% Default 10000 baud (STM32 / EEG-8-V2); pass 1200 (EEG8_V1_BAUD_RATE) for EEG-8-V1
trigger = omnibci.TriggerController.connect("COM23", 1);
cleanup = onCleanup(@() delete(trigger));
trigger.send(7); % integer code 0..255; 8N1 protocol (10000 baud default, 1200 for EEG-8-V1)
trigger.close();
```

`availablePorts()` lists serial candidates; callers select the actual generator.
`isOpen()` reports port ownership. Close is idempotent; a write failure closes the
SDK port. Successful send is host dispatch, not device acknowledgement or a device
timestamp. Acquisition event reception is separate from this controller.

## Windows MEX lifetime

The SDK may finish OS BLE cleanup after a bounded device close returns. The Windows MEX retains its module before starting connection or BLE discovery work using `GetModuleHandleExW(PIN | FROM_ADDRESS)` so `clear mex` and MATLAB shutdown cannot unmap active worker code. Device ownership is still released by explicit close; restarting MATLAB is required before replacing the binary after any connection attempt or BLE scan. This is a module lifetime guarantee, not a claim that OS cleanup always succeeds. See [Microsoft module lifetime documentation](https://learn.microsoft.com/en-us/windows/win32/api/libloaderapi/nf-libloaderapi-getmodulehandleexw).

The opt-in `test_ble_lifetime(endpoint, deviceType)` exercises acquisition, clearing the MEX while connected, confirmed stop/close and immediate clearing again. Run it in a separate MATLAB process and verify that the process exits successfully; a printed pass line alone cannot detect an exit-time crash.

## Faulted LOFF cleanup

STM32/E73 faults with possible excitation attempt a confirmed stop followed by a matching LOFF=0 configuration before disconnecting. Background cleanup is bounded to 10 seconds and close also respects its caller deadline. The original fault remains visible and the session cannot resume. Lost confirmations or a disconnected transport retain the unconfirmed-excitation diagnostic. Tests cover overflow, missing acknowledgements, stale acknowledgements arriving before/during cleanup, and bounded shutdown.

## 托管会话

`omnibci_sdk::session::Stm32Device` 管理 STM32/E73 会话，绑定将设备快照转换为 MATLAB 可读取的 JSON。设备状态回归测试由 SDK 维护，绑定使用模拟驱动检查关闭失败后能否移除句柄。
