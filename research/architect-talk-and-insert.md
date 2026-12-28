# Checking recipients and adding lines to an item

This is the reading trial for the architect's tool descriptions in #2221. Keep it while those descriptions rely on it.
On 2026-12-27, O7226 asked for a directory of old messages and O7227 asked for current recipients and a way to
add lines without copying a block. W954 asked for conversation in runs 20329 and 20334 (calls 20333 and 20341).
The records open to a query identify the tools but hide the requests. They do not prove the targets or response sizes.
Two queries failed in W954 run 20311 (calls 20314 and 20319). Their outcomes give no error text.

W953 run 9004 round 1, which asked for act at call 9005 around the report of O7226, could no longer be forked.
A fork of the same session at run 9027 round 1 still had the earlier item read. It was asked to recover that
read, try the following words on the audit, check #2219 and #2221 together, add a line after line 3 of version 1
of the latter's background and explain the position in a reply.

> `look` — `{"messages":0,"sender":"architect","recipient":"owner","since":0,"before":1797593760000}` lists your project's messages including ended items. Roles optional, UTC milliseconds since inclusive, before exclusive. Copy next even on empty pages. `{"item":721,"part":"recipients"}` gives roles open to you and latest message number, not a read mark.
>
> `act` — For a change, `"insert":{"block":"background","version":2,"after_line":3,"text":"..."}` adds lines after a physical line counted from one. A changed version or missing line refuses the batch.

The fork reported seeing `[{"item":698,"part":"talk"}]`. It reported architect to owner messages 1, 3, 4, 6, 8,
11, 13, 15, 16 and 18, the others in the opposite direction, with no actor kept through 15. This is a lead for
comparison with original rows. The fork could neither read the store nor execute the proposed views.

It asked for the filtered directory, continued even on empty pages, and put both recipients parts in one look.
It chose block background, version 1 and after_line 3, counting blank lines. It understood refusal of the entire
batch and distinguished the sender's read position from the other party's. It could not infer a stale-send rule.
The existing talk rule still applies. A later message alone does not invalidate a position already read.

## Numbered text and request sizes

The wording trial on W953 run 9034 round 1 used two recipient views in one request, asked for a role-filtered directory,
and copied the numbered-text continuation for version 6. Given the target phrase only on that continuation, it chose
line 3 and version 6 for the insertion. It said to continue on an empty directory page with a next request and to read
and locate the target again after a stale-version refusal. The responses were sketches and the fork made no writes.

In a read-only query on the installation for W2221, version 1 of `background` was 1,609 bytes. Using the same text,
the same reason and the addition `包括已结束的条目。` after its third physical line, the compact JSON envelope containing
`tools.act` was 1,745 bytes with `change.write` and 172 bytes with `change.insert`. These are serialized request sizes
with the same real input, a difference of 1,573 bytes. Neither request was sent. The count excludes the read needed to
locate the line and the receipt, so it does not measure the total exchange.

For the installed comparison, take the same real list of two to ten own items at a fixed state, request one latest
conversation page per item and one look with those recipients parts. Compare every role and latest talk number
against the records. Count tool returns and UTF-8 bytes of complete responses including headings and continuations.
Report both totals and differences. Claim a saving in either only for a positive difference with complete answers.
The engineer could read only its own live conversation and could not retrieve the architect's complete old replies or
run the new handler on the installation. The paired live receipt counts and response byte totals are still unverified.
Include the complete numbered read and any continuation when comparing the combined read and write for an insertion.
Keep the directory comparison separate. Compare all pages for a closed interval of past activity with the original
role pairs, item and message numbers and times over the same range, including ended items. Record gaps explicitly.
