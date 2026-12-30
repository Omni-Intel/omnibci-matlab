function batch = decodeFrames(bytes, gains, options)
%DECODEFRAMES Decode complete OmniBCI sample frames offline.
%   DATA = omnibci.decodeFrames(BYTES) decodes a uint8 row vector of
%   eight-channel ESP32/EEG-8 USB frames using a gain of 24 for all eight
%   channels. BYTES may contain multiple frames.
%   DATA = omnibci.decodeFrames(BYTES, GAINS) uses a gain vector whose
%   entries are selected from [1 2 4 6 8 12 24]. GAINS must match the
%   device settings used when capturing BYTES; it controls voltage scaling.
%   Pass [] to use the default gain of 24 for all channels.
%   DATA = omnibci.decodeFrames(BYTES, GAINS, Name=Value) selects the
%   protocol and transport:
%     DeviceType - "esp32" (default), "eeg8", "stm32", or "eeg32".
%                  "eeg8" is an alias for "esp32" (8 channels, 3 status bytes);
%                  "eeg32" is an alias for "stm32" (32 channels, 12 status bytes).
%     Transport  - "serial" (default), "ble", or "esb".
%                  "esb" is only valid for "stm32"/"eeg32".
%
%   DATA is a scalar struct. For N decoded frames and C channels (8 or 32),
%   its fields are:
%     eeg_uv        - N-by-C single, channel voltages in microvolts.
%     raw_counts    - N-by-C int32, signed ADC counts.
%     sequence      - N-by-1 uint32, frame sequence numbers.
%     valid         - N-by-1 logical, SDK frame validity flags.
%     mode          - N-by-1 uint8, frame acquisition modes.
%     status        - N-by-S uint8, ADS status bytes (S = 3 or 12).
%     crc_errors    - Number of CRC failures detected in this call.
%     sync_drop     - Number of bytes discarded while finding frame boundaries.
%     channel_count - C, the number of decoded channels.
%     status_bytes  - S, the number of ADS status bytes per frame.
%
%   Each call creates a fresh parser: incomplete trailing frames are not
%   retained between calls.
%
%   See also omnibci.Board.read, omnibci.decodeTriggers, omnibci.selftest.
arguments
    bytes (1,:) uint8
    gains double = []
    options.DeviceType (1,1) string {mustBeMember(options.DeviceType, ["esp32", "stm32", "eeg8", "eeg32"])} = "esp32"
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
if deviceType == "stm32"
    expectedChannels = 32;
else
    expectedChannels = 8;
end
if isempty(gains)
    gains = repmat(24, 1, expectedChannels);
else
    if ~isvector(gains) || numel(gains) ~= expectedChannels
        error('omnibci:Configuration', ...
            'gains must be a %d-element vector for %s.', expectedChannels, deviceType);
    end
    gains = double(gains(:).');
end
request = struct( ...
    'command', 'decode_frames', ...
    'bytes', double(bytes), ...
    'gains', gains, ...
    'device_type', char(deviceType), ...
    'transport', char(options.Transport));
batch = normalizeBatch(native(request));
end
