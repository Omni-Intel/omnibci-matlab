function selection = normalizeMontageSelection(selection)
% Accept only a single ID or a single specification before encoding JSON.
if isstruct(selection) && isscalar(selection)
    return
end
if isstring(selection) && isscalar(selection) && ~ismissing(selection)
    selection = char(selection);
end
if ~ischar(selection) || ~isrow(selection) || isempty(strtrim(selection))
    error('omnibci:Montage', ...
        'Expected a nonempty scalar montage ID or scalar specification struct.');
end
end
