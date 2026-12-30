//! The repository's CI workflows as the engine relies on them. The engine runs the workflows the project declares
//! (`ci` in wf-agents.toml) by hand on the commit it gives, finds its own run by the value it gives (`call`) in the
//! run's name, and judges a run by the conclusions of its jobs and by the JUnit of its tests in the artifact
//! `test-results`, or by the CSV file of a measurement; so a job renamed, or added to the wrong workflow, or a trigger
//! changed, or JUnit left out, changes what a green run means. GitHub is the reference for the workflow syntax; the comments at the head of each
//! workflow say what it must and must not hold.

use std::collections::{HashMap, HashSet};
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use yaml_rust2::parser::{Event, Parser};
use yaml_rust2::scanner::ScanError;

fn workflow(file: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../.github/workflows")
        .join(file);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

/// The lines under a key at the top of a workflow file, up to the next top-level key: comments and blank lines left out.
fn block<'a>(text: &'a str, key: &str) -> Vec<&'a str> {
    let head = format!("{key}:");
    let mut out = Vec::new();
    for l in text.lines().skip_while(|l| !l.starts_with(&head)).skip(1) {
        let trimmed = l.trim();
        if trimmed.is_empty() || trimmed.starts_with('#') {
            continue;
        }
        if !l.starts_with(' ') {
            break;
        }
        out.push(l);
    }
    out
}

/// The keys one level down in a block: those at its smallest indentation.
fn children(lines: &[&str]) -> Vec<String> {
    let indent = |l: &str| l.len() - l.trim_start().len();
    let Some(least) = lines.iter().map(|l| indent(l)).min() else {
        return Vec::new();
    };
    (lines.iter())
        .filter(|l| indent(l) == least)
        .filter_map(|l| l.trim().split_once(':').map(|(k, _)| k.to_string()))
        .collect()
}

/// The lines of one key of a block, its own included: from its line to the next key at its indentation.
fn under<'a>(lines: &[&'a str], key: &str) -> Vec<&'a str> {
    let indent = |l: &str| l.len() - l.trim_start().len();
    let Some(at) = lines.iter().position(|l| l.trim().strip_suffix(':') == Some(key)) else {
        return Vec::new();
    };
    let depth = indent(lines[at]);
    let rest = lines[at + 1..].iter().take_while(|l| indent(l) > depth);
    std::iter::once(lines[at]).chain(rest.copied()).collect()
}

enum YamlValue {
    Scalar(String),
    Mapping(Vec<(usize, usize)>),
    Sequence(Vec<usize>),
    Alias(usize),
}

struct YamlNode {
    line: usize,
    value: YamlValue,
}

struct YamlError {
    line: usize,
    message: String,
}

impl YamlError {
    fn new(line: usize, message: impl Into<String>) -> Self {
        Self {
            line,
            message: message.into(),
        }
    }
}

impl From<ScanError> for YamlError {
    fn from(error: ScanError) -> Self {
        Self::new(error.marker().line(), error.info())
    }
}

struct StepScript<'a> {
    line: usize,
    node: usize,
    text: &'a str,
}

const BASH_STEP_SHELL: &str = "bash -e {0}";

#[derive(Clone, Copy)]
struct ShellDeclaration<'a> {
    line: usize,
    template: &'a str,
}

/// The nodes and source lines reported by the YAML parser. An alias carries the ID of its current anchor.
struct WorkflowYaml {
    nodes: Vec<YamlNode>,
    anchors: HashMap<usize, usize>,
}

impl WorkflowYaml {
    fn read(text: &str) -> Result<(Self, usize), YamlError> {
        let mut yaml = Self {
            nodes: Vec::new(),
            anchors: HashMap::new(),
        };
        let mut parser = Parser::new_from_str(text.strip_prefix('\u{feff}').unwrap_or(text));
        parser.next_token()?; // StreamStart
        let (event, mark) = parser.next_token()?;
        if event != Event::DocumentStart {
            return Err(YamlError::new(mark.line(), "expected a YAML document"));
        }
        let root = yaml.read_node(&mut parser)?;
        parser.next_token()?; // DocumentEnd
        let (event, mark) = parser.next_token()?;
        if event != Event::StreamEnd {
            return Err(YamlError::new(mark.line(), "expected a single YAML document"));
        }
        Ok((yaml, root))
    }

    fn read_node(&mut self, parser: &mut Parser<std::str::Chars<'_>>) -> Result<usize, YamlError> {
        let (event, mark) = parser.next_token()?;
        let (anchor, value) = match event {
            Event::Scalar(text, _, anchor, _) => (anchor, YamlValue::Scalar(text)),
            Event::Alias(anchor) => (0, YamlValue::Alias(anchor)),
            Event::SequenceStart(anchor, _) => {
                let mut items = Vec::new();
                while parser.peek()?.0 != Event::SequenceEnd {
                    items.push(self.read_node(parser)?);
                }
                parser.next_token()?;
                (anchor, YamlValue::Sequence(items))
            }
            Event::MappingStart(anchor, _) => {
                let mut fields = Vec::new();
                while parser.peek()?.0 != Event::MappingEnd {
                    fields.push((self.read_node(parser)?, self.read_node(parser)?));
                }
                parser.next_token()?;
                (anchor, YamlValue::Mapping(fields))
            }
            _ => return Err(YamlError::new(mark.line(), "expected a YAML node")),
        };
        let index = self.nodes.len();
        self.nodes.push(YamlNode {
            line: mark.line(),
            value,
        });
        if anchor != 0 {
            self.anchors.insert(anchor, index);
        }
        Ok(index)
    }

    fn resolve(&self, node: usize) -> usize {
        match self.nodes[node].value {
            YamlValue::Alias(anchor) => self.anchors[&anchor],
            _ => node,
        }
    }

    fn mapping(&self, node: usize) -> Result<&[(usize, usize)], YamlError> {
        match &self.nodes[self.resolve(node)].value {
            YamlValue::Mapping(fields) => Ok(fields),
            _ => Err(YamlError::new(self.nodes[node].line, "expected a YAML mapping")),
        }
    }

    fn scalar(&self, node: usize) -> Result<&str, YamlError> {
        match &self.nodes[self.resolve(node)].value {
            YamlValue::Scalar(text) => Ok(text),
            _ => Err(YamlError::new(self.nodes[node].line, "expected a YAML scalar")),
        }
    }

    fn field(&self, node: usize, name: &str) -> Result<Option<(usize, usize)>, YamlError> {
        let mut found = None;
        for &(key, value) in self.mapping(node)? {
            let text = self.scalar(key)?;
            if text == "<<" {
                return Err(YamlError::new(
                    self.nodes[key].line,
                    "YAML merge keys are not supported",
                ));
            }
            if text == name && found.replace((key, value)).is_some() {
                return Err(YamlError::new(self.nodes[key].line, format!("duplicate {name} key")));
            }
        }
        Ok(found)
    }

    fn shell_at(&self, node: usize) -> Result<Option<ShellDeclaration<'_>>, YamlError> {
        let Some((key, value)) = self.field(node, "shell")? else {
            return Ok(None);
        };
        let line = self.nodes[if self.resolve(node) == node { key } else { node }].line;
        Ok(Some(ShellDeclaration {
            line,
            template: self.scalar(value)?,
        }))
    }

    fn default_shell(&self, node: usize) -> Result<Option<ShellDeclaration<'_>>, YamlError> {
        if let Some((_, defaults)) = self.field(node, "defaults")?
            && let Some((_, run)) = self.field(defaults, "run")?
        {
            return self.shell_at(run);
        }
        Ok(None)
    }

    fn step_script(&self, step: usize) -> Result<Option<StepScript<'_>>, YamlError> {
        match (self.field(step, "run")?, self.field(step, "uses")?) {
            (Some((key, run)), None) => Ok(Some(StepScript {
                line: self.nodes[key].line,
                node: self.resolve(run),
                text: self.scalar(run)?,
            })),
            (None, Some((_, action))) => {
                self.scalar(action)?;
                Ok(None)
            }
            _ => Err(YamlError::new(
                self.nodes[step].line,
                "expected either run or uses in a step",
            )),
        }
    }

    fn runner_labels(&self, node: usize) -> Result<Vec<&str>, YamlError> {
        let node = if let YamlValue::Mapping(_) = &self.nodes[self.resolve(node)].value {
            let Some((_, labels)) = self.field(node, "labels")? else {
                return Ok(Vec::new());
            };
            labels
        } else {
            node
        };
        match &self.nodes[self.resolve(node)].value {
            YamlValue::Scalar(label) => Ok(vec![label]),
            YamlValue::Sequence(items) => items.iter().map(|&item| self.scalar(item)).collect(),
            _ => Ok(Vec::new()),
        }
    }

    fn check_runner(&self, job: usize, uses_implicit_shell: bool) -> Result<(), YamlError> {
        if let Some((key, _)) = self.field(job, "container")? {
            return Err(YamlError::new(self.nodes[key].line, "job containers default to sh"));
        }
        let Some((key, selection)) = self.field(job, "runs-on")? else {
            return Err(YamlError::new(
                self.nodes[job].line,
                "expected runs-on for a job with scripts",
            ));
        };
        // GitHub's standard images are selected by their exact scalar labels. Labels in a
        // group or a list can be assigned to nonstandard runners.
        if let YamlValue::Scalar(label) = &self.nodes[self.resolve(selection)].value {
            match label.to_ascii_lowercase().as_str() {
                "ubuntu-latest" | "ubuntu-22.04" | "ubuntu-24.04" | "ubuntu-26.04" | "ubuntu-22.04-arm"
                | "ubuntu-24.04-arm" | "ubuntu-26.04-arm" | "macos-latest" | "macos-15" | "macos-15-intel"
                | "macos-26" | "macos-26-intel" => return Ok(()),
                "windows-latest"
                | "windows-2022"
                | "windows-2025"
                | "windows-2025-vs2026"
                | "windows-11-arm"
                | "windows-11-vs2026-arm" => {
                    return Err(YamlError::new(self.nodes[key].line, "Windows runners default to pwsh"));
                }
                _ => {}
            }
        }
        let labels = self.runner_labels(selection)?;
        let self_hosted = labels.iter().any(|label| label.eq_ignore_ascii_case("self-hosted"));
        if self_hosted && labels.iter().any(|label| label.eq_ignore_ascii_case("windows")) {
            return Err(YamlError::new(self.nodes[key].line, "Windows runners default to pwsh"));
        }
        if self_hosted && labels.iter().any(|label| label.eq_ignore_ascii_case("linux")) {
            if uses_implicit_shell {
                return Err(YamlError::new(
                    self.nodes[key].line,
                    format!("self-hosted script tests require shell: {BASH_STEP_SHELL}"),
                ));
            }
            return Ok(());
        }
        Err(YamlError::new(
            self.nodes[key].line,
            "cannot establish the job's default Bash from runs-on",
        ))
    }

    fn read_steps(
        &self,
        job: usize,
        execution: bool,
        workflow_shell: Option<ShellDeclaration<'_>>,
        seen: &mut HashSet<usize>,
        scripts: &mut Vec<(usize, String)>,
    ) -> Result<(), YamlError> {
        let Some((_, steps)) = self.field(job, "steps")? else {
            return Ok(());
        };
        let YamlValue::Sequence(items) = &self.nodes[self.resolve(steps)].value else {
            return Err(YamlError::new(
                self.nodes[steps].line,
                "expected a YAML sequence of steps",
            ));
        };
        let job_shell = if execution {
            self.default_shell(job)?.or(workflow_shell)
        } else {
            None
        };
        let mut has_scripts = false;
        let mut uses_implicit_shell = false;
        for &step in items {
            let at_step = |mut error: YamlError| {
                if self.resolve(step) != step {
                    error.line = self.nodes[step].line;
                }
                error
            };
            let script = self.step_script(step).map_err(at_step)?;
            if let Some(script) = script {
                if execution {
                    match self.shell_at(step).map_err(at_step)?.or(job_shell) {
                        Some(shell) if shell.template != BASH_STEP_SHELL => {
                            return Err(YamlError::new(
                                shell.line,
                                format!("script tests require shell: {BASH_STEP_SHELL}"),
                            ));
                        }
                        Some(_) => {}
                        None => uses_implicit_shell = true,
                    }
                }
                has_scripts = true;
                if seen.insert(script.node) {
                    scripts.push((script.line, script.text.to_owned()));
                }
            }
        }
        if execution && has_scripts {
            self.check_runner(job, uses_implicit_shell)?;
        }
        Ok(())
    }

    fn scripts(&self, root: usize, execution: bool) -> Result<Vec<(usize, String)>, YamlError> {
        let mut scripts = Vec::new();
        let mut seen = HashSet::new();
        let workflow_shell = if execution { self.default_shell(root)? } else { None };
        if let Some((_, jobs)) = self.field(root, "jobs")? {
            for &(_, job) in self.mapping(jobs)? {
                self.read_steps(job, execution, workflow_shell, &mut seen, &mut scripts)?;
            }
        } else if !execution && let Some((_, runs)) = self.field(root, "runs")? {
            self.read_steps(runs, false, None, &mut seen, &mut scripts)?;
        } else {
            return Err(YamlError::new(
                self.nodes[root].line,
                "expected workflow jobs or a composite action",
            ));
        }
        Ok(scripts)
    }
}

/// Reads the run scripts and their key lines. For execution, check the shell of each use of a step.
fn scripts(text: &str, file: &str, execution: bool) -> Result<Vec<(usize, String)>, String> {
    WorkflowYaml::read(text)
        .and_then(|(yaml, root)| yaml.scripts(root, execution))
        .map_err(|error| format!("{file}:{}: {}", error.line, error.message))
}

fn workflow_scripts(file: &str) -> Vec<(usize, String)> {
    scripts(&workflow(file), file, true).unwrap_or_else(|e| panic!("{e}"))
}

#[test]
fn a_workflow_read_for_execution_must_use_the_default_shell() {
    let file = "example.yml";
    for (text, line) in [
        (
            "defaults:\n  run:\n    shell: bash\njobs:\n  test:\n    steps:\n      - run: echo hello\n",
            3,
        ),
        (
            "jobs:\n  test:\n    defaults:\n      run:\n        shell: bash\n    steps:\n      - run: echo hello\n",
            5,
        ),
        (
            "jobs:\n  test:\n    steps:\n      - shell: bash\n        run: echo hello\n",
            4,
        ),
        (
            "jobs:\n  test:\n    steps:\n      - run: |\n          echo hello\n        shell: bash\n",
            6,
        ),
        (
            "\u{feff}jobs:\n  test:\n    steps:\n      - shell: bash\n        run: echo hello\n",
            4,
        ),
    ] {
        let error = scripts(text, file, true).unwrap_err();
        assert!(error.starts_with(&format!("{file}:{line}: ")), "{error}");
    }

    let text = "\
jobs:
  test:
    runs-on: ubuntu-latest
    defaults:
      run:
        working-directory: client
    steps:
      - env: # The step's environment
          shell: bash
          run: just a variable
        run: |
          cat <<'DATA'
          shell: bash
          DATA
";
    let scripts = scripts(text, file, true).unwrap();
    assert_eq!(scripts, [(11, "cat <<'DATA'\nshell: bash\nDATA\n".to_owned())]);
}

#[test]
fn execution_reads_scripts_in_flow_mappings() {
    let text = "\
defaults: {run: {working-directory: client}}
jobs: {test: {runs-on: ubuntu-latest, steps: [{run: 'echo: hello'}]}}
";
    assert_eq!(
        scripts(text, "example.yml", true).unwrap(),
        [(2, "echo: hello".to_owned())]
    );
}

#[test]
fn execution_rejects_shell_overrides_in_flow_mappings_and_aliases() {
    let file = "example.yml";
    for (text, line) in [
        (
            "defaults: {run: {shell: bash}}\njobs:\n  test:\n    steps:\n      - run: echo hello\n",
            1,
        ),
        (
            "jobs:\n  test:\n    defaults:\n      run: {shell: bash}\n    steps:\n      - run: echo hello\n",
            4,
        ),
        (
            "jobs:\n  test:\n    steps:\n      - {shell: bash, run: echo hello}\n",
            4,
        ),
        (
            "jobs:\n  test:\n    env: &variables\n      shell: bash\n      run: echo hello\n    steps:\n      - *variables\n",
            7,
        ),
        (
            "\
jobs:
  build:
    runs-on: ubuntu-latest
    steps:
      - &shared
        run: echo build
  test:
    env: &shared
      run: echo test
      shell: bash
    steps:
      - *shared
",
            12,
        ),
    ] {
        let error = scripts(text, file, true).unwrap_err();
        assert!(error.starts_with(&format!("{file}:{line}: ")), "{error}");
        assert!(error.ends_with("script tests require shell: bash -e {0}"), "{error}");
    }

    let text = "\
env: {VALUE: &value just a scalar}
jobs:
  test:
    steps:
      - *value
";
    assert_eq!(
        scripts(text, file, true).unwrap_err(),
        "example.yml:5: expected a YAML mapping"
    );
}

#[test]
fn a_step_alias_survives_anchor_text_in_comments_and_scalars() {
    let file = "example.yml";
    for (comment, field) in [
        (" # See &shared above", ""),
        ("", "        name: See &shared above\n"),
        ("", "        name: 'See &shared above'\n"),
        ("", "        with: {note: \"See &shared above\"}\n"),
    ] {
        let text = format!(
            "\
jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - &shared
        run: echo timing
      - uses: ./some-action{comment}
{field}      - *shared
"
        );
        assert_eq!(scripts(&text, file, true).unwrap(), [(6, "echo timing".to_owned())]);
    }
}

#[test]
fn step_aliases_report_invalid_targets_at_the_reference() {
    let file = "example.yml";
    let read_alias = |fields| {
        let text = format!(
            "\
env: &step {{{fields}}}
jobs:
  test:
    steps:
      - *step
"
        );
        scripts(&text, file, true)
    };
    assert_eq!(
        [read_alias("VALUE: hello"), read_alias("run: [echo, hello]")],
        [
            Err("example.yml:5: expected either run or uses in a step".to_owned()),
            Err("example.yml:5: expected a YAML scalar".to_owned()),
        ]
    );
    assert!(read_alias("uses: ./some-action").unwrap().is_empty());
}

#[test]
fn shared_run_is_selected_once_and_its_uses_are_checked() {
    let file = "example.yml";
    let text = "\
jobs:
  test:
    runs-on: ubuntu-latest
    steps:
      - run: &body echo timing
      - run: *body
";
    let repeated = format!("{text}      - run: echo timing\n");
    assert_eq!(
        scripts(&repeated, file, true).unwrap(),
        [(5, "echo timing".to_owned()), (7, "echo timing".to_owned())]
    );
    let override_at_alias = format!("{text}        shell: bash\n");
    assert_eq!(
        scripts(&override_at_alias, file, true).unwrap_err(),
        "example.yml:7: script tests require shell: bash -e {0}"
    );
}

#[test]
fn a_job_checks_the_shell_of_aliased_run_defaults() {
    let file = "example.yml";
    let read = |defaults| {
        let text = format!(
            "\
jobs:
  source:
    runs-on: ubuntu-latest
    env: &run_defaults {{{defaults}}}
    steps:
      - &step
        run: echo timing
  reuse:
    runs-on: ubuntu-latest
    defaults:
      run: *run_defaults
    steps:
      - *step
"
        );
        scripts(&text, file, true)
    };
    assert_eq!(
        read("shell: bash").unwrap_err(),
        "example.yml:11: script tests require shell: bash -e {0}"
    );
    assert_eq!(read("").unwrap(), [(7, "echo timing".to_owned())]);
}

#[test]
fn execution_refuses_the_default_shell_of_a_job_container() {
    let text = "\
jobs:
  test:
    runs-on: ubuntu-latest
    container: debian:bookworm
    steps:
      - run: echo hello
";
    assert_eq!(
        scripts(text, "example.yml", true).unwrap_err(),
        "example.yml:4: job containers default to sh"
    );
}

#[test]
fn execution_refuses_the_default_shell_of_a_windows_job() {
    let text = "\
jobs:
  source:
    runs-on: ubuntu-latest
    steps:
      - &step
        run: echo hello
  reuse:
    runs-on: windows-latest
    steps:
      - *step
";
    assert_eq!(
        scripts(text, "example.yml", true).unwrap_err(),
        "example.yml:8: Windows runners default to pwsh"
    );
}

#[test]
fn execution_requires_a_known_default_shell_for_a_dynamic_runner() {
    let text = "\
jobs:
  test:
    runs-on: [self-hosted, \"${{ matrix.runner }}\"]
    steps:
      - run: echo hello
";
    assert_eq!(
        scripts(text, "example.yml", true).unwrap_err(),
        "example.yml:3: cannot establish the job's default Bash from runs-on"
    );
    let linux = text.replace("[self-hosted,", "[self-hosted, linux,");
    assert_eq!(
        scripts(&linux, "example.yml", true).unwrap_err(),
        "example.yml:3: self-hosted script tests require shell: bash -e {0}"
    );
    let configured = linux.replace(
        "    steps:",
        "    defaults:\n      run:\n        shell: bash -e {0}\n    steps:",
    );
    assert_eq!(
        scripts(&configured, "example.yml", true).unwrap(),
        [(8, "echo hello".to_owned())]
    );
    let without_linux = configured.replace("[self-hosted, linux,", "[self-hosted,");
    assert_eq!(
        scripts(&without_linux, "example.yml", true).unwrap_err(),
        "example.yml:3: cannot establish the job's default Bash from runs-on"
    );
}

#[test]
fn a_self_hosted_machine_label_does_not_establish_bash() {
    for machine in ["nuc", "14900k"] {
        let text = format!(
            "\
jobs:
  test:
    runs-on: [self-hosted, {machine}]
    steps:
      - run: echo hello
"
        );
        assert_eq!(
            scripts(&text, "example.yml", true).unwrap_err(),
            "example.yml:3: cannot establish the job's default Bash from runs-on",
            "{machine}"
        );
    }
}

#[test]
fn execution_uses_the_most_specific_bash_declaration() {
    for (workflow_shell, job_defaults, step_shell) in [
        ("bash -e {0}", "", ""),
        ("bash", "    defaults: {run: {shell: 'bash -e {0}'}}\n", ""),
        (
            "bash",
            "    defaults: {run: {shell: bash}}\n",
            "        shell: bash -e {0}\n",
        ),
    ] {
        let text = format!(
            "\
defaults:
  run:
    shell: {workflow_shell}
jobs:
  test:
    runs-on: [self-hosted, linux]
{job_defaults}    steps:
      - run: echo hello
{step_shell}"
        );
        let found = scripts(&text, "example.yml", true).unwrap();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].1, "echo hello");
    }
}

