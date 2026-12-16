# Reissued queries in driver batches

The driver can offer the same missing query result twice while handling one event.
This record gives the driver and SQLite checks that located the duplicate for #1381.

| Check | Result |
| --- | --- |
| The #1376 comparison changed only whether the cell takes a work slot. | The slotless cell gave each missing call once. The slot-taking cell gave each of two calls twice on resume and gave the remaining call twice after the first answer. [Comparison CI](https://github.com/Ming-Research/wf-agents/actions/runs/49737875158) |
| The #1381 regression asked for two SQL queries on a slot-taking flow, saved both original answers while paused, and reopened the same store. | Both completion records survived and both result texts were absent. The assertion comparing the resume and first-answer batches failed with exit 101 at the third todo in the resume batch. [Regression CI](https://github.com/Ming-Research/wf-agents/actions/runs/49739243892) |
| The driver still scheduled slots, but the diagnostic commit omitted already answered halt IDs from the scheduler's output. | The regression passed. Both queries were still offered on resume, the remaining query was offered after the first answer, and the round began once the last answer arrived. [Isolation CI](https://github.com/Ming-Research/wf-agents/actions/runs/49740060308) |
| The candidate coalesced recovered calls only when the driver finished assembling a batch, using work number and halt ID. | Four driver tests passed. The expanded regression also checked that the scheduler alone can offer the missing query on a later slot change and that a late duplicate answer leaves the accepted text in place. [Candidate CI](https://github.com/Ming-Research/wf-agents/actions/runs/49740064188) |

The event first walks the work with a free slot. Missing result text makes the
engine offer the original calls before recording a round. The slot scheduler
then sees that the work can still take a slot, walks it again, and offers the
same calls. The isolation check removed just the scheduler's offers and
confirmed its contribution. Suppressing recovery in the scheduler would
drop calls when only the scheduler walks a work.

These tests count todos returned by the driver. They supply result events
directly, so they do not count SQL executions by the service.
