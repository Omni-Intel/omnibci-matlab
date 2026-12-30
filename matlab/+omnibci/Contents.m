% OmniBCI MATLAB SDK
%   Control ESP32-C3/ADS1299 eight-channel (EEG-8) or STM32H563 32-channel
%   (EEG-32) acquisition over board USB CDC, BLE, or E73 ESB dongle.
%
% Device interface
%   Board        - Device connection, configuration, impedance and acquisition.
%                  Select "esp32"/"eeg8" (default) or "stm32"/"eeg32" with the
%                  explicit deviceType argument to connect and discover.
%   Board.listDongles     - List attached E73 ESB USB dongles passively.
%   Board.discoverDongles - Probe attached E73 ESB dongles for boards.
%   Board.readTriggers    - Drain hardware trigger events separately from EEG.
%   TriggerController     - Send external trigger codes through a serial port.
%
% Offline utilities
%   Montage      - Immutable resolved electrode montage value class.
%   listMontages - List built-in electrode montage summaries.
%   getMontage   - Fetch a built-in montage specification by ID.
%   parseMontageToml - Parse and validate a custom montage TOML string.
%   resolveMontage - Resolve a montage selection onto a device topology.
%   decodeFrames   - Decode complete ESP32/EEG-8 or STM32/EEG-32 frames.
%   decodeTriggers - Decode complete hardware trigger packets.
%   selftest       - Check package loading and decoding without hardware.
%
% Getting started
%   Run omnibci.selftest after adding the package's parent matlab folder
%   to the MATLAB path. Use help omnibci.Board.connect for connection
%   syntax and help omnibci.Board.read for sample fields and units.
%   STM32 uses fixed SRB1 and supports 250, 500 or 1000 Hz sampling, and its
%   status matrix contains the raw 12 ADS1299 status bytes transmitted with
%   each V3 frame. See README and TRIGGER.md for supported paths and validation
%   scope.
%
%   See also omnibci.Board, omnibci.Board.readTriggers,
%       omnibci.TriggerController, omnibci.decodeFrames,
%       omnibci.decodeTriggers, omnibci.selftest.
