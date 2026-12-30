function test_impedance_scan()
% Run in a fresh MATLAB process with a mock native gateway and no hardware.
root = fileparts(fileparts(mfilename('fullpath')));
fixture = tempname(tempdir);
package = fullfile(fixture, '+omnibci');
mkdir(fullfile(package, 'private'));
oldPath = path;
cleanupFixture = onCleanup(@() restoreFixture(oldPath, fixture)); %#ok<NASGU>
copyfile(fullfile(root, 'matlab', '+omnibci', 'Board.m'), package);
copyfile(fullfile(root, 'tests', 'fixtures', 'scan', 'native.m'), ...
    fullfile(package, 'private', 'native.m'));
addpath(fixture, '-begin');
rehash;
assert(strcmp(which('omnibci.Board'), fullfile(package, 'Board.m')));
checkScan();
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

function restoreFixture(oldPath, fixture)
path(oldPath);
rmdir(fixture, 's');
end
