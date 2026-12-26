## 1. Backend selection

- [x] 1.1 `db::translation_candidates(conn, ids)` takes the id set, filters by
      `id IN (…)`, and extends the read rule with the same-day exception
      (list day in local time equals today)
- [x] 1.2 `translate::select` / `translate_batch` take the ids; an empty set
      short-circuits to nothing written, nothing pending; `pending` counts only
      the given set
- [x] 1.3 `lib.rs`: the `translate_batch` command accepts the ids argument

## 2. Backend tests

- [x] 2.1 `db.rs`: candidates are limited to the given ids; a read entry from
      today is a candidate, a read entry from an earlier day is not, a starred
      read entry is
- [x] 2.2 `translate.rs`: an untranslated entry outside the id set is never
      sent; an empty id set sends nothing; batch cap and `pending` are scoped to
      the set; existing tests pass the ids they mean

## 3. Frontend

- [x] 3.1 `api.ts`: `translateBatch(ids)` sends the id list
- [x] 3.2 `App.vue`: the cycle builds ids from the loaded rows plus the open
      entry on every round, skips the call when there are none, and caps rounds
      by the set size
- [x] 3.3 `App.vue`: `loadMore()` runs the cycle after appending a page

## 4. Verification

- [x] 4.1 `cd src-tauri && cargo test`
- [x] 4.2 `npm test` and `npm run check`
