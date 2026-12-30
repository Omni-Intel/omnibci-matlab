function test_montage_offline()
% Resolve built-in and custom montages through the real MEX.
capId = "easycap-32ch-a71-20261125";
montages = omnibci.listMontages();
assert(any(string({montages.id}) == capId));
spec = omnibci.getMontage(capId);
assert(strcmp(spec.montage.id, capId));
fromSpec = omnibci.resolveMontage(spec, "stm32");
assert(fromSpec.origin == "built_in");
assertMontageIndices(fromSpec.channelIndex("IO"), 18);
changed = spec;
changed.montage.name = 'Modified';
expectMontageError(@() omnibci.resolveMontage(changed), 'omnibci:Device', 'built-in');
invalid = struct('id', 'raw', 'channels', []);
expectMontageError(@() omnibci.resolveMontage(invalid), 'omnibci:Device', 'exactly one');

m = omnibci.resolveMontage(capId, "stm32");
assert(isa(m, 'omnibci.Montage'));
assert(m.id == capId);
assert(numel(m.channels) == 32);
assert(numel(m.channel_names) == 32);
assert(numel(m.physical_channel_names) == 32);
assertMontageIndices(sort(m.display_order), 1:32);
assertMontageIndices(m.display_order_index0, m.display_order - 1);

% Verify 1-based MATLAB indices and explicit 0-based Index0.
assertMontageIndices(m.channelIndex("FP2"), 1);
assert(m.channels(1).column == 1 && m.channels(1).Index0 == 0);
assert(m.channels(18).column == 18 && m.channels(18).Index0 == 17);
checkEasyCapIndices(m);

% Exercise shared validators here. Board tests check delegation separately.
expectMontageError(@() omnibci.resolveMontage("raw", missing));
expectMontageError(@() omnibci.resolveMontage("raw", string(missing)));
expectMontageError(@() omnibci.getMontage(missing));
expectMontageError(@() omnibci.parseMontageToml(string(missing)));
expectMontageError(@() m.channelIndex(string(missing)));
for kind = ["FOO", "", "  ", string(missing), "b" + string(char(305)) + "polar"]
    expectMontageError(@() m.indicesByKind(kind));
end
for item = {["raw", "auto"], string(missing), "", "  ", ['abc';'def'], struct([])}
    expectMontageError(@() omnibci.resolveMontage(item{1}));
end
byAlias = omnibci.resolveMontage(capId, " EEG32 ");
assert(isequal(byAlias.channel_names, m.channel_names));
raw8 = omnibci.resolveMontage('raw', "eeg8");
assert(numel(raw8.channels) == 8);
assertMontageIndices(raw8.channelIndex("CH8"), 8);

% Cover single, homogeneous and heterogeneous marker lists.
ref = '{role="REF", electrode="FCz"}';
bias = '{role="BIAS", electrode="AFz"}';
one = resolveMarkers(ref);
assertMontageIndices(one.channelIndex("Cz"), 1);
assertMontageIndices(one.channelIndex("CH2"), 2);
assert(numel(one.markers) == 1 && strcmp(one.markers(1).electrode, 'FCz'));

assert(isempty(one.markers(1).pos) && isempty(one.markers(1).note));
pair = resolveMarkers([ref ',' bias]);
assert(isequal(size(pair.markers), [1 2]));
assert(all(arrayfun(@(x) isempty(x.pos) && isempty(x.note), pair.markers)));

mixed = resolveMarkers(['{role="REF",electrode="FCz",note="ref"},' ...
    '{role="BIAS",electrode="AFz",pos={x=0.0,y=0.5}}']);
assert(isstruct(mixed.markers) && numel(mixed.markers) == 2);
assert(isempty(mixed.markers(1).pos) && mixed.markers(2).pos.y == 0.5);
assert(strcmp(mixed.markers(1).note, 'ref') && isempty(mixed.markers(2).note));

fixture = fullfile(fileparts(mfilename('fullpath')), 'fixtures', 'montage', 'custom-8ch.toml');
tomlText = fileread(fixture);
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
expectMontageError(@() ambiguous.channelIndex(" ch2 "), 'omnibci:AmbiguousChannel');
fprintf('OmniBCI MATLAB montage offline checks passed.\n');
end

function m = resolveMarkers(markers)
text = sprintf([ ...
    '[montage]\nschema="omni_montage_v1"\nid="one"\nname="One"\n' ...
    '[compatibility]\nchannel_count=32\nmapping_policy="partial"\n' ...
    '[layout]\nmarkers=[%s]\nchannels=[{ch=1, electrode="Cz"}]\n'], markers);
m = omnibci.resolveMontage(omnibci.parseMontageToml(text));
end
