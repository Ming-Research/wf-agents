# The texts agents are sent

How a change of a project's guide, constitution, rules, cells' tasks, tools' words or review lists is judged before it
merges. Built, but for the last section.

## The problem

Each addition to such a text looks fine to whoever approves it, and together they are paid for in every round: one
project's guide grew from 12K to 33K characters. The owner cannot read every change, and forbidding changes is no
answer. So an agent that did not write the change judges every one, and the owner sets how large each text may be.

## What a project declares

The declaration (`wf-agents.toml`) gives each such text the most characters agents may be sent of it:

```toml
[protected.ceilings]
"AGENTS.md" = 3900
"flow/engineer/cells/I1.toml" = 5200
```

Each path is one of `[protected] paths` or under one. A path is one ceiling, so agents that read different texts are
given different paths, and a cut in one text makes no room in another. A file no ceiling covers is protected as before.
The engine reads the ceilings from main's declaration, so a work is never judged by its own.

What counts is what agents are sent: the whole of a file, and of a TOML file its values that hold a space. Those are
words. Comments, keys, names and numbers do not count. A path whose values with a space are not words for agents, such
as a list of commands, is given no ceiling.

## The rule

| The change | It merges |
|---|---|
| changes only words or comments, and its path stays at or under the ceiling | on the code review's pass; nobody is asked |
| takes a path over its ceiling, or changes a ceiling | on the owner's yes to the question `agent_texts`, which no architect can answer |
| changes anything else of the file too, such as what a cell watches | on a yes to `protected_files`, as every protected file |

Every one of them is reviewed, a change that makes the text shorter too. A change of words over the ceiling waits even
where it cuts, since the path is still over. A change with no reason, or one that was turned down, never merges on the
review alone. The total is what main holds now with the work's change, so works that merged meanwhile count. Works that
merge together in one lot or batch are each counted alone: together they may go over, and then the next change waits.

## Who does what

1. **The author** says why in `protected_changes`, as of any protected file, and what the declaration asks it to say
   (`[protected.say]`). A return that says nothing is sent back.
2. **The engine** counts. It lists the changed files with their reasons in the datum `protected_reasons`. A changed text
   stands there with the characters it adds or cuts, and the list then ends with the questions the review answers.
3. **Someone tries the words** before the review passes them, a cut as well as an addition: the new words beside the old
   on the round that showed the need, and then a fork asked which of them is unclear, unneeded or can be read another
   way. Words that reach an agent in a message (a cell's task, a datum) the work's engineer tries with the tool `fork`.
   Words a session begins with (the guide, the rules, the tools) stay as they were in any fork of it, so they need new
   sessions, which no work can start: the architect adds an outside item on which the work depends, and the overseer
   tries the words of the work's branch and writes what it found in `outside_step`. Where a change has no such result,
   the review sends it back.
4. **The code review** already watches that list and already judges in a session of its own. It answers the questions and
   writes each failure as a point in `review`. The check before a merge, and the entry to a batch, do not pass until the
   review has dealt with the latest list, so a new reason or a new count is judged again.
5. **The owner** is asked only as the table says. The question shows each file's reason, its change, the total and the
   ceiling.
6. **Each day** the overseer tells the owner what `wf-agents texts` says: each path's size, its ceiling, how much it
   grew, and the commits that changed it. The command reads git alone, so a change merged outside the engine shows too.

The review's questions were themselves tried on December 31: fresh reviewers sent back four real changes of a guide and
a change of tools' words, none of which gave a trial; they sent back two made-up changes whose cut had dropped a limit,
which its author had not seen, and passed a clean cut of a repeated rule. The wording was changed once by what forks of
the reviewers found unclear.

## Why it is built so

- No new cell. A cell of its own would put two more blocks into the form of every return of the engineer and the code
  reviewer, in every work (principles one-form-of-return-for-a-session and locate-and-price-the-fix). The code review
  is already an agent that did not write the change, and it can read recorded rounds with `query`.
- The questions stand in the engine's list and not in the review's task, because the list is sent only to a work that
  changes such a text. Every other work is sent nothing more. The cost is that the code review judges two things in one
  round. If its passes let bad texts through, a cell of its own is the next step (principle focused-judgment-alone).
- The owner's question has its own name, because who may answer a question is known by its name.
- Counting starts git twice for a ceiling, and twice more for each of two commits where main has moved. It happens only
  where a file under a ceiling changed, at the end of a round and at a check.

## What is left: texts made by code

A tool's result, the summary of a log and the entries of the design tree are made by code, so a change of the code
changes what agents are sent and no file under a ceiling.

They need no second rule. For each such text the project keeps a sample in the repository: fixed inputs, and the text
made of them. A test makes the text again and fails where it differs from the file. A change of the code then has to
change the sample, and the samples' directory is given a ceiling, so the rule above judges it: the reviewer sees the
text before and after in the sample's change.

What is left is to choose the samples: one recorded input for each kind of tool result, for the summaries of failed
tests and logs, and for the entries of the tree. A pull request merged outside the engine passes no check of these; only
the daily report shows it.
