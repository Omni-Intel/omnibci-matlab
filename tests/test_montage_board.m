function test_montage_board()
withMockBoard('montage', @checkBoard);
end

function checkBoard()
board = omnibci.Board.connect("mock://montage", 1, "eeg32");
expectMontageError(@() board.setMontage(["raw", "auto"]));
expectMontageError(@() board.setMontage(string(missing)));
expectMontageError(@() board.channelIndex(missing));
expectMontageError(@() board.indicesByKind("FOO"));
checkEasyCapIndices(board);
active = board.setMontage("raw");
assert(active.id == "raw");
batch = board.read();
assert(isa(batch.montage, 'omnibci.Montage') && batch.montage.id == "previous-cap");
assertMontageIndices(batch.montage.channelIndex("IO"), 18);
assert(batch.eeg_uv(18) == 18);
assert(isa(batch.raw_counts, 'int32') && isequal(batch.raw_counts, 1:32));
expectedIndex = bitshift(uint64(1), 53) + uint64(1);
assert(isa(batch.sample_indices, 'uint64') && isequal(batch.sample_indices, expectedIndex));
board.close();
fprintf('Montage Board validation and batch normalization passed.\n');
end
