function test_montage_board()
% Run in a fresh process to isolate the private gateway from the real MEX.
root = fileparts(fileparts(mfilename('fullpath')));
fixture = tempname(tempdir);
package = fullfile(fixture, '+omnibci');
mkdir(fullfile(package, 'private'));
oldPath = path;
cleanup = onCleanup(@() restoreFixture(oldPath, fixture)); %#ok<NASGU>
source = fullfile(root, 'matlab', '+omnibci');
copyfile(fullfile(source, '*.m'), package);
copyfile(fullfile(source, 'private', '*.m'), fullfile(package, 'private'));
copyfile(fullfile(root, 'tests', 'fixtures', 'montage', 'native.m'), ...
    fullfile(package, 'private', 'native.m'));
addpath(fixture, '-begin');
rehash;
assert(strcmp(which('omnibci.Board'), fullfile(package, 'Board.m')));
checkBoard();
end

function checkBoard()
board = omnibci.Board.connect("mock://montage", 1, "eeg32");
for item = {["raw", "auto"], string(missing), "", "  ", ['abc';'def'], struct([])}
    expectMontageError(@() board.setMontage(item{1}));
end
for value = {missing, string(missing)}
    expectMontageError(@() board.channelIndex(value{1}));
end
assert(board.channelIndex("IO") == 18);
for kind = ["FOO", "", "  ", string(missing), "b" + string(char(305)) + "polar"]
    expectMontageError(@() board.indicesByKind(kind));
end
emptyCols = board.indicesByKind("EMG");
assert(isa(emptyCols, 'double') && isequal(size(emptyCols), [1 0]));
cols = board.indicesByKind(" eeg ");
assert(isa(cols, 'double') && isequal(cols, [1:17 19:32]));
assert(isequal(board.indicesByKind(" eOg "), 18));
active = board.setMontage("raw");
assert(active.id == "raw");
batch = board.read();
assert(isa(batch.montage, 'omnibci.Montage') && batch.montage.id == "previous-cap");
assert(batch.montage.channelIndex("IO") == 18 && batch.eeg_uv(18) == 18);
assert(isequal(batch.raw_counts, int32(1:32)));
assert(isequal(batch.sample_indices, bitshift(uint64(1), 53) + uint64(1)));
board.close();
fprintf('Montage Board validation and batch normalization passed.\n');
end

function restoreFixture(oldPath, fixture)
path(oldPath);
rmdir(fixture, 's');
end
