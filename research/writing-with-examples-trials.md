# Trials of the owner-reading words: readings and samples as received

For #1474 and its reviews. These are the whole texts of the readings and samples that `writing-with-examples.md` summarises. Keep this file with it, until the owner-reading words in `flow/agents/return/return.toml` next change.

The words tried are the new `[outputs].owner_reads` text (170 words) and, for plans, the new `plan_owner` words (23 words), as in `flow/agents/return/return.toml` and `flow/engineer/blocks/plan/plan_owner.toml` on this branch.

Kinds of trial:

- **Fork** (A1 to A4): `fork` of a round of this work on Claude (account `mbbill`, model `claude-sonnet-5-5` or `claude-opus-5-5`). The fork holds the round's real session. Each cost between $0.07 and $0.13 and read 99% of its first request from the cache.
- **Other program** (B1 to B6): a read-only Claude subagent outside the engine, given the new words, the original text of the round and its facts in the prompt. Not a fork: it did not see the round's real input. Used where the original round ran on Codex, which could not be forked (account usage limit until 23 December, O4882; or a later attempt followed the round).

Originals compared against: the real text a round handed in, read from the engine's `contents` records (W1454 plan_owner v260, W1186 plan_owner v302, #1386 background v305, #1387 background v4, #1282 plan_owner v275 with d1_questions v277 and v285 and background v4). The W954 2370/1 and 2800/1 outputs themselves could not be read back; the items' stored texts above stand in for them.

## A. Forks on rounds of this work (Claude)

### A1. Verdict round, W1474 run 223 round 1 (T1, `review_ok`), carrier block `review`

## Reading

1. "Leave out how a change is carried out: the code that does it (its files, types, functions and calls), its steps and their order, and its tests." 可以读成禁止在 `review_ok` 的 why 里写文件名，与任务要求“按编号回答、写明检查了什么”冲突。我的读法：这句禁止的是把“改动怎么做”写给主人，不禁止写被审查的文件。审查的对象就是这些文件，不写文件主人就不知道 yes 说的是什么。但文字本身并没有分开“改动怎么做”和“被审查的文件”，一个更严格的读者会删掉文件名。这是这段新文字里我唯一觉得有真实风险的一句。
2. "Where the matter is something the project's users write or run ... show the smallest real case in a code block." 审查的对象是给 agent 的文字和配置，不是项目使用者写的程序。我读作“不适用”，只在某一点确实取决于一段配置或命令时才贴。
3. "Give only what the reader needs ..., and say each thing once." 和“按编号回答每一问”可能相撒：某一问没有发现也要答。我的读法：每一问仍用一句答，其中重复的内容不再重写。
4. “标为示意”、“设计用部件、收益和代价讲”在代码审查里基本用不上，我不读出冲突。

`review` 块不是“the owner reads it”的块，所以我读为这段新文字只管 `review_ok` 的 why，不管“每一点说明在哪里、改什么、依据什么”的要求。如果它也管 `review`，第 1 条的冲突就真实存在。

## Sample

**`review_ok` 的 why（yes），按新文字写：**

1. 代码与计划一致：只改了 `flow/agents/return/return.toml` 里共用的主人阅读要求（170 词）和 `flow/engineer/blocks/plan/plan_owner.toml` 的一句说明（23 词），没有多余改动。
2. 构造：共用一处、计划一句，没有重复定义。
3. 没有遗漏同类位置：搜索旧写法，只在 `return.toml` 找到。
4. 没有给检查加例外。
5. 受保护文件的改动都是本项要改的，`architect.md` 与主线相同。未完成的：审查轮、提问轮、I1 轮只做了文字读法，没有试写。

写法上的变化：按新文字，我把原来“查找了 `flow`、`docs`、`design` 里的哪些旧句”的搜索过程和计数方法压成一句结论，去掉了搜索的步骤。文件路径和词数仍然保留，因为没有它们 yes 没有所指。

**前两个点：**这一轮我的结论是 yes，没有点，按任务要求 `review` 留空，所以没有真实的第一、第二个点可写。下面是示意（没有对应的真实发现，只展示格式）：“`flow/agents/return/return.toml` 第 56–63 行：“Leave out ... its files”会让审查结论的 why 丢掉所指的文件；请在括号前加“被审查的文件除外”。依据：验收第 7 条。”这一点仍会写文件和行号、要改什么和原因，因为 `review` 不是主人读的块，按我的第 1 条读法新文字管不到它；如果它管到，我会不确定该不该省去这些，并会先保留。

### A2. Plan review round, W1474 run 218 round 1 (P1, `plan_ok`), carrier block `plan_review`

## Reading（试读，不改本项任何内容）

1. “Leave out how a change is carried out: the code that does it (its files, types, functions and calls), its steps and their order, and its tests.” 这句与审查规则会有冲突。审查规则要求每一点写明在哪里、要改什么、为什么、依据是什么，而审查一份计划时，“在哪里”和依据常常就是文件、测试名或代码行，例如 `crates/context/src/message.rs:846`、`acceptance` 第 5 条。我的读法是按标记来分：本 cell 返回的块里，只有 `plan_ok` 标了 (the owner reads it)，所以这句只管 `plan_ok` 的 why。在 why 里，我不写文件路径、行号和测试名，只写计划的部分（`acceptance` 第几条、`plan_agent` 第几步）和结论。`plan_review` 没有这个标记，仍照审查规则写明文件和依据。不确定的地方是：主人在页面上也能读到 `plan_review`。如果把“what the owner reads”读成主人能看到的一切，审查点就不得不丢掉位置和依据，与审查规则相反。所以我不这样读。
2. “Where the matter is something the project's users write or run, … show the smallest real case in a code block, with what it does now and what it should do” 可以有两种读法。本项讨论的是发给 agent 的文字，也就是 flow 文件里的话。这些话是主人配置的，算“使用者写的东西”，但也是项目自己的实现。我的读法是：被审的那句文字本身可以当作真实例子引出来；但在 verdict 的 why 里，只在某一点要靠那句原文才说得清时才引。“现在怎样、应当怎样”在审查里读作“计划现在这样写、应当改成什么”。
3. “mark a case that did not run as a sketch” 在审查里也有对应。说明某条验收标准挡不住错误时，我会举一份按现有标准也能通过的假想稿件，这份稿件没有实际跑过，我会标为示意。
4. “Give only what the reader needs to see the problem and judge the choice” 要换个对象来读。verdict 判断的不是一项选择，而是计划要不要改。我读作“只写判断这一点成不成立所需的内容”。这与审查规则中“说明依据”不冲突。
5. “Explain a design by its parts and what each choice gains and costs” 没有冲突。审查第 4 项判断选择，正好需要得失。

## Sample

本轮最后一次看到的计划（`plan_agent` 第 8 版、`plan_owner` 第 7 版），verdict 是 yes，没有审查点。按新文字写的 `plan_ok` why：

> 1. 无。2. 无：逐个核对过各步骤由谁执行。收到共用写作要求的是 15 个由 agent 执行的步骤，与计划所列一致；由引擎执行的步骤不跑 agent，收不到。3. 无。4. 无：“约 20 个”已更正为 15 个，选项和推荐不变，可以接受。