#[test]
fn custom_runner_labels_do_not_establish_the_default_shell() {
    for selection in [
        "ubuntu-build",
        "{group: build-runners, labels: ubuntu-build}",
        "{group: build-runners, labels: ubuntu-24.04}",
        "{group: build-runners, labels: macos-15}",
    ] {
        let text = format!(
            "\
jobs:
  test:
    runs-on: {selection}
    steps:
      - run: echo hello
"
        );
        assert_eq!(
            scripts(&text, "example.yml", true).unwrap_err(),
            "example.yml:3: cannot establish the job's default Bash from runs-on",
            "{selection}"
        );
    }
}

#[test]
fn syntax_check_reads_the_folded_body_of_a_composite_bash_step() {
    let text = "\
name: Display a greeting
description: Print a greeting
runs:
  using: composite
  steps:
    - shell: bash
      run: >-
        printf '%s\\n'
        hello
";
    assert_eq!(
        scripts(text, "action.yml", false).unwrap(),
        [(7, "printf '%s\\n' hello".to_owned())]
    );
}

// The full workflow keeps a job `check` that is red whenever `scope`, `tree` or a job of the code did not pass, cancelled
// ones included, and that makes the JUnit of those jobs one artifact. The four jobs of the code need `scope` and do not
// run where it says only the design tree changed, and none of them runs for a fork's pull request: `scope` and `tree`
// run on GitHub's machines for a fork too, so the guard is on each job of the code.
#[test]
fn the_full_workflow_keeps_the_checks_a_merge_waits_for() {
    let text = workflow("ci.yml");
    let jobs = block(&text, "jobs");
    let names = children(&jobs);
    for want in [
        "scope",
        "tree",
        "page",
        "page-tests",
        "lint",
        "test",
        "oldest-git",
        "limit-again",
        "check",
    ] {
        assert!(names.iter().any(|n| n == want), "no job {want} in {names:?}");
    }
    let check = under(&jobs, "check").join("\n");
    assert!(
        check.contains("needs: [scope, tree, page, page-tests, lint, test, oldest-git, limit-again]"),
        "{check}"
    );
    assert!(check.contains("if: ${{ always() &&"), "{check}");
    assert!(check.contains(r#"[ "$r" = success ] || red=true"#), "{check}");
    for job in ["scope", "tree", "page", "check"] {
        assert!(
            !under(&jobs, job).iter().any(|l| l.starts_with("    name:")),
            "the job {job} is given another name, which the engine would not find"
        );
    }
    let tests = under(&jobs, "page-tests");
    assert!(tests.contains(&"    name: page tests"), "{tests:?}");
    for job in ["page", "page-tests", "lint", "test", "oldest-git"] {
        let lines = under(&jobs, job);
        let condition = lines
            .iter()
            .find(|l| l.starts_with("    if:"))
            .copied()
            .unwrap_or_default();
        assert!(lines.contains(&"    needs: scope"), "{job} does not need scope");
        assert!(
            condition.contains("needs.scope.outputs.tree_only != 'true'"),
            "{job} runs where only the design tree changed: {condition}"
        );
        assert!(
            condition.contains("github.event.pull_request.head.repo.full_name == github.repository"),
            "{job} runs for a fork's pull request: {condition}"
        );
    }
    for job in ["scope", "tree"] {
        let lines = under(&jobs, job);
        assert!(
            lines.iter().any(|l| l.trim() == "runs-on: ubuntu-24.04"),
            "{job} is not on GitHub's machines"
        );
    }
}

#[test]
fn the_whole_rust_lint_and_the_change_lint_have_distinct_check_names() {
    let full = workflow("ci.yml");
    let full_jobs = block(&full, "jobs");
    let full_lint = under(&full_jobs, "lint");
    assert!(!full_lint.is_empty(), "the full workflow has no Rust lint job");
    let whole_name = full_lint
        .iter()
        .find_map(|line| line.strip_prefix("    name: "))
        .unwrap_or("lint");

    let fast = workflow("fast.yml");
    let fast_jobs = block(&fast, "jobs");
    let change_lint = under(&fast_jobs, "lint");
    assert!(!change_lint.is_empty(), "the fast workflow has no change lint job");
    let change_name = change_lint
        .iter()
        .find_map(|line| line.strip_prefix("    name: "))
        .unwrap_or("lint");

    assert_ne!(whole_name, change_name, "the engine matches checks by name");
    let declaration: toml::Table = read(&root().join("wf-agents.toml")).parse().expect("a declaration");
    let declared = declaration["ci"]["fast"]["checks"].as_array().expect("named checks");
    let dispatch = under(&block(&fast, "on"), "workflow_dispatch");
    assert!(under(&dispatch, "checks").contains(&"        default: '[]'"));
    for name in [change_name, whole_name] {
        assert!(
            declared.iter().any(|check| check.as_str() == Some(name)),
            "missing {name}"
        );
        let job = under(&fast_jobs, name);
        let displayed = job
            .iter()
            .find_map(|line| line.strip_prefix("    name: "))
            .unwrap_or(name);
        assert_eq!(displayed, name, "the engine reads the displayed job name");
        let condition = format!("    if: ${{{{ contains(fromJSON(inputs.checks || '[]'), '{name}') }}}}");
        assert!(job.contains(&condition.as_str()), "{name}: {job:?}");
    }
}

// `scope` says only the design tree changed where GitHub lists at least one file of the change, fewer than the 300 it
// stops at, and every file and every old path of a renamed file is under `design/`; where the answer is missing, not what
// it should be, or lists a file outside, it says not, and every job runs. The script of the step that says it is run
// under bash on made answers: a wrong "only the tree" skips the whole suite, and no other test reaches it. About twenty
// milliseconds a case, which is the start of python.
#[test]
fn scope_says_only_the_design_tree_changed_only_where_every_file_listed_is_in_it() {
    let found: Vec<String> = workflow_scripts("ci.yml")
        .into_iter()
        .map(|(_, script)| script)
        .filter(|script| script.contains("tree_only="))
        .collect();
    assert_eq!(found.len(), 1, "scripts of ci.yml that say where only the tree changed");
    let files = |names: &[&str]| {
        let files: Vec<String> = names.iter().map(|n| format!(r#"{{"filename":"{n}"}}"#)).collect();
        format!(r#"{{"files":[{}]}}"#, files.join(","))
    };
    let many = |count: usize| {
        let names: Vec<String> = (0..count).map(|n| format!("design/a{n}.md")).collect();
        files(&names.iter().map(String::as_str).collect::<Vec<_>>())
    };
    let renamed = r#"{"files":[{"filename":"design/moved.rs","previous_filename":"crates/carry/src/moved.rs","status":"renamed"}]}"#;
    let renamed_within =
        r#"{"files":[{"filename":"design/b.md","previous_filename":"design/a.md","status":"renamed"}]}"#;
    let cases: [(&str, Option<String>, &str); 14] = [
        ("one file of the tree", Some(files(&["design/decisions/a.md"])), "true"),
        (
            "several, in both directories of the tree",
            Some(files(&["design/principles/a.md", "design/decisions/b.md"])),
            "true",
        ),
        (
            "a file renamed within the tree",
            Some(renamed_within.to_string()),
            "true",
        ),
        ("299 files, all of the tree", Some(many(299)), "true"),
        (
            "a file of the code beside the tree's",
            Some(files(&["design/a.md", "crates/carry/src/lib.rs"])),
            "false",
        ),
        (
            "a file whose name only begins like the tree's",
            Some(files(&["design-notes/a.md"])),
            "false",
        ),
        (
            "a file renamed out of the code into the tree",
            Some(renamed.to_string()),
            "false",
        ),
        ("no file listed", Some(files(&[])), "false"),
        ("300 files, which GitHub may have cut", Some(many(300)), "false"),
        (
            "no files key, as GitHub answers a request it refuses",
            Some(r#"{"message":"Not Found"}"#.to_string()),
            "false",
        ),
        ("files that are no list", Some(r#"{"files":null}"#.to_string()), "false"),
        ("an entry with no name", Some(r#"{"files":[{}]}"#.to_string()), "false"),
        ("an answer that is no JSON", Some("not json".to_string()), "false"),
        ("no answer, the request having failed", None, "false"),
    ];
    for (case, answer, says) in cases {
        let dir = tempfile::tempdir().unwrap();
        if let Some(answer) = answer {
            std::fs::write(dir.path().join("compare.json"), answer).unwrap();
        }
        let out = dir.path().join("output");
        let env = [
            ("RUNNER_TEMP", dir.path().to_str().unwrap()),
            ("GITHUB_OUTPUT", out.to_str().unwrap()),
        ];
        run_script(&found[0], dir.path(), &env);
        assert_eq!(read(&out), format!("tree_only={says}\n"), "{case}");
    }
}

// Where `scope` says only the design tree changed, `check` is red unless `scope` and `tree` passed, and a job of the code
// that did not run is no fault; anywhere else a job of the code that was skipped, cancelled or failed makes it red. A
// few milliseconds each, under bash, the `gh` that reads the failed jobs' logs stood in for.
#[test]
fn check_passes_a_run_of_only_the_design_tree_and_is_red_for_a_job_not_run_anywhere_else() {
    let found: Vec<String> = workflow_scripts("ci.yml")
        .into_iter()
        .map(|(_, script)| script)
        .filter(|script| script.contains("red=false"))
        .collect();
    assert_eq!(
        found.len(),
        1,
        "scripts of ci.yml that sum up the jobs: {}",
        found.len()
    );
    let dir = tempfile::tempdir().unwrap();
    let gh = dir.path().join("gh.sh");
    std::fs::write(&gh, "gh() { return 1; }\n").unwrap();
    let run = |scope: &str, tree: &str, code: [&str; 5], tree_only: &str| {
        let [page, tests, lint, test, oldest] = code;
        let env = [
            ("SCOPE", scope),
            ("TREE", tree),
            ("PAGE", page),
            ("PAGE_TESTS", tests),
            ("LINT", lint),
            ("TEST", test),
            ("OLDEST_GIT", oldest),
            ("TREE_ONLY", tree_only),
            ("BASH_ENV", gh.to_str().unwrap()),
            ("GITHUB_REPOSITORY", "owner/repository"),
            ("GITHUB_RUN_ID", "1"),
            ("GITHUB_RUN_ATTEMPT", "1"),
            ("RUNNER_TEMP", dir.path().to_str().unwrap()),
        ];
        try_script(&found[0], dir.path(), &env).0.success()
    };
    let ok = ["success"; 5];
    let skipped = ["skipped"; 5];
    assert!(run("success", "success", ok, "false"), "a run of the whole code passes");
    assert!(
        run("success", "success", skipped, "true"),
        "a run of only the tree passes"
    );
    assert!(
        !run("success", "success", skipped, "false"),
        "jobs not run where the code changed"
    );
    assert!(
        !run("success", "success", skipped, ""),
        "jobs not run where `scope` said nothing"
    );
    assert!(!run("success", "failure", skipped, "true"), "the tree check failed");
    assert!(
        !run("success", "skipped", skipped, "true"),
        "the tree check did not run"
    );
    assert!(!run("failure", "success", skipped, "true"), "`scope` failed");
    assert!(!run("skipped", "success", skipped, ""), "`scope` did not run");
    assert!(
        !run(
            "success",
            "success",
            ["success", "cancelled", "success", "success", "success"],
            "true"
        ),
        "a job of the code cancelled, though only the tree changed"
    );
    assert!(
        !run(
            "success",
            "success",
            ["success", "success", "failure", "success", "success"],
            "false"
        ),
        "a job of the code failed"
    );
    assert!(
        !run(
            "success",
            "success",
            ["success", "success", "success", "success", "failure"],
            "false"
        ),
        "the oldest git's job failed"
    );
}

// The jobs `check` prints the logs of are chosen by the filter it gives `gh --jq`: reference is jq's own semantics, which
// the filter is run through here, on made lists of the run's jobs, with a `gh` that applies the filter it is given to the
// list and answers a log request with one line. Where only the design tree changed, a job of the code that was skipped
// is not listed, and one that failed or has not ended is; anywhere else a skipped one is listed too. A job of another
// name (`check` itself) is never listed. About fifteen milliseconds a case (bash and jq start); the stub of the test
// before this one answers nothing, so the filter is read by no other test.
#[test]
fn check_lists_the_jobs_that_did_not_pass_and_leaves_out_those_not_run_for_a_change_of_only_the_tree() {
    let found: Vec<String> = workflow_scripts("ci.yml")
        .into_iter()
        .map(|(_, script)| script)
        .filter(|script| script.contains("red=false"))
        .collect();
    assert_eq!(found.len(), 1, "scripts of ci.yml that sum up the jobs");
    let dir = tempfile::tempdir().unwrap();
    let jobs = r#"{"jobs":[
        {"id":1,"name":"scope","conclusion":"success"},
        {"id":2,"name":"tree","conclusion":"success"},
        {"id":3,"name":"page","conclusion":"skipped"},
        {"id":4,"name":"page tests","conclusion":null,"status":"queued"},
        {"id":5,"name":"rust-workspace-lint","conclusion":"skipped"},
        {"id":6,"name":"test","conclusion":"failure"},
        {"id":7,"name":"check","conclusion":null,"status":"in_progress"}]}"#;
    std::fs::write(dir.path().join("jobs.json"), jobs).unwrap();
    let gh = dir.path().join("gh.sh");
    std::fs::write(
        &gh,
        r#"gh() {
  local filter="" a
  while [ $# -gt 0 ]; do
    if [ "$1" = --jq ]; then filter=$2; fi
    a=$1; shift
  done
  if [ -n "$filter" ]; then jq -r "$filter" "$RUNNER_TEMP/jobs.json"; else echo "log line"; fi
}
"#,
    )
    .unwrap();
    let run = |tree_only: &str, tree: &str, others: &str| {
        let env = [
            ("SCOPE", "success"),
            ("TREE", tree),
            ("PAGE", others),
            ("PAGE_TESTS", others),
            ("LINT", others),
            ("TEST", "failure"),
            ("OLDEST_GIT", others),
            ("TREE_ONLY", tree_only),
            ("BASH_ENV", gh.to_str().unwrap()),
            ("GITHUB_REPOSITORY", "owner/repository"),
            ("GITHUB_RUN_ID", "1"),
            ("GITHUB_RUN_ATTEMPT", "1"),
            ("RUNNER_TEMP", dir.path().to_str().unwrap()),
        ];
        let (status, said) = try_script(&found[0], dir.path(), &env);
        assert!(!status.success(), "a run with a failed job ends red: {said}");
        said.lines()
            .find(|l| l.starts_with("Did not pass:"))
            .unwrap_or_else(|| panic!("no line of the jobs that did not pass: {said}"))
            .to_string()
    };
    assert_eq!(
        run("true", "success", "skipped"),
        "Did not pass: page tests, test.",
        "only the tree changed: the skipped jobs of the code are left out"
    );
    assert_eq!(
        run("false", "success", "skipped"),
        "Did not pass: page, page tests, rust-workspace-lint, test.",
        "the code changed: a skipped job is one that did not pass"
    );
    assert_eq!(
        run("", "success", "skipped"),
        "Did not pass: page, page tests, rust-workspace-lint, test.",
        "`scope` said nothing"
    );
}

// The full workflow runs when the engine asks for it by hand, and once for a pull request into `main` that is neither a
// work's nor a fork's: when it is opened as ready for review, or made ready for review. A draft runs nothing, and nor
// does a push to a pull request or to `main`: the engine reads only the runs it asked for, which the pull request of a
// work's branch would only repeat; forks run only the public checks; nothing reads a push to `main`;
// and a pull request checked at each push runs rounds that the next push makes useless.
#[test]
fn the_full_workflow_runs_by_hand_and_on_the_pull_requests_of_neither_a_work_nor_a_fork() {
    let text = workflow("ci.yml");
    let on = block(&text, "on");
    assert_eq!(children(&on), ["workflow_call", "workflow_dispatch", "pull_request"]);
    let branches: Vec<&str> = (under(&on, "pull_request").iter())
        .filter_map(|l| l.trim().strip_prefix("- "))
        .collect();
    assert_eq!(branches, ["main"], "the branches of pull_request");
    // Only these two events of a pull request: a push (`synchronize`) or a reopening starts no run. Written on one line,
    // so that the lines above, which read the list of branches, see none of them.
    assert!(
        under(&on, "pull_request")
            .iter()
            .any(|l| l.trim() == "types: [opened, ready_for_review]"),
        "the types of pull_request"
    );
    assert!(
        !text.contains("refs/heads/next") && !text.lines().any(|l| l.trim() == "- next"),
        "the branch `next` is no part of the workflow"
    );
    let jobs = block(&text, "jobs");
    // The prefix of a work's branch is the engine's: ci.yml must name the one the engine gives its branches.
    let branch = carry::git::place(Path::new("/data"), "tag", store::WorkNumber(1)).branch;
    assert!(branch.starts_with(carry::git::BRANCH_PREFIX), "{branch}");
    let work = format!("!startsWith(github.head_ref, '{}')", carry::git::BRANCH_PREFIX);
    // What each job's own `if` says is checked whole, not by its parts: the same parts joined by other operators run a
    // fork's code in the jobs of a trusted branch or red a work's pull request, and nothing before the merge evaluates them.
    // The jobs of the code also stay out of a run where only the design tree changed, as `scope` says. They need
    // `scope`, which is skipped for a draft, so they carry no term for it.
    let guard = format!(
        "if: ${{{{ needs.scope.outputs.tree_only != 'true' && (github.event_name != 'pull_request' || (github.event.pull_request.head.repo.full_name == github.repository && {work})) }}}}"
    );
    // `scope` and `tree` build nothing and run on GitHub's machines, so a fork's pull request gets them; a work's of this
    // repository does not, as with `check`. A draft pull request is opened without a run: it runs when it is made ready
    // for review.
    let ready = "(github.event_name != 'pull_request' || !github.event.pull_request.draft)";
    let light = format!(
        "if: ${{{{ {ready} && (github.event_name != 'pull_request' || github.event.pull_request.head.repo.full_name != github.repository || {work}) }}}}"
    );
    // `check` is skipped with the rest on a work's pull request of this repository, so that the run is not red there; on a
    // fork's, whatever its branch is called, it stays, red, since its jobs are skipped.
    let check = format!(
        "if: ${{{{ always() && {ready} && (github.event_name != 'pull_request' || github.event.pull_request.head.repo.full_name != github.repository || {work}) }}}}"
    );
    for (job, want) in [
        ("scope", &light),
        ("tree", &light),
        ("page", &guard),
        ("page-tests", &guard),
        ("lint", &guard),
        ("test", &guard),
        ("oldest-git", &guard),
        ("check", &check),
        (
            "limit-again",
            &format!(
                "if: ${{{{ !cancelled() && github.event_name == 'pull_request' && !github.event.pull_request.draft && github.event.pull_request.head.repo.full_name == github.repository && {work} && needs.scope.outputs.tree_only != 'true' }}}}"
            ),
        ),
    ] {
        // The job's own condition stands at the job's indentation; those of its steps are deeper.
        let own: Vec<&str> = (under(&jobs, job).into_iter())
            .filter(|l| l.starts_with("    if:"))
            .map(str::trim)
            .collect();
        assert_eq!(own, [want.as_str()], "the condition of the job {job}");
    }
}

// The engine alone can place a measurement on a machine reserved for it. Ordinary checks run on GitHub.
#[test]
fn only_the_engine_puts_a_job_on_the_machine_it_dispatches_to_alone() {
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.github/workflows");
    let mut files: Vec<String> = std::fs::read_dir(&dir)
        .expect("the workflows are listed")
        .map(|entry| entry.expect("an entry").file_name().to_string_lossy().into_owned())
        .filter(|name| name.ends_with(".yml"))
        .collect();
    files.sort();
    assert!(files.len() >= 7, "the workflows are found: {files:?}");
    for file in &files {
        let text = workflow(file);
        for line in text.lines() {
            let named = (line.split(|c: char| !c.is_alphanumeric())).any(|word| word.eq_ignore_ascii_case("nuc"));
            assert!(
                !named,
                "{file} names the label of a machine only the engine dispatches to: {line:?}"
            );
        }
        if file == "measure.yml" {
            let hosted: Vec<&str> = (text.lines())
                .filter(|line| line.trim_start().starts_with("runs-on:") && line.contains("self-hosted"))
                .collect();
            assert!(!hosted.is_empty(), "{file} has a job on a machine of the project's own");
            for line in hosted {
                assert!(
                    line.contains("inputs.runner"),
                    "{file}: a self-hosted job picks no machine: {line:?}"
                );
            }
        }
    }
}

// A workflow the engine runs by hand takes the commit to test, the value that finds its run and the machine the engine
// picked, and its name holds the value and the machine, so that the engine tells its run from every other of the workflow
// and, after it started again, knows which machine the run is on; each job tests that commit.
#[test]
fn each_workflow_the_engine_runs_takes_a_commit_a_call_and_a_machine_and_names_its_run_by_them() {
    for file in ["ci.yml", "fast.yml"] {
        let text = workflow(file);
        let dispatch = under(&block(&text, "on"), "workflow_dispatch");
        let inputs = children(&under(&dispatch, "inputs")[1..]);
        for input in ["commit", "call", "runner"] {
            assert!(
                inputs.iter().any(|i| i == input),
                "{file}: no input {input} in {inputs:?}"
            );
        }
        let run_name = text.lines().find(|l| l.starts_with("run-name:")).unwrap_or_default();
        assert!(run_name.contains("inputs.call"), "{file}: {run_name:?}");
        assert!(
            run_name.contains(" on ") && run_name.contains("inputs.runner"),
            "{file}: {run_name:?}"
        );
    }
    let jobs = workflow("ci.yml");
    let jobs = block(&jobs, "jobs");
    for job in ["scope", "tree", "page", "page-tests", "oldest-git"] {
        assert!(
            under(&jobs, job)
                .iter()
                .any(|l| l.trim() == "ref: ${{ inputs.commit }}"),
            "the checkout of {job} is not at the commit given"
        );
    }
}

// A request may read a build but cannot replace it. Only a push to main or a manual warm of its own
// ref writes the cache. The lint and tests have different outputs, even on one commit.
#[test]
fn hosted_checks_read_the_build_of_their_role_and_only_the_warm_workflow_saves_it() {
    let action = read(&root().join(".github/actions/hosted/action.yml"));
    assert!(action.contains("actions/cache/restore@"));
    assert!(!action.contains("actions/cache/save@"));
    assert!(action.contains("$ROLE-${SETTINGS:?}") && action.contains("git rev-parse HEAD^{tree}"));
    assert!(action.contains("hashFiles('rust-toolchain.toml', '.cargo/config.toml')"));
    assert!(action.contains("hashFiles('Cargo.lock', 'Cargo.toml')"));
    assert!(action.contains("inputs.warm != 'true' && steps.build.outputs.base"));
    assert!(action.contains("git rev-parse HEAD:client") && action.contains("target/page-inputs"));
    assert!(action.contains("target\n          client/dist"));
    assert!(action.contains("npm ci") && action.contains("steps.packages.outputs.cache-hit != 'true'"));
    for file in ["ci.yml", "fast.yml", "work-builds.yml"] {
        let text = workflow(file);
        let jobs = block(&text, "jobs");
        for name in children(&jobs) {
            let job = under(&jobs, &name);
            assert!(job.contains(&"    runs-on: ubuntu-24.04"), "{file}: {name}");
        }
        if file == "work-builds.yml" {
            assert_eq!(children(&block(&text, "on")), ["push", "workflow_dispatch"]);
            assert!(text.contains("branches: [main]") && !text.contains("inputs.commit"));
            assert!(text.contains("actions/cache/save@") && text.contains("steps.tools.outputs.key"));
            assert!(text.contains("warm: 'true'") && text.contains("target\n            client/dist"));
            assert!(text.contains("role: [test, lint]") && text.contains("python3 -I ci/fast_lint.py"));
            assert!(text.contains("cargo nextest run --workspace --locked --cargo-profile ci --profile ci --no-run"));
        } else {
            assert!(!text.contains("actions/cache/save@"));
            let mut roles = vec![("lint", "lint"), ("test", "test")];
            if file == "fast.yml" {
                roles.push(("rust-workspace-lint", "lint"));
            }
            for (name, role) in roles {
                let job = under(&jobs, name).join("\n");
                assert!(job.contains("ref: ${{ inputs.commit }}") && job.contains("uses: ./.github/actions/hosted"));
                assert!(job.contains(&format!("role: {role}")), "{file}: {name}");
                if (file == "ci.yml" && role == "lint") || name == "rust-workspace-lint" {
                    assert!(
                        job.contains("uses: ./.github/actions/rust-workspace-lint"),
                        "{file}: {name}"
                    );
                } else if file == "ci.yml" {
                    assert!(job.contains("ci/fast_lint.py --page-for page"), "{file}: {role}");
                }
            }
        }
    }
    assert!(script_of("fast.yml", "ci/fast_rust_tests.py").contains(" --cargo-profile ci "));
}

// A test's stop comes from the engine: the line it gives as the input `test_stop`, in whole seconds, is put in a copy of
// nextest's file, which the step of ci.yml runs nextest with; with none, nextest runs with the repository's file as it
// is, and a value that is no whole number of seconds fails the step before any test runs. The step is run under bash
// with a `cargo` that says what it was given, and the copy it names is read as TOML, which also holds the repository's
// file to carry no `[profile.ci]` table of its own, as the copy would then name it twice. How fast.yml gives the stop
// to the command that runs its tests is the next test's. A few milliseconds under bash.
#[test]
fn the_stop_the_engine_gives_goes_into_a_copy_of_nextests_file_and_with_none_the_file_is_used_as_it_is() {
    for file in ["ci.yml", "fast.yml"] {
        let text = workflow(file);
        let on = block(&text, "on");
        let dispatch = under(&on, "workflow_dispatch");
        let inputs = children(&under(&dispatch, "inputs")[1..]);
        assert!(
            inputs.iter().any(|i| i == "test_stop"),
            "{file}: no input test_stop in {inputs:?}"
        );
    }
    // The full workflow and the fast workflow's check of every Rust test run them by one action.
    let script = rust_tests_script();
    let dir = tempfile::tempdir().unwrap();
    // The runner's temporary directory, which the runner makes before the job begins.
    let temp = dir.path().join("temp");
    std::fs::create_dir_all(&temp).unwrap();
    std::fs::create_dir_all(dir.path().join(".config")).unwrap();
    let repository = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../.config/nextest.toml");
    std::fs::copy(repository, dir.path().join(".config/nextest.toml")).unwrap();
    let calls = dir.path().join("calls");
    let cargo = dir.path().join("cargo.sh");
    std::fs::write(&cargo, format!("cargo() {{ echo \"$*\" >> '{}'; }}\n", calls.display())).unwrap();
    let run = |stop: &str| {
        std::fs::write(&calls, "").unwrap();
        let env = [
            ("BASH_ENV", cargo.to_str().unwrap()),
            ("RUNNER_TEMP", temp.to_str().unwrap()),
            ("TEST_STOP", stop),
        ];
        let (status, said) = try_script(&script, dir.path(), &env);
        (status.success(), said, read(&calls))
    };
    // The config file each call of nextest names.
    let named = |calls: &str| -> Vec<String> {
        calls
            .lines()
            .filter(|call| call.starts_with("nextest run"))
            .map(|call| {
                let mut words = call.split_whitespace().skip_while(|w| *w != "--config-file");
                words.nth(1).expect("the call names a config file").to_string()
            })
            .collect()
    };
    let (ok, said, calls) = run("");
    assert!(ok, "{said}");
    assert!(!named(&calls).is_empty(), "nextest was run: {calls}");
    assert!(
        named(&calls).iter().all(|config| config == ".config/nextest.toml"),
        "{calls}"
    );
    let (ok, said, calls) = run("12");
    assert!(ok, "{said}");
    assert!(!named(&calls).is_empty(), "nextest was run: {calls}");
    for config in named(&calls) {
        let config: toml::Table = read(&dir.path().join(&config)).parse().expect("the copy is TOML");
        let profile = &config["profile"]["ci"];
        assert_eq!(profile["slow-timeout"]["period"].as_str(), Some("12s"), "{config}");
        assert_eq!(
            profile["slow-timeout"]["terminate-after"].as_integer(),
            Some(1),
            "{config}"
        );
        assert_eq!(profile["junit"]["path"].as_str(), Some("junit.xml"), "{config}");
    }
    for wrong in ["twelve", "0", "1.5", "-3", "12 s"] {
        let (ok, said, calls) = run(wrong);
        assert!(
            !ok && said.contains("test_stop is not a whole number of seconds"),
            "{wrong}: {said}"
        );
        assert_eq!(calls, "", "{wrong}: no test runs");
    }
}

// What a run uploads for the engine is JUnit, all of it in the one artifact `test-results`: the full workflow's jobs
// each upload theirs in a file named by the job, nextest's of the Rust tests and vitest's of the page's tests, and the
// job `check` makes them one; the fast workflow uploads its own, in a directory named by its job `test`, so that the
// engine reads each file in it as the job's. The job `tree` always uploads a file, so that a run of only the design
// tree has results the engine reads.
#[test]
fn every_test_of_a_run_is_reported_as_junit_in_the_artifact_test_results() {
    let text = workflow("ci.yml");
    let jobs = block(&text, "jobs");
    let tests = under(&jobs, "page-tests").join("\n");
    assert!(
        tests.contains("--reporter=junit") && tests.contains("page tests.xml"),
        "{tests}"
    );
    assert!(tests.contains("name: junit-page-tests"), "{tests}");
    assert!(tests.contains("JOB: page tests"), "{tests}");
    let page = under(&jobs, "page").join("\n");
    assert!(
        !page.contains("--reporter=junit") && !page.contains("npm test") && !page.contains("playwright"),
        "the job page runs the page's tests: {page}"
    );
    assert!(
        page.contains("name: junit-page") && page.contains("JOB: page"),
        "{page}"
    );
    let tree = under(&jobs, "tree").join("\n");
    assert!(
        tree.contains("name: junit-tree") && tree.contains("JOB: tree"),
        "{tree}"
    );
    let test = under(&jobs, "test").join("\n");
    assert!(
        test.contains("JOB: test\n")
            && test.contains("path: ${{ runner.temp }}/test.xml")
            && test.contains("name: junit-test"),
        "{test}"
    );
    let check = under(&jobs, "check").join("\n");
    assert!(!check.contains("actions/upload-artifact/merge@"), "{check}");
    assert!(
        check.contains("name: test-results") && check.contains("path: ${{ runner.temp }}/test-results"),
        "{check}"
    );
    let fast = workflow("fast.yml");
    assert!(fast.contains("name: test-results"), "fast.yml uploads no test-results");
    assert!(
        fast.lines()
            .any(|l| l.trim() == "path: ${{ runner.temp }}/test-results"),
        "fast.yml uploads the directory of the results, which holds the directory of the job `test`"
    );
    for command in ["ci/fast_rust_tests.py", "ci/fast_page_tests.py"] {
        let script = script_of("fast.yml", command);
        assert!(
            script.contains("--results \"$RUNNER_TEMP/test-results/test\""),
            "{command} does not write the results in the directory of the job `test`, which the engine reads as the \
             job's: {script}"
        );
    }
}

// The seconds each step of the fast check took, which the engine reads to judge each step by its own history: the lint
// job writes its file in a directory named by the job, `lint`, under the directory it uploads as an artifact of its own
// (`test-results-lint`, since an artifact is written by one job), so that the engine reads it as the job's; and each
// command of the tests job writes its file into the directory of the job `test`, which the job uploads as
// `test-results`. A path that is not the same in the two places uploads nothing, which the upload does not fail for.
#[test]
fn the_lint_job_uploads_the_seconds_of_its_steps_in_an_artifact_of_its_own_under_the_name_of_its_job() {
    let lint = fast_script("ci/fast_lint.py --results");
    assert!(
        lint.contains("--results \"$RUNNER_TEMP/lint-results/lint\""),
        "the lint job does not write its seconds in the directory `lint` of what it uploads: {lint}"
    );
    let text = workflow("fast.yml");
    let jobs = block(&text, "jobs");
    let lines = under(&jobs, "lint");
    let upload = lines
        .iter()
        .position(|l| l.trim() == "name: test-results-lint")
        .expect("the lint job uploads no test-results-lint");
    let upload_path = lines[upload..]
        .iter()
        .find(|l| l.trim().starts_with("path:"))
        .expect("the upload names no path")
        .trim();
    assert_eq!(upload_path, "path: ${{ runner.temp }}/lint-results");
    // It uploads whatever came of the lint, a failed one included, as the tests job does.
    assert!(
        lines[..upload].iter().rev().take(3).any(|l| l.contains("!cancelled()")),
        "the upload of the lint's seconds is not made where the lint failed"
    );
}

#[test]
fn workspace_lint_uploads_step_seconds_under_its_own_job_even_on_failure() {
    let text = workflow("fast.yml");
    let jobs = block(&text, "jobs");
    let job = under(&jobs, "rust-workspace-lint");
    let action_step = |name: &str| {
        let at = job
            .iter()
            .position(|line| {
                (line.strip_prefix("      - uses: "))
                    .and_then(|uses| uses.split_whitespace().next())
                    .is_some_and(|uses| uses.split('@').next() == Some(name))
            })
            .unwrap_or_else(|| panic!("missing action step {name}"));
        let next = job[at + 1..].iter().position(|line| line.starts_with("      - "));
        &job[at..next.map_or(job.len(), |next| at + 1 + next)]
    };
    let lint = action_step("./.github/actions/rust-workspace-lint");
    assert!(
        under(lint, "with")
            .contains(&"          results: ${{ runner.temp }}/workspace-lint-results/rust-workspace-lint")
    );
    let upload = action_step("actions/upload-artifact");
    assert!(upload.contains(&"        if: ${{ !cancelled() }}"), "{upload:?}");
    let inputs = under(upload, "with");
    assert!(
        inputs.contains(&"          name: test-results-rust-workspace-lint"),
        "{inputs:?}"
    );
    assert!(
        inputs.contains(&"          path: ${{ runner.temp }}/workspace-lint-results"),
        "{inputs:?}"
    );
}

#[test]
fn fast_jobs_upload_their_machine_beside_their_timed_steps() {
    let text = workflow("fast.yml");
    let jobs = block(&text, "jobs");
    let mut uploads = Vec::new();
    for (name, invokes) in [
        ("lint", "- &record_timing_machine"),
        ("rust-workspace-lint", "- *record_timing_machine"),
        ("test", "- *record_timing_machine"),
    ] {
        let job = under(&jobs, name);
        let record = job.iter().position(|line| line.trim() == invokes).expect(name);
        if name == "lint" {
            assert_eq!(job[record + 2].trim(), "if: ${{ !cancelled() }}");
        }
        let upload = job
            .iter()
            .position(|line| line.trim().starts_with("- uses: actions/upload-artifact@"))
            .expect(name);
        assert!(record < upload, "{name}");
        if name == "lint" {
            let next = job[record + 1..upload]
                .iter()
                .position(|line| line.starts_with("      - "))
                .map_or(upload, |at| record + 1 + at);
            assert!(job[record..next].contains(&"        continue-on-error: true"), "{name}");
        }
        assert!(job[upload + 1..].contains(&"        if: ${{ !cancelled() }}"), "{name}");
        let path = job[upload..]
            .iter()
            .find_map(|line| line.trim().strip_prefix("path: ${{ runner.temp }}/"))
            .expect(name);
        let configured = job
            .iter()
            .find_map(|line| line.trim().strip_prefix("TIMING_ARTIFACT_DIRECTORY: "))
            .expect(name);
        assert_eq!(configured, path, "{name}");
        uploads.push((name, path));
    }
    let script = fast_script("cpu,architecture,vcpus,image,version");
    if std::env::var_os("CI").is_none() && std::env::var_os("GITHUB_ACTIONS").is_none() {
        return;
    }
    assert_eq!(std::env::var("GITHUB_ACTIONS").as_deref(), Ok("true"));
    assert_eq!(std::env::var("RUNNER_ENVIRONMENT").as_deref(), Ok("github-hosted"));
    assert_eq!(std::env::var("RUNNER_OS").as_deref(), Ok("Linux"));
    let ended = Command::new("lscpu").env("LC_ALL", "C").output().expect("lscpu starts");
    assert!(ended.status.success(), "{ended:?}");
    let facts = String::from_utf8(ended.stdout).expect("lscpu reports text");
    let field = |name: &str| {
        facts
            .lines()
            .filter_map(|line| line.split_once(':'))
            .find_map(|(key, value)| (key.trim() == name).then(|| value.trim()))
            .filter(|value| !value.is_empty())
            .unwrap_or_else(|| panic!("lscpu has no {name}: {facts}"))
    };
    let cpu = field("Model name");
    let arch = match field("Architecture") {
        "x86_64" => "X64",
        "aarch64" => "ARM64",
        other => panic!("unrecognised runner architecture {other}"),
    };
    let online = |item: &str| {
        let number = |text: &str| text.parse::<u32>().expect("a CPU number");
        item.split_once('-')
            .map_or(1, |(first, last)| number(last) - number(first) + 1)
    };
    let vcpus = field("On-line CPU(s) list")
        .split(',')
        .map(online)
        .sum::<u32>()
        .to_string();
    let image = std::env::var("ImageOS").expect("the runner image name");
    let version = std::env::var("ImageVersion").expect("the complete runner image version");
    assert!(!image.is_empty() && !version.is_empty());

    let dir = tempfile::tempdir().expect("a directory");
    let checkout = dir.path().join("checkout");
    std::fs::create_dir(&checkout).unwrap();
    let runner_temp = dir.path().join("runner");
    for (name, upload) in uploads {
        let results = runner_temp.join(upload).join(name);
        std::fs::create_dir_all(&results).unwrap();
        std::fs::write(
            results.join("build.seconds.csv"),
            "command,step,unit,seconds\nrust,cargo,,1\n",
        )
        .unwrap();
        let env = [
            ("GITHUB_WORKSPACE", checkout.to_str().unwrap()),
            ("RUNNER_TEMP", runner_temp.to_str().unwrap()),
            ("GITHUB_JOB", name),
            ("TIMING_ARTIFACT_DIRECTORY", upload),
        ];
        let machine = results.join("machine.csv");
        let expected = |version: &str| {
            let cells = [cpu, arch, &vcpus, &image, version].map(|s| format!("\"{}\"", s.replace('"', "\"\"")));
            format!("cpu,architecture,vcpus,image,version\n{}\n", cells.join(","))
        };
        run_script(&script, &checkout, &env);
        assert_eq!(read(&machine), expected(&version), "{name}");
        if name == "lint" {
            for changed in ["20261129.29.1", "20261129.29.2", ""] {
                let mut env = env.to_vec();
                env.push(("ImageVersion", changed));
                run_script(&script, &checkout, &env);
                assert_eq!(read(&machine), expected(changed));
            }
        }
        if name == "test" {
            std::fs::remove_file(&machine).unwrap();
            std::fs::create_dir(&machine).unwrap();
            let junit = results.join("test.xml");
            std::fs::write(&junit, "<testsuites/>").unwrap();
            let (status, said) = try_script(&script, &checkout, &env);
            assert!(
                !status.success() && said.contains("machine.csv") && said.contains("Is a directory"),
                "{said}"
            );
            assert_eq!(read(&junit), "<testsuites/>");
            assert!(results.join("build.seconds.csv").is_file());
        }
    }
}

// The shared action keeps the results of the steps it reached and the exit status of the step that stopped it.
#[test]
fn workspace_lint_checks_the_whole_workspace_and_reports_the_steps_it_ran() {
    use std::os::unix::fs::PermissionsExt as _;

    let action = root().join(".github/actions/rust-workspace-lint");
    let action_text = read(&action.join("action.yml"));
    let scripts = scripts(&action_text, "rust-workspace-lint/action.yml", false).expect("the action's script");
    let [(_, script)] = scripts.as_slice() else {
        panic!("one script for the shared check: {scripts:?}");
    };
    assert_eq!(script, "python3 -I \"$GITHUB_ACTION_PATH/lint.py\"");
    assert!(action_text.contains("LINT_RESULTS: ${{ inputs.results }}"));

    let dir = tempfile::tempdir().expect("a checkout");
    let checkout = dir.path().join("checkout");
    for path in ["ci", "client", "crates/page/src", "crates/support/src"] {
        std::fs::create_dir_all(checkout.join(path)).expect("a directory");
    }
    std::fs::copy(root().join("ci/fast_lint.py"), checkout.join("ci/fast_lint.py")).expect("the page helper");
    std::fs::write(
        checkout.join("Cargo.toml"),
        "[workspace]\nmembers = ['crates/page', 'crates/support']\n",
    )
    .unwrap();
    for name in ["page", "support"] {
        let member = checkout.join("crates").join(name);
        std::fs::write(
            member.join("Cargo.toml"),
            format!("[package]\nname = '{name}'\nversion = '0.1.0'\n"),
        )
        .unwrap();
        std::fs::write(member.join("src/lib.rs"), "pub const VERSION: u8 = 1;\n").unwrap();
    }
    let changed = "crates/support/src/lib.rs";
    git_in(&checkout, &["init", "-q"]);
    git_in(&checkout, &["add", "."]);
    git_in(&checkout, &["commit", "-qm", "Base"]);
    let base = git_in(&checkout, &["rev-parse", "HEAD"]);
    std::fs::write(checkout.join(changed), "pub const VERSION: u8 = 2;\n").unwrap();
    git_in(&checkout, &["commit", "-qam", "Change the support crate"]);
    assert_eq!(git_in(&checkout, &["diff", "--name-only", &base, "--"]), changed);

    let tool = r#"#!/bin/sh
printf '%s %s\n' "${0##*/}" "$*" >> "$CALLS"
if [ "$1" = "$FAIL_STEP" ]; then exit 7; fi
"#;
    let bin = dir.path().join("bin");
    std::fs::create_dir(&bin).unwrap();
    for name in ["cargo", "npm"] {
        let path = bin.join(name);
        std::fs::write(&path, tool).unwrap();
        std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
    }

    let path = format!("{}:{}", bin.display(), std::env::var("PATH").expect("a PATH"));
    let cases = [("pass", 0, 3), ("fmt", 7, 1), ("run", 1, 2), ("clippy", 7, 3)];
    // Run the action's entry point for each case in one interpreter. Each case has its own output and exit status.
    let exercise = r#"
import os
import runpy
import sys
from pathlib import Path

action = Path(os.environ["GITHUB_ACTION_PATH"]) / "lint.py"
temp = Path(os.environ["RUNNER_TEMP"])
for case in sys.argv[1:]:
    output = temp / case
    output.mkdir()
    os.environ["FAIL_STEP"] = case
    os.environ["CALLS"] = str(output / "calls")
    os.environ["LINT_RESULTS"] = str(output / "rust-workspace-lint")
    try:
        runpy.run_path(str(action), run_name="__main__")
    except SystemExit as ended:
        (output / "status").write_text(str(ended.code), encoding="utf-8")
"#;
    let ended = Command::new("python3")
        .args(["-I", "-c", exercise])
        .args(cases.iter().map(|(case, ..)| *case))
        .current_dir(&checkout)
        .env("GITHUB_ACTION_PATH", &action)
        .env("RUNNER_TEMP", dir.path())
        .env("PATH", &path)
        .env("LINT_BASE", &base)
        .output()
        .expect("the action runs");
    assert!(ended.status.success(), "{ended:?}");

    let expected = [
        ("format", "cargo fmt --all --check"),
        ("page build", "npm run build"),
        (
            "clippy",
            "cargo clippy --workspace --all-targets --locked -- -D warnings",
        ),
    ];
    for (case, status, count) in cases {
        let output = dir.path().join(case);
        assert_eq!(read(&output.join("status")), status.to_string(), "{case}: {ended:?}");
        let calls = read(&output.join("calls"));
        assert_eq!(
            calls.lines().collect::<Vec<_>>(),
            expected[..count].iter().map(|(_, call)| *call).collect::<Vec<_>>()
        );
        let report = read(&output.join("rust-workspace-lint/rust-workspace-lint.seconds.csv"));
        let mut rows = report.lines();
        assert_eq!(rows.next(), Some("command,step,unit,seconds"));
        for (step, _) in &expected[..count] {
            let row = rows.next().expect("a row for the step");
            let seconds = row
                .strip_prefix(&format!("rust-workspace-lint,{step},,"))
                .expect("the command and step");
            assert!(
                seconds
                    .parse::<f64>()
                    .is_ok_and(|seconds| seconds.is_finite() && seconds >= 0.0)
            );
        }
        assert_eq!(rows.next(), None, "only the steps that ran");
    }
}

/// Where a job of ci.yml names its results (`RESULTS`, in the step that names them) and the path its upload takes.
fn results_and_upload(text: &str, job: &str, artifact: &str) -> (String, String) {
    let jobs = block(text, "jobs");
    let lines = under(&jobs, job);
    let value = |key: &str, after: usize| {
        let line = lines[after..]
            .iter()
            .find(|l| l.trim().starts_with(key))
            .unwrap_or_else(|| panic!("{job}: no {key}"));
        line.trim()[key.len()..].trim().to_string()
    };
    let upload = lines
        .iter()
        .position(|l| l.trim() == format!("name: {artifact}"))
        .unwrap_or_else(|| panic!("{job}: no upload of {artifact}"));
    (value("RESULTS:", 0), value("path:", upload))
}

// The file a job's step `Name the results` writes (`RESULTS`) is the file the job's upload takes. The upload ignores a
// path that holds no file (`if-no-files-found: ignore`), so a job whose two places differ uploads nothing and is read as
// one that reported nothing; and a job whose results stand where a run keeps nothing from an earlier one is the one
// whose results are this run's: each job names theirs in the runner's temporary directory, which GitHub empties as each
// job begins (the variable `RUNNER_TEMP` of GitHub's documented default variables). The same reading of a text whose
// step names the results somewhere else finds the two places differ. Under a millisecond.
#[test]
fn each_job_uploads_the_file_it_names_its_results_in_and_keeps_it_in_the_runners_temporary_directory() {
    let text = workflow("ci.yml");
    let uploads = [
        ("tree", "junit-tree"),
        ("page", "junit-page"),
        ("page-tests", "junit-page-tests"),
        ("test", "junit-test"),
    ];
    for (job, artifact) in uploads {
        let (results, path) = results_and_upload(&text, job, artifact);
        assert_eq!(results, path, "{job}: the file named is not the file uploaded");
        assert!(
            results.starts_with("${{ runner.temp }}/"),
            "{job}: the results are named at {results}, not in the runner's temporary directory"
        );
    }
    let elsewhere = text
        .replace("RESULTS: ${{ runner.temp }}/test", "RESULTS: target/nextest/ci/test")
        .replace("RESULTS: ${{ runner.temp }}/tree.xml", "RESULTS: tree.xml")
        .replace("RESULTS: ${{ runner.temp }}/page tests.xml", "RESULTS: page tests.xml")
        .replace("RESULTS: ${{ runner.temp }}/page.xml", "RESULTS: page.xml");
    for (job, artifact) in uploads {
        let (results, path) = results_and_upload(&elsewhere, job, artifact);
        assert_ne!(
            results, path,
            "{job}: a step that names its results elsewhere is not seen"
        );
    }
}

// Only a dispatch runs the fast workflow. It has no job named as a check a merge counts, so a head only it has run
// is not one that may merge; and no concurrency group, since every run of it is a request an agent waits for, which
// another request must not cancel.
#[test]
fn the_fast_workflow_runs_only_by_hand_and_has_no_check_a_merge_waits_for() {
    let text = workflow("fast.yml");
    assert_eq!(children(&block(&text, "on")), ["workflow_dispatch"]);
    let names = children(&block(&text, "jobs"));
    for merge in ["page", "check"] {
        assert!(
            !names.iter().any(|n| n == merge),
            "fast.yml has a job {merge}: {names:?}"
        );
    }
    assert!(
        block(&text, "concurrency").is_empty(),
        "fast.yml has a concurrency group"
    );
}

// The fast workflow's checks of every test run where the request names them and only then, each as a job of its name
// that reports in a directory of its name, as the engine reads a job's results; the Rust tests run by the action the
// full workflow runs them by, and each job first brings the actions a commit older than them does not hold.
#[test]
fn the_fast_workflows_checks_of_every_test_run_as_the_full_workflow_runs_them() {
    let declaration: toml::Table = read(&root().join("wf-agents.toml")).parse().expect("a declaration");
    let declared = declaration["ci"]["fast"]["checks"].as_array().expect("named checks");
    let fast = workflow("fast.yml");
    let jobs = block(&fast, "jobs");
    for name in ["all-rust-tests", "all-page-tests"] {
        assert!(declared.iter().any(|check| check.as_str() == Some(name)), "{name}");
        let job = under(&jobs, name).join("\n");
        assert!(
            job.contains(&format!(
                "if: ${{{{ contains(fromJSON(inputs.checks || '[]'), '{name}') }}}}"
            )),
            "{job}"
        );
        assert!(job.contains("ref: ${{ inputs.commit }}") && job.contains("WORKFLOW: ${{ github.workflow_sha }}"));
        assert!(job.contains("nightly_groups.py skip --compare"), "{job}");
        assert!(job.contains(&format!("name: test-results-{name}")) && job.contains(&format!("/{name}")));
    }
    let rust = under(&jobs, "all-rust-tests").join("\n");
    assert!(rust.contains("uses: ./.github/actions/rust-tests"), "{rust}");
    assert!(rust.contains(".github/actions/rust-tests/action.yml"), "{rust}");
    let full = workflow("ci.yml");
    let test = under(&block(&full, "jobs"), "test").join("\n");
    assert!(test.contains("uses: ./.github/actions/rust-tests"), "{test}");
}

// A test is named to the fast workflow by the name its results give it, and the workflow runs it by that name as it
// is: the Rust tests by the command that finds each name's test program in the sources and builds only those programs
// (`ci/fast_rust_tests.py`, which has tests of its own), never by a build of every test program; a page test by the
// command that finds its file in the sources (`ci/fast_page_tests.py`), never by vitest's list of every test, which
// loads every test file. Only a request with page tests needs a browser. It speaks of no
// separator a project's tests might use, and of no setting or tool the engine no longer has.
#[test]
fn the_fast_workflow_selects_tests_by_their_names_as_they_are() {
    let text = workflow("fast.yml");
    let test = under(&block(&text, "jobs"), "test").join("\n");
    for command in ["python3 -I ci/fast_rust_tests.py", "python3 -I ci/fast_page_tests.py"] {
        assert!(test.contains(command), "the tests are not run by {command}: {test}");
    }
    assert!(
        !test.contains("cargo nextest run") && !test.contains("cargo build") && !test.contains("vitest list"),
        "the job builds or lists every test: {test}"
    );
    assert!(test.contains("playwright install") && test.contains("steps.rust.outputs.others == 'true'"));
    for gone in [
        "github.fast",
        "check_before",
        "separators",
        "test_name.rs",
        "wf-agents-before",
        "git grep",
    ] {
        assert!(!text.contains(gone), "fast.yml still speaks of {gone}");
    }
}

/// The one script of a workflow that holds `marker`.
fn script_of(file: &str, marker: &str) -> String {
    let mut found: Vec<String> = workflow_scripts(file)
        .into_iter()
        .map(|(_, script)| script)
        .filter(|script| script.contains(marker))
        .collect();
    assert_eq!(
        found.len(),
        1,
        "scripts of {file} that hold {marker:?}: {}",
        found.len()
    );
    found.remove(0)
}

/// The script of the action that runs the Rust tests for the full workflow's job `test` and the fast workflow's
/// check of every Rust test.
fn rust_tests_script() -> String {
    let action = root().join(".github/actions/rust-tests/action.yml");
    let mut found: Vec<String> = scripts(&read(&action), "rust-tests/action.yml", false)
        .unwrap_or_else(|e| panic!("{e}"))
        .into_iter()
        .map(|(_, script)| script)
        .filter(|script| script.contains("cargo nextest run"))
        .collect();
    assert_eq!(
        found.len(),
        1,
        "scripts of the action that run the tests: {}",
        found.len()
    );
    found.remove(0)
}

/// The one script of fast.yml that holds `marker`.
fn fast_script(marker: &str) -> String {
    script_of("fast.yml", marker)
}

/// Runs a workflow step with `bash -e` in `dir`. Returns its exit status and what it printed,
/// with its standard error after its standard output.
fn try_script(script: &str, dir: &Path, env: &[(&str, &str)]) -> (ExitStatus, String) {
    let mut file = tempfile::NamedTempFile::new().expect("a step script file");
    file.write_all(script.as_bytes()).expect("the step script is written");
    let ended = Command::new("bash")
        .arg("-e")
        .arg(file.path())
        .current_dir(dir)
        .envs(env.iter().copied())
        .output()
        .expect("bash starts");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&ended.stdout),
        String::from_utf8_lossy(&ended.stderr)
    );
    (ended.status, said)
}

/// Runs a script of a workflow as `try_script` does, which must end well, and returns what it printed.
fn run_script(script: &str, dir: &Path, env: &[(&str, &str)]) -> String {
    let (status, said) = try_script(script, dir, env);
    assert!(status.success(), "{said}");
    said
}

#[test]
fn a_workflow_script_sets_its_own_pipefail_rule() {
    let dir = tempfile::tempdir().unwrap();
    let body = "false | true\nprintf 'continued\\n'";
    let (status, said) = try_script(body, dir.path(), &[]);
    assert!(status.success(), "{said}");
    assert_eq!(said, "continued\n");

    let (status, said) = try_script(&format!("set -o pipefail\n{body}"), dir.path(), &[]);
    assert!(!status.success(), "pipefail makes the step stop: {said}");
    assert_eq!(said, "");
}

fn read(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_else(|e| panic!("{}: {e}", path.display()))
}

fn git_in(dir: &Path, args: &[&str]) -> String {
    let ended = Command::new("git")
        .args(["-c", "user.name=Someone", "-c", "user.email=someone@example.com"])
        .args(["-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(dir)
        .output()
        .expect("git starts");
    let said = String::from_utf8_lossy(&ended.stderr);
    assert!(ended.status.success(), "git {args:?}: {said}");
    String::from_utf8_lossy(&ended.stdout).trim().to_string()
}

// Every name given goes to the command that runs the Rust tests, which says which are no Rust test's for the page's
// steps: the step that reads the names writes each one a line, trimmed, whatever its form, so that a name of a page test
// with spaces in it stays whole. A run that names nothing reports no test, and says so. Under bash: a few milliseconds.
#[test]
fn the_names_given_are_written_one_a_line_for_the_command_that_runs_the_rust_tests() {
    let script = fast_script("Named: ");
    let dir = tempfile::tempdir().expect("a directory");
    let out = dir.path().join("output");
    let temp = dir.path().join("temp");
    let run = |tests: &str| {
        std::fs::write(&out, "").expect("the output file");
        if temp.exists() {
            std::fs::remove_dir_all(&temp).expect("an earlier job's directory removed");
        }
        let env = [
            ("TESTS", tests),
            ("RUNNER_TEMP", temp.to_str().expect("a path")),
            ("GITHUB_OUTPUT", out.to_str().expect("a path")),
        ];
        run_script(&script, dir.path(), &env)
    };
    let given = temp.join("names/given");

    let said = run("works\n  mod::a_row \nsome describe > its title\n\n");
    assert_eq!(read(&given), "works\nmod::a_row\nsome describe > its title\n");
    assert_eq!(read(&out), "named=true\n");
    assert!(said.contains("Named: some describe > its title\n"), "{said}");
    assert!(!temp.join("test-results/test/none.xml").exists());
    assert_eq!(std::fs::read_dir(temp.join("test-results/test")).unwrap().count(), 0);

    // A single name can have spaces and end without a line break.
    let said = run("  some describe > its  title  ");
    assert_eq!(read(&given), "some describe > its  title\n");
    assert_eq!(read(&out), "named=true\n");
    assert!(said.contains("Named: some describe > its  title\n"), "{said}");

    // A run that names nothing reports no test, and says so.
    run(" \n");
    assert_eq!(read(&out), "named=false\n");
    assert_eq!(read(&temp.join("test-results/test/none.xml")), "<testsuites/>\n");
}

#[test]
fn reading_test_names_stops_when_the_results_directory_cannot_be_made() {
    let script = fast_script("Named: ");
    let dir = tempfile::tempdir().unwrap();
    let results = dir.path().join("test-results");
    std::fs::create_dir(&results).unwrap();
    std::fs::write(results.join("test"), "blocks the results directory\n").unwrap();
    let output = dir.path().join("output");
    std::fs::write(&output, "").unwrap();
    let env = [
        ("TESTS", "works"),
        ("RUNNER_TEMP", dir.path().to_str().unwrap()),
        ("GITHUB_OUTPUT", output.to_str().unwrap()),
    ];

    let (status, said) = try_script(&script, dir.path(), &env);
    // Some versions of mkdir omit the path from the error.
    assert!(said.contains("mkdir"), "mkdir reports the failure: {said}");
    assert_eq!(read(&results.join("test")), "blocks the results directory\n");
    assert!(!status.success(), "the step fails when mkdir fails: {said}");
    assert!(!dir.path().join("names/given").exists());
    assert_eq!(read(&output), "");
}

// The step of the Rust tests gives the command the names, the directory of the results, the file of the other names,
// the cargo profile and nextest's profile ci, and the stop the engine gave; a stop that is no whole number of seconds
// fails the step before the command runs. The step ends as the command ends, and says whether the command left names
// for the page's steps; a file of other names an earlier command left is never taken for this one's. The command is
// stood in for by a `python3` that keeps what it was given. Under bash: a few milliseconds.
#[test]
fn the_rust_step_gives_the_command_the_names_and_the_stop_and_says_whether_names_are_left_for_the_page() {
    let script = fast_script("ci/fast_rust_tests.py");
    let dir = tempfile::tempdir().expect("a directory");
    let temp = dir.path().join("temp");
    std::fs::create_dir_all(temp.join("names")).expect("a directory");
    let out = dir.path().join("output");
    let calls = dir.path().join("calls");
    let stub = dir.path().join("stub.sh");
    std::fs::write(
        &stub,
        r#"python3() {
  echo "$*" >> "$STUB_DIR/calls"
  local others=""
  while [ $# -gt 0 ]; do
    if [ "$1" = --others ]; then others=$2; fi
    shift
  done
  if [ -n "$STUB_OTHERS" ]; then printf '%s' "$STUB_OTHERS" > "$others"; fi
  return "$STUB_CODE"
}
"#,
    )
    .expect("the stub");
    let run = |stop: &str, others: &str, code: &str| {
        std::fs::write(&out, "").expect("the output file");
        std::fs::write(&calls, "").expect("the calls");
        std::fs::write(temp.join("names/others"), "left by an earlier command\n").expect("a file");
        let env = [
            ("BASH_ENV", stub.to_str().expect("a path")),
            ("STUB_DIR", dir.path().to_str().expect("a path")),
            ("STUB_OTHERS", others),
            ("STUB_CODE", code),
            ("RUNNER_TEMP", temp.to_str().expect("a path")),
            ("GITHUB_OUTPUT", out.to_str().expect("a path")),
            ("TEST_STOP", stop),
        ];
        let (status, said) = try_script(&script, dir.path(), &env);
        (status, said, read(&calls), read(&out))
    };
    let t = temp.display();
    let asked = format!(
        "-I ci/fast_rust_tests.py --tests {t}/names/given --results {t}/test-results/test --others {t}/names/others \
         --cargo-profile ci --profile ci --prepare python3 -I ci/fast_lint.py --page-for"
    );

    let (status, said, called, output) = run("", "", "0");
    assert_eq!(status.code(), Some(0), "{said}");
    assert_eq!(called, format!("{asked}\n"));
    assert_eq!(output, "others=false\n");

    let (status, said, called, output) = run("12", "a describe > its title\n", "1");
    assert_eq!(called, format!("{asked} --test-stop 12\n"));
    assert_eq!(output, "others=true\n");
    assert_eq!(
        status.code(),
        Some(1),
        "the step returns the test failure's code: {said}"
    );

    // The command could not run, and wrote no names: the page's steps are given none, not an earlier command's.
    let (status, said, _, output) = run("", "", "2");
    assert_eq!(output, "others=false\n");
    assert_eq!(
        status.code(),
        Some(2),
        "the step returns the command failure's code: {said}"
    );

    for wrong in ["twelve", "0", "1.5", "-3", "12 s"] {
        let (status, said, called, _) = run(wrong, "", "0");
        assert!(
            !status.success() && said.contains("test_stop is not a whole number of seconds"),
            "{wrong}: {said}"
        );
        assert_eq!(called, "", "{wrong}: no test runs");
    }

    // The workflow of main runs older commits too. Where the commit's runner and its script of groups have what runs
    // the tests the groups list beside a request, the step asks the script for the Rust ones and gives them to the
    // runner; where either lacks it, the request is as it was.
    let runner = dir.path().join("ci/fast_rust_tests.py");
    let groups = dir.path().join(".config/nightly_groups.py");
    std::fs::create_dir_all(runner.parent().unwrap()).expect("a directory");
    std::fs::create_dir_all(groups.parent().unwrap()).expect("a directory");
    let beside = format!("-I .config/nightly_groups.py requests rust\n{asked} --also {t}/names/rust-also");
    for (runner_text, groups_text, said_beside) in [
        ("\"--also\"", "\"requests\"", true),
        ("--also", "no such command", false),
        ("no such option", "\"requests\"", false),
    ] {
        std::fs::write(&runner, runner_text).expect("a file");
        std::fs::write(&groups, groups_text).expect("a file");
        let (status, said, called, _) = run("12", "", "0");
        assert!(status.success(), "{said}");
        let expected = if said_beside {
            format!("{beside} --test-stop 12\n")
        } else {
            format!("{asked} --test-stop 12\n")
        };
        assert_eq!(called, expected, "{runner_text:?} {groups_text:?}");
    }

    // The repository's own runner and script of groups have what the step looks for: with a name of the option or of the
    // command changed in either, the step would be as it was before and every test green, and no guard run beside a
    // request.
    std::fs::copy(root().join("ci/fast_rust_tests.py"), &runner).expect("the runner");
    std::fs::copy(root().join(".config/nightly_groups.py"), &groups).expect("the script of groups");
    let (status, said, called, _) = run("12", "", "0");
    assert!(status.success(), "{said}");
    assert_eq!(
        called,
        format!("{beside} --test-stop 12\n"),
        "the repository's own files"
    );
}

// The page's tests named are run by `ci/fast_page_tests.py` (which has tests of its own), given the names the command of
// the Rust tests left (`others`), the results' directory and the page's directory, and only where it left any: a
// request of Rust tests alone runs nothing of the page. The command is stood in for by a `python3` that keeps what it
// was given. Under bash: a few milliseconds.
#[test]
fn the_page_step_runs_the_page_command_on_the_names_the_rust_command_left() {
    let text = workflow("fast.yml");
    let test = under(&block(&text, "jobs"), "test");
    let browser = test
        .iter()
        .position(|l| l.trim() == "id: browser")
        .expect("the browser setup");
    assert_eq!(
        test[browser - 1].trim(),
        "if: ${{ !cancelled() && steps.rust.outputs.others == 'true' }}"
    );
    let page = test
        .iter()
        .position(|l| l.trim() == "- name: Test the page")
        .expect("the page tests");
    assert!(browser < page);
    assert_eq!(
        test[page + 1].trim(),
        "if: ${{ !cancelled() && steps.browser.outcome == 'success' }}"
    );
    let script = fast_script("ci/fast_page_tests.py");
    let dir = tempfile::tempdir().expect("a directory");
    let calls = dir.path().join("calls");
    let stub = dir.path().join("stub.sh");
    std::fs::write(
        &stub,
        format!("python3() {{ echo \"$*\" >> '{}'; }}\n", calls.display()),
    )
    .expect("the stub");
    let temp = dir.path().join("temp");
    let env = [
        ("BASH_ENV", stub.to_str().expect("a path")),
        ("RUNNER_TEMP", temp.to_str().expect("a path")),
    ];
    run_script(&script, dir.path(), &env);
    let t = temp.display();
    let asked =
        format!("-I ci/fast_page_tests.py --tests {t}/names/others --results {t}/test-results/test --root client");
    assert_eq!(read(&calls), format!("{asked}\n"));

    // Where the commit's runner of the page's tests and its script of groups have what runs the tests the groups list
    // beside a request, the step asks the script for the page's and gives them to the runner; where either lacks it,
    // the request is as it was.
    std::fs::create_dir_all(temp.join("names")).expect("a directory");
    let runner = dir.path().join("ci/fast_page_tests.py");
    let groups = dir.path().join(".config/nightly_groups.py");
    std::fs::create_dir_all(runner.parent().unwrap()).expect("a directory");
    std::fs::create_dir_all(groups.parent().unwrap()).expect("a directory");
    for (runner_text, groups_text, said_beside) in [
        ("\"--also\"", "\"requests\"", true),
        ("--also", "no such command", false),
        ("no such option", "\"requests\"", false),
    ] {
        std::fs::write(&runner, runner_text).expect("a file");
        std::fs::write(&groups, groups_text).expect("a file");
        std::fs::write(&calls, "").expect("the calls");
        run_script(&script, dir.path(), &env);
        let expected = if said_beside {
            format!("-I .config/nightly_groups.py requests page\n{asked} --also {t}/names/page-also\n")
        } else {
            format!("{asked}\n")
        };
        assert_eq!(read(&calls), expected, "{runner_text:?} {groups_text:?}");
    }

    // The repository's own runner and script of groups have what the step looks for, as for the Rust tests.
    std::fs::copy(root().join("ci/fast_page_tests.py"), &runner).expect("the runner");
    std::fs::copy(root().join(".config/nightly_groups.py"), &groups).expect("the script of groups");
    std::fs::write(&calls, "").expect("the calls");
    run_script(&script, dir.path(), &env);
    assert_eq!(
        read(&calls),
        format!("-I .config/nightly_groups.py requests page\n{asked} --also {t}/names/page-also\n"),
        "the repository's own files"
    );
}

// The fast lint measures the change against the commit `take` gives (LINT_BASE), and with none checks everything, and
// writes the seconds of its steps under the runner's temporary directory, where the job uploads them from. The command
// is stood in for by a `python3` that keeps what it was given. Under bash: a few milliseconds.
#[test]
fn the_fast_lint_is_measured_against_the_restored_base_and_without_one_checks_everything() {
    let script = script_of("fast.yml", "LINT_BASE");
    let dir = tempfile::tempdir().expect("a directory");
    let calls = dir.path().join("calls");
    let stub = dir.path().join("stub.sh");
    std::fs::write(
        &stub,
        format!(
            "python3() {{ echo \"$*\" >> '{}'; }}\nrustc() {{ :; }}\n",
            calls.display()
        ),
    )
    .expect("the stub");
    let base = "0123456789abcdef0123456789abcdef01234567";
    let temp = dir.path().join("temp");
    let t = temp.display();
    for (given, asked) in [
        (
            base,
            format!("-I ci/fast_lint.py --results {t}/lint-results/lint --base {base}\n"),
        ),
        ("", format!("-I ci/fast_lint.py --results {t}/lint-results/lint\n")),
    ] {
        std::fs::write(&calls, "").expect("the calls");
        let env = [
            ("BASH_ENV", stub.to_str().expect("a path")),
            ("RUNNER_TEMP", temp.to_str().expect("a path")),
            ("LINT_BASE", given),
        ];
        run_script(&script, dir.path(), &env);
        assert_eq!(read(&calls), asked);
    }
}

// What `check` prints of a job that did not pass is that job's own log; the engine reads each failed job's log
// itself. The log of a job holds the escapes that colour cargo's output, and gh gives no answer that holds any unless
// told to: the first time a job was red, `check` printed gh's refusal in place of each log, and the agent would have
// been told that the lint and a job of the tests failed and nothing of which test or which line.
#[test]
fn check_reads_the_logs_of_the_other_jobs_with_the_escapes_that_colour_them() {
    let text = workflow("ci.yml");
    let check = under(&block(&text, "jobs"), "check").join("\n");
    let reads: Vec<&str> = (check.lines())
        .filter(|l| l.contains("gh api") && l.contains("/logs"))
        .collect();
    assert_eq!(reads.len(), 1, "{reads:?}");
    assert!(reads[0].contains("gh api --allow-escape-sequences "), "{reads:?}");
}

/// The jobs of ci.yml that name their results, by what each does with them.
#[derive(Clone, Copy, Debug)]
enum Names {
    /// The Rust tests: nextest's results are moved to their name.
    Moves,
    /// The page's tests: vitest writes them there.
    Writes,
    /// The page's other checks: results only where a step failed.
    Fails,
    /// The design tree's checks: a suite of the job's name, with an error where a step failed.
    Tree,
}

/// The script of ci.yml that names the results of a job of this kind and says a step of it that failed.
fn naming_script(kind: Names) -> String {
    let found: Vec<String> = workflow_scripts("ci.yml")
        .into_iter()
        .map(|(_, script)| script)
        .filter(|script| script.contains("of the job failed"))
        .filter(|script| {
            let (moves, tree, tested) = (
                script.contains(r#"mv "$junit" "$RESULTS""#),
                script.contains(r#"<testsuite name="%s"/>"#),
                script.contains("TESTED"),
            );
            match kind {
                Names::Moves => moves,
                Names::Tree => tree,
                Names::Writes => tested && !moves,
                Names::Fails => !moves && !tree && !tested,
            }
        })
        .collect();
    assert_eq!(found.len(), 1, "scripts of ci.yml that name a job's results: {kind:?}");
    found.into_iter().next().expect("one")
}

// A job of tests writes its results in a file named by it, and says in it a step of its own that failed as a
// testsuite of the job's name with an error naming the step, as a unit not built is: where its tests failed and wrote
// their results, nothing is added; where a step before or beside them failed, it is named, whether the tests wrote
// their results or not; where the tests' own step failed and wrote nothing, it is named. So the check before a merge
// tells a job red for something else than its tests from one whose tests failed. Run under bash: a few milliseconds.
#[test]
fn a_job_of_tests_names_its_results_by_itself_and_says_a_step_of_its_own_that_failed() {
    let (test, page) = (naming_script(Names::Moves), naming_script(Names::Writes));
    let junit =
        r#"<testsuites><testsuite name="carry"><testcase name="t"><failure/></testcase></testsuite></testsuites>"#;
    let steps = |failed: Option<&str>| {
        ["Check out the commit", "Check the version of nextest", "Build the page"]
            .map(|step| format!("{} {step}", if failed == Some(step) { "failure" } else { "success" }))
            .join("\n")
    };
    let job = "test";
    for (failed, tested, written, says) in [
        (None, "failure", true, None),
        (
            Some("Check the version of nextest"),
            "skipped",
            false,
            Some("Check the version of nextest"),
        ),
        (Some("Build the page"), "skipped", false, Some("Build the page")),
        (None, "failure", false, Some("Test")),
    ] {
        let dir = tempfile::tempdir().unwrap();
        if written {
            std::fs::create_dir_all(dir.path().join("target/nextest/ci")).unwrap();
            std::fs::write(dir.path().join("target/nextest/ci/junit.xml"), junit).unwrap();
        }
        let results = dir.path().join("temp").join(format!("{job}.xml"));
        // The runner's temporary directory is there when a job begins.
        std::fs::create_dir_all(results.parent().unwrap()).unwrap();
        let env = [
            ("JOB", job),
            ("RESULTS", results.to_str().unwrap()),
            ("TESTED", &format!("{tested} Test")),
            ("STEPS", &steps(failed)),
        ];
        run_script(&test, dir.path(), &env);
        let named = read(&results);
        assert_eq!(named.contains("<failure/>"), written, "{named}");
        let error = says.map(|step| {
            format!(r#"<testsuite name="{job}"><error message="the step {step} of the job failed"/></testsuite>"#)
        });
        assert_eq!(named.contains("<error"), error.is_some(), "{named}");
        if let Some(error) = error {
            assert!(named.contains(&error), "{named}");
        }
    }
    // The results of an earlier run, which `target/` keeps between runs, are never taken for this run's: where a step
    // before the tests failed, and the tests did not run, the results hold the error naming that step, and nothing of
    // what was left (a `junit.xml` a cancelled run did not move, say).
    let stale =
        r#"<testsuites><testsuite name="carry"><testcase name="left_by_an_earlier_run"/></testsuite></testsuites>"#;
    let left = |dir: &Path| {
        std::fs::create_dir_all(dir.join("target/nextest/ci")).unwrap();
        std::fs::write(dir.join("target/nextest/ci/junit.xml"), stale).unwrap();
    };
    let said_by = |dir: &Path, tested: &str, failed: Option<&str>| {
        let results = dir.join("temp").join(format!("{job}.xml"));
        std::fs::create_dir_all(results.parent().unwrap()).unwrap();
        let env = [
            ("JOB", job),
            ("RESULTS", results.to_str().unwrap()),
            ("TESTED", tested),
            ("STEPS", &steps(failed)),
        ];
        run_script(&test, dir, &env);
        read(&results)
    };
    let error = |step: &str| {
        format!(r#"<testsuite name="{job}"><error message="the step {step} of the job failed"/></testsuite>"#)
    };
    // A step before the tests failed.
    let dir = tempfile::tempdir().unwrap();
    left(dir.path());
    let named = said_by(dir.path(), "skipped Test", Some("Build the page"));
    assert!(
        named.contains(&error("Build the page")) && !named.contains("left_by_an_earlier_run"),
        "{named}"
    );
    // The page's tests: the tests failed and vitest wrote their results, which is all the file holds; the tests step
    // failed and wrote nothing, or a step before it failed, which is said in a file of the job's own.
    let steps = |failed: Option<&str>| {
        [
            "Check out the commit",
            "Install the page's dependencies",
            "Chromium for the page's browser tests",
        ]
        .map(|step| format!("{} {step}", if failed == Some(step) { "failure" } else { "success" }))
        .join("\n")
    };
    let vitest = r#"<testsuites><testsuite name="src/a.test.ts"><testcase name="a"><failure/></testcase></testsuite></testsuites>"#;
    for (tested, written, failed, says) in [
        ("failure Test the page", true, None, None),
        ("failure Test the page", false, None, Some("Test the page")),
        (
            "skipped Test the page",
            false,
            Some("Chromium for the page's browser tests"),
            Some("Chromium for the page's browser tests"),
        ),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("page tests.xml");
        if written {
            std::fs::write(&file, vitest).unwrap();
        }
        let results = file.display().to_string();
        let env = [
            ("JOB", "page tests"),
            ("RESULTS", results.as_str()),
            ("TESTED", tested),
            ("STEPS", &steps(failed)),
        ];
        run_script(&page, dir.path(), &env);
        let named = read(&file);
        assert_eq!(named.contains("<failure/>"), written, "{named}");
        let error = says.map(|step| {
            format!(r#"<testsuite name="page tests"><error message="the step {step} of the job failed"/></testsuite>"#)
        });
        assert_eq!(named.contains("<error"), error.is_some(), "{named}");
        if let Some(error) = error {
            assert!(named.contains(&error), "{named}");
        }
    }
}

/// What a results file says of the machine in its root's properties, and the file without them.
fn split_machine(text: &str) -> (Option<String>, String) {
    const OPEN: &str = "<properties><property name=\"machine\" value=\"";
    const CLOSE: &str = "\"/></properties>";
    let Some(start) = text.find(OPEN) else {
        return (None, text.to_string());
    };
    let from = start + OPEN.len();
    let end = from + text[from..].find(CLOSE).expect("the properties are closed");
    (
        Some(text[from..end].to_string()),
        format!("{}{}", &text[..start], &text[end + CLOSE.len()..]),
    )
}

// The jobs that run no tests of their own name their results by what they found. `page` writes results only where a
// step of its own failed, which it says as a suite of its name with an error naming the step. `tree` always writes a
// file, so that a run of only the design tree has results the engine reads: a suite of its name with no test in it where
// its steps passed, and an error naming the first step that failed where one did, which the engine reads as a unit not
// built and not as a test that failed, which it would run again by name. `tree` runs on a machine of GitHub's, so its
// file also says the machine in a property of its root: the processor and the image the runner names. Run under bash: a
// few milliseconds.
#[test]
fn the_jobs_that_run_no_tests_say_a_step_that_failed_and_the_tree_job_always_has_results() {
    let (page, tree) = (naming_script(Names::Fails), naming_script(Names::Tree));
    let steps = |failed: Option<&str>| {
        [
            "Check out the commit",
            "Citations of the documents",
            "Test the citations' check",
        ]
        .map(|step| format!("{} {step}", if failed == Some(step) { "failure" } else { "success" }))
        .join("\n")
    };
    let named = |script: &str, job: &str, failed: Option<&str>| {
        let dir = tempfile::tempdir().unwrap();
        // The runner's temporary directory is there when a job begins, and holds nothing of an earlier run's.
        let file = dir.path().join("temp").join(format!("{job}.xml"));
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        let results = file.display().to_string();
        let env = [
            ("JOB", job),
            ("RESULTS", results.as_str()),
            ("STEPS", &steps(failed)),
            ("ImageOS", "ubuntu24"),
            ("ImageVersion", "20261101.1"),
        ];
        run_script(script, dir.path(), &env);
        file.exists().then(|| split_machine(&read(&file)))
    };
    let (machine, file) = named(&tree, "tree", None).expect("the tree job's file");
    assert_eq!(
        file, "<testsuites><testsuite name=\"tree\"/></testsuites>\n",
        "the tree job's steps passed"
    );
    let machine = machine.expect("the tree job says the machine it ran on");
    let (processor, image) = machine.split_once(", ").expect("the processor and the image");
    assert_eq!(image, "ubuntu24 20261101.1", "the image the runner names");
    assert!(
        !processor.is_empty()
            && processor
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || " ._()-".contains(c)),
        "the processor, in characters an attribute holds as they are: {processor:?}"
    );
    for failed in [
        "Check out the commit",
        "Citations of the documents",
        "Test the citations' check",
    ] {
        let error = format!(
            "<testsuites><testsuite name=\"tree\"><error message=\"the step {failed} of the job failed\"/></testsuite></testsuites>\n"
        );
        let (machine, file) = named(&tree, "tree", Some(failed)).expect("the tree job's file");
        assert_eq!((machine.is_some(), file), (true, error.clone()), "{failed}");
        assert_eq!(
            named(&page, "page", Some(failed)),
            Some((None, error.replace("\"tree\"", "\"page\""))),
            "{failed}"
        );
    }
    assert_eq!(
        named(&page, "page", None),
        None,
        "the page's steps passed: nothing to say"
    );
}

// The build of the tests of a job fails, and `target/` holds a `junit.xml` that an earlier run left (a cancelled run's,
// which its `Name the results` did not move): the tests step takes it away as it begins, so that the results the job
// names hold the error naming `Test` and nothing of the earlier run. The step that runs the tests in ci.yml is run
// with a `cargo` that builds nothing and exits 101, as a build that fails does. A few milliseconds under bash.
#[test]
fn a_build_of_the_tests_that_fails_leaves_no_results_of_an_earlier_run_to_be_uploaded() {
    let tests = [rust_tests_script()];
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join("target/nextest/ci")).unwrap();
    std::fs::write(
        dir.path().join("target/nextest/ci/junit.xml"),
        r#"<testsuites><testsuite name="carry"><testcase name="left_by_an_earlier_run"/></testsuite></testsuites>"#,
    )
    .unwrap();
    let cargo = dir.path().join("cargo.sh");
    std::fs::write(&cargo, "cargo() { echo 'the test build failed'; return 101; }\n").unwrap();
    let env = [
        ("BASH_ENV", cargo.to_str().unwrap()),
        ("TEST_STOP", ""),
        ("RUST_SKIP", ""),
    ];
    let (status, said) = try_script(&tests[0], dir.path(), &env);
    assert!(
        !status.success() && said.lines().any(|line| line == "the test build failed"),
        "the build fails the step: {said}"
    );
    let job = "test";
    let results = dir.path().join("temp").join(format!("{job}.xml"));
    std::fs::create_dir_all(results.parent().unwrap()).unwrap();
    let steps = ["Check out the commit", "Check the version of nextest", "Build the page"]
        .map(|step| format!("success {step}"))
        .join("\n");
    let env = [
        ("JOB", job),
        ("RESULTS", results.to_str().unwrap()),
        ("TESTED", "failure Test"),
        ("STEPS", steps.as_str()),
    ];
    run_script(&naming_script(Names::Moves), dir.path(), &env);
    let named = read(&results);
    assert!(
        named.contains(&format!(
            r#"<testsuite name="{job}"><error message="the step Test of the job failed"/></testsuite>"#
        )) && !named.contains("left_by_an_earlier_run"),
        "{named}"
    );
}

// The build workflow makes the program the owner installs, for macOS on arm64, on each push to `main` and on nothing
// else: a push is the only way a build of main's head comes to be, and a trigger by a pull request would build anyone's
// code. A run still going when the next push comes is cancelled, so that the head's is the one that is not. Its one job
// runs on GitHub's own macOS machine, of a label that is arm64 (the labels of macOS 13 and earlier, and those ending in
// `-intel` or `-large`, are x86_64), and not on the owner's build machine, which is Linux. Under a millisecond alone; no
// other test holds that the file says so.
#[test]
fn the_build_workflow_runs_on_each_push_to_main_on_a_hosted_macos_arm64_machine() {
    let text = workflow("build.yml");
    let on = block(&text, "on");
    assert_eq!(children(&on), ["push"]);
    let branches: Vec<&str> = (under(&on, "push").iter())
        .filter_map(|l| l.trim().strip_prefix("- "))
        .collect();
    assert_eq!(branches, ["main"], "the branches of push");
    let concurrency = block(&text, "concurrency");
    assert!(
        concurrency.iter().any(|l| l.trim() == "cancel-in-progress: true"),
        "a run still going is cancelled by the next push: {concurrency:?}"
    );
    let jobs = block(&text, "jobs");
    assert_eq!(children(&jobs), ["build"]);
    let labels: Vec<&str> = (jobs.iter())
        .filter_map(|l| l.trim().strip_prefix("runs-on:"))
        .map(str::trim)
        .collect();
    assert_eq!(labels.len(), 1, "the machines of the jobs: {labels:?}");
    let label = labels[0];
    assert!(!label.contains("self-hosted"), "the owner's machine runs it: {label}");
    let version: u32 = (label.strip_prefix("macos-"))
        .and_then(|rest| rest.parse().ok())
        .unwrap_or_else(|| panic!("{label} is no hosted arm64 macOS label of the form macos-<number>"));
    assert!(version >= 14, "{label} is x86_64");
    // It reads the repository and writes nothing of it.
    let permissions = block(&text, "permissions");
    assert_eq!(
        permissions.iter().map(|l| l.trim()).collect::<Vec<_>>(),
        ["contents: read"]
    );
}

// Every action the build workflow uses is named by the 40 hex digits of a commit, as the other workflows name theirs,
// so that a tag moved in an action's repository does not change what runs. Under a millisecond alone.
#[test]
fn every_action_of_the_build_workflow_is_pinned_by_a_commit() {
    let text = workflow("build.yml");
    let uses: Vec<&str> = (text.lines())
        .filter_map(|l| l.trim().trim_start_matches("- ").strip_prefix("uses:"))
        .map(str::trim)
        .collect();
    assert!(uses.len() >= 3, "only {} actions found: {uses:?}", uses.len());
    for used in uses {
        let digest = used
            .split_whitespace()
            .next()
            .and_then(|u| u.rsplit_once('@'))
            .map(|(_, d)| d);
        assert!(
            digest.is_some_and(|d| d.len() == 40 && d.bytes().all(|b| b.is_ascii_hexdigit())),
            "{used} is not pinned by a commit"
        );
    }
}

// The step that checks the program names the commit fails for a program that says another, or none, or the commit
// anywhere but where `--version` puts the one it was built from, and passes for the one it was given: a program built
// from another source than the run is for is then never kept as that run's artifact. The step is run under bash in a
// directory that holds a program standing in for the built one, which prints what each case says. A few milliseconds.
#[test]
fn the_build_step_that_checks_the_program_fails_for_a_program_that_names_another_commit() {
    use std::os::unix::fs::PermissionsExt;
    let script = script_of("build.yml", "--version");
    let commit = "0123456789abcdef0123456789abcdef01234567";
    let env = [("WF_BUILD_COMMIT", commit)];
    for (says, passes) in [
        (format!("wf-agents 0.1.0 ({commit})"), true),
        (
            "wf-agents 0.1.0 (fedcba9876543210fedcba9876543210fedcba98)".to_string(),
            false,
        ),
        ("wf-agents 0.1.0 (unknown)".to_string(), false),
        // The commit before a longer one that starts with it.
        (format!("wf-agents 0.1.0 ({commit}0)"), false),
        // The commit named where the built one is not.
        (format!("wf-agents {commit} (unknown)"), false),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let program = dir.path().join("target/release/wf-agents");
        std::fs::create_dir_all(program.parent().unwrap()).unwrap();
        std::fs::write(&program, format!("#!/bin/sh\necho '{says}'\n")).unwrap();
        std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o755)).unwrap();
        let (status, said) = try_script(&script, dir.path(), &env);
        assert_eq!(status.success(), passes, "a program that says {says:?}: {said}");
        if !passes {
            assert!(
                said.contains(commit) && said.contains(&says),
                "the step says what differs: {said}"
            );
        }
    }
}

// An install takes the artifact the build workflow names for the commit, and the guide says how: the guide and the
// workflow must name it the same way, or an install looks for what is never made. Under a millisecond alone.
#[test]
fn the_install_guide_names_the_artifact_and_the_workflow_the_build_makes() {
    let name = "wf-agents-macos-arm64-";
    let built = workflow("build.yml");
    assert!(
        built.contains(&format!("name: {name}${{{{ github.sha }}}}")),
        "build.yml does not name its artifact {name}<commit>"
    );
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/installing.md");
    let guide = read(&path);
    for held in [name, "build.yml", "wf-agents install", "gh run download"] {
        assert!(guide.contains(held), "docs/installing.md does not hold {held:?}");
    }
}

// A part of a script that no green run reaches is run for the first time when something has failed. The first time a
// job was red, the step of `check` that copies the failed jobs' logs ended in a syntax error of its last lines, where
// an apostrophe inside `${names:-...}` began a quoted string: `check` was red, but by the shell's error and without the
// line that names the jobs. So bash is given every script of the workflows to parse, which reads all of one and runs
// none of it; each with the number of scripts it has, so that a reading that finds fewer is seen.
#[test]
fn every_script_of_the_workflows_parses() {
    let counts = [
        ("ci.yml", 6),
        ("fast.yml", 6),
        ("measure.yml", 3),
        ("whole-rebuild.yml", 6),
        ("build.yml", 4),
        ("work-builds.yml", 1),
        ("../actions/hosted/action.yml", 4),
        ("../actions/rust-workspace-lint/action.yml", 1),
        ("../actions/rust-tests/action.yml", 1),
        ("../actions/oldest-git/action.yml", 3),
    ];
    for (file, least) in counts {
        let found = scripts(&workflow(file), file, false).unwrap_or_else(|e| panic!("{e}"));
        assert!(found.len() >= least, "{file}: only {} scripts found", found.len());
        // The script this test was written for is among them.
        let gathers = found.iter().any(|(_, script)| script.contains("Did not pass:"));
        assert!(
            gathers || file != "ci.yml",
            "{file}: the script of check that gathers is not found"
        );
        for (line, script) in found {
            let mut bash = Command::new("bash")
                .arg("-n")
                .stdin(Stdio::piped())
                .stdout(Stdio::null())
                .stderr(Stdio::piped())
                .spawn()
                .expect("bash starts");
            let mut stdin = bash.stdin.take().expect("its input is piped");
            stdin.write_all(script.as_bytes()).expect("the script is written");
            drop(stdin);
            let ended = bash.wait_with_output().expect("bash ends");
            let said = String::from_utf8_lossy(&ended.stderr);
            assert!(ended.status.success(), "{file}:{line}: {said}");
        }
    }
}

/// A workspace as the measure workflow's job has it: `candidate/`, a repository of two commits checked out at the
/// second, and `harness/ci/measure.py`, this repository's harness. The commit the work began from has the measurement
/// `seen`; the work's commit changes the file `version` the measurements read and adds the measurement `added`. Each
/// measurement measures the pieces `one` and `two`, writes the metric `seconds` of each, and writes, to a file of the
/// runner's temporary directory named as it is, a line for each run: its phase, its side, the `version` of the
/// checkout it runs in, and its round and piece where it has them, so that what is written says where and when each
/// ran.
fn measure_workspace(dir: &Path) -> (PathBuf, String, String) {
    let candidate = dir.join("candidate");
    std::fs::create_dir_all(candidate.join("measure")).expect("a directory");
    std::fs::create_dir_all(dir.join("harness/ci")).expect("a directory");
    let harness = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../ci/measure.py");
    std::fs::copy(&harness, dir.join("harness/ci/measure.py")).expect("the harness");
    let git = |args: &[&str]| git_in(&candidate, args);
    git(&["init", "-q", "-b", "main"]);
    let writes = |name: &str| {
        format!(
            "echo $MEASURE_PHASE $MEASURE_SIDE $(cat version) ${{MEASURE_ROUND:-}} ${{MEASURE_PIECE:-}} >> \
             \"$RUNNER_TEMP/{name}\"\n\
             case $MEASURE_PHASE in pieces) printf 'one\\ntwo\\n' >> \"$MEASURE_ROWS\" ;; \
             time) echo seconds,1.5 >> \"$MEASURE_ROWS\" ;; esac\n"
        )
    };
    std::fs::write(candidate.join("measure/seen"), writes("seen")).expect("a measurement");
    std::fs::write(candidate.join("version"), "base\n").expect("the version");
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "Base"]);
    let base = git(&["rev-parse", "HEAD"]);
    std::fs::write(candidate.join("measure/added"), writes("added")).expect("a measurement");
    std::fs::write(candidate.join("version"), "candidate\n").expect("the version");
    git(&["add", "."]);
    git(&["commit", "-q", "-m", "Candidate"]);
    let commit = git(&["rev-parse", "HEAD"]);
    (dir.to_path_buf(), base, commit)
}

// The measure workflow's steps, run one after another as GitHub runs them, on a workspace of two commits, with the
// harness this repository has. The step that makes the checkouts makes the scratch directory in the runner's temporary
// directory, which the runner empties as each job begins and ends, and tells the later steps where it is; the prepare
// step asks the measurement for its pieces and runs it once in each checkout for the pieces the slice names; the
// step that times, given no `gate`, takes none (the machine is the engine's, which sent no other run there) and times the
// slice's rounds of those pieces in the three checkouts, by the work's own file of that name in each, so that a
// measurement the work adds is timed in the checkout that lacks it; it writes `measurement.csv`, a row for each round,
// piece and side. The last step takes the checkouts away. What the harness does with the times is the harness's own
// tests' (`ci/measure_test.py`); this is the one run of the workflow's shell before main runs it. Two rounds of one
// piece of a measurement that does nothing: about a second.
#[test]
fn the_measure_workflow_prepares_then_times_each_measurement_in_three_checkouts_taking_no_gate_where_none_is_given() {
    let dir = tempfile::tempdir().expect("a directory");
    let (workspace, base, commit) = measure_workspace(&dir.path().join("work"));
    let candidate = workspace.join("candidate");
    let (temp, home) = (dir.path().join("temp"), dir.path().join("home"));
    for made in [&temp, &home] {
        std::fs::create_dir_all(made).expect("a directory");
    }
    let github_env = temp.join("github-env");
    let path = |p: &Path| p.to_str().expect("a path").to_string();
    let mut env: Vec<(&str, String)> = vec![
        ("RUNNER_TEMP", path(&temp)),
        ("HOME", path(&home)),
        ("GITHUB_ENV", path(&github_env)),
        ("RUNNER_NAME", "nuc".into()),
        ("FIRST", "7".into()),
        ("ROUNDS", "2".into()),
        ("PIECES", "two".into()),
        ("COMMIT", commit.clone()),
        ("BASE", base.clone()),
        ("MEASURE", "added".into()),
        ("ARGUMENTS", String::new()),
        ("GATE", String::new()),
    ];
    let run = |marker: &str, dir: &Path, env: &[(&str, String)]| {
        let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let (status, said) = try_script(&script_of("measure.yml", marker), dir, &env);
        (status.success(), said)
    };

    let (ok, said) = run("git worktree add", &candidate, &env);
    assert!(ok, "{said}");
    let scratch = temp.join("scratch");
    assert!(scratch.is_dir() && temp.join("base").is_dir() && temp.join("twin").is_dir());
    assert_eq!(read(&github_env), format!("SCRATCH={}\n", path(&scratch)));
    env.push(("SCRATCH", path(&scratch)));

    let (ok, said) = run("measure.py prepare", &workspace, &env);
    assert!(ok, "{said}");
    let pieces = "pieces candidate candidate\n";
    let prepared = format!("{pieces}prepare base base\nprepare twin base\nprepare candidate candidate\n");
    assert_eq!(read(&temp.join("added")), prepared);

    // The machine has no gate, and none is asked for: the step that times runs.
    let csv = temp.join("measurement/measurement.csv");
    assert!(!home.join(".wf-agents-runner").exists(), "the machine has no gate");
    let (ok, said) = run("measure.py time", &workspace, &env);
    assert!(ok, "{said}");
    assert!(!temp.join("gate").exists(), "no gate was taken");
    // Rounds 7 and 8 of the piece `two`, the sides' order rotated by the round's number.
    let timed = "time base base 7 two\ntime twin base 7 two\ntime candidate candidate 7 two\n\
                 time twin base 8 two\ntime candidate candidate 8 two\ntime base base 8 two\n";
    assert_eq!(read(&temp.join("added")), format!("{prepared}{pieces}{timed}"));
    assert!(!temp.join("seen").exists(), "only the measurement named ran");
    let table = read(&csv);
    let lines: Vec<&str> = table.lines().collect();
    assert_eq!(lines[0], "side,round,piece,took,seconds");
    let rows: Vec<String> = lines[1..]
        .iter()
        .map(|l| {
            let values: Vec<&str> = l.split(',').collect();
            assert_eq!(values.len(), 5, "{table}");
            assert!(values[3].parse::<f64>().is_ok_and(|took| took > 0.0), "{table}");
            format!("{},{},{},{}", values[0], values[1], values[2], values[4])
        })
        .collect();
    assert_eq!(
        rows,
        [
            "base,7,two,1.5",
            "twin,7,two,1.5",
            "candidate,7,two,1.5",
            "twin,8,two,1.5",
            "candidate,8,two,1.5",
            "base,8,two,1.5"
        ],
        "{table}"
    );

    let (ok, said) = run("git worktree remove", &candidate, &env);
    assert!(ok, "{said}");
    assert!(!temp.join("base").exists() && !temp.join("twin").exists());
}

// The measure workflow's step that times, given `gate`, which the engine gives as `yes` where it placed the slice on a
// self-hosted machine the installation does not name engine-only: as `yes`, the step takes the machine's gate before it
// starts the harness, so after the prepare step, a step before it, and before the first timed run; where the machine
// has no gate it fails naming the guide that says how to install one, and starts nothing; empty, it takes none though
// the machine has one; any other value fails. The step is run under bash with a stand-in harness and a stand-in gate,
// each of which writes down that it ran. Milliseconds of bash and python.
#[test]
fn the_measure_workflows_step_that_times_takes_the_gate_before_the_harness_exactly_where_it_is_given_yes() {
    let dir = tempfile::tempdir().expect("a directory");
    let (temp, home) = (dir.path().join("temp"), dir.path().join("home"));
    for made in [&temp, &home, &dir.path().join("harness/ci")] {
        std::fs::create_dir_all(made).expect("a directory");
    }
    std::fs::write(
        dir.path().join("harness/ci/measure.py"),
        "import os\nopen(os.environ['RUNNER_TEMP'] + '/order', 'a').write('timed\\n')\n",
    )
    .expect("the harness");
    let path = |p: &Path| p.to_str().expect("a path").to_string();
    let script = script_of("measure.yml", "measure.py time");
    let run = |gate: &str| {
        let env = [
            ("RUNNER_TEMP", path(&temp)),
            ("HOME", path(&home)),
            ("SCRATCH", path(&temp.join("scratch"))),
            ("MEASURE", "seen".to_string()),
            ("ARGUMENTS", String::new()),
            ("PIECES", String::new()),
            ("FIRST", "1".to_string()),
            ("ROUNDS", "1".to_string()),
            ("GATE", gate.to_string()),
        ];
        let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let (status, said) = try_script(&script, dir.path(), &env);
        (status.success(), said)
    };
    let order = temp.join("order");
    for (gate, why) in [
        ("yes", "the machine has no measurement gate: docs/installing.md"),
        ("maybe", "gate is maybe, and is yes or empty"),
    ] {
        let (ok, said) = run(gate);
        assert!(!ok && said.contains(why), "gate {gate:?}: {said}");
        assert!(!order.exists(), "gate {gate:?}: the harness was started");
    }
    std::fs::create_dir_all(home.join(".wf-agents-runner")).expect("a directory");
    std::fs::write(
        home.join(".wf-agents-runner/measure-gate.sh"),
        "wait_for_a_quiet_machine() { echo gate taken >> \"$RUNNER_TEMP/order\"; }\n",
    )
    .expect("the gate");
    let (ok, said) = run("");
    assert!(ok, "{said}");
    assert_eq!(read(&order), "timed\n", "no gate is taken where none is given");
    let (ok, said) = run("yes");
    assert!(ok, "{said}");
    assert_eq!(
        read(&order),
        "timed\ngate taken\ntimed\n",
        "the gate is taken before the harness starts"
    );
}

// What the measure workflow refuses before it runs a measurement: a base that is no commit, when it makes the
// checkouts, which leaves none behind; and a name that is no measurement of the commit, or one the shell would read as
// more than a name, when it prepares. Each says why in its own words. Milliseconds of bash and the harness.
#[test]
fn the_measure_workflow_runs_nothing_for_a_base_that_is_no_commit_or_a_name_that_is_no_measurement() {
    let dir = tempfile::tempdir().expect("a directory");
    let (workspace, base, commit) = measure_workspace(&dir.path().join("work"));
    let candidate = workspace.join("candidate");
    let temp = dir.path().join("temp");
    std::fs::create_dir_all(&temp).expect("a directory");
    let path = |p: &Path| p.to_str().expect("a path").to_string();
    let env = |base: &str, measure: &str| -> Vec<(&'static str, String)> {
        vec![
            ("RUNNER_TEMP", path(&temp)),
            ("SCRATCH", path(&temp.join("scratch"))),
            ("GITHUB_ENV", path(&temp.join("github-env"))),
            ("RUNNER_NAME", "nuc".into()),
            ("FIRST", "1".into()),
            ("ROUNDS", "1".into()),
            ("PIECES", String::new()),
            ("COMMIT", commit.clone()),
            ("BASE", base.into()),
            ("MEASURE", measure.into()),
            ("ARGUMENTS", String::new()),
        ]
    };
    let refused = |marker: &str, dir: &Path, env: Vec<(&'static str, String)>| {
        let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let (status, said) = try_script(&script_of("measure.yml", marker), dir, &env);
        assert!(!status.success(), "{said}");
        said
    };
    let said = refused("git worktree add", &candidate, env("0123abc", "seen"));
    assert!(said.contains("0123abc is no commit of this repository"), "{said}");
    assert!(!temp.join("base").exists() && !temp.join("twin").exists());
    // With the base's checkouts made, as the workflow makes them before it prepares.
    let made: Vec<(&str, String)> = env(&base, "seen");
    let made: Vec<(&str, &str)> = made.iter().map(|(k, v)| (*k, v.as_str())).collect();
    run_script(&script_of("measure.yml", "git worktree add"), &candidate, &made);
    let said = refused("measure.py prepare", &workspace, env(&base, "nothere"));
    assert!(said.contains("no measurement is named nothere"), "{said}");
    let said = refused("measure.py prepare", &workspace, env(&base, "a;b"));
    assert!(said.contains("a;b is not the name of a measurement"), "{said}");
    assert!(!temp.join("seen").exists(), "a measurement ran");
}

// Each measurement the declaration gives (`[ci.measure.<name>]` of wf-agents.toml) is run by the engine on main's file of
// its workflow, by hand, with the inputs the declaration gives and those an agent sets, and is read from the file of the
// artifact it names; so the declaration and the workflow must say the same, which no run before the merge can show. The
// references: GitHub's `workflow_dispatch` refuses a dispatch that leaves out a required input or gives one the workflow
// does not take; `actions/upload-artifact` puts a single file it is given at the root of the artifact under its own name;
// and the declaration's comment says what each key means (the input that holds `{call}` is the one the run's name
// holds, that of `{commit}` the commit checked out, `too_long` the time the slices of one may take together, which the
// job's limit equals, as measure.yml says). The measure workflow's harness refuses a name with no file `measure/<name>`. Reading two
// files: under a millisecond.
#[test]
fn each_declared_measurement_is_given_and_read_as_its_workflow_takes_and_uploads_it() {
    let declaration: toml::Table = read(&root().join("wf-agents.toml"))
        .parse()
        .expect("the declaration is TOML");
    let measure = declaration["ci"]
        .get("measure")
        .and_then(toml::Value::as_table)
        .expect("the declaration declares measurements");
    for declared in ["rust-build", "cold-build", "test-instructions"] {
        assert!(
            measure.contains_key(declared),
            "{declared} is not declared: {:?}",
            measure.keys().collect::<Vec<_>>()
        );
    }
    let minutes = |limit: &str| -> u64 {
        let (number, unit) = limit.split_at(limit.len() - 1);
        let number: u64 = number.parse().unwrap_or_else(|_| panic!("{limit:?} is no time"));
        match unit {
            "h" => number * 60,
            "m" => number,
            _ => panic!("{limit:?} is no time in hours or minutes"),
        }
    };
    let mut longest: std::collections::BTreeMap<String, u64> = Default::default();
    for (name, declared) in measure {
        // The installer checks every declared machine for availability, even for an idle measurement.
        let runners = declared["runners"].as_array().expect("measurement runners");
        assert!(
            !runners.iter().any(|runner| runner.as_str() == Some("14900k")),
            "{name} makes installation depend on the former CI machine"
        );
        let text_of = |key: &str| -> String {
            (declared.get(key).and_then(toml::Value::as_str))
                .unwrap_or_else(|| panic!("{name}: no {key}"))
                .to_string()
        };
        let file = text_of("workflow");
        let text = workflow(&file);
        let given: Vec<(String, String)> = (declared["inputs"].as_table().expect("inputs").iter())
            .map(|(k, v)| (k.clone(), v.as_str().expect("a text").to_string()))
            .collect();
        let open: Vec<String> = (declared.get("open").and_then(toml::Value::as_array))
            .map(|open| open.iter().map(|i| i.as_str().expect("a name").to_string()).collect())
            .unwrap_or_default();

        let dispatch = under(&block(&text, "on"), "workflow_dispatch");
        let taken_block = under(&dispatch, "inputs");
        let taken = children(&taken_block[1..]);
        for input in given.iter().map(|(k, _)| k).chain(&open) {
            assert!(
                taken.contains(input),
                "{name}: {file} takes no input {input}: {taken:?}"
            );
        }
        for input in &taken {
            let required = under(&taken_block[1..], input)
                .iter()
                .any(|l| l.trim() == "required: true");
            assert!(
                !required || given.iter().any(|(k, _)| k == input),
                "{name}: {file} requires the input {input}, which the declaration does not give"
            );
        }
        let holding = |value: &str| -> String {
            (given.iter().find(|(_, v)| v == value))
                .unwrap_or_else(|| panic!("{name}: no input holds {value}"))
                .0
                .clone()
        };
        let run_name = text.lines().find(|l| l.starts_with("run-name:")).unwrap_or_default();
        let call = format!("inputs.{}", holding("{call}"));
        assert!(
            run_name.contains(&call),
            "{name}: {file}'s {run_name:?} holds no {call}"
        );
        let checkout = format!("ref: ${{{{ inputs.{} }}}}", holding("{commit}"));
        assert!(
            text.lines().any(|l| l.trim() == checkout),
            "{name}: {file} checks out no {checkout:?}"
        );
        if let Some((_, script)) = given.iter().find(|(k, _)| k == "measure") {
            assert!(
                root().join("measure").join(script).is_file(),
                "{name}: no file measure/{script}, which the harness would refuse"
            );
        }
        // Whether the workflow takes the machine's gate is the engine's to say, from the installation's settings: the
        // declaration holds only the place the engine fills, in the input the workflow reads it from, and never a
        // value.
        for (input, value) in &given {
            assert_eq!(
                input == "gate",
                value == "{gate}",
                "{name}: the input {input} is {value:?}; the input `gate` holds `{{gate}}` and no other input does"
            );
        }

        let jobs = block(&text, "jobs");
        let runs_on: Vec<&str> = (jobs.iter().copied())
            .filter(|l| l.trim().starts_with("runs-on:"))
            .collect();
        // The machine the engine picked, given in the input that holds `{runner}`, which the jobs run on.
        let runner_input = format!("inputs.{}", holding("{runner}"));
        assert!(
            !runs_on.is_empty() && runs_on.iter().all(|l| l.contains(&runner_input)),
            "{name}: {file} runs on {runs_on:?}, not on the machine given in {runner_input}"
        );
        assert!(
            run_name.contains(" on ") && run_name.contains(&runner_input),
            "{name}: {file}'s {run_name:?} holds no {runner_input}"
        );
        // The step that uploads, up to the next step.
        let at = (jobs.iter())
            .position(|l| l.contains("actions/upload-artifact@"))
            .unwrap_or_else(|| panic!("{name}: {file} uploads no artifact"));
        let step: Vec<&str> = (jobs[at + 1..].iter().copied())
            .take_while(|l| !l.trim_start().starts_with("- "))
            .collect();
        let value = |key: &str| -> String {
            (step.iter())
                .find_map(|l| l.trim().strip_prefix(key))
                .unwrap_or_else(|| panic!("{name}: the upload of {file} has no {key}"))
                .trim()
                .to_string()
        };
        assert_eq!(value("name:"), text_of("artifact"), "{name}: the artifact");
        let path = value("path:");
        let csv = text_of("file");
        assert!(
            path.ends_with(&format!("/{csv}")),
            "{name}: {file} uploads {path}, whose file is not {csv}"
        );
        let written = path.replace("${{ runner.temp }}", "$RUNNER_TEMP");
        let times = script_of(&file, "--out");
        assert!(
            times.contains(&format!("--out \"{written}\"")),
            "{name}: the harness does not write {written}: {times}"
        );
        let limit = longest.entry(file).or_default();
        *limit = (*limit).max(minutes(&text_of("too_long")));
    }
    for (file, limit) in longest {
        let text = workflow(&file);
        let timeout: Vec<&str> = (block(&text, "jobs").into_iter())
            .filter_map(|l| l.trim().strip_prefix("timeout-minutes:"))
            .map(str::trim)
            .collect();
        assert_eq!(
            timeout,
            [limit.to_string()],
            "{file}: the job's limit is not the longest too_long of its measurements"
        );
    }
}

// ---- The groups of the nightly tests (`.config/nightly.toml`, read by `.config/nightly_groups.py`) ----
//
// The full workflow's steps that read the groups cannot be tried on GitHub before they merge (the check runs main's
// file), so each is run here under bash as a step runs, with the flags GitHub gives it, on made files and a stand-in for
// the one program it calls that costs a build (`cargo`). The script's own cases are in `.config/nightly_groups_test.py`,
// which a test below runs; both need a python with `tomllib`.

/// The repository's root.
fn root() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// A directory with the groups' script as the repository has it and the file `groups`, which names `a` and `b`.
fn with_groups(groups: &str) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(dir.path().join(".config")).unwrap();
    std::fs::copy(
        root().join(".config/nightly_groups.py"),
        dir.path().join(".config/nightly_groups.py"),
    )
    .unwrap();
    std::fs::write(dir.path().join(".config/nightly.toml"), groups).unwrap();
    dir
}

const GROUPS: &str = r#"
[group.a]
why = "A group of Rust tests."
paths = ["crates/a/"]
rust = ["test(=slow)", "test(=slower)"]

[group.b]
why = "A group of page tests."
paths = ["client/"]
page = ["src/b.browser.test.tsx"]
"#;

// The nightly workflow is what the engine reads as the project's whole check, and starts once a week: its own file, run by
// hand and on nothing else (the engine's start is a run by hand), with no input to ask for, and with one job that calls
// the full workflow so that every test runs, and declared in the project's declaration beside, and apart from, the full
// workflow, whose runs by hand are the check before a merge. The declaration says the engine starts it every 7 days, and
// does not say it of the whole-rebuild workflow, which keeps its schedule.
#[test]
fn the_nightly_workflow_is_started_by_the_engine_and_calls_the_full_one_with_every_group() {
    let text = workflow("nightly.yml");
    let on = block(&text, "on");
    assert_eq!(children(&on), ["workflow_dispatch"]);
    assert_eq!(
        under(&on, "workflow_dispatch").len(),
        1,
        "the engine starts it with no input: {on:?}"
    );
    let jobs = block(&text, "jobs");
    assert_eq!(children(&jobs), ["ci"]);
    let ci = under(&jobs, "ci");
    let wants = ["    uses: ./.github/workflows/ci.yml", "      nightly: true"];
    for want in wants {
        assert!(ci.contains(&want), "the job ci lacks {want:?}: {ci:?}");
    }
    // The called workflow's `check` reads the logs of the run's jobs, which it may not do with less than this.
    let permissions = block(&text, "permissions");
    assert!(permissions.contains(&"  actions: read"), "{permissions:?}");

    let full = workflow("ci.yml");
    let called = under(&block(&full, "on"), "workflow_call");
    assert!(
        called.contains(&"        type: boolean") && called.contains(&"      nightly:"),
        "ci.yml takes no input `nightly` that is a boolean: {called:?}"
    );

    let declaration: toml::Table = read(&root().join("wf-agents.toml"))
        .parse()
        .expect("the declaration is TOML");
    let ci = &declaration["ci"];
    let names = |workflows: &toml::Value| -> Vec<String> {
        workflows
            .as_array()
            .expect("a list")
            .iter()
            .map(|w| w.as_str().expect("a name").to_string())
            .collect()
    };
    assert_eq!(names(&ci["nightly"]["workflows"]), ["nightly.yml", "whole-rebuild.yml"]);
    // The declaration as the engine reads it: the time is one it takes, of a workflow the table names.
    let declared = flow::agents::Declaration::read(
        &read(&root().join("wf-agents.toml")),
        "wf-agents.toml",
        &repo_flows::beside(),
    )
    .expect("the declaration is read");
    let nightly = declared
        .ci
        .expect("it declares ci")
        .nightly
        .expect("it names nightly workflows");
    assert_eq!(nightly.start_every.len(), 1, "{:?}", nightly.start_every);
    assert_eq!(
        nightly.start_every_of("nightly.yml"),
        Some(std::time::Duration::from_secs(7 * 86_400))
    );
    assert_eq!(
        nightly.start_every_of("whole-rebuild.yml"),
        None,
        "it keeps its schedule"
    );
    assert!(
        names(&ci["full"]["workflows"]).iter().all(|w| w != "nightly.yml"),
        "the full workflow is not the nightly one"
    );
    assert!(root().join(".github/workflows/nightly.yml").is_file());
}

// The whole-rebuild workflow is what the engine reads as a nightly workflow that reports the seconds of the steps it
// measured: declared so beside the other, run on a schedule and by hand, one run at a time, on the build machine, with
// one job named for the directory the script writes its files in; it names the step that says the run measured exactly
// as the script looks for it, takes the machine's gate once, in that step and only where there is a commit to measure,
// and uploads the artifact the engine reads, also where the run failed. The step is run under bash with a gate and a
// program of the workflow's own that only write down what they were asked, with no commit, with commits and no gate, and
// with commits and a gate. Milliseconds of bash.
#[test]
fn the_whole_rebuild_workflow_takes_the_gate_once_in_the_step_it_names_measure_and_only_where_a_commit_is_to_be_measured()
 {
    let text = workflow("whole-rebuild.yml");
    let on = block(&text, "on");
    assert_eq!(children(&on), ["schedule", "workflow_dispatch"]);
    let cron: Vec<&str> = (under(&on, "schedule").iter())
        .filter_map(|l| l.trim().strip_prefix("- cron:"))
        .map(|c| c.trim().trim_matches('\''))
        .collect();
    assert_eq!(cron.len(), 1, "one schedule: {cron:?}");
    let fields: Vec<&str> = cron[0].split(' ').collect();
    assert!(
        fields.len() == 5
            && fields[0] != "0"
            && fields[1..]
                .iter()
                .all(|f| f.chars().all(|c| c == '*' || c.is_ascii_digit())),
        "a schedule once a day, off the top of the hour: {cron:?}"
    );
    assert_eq!(
        children(&block(&text, "jobs")),
        ["whole-rebuild"],
        "the job is named for its directory"
    );
    let concurrency = block(&text, "concurrency");
    assert!(
        concurrency.contains(&"  group: whole-rebuild") && concurrency.contains(&"  cancel-in-progress: false"),
        "one run at a time, none cancelled by the next: {concurrency:?}"
    );
    // The step `prepare` reads this workflow's runs and their jobs.
    assert!(block(&text, "permissions").contains(&"  actions: read"));
    assert!(
        text.contains("    runs-on: [self-hosted, linux, 14900k]"),
        "it runs on the Linux build machine"
    );

    // What the program of the workflow looks for is what the workflow is.
    let program = read(&root().join("ci/whole_rebuild_nightly.py"));
    for pair in [
        "WORKFLOW = \"whole-rebuild.yml\"",
        "JOB = \"whole-rebuild\"",
        "MEASURE_STEP = \"measure\"",
    ] {
        assert!(program.contains(pair), "ci/whole_rebuild_nightly.py lacks {pair}");
    }
    let named: Vec<&str> = text.lines().filter(|l| l.trim() == "- name: measure").collect();
    assert_eq!(
        named.len(),
        1,
        "exactly one step is named measure, which says the run measured"
    );
    assert_eq!(
        text.matches("wait_for_a_quiet_machine").count(),
        1,
        "the gate is taken once"
    );
    assert!(text.contains("        if: ${{ steps.prepare.outcome == 'success' }}"));
    assert!(text.contains("name: test-results") && text.contains("if: ${{ !cancelled() }}"));

    let declaration: toml::Table = read(&root().join("wf-agents.toml"))
        .parse()
        .expect("the declaration is TOML");
    let nightly = &declaration["ci"]["nightly"];
    let names = |key: &str| -> Vec<String> {
        (nightly[key].as_array().expect("a list").iter())
            .map(|w| w.as_str().expect("a name").to_string())
            .collect()
    };
    assert_eq!(names("step_seconds"), ["whole-rebuild.yml"]);
    assert_eq!(
        names("tests"),
        ["nightly.yml"],
        "the full workflow with every group lists the tests; the whole rebuild's cases are measurements"
    );
    assert!(names("workflows").iter().any(|entry| entry == "whole-rebuild.yml"));
    assert!(root().join(".github/workflows/whole-rebuild.yml").is_file());

    let script = script_of("whole-rebuild.yml", "wait_for_a_quiet_machine");
    let dir = tempfile::tempdir().expect("a directory");
    let (temp, home) = (dir.path().join("temp"), dir.path().join("home"));
    for made in [&temp, &home, &dir.path().join("ci")] {
        std::fs::create_dir_all(made).expect("a directory");
    }
    // The program of the workflow, which writes down what it was asked, and the gate, which writes down it was taken.
    std::fs::write(
        dir.path().join("ci/whole_rebuild_nightly.py"),
        "import os, sys\nopen(os.environ['RUNNER_TEMP'] + '/order', 'a').write(' '.join(sys.argv[1:]) + '\\n')\n",
    )
    .expect("the program");
    let path = |p: &Path| p.to_str().expect("a path").to_string();
    let (temp_dir, home_dir) = (path(&temp), path(&home));
    let scratch = path(&dir.path().join("scratch"));
    let env_for = |commits: &'static str| -> Vec<(&'static str, String)> {
        vec![
            ("RUNNER_TEMP", temp_dir.clone()),
            ("HOME", home_dir.clone()),
            ("SCRATCH", scratch.clone()),
            ("MEASURE_CORE", "2".into()),
            ("COMMITS", commits.into()),
        ]
    };
    let run = |commits: &'static str| {
        let env = env_for(commits);
        let env: Vec<(&str, &str)> = env.iter().map(|(k, v)| (*k, v.as_str())).collect();
        let (status, said) = try_script(&script, dir.path(), &env);
        (status.success(), said)
    };
    let measured = format!("measure --scratch {scratch} --out {temp_dir}/results --core 2\n");

    // No commit to measure, and no gate on the machine: nothing is waited for, and the program is run.
    let (ok, said) = run("0");
    assert!(ok, "{said}");
    assert_eq!(read(&temp.join("order")), measured);
    std::fs::remove_file(temp.join("order")).expect("the record");
    // Commits, and no gate: nothing is measured, and the machine's lack is said.
    let (ok, said) = run("3");
    assert!(
        !ok && said.contains("the machine has no measurement gate: docs/installing.md"),
        "{said}"
    );
    assert!(!temp.join("order").exists(), "nothing was measured without the gate");
    // Commits, and a gate: taken, and then the program is run.
    std::fs::create_dir_all(home.join(".wf-agents-runner")).expect("a directory");
    std::fs::write(
        home.join(".wf-agents-runner/measure-gate.sh"),
        "wait_for_a_quiet_machine() { echo taken >> \"$RUNNER_TEMP/order\"; }\n",
    )
    .expect("the gate");
    let (ok, said) = run("3");
    assert!(ok, "{said}");
    assert_eq!(read(&temp.join("order")), format!("taken\n{measured}"));
}

// A change that touches no group's files leaves its tests out of the run, the nightly run leaves none out, a change that
// GitHub does not answer for touches every group, and a file of groups that cannot be read stops the run instead of
// leaving no group out. This is the step's own work (which answer it reads, where it writes, how it ends); which groups
// a change touches is the script's, and its cases are those of `.config/nightly_groups_test.py`. The step is run on a
// file of groups made here, with the repository's script, and the change as GitHub lists it.
#[test]
fn scope_leaves_out_the_groups_a_change_does_not_touch_and_none_in_the_nightly_run() {
    let step = script_of("ci.yml", "nightly_groups.py skip");
    let outputs = |nightly: &str, files: Option<&str>, groups: Option<&str>| {
        let dir = with_groups(GROUPS);
        if groups.is_none() {
            std::fs::remove_file(dir.path().join(".config/nightly.toml")).unwrap();
        }
        if let Some(files) = files {
            std::fs::write(dir.path().join("compare.json"), files).unwrap();
        }
        let out = dir.path().join("output");
        let env = [
            ("NIGHTLY", nightly),
            ("RUNNER_TEMP", dir.path().to_str().unwrap()),
            ("GITHUB_OUTPUT", out.to_str().unwrap()),
        ];
        let (status, said) = try_script(&step, dir.path(), &env);
        (
            status.success(),
            said,
            if out.exists() { read(&out) } else { String::new() },
        )
    };
    let listed = |names: &[&str]| {
        let files: Vec<String> = names.iter().map(|n| format!(r#"{{"filename":"{n}"}}"#)).collect();
        format!(r#"{{"files":[{}]}}"#, files.join(","))
    };
    let rust = "rust_skip=not ((test(=slow)) | (test(=slower)))\n";
    let page = "page_skip=[\"src/b.browser.test.tsx\"]\n";

    let (ok, said, out) = outputs("", Some(&listed(&["docs/a.md"])), Some(GROUPS));
    assert!(ok, "{said}");
    assert_eq!(out, format!("{rust}{page}"), "a change that touches no group");
    let (ok, said, out) = outputs("", None, Some(GROUPS));
    assert!(ok, "{said}");
    assert_eq!(
        out, "rust_skip=\npage_skip=\n",
        "no answer of GitHub's: what changed is not known"
    );
    // The nightly run asks GitHub for no change and leaves out nothing, whatever an answer of an earlier request holds.
    let (ok, said, out) = outputs("true", Some(&listed(&["docs/a.md"])), Some(GROUPS));
    assert!(ok, "{said}");
    assert_eq!(out, "rust_skip=\npage_skip=\n", "the nightly run");
    let (ok, said, out) = outputs("", Some(&listed(&["docs/a.md"])), None);
    assert!(!ok && said.contains("nightly.toml cannot be read"), "{said}");
    assert_eq!(out, "", "a file of groups that cannot be read leaves no output");
}

// The test job leaves out, from nextest's run, the tests of the groups that `scope` says the change does not touch, as
// one filterset given with `-E`, and gives nextest none where it says none.
#[test]
fn the_test_job_gives_nextest_the_filterset_scope_says_and_none_where_it_says_none() {
    let step = rust_tests_script();
    let dir = tempfile::tempdir().unwrap();
    let calls = dir.path().join("calls");
    let cargo = dir.path().join("cargo.sh");
    // One line for each word a call is given, a line of `--` after it: where a word begins and ends is what matters.
    std::fs::write(
        &cargo,
        format!(
            "cargo() {{ printf '%s\\n' \"$@\" >> '{0}'; echo -- >> '{0}'; }}\n",
            calls.display()
        ),
    )
    .unwrap();
    let run = |skip: &str| {
        std::fs::write(&calls, "").unwrap();
        let env = [
            ("BASH_ENV", cargo.to_str().unwrap()),
            ("RUNNER_TEMP", dir.path().to_str().unwrap()),
            ("RUST_SKIP", skip),
            ("TEST_STOP", ""),
        ];
        let (status, said) = try_script(&step, dir.path(), &env);
        assert!(status.success(), "{said}");
        let calls = read(&calls);
        let words: Vec<&str> = calls.lines().take_while(|l| *l != "--").collect();
        words.iter().map(|w| w.to_string()).collect::<Vec<_>>()
    };
    let words = run("");
    assert!(
        words.starts_with(&["nextest".to_string(), "run".to_string()]),
        "{words:?}"
    );
    assert!(
        !words.iter().any(|w| w == "-E"),
        "no filterset where none is said: {words:?}"
    );
    let said = "not ((binary_id(=a::b) & test(=slow)) | (test(=x)))";
    let words = run(said);
    let at = words.iter().position(|w| w == "-E").expect("a filterset is given");
    assert_eq!(words[at + 1], said, "the filterset is one word: {words:?}");
    assert_eq!(words.iter().filter(|w| *w == "-E").count(), 1, "{words:?}");
    assert!(
        !words.iter().any(|w| w == "--partition"),
        "the one job runs every test: {words:?}"
    );
}

// The page's tests are given the files `scope` says, in the variable the page's configuration reads, and each of the two
// jobs that run tests is given what `scope` outputs, nothing else of it.
#[test]
fn the_jobs_that_run_tests_are_given_what_scope_outputs_for_the_groups() {
    let text = workflow("ci.yml");
    let jobs = block(&text, "jobs");
    let scope = under(&jobs, "scope").join("\n");
    for output in ["rust_skip", "page_skip"] {
        assert!(
            scope.contains(&format!("      {output}: ${{{{ steps.groups.outputs.{output} }}}}")),
            "scope does not output {output}"
        );
    }
    let tests = under(&jobs, "test").join("\n");
    assert!(tests.contains("skip: ${{ needs.scope.outputs.rust_skip }}"), "{tests}");
    let action = read(&root().join(".github/actions/rust-tests/action.yml"));
    assert!(action.contains("RUST_SKIP: ${{ inputs.skip }}"), "{action}");
    let page = under(&jobs, "page-tests").join("\n");
    assert!(
        page.contains("WF_AGENTS_PAGE_SKIP: ${{ needs.scope.outputs.page_skip }}"),
        "{page}"
    );
    // The nightly run is given the time the tests of its groups may take, which is more than a merge's run.
    for job in ["test", "page-tests"] {
        let own: Vec<&str> = (under(&jobs, job).into_iter())
            .filter(|l| l.starts_with("    timeout-minutes:"))
            .collect();
        assert_eq!(own.len(), 1, "{job}: {own:?}");
        assert!(own[0].contains("inputs.nightly && 120 ||"), "{job}: {}", own[0]);
    }
}

// Each filterset of the groups matches at least one test, which the job of the Rust tests says after they have
// run: one that matches none is told by its text, the others after it are still looked at, and a filterset that
// matches while another does not is not taken for the group's. A file of groups that cannot be read fails it. The tests
// the filtersets match are written, each as its binary's id and its name after a tab, in the file the engine reads as
// the tests of the groups.
#[test]
fn the_test_job_fails_a_filterset_of_a_group_that_matches_no_test_and_says_which() {
    let step = script_of("ci.yml", "nightly_groups.py selectors");
    let run = |groups: &str, matching: &str| {
        let dir = with_groups(groups);
        let calls = dir.path().join("calls");
        let cargo = dir.path().join("cargo.sh");
        std::fs::create_dir(dir.path().join("temp")).unwrap();
        // `cargo nextest list` prints the listing of every test it knows, each marked as the filterset it is given matches
        // it or not: here, the one test `a_test` of `binary::test` matches where the text of the call holds `matching`,
        // and `other` of it never does.
        let listing = |status: &str| {
            format!(
                r#"{{"rust-suites":{{"binary::test":{{"binary-id":"binary::test","testcases":{{
                "a_test":{{"ignored":false,"filter-match":{{"status":"{status}"}}}},
                "other":{{"ignored":false,"filter-match":{{"status":"mismatch"}}}}}}}}}}}}"#
            )
        };
        for status in ["matches", "mismatch"] {
            std::fs::write(dir.path().join(format!("{status}.json")), listing(status)).unwrap();
        }
        std::fs::write(
            &cargo,
            format!(
                "cargo() {{\n  echo \"$*\" >> '{0}'\n  status=mismatch\n  case \"$*\" in *'{1}'*) status=matches ;; esac\n  \
                 cat \"{2}/$status.json\"\n}}\n",
                calls.display(),
                matching,
                dir.path().display()
            ),
        )
        .unwrap();
        let temp = dir.path().join("temp");
        let env = [
            ("BASH_ENV", cargo.to_str().unwrap()),
            ("RUNNER_TEMP", temp.to_str().unwrap()),
        ];
        let (status, said) = try_script(&step, dir.path(), &env);
        let listed = temp.join("rust-nightly-tests.txt");
        let listed = if listed.exists() { read(&listed) } else { String::new() };
        (
            status.success(),
            said,
            if calls.exists() { read(&calls) } else { String::new() },
            listed,
        )
    };
    // `test(=slow)` also begins `test(=slower)`, so the stand-in names a word that tells them apart.
    let (ok, said, calls, listed) = run(GROUPS, "(=slow");
    assert!(ok, "every filterset matches a test: {said}");
    assert_eq!(calls.lines().count(), 2, "each filterset is looked at: {calls}");
    assert_eq!(
        listed, "binary::test\ta_test\nbinary::test\ta_test\n",
        "the test each filterset matches is listed, and the one no filterset matches is not: {listed:?}"
    );
    let (ok, said, calls, listed) = run(GROUPS, "slower)");
    assert!(!ok, "`test(=slow)` matches no test: {said}");
    assert!(
        said.contains("No test matches the filterset of a nightly group: test(=slow)"),
        "{said}"
    );
    assert!(
        !said.contains("test(=slower)\n"),
        "the one that matches is not said: {said}"
    );
    assert_eq!(
        calls.lines().count(),
        2,
        "the filterset after the one that failed is looked at too: {calls}"
    );
    assert_eq!(
        listed, "binary::test\ta_test\n",
        "the one that matches is listed: {listed:?}"
    );
    for call in calls.lines() {
        assert!(call.starts_with("nextest list "), "{call}");
        assert!(
            call.contains("--message-format json") && call.contains(" -E "),
            "{call}"
        );
    }
    let (ok, said, calls, listed) = run("[group", "x");
    assert!(!ok && said.contains("nightly.toml cannot be read"), "{said}");
    assert_eq!(calls, "", "no filterset is looked at where the file cannot be read");
    assert_eq!(listed, "", "no test is listed where the file cannot be read");
}

