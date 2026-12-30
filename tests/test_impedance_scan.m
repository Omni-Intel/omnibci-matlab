function test_impedance_scan()
withMockBoard('scan', @checkScan);
end

function checkScan()
board = omnibci.Board.connect("mock://scan");
result = board.scanImpedanceEsp32();
assert(~isfield(result, 'mask') && ~isfield(result, 'series_kohm'));
result = board.scanImpedanceEsp32(1, 0);
assert(result.mask == 1 && result.series_kohm == 0);
assert(isequaln(result.values_kohm, [0 nan(1,7)]));
assert(isequaln(result.amplitudes_uv, [1 nan(1,7)]));
result = board.scanImpedanceEsp32(255, 1000);
assert(result.mask == 255 && result.series_kohm == 1000);
for args = {[0 1], [256 1], [1.5 1], [1 -1], [1 1000.1], [1 Inf]}
    pair = args{1};
    try
        board.scanImpedanceEsp32(pair(1), pair(2));
    catch exception
        assert(startsWith(exception.identifier, 'MATLAB:'), exception.message);
        continue
    end
    error('test:ExpectedFailure', 'Invalid scan arguments reached the gateway.');
end
board.close();
fprintf('Impedance scan validation and normalization passed.\n');
end
