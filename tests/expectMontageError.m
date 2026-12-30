function expectMontageError(action, identifier, message)
if nargin < 2, identifier = 'omnibci:Montage'; end
try
    action();
catch err
    assert(strcmp(err.identifier, identifier), 'Expected %s, got %s: %s', ...
        identifier, err.identifier, err.message);
    if nargin == 3, assert(contains(err.message, message), '%s', err.message); end
    return
end
error('test:MissingError', 'Expected %s.', identifier);
end
