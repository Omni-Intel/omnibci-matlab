function spec = parseMontageToml(tomlText)
%PARSEMONTAGETOML Parse and validate a custom montage TOML specification.
%   SPEC = omnibci.parseMontageToml(TOMLTEXT) parses and validates a TOML
%   string against the OmniBCI montage schema v1 and returns the validated
%   specification struct.
%
%   See also omnibci.resolveMontage, omnibci.Montage.
arguments
    tomlText (1,1) string
end
checkMontageText(tomlText, 'tomlText');
spec = native(struct('command', 'parse_montage_toml', 'toml', char(tomlText)));
end
