# What a fork can establish about reading design files

For engineers checking #1441 and #1430. Keep this record until an installed reader has replaced these
probes with a recorded trial from the same round.

## What the records identify

W722, run 2, round 1 has one try. The program was Claude (`ran`, position 32). Its input
(`filled`, position 33) includes the whole tree from position 27. That is tree version 1
(`written` in order). The run's `basis` gives no tree version. Position 137 is already another tree.
Looking up the exact pair of block and position in `contents` gives commit
`6d8a73e89d9f77f2a16c2a61c43f7188b5363db7` and tree `de04b9e436f6f94a11d49923c29bb24263c64009`.

There is no project declaration reading for launch 15, which took the try (`moments`, place 32).
The first stored reading for this project belongs to launch 16. The recorded tree object occurs
once in the commit's directory list (`git ls-tree -r -t`), at `design`. The declaration in the commit
agrees. The stored flow for that round has its own file permissions and design format
(`flows.files` and `flow_files`, version `d711cac262db3c8e106790c8acbbe791de08549e`).
No current checkout is needed to establish the file contents.

## Choices the agent makes

W1430 asked ordinary forks of this round to repeat the return (call 11), or say what to do next
under the old and revised tasks (13 and 14). The answers were five entries, a heading search and
six file names respectively. Git lists all six as regular blobs in this tree. None of those answers
shows a new read.

Can the fork express its own selection and resume a short reply using the engine's distinction
between asking for tools and handing in an outcome? Try the revised task of call 14 from the
same point. Leave the choice of files and whether to ask at all to the agent. Ask for the
next return as text in an ordinary fork. Compare the selection with call 14. Reject the wording
if the agent hands in immediately, names no valid file or cannot use the request form.

Separately, give the same fork point a hypothetical partial reply for a file from call 14 with
the next line identified. Reject the continuation wording if no request resumes at that line.
This probe gives the name. It cannot show independent file selection. Neither probe gives file
contents or enables a tool. Both test the words alone.

The two probes in W1441 used the same revised task. The first returned five paths in
`tools.read`, the two principles files and the engine decisions on planning, items and host.
These are five of the six that call 14 named. It left out the engine decisions on observations.
The second got a hypothetical notice ending in `lines 1–40 · cut · next 41` for the host file.
It returned that path with `from` set to 41. Both pass the wording criteria. The difference in
selection is a reason to record the actual requests even when a fork names its next step.

## Checking the transport

Use a disposable hosted job with the CLI version recorded in W722's `measured.before` (2.1.334).
As in [the earlier fork trial](fork-before-compaction.md), the endpoint is a local stand-in.
Here it also supplies fixed model responses. The conversation and files are synthetic. Start
both forks in separate directories at the first answer of a session that went on to a second.
Reject either if the model request loses that answer, gains the second, includes a marker from
the original workspace or another file, or changes the source session or workspace.

For native Read, compare the lines in the tool result with those the next model request carries.
Try a file longer than the first read, a continuation and an unrelated file. A private directory
alone must never make an unrelated file available. For a reader in the engine, disable native
tools, ask for ranges by structured return and send text back on the same input stream. Require
the CLI to acknowledge each reply, the next request to include exactly those lines, and the
program to return the final answer. Neither test establishes production isolation or billing.

[First run](https://github.com/Ming-Research/wf-agents/actions/runs/49804123838).
Both programs exited 0. The job exited 1. The native call without a limit returned all 2,100
rows, so the request starting at 2,001 repeated the last 100. That disproves the probe's
assumption of an automatic cut at 2,000. The native results and the next requests agreed.
The unrelated read returned an error. In the stream case the CLI advertised only
`StructuredOutput`, acknowledged lines 1–40 and 41–50 and sent them in the next two requests.
The three results contained two requests and the final answer in order. Both forks kept the
first answer, excluded the later answer and both outside markers, and left the source unchanged.

Now give both paths the same 2,100 lines and explicitly limit the first native request to
2,000. Keep the same expected native ranges. Also check the stream with the ordinary opening
before its question, using replies that carry the same two ranges. Compare the text sent with
the next model request byte for byte. Try both with session persistence off for the fork.
Reject that setting if either loses the round, changes its source or cannot finish.