与原来交回的 why 相比，这一版去掉了 `flow/*/cells/*.toml`、`kind`、`outputs` 和各个引擎步骤的编号，结论不变。主人仍能看出核对了什么、结果如何。

yes 没有审查点，所以下面用本会话第一轮审查的前两点（当时的第 3、4 点），照新文字的读法重写。`plan_review` 不带主人读的标记，所以位置和依据照旧保留：

> 3. 在哪里：`acceptance` 第 5 条。要改什么：补上背景合格标准里的三项：(a) 设计选择用部件、收益和代价讲清；(b) #1282 不贴 Lean 证明，用 Whitefoot 程序说要保证什么，再用平常的话说前提；(c) 只写判断所需的内容，拿原轮交回的原文对照。为什么：现在的第 5 条挡不住背景已记录的失败稿。示意（没有跑过）：一份只列出“只在检查器里推迟”和“提前到分析阶段”两种做法、不讲得失的 #1186 试写，按现在的第 5 条能通过；按补上 (a) 的第 5 条就不能通过。依据：背景第 2 版“怎么验证”一节，以及第一版试写篇幅是原计划几倍的记录。

> 4. 在哪里：`plan_agent` 第 5 步和 `acceptance` 第 7 条。要改什么：加一个写过 `protected_changes` 的 I1 原轮，先问它怎么读新文字，再看试写的理由是否仍写明文件、各步骤收到的文字和原轮。为什么：新文字要求不写实现的文件，I1 也会收到它。而主人判断受保护文件的改动时，靠的正是理由里的文件名和步骤名。依据：`plan_agent` 第 4 步已指出这项风险，但第 5 步和第 7 条都没有核对。

两点都仍写明了在哪里、要改什么、为什么、依据是什么。新文字带来两处变化：第 3 点多了一份标明“示意”的假想稿件；第 4 点保留了 `protected_changes`、I1 这些名字，因为它们是 flow 的组成部分，不是实现项目的代码。新文字没有让我删掉其中哪一点。

### A3. Question round, W1474 run 220 round 1 (Q1, `more_words`), carrier block `q1_words`

## Part 1, Reading

1. "Where the matter is something the project's users write or run ... show the smallest real case in a code block." I could read it as asking for a code block in every question. `more_words` is about the wording of an instruction the system gives its agents, which no project user writes or runs, so I read the sentence as not applying and show no code block. I could also read it as asking me to quote the 170 added words; I would not, since the owner sees the words in the background and quoting them again breaks "say each thing once".
2. "Leave out ... its files, types, functions and calls" and "name nothing the owner would have to look up (a file, setting, variable, command, design-tree entry)". They agree: I describe the two duplicate sentences by what they say ("everything the owner reads is in the owner's language", "the plan's language half-sentence"), not by file or section.
3. "for a programmer who knows what the project is for but has not read its code" against "write for an owner who does not know the system's inner names". I read both as holding: write for that reader and explain a term in half a sentence at first use. Hence "agent step" and not "cell".
4. "Give only what the reader needs ... and say each thing once." It could push me to drop `follows`, or the first sentence of `ask`, because they overlap with `does` or with each other. I read it as removing repeated content (a figure stated in `ask` and again in `follows`), not the slots the question rules require: `ask` opens with what is decided and what it affects, and every option has `does` and `follows`.
5. "Explain a design by its parts and what each choice gains and costs." It agrees with `follows` (what the owner gains and pays). No clash.

## Part 2, Sample of `more_words`

ask: 要决定的是：给 15 个写主人读的文字的 agent 步骤各加约 130 词的共用写作要求时，要不要同时删去已有的重复文字；这决定每个步骤每次收到的字数。设计树的原则要求给 agent 加一句话就在别处删去同样多的字，直接采用会与它相反。

option 1
- does: 只加新要求，不删已有的重复文字（架构师规则里“主人读的一切都用主人的语言”一句，和计划说明里的语言半句）。
- follows: 15 个步骤每次多约 124 词，与那条原则相反。架构师那句还管观察、谈话、留言和改动理由，共用要求到不了这些，保留它不丢覆盖；不用重新试读。

option 2
- does: 同时删去这两处重复的文字，只留共用要求里说的。
- follows: 少约 45 词，仍没抵平新增的字数。架构师那句里共用要求覆盖不到的部分会丢；改它与背景“只在冲突时才改”相反，还要重生成页面副本并再用原轮试读。

recommends: 1; waits: no.

## What the new words changed

- The `ask` is two sentences (what is decided and what it affects, then which principle it goes against). Before, it also carried a parenthesis correcting my earlier count ("about 20, wrongly"), a repeat of the 124 figure and a statement that engine steps get nothing. That was history and repetition; I would keep the 15 and drop the rest from the question.
- The 124-word figure is now in `follows` of option 1 only; the 45-word saving is in option 2 only. Each is said once.
- No code block, for the reason in reading 1. Nothing else changed: the options, the recommendation and `waits` stay.

### A4. I1 round that wrote `protected_changes`, W1474 run 225 round 1, carrier block `evidence`

Part 1, Reading

1. "for a programmer who knows what the project is for but has not read its code". The reader of `protected_changes` is the owner, and what the owner is asked to judge is a change to words an agent is sent. I read the reader as someone who needs no explanation of the code, but who still needs the file path and the names of the cells, because those are what the project's rule asks me to name. I would not drop a path or a cell name for being "code".

2. "Leave out how a change is carried out: the code that does it (its files, types, functions and calls), its steps and their order, and its tests." This is the sentence that could clash with the `protected_changes` rule. The rule needs the file, the words sent, the cells, the real round and how the words were tried. I read "its files" as the files of the code that carries a change out, not the protected file the reason is filed under. For a change to the flow's words the words themselves are what is judged, so the file stays as the heading of the reason. I read "its tests" as the tests of the change's code. How the words were tried is a different thing: it is an account of which rounds were read, by which program, and what did not run. I keep that account in plain terms and leave out commands, CI job names, test names and the order of my own steps. Where the diff already shows the exact words, I do not repeat them beyond the few that make the point.

3. "show the smallest real case in a code block, with what it does now and what it should do". The matter here is the words an agent is sent, not a program, a query or a command the project's users write. I read the sentence as asking for a block only where the matter is something users write or run, so I show no code block. I give the fault as a quoted sentence of the old plan instead, and say what the new words ask for.

4. "mark a case that did not run as a sketch". The trials of the new words did not run as forks of the original rounds. I read this as asking me to say so plainly, and I do, in the trial sentence.

5. "Give only what the reader needs ... and say each thing once." I read this as no reason to drop any of the four things the project asks for. Each is said once: the cells in one list, the fault once in the real round, the argument for each sentence once.

6. "for a programmer who ... has not read its code" together with "Explain a design by its parts and what each choice gains and costs". For a change to words, I read "design" as the words' parts (the reader, the case, the design, the leave-out, the length limit) and the cost as the extra words sent to each cell.

Part 2, Sample (the reason I would hand in under `flow/agents/return/return.toml`)

`flow/agents/return/return.toml`

