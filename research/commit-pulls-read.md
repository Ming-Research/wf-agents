# Which pull request GitHub says a commit of main came in by, read on 2026-12-03

Whom it serves: the reader of `read_pulls` and `pulling` in `crates/carry/src/host/github/gh.rs`, and whoever next
asks how the engine tells a commit of main that came in through the flow from one that did not. It is kept until the
engine reads the real GraphQL answer and a test holds that answer (see "What is not read").

## The question

For a first-parent commit of main, does GitHub give the pull request it was merged by, for each way a pull request
merges, and none for a commit pushed with no pull request?

## What was read

`GET /repos/Ming-Research/wf-agents/commits/<sha>/pulls`, GitHub's REST answer to the same question that the
GraphQL field `Commit.associatedPullRequests` answers, with no token (the repository is public), keeping `number`,
`state`, `merged_at`, `merge_commit_sha` and the base and head branches of each pull request listed:

| Commit | How it came in | Pull requests GitHub lists |
|---|---|---|
| `276fde63d4ed786a29afd909e8a19719d279ee59` "Draw the console's lights at thirty frames a second at rest, … (#604)" | a pull request squashed by a person | #604, merged 2026-12-01 04:07:12Z, `merge_commit_sha` = the commit, into `main` |
| `f5fa2fb875a9b7bac3b207ac6b8a00c1acc3f98d` "Merge pull request #590 from Ming-Research/page-principle-without-the-yes" | a merge commit | #590, merged 2026-11-30 18:49:44Z, `merge_commit_sha` = the commit, into `main` |
| `104829ad39d065e6b9a93cd5fe899b6230f15f15` "Work W616 (#592)" | a pull request the engine merged (squash) | #592, merged 2026-11-30 19:33:27Z, `merge_commit_sha` = the commit, into `main`, head `work-616-26e0fade` |
| `9ef6f62e947b6afce7912da39c4340678b41bace` "Start wf-agents anew: …" (the first commit) | no pull request | none (`[]`) |

So the association holds for a squash, for a merge commit and for the engine's own merge, and a commit that came in
by no pull request has none. Of the 420 first-parent commits of the local `main` on this day, every one but the first
has `(#<number>)` or `Merge pull request #<number>` in its subject: no direct push to main was found in them.

## What is not read

- The GraphQL answer itself: reading it needs a token, which the engine's GitHub App has and this work's tools have
  not. Its shape in the tests (`data.repository.c<n>.associatedPullRequests.{pageInfo.hasNextPage, nodes[].{number,
  merged, baseRefName}}`) is GitHub's documented one, inferred. Any answer that lacks a part of it is a failure the
  engine says, never a commit with no pull request.
- The association for a rebase merge, and how long GitHub takes to tie a commit to its pull request after a merge. The
  engine asks again, for five minutes after a commit was made, of a commit it was told no pull request for, so that a
  delay shorter than that is not read as a commit outside the flow. Confirm both by reading, with the engine's token, a
  commit the engine merged a minute ago.
