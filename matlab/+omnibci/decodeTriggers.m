function events = decodeTriggers(bytes, options)
%DECODETRIGGERS Decode complete hardware trigger packets for offline checks.
%   EVENTS = omnibci.decodeTriggers(BYTES) decodes STM32/EEG-32 serial
%   hardware trigger packets.
%   EVENTS = omnibci.decodeTriggers(BYTES, Name=Value) selects the protocol
%   and transport:
%     DeviceType - "stm32" (default), "eeg32", "esp32", or "eeg8".
%     Transport  - "serial" (default), "ble", or "esb".
%                  "esb" is only valid for "stm32"/"eeg32".
%
%   Each call uses a fresh parser. Partial trailing packets are not retained.
%
%   See also omnibci.Board.readTriggers, omnibci.decodeFrames.
arguments
    bytes (1,:) uint8
    options.DeviceType (1,1) string {mustBeMember(options.DeviceType, ["esp32", "stm32", "eeg8", "eeg32"])} = "stm32"
    options.Transport (1,1) string {mustBeMember(options.Transport, ["serial", "ble", "esb"])} = "serial"
end
deviceType = options.DeviceType;
if deviceType == "eeg8"
    deviceType = "esp32";
elseif deviceType == "eeg32"
    deviceType = "stm32";
end
if deviceType == "esp32" && options.Transport == "esb"
    error('omnibci:Configuration', 'ESB transport is only valid for stm32/eeg32 devices.');
end
events = normalizeTriggers(native(struct( ...
    'command', 'decode_triggers', ...
    'bytes', double(bytes), ...
    'device_type', char(deviceType), ...
    'transport', char(options.Transport))));
end
