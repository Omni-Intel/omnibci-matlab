function test_sdk_061_sync()
%TEST_SDK_061_SYNC Offline regression tests for omnibci-matlab 0.4.0 / SDK 0.6.1.

% 1. Version & SDK revision check.
versions = omnibci.Board.version();
assert(strcmp(versions.binding, '0.4.0'), 'Expected binding 0.4.0, got %s', versions.binding);
assert(strcmp(versions.sdk, '0.6.1'), 'Expected sdk 0.6.1, got %s', versions.sdk);
assert(strcmp(versions.sdk_revision, '38558d100ac550a181976be91709f7323db38bfe'), ...
    'Unexpected sdk_revision: %s', versions.sdk_revision);

% 2. DeviceType aliases ("eeg8"/"eeg32") and ESB endpoint validation.
assertRaises(@() omnibci.Board.discover("esb", 1, "esp32"), 'omnibci:Configuration');
assertRaises(@() omnibci.Board.discover("esb", 1, "eeg8"), 'omnibci:Configuration');
assertRaises(@() omnibci.Board.connect("esb://COM1?board=0123456789ABCDEF", 1, "eeg8"), 'omnibci:Device');
assertRaises(@() omnibci.Board.connect("esb://", 1, "eeg32"), 'omnibci:Device');
assertRaises(@() omnibci.Board.connect("esb://COM1?board=INVALID", 1, "eeg32"), 'omnibci:Device');
assertRaises(@() omnibci.Board.connect("invalid", 1, "eeg8"), 'omnibci:Device');
assertRaises(@() omnibci.Board.connect("invalid", 1, "eeg32"), 'omnibci:Device');

% 3. decodeFrames / decodeTriggers transport & alias validation.
assertRaises(@() omnibci.decodeFrames(uint8([]), [], DeviceType="eeg8", Transport="esb"), 'omnibci:Configuration');
assertRaises(@() omnibci.decodeFrames(uint8([]), [], DeviceType="esp32", Transport="esb"), 'omnibci:Configuration');
assertRaises(@() omnibci.decodeTriggers(uint8([]), DeviceType="eeg8", Transport="esb"), 'omnibci:Configuration');
assertRaises(@() omnibci.decodeTriggers(uint8([]), DeviceType="esp32", Transport="esb"), 'omnibci:Configuration');
assertRaises(@() omnibci.decodeFrames(uint8([]), repmat(24, 1, 8), DeviceType="eeg32"), 'omnibci:Configuration');

empty32 = omnibci.decodeFrames(uint8([]), [], DeviceType="eeg32", Transport="serial");
assert(empty32.channel_count == 32 && empty32.status_bytes == 12);
assert(isequal(size(empty32.eeg_uv), [0 32]) && isequal(size(empty32.status), [0 12]));

% 4. EEG-8 USB 48-byte trigger frame decoding.
trigUsb = buildTriggerFrame(uint64(1234567), uint8(42), uint32(99), uint32(1234000));
events = omnibci.decodeTriggers(trigUsb, DeviceType="eeg8", Transport="serial");
assert(numel(events) == 1);
assert(events(1).code == uint16(42));
assert(events(1).sequence == uint32(99));
assert(events(1).timing.trigger_timestamp_us == uint64(1234567));
assert(events(1).timing.anchor_timestamp_us == uint32(1234000));

% 5. EEG-8 BLE V6 block sample + trigger decoding.
counts8 = int32([100 -200 300 -400 500 -600 700 -800]);
v6Block = buildEsp32BleV6Block(uint32(7), uint32(0), uint32(55), uint32(8000), counts8, trigUsb);
v6Samples = omnibci.decodeFrames(v6Block, [], DeviceType="eeg8", Transport="ble");
assert(numel(v6Samples.sequence) == 1 && v6Samples.sequence(1) == uint32(55));
assert(isequal(v6Samples.raw_counts(1, :), counts8));
v6Triggers = omnibci.decodeTriggers(v6Block, DeviceType="eeg8", Transport="ble");
assert(numel(v6Triggers) == 1 && v6Triggers(1).code == uint16(42) && v6Triggers(1).sequence == uint32(99));

