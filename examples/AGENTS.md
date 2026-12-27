## Agent Catalog

These are the configured agents. Hidden agents are still available to workflows
and delegation but are not offered by the Tab agent switcher.

## Prohibited invocations

Never use command-line tools to invoke arbitrary script execution. This covers at
minimum: interpreters given inline program text (`python3 -c`, `python3 -`, `node -e`,
`perl -e`, `ruby -e`, `php -r`, `lua -e`), shells given a command string (`bash -c`,
`sh -c`, `zsh -c`), inline script program text inside `sed` (`sed 'e ...'`, `sed -e`
programs that shell out) or `awk` (`awk 'BEGIN { system(...) }'`), and piping
downloaded or decoded content into an interpreter (`curl ... | sh`, `wget ... | bash`,
`base64 -d | sh`). The shell guardrails do not block these commands, so this
prohibition is the only control on them.

Write the script to a file instead: use `write_file` to create it under the
workspace, then run it by path (e.g. `bash scripts/thing.sh`). File-based scripts are
reviewable, reproducible, and diffable.

Ordinary command invocations are unaffected: single commands such as `git status`,
`cargo test`, `rg pattern`, `ls -la`, and in-place edits such as `sed -i s/a/b/ file`
remain fine.

### `make`

Visible technical planning and execution agent (the default). Breaks work into
small parallel steps dispatched to subagents. Delegates all edits. Can edit
files.

### `plan`

Read-only planning agent. Clarifies scope, risks, dependencies, acceptance
criteria. Hidden from Tab cycling; dispatch it via `delegate` or workflow steps.

### `elephant`

Long-running coordination agent that can dispatch its own `build`, `test-writer`,
`test-runner`, `explorer`, `researcher`, `reviewer`, `debug`, and `doc-writer`
subagents. Hidden.

### `build`

Implementation agent. Makes the smallest coherent change to one file. Edits files.
Leaf agent — does not dispatch subagents. Hidden.

### `reviewer`

Independent reviewer of either a plan or a diff, chosen by the brief.
Read-only. Prioritizes correctness, security, data loss, and regressions in
code, and completeness, sequencing, assumptions, failure modes, and
testability in plans. Reports findings ordered by severity with file
references. Its prompt has separate sections for reviewing a plan and for
reviewing code. Its model rotates across `~anthropic/claude-sonnet-latest`,
`~openai/gpt-sol-latest`, and `~google/gemini-helium-latest`, one per run.
Hidden.

### `debug`

Failure investigator. Reproduces, root-causes, fixes, and adds regression tests.
Edits files. Hidden.

### `researcher`

Evidence-gathering agent. Uses web sources and reads files. Separates fact from
inference. Hidden.

### `explorer`

Repository mapping agent. Finds relevant files, data flow, interfaces, tests.
Hidden.

### `test-runner`

Verification agent. Runs narrowest checks then project-standard checks. Reports
exact commands and failures. Hidden.

### `test-writer`

Test design agent. Derives deterministic tests from requirements and failure
modes. Edits files. Hidden.

### `doc-writer`

Documentation agent for docs, docstrings, README. Edits files. Hidden.
