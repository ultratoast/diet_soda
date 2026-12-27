# diet_soda Configuration

The active configuration is `~/.config/diet_soda/config.json`. The first launch
with no existing config and no `--config` flag automatically creates the full
default tree below; the announcement is written to stderr so scripted
`--prompt` output is unaffected. `diet_soda --init` is the explicit,
non-overwriting variant: it prints `Created <path>` to stdout and refuses to
overwrite an existing config or companion file.

Default tree:

```text
~/.config/diet_soda/
  config.json
  AGENTS.md
  theme.json
  bash-permissions.json
  CONFIGURATION.md
  QUEUE_AND_ACCESS.md
  .diet_soda-init.lock
  workflows/*.json
  skills/<name>/SKILL.md
  prompts/*.md
  sessions/<session-id>.jsonl
  sessions/diet_soda.log
  exports/MM:DD:YYYY-HH:mm:ss.txt
```

The binary reads these files at startup; editing them never requires
recompilation. Auto-init serializes concurrent first-run launches through a
persistent sentinel file (`.diet_soda-init.lock`) beside the config;
whichever process publishes first, the rest of the tree is filled in with
`create_new(true)` so no companion file is ever clobbered. The sentinel file
stays on disk across launches; only the per-process lock on it is held while
the publisher is alive.

## Named Arrays

`models`, `agents`, and `tools` are arrays of objects. Every object needs
a unique `name`:

```json
{
  "models": [
    {"name":"fast","provider":"openrouter","model":"openai/gpt-4.1-mini","max_tokens":4096}
  ],
  "agents": [
    {"name":"plan","model":"openrouter:~deepseek/deepseek-flash-latest","can_edit":false,"prompt":"./prompts/plan.md"},
    {"name":"make","default":true,"model":"openrouter:~deepseek/deepseek-flash-latest","prompt":"./prompts/make.md","can_edit":true},
  ],
  "tools": [
    {"name":"run_tests","type":"command","description":"Run tests.","command":"cargo","args":["test","--locked"],"hitl":true,"destructive":false,"network_access":false}
  ]
}
```

`can_edit` defaults to `false` for configured agents and subagents. It gates
`write_file`, destructive custom command tools, and MCP tools classified as
edit-capable (read-only-classified MCP tools are offered to every agent) —
not `shell`. Root/main agents keep `shell` for recognized safe
forms; a child agent that omits `tools` defaults to `web_fetch`, `read_file`,
`glob`, `grep`, and `load_skill` (no `shell`). An explicit child tool list is honored as
written, subject only to global tool availability and the normal bash policy
and approval rules; a child's `tools`, `mcp_servers`, `can_edit`, and
`allow_outside_workspace` come only from its own agent entry, so the parent's
settings never narrow them. Only the depth limit, budget, and activity id are
inherited from the parent. Migration note: children no longer receive `shell` by
default; add `"shell"` to a child agent's explicit `tools` list if it needs it.
The literal agent name `default` is reserved; mark one agent
with `"default": true` instead — only one agent may be marked as the default, and
it is used for a new top-level session when no agent is explicitly selected.

### Agent model rotation

An agent may list several models in an optional `models` array on its entry.
Successive runs of that agent rotate through the entries in order: the first
run uses the first entry, the next run the second, and the list wraps to the
first entry after the last. `model` remains what the UI shows for the agent
and the fallback. A per-run `model` override — for example a workflow step's
`model` field — wins for that run and skips the rotation. This agent-level
array is separate from the top-level `models` array of named model aliases.

```json
{"name":"build","model":"openrouter:~openai/gpt-luna-latest","models":["openrouter:~openai/gpt-luna-latest","openrouter:~anthropic/claude-haiku-latest","openrouter:minimax/minimax-m4","openrouter:moonshotai/kimi-k3.2-flash"],"prompt":"./prompts/build.md","can_edit":true}
```

The workspace is the default filesystem boundary. `write_file` rejects paths
outside it, including traversal and symlink escapes. `read_file` asks for approval
before reading an existing outside path. Command tools must use an in-workspace
working directory unless the agent explicitly sets `allow_outside_workspace: true`,
and each agent takes that setting from its own entry.

`extra_read_roots` is an optional top-level list of extra directories every
agent may read without outside-workspace approval:

```json
{
  "extra_read_roots": ["/Users/me/src/shared"]
}
```

The grant covers reads only — `write_file` and other writes under those roots
still require approval. Paths are canonicalized when used, and nonexistent
paths are ignored; the field defaults to an empty list. Independently of that
setting, Cargo's home (`$CARGO_HOME` when set and non-empty, otherwise
`~/.cargo`) is always readable without outside-workspace approval for every
agent, while writes there remain in the usual approval flow.
These exemptions apply to the harness's own read tools (`read_file`,
`read_directory`). A shell command whose argv names a path under one of these
roots still goes through the normal outside-workspace approval flow, because
commands such as `sed -i` and `perl -pi` can rewrite an argv path in place.

On Unix, newly created config-tree files get mode `0600` and directories `0700`
(further restricted by the process umask). Existing files and directories are
never chmodded, so operator-set permissions survive every launch.

Modes are no longer needed. Use named agents and workflows instead. `/mode` accepts
agent names as an alias for `/agent`; older `modes` settings remain tolerated for
compatibility. Tab and the `/agent` picker offer non-hidden configured agents, not
legacy modes. Agents marked `hidden: true` remain available to workflows and
delegation and can still be selected with an explicit `/agent name` command.

### Output cap and context window

Two explicit global settings bound every request:

- `max_context_tokens` (default `1_000_000`) — the maximum session context, i.e.
  the input-token budget per request. History is trimmed to fit what remains
  after reserving the output cap and the system/tool prompt bytes.
- `max_output_tokens` (default `128_000`) — the maximum output tokens per
  request, sent as `max_tokens` (OpenAI `max_completion_tokens`, Anthropic
  `max_tokens`).

Both must be positive, and `max_output_tokens` must not exceed
`max_context_tokens`.

A model may override either global: its `max_tokens` replaces
`max_output_tokens`, and its `context_window` (minimum 10 tokens) replaces
`max_context_tokens`. Limits discovered from the provider catalog (a context
window or a per-model max-output limit) only ever lower the effective value,
never raise it. There is no `window / 4` derivation: the output cap no longer
follows from the context window.

For a model whose real window is ~1M tokens, set `context_window` on its named
`models` entry so the input budget reflects that window (discovery only lowers,
so it cannot raise the global for you):

```json
{"name":"fast","provider":"openrouter","model":"z-ai/glm-5.3-flash","max_tokens":128000,"context_window":1048576}
```

**Caveat:** if the effective output cap would meet or exceed the effective
context limit it is clamped to just below the limit, which leaves no input
budget — such a request fails with a context-budget error instead of being
silently shrunk. Config validation rejects an explicit `context_window` that
does not leave room below `max_tokens`/`max_output_tokens`. An explicit
`context_window` combined with `discover_model_limits: false` can exceed the
provider's advertised output ceiling and get the request rejected; discovered
limits (the default) clamp the cap to it. Catalog-discovery failures are logged
(tracing warn) and, for the active/default provider, surfaced as a status
message; unconfigured providers are warn-only.

Agent `model` fields written as `provider:model` inherit the top-level
`model` block, so prefer named `models` entries when you need per-model
settings such as `context_window`.

## Providers And Authentication

Providers may use OpenRouter, LiteLLM, OpenAI, Anthropic, or another compatible
HTTP endpoint. Authentication defaults are selected from `kind`, while `headers`
adds or overrides request headers for both chat and model-catalog requests. Header
values may reference environment variables with `${VAR}`; values are resolved only
when a request is sent.

```json
{
  "providers": {
    "company": {
      "kind": "openai",
      "base_url": "https://llm.example.com/v1",
      "api_key_env": "COMPANY_API_KEY",
      "headers": {
        "X-Tenant": "${COMPANY_TENANT}",
        "Authorization": "Token ${COMPANY_API_KEY}"
      },
      "allow_private_networks": false
    }
  }
}
```

An explicit `Authorization` header overrides the built-in bearer header. Provider
and model-catalog connections are DNS-validated and pinned; redirects and proxies
are disabled. Private/local provider addresses (for example `127.0.0.1`) require
`allow_private_networks: true` on that provider. HTTP MCP servers have the same
per-server option.

## Prompts And Paths