% 6. EEG-32 E73 BLE V3 envelope sample + trigger decoding:
%    - Reordering across u32 block_id wrap (0xFFFFFFFF -> 0x00000000 -> 0x00000001)
%    - Bad CRC resync (corrupt envelope skipped)
stmFrame0 = buildStm32V3Frame(uint32(10), uint8(0), uint8(0)); % 250 Hz
stmFrame1 = buildStm32V3Frame(uint32(11), uint8(0), uint8(0)); % 250 Hz
stmTrig = buildTriggerFrame(uint64(2000000), uint8(77), uint32(11), uint32(1999500));

envWrapA = buildE73Envelope(uint32(1), uint32(4294967295), uint32(10), uint8(1), stmFrame0);
envWrapB = buildE73Envelope(uint32(1), uint32(0), uint32(11), uint8(1), stmFrame1);
envTrig  = buildE73Envelope(uint32(1), uint32(1), uint32(0), uint8(2), stmTrig);
badEnv = envWrapA;
badEnv(end) = bitxor(badEnv(end), uint8(255));

% Feed out-of-order with a corrupt envelope in between.
stream = [envWrapB, badEnv, envTrig, envWrapA];
stmBatch = omnibci.decodeFrames(stream, [], DeviceType="eeg32", Transport="ble");
assert(numel(stmBatch.sequence) == 2);
assert(isequal(stmBatch.sequence(:).', uint32([10 11])));
assert(stmBatch.channel_count == 32 && stmBatch.status_bytes == 12);
assert(stmBatch.sample_rate_hz == 250);
assert(stmBatch.crc_errors == 1 && stmBatch.sync_drop > 0);

% Bad inner CRC with a valid outer seal, followed by a clean retransmission.
badFrame = stmFrame0;
badFrame(end) = bitxor(badFrame(end), uint8(1));
badInner = buildE73Envelope(uint32(1), uint32(3), uint32(10), uint8(1), badFrame);
recovered = omnibci.decodeFrames([badInner, envWrapA], [], DeviceType="eeg32", Transport="ble");
assert(recovered.crc_errors == 1 && recovered.sequence == 10);
for link = ["serial", "esb"]
    clean = omnibci.decodeFrames(stmFrame0, [], DeviceType="stm32", Transport=link);
    assert(clean.crc_errors == 0 && clean.sync_drop == 0);
    noisy = omnibci.decodeFrames([uint8([11 12 13]), stmFrame0], [], DeviceType="stm32", Transport=link);
    assert(noisy.crc_errors == 0 && noisy.sync_drop == 3 && noisy.sequence == 10);
    recovered = omnibci.decodeFrames([badFrame, stmFrame1], [], DeviceType="stm32", Transport=link);
    assert(recovered.crc_errors == 1 && recovered.sync_drop > 0 && recovered.sequence == 11);
end

stmEvents = omnibci.decodeTriggers(stream, DeviceType="eeg32", Transport="ble");
assert(numel(stmEvents) == 1 && stmEvents(1).code == uint16(77) && stmEvents(1).sequence == uint32(11));

% 7. EEG-32 E73 BLE V3 error cases:
%    - Mixed sample-rate rejection (250 Hz + 500 Hz)
stmFrame500 = buildStm32V3Frame(uint32(12), uint8(0), uint8(1)); % 500 Hz
env500 = buildE73Envelope(uint32(1), uint32(2), uint32(12), uint8(1), stmFrame500);
assertRaises(@() omnibci.decodeFrames([envWrapA, env500], [], DeviceType="eeg32", Transport="ble"), 'omnibci:Device');

%    - Multi-session rejection
envOtherSession = buildE73Envelope(uint32(2), uint32(0), uint32(11), uint8(1), stmFrame1);
assertRaises(@() omnibci.decodeFrames([envWrapA, envOtherSession], [], DeviceType="eeg32", Transport="ble"), 'omnibci:Device');

%    - Conflicting payload for same block_id rejection
stmFrameConflict = buildStm32V3Frame(uint32(10), uint8(1), uint8(0));
envConflict = buildE73Envelope(uint32(1), uint32(4294967295), uint32(10), uint8(1), stmFrameConflict);
assertRaises(@() omnibci.decodeFrames([envWrapA, envConflict], [], DeviceType="eeg32", Transport="ble"), 'omnibci:Device');

%    - Ambiguous block order (span >= 2^31) rejection
envFar = buildE73Envelope(uint32(1), uint32(2147483648), uint32(11), uint8(1), stmFrame1);
envOrigin = buildE73Envelope(uint32(1), uint32(0), uint32(10), uint8(1), stmFrame0);
assertRaises(@() omnibci.decodeFrames([envOrigin, envFar], [], DeviceType="eeg32", Transport="ble"), 'omnibci:Device');

fprintf('OmniBCI MATLAB SDK 0.6.1 sync tests passed.\n');
end

function assertRaises(fn, expectedId)
try
    fn();
catch exception
    assert(strcmp(exception.identifier, expectedId), ...
        'Expected %s, got %s: %s', expectedId, exception.identifier, exception.message);
    return;
end
error('test:ExpectedFailure', 'Expected %s to be raised.', expectedId);
end

function frame = buildTriggerFrame(triggerTsUs, code, seq, anchorTsUs)
frame = zeros(1, 48, 'uint8');
frame(1:4) = uint8([165 90 1 2]);
frame(9:16) = typecast(uint64(triggerTsUs), 'uint8');
frame(17) = uint8(code);
frame(18) = uint8(1);
frame(19:22) = typecast(uint32(seq), 'uint8');
frame(23:26) = typecast(uint32(anchorTsUs), 'uint8');
crc = crc16Ccitt(frame(1:46));
frame(47:48) = typecast(crc, 'uint8');
end

function block = buildEsp32BleV6Block(sessionId, blockId, firstSeq, tsUs, counts8, trigFrame)
% 36-byte keyframe + 23-byte V6 event record.
key = zeros(1, 36, 'uint8');
key(1:4) = typecast(uint32(firstSeq), 'uint8');
key(5:8) = typecast(uint32(tsUs), 'uint8');
key(9:11) = uint8([192 0 1]);
for ch = 1:8
    val = bitand(int32(counts8(ch)), int32(hex2dec('FFFFFF')));
    key(12 + 3*(ch-1):14 + 3*(ch-1)) = uint8([ ...
        bitand(bitshift(val, -16), 255), ...
        bitand(bitshift(val, -8), 255), ...
        bitand(val, 255)]);
end
key(36) = uint8(1);

v6Event = [trigFrame(5:17), trigFrame(19:26), trigFrame(47:48)];
payload = [key, v6Event];

header = zeros(1, 20, 'uint8');
header(1:4) = uint8([hex2dec('B1') hex2dec('4B') 6 0]);
header(5:8) = typecast(uint32(sessionId), 'uint8');
header(9:12) = typecast(uint32(blockId), 'uint8');
header(13:16) = typecast(uint32(firstSeq), 'uint8');
header(17) = uint8(1); % 1 EEG sample
header(18) = uint8(1); % 1 trigger event
header(19:20) = typecast(uint16(numel(payload)), 'uint8');

body = [header, payload];
crc = crc16Ccitt(body);
block = [body, typecast(crc, 'uint8')];
end

function frame = buildStm32V3Frame(seq, mode, rateCode)
frame = zeros(1, 128, 'uint8');
frame(1:4) = uint8([165 90 3 1]);
frame(5:8) = typecast(uint32(seq), 'uint8');
frame(124) = uint8(mode);
frame(125) = uint8(rateCode);
frame(126) = uint8(4);
crc = crc16Ccitt(frame(1:126));
frame(127:128) = typecast(crc, 'uint8');
end

function env = buildE73Envelope(sessionId, blockId, seq, recordType, raw)
header = zeros(1, 20, 'uint8');
header(1:4) = uint8([hex2dec('B1') hex2dec('4B') 3 0]);
header(5:8) = typecast(uint32(sessionId), 'uint8');
header(9:12) = typecast(uint32(blockId), 'uint8');
header(13:16) = typecast(uint32(seq), 'uint8');
header(17) = uint8(1);
header(18) = uint8(recordType);
header(19:20) = typecast(uint16(numel(raw)), 'uint8');
body = [header, raw];
crc = crc16Ccitt(body);
env = [body, typecast(crc, 'uint8')];
end

function crc = crc16Ccitt(data)
crc = uint16(65535);
for byte = data
    crc = bitxor(crc, bitshift(uint16(byte), 8));
    for bit = 1:8 %#ok<FXSET>
        if bitand(crc, uint16(32768))
            crc = bitxor(bitshift(crc, 1), uint16(4129));
        else
            crc = bitshift(crc, 1);
        end
    end
end
end