/// A repository with the groups' script and this file of groups, and in it the directory of the page and a temporary
/// directory, where a step of the page's job runs and writes.
fn page_and_temp(groups: &str) -> (tempfile::TempDir, std::path::PathBuf, std::path::PathBuf) {
    let dir = with_groups(groups);
    let (client, temp) = (dir.path().join("client"), dir.path().join("temp"));
    std::fs::create_dir_all(&client).unwrap();
    std::fs::create_dir_all(&temp).unwrap();
    (dir, client, temp)
}

// The page files of the groups are written one to a line, in the file the engine reads as the tests of the groups, from
// the directory of the page, which is where the job's steps run.
#[test]
fn the_page_job_lists_the_page_files_of_the_groups_for_the_engine() {
    let step = script_of("ci.yml", "nightly_groups.py page-files");
    let (_dir, client, temp) = page_and_temp(GROUPS);
    let env = [("RUNNER_TEMP", temp.to_str().unwrap())];
    run_script(&step, &client, &env);
    assert_eq!(read(&temp.join("page-nightly-tests.txt")), "src/b.browser.test.tsx\n");
}

// Where the file of groups cannot be read the step fails, and does not leave an empty list as if no group held a test.
#[test]
fn the_page_job_fails_where_the_groups_cannot_be_read() {
    let step = script_of("ci.yml", "nightly_groups.py page-files");
    let (_dir, client, temp) = page_and_temp("[group");
    let env = [("RUNNER_TEMP", temp.to_str().unwrap())];
    let (status, said) = try_script(&step, &client, &env);
    assert!(
        !status.success() && said.contains("nightly.toml cannot be read"),
        "{said}"
    );
}