改的是 `[outputs].owner_reads`：约 40 词换成约 170 词，其余字段不变。旧的两句只管语言、英文术语和图。新的几句另加五件事：读者是懂项目用途、没读过代码的程序员；项目使用者写或运行的东西（程序、query、命令、配置）用代码块给最小的真实例子，写现在和应当的结果，没跑过的标为示意；设计用部件、收益和代价讲；不写改动怎么做（代码、步骤、测试）；只写读者所需，每件事只说一次。

**哪些 cell 收到。** 这段话随“What this cell returns”的列表发一次，发给写“主人要读”的块的 agent cell，共 15 个：engineer 的 R1、D1、Q1、Q2、I1、P1、P2、T1、T2、T3、T4，study 的 R1，architect 的 L1、K1、P1。M1、M3、S1 和 study S1、architect P2、S1 是 engine cell，收不到。

**真实轮。** W1186 第 41 次运行第 1 轮：计划里只写“汇合前和无绑定启动后，除法和调用前提都错误地得到了证明”，读者看不到是哪段程序。W1454 第 32 次运行第 1 轮：用文字列出 Git 丢文件的几种情况，没有读者能跟着走的例子。旧的两句对这两样都没有要求。

**为什么每句都不能删、不能更短。** 这是按作用论证，没有逐句删去的对照试验。“读者是没读过代码的程序员”排除只有写计划的人才懂的概括。“项目使用者写或运行的东西用代码块给最小的真实例子，写现在和应当的结果，没跑过的标为示意”正是两轮缺的。“设计用部件、收益和代价讲”保证取舍有得失。“不写改动怎么做”把实现细节挡在主人的文字之外，较早一版的计划正是因为没有这一句而写进了锁和 split index。“只写读者所需、每件事一次”限制以上几句带来的长度。语言、英文术语和图两句是原有的。

**怎样试的。** 原轮的分叉没有跑成：三次报 Codex 账号用量到上限（12 月 23 日才恢复，O4882），一次因会话已继续而不能分叉。所以改用 Claude 子代理在引擎之外读同样的新文字、原轮的原文和事实，试写了 W1454 计划、W1186 计划和 #1387 的说明，并读了新文字与提问要求、审查结论、本条 `protected_changes` 的关系，没找到冲突。这些不是原轮的分叉，没有看到原轮真实收到的输入。没做的：W954 两轮和 W953 的试写，以及审查轮、提问轮、I1 轮的试读。

**代价与偏离。** 15 个 cell 每次消息多约 124 词，没有在别处删去相当的字数（偏离 principle lean-agent-input）；验证不是原轮分叉（偏离 principle change-cells-on-what-their-forks-bear-out）。主人还没回答这两个问题，工作按推荐走。

What stays and what the new words made me leave out

- The file stays, as the heading of the reason. The cells stay, as one list of 15 with the six engine cells named as not sent. The real rounds stay, with the fault quoted once. The trial stays, as an account of what ran, on which program, and what did not.
- Left out because of the new words: the exact diff lines (the diff is shown beside the reason), the CI job and test names, the commands and the order in which the checks were run, and any block of code. I used no code block, because the matter is words an agent is sent, not something the project's users write or run.
- Where the new words made me hesitate rather than leave something out: sentence 2 above. A reader who took "its files" to mean every file would drop the path and the cell names, and the rule for `protected_changes` would then not be met. I kept both and would flag in the reading that the leave-out sentence is about the code that carries the change out.

## B. Other program (Claude subagents outside the engine)

Each was given the shared instruction (the new `owner_reads` text), for plans the new `plan_owner` words, the original text of the round and its facts. They are not forks and did not see the round's real input.

### B1. W1454 32/1, the plan (original: plan_owner v260, 645 characters)

## Part 1: Reading

1. "with technical terms in their English original". It does not say which terms count. I read it as the names of Git structures, commands, options and settings. These stay in English: merge commit, branch, index, working tree, cherry-pick, sparse checkout, split index, `--no-overwrite-ignore`, `merge.default`. Plain verbs and nouns such as 合并, 冲突 and 锁 stay in Chinese. The original mixed the two, for example 暂存区 next to cherry-pick.

2. "for a programmer who knows what the project is for but has not read its code". This does not say whether the reader knows Git internals such as sparse checkout or split index. I assume they know Git use but not those internals. So I keep each as one clause saying what must be kept, and I do not explain how it works.

3. "show the smallest real case in a code block, with what it does now and what it should do; mark a case that did not run as a sketch". I read it three ways.
   - "The project's users write or run" can mean the engine's own Git call or the owner's own files and settings. I count the owner's ignore entry, the owner's file and the global setting. I show the merge command only as the trigger of the case.
   - "Real" and "did not run" pull apart. I cannot run anything here, and the research does not record the probe script. So the setup lines are marked as a sketch of the probe's description.
   - Every "should do" is an expectation that was not seen run, so each is marked 预期（未运行）. The research file marks nothing as an expectation. But the summary says the project's own rules "would report" a conflict, so I mark that line as expected too.

4. "Explain a design by its parts and what each choice gains and costs" and "Where another way was a real choice, it says what is chosen between, what each way gains and costs". The first covers every choice and the second only real choices. I read them together: give gain and cost for the three real choices, and state the other parts as plain behaviour. Where the sources record no cost or gain, such as the lock, I give only what is recorded: its gain, and its limit in the scope part. I do not invent a cost. For the rejected side of a choice I give only the converse of the recorded cost, for example "no extra Git operations or temp space".

5. "Leave out how a change is carried out: ... its steps and their order" clashes with "what will be done, how and why". I read "how" in the plan description as the design approach: which parts, which choices, why. I read the leave-out as code, steps, order and tests. So "lock, then check, then write" becomes conditions and guarantees. The original's "写入结果前" order is dropped. The fact that Git cannot do the file write and the branch move together stays, because it is the reason for the stop rule. I take "its files" to mean the change's code, not the owner's own file `mine` or `.git/info/exclude`.

6. "Give only what the reader needs to see the problem and judge the choice" and "say each thing once". Some guarantees do not help judge a choice: keeping the sparse checkout range, keeping the split index readable, and saving the pre-merge main position. They are limits of the result, so I keep them as one sentence. The now/should text lives only in the code-block comments, and the prose does not repeat it.

7. "If a diagram says it more plainly than words, draw it". I read this as optional. The only natural diagram would be the steps in order, which the leave-out forbids. So I draw none.

8. "write the plan as it now stands, not how it came to be" and "Where the facts differ from what the item says, it says that too". The second needs a reference to the item. I do not have the item text. I keep the original's correction, that the option alone still loses files, as a present-tense fact. I cannot name other differences.

9. "and no longer than that". I read this as a limit on scope (what, how, why) and not as a word count.

10. "Where another way was a real choice". I treat as real only the alternatives named in the summary and original: shared checkout, no hold on branch and index, and automatic recovery. I add the plain option alone as a rejected quick fix. I do not add other alternatives.

Source gaps, not instruction clashes:
- The research table measured the three collision cases only on `merge --ff-only`. For the `--no-ff -m` merge-commit command it records only the same-path case, measured, with and without the option. I keep the original's three-case claim. The code block shows only the same-path case.
- The research shows the fast-forward paths also lose the file. The original's scope sentence leaves those paths alone, and I added no claim about them.
- I equate the original's 共享配置的临时目录 with the summary's "shared checkout".
- I read "原本没有设置的规则" as "a rule the project has not set stays unset in the temp repo". The original does not say this outright.

