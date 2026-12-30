function test_montage_offline()
%TEST_MONTAGE_OFFLINE Offline checks for the OmniBCI electrode montage API.
%   Verifies built-in montage listing, spec retrieval, TOML parsing,
%   resolution onto STM32/ESP32 topologies, 1-based MATLAB column indices,
%   explicit 0-based Index0 fields, and omnibci.Montage helper methods.

montages = omnibci.listMontages();
assert(~isempty(montages), 'Expected at least one built-in montage.');
ids = string({montages.id});
assert(any(ids == "easycap-32ch-a71-20261125"), ...
    'Expected easycap-32ch-a71-20261125 in built-in montages.');

spec = omnibci.getMontage("easycap-32ch-a71-20261125");
assert(strcmp(spec.montage.id, 'easycap-32ch-a71-20261125'));

fromSpec = omnibci.resolveMontage(spec, "stm32");
assert(fromSpec.origin == "built_in");
assertMontageIndices(fromSpec.channelIndex("IO"), 18);
changed = spec;
changed.montage.name = 'Modified';
assertRejected(changed, 'built-in');
assertRejected(struct('id', 'raw', 'channels', []), 'exactly one');

m = omnibci.resolveMontage("easycap-32ch-a71-20261125", "stm32");
assert(isa(m, 'omnibci.Montage'));
assert(m.id == "easycap-32ch-a71-20261125");
assert(numel(m.channels) == 32);
assert(numel(m.channel_names) == 32);
assert(numel(m.physical_channel_names) == 32);
assertMontageIndices(sort(m.display_order), 1:32);
assertMontageIndices(m.display_order_index0, m.display_order - 1);

% Verify 1-based MATLAB indices and explicit 0-based Index0.
assertMontageIndices(m.channelIndex("FP2"), 1);
assert(m.channels(1).column == 1 && m.channels(1).Index0 == 0);
assertMontageIndices(m.channelIndex("IO"), 18);
assert(m.channels(18).column == 18 && m.channels(18).Index0 == 17);
assertMontageIndices(m.channelIndexByPhysical(18), 18);
assertMontageIndices(m.indicesByKind("EOG"), 18);
assertMontageIndices(m.indicesByKind("EEG"), [1:17 19:32]);
assertMontageIndices(m.indicesByKind(" eOg "), 18);
assertMontageIndices(m.indicesByKind("EMG"), zeros(1, 0));
for value = {missing, string(missing)}
    x = value{1};
    expectMontageError(@() omnibci.resolveMontage("raw", x));
    expectMontageError(@() omnibci.getMontage(x));
    expectMontageError(@() omnibci.parseMontageToml(x));
    expectMontageError(@() m.channelIndex(x));
end
for kind = ["FOO", "", string(missing), "b" + string(char(305)) + "polar"]
    expectMontageError(@() m.indicesByKind(kind));
end
for item = {["raw", "auto"], string(missing), "", "  ", ['abc';'def'], struct([])}
    expectMontageError(@() omnibci.resolveMontage(item{1}));
end
byAlias = omnibci.resolveMontage('easycap-32ch-a71-20261125', " EEG32 ");
assert(isequal(byAlias.channel_names, m.channel_names));
raw8 = omnibci.resolveMontage('raw', "eeg8");
assert(numel(raw8.channels) == 8);
assertMontageIndices(raw8.channelIndex("CH8"), 8);

% Verify custom TOML parsing and resolution onto ESP32 8-channel topology.
tomlText = sprintf([ ...
    '[montage]\n' ...
    'schema = "omni_montage_v1"\n' ...
    'id = "custom-8ch"\n' ...
    'name = "Custom 8ch"\n' ...
    '[compatibility]\n' ...
    'channel_count = 8\n' ...
    'targets = ["esp32"]\n' ...
    'mapping_policy = "partial"\n' ...
    '[layout]\n' ...
    'channels = [\n' ...
    '  { ch = 1, electrode = "Fp1", kind = "EEG" },\n' ...
    '  { ch = 2, electrode = "Fp2", kind = "EEG" }\n' ...
    ']\n']);
singleText = sprintf([ ...
    '[montage]\nschema="omni_montage_v1"\nid="one"\nname="One"\n' ...
    '[compatibility]\nchannel_count=32\nmapping_policy="partial"\n' ...
    '[layout]\nmarkers=[{role="REF", electrode="FCz"}]\n' ...
    'channels=[{ch=1, electrode="Cz"}]\n']);
singleSpec = omnibci.parseMontageToml(singleText);
one = omnibci.resolveMontage(singleSpec);
assertMontageIndices(one.channelIndex("Cz"), 1);
assertMontageIndices(one.channelIndex("CH2"), 2);
assert(numel(one.markers) == 1 && strcmp(one.markers(1).electrode, 'FCz'));

assert(isempty(one.markers(1).pos) && isempty(one.markers(1).note));
pairText = strrep(singleText, 'electrode="FCz"}]', ...
    'electrode="FCz"},{role="BIAS",electrode="AFz"}]');
pair = omnibci.resolveMontage(omnibci.parseMontageToml(pairText));
assert(isequal(size(pair.markers), [1 2]));
assert(all(arrayfun(@(x) isempty(x.pos) && isempty(x.note), pair.markers)));

mixedText = strrep(singleText, 'electrode="FCz"}]', ...
    'electrode="FCz",note="ref"},{role="BIAS",electrode="AFz",pos={x=0.0,y=0.5}}]');
mixed = omnibci.resolveMontage(omnibci.parseMontageToml(mixedText));
assert(isstruct(mixed.markers) && numel(mixed.markers) == 2);
assert(isempty(mixed.markers(1).pos) && mixed.markers(2).pos.y == 0.5);
assert(strcmp(mixed.markers(1).note, 'ref') && isempty(mixed.markers(2).note));

customSpec = omnibci.parseMontageToml(tomlText);
assert(strcmp(customSpec.montage.id, 'custom-8ch'));
mCustom = omnibci.resolveMontage(customSpec, "esp32");
assert(isa(mCustom, 'omnibci.Montage'));
assertMontageIndices(mCustom.channelIndex("Fp1"), 1);
assertMontageIndices(mCustom.channelIndex("Fp2"), 2);
assertMontageIndices(mCustom.channelIndex("CH3"), 3);
conflict = omnibci.parseMontageToml(strrep(tomlText, 'Fp1', 'CH2'));
ambiguous = omnibci.resolveMontage(conflict, "esp32");
assertMontageIndices(ambiguous.channelIndexByPhysical(2), 2);
try
    ambiguous.channelIndex(" ch2 ");
    error('test:MissingError', 'Expected a cross-column collision.');
catch err
    assert(strcmp(err.identifier, 'omnibci:AmbiguousChannel'), err.message);
end

fprintf('OmniBCI MATLAB montage offline checks passed.\n');
end

function assertRejected(selection, message)
try
    omnibci.resolveMontage(selection);
    error('test:MissingError', 'Invalid selection was accepted.');
catch err
    assert(strcmp(err.identifier, 'omnibci:Device') && contains(err.message, message), err.message);
end
end