Prompt fields can be inline strings or exact `./relative/path` references resolved
beside `config.json`. Supported fields are `system_prompt`, agent `prompt` and
`system_prompt`, and agent-mode `prompt`. Referenced files are UTF-8 and capped at
1 MB.

Directory settings such as `workspace`, `workflows_dir`, `skills_dir`,
`sessions_dir`, `exports_dir`, and `skills.directories` resolve relative to the
config directory. An empty `workspace` means the directory from which the binary
was launched.

## Bash Policy

Set `"bash-permissions": "unified"` (the default) to load `bash-permissions.json`
beside the config and enforce it on every `shell`, `gh`, and user-defined
command-tool call; for a custom command tool the rules match the
template-rendered command line. `"none"` disables all bash permission
enforcement, legacy and new; the companion file is then ignored without error.

The policy file has two layers.

`blocked_commands` and `blocked_patterns` are legacy hard denies: command names
(matched case-insensitively against the executable basename) and invocation
fragments (matched as contiguous lowercase token sequences against the
normalized invocation). The shipped lists cover destructive filesystem, Git,
cloud, container, Kubernetes, package/publishing, and pipe-to-shell patterns.
Nothing bypasses them — not an approval, not a session grant, not an `allow`
rule — and they stay enforced alongside any `bash` rules. To make a currently
blocked command prompt instead of fail, remove it from the legacy lists and add
an `ask` rule.

The optional `bash` field adds ordered glob rules. It accepts a scalar effect,
which equals a single `"*"` rule:

```json
{ "bash": "ask" }
```

or an object mapping command-line globs to `"allow"`, `"ask"`, or `"deny"`,
matching the shipped file:

```json
{
  "bash": {
    "*": "ask",
    "git rev-parse*": "allow",
    "git push*": "ask",
    "git push --force*": "deny"
  }
}
```

**Order is significant.** Rules are evaluated in document order and the last
matching rule wins; the baseline-first convention exists for that reason. In
the example above `git push --force` is denied even though `git push*` asks,
because the narrower rule comes later — swapping the two lines turns the hard
deny into a prompt. Because the last match wins, a later `allow` *does* override
an earlier `deny`; place deny rules **after** any broader allow rules
(deny-last convention) to keep the block authoritative. The shipped default
uses the same ordering with `ask` instead of `deny`: its four force-push rules
sit last, after `"git push*": "ask"`, so `git push --force` prompts for approval
rather than running. JSON tooling that sorts keys or round-trips the file
through a re-serializer changes policy meaning, and a repeated glob is kept as
two rules with the later occurrence winning.

Matching runs against a canonical subject, not the raw command line. The
executable basename is used, so `/bin/rm` and `rm.exe` match `rm` rules;
everything is lowercased; git global options between `git` and the subcommand
are removed, so `git -C /path push --force` evaluates as `git push --force`;
and the tokens are joined with single spaces, each token POSIX-quoted when it
contains characters outside `A-Za-z0-9` and `-_/.:=`. Quoted arguments keep
their boundaries: `git commit -m "push --force"` has subject
`git commit -m 'push --force'` and does not match `git push --force*`.