## Part 2: Sample

**问题**

被 Git 忽略的文件（例如写在 `.git/info/exclude` 里的）会在本地创建 merge commit 时丢失。引擎的实际合并试验证实，同名文件、被忽略的文件挡住新增目录、被忽略的目录挡住新增文件，这三种情形都会损失原文件。只给原来的合并命令加上 `--no-overwrite-ignore` 仍会丢文件。

```sh
# 示意：按探测记录整理的最小情形，不是原脚本
echo mine >> .git/info/exclude   # main 上有一个被忽略的文件 mine，内容是主人自己的
# 待合并的提交在同一路径 mine 上新增了文件
git merge --no-ff -m <message> <incoming>
# 现在（Git 2.54.0 实测，加不加 --no-overwrite-ignore 都一样）：退出码 0，mine 被覆盖
# 应当（预期，未运行）：保留 mine、main 和 working tree，报告冲突路径 mine
```

**方案**

*在哪里合并。* 有两种做法。

- 在共享配置的临时目录（shared checkout）里合并。它不需要额外的 Git 操作和临时空间，但会额外读到别的规则，可能把冲突变成成功。实测中它读到了全局的 `merge.default=union`：

```sh
# 示意：f 在两个分支上改了同一行
git merge --no-ff -m <message> <incoming>
# 现在（共享配置的临时目录，实测）：读到全局 merge.default=union，报告成功
# 应当（预期，未见运行）：按项目自己的规则报告 f 的内容冲突
```

- 在独立的临时 Git 仓库里合并（采用）。它沿用原项目实际生效且允许使用的规则，包括原项目没有设置的规则（临时仓库里同样保持没有设置）和本地属性文件，所以结果与原项目自己合并一致。代价是额外的 Git 操作和临时空间。合并成功后，只把结果需要的内容交回原项目。

*写入结果。* 写入时锁住当前 branch 和 index。只有 main 仍停在原来的提交、合并规则和文件选择都没有变化时才写入。未完成的 cherry-pick 仍会阻止合并。写入后保留 sparse checkout 选定的文件范围，临时仓库删除后原项目的 split index 仍可读取，并像原来的 Git 合并一样保存合并前 main 的位置。

*被忽略的文件挡路。* 保留原文件、main 和 working tree，报告冲突路径。移走冲突文件后可以照常重试。已经合并的工作不会重复合并。工作取消时，会清理确认属于这次工作的临时仓库。

*写入中途停止。* Git 无法同时完成文件写入和 branch 移动，所以可能停在写了一半的状态。若无法确认更新是否完整，有两种做法。

- 自动恢复：主人不用处理，但恢复本身可能误改主人的文件。
- 保留现场（采用）：说明已完成的步骤和需要核对的状态，等主人检查。这样不会误改主人的文件。代价是异常中断后，主人可能需要处理暂存的改动和锁。

**范围与限制**

本次只处理本地创建 merge commit 的情形。已检查提交的合入、跟随远端 main 和 GitHub 合并都不改变。Git 的锁也无法阻止其他程序直接改写 working tree。

### B2. W1186 plan (original: plan_owner v302, 575 characters)

## Reading

1. "show the smallest real case in a code block, with what it does now and what it should do; mark a case that did not run as a sketch."
   - **"Smallest real":** I use the case exactly as it ran, including the `{ ... }` body of `gate` as shown. I don't trim or rewrite it.
   - **Now/should:** I put "now" and "should" in prose after the block. A comment inside the block would need Whitefoot comment syntax, which is not in my facts.
   - **Cases with no program:** The other three wrong-proof places, the unbound-name misreport and the loop problems have no program in my sources. I describe them in words and show no sketch, because a sketch would need invented syntax, which is an added fact.
   - **Marking:** The shown case ran, so I say once that it was run. The expected rejection is a target, not a run result.

2. "Leave out how a change is carried out: the code that does it (its files, types, functions and calls), its steps and their order, and its tests."
   - This clashes with the plan description's "what will be done, how and why" and with "keeping every decision". I read "how" there as the design: which parts change and when facts are delivered.
   - I keep the IR, the checker and spawn/join as design parts. I don't name any type or function.
   - I drop "随后依次检查局部证明,再检查下一条语句或释放块内的值" as a step order.
   - I drop "会用现有对照测试核对执行顺序" as a test.
   - I keep the loop line "验初始进入,再按源码顺序逐条核对" as a statement of what is checked, not a step order. This is a judgment call, since the join line is also about the order of checks.
   - I read "执行代码" as the compiled or executed output, not the compiler change, so I keep it.

3. "write the plan as it now stands, not how it came to be", together with "Where the facts differ from what the item says, it says that too."
   - I drop the narrative: "已复现", "实跑还发现", "按已选方案".
   - I keep what the runs found as present behavior: the wrong proofs, the misreports and the loop gaps. I can't see the item, so I don't say which of these differ from it.
   - The shared instruction's run/sketch rule is the only reason I mention that a case was run.

4. "Explain a design by its parts and what each choice gains and costs", read with "Where another way was a real choice, it says what is chosen between, what each way gains and costs, and where the plan is better."
   - I read these as one demand. The only real choice in the original is how to fix the join (two ways), so only that gets gains, costs and a verdict.
   - The other decisions, such as the loop handling and where errors point, have no named alternative. I state them without invented gains and costs.

5. "Give only what the reader needs to see the problem and judge the choice, and say each thing once."
   - This pulls against "keeping every decision, limit and what-is-unchanged statement". The task wins, so I keep every decision, one line each.
   - The rule "postcondition only after join" appears twice, once as the cause of the bug and once as the design. I treat these as different things (the problem and the fix), but they are close to a repeat.

6. "with technical terms in their English original, for a programmer who knows what the project is for but has not read its code."
   - **Which words stay English:** I leave spawn, join, IR, checker, precondition, postcondition, break, continue, range, variant and `ensures` in English. I use "postcondition" for the original's "保证" because the case name uses that word. Ordinary words (证明, 前提 as a plain word, 汇合 as a plain word) are Chinese. This split is my guess.
   - **No explanation of terms:** I don't explain `waits`, `contract` or `+wrap`, or checker internals. I have no facts for that, and the reader is not assumed to know them.

7. "If a diagram says it more plainly than words, draw it ... and do not say it again in words."
   - I read this as optional. The code plus one sentence already gives the timeline, and a diagram would force me to cut that sentence. So I draw none.

8. "no longer than that" (plan description).
   - I read this as scope, not a word count. The required code block is part of showing the problem, not extra length.

9. The original's last sentence about running goals and checking delivered facts and versions is half test and half limit.
   - I keep the limit side: range and variant conditions can't be derived yet, and only delivered facts and versions are checked for them.
   - I drop the "run the derivable goals" part as testing.

## Sample

新 checker 在现有用例 `wait3-neg-spawned-postcondition-before-join` 上实跑，结果不对：

```wf
fn gate(x: u8) -> out: u8 pure waits contract {
  ensures out <= x;
  ensures out >= 5_u8;
} { ... }

fn start(a: u8) -> total: u8 pure waits {
  let pending = spawn gate(x: a);
  let quotient = 100_u8 / a;
  let sum = quotient +wrap pending;
  return sum;
}
```