// The two files that list the tests of the groups are uploaded as artifacts the merge in `check` takes (`junit-*`), from
// the places the steps write them, each by a job whose own results are another artifact's, and in names the engine reads
// them by (`nightly-tests.txt`, which `crates/carry/src/host/github/results.rs` holds): an upload of another path, or an
// artifact the merge leaves out, leaves every test of a group to be judged as new.
#[test]
fn the_files_that_list_the_tests_of_the_groups_are_uploaded_into_the_results_the_engine_reads() {
    let text = workflow("ci.yml");
    let jobs = block(&text, "jobs");
    for (job, artifact, file) in [
        ("test", "junit-nightly-rust", "rust-nightly-tests.txt"),
        ("page-tests", "junit-nightly-page", "page-nightly-tests.txt"),
    ] {
        let lines = under(&jobs, job);
        let upload = lines
            .iter()
            .position(|l| l.trim() == format!("name: {artifact}"))
            .unwrap_or_else(|| panic!("{job}: no upload of {artifact}"));
        let path = lines[upload..]
            .iter()
            .find(|l| l.trim().starts_with("path:"))
            .unwrap_or_else(|| panic!("{job}: {artifact} has no path"));
        assert_eq!(path.trim(), format!("path: ${{{{ runner.temp }}}}/{file}"), "{job}");
        assert!(
            file.ends_with("nightly-tests.txt") && artifact.starts_with("junit-"),
            "{job}"
        );
        let written = lines.join("\n");
        assert!(
            written.contains(&format!("\"$RUNNER_TEMP/{file}\"")),
            "{job} writes no {file}"
        );
    }
}

