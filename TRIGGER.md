# Hardware trigger reception and dispatch

Use the [installation guide](README.md#安装) to select a package with EEG-8 / EEG-32 and trigger support. The MATLAB binding accepts USB CDC (`serial://`), BLE (`ble://`), and EEG-32 ESB USB Dongle (`esb://`) endpoints.

## Dispatch and event fields

`omnibci.TriggerController.connect(port, timeout, baudRate)` opens the external generator via
the Rust SDK. `baudRate` is optional and defaults to `TriggerController.DEFAULT_BAUD_RATE`
(`10000` baud, for STM32 / EEG-8-V2); pass `TriggerController.EEG8_V1_BAUD_RATE` /
`TriggerController.ESP32_8CH_BAUD_RATE` (`1200` baud) for EEG-8-V1. EEG-8-V0 has no hardware
trigger input. `send(code)` accepts 0..255 (including zero/repeats), `close()` is
idempotent, and `isOpen()` reports port ownership. Success confirms host dispatch,
not an acknowledgement or a device timestamp. Use `onCleanup` for resource release.

For EEG-8 (V1/V2 USB and BLE V6/V4), call `board.enableTriggers(true)` before `board.start()`
to enable hardware trigger event reception.

`board.readTriggers()` nonblockingly drains currently available hardware trigger events
for both EEG-8 and EEG-32 sessions.
Every event includes `generation` (uint64), `code` (uint16), anchor `sequence`
(uint32), legacy milliseconds, and optional `timing` containing
`trigger_timestamp_us` (uint64) and `anchor_timestamp_us` (uint32). The JSON bridge
uses decimal strings for 64-bit values and parses them using integer arithmetic;
it never passes them through double. More than one event can refer to one anchor,
and repeated codes remain separate events.

`board.read()` provides `source_timestamp_us` (uint32) and
`source_timestamp_valid` (logical) for each EEG frame. False validity denotes
unavailable source time; a zero with true validity is a legitimate wrap value.
The original trigger-start time and actual DRDY anchor identify the event,
independently of USB/BLE delivery delay. Compute adjacent u32 clock differences
modulo 2^32. Do not convert trigger time to an integer EEG sample position.

Starting with firmware 32.2.4, STM32 aligns exported EEG and trigger timestamps to the nominal ADS clock
after a startup settling interval; wire fields and units are unchanged. Before a
timing experiment, acquire uninterrupted for at least one second and verify the
firmware clock diagnostic `ready=1`. This is a monotonic, ADC-referenced timebase;
it makes no UTC or host-clock accuracy claim. See the firmware
[TIMING.md](https://github.com/Omni-Intel/omnibci-fw-eeg32/blob/main/stm32/TIMING.md).

Read the diagnostic through the separate DFU CDC port (`mcumgr stat clock`), not through `Board`. This binding has no clock-readiness query; elapsed host time alone does not prove `ready=1`.

## Poll both queues

Sample and trigger queues are independent. Poll both regularly: the trigger queue
holds 16,384 events. Overflow is an explicit acquisition fault; queued events remain
available before the empty queue reports the fault. STOP retains tail events;
successfully acknowledged START clears the previous generation. Drain before close.
Both EEG-8 (when enabled with `board.enableTriggers(true)` before `start()`) and EEG-32
use the unified `board.readTriggers()` interface.
`omnibci.decodeTriggers(bytes, DeviceType=..., Transport=...)` is a fresh-parser offline
helper for complete packets, excluding incomplete/CRC-invalid packets, and accepts
optional `DeviceType` (`"esp32"`/`"eeg8"`, `"stm32"`/`"eeg32"`) and `Transport`
(`"serial"`, `"ble"`, `"esb"`) Name-Value arguments.

Within an already started STM32 session, keep EEG and event histories separate. For example, the following loop uses `board` and `trigger` opened with the connection examples in [README](README.md#连接和采集) and [DEVELOPMENT](DEVELOPMENT.md#serial-trigger-dispatch):

```matlab
% Requires real hardware and a running STM32 acquisition.
% For a timing experiment, first verify clock ready=1 as described above.
batchHistory = {};
eventHistory = {};
sent = false;
started = tic;
while toc(started) < 5
    if ~sent
        trigger.send(7);          % Host dispatch, not reception confirmation
        sent = true;
    end
    batchHistory{end+1} = board.read(1); % Timeout in seconds, not sample count
    eventHistory{end+1} = board.readTriggers(); % May refer to an earlier batch
end
```

The loop retains all returned data, including empty event arrays, and lets device errors propagate. Associate events with EEG by generation and anchor sequence, retaining the original integer times; do not pair them by loop iteration or arrival time. For a long experiment, consume or save both histories incrementally rather than letting them grow without bound. The snippet leaves session shutdown to its caller: stop sending first, call `board.stop()`, then drain pending EEG and events before `board.close()` or another `start()`. An empty post-stop EEG queue raises a timeout; do not suppress other device failures as if they were a normal end marker. Use function-scoped `onCleanup` handles for both opened devices, and call `close()` explicitly when cleanup errors must be observed.

## Validation scope

See the [trigger acceptance results](VALIDATION.md#stm32-触发验收) for the tested firmware, SDK revision, event counts and measured dispatch rates.
