function montage = resolveMontage(selection, topology)
%RESOLVEMONTAGE Resolve a montage selection onto a device topology offline.
%   M = omnibci.resolveMontage(SELECTION) resolves SELECTION onto the
%   default "stm32" 32-channel topology and returns an omnibci.Montage.
%   M = omnibci.resolveMontage(SELECTION, TOPOLOGY) resolves onto TOPOLOGY
%   (e.g. "stm32"/"eeg32", "e73_ble_32", "esp32"/"eeg8", "emg", "bridge64_port_a",
%   "bridge64_port_b", or "bridge64_both").
%
%   SELECTION may be a montage ID string ("raw", "auto",
%   "easycap-32ch-a71-20261125"), a parsed montage spec struct, or a struct
%   with a 'toml' field containing TOML text.
%
%   Example:
%     m = omnibci.resolveMontage("easycap-32ch-a71-20261125", "stm32");
%     ioCol = m.channelIndex("IO"); % 18 (1-based)
%
%   See also omnibci.Montage, omnibci.listMontages, omnibci.Board.setMontage.
arguments
    selection
    topology (1,1) string = "stm32"
end
checkMontageText(topology, 'topology');
req = struct('command', 'resolve_montage', ...
    'selection', normalizeMontageSelection(selection), 'topology', char(topology));
montage = omnibci.Montage(native(req));
end
