function result = native(request)
% Synthetic Board gateway. No MEX, discovery or hardware is used.
switch request.command
    case 'connect'
        result = struct('handle', 1);
    case 'set_montage'
        assert(isequal(request.selection, 'raw'));
        result = struct('id', 'raw');
    case 'channel_index'
        assert(isequal(request.name, 'IO'));
        result = struct('column', 18);
    case 'channel_index_by_physical'
        assert(request.physical_channel == 18);
        result = struct('column', 18);
    case 'indices_by_kind'
        % Match jsondecode: numeric arrays arrive as columns or 0-by-0 [].
        switch request.kind
            case 'EOG'
                result = struct('columns', 18);
            case 'EEG'
                result = struct('columns', [1:17 19:32].');
            case 'EMG'
                result = struct('columns', []);
            otherwise
                error('test:UnexpectedKind', 'Unexpected kind %s', request.kind);
        end
    case 'read'
        for i = 1:32
            name = sprintf('CH%d', i);
            channels(i) = struct('column', i, 'physical_name', name, ...
                'name', name, 'electrode', [], 'kind', 'EEG'); %#ok<AGROW>
        end
        channels(18).name = 'IO';
        channels(18).electrode = 'IO';
        channels(18).kind = 'EOG';
        snapshot = struct('id', 'previous-cap', 'channels', channels);
        result = struct('channel_count', 32, 'status_bytes', 12, ...
            'sequence', 1, 'valid', true, 'mode', 0, 'raw_counts', 1:32, ...
            'eeg_uv', 1:32, 'status', zeros(1,12), 'montage', snapshot, ...
            'generation', '5', 'sample_indices', {{'9007199254740993'}}, ...
            'sample_rate_hz', 500);
    case {'close', 'dispose'}
        result = true;
    otherwise
        error('test:UnexpectedCommand', 'Unexpected command %s', request.command);
end
end
