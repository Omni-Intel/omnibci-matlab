function expectMontageError(action)
try
    action();
catch err
    assert(strcmp(err.identifier, 'omnibci:Montage'), err.message);
    return
end
error('test:MissingError', 'Expected omnibci:Montage.');
end
