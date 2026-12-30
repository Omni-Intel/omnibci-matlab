function withMockBoard(gateway, runChecks)
% Run in a fresh process. Only copy MATLAB sources so no MEX can shadow the mock.
root = fileparts(fileparts(mfilename('fullpath')));
fixture = tempname(tempdir);
package = fullfile(fixture, '+omnibci');
mkdir(fullfile(package, 'private'));
oldPath = path;
cleanup = onCleanup(@() restoreFixture(oldPath, fixture)); %#ok<NASGU>
source = fullfile(root, 'matlab', '+omnibci');
copyfile(fullfile(source, '*.m'), package);
copyfile(fullfile(source, 'private', '*.m'), fullfile(package, 'private'));
copyfile(fullfile(root, 'tests', 'fixtures', gateway, 'native.m'), ...
    fullfile(package, 'private', 'native.m'));
addpath(fixture, '-begin');
rehash;
assert(strcmp(which('omnibci.Board'), fullfile(package, 'Board.m')));
runChecks();
end

function restoreFixture(oldPath, fixture)
path(oldPath);
rmdir(fixture, 's');
end
