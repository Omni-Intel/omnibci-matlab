function test_trigger_controller()
% Verify baud-rate constants and reject invalid arguments before opening ports.
assert(omnibci.TriggerController.DEFAULT_BAUD_RATE == uint32(10000));
assert(omnibci.TriggerController.EEG8_V1_BAUD_RATE == uint32(1200));
assert(omnibci.TriggerController.ESP32_8CH_BAUD_RATE == uint32(1200));

for port = {"", " ", ["a" "b"]}
    rejected = false;
    try
        omnibci.TriggerController.connect(port{1});
    catch exception
        rejected = strcmp(exception.identifier, 'omnibci:InvalidPort');
    end
    assert(rejected);
end

for badBaud = {0, -1, 1.5, NaN}
    rejected = false;
    try
        omnibci.TriggerController.connect("COM1", 1, badBaud{1});
    catch
        rejected = true;
    end
    assert(rejected, 'Invalid baudRate was accepted');
end

fprintf('Trigger controller checks passed.\n');
end
