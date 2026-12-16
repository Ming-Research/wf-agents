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
