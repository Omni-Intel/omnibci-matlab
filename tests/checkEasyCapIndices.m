function checkEasyCapIndices(source)
% Exercise the same public contract on Board and an offline Montage.
assertMontageIndices(source.channelIndex("IO"), 18);
assertMontageIndices(source.channelIndexByPhysical(18), 18);
assertMontageIndices(source.indicesByKind(" eOg "), 18);
assertMontageIndices(source.indicesByKind(" eeg "), [1:17 19:32]);
assertMontageIndices(source.indicesByKind("EMG"), zeros(1, 0));
end