`gate` 的两条 `ensures` 合起来推出 `a >= 5`，所以除法不会除以零。但这两条只在 `gate` 返回后才成立，而 `gate` 要到 `quotient +wrap pending` 才 join。`a < 5` 时 `gate` 不返回，除法却已经执行。现在 checker 证明了这个除法，应当拒绝它。

同样的错误共四处。join 之前和没有绑定的 spawn 之后，除法和调用的 precondition 都被错误证明。去掉被调用方的 postcondition 后，这四处都不再通过。另有两处报错不准。提前读取结果时，checker 误报"名字未绑定"。把结果用作证明步骤的乘数时，它不报提前读取，反而说不支持该步骤。

**做法：** 让 IR 在证明检查之前就区分 spawn 和 join。
- spawn 处检查 precondition，并保留当时的实参值。
- 正常 join 之后，才交付该次调用的结果和 postcondition。
- 没有绑定的 spawn 不给 postcondition。
- join 的位置沿用执行代码已经决定的位置。
- 提前读取时，报错指出读取、绑定和 join 三处位置。只缺 postcondition 时，在使用处报错。

**两种做法：**

| | 只推迟发布 postcondition | 把 IR 里已有的 spawn/join 表示提前到检查阶段（采用） |
|---|---|---|
| 得 | 改动较小 | 证明和生成的代码共用同一处交付 |
| 失 | IR 要提前写入结果，checker 里还要重新推算交付位置 | 后续编译步骤要同步调整 |

采用后者：多出的调整换来证明与生成代码共用同一处交付，而前者要在 checker 里另算一遍交付位置。

**循环：** 还有两处漏验。循环必定 break 时，checker 没有验初始输入。计数循环把 continue 和正常体末尾合在一起，只验了一次。做法是保留每条输入的来源和当时的值，验初始进入，并按源码顺序逐条核对下一轮的条件。计数器在证明中按加一后的值核对，执行代码仍共用一次更新。

**范围：** 新 checker 的通用推导接入仍在另一项工作中。range 和 variant 条件目前还不能推导，对这两类，本次只直接核对交付的事实及其版本。规范、手册和进度约定不变。

### B3. Clashes with the question words, a verdict's `why` and `protected_changes`; sample for #1387 (O4782), and a sample `protected_changes`

## Part 1: Clashes

No sentence of [SHARED INSTRUCTION] clashes outright with (Q), (V) or (P). A few sentences could make an agent drop a required item. I give the reading I'd tell the agent for each.

**(Q), question to the owner**

- Quote: "Where the matter is something the project's users write or run, such as a program in the project's language, a query, a command or a configuration, show the smallest real case in a code block". (Q) says "name nothing the owner would have to look up (a file, setting, variable, command ...)".
  - Read both so: a case shown whole in a block is not a name to look up. A bare setting or command name still needs what it is or does, and a term inside the case gets its half-sentence where it first appears.
- Quote: "Give only what the reader needs to see the problem and judge the choice, and say each thing once." An agent might drop `follows`, or the opening sentence of `ask`, because they overlap with `does`.
  - Read it so: (Q)'s slots stay. `ask` opens with what is decided and what it affects, and every option has `does` and `follows`. "Once" removes repetition inside a slot, never the slot.
- Quote: "technical terms in their English original". (Q) says "explain a term in half a sentence where it first appears".
  - Both hold: the English term, with its gloss in Chinese.

**(V), review verdict**

- Quote: "Leave out how a change is carried out: the code that does it (its files, types, functions and calls), its steps and their order, and its tests." (V) says each point "says where (file and line), what must change and why".
  - Read it so: the shared words govern only what the owner reads, which is the `why` line. The points block is not read by the owner, so (V) alone governs it. File and line are required there, and functions and tests are allowed.
- Quote: "Write what the owner reads in `owner.language` (Chinese)". An agent might turn the value of `review_ok` into 是/否.
  - The value stays `yes` or `no`. Only `why` is Chinese.
- Quote: "show the smallest real case in a code block". `why` is a line, and a block does not fit in a line.
  - The line wins on form. `why` says the reason in one line, and the case goes with its point.
- Quote: "say each thing once". An agent might leave a point out because `why` already says it.
  - Every point stays whatever `why` says.

**(P), `protected_changes`**

This is the one with real risk.

- Quote: "Leave out how a change is carried out: the code that does it (its files, types, functions and calls), its steps and their order, and its tests." (P) needs the file's path, the names of the cells sent the words, and how the new words were tried. An agent could read "its files" as the path, and "steps" or "tests" as the trial.
  - Read it so: for a change to `flow/`, the words are the thing being judged, not the code that carries the change out. The path (as the heading), the cell names, the real round and the trial all stay. What goes is the harness code, commands and steps of the trial.
- Quote: "Give only what the reader needs to see the problem and judge the choice, and say each thing once." An agent might drop "none of them could go or be shorter" as a defence, or the real round as a repeat of the reason.
  - The four items are what the project says the owner needs to judge a change to `flow/`, so all four stay.
  - Say each once: the cells in one list, and the fault once, in the real round.
  - "None could go or be shorter" is argued sentence by sentence, not asserted.
- Quote: "mark a case that did not run as a sketch". The trial ran outside the engine, and the original agents did not run.
  - Say plainly what ran, where, and what did not run. Do not let it read as an engine round.
- A cell that writes `protected_changes` but no owner-read block is sent only the line "The owner reads {fields}: write it in `owner.language` ...". The shared words do not reach it.

An optional guard sentence for the shared words: "A part that another instruction requires, such as a path, a cell name or a trial, stays."

## Part 2: Sample P

**`flow/agents/return/return.toml`**

**要改什么。** 发给 agent 的"写给 owner 的内容怎么写"那一段,现在约 40 词,全文如下:

````
Write what the owner reads in `owner.language`, with technical terms in their English original. If a diagram says it more plainly than words, draw it in a small ```mermaid or ```dot fence, and do not say it again in words.
````

换成约 170 词的新段。新段保留这两句的意思,另加五件事:

- 读者是懂项目用途、没读过代码的程序员。
- 项目用户写或运行的东西(程序、query、命令、配置),用最小的真实例子放进代码块,写明现在做什么、应当做什么,没跑过的标为 sketch。
- 设计按组成部分讲,说明每个选择的得与失。
- 不写改动怎么做(代码、步骤、测试)。
- 只写读者判断所需,每件事只说一次。

**哪些 cell 收到。** 这段话只发一次,跟在 "What this cell returns" 列表之后,发给每个写 owner 会读的 block 的 agent cell,共 15 个:

