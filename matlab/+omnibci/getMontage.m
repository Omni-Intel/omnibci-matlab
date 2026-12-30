function spec = getMontage(montageId)
%GETMONTAGE Fetch a built-in montage specification by ID.
%   SPEC = omnibci.getMontage(MONTAGEID) returns the raw montage
%   specification struct for the built-in montage MONTAGEID.
%
%   Example:
%     spec = omnibci.getMontage("easycap-32ch-a71-20261125");
%     disp(spec.montage.name);
%
%   See also omnibci.listMontages, omnibci.resolveMontage, omnibci.Montage.
arguments
    montageId (1,1) string
end
checkMontageText(montageId, 'montageId');
spec = native(struct('command', 'get_montage', 'montage_id', char(montageId)));
end
