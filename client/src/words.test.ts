import { describe, expect, it } from 'vitest';

import type { Fault, TestKind } from './api';
import { test } from './testing';
import { conditionWords, faultWords, readsWords, writersBesideCells } from './words';

describe('the words of the page', () => {
  it('say a when or a requires as the cell’s file writes it, every key: a block with its value, a test by its name', () => {
    expect(conditionWords([{ on: 'block', block: 'needs_design', value: 'yes' }])).toBe('needs_design = yes');
    const comment = test('has_comment', 'The item has a comment', 'any', ['commented']);
    expect(conditionWords([{ on: 'block', block: 'deep_needed', value: 'no' }, { on: 'test', test: comment }])).toBe(
      'deep_needed = no, test = has_comment',
    );
    expect(conditionWords([])).toBe('');
  });

  it('say a test by its keys as its file writes them, for one block and for several, and one of content with no is', () => {
    const reads = (kind: TestKind, blocks: string[]) => readsWords(test('t', '', kind, blocks));
    expect(reads('all', ['go'])).toBe('kind all, reads [go], is yes');
    expect(reads('none', ['needs_design', 'needs_testing'])).toBe(
      'kind none, reads [needs_design, needs_testing], is yes',
    );
    expect(reads('noneStanding', ['verdict', 'deep_verdict'])).toBe(
      'kind none_standing, reads [verdict, deep_verdict], is yes',
    );
    expect(readsWords(test('t', '', 'anyContent', ['acceptance'], null))).toBe('kind any_content, reads [acceptance]');
    const options = [
      { does: 'Go on', follows: 'the work goes on.' },
      { does: 'Stop', follows: 'the work stops.' },
    ];
    const question = { name: 'go', askedIn: 'P1', option: 1, ask: 'Is the work to go on?', options };
    const answered = { ...test('t', '', 'answered', ['draft'], null), question };
    expect(readsWords(answered)).toBe(
      'kind answered, reads [draft], question {name go, asked_in P1, option 1, ask "Is the work to go on?", options ' +
        '[{does Go on, follows the work goes on.}, {does Stop, follows the work stops.}]}',
    );
  });

  it('say the source outside that writes a block by its key', () => {
    const block = {
      name: 'main',
      values: null,
      default: null,
      what: null,
      writtenBy: { cells: [], people: true, note: false, outside: 'main' },
      readBy: { cells: [], conditions: [], tests: [], shown: false },
    };
    expect(writersBesideCells(block)).toEqual(['people', 'outside main']);
  });

  it('say that a block is a note, and a note people do not write', () => {
    const block = {
      name: 'opinions',
      values: null,
      default: null,
      what: null,
      writtenBy: { cells: [], people: true, note: true, outside: null },
      readBy: { cells: ['plan'], conditions: [], tests: [], shown: false },
    };
    expect(writersBesideCells(block)).toEqual(['people', 'note']);
    expect(
      faultWords({ file: 'blocks/plan.toml', field: 'note', what: { kind: 'noteNotByPeople', block: 'plan' } }),
    ).toBe('plan is a note, but people do not write it.');
  });

  it('say what is wrong with a definition from the data of the fault', () => {
    expect(faultWords({ file: 'plan.toml', field: 'watches[2]', what: { kind: 'noSuchBlock', block: 'ghost' } })).toBe(
      "The block ghost is defined by no file of the flow: it has no blocks/ghost.toml and is not among the engine's data the flow names.",
    );
    expect(faultWords({ file: 'flow.toml', field: 'card[1]', what: { kind: 'noSuchCardPart', name: '@later' } })).toBe(
      'The card names @later, which is no part the page shows of every work.',
    );
    expect(
      faultWords({ file: 'flow.toml', field: 'order', what: { kind: 'flowRefused', reason: 'twice', cell: 'a' } }),
    ).toBe('Two cells have the same name. (a)');
    expect(faultWords({ file: 'cells/a.toml', field: 'tools[2]', what: { kind: 'twice', name: 'query' } })).toBe(
      'query is named a second time in the same list.',
    );
    expect(faultWords({ file: 'cells/a.toml', field: 'tools', what: { kind: 'twice', name: 'tools' } })).toBe(
      'The cell names tools of its own, and the flow already gives its agent cells theirs.',
    );
    // A name read that the cell watches already, in its own file or in what every agent cell takes, as the command line
    // says it.
    expect(faultWords({ file: 'cells/a.toml', field: 'reads[0]', what: { kind: 'twice', name: 'plan' } })).toBe(
      'plan is watched already, and is given with what is watched.',
    );
    expect(faultWords({ file: 'flow.toml', field: 'every_agent.reads[1]', what: { kind: 'twice', name: 'tree' } })).toBe(
      'tree is named a second time in the same list.',
    );
    // A block a cell takes by two names: by itself and through a group, or through two groups.
    expect(
      faultWords({
        file: 'cells/a.toml',
        field: 'reads[0]',
        what: { kind: 'takenTwice', block: 'acceptance', first: 'plan', also: 'acceptance' },
      }),
    ).toBe('acceptance is taken by two names, plan and acceptance, which says twice how the cell takes it.');
    expect(
      faultWords({
        file: 'cells/a.toml',
        field: 'reads[0]',
        what: { kind: 'takenTwice', block: 'opinions', first: 'planned', also: 'talked' },
      }),
    ).toBe('opinions is taken by two names, planned and talked, which says twice how the cell takes it.');
    expect(
      faultWords({
        file: 'flow.toml',
        field: 'blocks.main.outside',
        what: { kind: 'unknownSource', block: 'main', source: 'mirror' },
      }),
    ).toBe('main is written by the source mirror, which the engine does not have.');
    expect(
      faultWords({
        file: 'flow.toml',
        field: 'blocks.handed_in.values',
        what: { kind: 'missingValue', block: 'handed_in', source: 'handed_in', values: ['yes'] },
      }),
    ).toBe(
      'handed_in is written by the source handed_in, which writes yes, and it does not offer them as a choice.',
    );
    expect(
      faultWords({
        file: 'flow.toml',
        field: 'blocks.waiting.writes',
        what: { kind: 'missingText', block: 'waiting', source: 'asked', keys: ['waiting', 'between'] },
      }),
    ).toBe(
      'waiting is written by the source asked, whose texts the engine fills, and its writes do not give waiting, between.',
    );
    expect(faultWords({ file: 'flow.toml', field: 'tests.t.reads', what: { kind: 'readsEmpty', test: 't' } })).toBe(
      'The test t reads no block.',
    );
    expect(faultWords({ file: 'tests/t.toml', field: 'is', what: { kind: 'testNamesNoValue', test: 't' } })).toBe(
      'The test t names no value to look for: it has no is.',
    );
    expect(
      faultWords({ file: 'tests/t.toml', field: 'is', what: { kind: 'contentTestNamesValue', test: 't' } }),
    ).toBe('The test t looks for content, and names a value to look for, which it does not read.');
    expect(
      faultWords({ file: 'tests/t.toml', field: 'question.asked_in', what: { kind: 'noCellToAskIn', test: 't', cell: 'K1' } }),
    ).toBe('The test t has its question asked in K1, which is no cell of the order with questions of its own.');
    expect(
      faultWords({ file: 'tests/t.toml', field: 'question.option', what: { kind: 'noSuchOption', test: 't', option: 0 } }),
    ).toBe("The test t looks for option 0, which is none of its question's, counted from one.");
    expect(
      faultWords({ file: 'tests/t.toml', field: 'question.ask', what: { kind: 'questionUnworded', test: 't' } }),
    ).toBe(
      "The test t looks for an answer and leaves a word of its question out: its ask, its options, or an option's does or follows is missing or empty.",
    );
    const twice = { kind: 'questionNamedTwice', test: 't', question: 'go', also: 's' } as const;
    expect(faultWords({ file: 'tests/t.toml', field: 'question.name', what: twice })).toBe(
      'The test t names the question go, which the test s names as well.',
    );
    expect(
      faultWords({ file: 'judge.toml', field: 'must_write[1]', what: { kind: 'notAnOutput', block: 'plan' } }),
    ).toBe('The cell must write plan every time, but plan is not among the blocks it may write.');
    expect(faultWords({ file: 'plan.toml', field: 'kinds.request', what: { kind: 'notGiven', block: 'request' } })).toBe(
      'The cell says how it is given request, but it is not given request.',
    );
    expect(
      faultWords({
        file: 'lines/engineer.toml',
        field: 'rules[1]',
        what: { kind: 'noSuchRules', name: 'general' },
      }),
    ).toBe('The line names the rules general, but rules.toml beside the flows has no set general.');
    expect(
      faultWords({ file: 'lines/review.toml', field: 'tests_only', what: { kind: 'readsOnlyAndTestsOnly' } }),
    ).toBe("The line says its agents change only the project's tests, and that they only read, which changes no file.");
    expect(
      faultWords({ file: 'check.toml', field: 'kinds.main', what: { kind: 'engineIsGiven', block: 'main' } }),
    ).toBe("An engine's cell says how it is given main, but it has no session.");
    // What a cell does for a datum it does not watch: in its own file, or in what every agent cell is given alike.
    expect(faultWords({ file: 'cells/plan.toml', field: 'do.opinions', what: { kind: 'notWatched', block: 'opinions' } })).toBe(
      'There is a do for opinions, but opinions is not watched.',
    );
    expect(
      faultWords({
        file: 'cells/D2.toml',
        field: 'watches[1]',
        what: {
          kind: 'neverNew',
          watched: 'found',
          block: 'found',
          needs: 'deep_needed = yes',
          writers: [['R1', 'deep_needed = no']],
        },
      }),
    ).toBe(
      'The cell watches found, but it runs only where deep_needed = yes, and each writer of found runs only where it ' +
        'cannot: R1 (deep_needed = no); found can never be new to it.',
    );
    expect(
      faultWords({
        file: 'blocks/plan.toml',
        field: '',
        what: { kind: 'definedTwice', name: 'plan', also: 'blocks/other/plan.toml' },
      }),
    ).toBe('plan is defined here and again in blocks/other/plan.toml.');
    expect(faultWords({ file: 'plan.toml', field: 'watches', what: { kind: 'runByNothing' } })).toBe(
      "Nothing runs this agent's cell, so it would never be entered.",
    );
    expect(
      faultWords({
        file: 'plan.toml',
        field: 'requires[0]',
        what: { kind: 'testNotWrittenBefore', test: 'may_merge', block: 'ci' },
      }),
    ).toBe('The test may_merge reads ci, which neither a cell before this one, people nor the outside write.');
    expect(
      faultWords({
        file: 'plan.toml',
        field: 'requires[0]',
        what: { kind: 'testWrittenAfter', test: 'may_merge', block: 'ci', cell: 'check' },
      }),
    ).toBe('The test may_merge reads ci, which check, a cell after this one, writes.');
    expect(
      faultWords({
        file: 'flow.toml',
        field: 'tests.approved.reads[0]',
        what: { kind: 'standingWrittenByTwo', test: 'approved', block: 'verdict', cell: 'deep' },
      }),
    ).toBe(
      'The test approved, of what stands, reads verdict, which deep writes as well as a cell before it: a skipped ' +
        "cell's write would hide the other's word.",
    );
    expect(
      faultWords({
        file: 'check.toml',
        field: 'when.test',
        what: { kind: 'testOnOwnOutput', test: 'may_merge', block: 'ci' },
      }),
    ).toBe(
      'The test may_merge reads ci, which the cell itself writes: the cell would decide by what it writes itself ' +
        'whether the work waits before it, or, beside another writer, whether it runs.',
    );
    expect(
      faultWords({
        file: 'design.toml',
        field: 'when.block',
        what: { kind: 'conditionNotWrittenBefore', block: 'go' },
      }),
    ).toBe('The condition reads go, which neither a cell before this one, people nor the outside write.');
    expect(
      faultWords({ file: 'blocks/plan.toml', field: 'default', what: { kind: 'defaultNotAChoice', block: 'plan' } }),
    ).toBe('plan says what it counts as before it is written, but it is not a choice.');
    expect(
      faultWords({
        file: 'blocks/plan/deep_needed.toml',
        field: 'default',
        what: { kind: 'defaultNotAValue', block: 'deep_needed', default: 'maybe' },
      }),
    ).toBe('deep_needed counts as maybe before it is written, which is not one of its values.');
    expect(
      faultWords({
        file: 'blocks/plan/deep_needed.toml',
        field: 'with_nothing_but.maybe',
        what: { kind: 'nothingButNotAValue', block: 'deep_needed', value: 'maybe' },
      }),
    ).toBe('deep_needed says what a return with maybe holds nothing else but, and maybe is not one of its values.');
    expect(
      faultWords({
        file: 'blocks/plan/deep_needed.toml',
        field: 'with_nothing_but.yes[0]',
        what: { kind: 'nothingButNotAnOutput', block: 'deep_needed', value: 'yes', output: 'code' },
      }),
    ).toBe('deep_needed says a return with yes may hold code, which no cell that writes deep_needed may write.');
    expect(faultWords({ file: 'blocks/test.toml', field: '', what: { kind: 'blockNamedTest' } })).toBe(
      "A block is named test, which a cell's when takes for a named test.",
    );
    expect(faultWords({ file: 'cells/D1.toml', field: 'when', what: { kind: 'emptyCondition' } })).toBe(
      "A cell's when or requires has no keys: it says nothing that must hold.",
    );
    expect(
      faultWords({ file: 'cells/R1.toml', field: 'task', what: { kind: 'noTaskFile', file: 'tasks/better_way.md' } }),
    ).toBe("The cell's task is written in tasks/better_way.md, which is not in the flow's directory.");
    expect(
      faultWords({ file: 'cells/R1.toml', field: 'task', what: { kind: 'taskFileEmpty', file: 'tasks/better_way.md' } }),
    ).toBe("The cell's task is written in tasks/better_way.md, which has no words: its agent would be told nothing to do.");
    expect(faultWords({ file: 'cells/R1.toml', field: 'task', what: { kind: 'taskFileOutside', file: '../x.md' } })).toBe(
      "The cell's task is written in ../x.md, a path that leaves the flow's directory or is not plain.",
    );
    expect(faultWords({ file: 'flow.toml', field: 'groups.plan', what: { kind: 'groupNameTaken', group: 'plan' } })).toBe(
      'The group plan has the name of a block or a datum of the flow.',
    );
    expect(faultWords({ file: 'flow.toml', field: 'groups.plan', what: { kind: 'groupEmpty', group: 'plan' } })).toBe(
      'The group plan names no block.',
    );
    expect(faultWords({ file: 'plan.toml', field: 'task', what: { kind: 'noTask' } })).toBe(
      "An agent's cell has no task, or one of no words: its agent would be told nothing to do.",
    );
    expect(faultWords({ file: 'check.toml', field: 'task', what: { kind: 'engineHasTask' } })).toBe(
      "An engine's cell has a task, which no agent reads.",
    );
    expect(faultWords({ file: 'check.toml', field: 'act', what: { kind: 'noAct' } })).toBe(
      "An engine's cell names no act to carry it out.",
    );
    expect(faultWords({ file: 'plan.toml', field: 'act', what: { kind: 'agentHasAct', act: 'merge' } })).toBe(
      'An agent carries the cell out, but the cell names the act "merge".',
    );
    expect(faultWords({ file: 'check.toml', field: 'effort', what: { kind: 'engineHasEffort' } })).toBe(
      "An engine's cell names a reasoning effort, which no agent runs at.",
    );
    expect(faultWords({ file: 'plan.toml', field: 'effort', what: { kind: 'noEffort' } })).toBe(
      "An agent's cell names no reasoning effort for its rounds to run at.",
    );
    expect(faultWords({ file: 'check.toml', field: 'act', what: { kind: 'unknownAct', act: 'deploy' } })).toBe(
      'The engine has no act named "deploy".',
    );
    // A name padded or empty shows as it is written.
    expect(faultWords({ file: 'check.toml', field: 'act', what: { kind: 'unknownAct', act: 'merge ' } })).toBe(
      'The engine has no act named "merge ".',
    );
  });

  it('say a fault of a cell that asks the owner, is spoken to or judges by the block, the verdict and the cell it is about', () => {
    const said = (field: string, what: Fault['what']) => faultWords({ file: 'cells/a.toml', field, what });
    const all = [
      said('outputs[1]', { kind: 'notItsOwn', block: 'plan_questions' }),
      said('outputs[1]', { kind: 'spokenToAndAsksNothing', block: 'plan_words' }),
      said('outputs[0]', { kind: 'verdictOfDialogues', verdict: 'verdict', dialogues: ['plan_review', 'code_review'] }),
      said('outputs[0]', { kind: 'verdictWithoutDialogue', verdict: 'verdict' }),
      said('engine_asks_in', { kind: 'cannotBeAskedIn', cell: 'check' }),
      said('split_question', { kind: 'cannotAskHowToSplit', question: 'split' }),
      said('do.design', { kind: 'notWatched', block: 'design' }),
    ];
    expect(all).toEqual([
      "The cell writes plan_questions, a block of the owner's answers or words that is not its own.",
      'The cell writes plan_words, its words with the owner, but asks the owner nothing.',
      'The cell hands in verdict, its verdict, and judges in plan_review, code_review, so its points could go in more than one.',
      'The cell hands in verdict, its verdict, and judges in no dialogue its points could go in.',
      "The engine cannot ask in check: it must be an agent's cell, on a line that may change the work, with words of its own.",
      "The cell names split as the question in which it asks how its work is to be split, but only an agent's cell that writes questions of its own can ask it.",
      'There is a do for design, but design is not watched.',
    ]);
    expect(new Set(all).size).toBe(all.length);
  });
});