// `check` knows the jobs of the full workflow when it is called, which GitHub may list by the name of the job that calls
// it before their own (`ci / test`), as it knows them listed by their own. Where its filter looks only at the
// whole name, a called run that is red says no job did not pass.
#[test]
fn check_names_the_jobs_that_did_not_pass_whether_or_not_the_callers_name_stands_before_theirs() {
    let found = script_of("ci.yml", "red=false");
    let dir = tempfile::tempdir().unwrap();
    let gh = dir.path().join("gh.sh");
    std::fs::write(
        &gh,
        r#"gh() {
  local filter=""
  while [ $# -gt 0 ]; do
    if [ "$1" = --jq ]; then filter=$2; fi
    shift
  done
  if [ -n "$filter" ]; then jq -r "$filter" "$RUNNER_TEMP/jobs.json"; else echo "log line"; fi
}
"#,
    )
    .unwrap();
    let list = |prefix: &str| {
        format!(
            r#"{{"jobs":[
        {{"id":1,"name":"{prefix}scope","conclusion":"success"}},
        {{"id":2,"name":"{prefix}tree","conclusion":"success"}},
        {{"id":3,"name":"{prefix}page","conclusion":"success"}},
        {{"id":4,"name":"{prefix}page tests","conclusion":"cancelled"}},
        {{"id":5,"name":"{prefix}rust-workspace-lint","conclusion":"failure"}},
        {{"id":6,"name":"{prefix}test","conclusion":"failure"}},
        {{"id":7,"name":"{prefix}check","conclusion":null,"status":"in_progress"}}]}}"#
        )
    };
    for (prefix, shown) in [
        ("", "page tests, rust-workspace-lint, test"),
        ("ci / ", "ci / page tests, ci / rust-workspace-lint, ci / test"),
    ] {
        std::fs::write(dir.path().join("jobs.json"), list(prefix)).unwrap();
        let env = [
            ("SCOPE", "success"),
            ("TREE", "success"),
            ("PAGE", "success"),
            ("PAGE_TESTS", "success"),
            ("LINT", "failure"),
            ("TEST", "failure"),
            ("OLDEST_GIT", "success"),
            ("TREE_ONLY", "false"),
            ("BASH_ENV", gh.to_str().unwrap()),
            ("GITHUB_REPOSITORY", "owner/repository"),
            ("GITHUB_RUN_ID", "1"),
            ("GITHUB_RUN_ATTEMPT", "1"),
            ("RUNNER_TEMP", dir.path().to_str().unwrap()),
        ];
        let (status, said) = try_script(&found, dir.path(), &env);
        assert!(!status.success(), "a run with a failed job ends red: {said}");
        let line = said
            .lines()
            .find(|l| l.starts_with("Did not pass:"))
            .unwrap_or_default();
        assert_eq!(line, format!("Did not pass: {shown}."), "jobs named {prefix:?}…");
    }
}

