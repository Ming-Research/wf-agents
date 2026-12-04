# What GitHub says of a merge request whose answer the engine did not get, read on 2026-12-03

Item #666. Whom it serves: the change of how the GitHub host merges a pull request and settles the merge requests it
kept, and the reviews that judge it. Since item #694 the host asks GitHub to merge nothing: it pushes a commit of its
own to main and settles each request by what main holds (decision the-engine-makes-the-commit-that-lands-on-main,
`crates/carry/src/host/github/merging.rs`). It is kept as the evidence that what GitHub says of a pull request does not
settle a request in doubt, and removed when that decision is.

No experiment was run. An agent reaches no remote (principle `refuse-as-little-as-must-be`), and no stand-in makes
GitHub slow enough to land a merge after its answer. What follows was read from GitHub's documents and the engine's
store. Each claim says how it is known: (read) in the source named, (lead) from a third party, not checked, (inferred)
from what was read, (measured) in the store on the day.

## The question

A merge request whose answer was cut off (a 5xx, a cut body, `gh` stopped at its limit, or the round stopped at its
line) leaves the engine not knowing whether it landed. The next round read the pull request open and settled the
request as not landed, though GitHub might still land it. What, from GitHub, tells the engine for certain that such a
request has not landed and will not?

## The synchronous endpoint the engine used (read)

`PUT /repos/{owner}/{repo}/pulls/{pull_number}/merge`, on GitHub's REST page for pull requests
(`https://docs.github.com/en/rest/pulls/pulls`): its answers are 200, 403, 404, 405, 409 and 422. The page says nothing
of 5xx, of timeouts, of work that goes on after the answer, or of what a second request is answered while one is in
progress. It says: "We recommend using the asynchronous merge API instead."

(lead) A merge-queue vendor's page (`https://docs.trunk.io/merge-queue/reference/github-api-failures`) reports 5xx
answers to this endpoint after which the merge commit was on the base branch while the pull request was not yet marked
merged, and retries answered 405 "Merge already in progress". With this endpoint, only the words of a 405 would tell
a merge in progress from a refusal.

## The asynchronous endpoint (read)

From GitHub's OpenAPI description (`github/rest-api-description`, branch main,
`descriptions/api.github.com/api.github.com.json` and `api.github.com.2022-11-28.json`, both of version 1.1.4) and the
same REST page:

- `PUT /repos/{owner}/{repo}/pulls/{pull_number}/merge-async` answers:
  - 202 `{"status": "pending", "details": {"uuid", "expected_head_sha", "merge_method", "merge_action", ...}}`: a new
    request, accepted, to run in the background;
  - 409, the same form: "If another asynchronous merge request is already pending for this pull request, a 409 response
    returns that request's UUID and merge options instead";
  - 200 `{"status": "merged", "details": {"sha"}}`: the pull request is merged already (or `enqueued`: it is in a
    merge queue);
  - 400 `{"status": "failed", "details": {"message"}}`: the pull request cannot be merged, "e.g. because it is closed,
    or still a draft"; only basic checks of the pull request run at this stage;
  - 403, 404, 422.
- `GET /repos/{owner}/{repo}/pulls/{pull_number}/merge-async/{uuid}` answers 200 with `pending`, `merged` (with the
  merge commit), `enqueued` or `failed` (with a message), or 404. "The result of an asynchronous merge request is
  retained for 24 hours after its most recent update."
- `sha`: "SHA that pull request head must match to allow merge"; a pull request pushed between the request and its
  execution has the merge cancelled.
- `merge_action`: `direct_merge`, `merge_queue`, or `default` (a merge queue where the branch has one).
- Both operations are in the description for API version 2022-11-28, which the engine's calls of `gh api` send, and
  need the permission "Contents" (write), as the synchronous endpoint does.

Not documented: a key that makes a request idempotent; the order in which a new request's checks run (a 400, 403 or
422 may come before the check for a pending request); how long a request may stay pending; whether the pull request's
merged state can lag behind the request's end; a way to cancel a pending request other than pushing its pull request.

## What follows (inferred)

- A request answered 202 has an id that GitHub answers for until the request ends as merged or failed.
- A request whose answer was cut off is found by sending the same request again: 409 names it while it is pending; 200
  says the pull request is merged; 202 says no request was pending and the pull request was not merged, so the earlier
  one did not land and cannot. Sending it again merges nothing twice: a pull request merges once, and one request is
  pending at a time.
- A read of the pull request open says only that nothing has landed yet. No time in GitHub's documents bounds when a
  request may still land, and the store has no history of late landings to draw a line from.

## The engine's merge rounds (measured)

On 2026-12-03 the store held 230 rounds of the merge cell `M2` that came back, from 1.6 to 25.9 seconds. By 2-second
bucket of their length: 0 s 3, 2 s 5, 4 s 24, 6 s 150, 8 s 34, 10 s 3, 12 s 3, 14 s 1, 16 s 2, 18 s 3, 22 s 1, 24 s 1.
The store described no table of the merge requests kept (`merge_sent`, `merge_settled`), so none were counted.

```sql
with d as (
  select ro.work, ro.run,
    (select m.time from moments m where m.work = ro.work and m.place <= ro.at order by m.place desc limit 1) as t0,
    (select m.time from moments m where m.work = ro.work and m.place <= (
       select min(re.at) from returned re where re.work = ro.work and re.run = ro.run and re.at > ro.at)
     order by m.place desc limit 1) as t1
  from rounds ro join started s on s.work = ro.work and s.run = ro.run
  where s.cell = 'M2')
select (t1 - t0) / 2000 * 2 as secs_bucket, count(*) as n from d where t1 is not null group by secs_bucket
order by secs_bucket;
```
