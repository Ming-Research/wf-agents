# Observations sorted by hand: the reference for the architect's sorting

This record serves two things. It holds the data of the decision observations-are-an-inbox-emptied-at-every-wake, and it is the reference that a trial of the architect's sorting (section 7 of `flow/agents/rules/architect.md`) is compared with. Keep it while that decision cites it.

## How much was never handled

The counts below were read with `wf-agents observations --project <p> --limit 1` (observations no item that is not cancelled has taken in) and the same command with `--all`, on 2026-12-17:

- wf-agents: 1,249 of 1,920 observations had never been taken in or deleted (65%).
- Whitefoot: 1,441 of 1,827 (79%).

## One week sorted

Every observation kept from 2026-12-11 to 2026-12-17 was sorted: 735 of wf-agents and 438 of Whitefoot. Three Claude subagents outside the engine sorted them, one observation a line, into `wf-agents-1.tsv`, `wf-agents-2.tsv` and `whitefoot.tsv`. Each line holds six fields, separated by tabs:

1. the observation;
2. the day it was kept;
3. its kind;
4. `own`, whether the reporting engineer's item changed the part it is about;
5. the outcome: `ignore`, `join #n`, `taken` (an item had taken it in) or `new`;
6. a short reason.

The kinds are:

- F1, a fault a run, a log, a test or a measurement showed;
- F2, a fault inferred from reading;
- E, a notice of the engine or CI;
- D, a document or comment out of date;
- I, an improvement;
- P, a problem of the flow or the rules;
- R, a repeat;
- N, nothing to act on.

The join targets were judged against the items not ended on 2026-12-17 at about 20:00 UTC. Nobody checked the kinds against the observations' full texts.

| | wf-agents | Whitefoot |
|---|---|---|
| observations | 735 | 438 |
| taken in already | 301 | 327 |
| ignore | 235 | 56 |
| join an item not ended | 16 | 35 |
| new | 183 | 20 |
| repeats (R) | 140 | 123 |
| own = yes | 322 | 152 |

The subagents grouped wf-agents' 183 `new` observations into 84 items. That was too many, because they counted as `new` whatever no item held, untidy code and guesses included. The owner judged it so. The overseer then grouped the 183 by topic by hand, from their titles and the subagents' reasons, with nothing ignored. The table below is what the owner accepted as the level the architect's sorting must reach: in one week, about a dozen topics, each one item. The rules that came of it send untidy code and guesses at speed into the item of their topic, not into a debt item and a performance item of their own, so a sorting by them spreads those two rows over the others.

| Topic | Count | Observations |
|---|---|---|
| The architect's acts and queries say clearly what they do and why | 27 | O3486 O3521 O3522 O3576 O3851 O4103 O4375 O4702 O4705 O4728 O4857 O4792 O4811 O4898 O4812 O4873 O4067 O4070 O4303 O4900 O3673 O4031 O4814 O4891 O4914 O3630 O3748 |
| The architect's cell limit, and questions left to the owner | 12 | O4800 O4801 O4816 O4817 O4908 O4106 O3492 O4893 O3466 O4082 O4090 O4899 |
| `wait` gives the overseer an exact, quiet list | 8 | O3514 O3818 O3821 O3874 O3883 O3916 O4122 O4222 |
| Forks and prompt trials | 14 | O3657 O3661 O3672 O3674 O3675 O4108 O4151 O4407 O4452 O4885 O4882 O4894 O4909 O4694 |
| Long sessions, compaction and spend | 12 | O3815 O3824 O4019 O4025 O4029 O4030 O3917 O3920 O3853 O3471 O4091 O4092 |
| Measurement machines | 14 | O3637 O3638 O3639 O3663 O3703 O3704 O3754 O3935 O3993 O4018 O4023 O4071 O4086 O4094 |
| CI and test results say exactly what failed | 16 | O3490 O4227 O4274 O4808 O3702 O3984 O4830 O3801 O3802 O4097 O3594 O3531 O3692 O3713 O4093 O4101 |
| Loops, rework and gaps in the flow and the rules | 15 | O3671 O3929 O4020 O4024 O3475 O4114 O4234 O3588 O4027 O4115 O4881 O3732 O3744 O4884 O3829 |
| The owner's console | 12 | O4901 O4902 O4903 O4906 O3840 O4897 O3487 O3669 O4204 O4183 O3524 O4886 |
| Tests' fixed costs and CI steps grown slower | 19 | O4392 O3662 O3777 O4084 O4088 O4096 O4133 O4134 O4055 O4527 O3688 O3474 O3571 O3742 O3746 O4109 O4136 O4137 O4140 |
| Installing and running the engine | 4 | O3485 O4016 O3862 O3590 |
| Speed guesses to measure (the performance item) | 3 | O3720 O3721 O4507 |
| Untidy code and documents (the debt item) | 27 | O3505 O3540 O3561 O3572 O3579 O3609 O3626 O3766 O4083 O4117 O4153 O4164 O4169 O4201 O4598 O4618 O4626 O4648 O4494 O4538 O4550 O4551 O3552 O3565 O3729 O4616 O4650 |
