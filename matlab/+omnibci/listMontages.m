function montages = listMontages()
%LISTMONTAGES List built-in electrode montage summaries.
%   M = omnibci.listMontages() returns a struct array of built-in montage
%   summaries from omnibci-sdk without opening any hardware device.
%
%   Example:
%     montages = omnibci.listMontages();
%     disp({montages.id});
%
%   See also omnibci.getMontage, omnibci.resolveMontage, omnibci.Montage.
montages = native(struct('command', 'list_montages'));
end
