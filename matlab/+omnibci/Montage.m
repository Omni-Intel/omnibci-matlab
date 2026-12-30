classdef Montage
    %MONTAGE Resolved immutable electrode montage snapshot.
    %   M = omnibci.Montage(DATA) wraps a resolved montage struct returned
    %   by omnibci.resolveMontage, Board.montage, Board.setMontage, or
    %   batch.montage from Board.read.
    %
    %   All MATLAB column indices returned by Montage methods and stored in
    %   channels(k).column and display_order are 1-based. Explicit 0-based
    %   indices are also available as channels(k).Index0 and
    %   display_order_index0.
    %
    %   Montage Properties:
    %     id                     - Montage identifier (scalar string).
    %     name                   - Human-readable montage name.
    %     origin                 - "raw", "built_in", or "user_file".
    %     selection_origin       - How this montage was selected.
    %     revision               - Optional revision string ("" if absent).
    %     description            - Optional description ("" if absent).
    %     channels               - Struct array of resolved channel descriptors.
    %     markers                - Struct array of reference/ground markers.
    %     channel_names          - 1-by-N string array of effective names.
    %     physical_channel_names - 1-by-N string array of physical names.
    %     display_order          - 1-by-N double of 1-based column indices.
    %     display_order_index0   - 1-by-N double of 0-based column indices.
    %
    %   Montage Methods:
    %     channelIndex           - 1-based column index for a channel name.
    %     channelIndexByPhysical - 1-based column index for a physical channel.
    %     indicesByKind          - 1-based column indices for a signal kind.
    %
    %   See also omnibci.listMontages, omnibci.resolveMontage, omnibci.Board.
    properties (SetAccess = private)
        id (1,1) string = ""
        name (1,1) string = ""
        origin (1,1) string = ""
        selection_origin (1,1) string = ""
        revision (1,1) string = ""
        description (1,1) string = ""
        channels struct = struct([])
        markers = struct([])
        channel_names (1,:) string = string.empty(1, 0)
        physical_channel_names (1,:) string = string.empty(1, 0)
        display_order (1,:) double = double.empty(1, 0)
        display_order_index0 (1,:) double = double.empty(1, 0)
    end
    methods
        function obj = Montage(data)
            if nargin == 0
                return
            end
            if isa(data, 'omnibci.Montage')
                obj = data;
                return
            end
            if ~isstruct(data) || ~isscalar(data)
                error('omnibci:InvalidData', 'Expected a scalar montage struct.');
            end
            obj.id = stringField(data, 'id');
            obj.name = stringField(data, 'name');
            obj.origin = stringField(data, 'origin');
            obj.selection_origin = stringField(data, 'selection_origin');
            obj.revision = stringField(data, 'revision');
            obj.description = stringField(data, 'description');
            if isfield(data, 'channels') && ~isempty(data.channels)
                obj.channels = normalizeChannels(data.channels);
            end
            if isfield(data, 'markers') && ~isempty(data.markers)
                markers = data.markers;
                % jsondecode returns structs for homogeneous marker lists
                % and cells when individual markers omit different fields.
                if isstruct(markers)
                    markers = num2cell(markers);
                end
                for k = 1:numel(markers)
                    item = markers{k};
                    if ~isfield(item, 'pos'), item.pos = []; end
                    if ~isfield(item, 'note'), item.note = []; end
                    markers{k} = orderfields(item);
                end
                obj.markers = reshape([markers{:}], 1, []);
            end
            if isfield(data, 'channel_names') && ~isempty(data.channel_names)
                obj.channel_names = reshape(string(data.channel_names), 1, []);
            elseif ~isempty(obj.channels)
                obj.channel_names = reshape(string({obj.channels.name}), 1, []);
            end
            if isfield(data, 'physical_channel_names') && ~isempty(data.physical_channel_names)
                obj.physical_channel_names = reshape(string(data.physical_channel_names), 1, []);
            elseif ~isempty(obj.channels)
                obj.physical_channel_names = reshape(string({obj.channels.physical_name}), 1, []);
            end
            if isfield(data, 'display_order') && ~isempty(data.display_order)
                obj.display_order = reshape(double(data.display_order), 1, []);
            elseif ~isempty(obj.channels)
                obj.display_order = 1:numel(obj.channels);
            end
            if isfield(data, 'display_order_index0') && ~isempty(data.display_order_index0)
                obj.display_order_index0 = reshape(double(data.display_order_index0), 1, []);
            elseif ~isempty(obj.display_order)
                obj.display_order_index0 = obj.display_order - 1;
            end
        end

        function col = channelIndex(obj, name)
            %CHANNELINDEX Return the 1-based MATLAB column index for NAME.
            %   COL = M.channelIndex(NAME) matches NAME case-insensitively
            %   against effective channel names, electrode names, and
            %   physical channel tags (e.g. "IO" -> 18, "FP2" -> 1,
            %   "CH18" -> 18). Raises omnibci:Montage if not found.
            arguments
                obj (1,1) omnibci.Montage
                name (1,1) string
            end
            checkMontageText(name, 'name');
            target = strtrim(name);
            col = [];
            for k = 1:numel(obj.channels)
                ch = obj.channels(k);
                if strcmpi(string(ch.name), target) || ...
                        (~isempty(ch.electrode) && strcmpi(string(ch.electrode), target)) || ...
                        strcmpi(string(ch.physical_name), target)
                    if ~isempty(col)
                        error('omnibci:AmbiguousChannel', ...
                            'Channel "%s" matches columns %d and %d.', name, col, ch.column);
                    end
                    col = double(ch.column);
                end
            end
            if ~isempty(col)
                return
            end
            error('omnibci:Montage', 'Channel "%s" not found in montage "%s".', name, obj.id);
        end

        function col = channelIndexByPhysical(obj, physicalChannel)
            %CHANNELINDEXBYPHYSICAL Return 1-based column index for a physical channel.
            %   COL = M.channelIndexByPhysical(CH) looks up the 1-based
            %   physical hardware channel number CH.
            arguments
                obj (1,1) omnibci.Montage
                physicalChannel (1,1) double {mustBePositive, mustBeInteger}
            end
            for k = 1:numel(obj.channels)
                if double(obj.channels(k).physical_channel) == physicalChannel
                    col = double(obj.channels(k).column);
                    return
                end
            end
            error('omnibci:Montage', 'Physical channel CH%d not found in montage "%s".', ...
                physicalChannel, obj.id);
        end

        function cols = indicesByKind(obj, kind)
            %INDICESBYKIND Return 1-based column indices matching signal KIND.
            %   COLS = M.indicesByKind(KIND) returns a 1-by-K double row
            %   vector of 1-based column indices whose kind matches KIND
            %   (case-insensitive, e.g. "EEG", "EOG", "EMG").
            %   Unsupported kinds raise omnibci:Montage.
            arguments
                obj (1,1) omnibci.Montage
                kind (1,1) string
            end
            target = normalizeSignalKind(kind);
            cols = double.empty(1, 0);
            for k = 1:numel(obj.channels)
                if strcmpi(string(obj.channels(k).kind), target)
                    cols(end + 1) = double(obj.channels(k).column); %#ok<AGROW>
                end
            end
        end
    end
end

function value = stringField(data, field)
if isfield(data, field) && ~isempty(data.(field))
    value = string(data.(field));
else
    value = "";
end
end

function channels = normalizeChannels(raw)
if iscell(raw)
    channels = vertcat(raw{:});
else
    channels = raw;
end
channels = reshape(channels, 1, []);
end