Glob syntax: a pattern must cover the whole subject — matching is anchored, not
a substring search. `*` matches zero or more characters, including spaces and
quotes; `?` matches exactly one character; `\` escapes `*`, `?`, and `\` —
inside a JSON string write `\*` for a literal asterisk and `\\` for a
literal backslash. There are no character classes, and matching is
case-insensitive. Invalid escapes — a backslash before anything other than `*`,
`?`, or `\`, or a trailing lone backslash — are rejected when the policy loads,
naming the offending pattern.

Effects (accepted case-insensitively, e.g. `allow` or `ALLOW`; lowercase is
conventional):

| Effect | Behavior |
| --- | --- |
| `deny` | Hard block evaluated before any approval prompt: the call fails as a tool error instead of asking, and the check runs again at execution. An approval cannot bypass it. The error names the matched glob. |
| `ask` | Forces the approval prompt, which names the matched rule. `y` approves once, `p` grants the command family for the current session, `n` rejects, and `a` aborts. |
| `allow` | Suppresses only the ordinary risk heuristic (script, mutating, network, and redirect classification) and the `gh` non-read-only ask gate — so `{"gh *": "allow"}` also auto-runs destructive `gh` forms. It never overrides the legacy `blocked_commands` / `blocked_patterns` lists, tool-level HITL gates (`approval_tools`, custom-tool `hitl`, `destructive`), or outside-workspace path approval. Among `bash` rules the last matching rule wins, so a later `allow` does override an earlier `deny` — follow the deny-last guidance above. |

An invocation that matches no `bash` rule falls back to the ordinary approval
heuristic: recognized read-only forms (`cat`, `ls`, `grep`, read-only `find`,
and Git/AWS/GitHub/package queries) run without approval, while mutating and
unknown operations ask — including scripts, builds, package changes, and
`make` targets. The shared tooling set includes `python`/`python3`, `cargo`,
`yarn`, `pip`/`pip3`, `npm`, `make`, `aws`/`awscli`, `pup`, `gh`, and `gws`.
For these cloud CLIs the read-only args classifier decides: `aws s3 ls`,
`awscli iam list-users`, and `gws drive files list` run without approval,
while `gws drive files create` and every non-read aws operation ask (and
are denied for read-only agents). Credential forms stay gated in
particular: `aws eks get-token` is explicitly classified as not read-only
— it prints a cluster auth token — so it prompts or is denied. Only a
normalized executable path qualifies (`/usr/bin/gws`, not
`./target/debug/gws`), and because these CLIs are also on the
network/credential exclusion list, the classifier is authoritative only
where the fallback consults it: explicit rules win as written.
The classification is best-effort and not a sandbox. AWS/GitHub credential or
secret retrieval and commands that download to local files also ask because
they disclose credentials or write local state. Because the shipped baseline is
`"*": "ask"`, every invocation resolves to a rule; unrecognized read-only forms
prompt unless you add an explicit allow rule or set `"bash-permissions"` to
`"none"`.

Non-executing `awk` (also `gawk`, `mawk`, `nawk`, and `original-awk`) is a
recognized read: `awk '{print $1}' f` runs without approval for every agent
type, and edit-capable (`can_edit`) scopes auto-run it, mirroring the
non-executing `sed` and `perl` editor override. An awk program that can run a
command (`system(...)`, a pipe to a command, `|&`) or cannot be inspected
(`-f program.awk`, `--source`, an unrecognized option) prompts `can_edit`
agents and is denied for read-only agents, and redirected output
(`print $1 > "out"`, `printf ... >> "log"`) counts as a write: allowed for
`can_edit` scopes, denied for read-only agents. Explicit rules win as
written: only a missing rule or the catch-all `*` `ask` is upgraded, so a
specific `awk*` `ask`/`deny` rule still prompts or denies.

The shipped `bash` section allows only forms that cannot mutate state or
execute anything regardless of arguments: `ls`, `cat`, `head`, `tail`, `grep`,
`wc`, `pwd`, `which`, `git rev-parse`, `git ls-files`, and
read-only `gh` list/view forms. Broader allows are
deliberately absent: `"git log*": "allow"` would also admit
`git log --ext-diff`, which executes a repository-configured external diff
driver, and `git log --output=<file>`, which writes a file. `git status` is
likewise excluded: it can execute a repository-configured `core.fsmonitor`
hook and writes `.git/index`. `git status`, `git log`, `git diff`, and
`git show` therefore prompt; add an allow rule if you accept that trade-off.
The shipped `"git push --force*"` approval rule also matches `--force-with-lease`
and `--force-if-includes`; that breadth is intentional and conservative, so a
force-push always prompts.

`shell` stays within each agent's tool scope: root/main agents have it, while a
child needs it in its explicit `tools` list. The `write_file`,
destructive-custom-tool, and HITL-MCP gates are unchanged. A standing
`allow_outside_workspace` grant suppresses only the outside-path approval
reason; the bash policy, including the `"*": "ask"` baseline, still applies in
full. Outside-workspace shell and command-tool calls remain approved per call,
and a policy `allow` rule never overrides the outside-path check. Explicit
`approval_tools` and custom-tool `hitl` settings still require approval.

Eligible command-family approvals offer `y` once, `p` for the same command
family for the rest of the current session, `n` to reject, and `a` to abort.
Policy `ask` prompts use the same keys and grants. Grants are in-memory, shared
with subagents, and cleared by `/clear` and `/new`. They do not bypass explicit
deny rules, outside-workspace checks, or separate HITL gates.

Outside `read_file` is approved once per directory: the approval covers every
file in that directory for the session.

When a shell command is denied for an outside-workspace path, the approval
dialog names the directory and offers `p` to allow that directory for the rest
of the session; a plain approval covers only that one call. A directory grant
suppresses only the outside-workspace reason, so policy rules and
`approval_tools` still prompt.

If the policy file is missing, the embedded default policy applies. A
present-but-malformed file — invalid JSON, an unknown field, a non-string
effect, or an effect other than `allow`/`ask`/`deny` — is a hard error, so a
broken edit fails closed instead of silently disabling the policy. Older
diet_soda binaries reject a policy file containing the `bash` field with an
unknown-field error; upgrade the binary before editing the policy. Hook-spawned
processes are not covered by bash permissions. See `QUEUE_AND_ACCESS.md` for
the full queueing and access reference.

## Subprocess Environment

Subprocesses never inherit the harness's ambient environment. Each child receives
an explicit baseline (`PATH`, `HOME`, `USER`, `LOGNAME`, `LANG`, `LC_*`,
`TERM`, `TMPDIR`, `XDG_CONFIG_HOME`)
plus the configured `env` overlay of the tool, hook, or MCP server. `${VAR}`
references inside `env` values resolve against the harness environment at
execution time. The `gh` builtin forwards GitHub token variables (`GH_TOKEN`,
`GITHUB_TOKEN`, `GH_ENTERPRISE_TOKEN`, `GH_HOST`). Pass variables such as
`SSH_AUTH_SOCK`, proxy settings, or cloud credentials explicitly through `env`
when a tool needs it.

## Network isolation

Model-invoked shell commands have host network access by default; set top-level
`shell_network_access: false` to opt out, which runs every shell command inside
the platform network-denial sandbox. Configured command tools and hooks also
have host network access by default; set `network_access: false` on the tool or
hook to opt that process out. Stdio MCP servers are the exception: they are
network-denied by default and opt in with `network_access: true`. Linux uses an
unprivileged user/network namespace (`unshare`); macOS uses the system
`sandbox-exec` network deny profile. If sandbox setup fails, the requested child
process is not run. This restricts IP networking only; it is not filesystem
isolation and does not block access to local IPC sockets.

Network access controls:

- The built-in shell has host network access by default; set
  `shell_network_access: false` to opt out into the sandbox.
- Configured command tools and hooks have host network access by default; set
  `network_access: false` on the tool or hook to opt that process out.
- `network_access: true` on a stdio MCP definition grants host-network access;
  stdio MCP servers are network-denied by default.
- The `gh` builtin is explicitly network-enabled because remote GitHub access is
  its purpose.

A child-process network grant is unrestricted egress, not a domain allowlist.
App-owned HTTP requests use separate policy: web fetch/custom HTTP validate and
pin each destination; provider and HTTP-MCP endpoints are fixed in config and
pinned after validation. Private provider/MCP endpoints require their own
`allow_private_networks: true` setting; that does not change the public-only
checks for user/model-selected URLs.

## Built-in Tool Timeouts

`builtin_timeouts` configures the two built-ins that shell out:

```json
{
  "builtin_timeouts": {
    "shell_timeout_seconds": 600,
    "gh_timeout_seconds": 600
  }
}
```

Both default to 600 seconds and must be positive. Provider `timeout_seconds`
bounds the response header wait and then re-arms as a per-chunk idle gap; it is
not a total stream duration.

## Tool Output Caps And Token Estimation

Two top-level byte caps bound payloads before token estimation:

```json
{
  "max_tool_output_bytes": 524288,
  "max_delegate_prompt_bytes": 65536
}
```

`max_tool_output_bytes` (default 524288, 512 KB) caps a single tool's output
retained for the model. `max_delegate_prompt_bytes` (default 65536, 64 KB) caps
a generated delegate prompt. Both must be positive.

`bytes_per_token` is a per-model setting that converts byte counts to
estimated tokens; it defaults to `3.0` and must be a finite number greater
than zero:

```json
{"name":"fast","provider":"openrouter","model":"z-ai/glm-5.3-flash","max_tokens":128000,"bytes_per_token":3.0}
```
