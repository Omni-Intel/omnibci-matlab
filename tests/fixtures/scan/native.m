function result = native(request)
% Copied to the isolated Board fixture as private/native.m.
switch request.command
    case 'connect'
        result = struct('handle', 1);
    case 'scan_impedance_esp32'
        result = request;
        result.supported = true;
        result.values_kohm = jsondecode('[0,null,null,null,null,null,null,null]');
        result.amplitudes_uv = {1, [], [], [], [], [], [], []};
    case {'close', 'dispose'}
        result = true;
    otherwise
        error('test:UnexpectedCommand', 'Unexpected command %s', request.command);
end
end
