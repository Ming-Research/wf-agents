# What a fork can establish about reading design files

For engineers checking #1441 and #1430. Keep this record while `decision
isolated-forks-read-the-design-tree-through-the-engine` cites it. Add here the result of a recorded trial from the same
round once an installed reader has run one.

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

The two probes in W1441 (`fork_runs` calls 1 and 2) used the same revised task. The first returned five paths in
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

[Second run](https://github.com/Ming-Research/wf-agents/actions/runs/49804488754).
Both programs exited 0 and the job passed. The script and the disposable workflow can be
read at commit `9cecac7df5180a93cb6be13b81e28932086a9d70`. Each method passed the source
and history checks. The native results and the requests to the stand-in had rows 1–2,000,
then 2,001–2,100, then no rows for the unrelated file. Its result said the read failed.
The stream returned an opening, two read requests and the final answer. The CLI echoed
both ranges, and the next model requests contained the exact two reply texts. The code
checked each numbered row in order. It compared full text at the model endpoint. Its check
of the CLI acknowledgements extracted only the row numbers.

## Checking the complete receipt

Do the CLI acknowledgements preserve the full reply, including the range, file text, cut
notice and next line? Repeat the stream trial with these parts in each message. Compare
the decoded text of the user messages on standard output with the sent messages in order.
Keep the comparison at the endpoint as a separate check. Reject the transport if either
differs. Reject the check if changing a word of the acknowledged body or removing the
continuation notice while retaining every numbered row still passes.

[Complete receipt trial](https://github.com/Ming-Research/wf-agents/actions/runs/49807578352)
at `1346d9235cd3defabf0946cd769e9d80281bb7c6` passed. Claude CLI 2.1.334 exited 0.
All four user messages matched in order after decoding the JSON and comparing the UTF-8
bytes of the text. They were the opening, the question, lines 1–2,000 with a continuation
notice and lines 2,001–2,100 with an end marker. The stand-in received both complete
reply texts. The comparison rejected a changed body word and a removed continuation
notice separately, with the row numbers unchanged in both cases. These controls test
the trial's comparison. The engine's reader still needs its own negative tests.

## What to use

Use the stream. Native Read keeps the file tool familiar, and it refused the unrelated
file in both runs. One refusal cannot establish which other files the CLI can reach.
Native Read also needs a copy of every file it might read and a way to interpret the CLI's
rendering of each result. With the stream, only the engine selects bytes from Git. It
can check the requested path against a closed list before it sends any bytes. It can tell
the agent where to continue and verify each echo without interpreting a rendered file.
The trade is a different tool list and request form in the new fork. It can show what
an agent chooses with that interface. It cannot establish how it would use native Read.

The [CLI reference](https://code.claude.com/docs/en/cli-reference) describes
`--replay-user-messages` as an acknowledgement. Keep that distinction in a real run.
An echo alone proves neither a further model call nor what the model used. The tests
above could also inspect the other end of the connection because the endpoint was a
stand-in. The [hooks reference](https://code.claude.com/docs/en/hooks#pretooluse)
describes file mentions that can add text without a tool call. Both runs disabled
those mentions and used a fresh working directory without project settings. The
agent's only advertised tool in the stream case was the structured return.

The ordinary forks used the installed engine. The hosted trial used a synthetic
session with a real CLI and fixed responses from a local endpoint. It exercised
neither the engine's reader nor an account. An installed trial still needs the
actual requests, replies, return and spend from W722. Compare its request history
with the files at the recorded tree and its return with the entries accepted there.
Report any omissions. No particular file count makes a trial successful.

## Whether another CLI version keeps the isolation

When this was asked, the engine refused every CLI but 2.1.334. The question for #1758 was: on the installed version
(2.1.355) and the latest one, does the engine's isolated fork still complete, and can what the engine checks in the
stream tell that nothing but the sent texts was added to the model's request? [fork-design-reads.py](fork-design-reads.py) runs the fork's arguments
against a local stand-in, with traps that must not reach a request: a file only mentioned by `@path`, a file read by
the source session and changed since, and memory files. Reject "the stream checks are enough" if a control that does
add a file (mentions left on) passes every check the engine makes. The script also kills the program at its first
report and counts the requests that reach the stand-in: reject "a refusal there costs nothing" if any does.

Results. The workflow that ran the script is at commits `108feec8a20f369a43db671da0ec8ea6e97df2db` and
`b3429e3cba960600239376103ee888de01d21a1c`; the script takes the program's path and the name of the credential
variable, given a made-up value.

- [First run](https://github.com/Ming-Research/wf-agents/actions/runs/51159992371): Linux, an API key, CLI 2.1.334,
  2.1.355 and 2.1.356. [Second run](https://github.com/Ming-Research/wf-agents/actions/runs/51160373841): CLI 2.1.355
  on Linux and macOS, with an API key and with a subscription token's variable.
- With the engine's arguments, every run finished the exchange: the four echoes equalled the sent texts, the only tool
  advertised was `StructuredOutput`, no planted marker was in a request and the source session was unchanged. 2.1.355
  and 2.1.356 add reminders of their own to requests (the environment, the date, tokens left, and a note that names
  an `@`-mentioned file without its content).
- Control, file mentions left on: the two mentioned files' contents were in the requests, while the echoes, the tool
  list and the sequence of stream events compared (2.1.355, first run) were as without them. So the engine's stream
  checks cannot see such an addition: "the stream checks are enough" is rejected.
- Only the mention traps have a control that shows they can fire. The changed file, the memory files and the
  `AGENTS.md` files appeared in no run, the control included, so their absence shows little.
- Killed by the script as soon as its first report was read, the program sent the stand-in no request in 70 of 70
  starts. The engine stops a program less directly than the script, which was not measured.
- Not covered: a real account and the service's own switches, a real recorded session, the engine's hooks in
  `--settings` and the other variables the engine sets beyond the two in the script.

## Rehearsing on the recorded session

Can the installed CLI resume, against the stand-in, a session an older CLI recorded, from a copy of its one file alone
in a new directory of settings? Reject it if the copied run cannot finish, lacks the history up to the cut, holds
anything after the cut or a planted marker, or changes the recorded file.

[Third run](https://github.com/Ming-Research/wf-agents/actions/runs/51161261216), of the workflow at commit
`255e4a027c27be2779831badeb20254fb5002a2a`: a synthetic session recorded by 2.1.334 and resumed by 2.1.355, on Linux
and macOS with a made-up subscription token. The copied session met every criterion on both, as did the resume in the
original directory. The control with mentions on still put the mentioned files' contents in the requests. A real
recorded session, which is larger and may have been compacted, was not tried.

## The cut and a proxy in the rehearsal

Does a copy that ends at the cut, followed by one marker message, show whether the program honours the cut? Reject it
if the marker is in a request with the cut given, or absent without it. And does a proxy setting take the program's
requests for 127.0.0.1 away from the stand-in?

[Run](https://github.com/Ming-Research/wf-agents/actions/runs/51162267439), of the workflow at commit
`994d9c6173bdd35539c62b0253bede544bf724d0`, on Linux and macOS, 2.1.355 resuming a session of 2.1.334. With
`--resume-session-at` the marker was in no request; without it, it was. With `HTTP_PROXY` and `HTTPS_PROXY` naming a
port nothing listens at, no request reached the stand-in; with `NO_PROXY=127.0.0.1` added the run finished. A copy
whose recorded lines had been rewritten with a space after each separator was not found by the program
("No conversation found", [run](https://github.com/Ming-Research/wf-agents/actions/runs/51162049462)), so the copy
keeps the recorded lines byte for byte.

## What the engine's rehearsal uses

The engine rehearses each isolated read on the recorded session, not on one a trial makes: the fork it is about to
start resumes that file, cut at that message, perhaps under a newer version than recorded it. A synthetic session
would show neither. The price is that the engine reads the program's session file, whose format the program does not
document; it refuses a file of another shape before anything is spent. `research/fork-design-reads.py` is what the
runs above ran, and stays with them.

## The built engine code with the real CLI

Does the engine's rehearsal pass with the installed CLI? A temporary test ran the built code on macOS with 2.1.355: the
CLI recorded a session with a tool use against a stand-in, and the engine rehearsed and forked it. The
[first run](https://github.com/Ming-Research/wf-agents/actions/runs/51167164475) was refused: the request listed
`DeferredToolPlaceholder` beside `StructuredOutput`, though the program's own start report listed the return alone.
[By model](https://github.com/Ming-Research/wf-agents/actions/runs/51168001650): with `claude-sonnet-5-5` and
`claude-opus-5-5`, not `claude-sonnet-4-6`, requests list that entry, a reserved placeholder for deferred tool
loading; with `ENABLE_TOOL_SEARCH=false` none does. The engine sets that variable for an isolated fork, so the return
stays the one tool the check allows. The research runs above used `claude-sonnet-4-6`, so they could not show it.

## A reply of 256 KiB

Does the installed CLI echo a reply of about the largest size the engine now sends, 256 KiB, and send it to the model
whole? Reject the bound if an echo differs from the sent text or the next request does not hold the reply byte for byte.

[Run](https://github.com/Ming-Research/wf-agents/actions/runs/51279288464), of the script at commit
`69b2e608471f08414a3372f813c104a04a6f599f` with CLI 2.1.355 on Linux and macOS: two replies of 261,800 bytes each were
echoed as sent, and the last request held both whole. The model was a stand-in, so this says nothing of what a model
makes of a reply this long, or of its price.

