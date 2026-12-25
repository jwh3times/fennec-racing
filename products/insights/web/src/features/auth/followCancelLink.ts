import { api, type AccountDeletionLinkResult } from '../../services/api';
import { followOnce } from './followOnce';

/** Follows an emailed cancel link, or joins the request already following it. */
export function followCancelLink(
  requestId: string,
  token: string
): Promise<AccountDeletionLinkResult> {
  return followOnce(`cancel\n${requestId}\n${token}`, () =>
    api.cancelAccountDeletionByLink(requestId, token)
  );
}
