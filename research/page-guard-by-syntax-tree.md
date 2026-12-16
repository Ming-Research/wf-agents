# The page's source guard reads TypeScript's tree

For the engineers and reviewers of #1356. Keep this record with the decision about how the guard reads the page.
Replace the readings when a change to the reader is judged by a new comparison.

The comparison and the criterion were set in [the study of the old guard](page-guard-and-old-numbering-test-measured.md).
On the same fast workflow runner, alternate the old guard and the new guard for three rounds, each reading in a fresh
worker. Keep the new reader if its median is at most half the old one's and its findings agree on every tracked page
script. Compare the three rules by rule, line and message with all rules enabled, including on test scripts. Also repeat
that comparison with the reasons for defaults removed and compare the two verdicts on the edge cases.

Compare the versions with and without TypeScript's parent pointers, and with comments found at the end of the walk or
on first use. Keep either optimisation only if it saves more than the range (maximum minus minimum) of each set of
three readings.

## Cold readings

Run [49711548606](https://github.com/Ming-Research/wf-agents/actions/runs/49711548606), on probe commit
ffe5582f173bc071f00d08180c8ea8cd9858b3ae. Each reading includes starting a fresh worker, loading the guard and
scanning the same 137 sources. Each scan found zero places under the normal rule and file selection.

| Reader | First (ms) | Second (ms) | Third (ms) | Median (ms) |
|---|---:|---:|---:|---:|
| ESLint and typescript-eslint | 3875.7 | 3400.2 | 3399.9 | 3400.2 |
| TypeScript, with parent pointers, comments at the end of the walk | 954.6 | 947.8 | 944.4 | 947.8 |
| TypeScript, with parent pointers, comments on first use | 946.1 | 951.2 | 936.9 | 946.1 |

The new median is 28% of the old one. Finding comments on first use saves 1.7 ms, within the 10.2 and 14.3 ms ranges
of the two sets of readings. The guard finds comments at the end of the walk.

After the fixes for parenthesized optional chains and a UTF-8 BOM, the same comparison over 137 files gave these
readings. Every scan returned zero findings. [Run 49713459687](https://github.com/Ming-Research/wf-agents/actions/runs/49713459687)

| Reader | First (ms) | Second (ms) | Third (ms) | Median (ms) |
|---|---:|---:|---:|---:|
| ESLint and typescript-eslint | 2814.0 | 2594.8 | 2609.6 | 2609.6 |
| TypeScript, with parent pointers, comments at the end of the walk | 656.1 | 638.7 | 660.1 | 656.1 |
| TypeScript, with parent pointers, comments on first use | 655.1 | 656.8 | 659.6 | 656.8 |

The new median is 25% of the old one. Finding comments on first use saved no time in this comparison.

Rebuilding the probe from the repository patch gave the following readings over 137 files. Every scan returned
zero findings. [Run 49715045128](https://github.com/Ming-Research/wf-agents/actions/runs/49715045128)

| Reader | First (ms) | Second (ms) | Third (ms) | Median (ms) |
|---|---:|---:|---:|---:|
| ESLint and typescript-eslint | 2733.6 | 2514.4 | 2606.9 | 2606.9 |
| TypeScript, with parent pointers, comments at the end of the walk | 653.2 | 623.1 | 642.4 | 642.4 |
| TypeScript, with parent pointers, comments on first use | 633.0 | 636.0 | 638.4 | 636.0 |

The 6.4 ms median saving from finding comments on first use fell within the 30.1 ms range of the reader that
finds them at the end of the walk.

After the tagged template fix, the same 137 files took 2717.6, 2502.7 and 2591.8 ms with ESLint, and 638.1, 642.6
and 627.2 ms with the new reader. The medians were 2591.8 and 638.1 ms. Reading comments on first use took 643.2,
619.9 and 643.3 ms, with a median of 643.2 ms. Every scan returned zero findings.
[Run 49717607030](https://github.com/Ming-Research/wf-agents/actions/runs/49717607030)

The first three readings of [run 49710581991](https://github.com/Ming-Research/wf-agents/actions/runs/49710581991)
compare the same reader with and without parent pointers, in both cases still using a traversal stack to look up
ancestors. With pointers, the readings were 638.3, 609.7 and 576.0 ms. Without them, they were 566.9, 600.3 and
544.4 ms. The 42.8 ms median gap is smaller than the 55.9 and 62.3 ms ranges. The guard sets TypeScript's parent
pointers and uses them to look up ancestors.

The test that does the shared scan took 2.93 s at the base ([run 49711582168](https://github.com/Ming-Research/wf-agents/actions/runs/49711582168))
and 0.70 s with the new reader ([run 49711545567](https://github.com/Ming-Research/wf-agents/actions/runs/49711545567)).
These are Vitest test durations. The table includes the worker and parser startup.

## Findings

The probe in run 49711548606 reads all 285 tracked page scripts as they are, then reads them again with
`default:` replaced by `dflt:` so that the two default checks also compare the places normally covered by reasons.
There are no differences on either pass. The reported 16,992 old findings include both passes and all 73 extra
sources. The probe uses a test failure to put the readings and each difference in the workflow's output.

Run 49713459687 repeated both passes after the review fixes. All 285 scripts matched again. The 82 extra sources
included calls inside and outside optional chains and a shebang after a BOM. The same ten extra sources differed.
In a separate coverage probe, the old guard refused an unimported `.jsx` with two switch defaults, the new reader
produced a tree, ESLint marked the file ignored and the TypeScript projects left it outside their input files.

The differences are all in extra sources.

| Construct | Change in the guard | Other check |
|---|---|---|
| Calls to the private methods `#catch` and `#then` | The defaults rule no longer treats them as promise handlers. | No check reports the old verdict. |
| A sentence passed to the private method `#closest` | The words rule now treats it as possible page text. | No other check reports it. |
| Quoted names of abstract fields, abstract methods and auto-accessors | The words rule treats them as names of class members. | No check reports the old verdict. |
| `&constructor;` in a JSX attribute | The decoder keeps this unknown reference as written. The old decoder found an inherited object property and the words rule reported the attribute. | No other check reports the old finding. |
| Escaped backslash before `x` in a tagged template | The words rule uses the cooked spacing, which can reveal a sentence the old rule missed. | No other check reports the difference. |
| Invalid decimal or braced Unicode escape in a tagged template part | The words rule uses the raw text of that part. The old rule read some of its escapes as cooked text and could report a sentence that the raw part did not contain. | No other check reports the old finding. |
| Two `default` clauses in the same switch | The old parser rejected this during conversion to ESTree. The new guard sees a tree. | TypeScript `typecheck` reports TS1113 in its project. Page `lint` rejects it in `.ts`, `.tsx`, `.js`, `.mjs` and `.cjs`. |
| An initializer in a catch binding | The old parser rejected this during conversion to ESTree. | TypeScript `typecheck` reports TS1197 in its project. Page `lint` rejects it in `.ts` and `.tsx` through typescript-eslint and in `.js`, `.mjs` and `.cjs` through ESLint's parser. |
| An increment on a literal, `++1` | The old parser rejected this during conversion to ESTree. | TypeScript `typecheck` reports TS2357 in its project. Page `lint` rejects it in `.ts`, `.tsx`, `.js`, `.mjs` and `.cjs`. |

The JSX and tagged-template samples ran on the old guard in [run 49716643744](https://github.com/Ming-Research/wf-agents/actions/runs/49716643744).
The template verdict follows ECMAScript's [cooked and raw template values](https://tc39.es/ecma262/multipage/ecmascript-language-lexical-grammar.html#sec-template-literal-lexical-components).
All the focused samples passed with the new reader in [run 49717604397](https://github.com/Ming-Research/wf-agents/actions/runs/49717604397).
The last comparison still matched all 285 tracked scripts on both passes. [Run 49717607030](https://github.com/Ming-Research/wf-agents/actions/runs/49717607030)

The parser of the old guard first [checked the same TypeScript parse diagnostics](https://github.com/typescript-eslint/typescript-eslint/blob/v8.72.1/packages/typescript-estree/src/ast-converter.ts#L15-L22).
The new guard still reports the first of those diagnostics with its line. The checks in the last three rows come
from [the ESTree conversion](https://github.com/typescript-eslint/typescript-eslint/blob/v8.72.1/packages/typescript-estree/src/check-syntax-errors.ts).
The page's `typecheck` covers the TypeScript sources, tests, build scripts and Vite configuration. The page's
`lint` uses typescript-eslint for `.ts` and `.tsx` and the default JavaScript parser for `.js`, `.mjs` and `.cjs`.
These coverage claims come from `client/tsconfig.sources.json`, `client/tsconfig.tests.json` and `client/eslint.config.js`.
The guard also reads `.jsx`. Neither page check covers that extension: the ESLint configuration leaves it out and the
TypeScript projects leave `allowJs` off. No check reports two `default` clauses in an unimported `.jsx` file. The guard
continues to report any TypeScript parse diagnostic for that file.

## Reproducing the probe

Apply [the probe patch](page-guard-by-syntax-tree/probe.patch) to the work in a disposable commit. Put the three
old rule files from f8f128e196 under `client/src/guard/probe-old/`, keeping their names. Under
`client/src/guard/probe-new/` put copies of the five new modules (`syntax-tree.ts`, `jsx-entities.ts` and the three rules).
Add the `.ts` extensions to their relative imports for Node's module loader. In the copied `Source`, add an optional
`ranges` field of the same type as the walk's local `ranges`. At the end of `walk`, save the ranges to that field
when `globalThis.probeLazy` is true. Otherwise call `findComments` as usual. In `comments()`, call `findComments` with
the saved ranges if they exist and no comments have been found yet. The patch includes the JSX fixture and the probe
excludes its own files from the corpus. Use `run_tests` on that commit with these names.

- `the guard as it was and as it is > find which page checks read an unimported JSX file`
- `the guard as it was and as it is > give the same lines for string separators and syntax errors in scripts`
- `the guard as it was and as it is > find the same in every script of the page and in the extra sources`
- `the guard as it was and as it is > take this long, cold, each in a worker of its own`