// A download that stalls is given up by git and tried again by actions/checkout: both workflows set git's low-speed
// limit for every job, and `scope`'s checkout fetches everything in its one fetch, which the action tries again, where a
// sparse or filtered one would download the files in `git checkout`, which it does not.
#[test]
fn every_job_gives_up_a_stalled_download_and_scope_downloads_only_in_the_fetch_that_is_tried_again() {
    for file in ["ci.yml", "fast.yml"] {
        let text = workflow(file);
        let env = block(&text, "env");
        for want in ["GIT_HTTP_LOW_SPEED_LIMIT: 1000", "GIT_HTTP_LOW_SPEED_TIME: 30"] {
            assert!(env.iter().any(|l| l.trim() == want), "{file}: no {want} in {env:?}");
        }
    }
    let text = workflow("ci.yml");
    let jobs = block(&text, "jobs");
    let scope = under(&jobs, "scope").join("\n");
    assert!(
        !scope.contains("sparse-checkout") && !scope.contains("filter:"),
        "{scope}"
    );
}

// A job whose checkout failed or was cancelled judged nothing of the change, and `check` says which of the two: by the
// step of the job that runs actions/checkout, which GitHub names by the action.
#[test]
fn check_says_a_job_could_not_download_the_code_where_its_checkout_did_not_end_well() {
    let found = script_of("ci.yml", "red=false");
    let dir = tempfile::tempdir().unwrap();
    let gh = dir.path().join("gh.sh");
    std::fs::write(
        &gh,
        r#"gh() {
  local filter=""
  while [ $# -gt 0 ]; do
    if [ "$1" = --jq ]; then filter=$2; fi
    shift
  done
  if [ -n "$filter" ]; then jq -r "$filter" "$RUNNER_TEMP/jobs.json"; else echo "log line"; fi
}
"#,
    )
    .unwrap();
    let step = |conclusion: &str| {
        format!(
            r#"{{"name":"Run actions/checkout@3d3c42e5aac5ba805825da76410c181273ba90b1","conclusion":"{conclusion}"}}"#
        )
    };
    let jobs = format!(
        r#"{{"jobs":[
        {{"id":1,"name":"scope","conclusion":"cancelled","steps":[{}]}},
        {{"id":2,"name":"tree","conclusion":"failure","steps":[{}]}},
        {{"id":3,"name":"test","conclusion":"failure","steps":[{},{{"name":"Test","conclusion":"failure"}}]}}]}}"#,
        step("cancelled"),
        step("failure"),
        step("success")
    );
    std::fs::write(dir.path().join("jobs.json"), jobs).unwrap();
    let env = [
        ("SCOPE", "cancelled"),
        ("TREE", "failure"),
        ("PAGE", "success"),
        ("PAGE_TESTS", "success"),
        ("LINT", "success"),
        ("TEST", "failure"),
        ("OLDEST_GIT", "success"),
        ("TREE_ONLY", "false"),
        ("BASH_ENV", gh.to_str().unwrap()),
        ("GITHUB_REPOSITORY", "owner/repository"),
        ("GITHUB_RUN_ID", "1"),
        ("GITHUB_RUN_ATTEMPT", "1"),
        ("RUNNER_TEMP", dir.path().to_str().unwrap()),
    ];
    let (status, said) = try_script(&found, dir.path(), &env);
    assert!(!status.success(), "{said}");
    let of_download: Vec<&str> = (said.lines())
        .filter(|l| l.contains("download") && !l.starts_with("##"))
        .collect();
    assert_eq!(
        of_download,
        [
            "The job scope was stopped while downloading the code.",
            "The job tree could not download the code, after the retries of the checkout; this is no fault of the change.",
        ],
        "{said}"
    );
}

