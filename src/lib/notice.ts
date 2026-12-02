/**
 * How long a "this is done" report stays in the notice area before it withdraws.
 *
 * One number for both of them, because both are the same kind of statement in
 * the same place: the refresh panel's clean summary and a sync report whose
 * outcome did not fail. A report that names a failure is not one of these — it
 * waits for the reader to dismiss it, because the reason it gives is the part
 * worth reading twice.
 */
export const NOTICE_LINGER_MS = 4000;
