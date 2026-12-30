function checkMontageText(value, argumentName)
% Check scalar strings before char conversion or formatted error messages.
if ismissing(value)
    error('omnibci:Montage', '%s must not be missing.', argumentName);
end
end