// The job `oldest-git` of each workflow runs one action, which puts the git that docs/installing.md names as the minimum
// in place of the image's and tests the engine's crates that run git; it uploads no results, so that the engine reads it
// by its name and runs it again alone, as a check the declaration names.
#[test]
fn the_oldest_git_is_tested_by_one_action_in_both_workflows_and_no_job_of_it_uploads_results() {
    let declaration: toml::Table = read(&root().join("wf-agents.toml")).parse().expect("a declaration");
    let declared = declaration["ci"]["fast"]["checks"].as_array().expect("named checks");
    assert!(declared.iter().any(|check| check.as_str() == Some("oldest-git")));
    for file in ["ci.yml", "fast.yml"] {
        let text = workflow(file);
        let job = under(&block(&text, "jobs"), "oldest-git").join("\n");
        assert!(job.contains("uses: ./.github/actions/oldest-git"), "{file}: {job}");
        assert!(job.contains("test_stop: ${{ inputs.test_stop }}"), "{file}: {job}");
        assert!(!job.contains("actions/upload-artifact"), "{file}: {job}");
    }
    let fast = workflow("fast.yml");
    let job = under(&block(&fast, "jobs"), "oldest-git").join("\n");
    assert!(
        job.contains("if: ${{ contains(fromJSON(inputs.checks || '[]'), 'oldest-git') }}"),
        "{job}"
    );
    let action = read(&root().join(".github/actions/oldest-git/action.yml"));
    let installing = read(&root().join("docs/installing.md"));
    assert!(installing.contains("needs git 2.43 or newer"), "{installing}");
    assert!(
        action.contains(r"/^1:2\.43\.0-/") && action.contains(r#"= "git version 2.43.0""#),
        "{action}"
    );
    assert!(action.contains("packages: -p carry -p carry_base"), "{action}");
}

// A commit from before the action `oldest-git` has an older `rust-tests`, which takes no packages and would test the
// whole workspace: the job takes both from the workflow's commit, and a commit that has the action keeps its own.
#[test]
fn a_commit_without_the_oldest_gits_action_takes_it_and_the_tests_action_from_the_workflows_commit() {
    let write = |repository: &Path, action: &str, content: &str| {
        let dir = repository.join(".github/actions").join(action);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("action.yml"), content).unwrap();
    };
    let commit = |repository: &Path, actions: &[(&str, &str)]| {
        for (action, content) in actions {
            write(repository, action, content);
        }
        git_in(repository, &["add", "."]);
        git_in(repository, &["commit", "-qm", "Actions"]);
        git_in(repository, &["rev-parse", "HEAD"])
    };
    let dir = tempfile::tempdir().unwrap();
    let origin = dir.path().join("origin");
    std::fs::create_dir(&origin).unwrap();
    git_in(&origin, &["init", "-q"]);
    let old = commit(&origin, &[("hosted", "old"), ("rust-tests", "old")]);
    let own = commit(&origin, &[("oldest-git", "own"), ("rust-tests", "own")]);
    let new = [("hosted", "new"), ("rust-tests", "new"), ("oldest-git", "new")];
    let workflow_commit = commit(&origin, &new);
    let supply = |file: &str| {
        let found: Vec<String> = workflow_scripts(file)
            .into_iter()
            .map(|(_, script)| script)
            .filter(|script| script.contains("oldest-git") && script.contains("git restore"))
            .collect();
        assert_eq!(found.len(), 1, "{file}");
        found[0].clone()
    };
    // The two workflows' scripts are the same, so one is run.
    let script = supply("ci.yml");
    assert_eq!(script, supply("fast.yml"));
    for (at, rust_tests, oldest_git) in [(&old, "new", "new"), (&own, "own", "own")] {
        let checkout = dir.path().join(oldest_git);
        git_in(dir.path(), &["clone", "-q", "origin", checkout.to_str().unwrap()]);
        git_in(&checkout, &["checkout", "-q", at]);
        run_script(&script, &checkout, &[("WORKFLOW", &workflow_commit)]);
        let had = |action: &str| read(&checkout.join(".github/actions").join(action).join("action.yml"));
        assert_eq!(had("hosted"), "old", "{oldest_git}");
        assert_eq!(had("rust-tests"), rust_tests, "{oldest_git}");
        assert_eq!(had("oldest-git"), oldest_git, "{oldest_git}");
    }
}