- engineer flow:R1(Initial research)、D1(Deep research)、Q1 和 Q2(The owner's choices)、I1(Implement)、P1(Design review)、P2(Design tree review)、T1(Code review)、T2(Test review)、T3(Design tree review of the change)、T4(Adversarial testing)。
- study flow:R1(Study)。
- architect flow:L1(Learn the project)、K1(Keep the items)、P1(Draft the policy)。

engineer 的 M1、M3、S1,study 的 S1,architect 的 P2、S1 也写 owner 读的 block。但它们是 engine 自己执行的动作,不运行 agent,收不到这段话。

**真实出过的错(两轮)。**

- work 1186(编译器):plan 里只有这一句:

```
before the join and after an unbound spawn, the division and call preconditions were wrongly proved
```

  读者看不出哪个程序会触发它。没有程序,也没有编译器现在怎么处理、应当怎么处理。

- work 1454:plan 用文字列了 Git 丢文件的几种情况,没有一个读者能照着走一遍的情况(一串 Git 命令,文件现在怎样,应当怎样)。

旧段只管语言和图,对这两样都没有要求。

**为什么一句都不能去,也不能更短。** 试验用的是整段新词,各句缺一不可是按作用论证,不是逐句删去对比的结果。

- 读者一句:1186 那句话只有写 plan 的人才懂。没有它,agent 会把自己当读者。
- 例子一句:两轮错的正是这里。
  - "现在做什么、应当做什么"正是 1186 缺的。
  - "标为 sketch"防止凭空编的例子被当成真的。
  - 举的几类里,程序和命令有真实一轮为证。query 和配置没有,留着是因为项目用户写的东西就这几类,删了 agent 会认为不算。
- 设计一句:owner 要在几个选择之间判断,没有它 agent 只讲选定的方案,不讲代价。没有真实一轮单独显示过它的缺失。
- 不写怎么做一句:和例子句里的 "the project's language" 一起,把项目自己的实现代码挡在 owner 的文字之外。试验里 Rust 和 Lean 代码没有出现。
- 只写所需、只说一次一句:前面几句都会让文字变长,这一句是长度的闸门。
- 语言、英文术语、图两句:沿用旧段原话,没有改。

**得与失。**

- 得:owner 读到的 plan 里有可以追下去的例子,不再只有一句结论。
- 失:15 个 cell 每次调用多约 130 词。agent 也可能多写。

**怎样试的。** overseer 在引擎之外,用 Claude subagent 带着新词,对 work 1186、1454、1282 试过。程序和命令出现在代码块里,Rust 和 Lean 代码没有出现。

原来的 agent(Codex)的 fork 没能运行,因为 Codex 账号用量已到上限,要到 12 月 23 日。所以新词在 engine 里没有跑过一轮,Codex agent 对它的反应还没看到。

(The subagent then listed five checks against the task: the path is kept as the heading; the 15 agent cells are listed and the six engine cells stated as not sent, "please confirm", which was confirmed by reading `kind` in `flow/*/cells/*.toml`; why none could go is argued by role, a point it marks as its inference; the real rounds are 1186 and 1454; how tried is kept with its limits. It invented no program for 1186 or 1454.)

## Part 3: Sample usage

**Codex 账号的用量:设置页显示的是旧值,而且看不出它旧**

12 月 15 日约 03:00 UTC,设置页给 Codex 账号 `mbbill-codex` 显示每周用量 53%,而 Codex 客户端自己说只剩 5%。12 月 16 日 07:58 UTC,有人手动读了一次,页面立刻变成 95%。

原因有两部分:

- **何时读用量。** engine 只在两件事同时成立时才读 Codex 账号的用量:owner 打开了这个账号的页面,并且上次读数已超过 5 分钟。Codex 的 round 自己不报告用量,所以读过一次之后,这个值就不再变。
- **页面怎么显示。** 页面只显示用量,不显示读数的时间,旧值看起来和新值一样。

Codex 每次调用之后,会把它的 rate limit 写进自己的 session file。从这些记录看,实际用量是:

- 12 月 15 日 20:00 UTC:18%
- 12 月 16 日 07:57 UTC:95%

**想要的两件事:**

- **每次调用之后,engine 从这些记录更新用量。**
  - 得:用量随使用更新,不再要等 owner 打开页面。
  - 失:engine 依赖 Codex 自己写的记录格式,Codex 改了格式就读不到。
- **页面写出读数的时间。**
  - 得:旧值一眼可见,不会再被当成新值。
  - 失:页面多一项信息。

理解这件事不需要看任何代码。

材料没有说明客户端说的"剩 5%"和上面两个时间点的数字是否同一个窗口。这里没有把它们对在一起,也没有补任何解释。


### B4. W954 2370/1, the background of #1386 (original: background v305, 1041 characters)

**Part 1 Reading**

1. "Write what the owner reads in `owner.language` (Chinese), with technical terms in their English original, for a programmer who knows what the project is for but has not read its code."
   - It can be read as "every technical word in English", or as "English only for the project's own terms".
   - I read it the second way. I use English for generic arguments, construction, expansion, kind, callee, payload, diagnostic and semantic phase. I keep Chinese for ordinary words.
   - I also keep Chinese for 组展开 and 容量例外, because the original gives no English for them and I won't guess.
   - The usual rule's "knows the project but has not met this item" does not clash with this. I gloss each spec entry (TYPE-5, FN-5, FN-3) in plain words where it first appears, and I assume no knowledge of the code.

2. "Where the matter is something the project's users write or run, ... show the smallest real case in a code block, with what it does now and what it should do; mark a case that did not run as a sketch."
   - This clashes a little with the usual "one real case", and with the fact that the compiler's behaviour is unknown.
   - I show one case, `Pair<n, u8>()` beside the legal `Pair<u8, n>()`. "Does now" means what the Lean model did, as recorded in O4772, and not what the compiler does.
   - I did not see the case run, and "should do" has not run at all. I mark the whole block as a sketch and say where the model's acceptance is recorded.
   - The original has no written case for the FN-5 call, so I invent none. The quoted spec wording is spec text, not something users write, so I quote it inline and not in a code block.

3. "Explain a design by its parts and what each choice gains and costs."
   - The original states no gains or costs, so I add none, because I may add no fact.
   - The parts are the two judgments. The only "gains and costs" I give are the ones stated: what stays legal, and what is excluded.

4. "Leave out how a change is carried out: the code that does it (its files, types, functions and calls), its steps and their order, and its tests."
   - This clashes with four things in the original: the spec file path, the quoted spec wording, the checks on order and position, and #1379 supplying the model, regression cases and coverage markers.
   - I read the spec text as the thing changed and so the result wanted, not as how the change is carried out. I keep its wording and the file once, as the subject.
   - The checks of expected and actual order, and of the chosen rejection condition and position, are diagnostic requirements. I keep them as the result wanted.
   - #1379's test material appears in one clause that only draws the line between items. I give no detail of the tests.

5. "Give only what the reader needs ... and say each thing once."
   - This pulls against "keep every decision, limit, exclusion". I let the second bound the first.
   - I say each gap once, in the reason part, and the wording once, in the action part. I do not repeat the sketch in words. The diagram line is optional, and I judged none plainer than the code block, so I draw none.

**Part 2 Sample**

**涉及部分**

Whitefoot 草案内核规范（文件 spec/next/kernel-spec.md）里两处拒绝 generic arguments 的条件：TYPE-5（管 construction 的条目）的条件 6，以及 FN-5（说明成员已绑定的条目）。

**缘由**

#1379「修正Lean常量实参检查并写共用陈述」的观察 O4772 记录，Lean 模型的检查接受了写反顺序的 `Pair<n, u8>()`，常量没有对应的 parameter：

```
// 示意：未亲见运行；“模型接受第二行”出自 O4772 的记录
Pair<u8, n>()  // 合法：parameter 依次是 type、constant n
Pair<n, u8>()  // 模型现在：通过
               // 应当：在 semantic phase 于 construction 处报错
```

O4772 同样记录了给 function parameter、已绑定 member 追加 generic arguments 的写法通过。这些结果都来自模型，不能据此断定现行 compiler 的行为。

草案里找到的缺口有两处。FN-2 条件 1 已把 construction 交给 TYPE-5，而 TYPE-5 条件 6 没有明确覆盖 expansion 后数量相同、kind 的顺序不符的 arguments。FN-5 说明 member 已绑定，原有拒绝条件只管 member 解析。

**要做的与要得到的结果**

主人 12 月 16 日同意本件谈话第 1 条的两处补文，总管来信第 111、115 版确认了范围。联合修订只改下面两处判定，并按各自获准的 diagnostic 要求核对。

1. TYPE-5 条件 6：把 “or differ in count from the nominal's parameters” 改为 “or, after expansion [FN-3], differ from the nominal's parameters in count or in kind at any corresponding position”（expansion 见 FN-3），在 semantic phase 于 construction 处报错。保留合法的 `Pair<u8, n>()`、组展开、已有容量例外和 TYPE-5 现有的 diagnostic 总则。核对 expansion 后的期望顺序和实际顺序，以及选中的拒绝条件及位置。谈话第 5 条有提案要把这两份顺序列为 diagnostic 必报字段，尚未获准，本件排除；模型可以提供这两份顺序。
2. FN-5 增加条件 3：“a call to a function parameter or a bound interface member that supplies further generic arguments to the callee.” 在 semantic phase 于 callee 处报错。diagnostic 补上 “For condition 3 the payload is the condition, the callee and the additional written generic arguments.” 保留 interface 限定自身的 generic arguments。

范围：模型、回归用例和覆盖标记由 #1379 提供；本件核对获准的草案及同一修订上的联合检查。普通非泛型函数和直接写出的函数实参、绑定条目另归 #1404「补齐多写泛型实参的拒绝条件」。现行规范和 compiler 不变。

**手册**

手册不变。

**Part 3 Own check** (the subagent's own words)

- Length: somewhat longer than the original; the extra comes from headings, the code block and the plain-word glosses of TYPE-5, FN-5 and FN-3.
- Code: the only code block is a sketch in Whitefoot; no Lean or Rust.
- Kept: both wording changes with phase and place of the error and the diagnostic payload; the kept legal cases and the existing diagnostic rule; the owner's agreement and the steward's confirmation; the unapproved proposal in talk item 5, excluded; the limit that the model result says nothing about the compiler; the #1379 and #1404 boundaries; the manual part.
- Not added: no gains or costs, no code for the FN-5 call, no guessed English for 组展开 or 容量例外.

### B5. W954 2800/1, the plan of #1282 (original: plan_owner v275 with d1_questions v277 and v285, 526 characters)

## Reading

1. "Write what the owner reads in `owner.language` (Chinese), with technical terms in their English original, for a programmer who knows what the project is for but has not read its code."
   - It doesn't say which words count as technical terms. I keep names from the project and Lean in English: `const`, `binding`, `Array`, `conformance verdict`, Lean. Ordinary words stay Chinese: 实参, 具名类型, 缓存, 递归上界, 实例编码. The original plan did the same. Another reading would put all of them in English.
   - "Has not read its code" means the reader can't know 实例编码 or "保留的实参". I gloss them only with what the facts give, such as "类型和 const 实参分开保存".

2. "Where the matter is something the project's users write or run, … show the smallest real case in a code block, with what it does now and what it should do; mark a case that did not run as a sketch."
   - "Real" clashes with "sketch". Only the Lean proof ran, and for capacity 1. Nothing says a compiler ran on these programs. I show `Array<u8, 4>` and `Array<4, u8>`, labelled as a sketch.
   - "What it does now" is unknown for the compiler. I read it as what the encoding does now (the same encoding for both). I read "should do" as what the spec says (reject the reversed order).
   - Only the array order is clearly something users write. The first of the three model fixes (a missing `const` argument must error) is user-visible too, but no fact names a real type or program for it, so I show no case. The other two fixes come from hand-written records, not user programs.

3. "Explain a design by its parts and what each choice gains and costs."
   - The owner already chose option 1. I read this as giving the gain and cost of option 1 and of the cache choice. I don't re-argue option 2.

4. "Leave out how a change is carried out: the code that does it (its files, types, functions and calls), its steps and their order, and its tests."
   - "Types" collides with Whitefoot types, which are the subject matter. I read it as code-level types only.
   - The original plan's "反例和试修已通过现有检查" could count as "its tests". I read it as a status result, not a description of tests, and keep it.

5. "Give only what the reader needs to see the problem and judge the choice, and say each thing once."
   - The main choice is already made, so what is left to judge? I read it as the cache choice plus the recorded answer, stated once.
   - The limits and exclusions (axioms, spec and manual unchanged, #1283) are not "the problem or the choice". I keep them because the task says to, and they bound what the owner approves.

6. "If a diagram says it more plainly than words, draw it in a small ```mermaid or ```dot fence, and do not say it again in words."
   - "More plainly" is a judgment call. The two-line code block already shows the one structural case, so I draw no diagram.

## Sample

本件用 Lean 证明泛型参数与实例编码的几条定律：

- 泛型参数的两种编号互相对应；
- 展开后的每个参数都能追溯到它的书写位置；
- 代入保持实参的种类（类型或 `const`）和类型的含义；
- 实例编码能完整读回模型保留的实参，包括任意层嵌套的函数实参。

## 原陈述缺一项前提

编码把类型实参和 `const` 实参分开保存。所以在同一个具名类型里，把一个类型实参和一个 `const` 实参对调位置，可能得到相同的编码，唯一性定律（编码相同则实参相同）就不成立。数组的两个实参是元素类型和容量（`const`），正是这种情况；Lean 中已证明容量为 1 时两种顺序的现有编码相同：

```whitefoot
// 草图，未运行
Array<u8, 4>   // 规范允许：元素类型在前，容量在后
Array<4, u8>   // 规范拒绝：顺序反了，但现有编码与上一行相同
```

按 {{nominal-order}} 的答复，选了 option 1：保留现有编码，只给唯一性定律补一条前提。同一个声明的具名类型，保留的实参数量相同时，对应位置的实参种类必须一致。

- 得：规范允许的顺序都在定律范围内，容量两种合法形式之间的比较也保留；现有的类型表示、编码和读取方式都不变。
- 失：上面第二行不再在定律范围内，定理不再保证区分规范已经拒绝的错误顺序。

## 另外修正三处模型行为

1. 普通类型漏写必需的 `const` 实参，必须报错。
2. 展开 `binding` 时，缓存要区分同名的不同声明。
3. 展开 `binding` 时，递归上界要计入同一文件能归属的不同模块。

第 2、3 处的反例来自手写记录，尚未发现合法源码能触发。

取舍：展开的保证继续对任意作用域成立，代价是缓存命中时多比较一份声明。另一条路能省掉这次比较，但要在多处证明里加来源前提，而且仍解决不了递归上界问题。

## 现状与边界

- 反例和试修已通过现有检查，通用证明仍待完成。
- 只使用 Lean 的三条标准公理。
- 不改规范、手册和 conformance verdict，也不改变已约定的具名类型内部函数实参擦除方式。
- `binding` 与应用检查，以及整件定理的组合，留给 #1283。

## Own check (the subagent's own words)

- Length: longer than the original, roughly 1.6 to 1.8 times; the extra comes from the code block, a plain-words explanation of the premise, and the gain and cost lines.
- Lean code or proof details: none; the premise is in plain words; the only code is two Whitefoot lines labelled as a sketch; the one proof result named is that the encodings are equal for capacity 1.
- Kept: the four laws; the premise fix and its option 1 answer; the three model fixes, and that the last two come from hand-written records; the cache choice with its cost and the alternative path; the status line; the three-axiom limit; no change to spec, manual or `conformance verdict`; no change to the erasure of function arguments; the #1283 exclusion.
- Dropped: nothing substantive. Added from the facts: the cost of option 1; the glosses "编码相同则实参相同" and "类型或 const"; the equal-encoding result for capacity 1.
- Doubtful: "已通过现有检查" kept as a status; "来源前提" left unexplained; the first model fix has no example.

Note by the implementer: the prompt of this trial itself suggested `Array<u8, 4>` and `Array<4, u8>`. The stored #1282 texts say only "元素类型和容量 1"; the capacity 4 in the sketch is not from them, and the sample's sentence "容量为 1 时" does not match the sketch's capacity 4. This is a flaw of the trial's sketch, recorded here and not corrected.

### B6. W953 2116/1, the background of #1387 (original: background v4, 559 characters)

## Part 1. Reading

1. "Write what the owner reads in `owner.language` (Chinese), with technical terms in their English original, ..."
   - This could clash with the usual rule that every name is said in plain words where it first appears.
   - I read it as keeping the English form for names and terms (mbbill-codex, Codex, UTC, rate_limits).
   - At first appearance I say in plain Chinese what each one is, without a separate gloss. For example, rate_limits is described by what it gives: the used share, the period and the reset time.

2. "Where the matter is something the project's users write or run, ... show the smallest real case in a code block ..."
   - This item is about a stale usage reading on a page. It is not something users write or run, so I read the clause as not applying.
   - The usual rule's "one real case" is met by the 15 December event, told in prose.
   - The facts give no real record content, so I show no code block and no JSON, not even for the session record.

3. "Explain a design by its parts and what each choice gains and costs."
   - This could clash with "nothing the talk did not say".
   - I read it as applying only where the item holds a design choice and the facts state its gain or cost.
   - The facts state no costs, so I invent none. I only set down what exists (the old refresh on page open, the #1323 interval read) and what is wanted.

4. "Leave out how a change is carried out: the code that does it (its files, types, functions and calls), its steps and their order, and its tests."
   - I read "update the account's usage on each Codex call" as the result wanted, so it stays.
   - The recorded facts also stay, in plain words: what #1323 added, and that the session record carries rate_limits. They are facts found, not code of the change.
   - I name no file, function, type or test.

5. "Give only what the reader needs to see the problem and judge the choice, and say each thing once."
   - I read "only what the reader needs" as not permitting me to drop a number, the found cause or the owner's decision. The task requires keeping all of them.
   - I read "say each thing once" as cutting the repeat in the original, where the readers of the reading (architect account choice and early warning) are named in both the opening and the goal. I name them once, in part (1), and the goal points back to them.

6. "If a diagram says it more plainly than words, draw it ... and do not say it again in words."
   - I read this as optional. The facts give no structure that a diagram would show better than a few sentences, so I draw none.

## Part 2. Sample

引擎会读取代理账号的用量，设置页据此显示各周期已经用了多少、何时重置。架构师选账号、引擎提前提醒主人额度快用完，都需要最近的读数。

12 月 15 日晚，主人在设置页看到 mbbill-codex 的每周用量为 53%，Codex 客户端却显示只剩 5%。总管查到，页面沿用了约 12 月 16 日 03:00 UTC 的读数，旁边没有读取时间；07:58 UTC 总管重新读取后，用量变为 95%。从 12 月 15 日 20:00 UTC 起的十二小时内，77 件工作共跑了 3077 轮，最多有 31 件同时使用这个账号，每周用量从 18% 涨到 95%。Whitefoot 架构师在这段时间指定账号时看不到剩余用量。

总管查到的原因：当时运行的引擎，只在主人打开账号页、且距上次读取超过五分钟时才刷新读数。主线已合并 #1323「让账号用量快用完时提前告诉主人」，它增加了轮次结束后按五分钟间隔读取用量的办法。总管还确认，Codex 每次调用后都会把用量写入会话记录，记录中的 rate_limits 一项给出已用比例、周期和重置时间。

要做的是：让引擎随每次 Codex 调用更新对应账号的用量，供前面所说的两处使用；并在设置页的用量旁标明这份读数的读取时间，让主人能看出读数有多旧。

主人已决定先不修，等主人安排再开始。

## Part 3. Own check (the subagent's own words)

- Length: about the same as the original, a little longer.
- Code or JSON: none added.
- Kept: all figures and times (53%, 5%, 16 Dec 03:00 UTC, 07:58 UTC, 95%, 20:00 UTC and twelve hours, 77 items, 3077 rounds, 31 at once, 18% to 95%); the missing read time; the architect's blind spot; the found cause and its five-minute limit; #1323 by number and title; the rate_limits fact; the two wanted results; the owner's decision.
- Dropped: nothing of fact; only the second naming of the readers of the reading.

## C. What these trials show

- **Reading.** Eight of the ten readings (A1, A2, A4, B1, B2, B4, B5, B3 for the protected-change rule) found one sentence that could clash with a rule that needs the file or the cell; A3 and B6 found it agreed with the rules they had: "Leave out how a change is carried out: the code that does it (its files, types, functions and calls) ...". Each read it as the code that carries the change out and not as the file a point is about, and kept the file and line, the cell names, the real round and the account of the trial. A1 and A2 and A4 say the sentence has no stated way to tell the two, and that a stricter reader would drop the file; B3 offers a guard sentence ("A part that another instruction requires, such as a path, a cell name or a trial, stays."). No reading changed the meaning of the words or asked for a change; none showed Lean code.
- **Samples against the originals.** The samples keep the facts, decisions, limits and exclusions of the originals (B1, B2, B4, B5, B6); mark sketches (B1, B2, B4, B5); show the project's own programs in a code block with what it does now and should do where there is one to show (B1 commands; B2 `gate`; B4 `Pair`; B5 `Array`); show no Rust or Lean (all). Lengths: B6 about the original; B4 and B5 longer (B5 about 1.6 to 1.8 times by its own count) because of the sketch, the plain-words gloss of the premise and the gain and cost lines; B1 and B2 longer than the 645 and 575 character originals (the originals were short prose that left the reader to rebuild the case).
- **Faults found in the trial itself.** B5's sketch used capacity 4, which the stored #1282 texts do not give (they say capacity 1). B1's sample states "Git 2.54.0 实测" from `research/ignored-files-on-local-main.md`, which was not read again here.
