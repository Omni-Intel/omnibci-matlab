function kind = normalizeSignalKind(kind)
% Keep Board and snapshot queries consistent with the SDK SignalKind enum.
kind = strtrim(kind);
if ismissing(kind) || any(double(char(kind)) > 127) || ...
        ~ismember(upper(kind), ["EEG","EOG","EMG","ECG","AUX","BIPOLAR","NC","UNKNOWN"])
    error('omnibci:Montage', 'Unsupported montage signal kind.');
end
kind = upper(kind);
end