// The filter the action gives leaves the reftable tests out and, where `scope` left groups out, those too: the two are
// one filterset, as nextest runs what any of several matches.
#[test]
fn the_oldest_gits_tests_leave_out_the_reftable_tests_and_the_groups_left_out() {
    let action = root().join(".github/actions/oldest-git/action.yml");
    let filter = (scripts(&read(&action), "oldest-git/action.yml", false).unwrap_or_else(|e| panic!("{e}")))
        .into_iter()
        .map(|(_, script)| script)
        .find(|script| script.contains("filter="))
        .expect("the step that writes the filter");
    let dir = tempfile::tempdir().unwrap();
    let output = dir.path().join("output");
    let given = |skip: &str| {
        std::fs::write(&output, "").unwrap();
        let env = [("RUST_SKIP", skip), ("GITHUB_OUTPUT", output.to_str().unwrap())];
        run_script(&filter, dir.path(), &env);
        read(&output)
    };
    assert_eq!(given(""), "filter=not test(reftable)\n");
    assert_eq!(given("not test(a)"), "filter=(not test(a)) & not test(reftable)\n");
    // The action of the tests takes the packages given in place of the whole workspace.
    let calls = dir.path().join("calls");
    let cargo = dir.path().join("cargo.sh");
    std::fs::write(&cargo, format!("cargo() {{ echo \"$*\" >> '{}'; }}\n", calls.display())).unwrap();
    let env = [
        ("BASH_ENV", cargo.to_str().unwrap()),
        ("PACKAGES", "-p carry -p carry_base"),
        ("TEST_STOP", ""),
        ("RUST_SKIP", "not test(reftable)"),
    ];
    run_script(&rust_tests_script(), dir.path(), &env);
    let called = read(&calls);
    assert!(
        called.starts_with("nextest run -p carry -p carry_base --locked") && !called.contains("--workspace"),
        "{called}"
    );
    assert!(called.trim_end().ends_with("-E not test(reftable)"), "{called}");
}

// The results of the run are those of the latest attempt's jobs, by the ids of their artifacts: every upload of an
// artifact of results in the jobs that `check` needs has an id that a job output gives, and `check` reads that output.
#[test]
fn every_artifact_of_results_reaches_check_by_the_id_its_job_outputs() {
    let text = workflow("ci.yml");
    let jobs = block(&text, "jobs");
    let check = under(&jobs, "check").join("\n");
    let mut uploads = 0;
    for job in children(&jobs) {
        let lines = under(&jobs, &job);
        for (at, line) in lines.iter().enumerate() {
            let Some(artifact) = line.trim().strip_prefix("name: junit-") else {
                continue;
            };
            let step = (lines[..at].iter().rev())
                .take_while(|l| !l.trim_start().starts_with("- uses:"))
                .find_map(|l| l.trim().strip_prefix("id: "))
                .unwrap_or_else(|| panic!("{job}: the upload of junit-{artifact} has no id"));
            let output = format!("      {step}: ${{{{ steps.{step}.outputs.artifact-id }}}}");
            assert!(
                lines.contains(&output.as_str()),
                "{job}: no output for junit-{artifact}"
            );
            let read = format!("needs.{job}.outputs.{step} ");
            assert!(check.contains(&read), "check does not read {read}");
            uploads += 1;
        }
    }
    assert_eq!(uploads, 6, "the uploads of results");
}

/// A directory holding, for each artifact, the zip `<id>.src.zip` of one file, and `tools.sh`, the start of a bash
/// script given as `BASH_ENV` under which `gh api .../artifacts/<id>/zip` prints that zip, `git` answers a commit and an
/// empty archive, and `python3` writes its arguments, one a line, to `$RUNNER_TEMP/python-args`.
fn artifacts(files: &[(&str, &str)]) -> tempfile::TempDir {
    let dir = tempfile::tempdir().unwrap();
    for (id, file) in files {
        let made = Command::new("python3")
            .args([
                "-c",
                "import sys, zipfile; zipfile.ZipFile(sys.argv[1], 'w').writestr(sys.argv[2], sys.argv[3])",
            ])
            .arg(dir.path().join(format!("{id}.src.zip")))
            .args([file, id])
            .status()
            .expect("python3 starts");
        assert!(made.success());
    }
    std::fs::write(
        dir.path().join("tools.sh"),
        r#"gh() {
  local url="" id
  for url; do :; done
  id=${url%/zip}
  cat "$SOURCES/${id##*/}.src.zip"
}
git() {
  case "$1" in
    rev-parse) echo abc ;;
    archive) tar -cf - -T /dev/null ;;
  esac
}
python3() { printf '%s\n' "$@" > "$RUNNER_TEMP/python-args"; }
"#,
    )
    .unwrap();
    dir
}

/// Runs a step's script with the tools of `artifacts` in place of the programs, with `$RUNNER_TEMP` the directory
/// `name` under theirs; returns whether it ended well, what it printed and that directory.
fn run_with_artifacts(script: &str, dir: &Path, name: &str, env: &[(&str, &str)]) -> (bool, String, PathBuf) {
    let temp = dir.join(name);
    std::fs::create_dir_all(&temp).unwrap();
    let tools = dir.join("tools.sh");
    let mut given = vec![
        ("BASH_ENV", tools.to_str().unwrap()),
        ("GITHUB_REPOSITORY", "owner/repository"),
        ("GITHUB_OUTPUT", "/dev/null"),
        ("RUNNER_TEMP", temp.to_str().unwrap()),
        ("SOURCES", dir.to_str().unwrap()),
    ];
    given.extend_from_slice(env);
    let (status, said) = try_script(script, &temp, &given);
    (status.success(), said, temp)
}

// The step of `check` that gathers the results downloads the artifacts of the ids its jobs gave and no other, whatever
// the ids, and fails where a job that always has results to give passed and gave none.
#[test]
fn check_gathers_the_artifacts_of_the_ids_given_and_fails_where_a_passed_job_gave_none() {
    let script = script_of("ci.yml", "passed and gave no results");
    let dir = artifacts(&[("7", "page tests.xml"), ("8", "test.xml")]);
    let gather = |name: &str, passed: &str, ids: &[(&str, &str)]| {
        let mut env: Vec<(&str, &str)> = vec![
            ("TREE", "skipped"),
            ("PAGE_TESTS", "skipped"),
            ("TEST", "skipped"),
            ("TREE_RESULTS", ""),
            ("PAGE_RESULTS", ""),
            ("PAGE_TESTS_RESULTS", ""),
            ("PAGE_NIGHTLY", ""),
            ("TEST_RESULTS", ""),
            ("TEST_NIGHTLY", ""),
        ];
        env.extend(passed.split_whitespace().map(|job| (job, "success")));
        env.extend_from_slice(ids);
        run_with_artifacts(&script, dir.path(), name, &env)
    };
    let ids = [("PAGE_TESTS_RESULTS", "7"), ("TEST_RESULTS", "8")];
    let (ok, said, temp) = gather("given", "PAGE_TESTS TEST", &ids);
    assert!(ok, "{said}");
    let results = temp.join("test-results");
    assert_eq!(read(&results.join("page tests.xml")), "7");
    assert_eq!(read(&results.join("test.xml")), "8");
    for (job, name) in [("TREE", "tree"), ("PAGE_TESTS", "page tests"), ("TEST", "test")] {
        let (ok, said, _) = gather(job, job, &[]);
        let want = format!("The job {name} passed and gave no results.");
        assert!(!ok && said.contains(&want), "{job}: {said}");
    }
    let (ok, said, _) = gather("none passed", "", &[]);
    assert!(ok, "a job that did not pass may give none: {said}");
}

// A run keeps every attempt's artifacts under one name, so no job of the full workflow takes one by its name: the runs
// again of the limit for one test read the results by the ids their jobs gave, and `check` reads the runs again by the
// ids `limit-again` gives, each under a name of its own.
#[test]
fn the_runs_again_of_a_slow_test_are_given_and_read_by_the_ids_of_the_latest_attempt() {
    let text = workflow("ci.yml");
    assert!(!text.contains("gh run download"), "a download by name");
    let jobs = block(&text, "jobs");
    let again = under(&jobs, "limit-again").join("\n");
    let check = under(&jobs, "check").join("\n");
    for n in ["1", "2"] {
        let given = format!("reading_{n}: ${{{{ steps.reading.outputs.reading_{n} }}}}");
        assert!(again.contains(&given), "{again}");
        let taken = format!("READING_{n}: ${{{{ needs.limit-again.outputs.reading_{n} }}}}");
        assert!(check.contains(&taken), "{check}");
    }
    for job in ["page-tests", "test"] {
        for output in ["results", "nightly_list"] {
            let taken = format!("${{{{ needs.{job}.outputs.{output} }}}}");
            assert!(again.contains(&taken), "{again}");
        }
    }
}

// The steps that run only on a pull request put what they download where the limit's script is told to read it: the
// results of the jobs for the names to run again, and for the verdict each run again in a directory of its number; a run
// again that gave no id is said, and has no directory.
#[test]
fn the_steps_of_the_limit_put_the_artifacts_of_the_ids_where_the_gate_reads_them() {
    let dir = artifacts(&[("7", "page tests.xml"), ("8", "test.xml"), ("9", "junit.xml")]);
    let given = |temp: &Path, option: &str| {
        let said = read(&temp.join("python-args"));
        let mut lines = said.lines();
        lines
            .find(|line| *line == option)
            .unwrap_or_else(|| panic!("no {option}: {said}"));
        PathBuf::from(lines.next().expect("the option's value"))
    };

    let names = script_of("ci.yml", r#"--names "$RUNNER_TEMP/limit/names""#);
    let (ok, said, temp) = run_with_artifacts(&names, dir.path(), "names", &[("RESULTS", "7 8")]);
    assert!(ok, "{said}");
    let results = given(&temp, "--results");
    assert_eq!(read(&results.join("page tests.xml")), "7");
    assert_eq!(read(&results.join("test.xml")), "8");

    let verdict = script_of("ci.yml", r#"--again "$RUNNER_TEMP/limit/again""#);
    let ids = [("READING_1", "9"), ("READING_2", "")];
    let (ok, said, temp) = run_with_artifacts(&verdict, dir.path(), "verdict", &ids);
    assert!(ok && said.contains("No results of the run again 2."), "{said}");
    assert_eq!(given(&temp, "--results"), temp.join("test-results"));
    let again = given(&temp, "--again");
    assert_eq!(read(&again.join("1/junit.xml")), "9");
    assert!(!again.join("2").exists());
}

// The fast check `flow-texts` runs where a request names it, and only there, and uploads what it writes.
#[test]
fn the_texts_of_the_flows_are_written_by_a_named_fast_check() {
    let declaration: toml::Table = read(&root().join("wf-agents.toml")).parse().expect("a declaration");
    let declared = declaration["ci"]["fast"]["checks"].as_array().expect("named checks");
    assert!(declared.iter().any(|check| check.as_str() == Some("flow-texts")));
    let fast = workflow("fast.yml");
    let job = under(&block(&fast, "jobs"), "flow-texts").join("\n");
    assert!(
        job.contains("if: ${{ contains(fromJSON(inputs.checks || '[]'), 'flow-texts') }}"),
        "{job}"
    );
    assert!(job.contains("ref: ${{ inputs.commit }}"), "{job}");
    assert!(job.contains("flow situations"), "{job}");
    assert!(job.contains("name: flow-texts"), "{job}");
    assert!(!workflow("ci.yml").contains("flow situations"));
}

// The script that reads the groups has its own cases, run here: where a group is kept or left out for a change, the
// nightly run, a change GitHub cannot say, the selectors, the tests listed to run beside a fast request and that the
// repository's own are tests the two runners find, and each way the file can be wrong. About half a second, most of it
// the runners' reading of the sources.
#[test]
fn the_groups_script_keeps_its_cases() {
    let done = Command::new("python3")
        .arg("-I")
        .arg(root().join(".config/nightly_groups_test.py"))
        .output()
        .expect("python3 starts");
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&done.stdout),
        String::from_utf8_lossy(&done.stderr)
    );
    assert!(done.status.success(), "{said}");
    assert!(said.contains("OK"), "{said}");
}

// The repository's own file of groups is of the form the script reads, and every path and page file in it is in the
// repository, as the workflow's steps rely on.
#[test]
fn the_repositorys_groups_are_of_the_form_the_script_reads_and_name_what_exists() {
    let done = Command::new("python3")
        .arg("-I")
        .arg(root().join(".config/nightly_groups.py"))
        .arg("check")
        .output()
        .expect("python3 starts");
    let said = String::from_utf8_lossy(&done.stderr);
    assert!(done.status.success(), "{said}");
    assert!(said.is_empty() && done.stdout.is_empty(), "{said}");
}
