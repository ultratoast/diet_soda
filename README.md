# diet_soda

A small Rust terminal agent harness with streaming conversations, tools, MCP,
subagents, workflows, skills, and process-based plugin hooks.

The TUI keeps the active model, reasoning effort, session spend, conversation, and
multiline input visible. Fenced code and JSON tool output have syntax highlighting;
colors distinguish speakers, status, errors, and action buttons. The orchestration
library also runs without a terminal.

**Design priorities: performance and simplicity.** One Rust package, a small set of
focused modules, explicit configuration, and no background daemon or database.

## Quick start

### Download a binary

Versioned binaries are published to [GitHub Releases](https://github.com/ultratoast/diet_soda/releases).
Download the archive for your computer and extract it. Rust is not needed to run it.

| Platform | Archive suffix |
|---|---|
| macOS, Apple Silicon | `aarch64-apple-darwin.tar.gz` |
| macOS, Intel | `x86_64-apple-darwin.tar.gz` |
| Linux, x86-64 (glibc 2.35+, such as Ubuntu 22.04+) | `x86_64-unknown-linux-gnu.tar.gz` |

Each archive contains the `diet_soda` executable, this README,
the license, and the example configuration/workflows/skills. Put the executable in
a directory on your `PATH`, then run these commands from the project you want to use:

```sh
export OPENROUTER_API_KEY='your-key'
diet_soda
```

The first launch with no existing `~/.config/diet_soda/config.json` automatically
creates the default configuration tree (`config.json`, `AGENTS.md`, `theme.json`,
`bash-permissions.json`, `CONFIGURATION.md`, `QUEUE_AND_ACCESS.md`, the
`workflows/`, `skills/`, `prompts/`, `sessions/`, and `exports/` directories,
and the default prompt templates). A status line is written to **stderr**; stdout
stays clean so scripts that capture `--prompt` output see only model text. Run
`diet_soda --init` instead if you want to print the success line on stdout
(`Created <path>`) and to refuse the operation when a config already exists.

Keys already exported in your shell environment are inherited automatically.

Releases include `SHA256SUMS`. Compare your download's SHA-256 against its entry
using `shasum -a 256 <archive>` on macOS, `sha256sum <archive>` on Linux, or
`Get-FileHash <archive> -Algorithm SHA256` in PowerShell.

### Build from source

Building requires **Rust 1.84+**. Python 3 is needed only for the example MCP server,
example plugins, and their integration tests.

```sh
cargo build --locked
export OPENROUTER_API_KEY='your-key'
cargo run --locked
```

The first launch with no existing `~/.config/diet_soda/config.json` auto-creates
the default configuration tree. Use `cargo run --locked -- --init` to create it
explicitly; `--init` writes its success line to stdout and refuses to overwrite
an existing config. Set the model to one available to your OpenRouter account. By
default the harness uses `openai/gpt-4.1-mini`; model availability and prices are
controlled by the provider.

To try the richer example configuration directly:

```sh
cargo run --locked -- --config examples/config.json --validate-config
cargo run --locked -- --config examples/config.json
```

To build and install the binary locally:

```sh
make release
diet_soda --config /path/to/config.json
```

`make release` clears the previous release artifacts (`cargo clean --release`),
then performs a locked release build and installs `diet_soda` to
`~/.cargo/bin/diet_soda`.

To build and test the optimized binary locally without installing it:

```sh
cargo build --release --locked --bin diet_soda
./target/release/diet_soda
```

Run these commands from the repository root. The binary is `target/release/diet_soda`.
If you do not have a config yet,
run `./target/release/diet_soda --init` first, or use `--config examples/config.json`.
It inherits exported API keys from the terminal where you launch it.

## What's implemented

- OpenRouter, LiteLLM, OpenAI Chat Completions, and Anthropic Messages adapters
- Streaming text and tool calls, multi-turn history, cancellation, token usage
- Provider-reported spend or configured price estimates, including parallel child agents
- Append-only JSONL sessions with resume, exclusive locks, and interrupted-tail recovery
- Built-in web/file/process tools and JSON-defined command/HTTP tools
- JSON Schema argument validation, tool approvals, runtime enable/disable controls
- MCP stdio and Streamable HTTP: initialization, paginated tool discovery, calls,
  session headers, shutdown, and restart
- Configurable agent prompts/modes and agent-directed parallel subagent dispatch
- Exact standalone workflow JSON format with **post-step** HITL gates
- Local/HTTPS skill installation, discovery, activation, and on-demand loading
- JSON-over-stdin lifecycle/plugin hooks
- Themed, syntax-highlighted Ratatui interface and headless CLI
- Collapsed-by-default activity accordions with keyboard (F6) and mouse control
- Isolated subprocess environments and pinned, proxy-free outbound HTTP
- Runtime model/MCP additions, reasoning controls, and timestamped text exports

## Configuration

**Edit local files, not the binary.** Every startup reads the latest configuration
from `~/.config/diet_soda/config.json`, independent of the launch directory. No
recompilation is needed for models/providers, MCP definitions, tools, prompts,
agents, modes, theme settings, workflows, or skills. Models, MCPs, agents, modes,
tools, hooks, and theme settings are sections of the main JSON file; workflows and
skills have their own files beneath the same directory.

Prompt settings support config-relative file references. For example:

```json
{
  "system_prompt": "./AGENTS.md",
  "agents": {
    "reviewer": { "prompt": "./prompts/reviewer.md" }
  }
}
```

Values beginning with `./` are read as UTF-8 files relative to the directory that
contains `config.json`; other strings remain inline prompt text. This applies to
`system_prompt`, agent `prompt`/`system_prompt`, and agent-mode `prompt`. Missing,
non-file, non-UTF-8, or over-1-MB prompt references fail configuration loading.

Each configured agent has `can_edit`, defaulting to `false`. It gates `write_file`,
destructive custom command tools, and MCP tools classified as edit-capable
(read-only-classified MCP tools are offered to every agent) — not `shell`.
Root/main agents keep `shell` for recognized safe forms; a child agent
that omits `tools` does not (its defaults are `web_fetch`, `read_file`, `glob`,
`grep`, and `load_skill` — see Subagents). A child's `tools`, `mcp_servers`, `can_edit`, and
`allow_outside_workspace` come only from that child's own agent entry in
`config.json`: they are never intersected with or narrowed by the parent's
permissions, so a child configured `"can_edit": true` keeps edit access even under
a read-only parent (`write_file` remains workspace-bound). Set
`"can_edit": true` only on agents that are explicitly trusted to modify files or
run update commands.
The literal name `default` is reserved for agents; mark one agent with
`"default": true` instead. The workspace is the default filesystem boundary:
`write_file` rejects absolute paths, traversal, and symlink escapes outside it.
`read_file` requests approval before reading an existing file outside the
workspace. Canonicalized `/tmp` and `/dev` are available to every agent for
reading and writing without outside-workspace approval; the configuration
directory is read-only (writes are not covered; `write_file` refuses paths
outside the workspace, /tmp, and /dev).
Nonexistent roots are skipped. Nonexistent relative
paths resolve leniently through existing ancestors, while `..` components in a
nonexistent path fail closed. Configured command tools must use a working directory
inside the workspace unless the agent explicitly sets
`"allow_outside_workspace": true`. Children take that permission from their own
entry too, and it is never narrowed by — and never needs — the parent's setting.
This filesystem boundary is separate from shell command-path matching and its
outside-workspace approval checks, described below.
The access model marks `/usr/bin`, `/usr/local/bin`, and `/usr/share`
read + execute only: the harness's own read tools never prompt there. Shell argv matching widens
those roots for path operands (including symlinks resolving into them) only for
a bare program name on the built-in `WIDEN_READ_ONLY_COMMANDS` allowlist and
when `invocation_is_read_only` holds—not merely because auto-run approves
(`sort -T`, `git status`, `less`, `file -C` can write). A bare duplicated
`env` chain is collapsed before the gates (`env ls <path>` widens), but wrapped
launchers (`timeout 5 ls <path>`, `env FOO=1 ls <path>`), mutating flags
(`find -exec`), and explicit paths (`./ls`, `workspace/bin/ls`, `/usr/bin/ls`)
keep the narrow write roots. A `cd` in `shell -c` or a command tool's `cwd`
under those directories also keeps narrow roots; writes there still prompt.

Set `"bash-permissions": "unified"` to apply the shared
`~/.config/diet_soda/bash-permissions.json` policy to shell, `gh`, and command
tools. The embedded allow-all default starts with `"*": "allow"`, followed by
roughly 110 specific `ask` rules and then `deny` rules. Globs are anchored full-subject
matches over the normalized invocation, and the last matching rule wins. The
separate `blocked_commands` and `blocked_patterns` tiers are hard blocks: they
always deny before execution and cannot be overridden by policy or approval.
See [Unified bash policy](#unified-bash-policy) for the shipped rule groups,
read-only behavior, and code-gated exceptions. Operators can customize specific
allow/ask/deny rules; put the catch-all first and denies last. Missing policy
files use the embedded default; malformed files are errors. The embedded example
is copied by `diet_soda --init`, but an installed
`~/.config/diet_soda/bash-permissions.json` takes precedence and is never
overwritten, so existing installs must migrate or edit it themselves. Use
`"none"` only when you have intentionally replaced the policy elsewhere. See
`CONFIGURATION.md` for the full schema and glob syntax.
The shipped `examples/AGENTS.md` catalog uses the real agent names `researcher`
and `explorer` (correcting earlier `research`/`explore` headings that led catalog
coordinators to call nonexistent agents); the default installed copy at
`~/.config/diet_soda/AGENTS.md` was fixed too. Workspaces initialized elsewhere
keep a stale catalog because `--init` never overwrites installed files; refresh
those copies manually.

Default layout (also used on macOS rather than `~/Library/Application Support`):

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

Initialize once with `diet_soda --init`, edit the files with any text editor,
and restart the app to use your changes. `/reload` also rereads the active config
while idle, resetting model/agent/mode/effort and tool/MCP overrides and applying
the configured theme. It keeps the current session; changes to session/log storage
locations take effect on restart. Invalid files produce an error rather than
silently reverting to compiled defaults.

The default config path auto-initializes on first use when no `--config` flag
is supplied: the binary creates the full tree above and announces the action on
stderr, then loads and runs. `--config /path/to/config.json` is the explicit
override; if the path you pass does not exist, the binary reports the missing
path and exits with an error. `diet_soda --init` is the explicit, non-overwriting
variant of the same initialization: it writes its success line to stdout and
refuses to overwrite an existing config or any companion file. Auto-init uses a
persistent sentinel file (`.diet_soda-init.lock`) beside the config so two
concurrent first-run launches cannot publish overlapping contents; whichever
process wins, the tree is complete when the loser proceeds to load. The
sentinel file itself stays on disk across launches; only the per-process
Unix `flock` lock it carries is held while the
publisher is alive.

The default workspace is **the directory you launch from**, not the config directory.
Omit `workspace` or leave it as `""` for this behavior. An explicit `workspace`
path is resolved relative to the config file; use an absolute path to pin a project.
Storage directories, skill directories, workflow directories, and custom-command `cwd` also resolve
relative to the config file, with `~/` expansion. Executable arguments are literal
argv entries; relative paths inside them resolve in the process's working directory.

`--config /path/to/config.json` is still available as an explicit override for
testing or isolated configurations. There is no automatic project-local fallback.
See [`examples/config.json`](examples/config.json) for all supported settings.
See [`examples/CONFIGURATION.md`](examples/CONFIGURATION.md) for the editable array
shapes and field examples. `diet_soda --init` installs a copy as
`~/.config/diet_soda/CONFIGURATION.md`.
See [`examples/QUEUE_AND_ACCESS.md`](examples/QUEUE_AND_ACCESS.md) for queued
messages and the outside-access approval rules; `--init` installs it as
`~/.config/diet_soda/QUEUE_AND_ACCESS.md`.
If migrating an existing config, leave the old file intact until you have copied
your settings to the new location and checked relative paths. In particular, change
`workspace: "."` to `workspace: ""` to keep using the launch directory, and set
`skills_dir`, `workflows_dir`, `sessions_dir`, and `exports_dir` to `"skills"`,
`"workflows"`, `"sessions"`, and `"exports"` to use the new layout. Existing files
and sessions are never moved or deleted automatically.

These files are local. Credentials are supplied through environment variables.
Provider keys use `api_key_env`; a missing key is reported when that provider is
used, so unused providers need no credentials. Headers and explicit subprocess
environment entries support `${VARIABLE}` references, resolved at execution.
Resolved, explicitly configured secret values are redacted from session records:
provider key variables, every `${VARIABLE}` name referenced anywhere in the
configuration, and the GitHub token variables `GH_TOKEN`, `GITHUB_TOKEN`, and
`GH_ENTERPRISE_TOKEN` (forwarded to the `gh` tool). Redaction is exact substring
replacement with an eight-byte floor, so shorter values are not redacted and
secrets that only appear after encoding or transformation are not recognized.
Do not put credentials in URLs or prompts; unrelated secrets printed by a program
cannot be recognized automatically.

On Unix, newly created configuration, session, log, and export files get mode
`0600` and newly created directories `0700` (further restricted by your umask).
Permissions of files and directories that already exist are never changed.

### Providers and model names

Provider definitions contain `kind`, `base_url`, `api_key_env` (or `null` for an
unauthenticated local endpoint), and `timeout_seconds` (default 600).

`timeout_seconds` is **not** a total stream duration. It bounds the wait for the
response header and first bytes, then re-arms as a per-chunk idle gap: a provider
that keeps streaming never trips it as long as the gap between chunks stays under
the limit. A stream that stalls longer than the gap ends as an incomplete
response (see [Incomplete responses](#incomplete-responses)).

| Kind | Base URL example | API |
|---|---|---|
| `openrouter` | `https://openrouter.ai/api/v1` | `/chat/completions` |
| `litellm` | `http://localhost:4000/v1` | `/chat/completions` |
| `openai` | `https://api.openai.com/v1` | `/chat/completions` |
| `anthropic` | `https://api.anthropic.com/v1` | `/messages` |

OpenAI-compatible remote services can be configured with `kind: "openai"` and
their own endpoint. Services requiring a different wire protocol need an adapter
implementing `ModelProvider`.

**Using LiteLLM as a provider proxy.** Connect diet_soda to an existing LiteLLM
proxy (for example, one your team operates). You need exactly two things from
your proxy administrator: the proxy's base URL and your API key.

1. The proxy exposes one OpenAI-compatible endpoint that routes to many
   backends; server-side keys, budgets, and logging are the proxy's concern, not
   diet_soda's. diet_soda speaks Chat Completions to it via `kind: "litellm"`.
   Reasoning effort is sent in the OpenAI `reasoning_effort` body field and
   passed through when the backend supports it.

2. Add this provider block **inside the top-level `"providers"` object**:

   ```json
   "litellm": {
     "kind": "litellm",
     "base_url": "https://litellm.example.com/v1",
     "api_key_env": "LITELLM_API_KEY",
     "allow_private_networks": true
   }
   ```

   `base_url` is the proxy URL your administrator gives you, including its API
   prefix (commonly `/v1`; a local proxy is typically
   `http://localhost:4000/v1`, as in the shipped `examples/config.json`). Export
   `LITELLM_API_KEY` holding **your** key; diet_soda sends it as a bearer token
   on every request (external LiteLLM behavior). Setting `"api_key_env": null`
   is only for a proxy with no key authentication; keep both sides consistent.
   `allow_private_networks: true` is required only when the URL resolves to
   localhost/private ranges (see [Network isolation for subprocesses](#network-isolation-for-subprocesses));
   omit it for a public HTTPS proxy. `timeout_seconds` (default 600) bounds the
   header wait, then re-arms as a per-chunk idle gap rather than a total. The
   shipped example adds `"headers": {"X-Tenant": "${LITELLM_TENANT}"}`;
   `${VAR}` header values resolve per request at execution time, and an unset
   variable fails every request, including catalog fetches, so export every
   `${VAR}` you copy.

3. Model IDs are the proxy's published `model_name`s; ask your administrator,
   or list them with the `/model` picker below. Add a model entry **inside the
   top-level `"models"` array** (the shipped `examples/config.json` has a
   `local` alias for its `litellm` provider; reuse or mirror it):

   ```json
   { "name": "proxy-fast", "provider": "litellm", "model": "my-gpt4o", "max_tokens": 4096,
     "input_usd_per_million": 2.5, "output_usd_per_million": 10 }
   ```

   The two prices above are **placeholder examples**: set the real per-million
   rates charged by the proxy's backends, or omit them. Reference the model as
   the alias `proxy-fast`, as `litellm:my-gpt4o`, or as plain `my-gpt4o` when
   `litellm` is the default provider (set the top-level `model` object's
   `"provider"` to `"litellm"`; see the shape in `examples/config.json`). Agent
   `model` fields accept `litellm:my-gpt4o`. Switch live with
   `/model litellm:my-gpt4o`; add aliases at runtime with
   `/model add proxy-fast {…}`.

4. Open the picker with `/model` (not `/models`, which is the HTTP endpoint).
   It fetches the proxy's `{base_url}/models` catalog, authenticated with your
   key, with a total timeout of at most 15 seconds; it should list the proxy's
   models. Run one turn, then check `/cost`. **Spend caveat:** diet_soda reads
   cost only from `usage.cost` in the response body. LiteLLM reports
   per-response cost in its `x-litellm-response-cost` header (external LiteLLM
   behavior), which diet_soda does not read. Proxied requests therefore show
   `+ unknown` spend unless the alias carries `input_usd_per_million` /
   `output_usd_per_million` estimates.

5. Shell subprocesses have host network access by default, so agents could
   `curl` the proxy themselves (the `curl*` ask rule prompts first); provider
   traffic is harness-level and unaffected. Model IDs keep their slashes:
   `litellm:` plus a slashed ID routes correctly.

Model references in agents, workflows, and `/model` resolve as:

1. A key in `models`, such as `fast`.
2. `provider-name:model-id`, such as `openrouter:anthropic/claude-sonnet-4`.
3. A plain model ID using the configured default provider.

**Slashes are always part of the model ID.** Do not write
`openrouter/anthropic/claude-sonnet-4` to select a provider.

Model settings include an optional `max_tokens` override, optional `temperature`, optional `reasoning`, and optional
`input_usd_per_million` / `output_usd_per_million`. Provider-reported cost takes
priority. Otherwise configured prices estimate cost from reported tokens. The
TUI marks estimates with `~` and adds `+ unknown` for unpriced requests; unavailable
pricing is never represented as a known zero. Estimates do not model cache pricing,
per-request fees, or provider-specific discounts. Interrupted streams may have
incurred charges that were not reported.

Two explicit global settings bound every request. `max_context_tokens`
(default `1_000_000`) is the maximum session context — the input-token budget
per request: conversation history is trimmed to fit what remains after
reserving the output cap plus the system and tool-prompt bytes. `/compact`
performs the same trimming on demand, collapsing old tool results and clearing
reasoning to shrink the stored session history.
`max_output_tokens` (default `128_000`) is the maximum output tokens per
request, sent as `max_tokens` (OpenAI `max_completion_tokens`, Anthropic
`max_tokens`).

A model's optional `max_tokens` overrides `max_output_tokens`, and its optional
`context_window` (minimum 10 tokens) overrides `max_context_tokens`. Limits
discovered from the provider catalog (a context window or a per-model max-output
limit, discovered at startup and refreshed when `/model` loads models) only ever
lower the effective value, never raise it. If the effective output cap would
meet or exceed the context limit it is clamped to just below it, leaving no
input budget; such a request fails with a context-budget error rather than
being silently shrunk. The status bar shows the configured context limit: the
model's `context_window`, else the global `max_context_tokens`.

Non-success provider HTTP responses include a short, whitespace-collapsed,
API-key-redacted response-body snippet when available, helping diagnose errors such
as an invalid model ID.

**OpenRouter prompt caching.** For `openrouter` providers every request carries
the local session ID as OpenRouter's `session_id`, which pins a session to one
upstream provider (sticky routing, 10-minute idle expiry) so that provider's
prompt cache stays warm. For `anthropic/...` model IDs (including a leading `~`
alias) the request also enables Anthropic caching: a top-level `cache_control`
(the breakpoint advances with the conversation) plus an explicit breakpoint on
the system message, which covers the tool definitions and system prompt. Other
models cache automatically upstream and get no markers. An explicit OpenRouter
`provider.order` disables sticky routing; the harness does not send one. `/cost`
shows cache-read and cache-write tokens, and the share of input read from cache,
when the provider reports them. The prompt prefix (tools, system prompt, earlier
messages) is never rewritten mid-session, so cache hits depend on it staying
byte-identical; editing skill files or switching models mid-session resets the
cache.

### Reasoning effort

Declare a model's supported effort levels explicitly. The harness does not guess
capabilities from a model name or send unsupported settings to every endpoint.

```json
{
  "provider": "openrouter",
  "model": "openai/gpt-5",
  "max_tokens": 16384,
  "reasoning": {
    "supported_efforts": ["minimal", "low", "medium", "high"],
    "effort": "medium"
  }
}
```

Put this under an alias in `models`, then use `/model <alias>` and `/effort low`.
`/effort` shows the current/supported levels; `/effort default` removes the runtime
override. Changes take effect on the next turn and are not persisted. Switching
models clears the override. A model without a `reasoning` declaration uses its
provider default and rejects `/effort` changes with a helpful error.

The wire fields are OpenRouter `reasoning.effort`, OpenAI/LiteLLM
`reasoning_effort`, and Anthropic `output_config.effort`. The complete vocabulary is
`none`, `minimal`, `low`, `medium`, `high`, `xhigh`, and `max`; configure only the
levels accepted by your particular model. Direct Anthropic effort uses `low`
through `max`, not `none`/`minimal`, and requires an effort-capable model. Older
Anthropic budget-only thinking controls are not exposed as effort levels.

Provider-returned signed thinking/continuation metadata is preserved across tool
calls and session resume. It is not rendered as conversation text or exported as
a reasoning transcript. No extra API requests are made to discover capabilities.

In a workflow, an effort override must be supported by every selected step model.
Children use their own configured model/effort settings. Headless runs can also
use `--effort low`.

### Themes

Open `/theme` for a searchable picker with **live preview** as you type or browse.
Enter applies the highlighted theme for this session; Esc or Ctrl+C restores the
previous theme. `/theme <name>` selects directly, and `/theme configured` restores
the theme loaded from your config. Theme changes work during a run and do not
modify your configuration file.

| Built-in | Palette |
|---|---|
| `haxx0r` | Black background with phosphor greens |
| `BnP` | Black background with shades of pink |
| `solarized` | Solarized dark with its standard teal background and accents |
| `mama_j` | White and gray text on black |
| `diet_soda` | Near-black background with green and pink text |
| `blue` | Midnight blue background with ice-blue and cobalt accents |

Each preset includes matching syntax colors. To make a preset your startup theme,
set the top-level configuration field, for example `"theme": "diet_soda"`, then
`/reload`. The picker also includes **configured**, preserving your existing custom
palette. Built-in selection keeps your ASCII-border and syntax-highlighting toggles.

Alternatively, the `theme` object contains `#RRGGBB` values for `background`, `foreground`,
`accent`, `user`, `assistant`, `tool`, `error`, `border`, `muted`, `success`,
`warning`, `cta_background`, and `cta_foreground`. Action buttons use the CTA
colors; approval borders use the warning color.

`syntax_highlighting` enables fenced-code and JSON highlighting. `syntax_theme`
selects a bundled palette: `base16-ocean.dark` (default), `base16-eighties.dark`,
`base16-mocha.dark`, `base16-ocean.light`, `InspiredGitHub`, `Solarized (dark)`, or
`Solarized (light)`. The custom syntax palettes `haxx0r`, `BnP`, `mama_j`, `diet_soda`,
and `blue` are also available. Unknown languages fall back to plain text.

Copy [`examples/theme-high-contrast.json`](examples/theme-high-contrast.json) or
[`examples/theme-light.json`](examples/theme-light.json) into the `theme` object.
`/reload` applies edits and invalidates the render cache.

**Fonts come from your terminal emulator.** Choose any installed system monospace
font in its settings; the harness uses it automatically. No bundled font, Nerd Font,
or font download is required. Unicode text is wrapped by terminal cell width. Set
`theme.ascii: true` for simple ASCII borders. A terminal application cannot set the
emulator's font family through portable terminal APIs.

## TUI

| Command | Purpose |
|---|---|
| `/model` | Open the searchable model picker |
| `/model <reference>` | Switch directly to an alias or `provider:model-id` |
| `/model add <alias> <JSON-or-reference>` | Persist a new model alias and select it |
| `/effort [level\|default]` | Show or change supported reasoning effort |
| `/agent [name\|default] [agent-mode]` | Select an agent and optional mode |
| `/mode [name\|default]` | Select an application mode |
| `/workflow <file-or-name> [input]` | Run a workflow; omit arguments to list files |
| `/tools [name on\|off]` | List or toggle tools |
| `/mcp` | Search MCP servers and toggle their enabled state |
| `/mcp <name on\|off\|restart>` | Toggle/restart a server directly |
| `/mcp add <name> <JSON>` | Persist a new MCP server; UUID generated if omitted |
| `/theme [name\|configured]` | Preview/select themes in a picker or select directly |
| `/skills [name on\|off]` | List or activate skills |
| `/install-skill <source>` | Install a skill |
| `/cost` | Show session spend and unpriced request count |
| `/export [directory]` | Dump the current session to timestamped text |
| `/clear` | Fresh session ID, empty history/input, and zero spend |
| `/new` | Alias for `/clear` |
| `/sessions [all]` | Browse and resume previous sessions from this launch directory (all: every directory) |
| `/compact` | Collapse old tool results and clear reasoning to shrink the stored history payload |
| `/reload` | Reload config and reset runtime overrides |
| `/mouse [on\|off\|toggle]` | Session mouse capture; off restores native terminal selection |
| `/help`, `/quit`, `:q` | Command explanations or exit |

Example additions (the JSON is entered directly, without shell quoting):

```text
/model add fast openrouter:openai/gpt-4.1-mini
/model add thinker {"provider":"openrouter","model":"openai/gpt-5","max_tokens":16384,"reasoning":{"supported_efforts":["low","medium","high"],"effort":"medium"}}
/mcp add demo {"transport":"stdio","command":"python3","args":["examples/mcp_echo.py"],"enabled":true,"hitl":false}
/mcp demo on
/mcp deactivate demo
```

Additions validate before an atomic write to the active config file, preserve its
relative paths and environment references, and refuse duplicate names. Edit the
JSON and `/reload` to update an existing definition. The provider named in a model
definition must already exist in `providers`. MCP connections start lazily when
needed. `activate`/`deactivate` are accepted as synonyms for `on`/`off`.

Enter sends; **Alt+Enter or Ctrl+J** inserts a newline. Shift+Enter works where the
terminal reports it distinctly. Arrow keys move the caret through a multi-line
prompt; Up/Down browse input history only from the start of the input (caret
offset 0) and as a fallback when the caret cannot move further (a single-line
draft or the first/last line). PageUp/PageDown scroll the conversation.
Ctrl+Home/End scroll to the top/bottom.
Help and approval dialogs also support PageUp/PageDown, Home, and End for reviewing
long output before deciding. **F6** moves keyboard focus between the composer and
the activity list (see [Activity accordions](#activity-accordions)).
Ctrl+C cancels the active run, and Ctrl+D quits with an empty input. Esc never
cancels a run; it closes modal dialogs and returns focus from the activity list
to the composer. Bracketed paste is supported. **Tab** cycles configured agents;
**Shift+Tab** cycles backward. The order is alphabetical and wraps at either end.
Agents marked `"hidden": true` are omitted from both cycling and the `/agent`
picker, but remain available to workflows and delegation and can still be
selected explicitly with `/agent name`. If the current agent is hidden, Tab
moves to the first visible choice and Shift+Tab to the last. When one agent is
marked `"default": true`, the bare `default` scope is omitted from the cycle so
it cannot duplicate that agent. Cycling works while idle and preserves your
draft prompt.

### Model picker

Enter `/model` to open the dialog. Configured aliases, the default model, and the
current model appear immediately. Model catalogs from configured providers load
in the background using their `/models` endpoints and configured environment-variable
credentials. Unavailable catalogs show a status message; configured choices remain
selectable. Catalog requests do not generate model responses or session spend.

- Type or paste into **Search** to fuzzy-filter by alias, provider, ID, or display
  name, ignoring case. For example, `gpt41m` matches `gpt-4.1-mini`; separate words
  such as `sonnet anthropic` may appear in any order.
- **Up/Down** browse results; **PageUp/PageDown** move ten entries at a time.
  **Ctrl+Home/End** jump to the first/last result.
- **Enter** selects the highlighted model, retaining an alias's configured
  settings. **Esc** or **Ctrl+C** closes the dialog without changing the model.
- Selection is a runtime override; `/model add` still persists a new alias.

The interface keeps a one-character-cell margin on the left, right, and bottom
edges. The top margin row normally stays empty, but animated artwork in the
header's reserved right-hand column may paint into it while a run is active;
all other content stays below it. Terminal layout uses cells rather than
pixels; its physical size follows your terminal font.

### MCP, theme, and session pickers

`/mcp`, `/theme`, and `/sessions` use the same search box, fuzzy matching, browsing keys, and
paste handling as the model picker. In the MCP dialog, each configured server has
an `[on ]` or `[off]` marker. **Enter toggles** the selected server immediately,
leaving the dialog open so you can change several servers. **Esc/Ctrl+C closes**
the dialog; completed toggles remain in effect. These markers show enablement,
not connection health. Enabled servers connect lazily when needed.

In the theme dialog, browse to preview, **Enter applies**, and **Esc/Ctrl+C cancels**
the preview. Neither picker sends requests to a model. Approvals take keyboard
priority if they arrive while a picker is open. To cancel a running generation,
close the picker first, then press Ctrl+C.

Tool and MCP switches can change during a run. They are checked again immediately
before execution, including after an approval or plugin hook. Disabling a tool
does not undo an already-running invocation; Ctrl+C cancels that run. Runtime
overrides are not written back to configuration. Config reloads and agent/model
switches, persistent additions, exports, and session resets require an idle run.

### Activity accordions

Tool, subagent, and workflow-step activity render as one-line summaries,
**collapsed by default**. A collapsed row shows `[+]`, its status (`[ok]`,
`[error]`), and a `(+N)` count of hidden lines; errors remain visible while
collapsed. Expanding a row (`[-]`) reveals its detail, including nested child
activities — a child renders only while every ancestor above it is expanded, so
output owned by a collapsed parent stays hidden.

Keyboard: **F6** moves focus between the composer and the activity list.
While the activity list is focused, **Up/Down** select, **Left/Right** collapse/
expand, **Enter** or **Space** toggles, and **Esc** returns focus to the input.

Mouse: capture is enabled at startup. A left click on a visible summary row
toggles it and moves focus there; the wheel scrolls the transcript, an open
overlay, or an open picker. Clicks are ignored while an approval, help,
workflow-complete overlay, or picker owns the input.

Dragging selects text in the chat log, the input, or an open popup; the
selection stays inside the pane it started in and copies to the clipboard
(OSC 52) on release. Line breaks between logical lines are preserved;
soft-wrapped rows join. A chat-log selection stays on the same text while new
output streams in or you scroll, but only the part currently on screen is
copied. Any key press or terminal resize clears the selection.

`/mouse off` disables capture for this session so the terminal's **native text
selection** works again; `/mouse on` or `/mouse toggle` re-enables it. The
setting is session-only, never persisted, and survives `/clear`, `/new`, and
`/reload`.

Resuming a session replays every recorded activity collapsed, regardless of how
it was expanded when the run was interrupted. Sessions recorded before activity
records existed have no on-disk activity trail; the transcript synthesizes
collapsed tool/subagent summaries in place from the message history so old
sessions remain readable.

Long output is truncated for **display only**: a streaming entry shows its most
recent 8 KiB, and a completed entry shows at most 128 KiB or 4,000 lines with a
`[display truncated: ...]` marker that names the true size and points at
`/export`. The session log always keeps the full text, and `/export` writes it.

### Incomplete responses

A stream that ends without its protocol completion event — cancellation, header
or idle timeout, network error, or a malformed final chunk — is persisted as an
incomplete assistant message. The transcript shows the partial text followed by
`[incomplete response: <reason>]`, and `/export` includes the same marker. The
partial text is **not** re-entered into the model request history on resume or
continuation, so a truncated turn is never replayed as if it were complete. No
usage or spend is recorded for an incomplete stream, though the provider may
still have charged for the tokens it generated.

## Tools

The default built-ins are:

| Name | Behavior |
|---|---|
| `web_fetch` | HTTP(S), redirects, bounded download, readable HTML or text |
| `web_search` | Bounded public web search returning titles, URLs, and snippets |
| `gh` | Authenticated GitHub CLI commands; fails if `gh` is missing or unauthenticated |
| `read_file` | Read UTF-8 within the configured workspace |
| `glob` | Match files and directories in the workspace by glob pattern; read-only |
| `grep` | Literal substring search of workspace file contents; read-only |
| `write_file` | Write UTF-8 within the workspace, /tmp, or /dev; parent directory must exist |
| `shell` | Execute a program and argv, without an implicit shell |
| `delegate` | Run a configured subagent and return its result |
| `delegate_parallel` | Run independent tasks concurrently, with ordered results |
| `load_skill` | Load an installed skill's instructions |

The built-in `read_file` accepts optional 1-based `offset` and `limit` values (both
at least 1) to return a line range; ranged results include `start_line`, `end_line`,
and `total_lines`. Omitting both returns the whole file as before, and an offset
past end-of-file returns empty content.

The built-in `glob` lists files and directories whose workspace-relative path
matches a glob pattern: `*` matches within one path segment, `?` matches one
character, and a `**` segment matches any depth (a pattern with no `/` matches the
file name at any depth). Matches come back sorted with their type, size, and
modification time. The built-in `grep` searches file contents for a literal
substring — not a regular expression — and returns matching lines with the file,
line, and column; optional `glob` filters file names and `ignore_case` matches
case-insensitively. Both are read-only, need no approval, are bounded by `limit`
(default 200, maximum 1000), stay inside the workspace, and skip symlinks;
`grep` also skips files larger than 2 MB and files that are not UTF-8.

Both skip `.git` and honor the workspace-root `.gitignore`, so build output such
as `target/` is never scanned (nested `.gitignore` files are not read, and an
ignored directory named explicitly as `path` is still searched). Both report
`truncated` when the match limit, the output byte cap,
or the 200,000-entry walk cap cut the result short, and add `walk_truncated`
(the walk itself was cut) plus, for `grep`, `skipped_files` (files over 2 MB or
not UTF-8). `grep`'s `column` is a one-based byte offset into the returned line,
and its `path` must resolve inside the workspace, so the read tools' `/tmp` and
home exemptions do not apply to it. Because registration follows the `builtins`
list, a configuration that pins an explicit `builtins` array must add `glob` and
`grep` itself; a custom tool named `glob` or `grep` is a reserved-name error.

`builtins` selects which are registered. `disabled_tools` supplies initial disabled
states. `approval_tools` forces approval for named tools, including built-ins and
individual namespaced MCP tools. `require_for_destructive_tools` defaults to true
and covers custom tools marked `destructive`; built-in `write_file` does not prompt
by default for `can_edit` agents — list it in `approval_tools` to force a prompt.

### Unified bash policy

The unified bash policy applies to `shell`, `gh`, and command tools. Rules use a
normalized invocation subject (lowercase program and arguments, joined by spaces);
`*` and `?` globs are anchored to the whole subject. The shipped order is a
catch-all `"*": "allow"`, specific `ask` rules, then policy `deny` rules. Last
match wins, so deny rules belong last. `blocked_commands` (including commands
such as `dd`, `kill`, `terraform`, and `kubectl`) and `blocked_patterns`
(including recursive-delete, Docker-prune, download-to-shell, and destructive
Terraform/Kubernetes/Helm forms) are separate hard-deny tiers that no rule or
approval can override.

The ask rules cover risky actions rather than ordinary commands: destructive or
executing `find` actions; Git pushes and history-rewriting operations; other VCS;
package/registry installs and publishes; `rmdir`, `chmod`, and `chown`; service
managers and schedulers; OS installers; containers/cloud CLIs; privilege
escalation; and network clients. A final deny tier blocks Git output/diff-exec
flags, and a trailing approval tier gates force-push forms (`--force` and `-f`),
so a forced push prompts instead of running. See the embedded
[`examples/bash-permissions.json`](examples/bash-permissions.json) for the exact
rules.

The catch-all is not a blanket bypass. **Read-only agents** (`can_edit: false`)
ignore it entirely: the strict command classifier runs, safe local reads may run,
and other shell commands are denied. The built-in `gh` tool likewise ignores the
catch-all and retains its read-only-arguments classifier (reads run; writes
prompt editors and are denied for read-only agents); shell-invoked `gh` has the
same read/write behavior for normalized paths. A non-normalized path such as
`./gh` prompts editable agents and is denied for read-only agents.

The cloud CLIs `aws`/`awscli` and `gws` (Google Workspace CLI) get the same
read-only-args treatment that lets `gh pr view` run: where the unified table
consults the read-only args classifier, `aws s3 ls`, `awscli iam list-users`,
and `gws drive files list` run without approval for edit-capable agents and
are permitted for read-only agents, while `gws drive files create` and every
non-read aws operation prompt editors and are denied for read-only agents.
Credential-returning forms stay gated in particular: `aws eks get-token` is
explicitly classified as not read-only (it prints a cluster auth token), so it
prompts or is denied. Only a normalized executable path qualifies
(`/usr/bin/gws`), so a shadowed binary such as `./target/debug/gws` does not
claim the whitelist. These CLIs are also on the network/credential exclusion
list, so the read-only args classifier decides only where the unified table
consults it — not everything these CLIs do runs.

A specific `ask` rule prompts editable agents and denies read-only agents.
Outside-workspace path approvals, `approval_tools`, custom-tool HITL, and
workflow gates remain independent.

For edit-capable agents, catch-all-allowed invocations still pass code-level
gates. They prompt for `rm` with recursive, glob, absolute, `.git`, `.`/`..`, or
post-`cd` operands (plain relative file deletion is allowed; recursive-delete
patterns remain hard-blocked), wrappers/launchers, inline interpreter or shell
code, Deno/Bun eval/exec and remote specifiers, executing `sed`, `awk`,
side-effecting `find`, `fd` execution flags, `rg` preprocessor hooks, package
managers, Go code-running/build hooks, and unknown Git global options. Inline
`python`/`python3` code (`-c`, including the attached `-uc`/`-Bc`/`-Ic`
spellings) is the exception among inline interpreter forms: it auto-runs for
edit-capable agents, because such an agent can already run a Python script
file, and it stays denied for read-only agents. Other
editor commands—including `mv`, `cp`, `mkdir`, `tar`, `make`, Cargo
build/test/run, scripts, Git status/log/commit, non-executing `sed`/`awk`,
and plain `rm`—run without a prompt. This is an intentional posture: editors
can already execute workspace code through `write_file` plus a build/test
command.

Non-executing `awk` runs for both agent types: a permitted read for read-only
agents and an auto-run for edit-capable ones. A program that can run a command
(`system(...)`, a pipe to a command, `|&`) or an invocation that cannot be
inspected (`-f program.awk`, `--source`) prompts editors and is denied for
read-only agents, and redirected output (`print $1 > "out"`) is a write
editors may do but read-only agents may not. An explicit operator `awk*` rule
is honored as written; the auto-run upgrade applies only to a missing rule or
the catch-all `*` ask.

Parsed `bash -c` scripts are judged segment-by-segment, with `cd`-chain working
directory tracking, as before the catch-all change. Unparseable scripts are
pre-scanned for hard-blocked commands/patterns and then pass through the whole-
invocation gates; for example, `bash -ic '…'` prompts. Read-only agents remain
strict for scripts too. The read-only classifier now recognizes additional Git
plumbing queries; its abbreviation-proof flag gate rejects ambiguous Git flags,
and `head`/`tail` accept numeric shorthand and attached values. Read-only
`git log -c`, `--no-ext-diff`, and `--no-textconv` are now denied (the older
explicit allows ran them).

Customization is supported: operators may add specific `allow`, `ask`, or
`deny` rules. Keep the catch-all first and all deny rules last because matching
is last-rule-wins. The shipped catch-all does not defeat the hard-block tiers
or the catch-all's code-level gates. The classifier is not a sandbox; the
subprocess environment is scrubbed, outside-workspace paths retain their
approval gate, and hard blocks remain enforced. See `CONFIGURATION.md` for
the complete schema and customization details.

For command-family approvals, press `y` to approve once, `p` to approve the same
command family for the rest of the current session, `n` to reject, or `a` to
abort. Session grants are shared with subagents, stay in memory, and are cleared
by `/clear` and `/new`; they do not bypass policy denies, hard blocks, or
independent approval gates. A standing `allow_outside_workspace` grant suppresses
only the outside-path approval reason. The `gh` tool checks `gh auth status`
before execution and fails clearly when the CLI is missing or unauthenticated.

The `shell` input's `command` must be one executable name; put flags in `args`.
A spaced program path is accepted if it contains `/` and names an existing file
(absolute, or relative to the workspace, which is the shell's working directory).
The bare-name-exists exception also accepts a whitespace-containing command if a
file with that exact name exists in the workspace; it remains subject to
downstream classifier approval or denial (and PATH execution of a literal spaced
name normally fails with ENOENT). Other invalid multi-word commands fail fast
with a schema-steering error, before any approval prompt.

The unified bash policy is enforced at execution time on shell, `gh`, and
command-tool calls; approval cannot bypass hard blocks or policy denies. The
`shell` tool stays available only within each agent's scope—a child still needs
`shell` in its explicit `tools` list—and the shared command rules apply to every
agent that has it. The destructive-custom-tool and HITL-MCP approval gates are
independent.

For command-family approvals, press `y` to approve once, `p` to approve the same
command family for the rest of the current session, `n` to reject, or `a` to
abort. Session grants are shared with subagents, stay in memory, and are cleared
by `/clear` and `/new`. Outside-workspace approvals, explicit `approval_tools`,
custom-tool HITL, and workflow gates remain independent and do not accept a
persistent command grant. A standing `allow_outside_workspace` grant suppresses
only the outside-path approval reason. Approving an outside call grants that
single call; it does not widen the agent's standing setting. The `gh` tool checks
`gh auth status` before execution and fails clearly when the CLI is missing or unauthenticated.

Tools from an agent/mode/workflow scope are intersected with global/runtime
availability. A child's `tools`, `mcp_servers`, `can_edit`, and
`allow_outside_workspace` come only from the child's own agent entry and are never
narrowed against the parent. Arguments are validated before approval or
execution. A rejected or failed tool produces a tool result
that the model can handle. Abort cancels the run.

### Custom commands

```json
{
  "type": "command",
  "description": "Run project tests",
  "command": "cargo",
  "args": ["test", "--locked"],
  "cwd": ".",
  "env": { "SERVICE_TOKEN": "${SERVICE_TOKEN}" },
  "input_schema": { "type": "object", "properties": {}, "additionalProperties": false },
  "enabled": true,
  "hitl": true,
  "destructive": false,
  "timeout_seconds": 120,
  "max_output_bytes": 100000
}
```

Place this object under a name in `tools`. `args` accepts `{{argument_name}}`
substitutions; each resulting string remains one argv element. There is no shell
expansion. A user can explicitly configure a shell executable or invoke one
through the approved `shell` tool. stdout/stderr are capped independently; exit
code and truncation are returned. Unix process groups are killed on
cancellation/timeout, so cancelled runs leave no surviving process tree.

### Network isolation for subprocesses

Model-invoked `shell` commands have host network access by default, so common
CLI tasks such as `cargo test`, `gh`, and `npm` work without extra
configuration. Set top-level `shell_network_access: false` to opt out: every
shell command then runs inside the platform network-denial sandbox. Configured
command tools and hooks also have host network access by default; set
`network_access: false` on the tool or hook to run that process in the sandbox.
Stdio MCP servers are the exception: network-denied by default, they opt in
with `network_access: true`. On Linux, diet_soda uses an unprivileged user
namespace and a separate network namespace (`unshare`); on macOS, it uses the
system `sandbox-exec` network profile. If the required sandbox cannot be
started, the requested program is not run. Network-denied mode does not provide
a filesystem sandbox.

Network access controls:

- The built-in shell has host network access by default; set top-level
  `shell_network_access: false` to opt out into the sandbox.
- Configured command tools and hooks have host network access by default; set
  `network_access: false` on the tool or hook to opt that process out.
- Set `network_access: true` on a stdio MCP server to grant it host-network
  access; stdio MCP servers are network-denied by default.
- The `gh` builtin is explicitly network-enabled because network access is its
  purpose; it remains subject to the existing command approval rules.

A `network_access: true` grant is unrestricted egress, not a per-host allowlist.
Keep it off for untrusted scripts. HTTP endpoints used directly by the app are
separately constrained: web/custom HTTP destinations are validated and pinned;
provider and HTTP-MCP endpoints are taken from configuration, pinned to validated
addresses, and reject private addresses unless their own `allow_private_networks`
setting is explicitly enabled. Proxies are bypassed for these guarded clients.

Example configuration (`shell_network_access` and command-tool network access
are on by default; set `false` to opt out). Stdio MCP servers are
network-denied by default and opt in with `network_access: true`:

```json
{
  "shell_network_access": true,
  "tools": [
    {"name":"download_deps","type":"command","network_access":true,
     "description":"Install dependencies", "command":"cargo", "args":["fetch"]}
  ],
  "mcp_servers": {
    "local_service": {"transport":"stdio", "command":"python3",
      "args":["server.py"], "network_access":false}
  }
}
```

Local providers (for example, a model server at `127.0.0.1`) and local HTTP MCP
servers require `allow_private_networks: true` on that provider/server definition.
This is an explicit trust grant for that configured endpoint; it does not relax
web-fetch/custom-HTTP destination checks globally.

### Subprocess environment isolation

Subprocesses **never inherit the harness's ambient environment**. Every child is
rebuilt from an explicit platform baseline plus an optional ambient allowlist
plus the per-call overlay, and `PWD` is pinned to the requested working
directory:

- **Baseline (Unix):** `PATH`, `HOME`, `USER`, `LOGNAME`, `LANG`, `LC_ALL`,
  `LC_CTYPE`, `LC_MESSAGES`, `LC_NUMERIC`, `LC_TIME`, `TERM`, `TMPDIR`,
  `XDG_CONFIG_HOME`.
- **`gh`** additionally forwards `GH_TOKEN`, `GITHUB_TOKEN`,
  `GH_ENTERPRISE_TOKEN`, and `GH_HOST`, because the CLI authenticates from them.
- The built-in `shell` tool has **no ambient opt-in and no overlay**: provider
  keys and unrelated user variables cannot leak into model-driven commands.
- Custom commands, plugin hooks, and MCP stdio servers receive their configured
  `env` entries as an overlay; `${VARIABLE}` references inside them are resolved
  against the harness environment at execution time and fail clearly when a
  variable is unset.

Migration consequence: tooling that relied on ambient variables — `SSH_AUTH_SOCK`
for agent forwarding, `HTTP_PROXY`/`HTTPS_PROXY`, cloud CLI credentials such as
`AWS_PROFILE` — no longer reaches model-driven subprocesses. Pass what a tool
needs through its configured `env` map instead. The harness process itself still
reads provider keys and `${VARIABLE}` references from its own environment; only
what subprocesses inherit changed.

External commands still have the user's filesystem and process permissions; the
network sandbox described below does not sandbox file access or other OS capabilities.

### Custom HTTP

Use `type: "http"`, `method`, `url`, and optional `headers`, `query`,
`body_template`, `text_body`, and `response_pointer` (RFC 6901 JSON Pointer).
See the `create_issue` example. JSON bodies and text bodies are mutually exclusive.

- URL argument substitutions are percent-encoded.
- Query values are encoded by the HTTP client.
- JSON fields exactly equal to `{{name}}` preserve the input's JSON type.
- Other string substitutions remain strings; there is no expression evaluation.
- Non-success status codes return errors. Custom HTTP redirects are not followed.
- Truncated responses cannot be used with JSON response extraction.

Like `web_fetch`, custom HTTP pins each connection to the addresses the target
host validated to, disables environment/system proxies, and denies
private/loopback destinations by default. Set `"allow_private_networks": true` on
the individual HTTP tool to reach local services; the always-blocked ranges
described under [Website reading](#website-reading) stay blocked regardless.

Defaults: enabled, HITL, and destructive are true; timeout 600 seconds; output cap
100 MB (safety limit; explicit `max_output_bytes` values are still honored). Set both `hitl: false` and `destructive: false` for an automatically executed
read-only custom tool under the default policy.

### Website reading

`web_fetch` uses a 30-second per-hop timeout, at most five redirects, a 100 MB
download safety cap, and a 100 MB extracted-text safety cap. It excludes scripts/navigation and
prefers main or article content. It does not execute JavaScript or perform
browser automation. Use an MCP browser for JavaScript-heavy sites.

Every hop — the initial URL and each redirect — resolves in DNS, has every
returned address classified, and dials through a client pinned to exactly those
addresses, closing the DNS-rebinding window between lookup and connect. Proxies
from `http_proxy` and friends are disabled for these clients. Destinations that
resolve to loopback, private (RFC 1918), carrier-grade NAT, or IPv6
unique-local ranges are denied unless
`"web_fetch": { "allow_private_networks": true }` is set in the configuration —
required for local dev servers and fixtures. The following are **always
rejected**, even with the opt-in, because they are common SSRF payloads: IPv4
link-local `169.254.0.0/16` (AWS IMDS, mDNS), unspecified, broadcast, and
`0.0.0.0/8` addresses, multicast ranges, IPv6 link-local `fe80::/10`, and IPv6
multicast. Transition encodings are always rejected too: IPv4-mapped IPv6
(`::ffff:0:0/96`) whose embedded IPv4 falls in any blocked range, and the
transition ranges wholesale — NAT64 `64:ff9b::/96` and `64:ff9b:1::/48`, 6to4
`2002::/16`, Teredo `2001:0::/32`, deprecated IPv4-compatible `::/96`, and
deprecated site-local `fec0::/10` — whatever they encode.

`web_search` queries DuckDuckGo's HTML endpoint and parses the returned markup
into titles, URLs, and snippets (at most ten results). The request uses a 20-second
timeout, no proxy, and no redirects, and the response is capped at 1 MB. If the
endpoint's markup changes so results can no longer be parsed, the tool fails with
an explicit error rather than returning guesses. DuckDuckGo may intermittently
return an HTTP 202 challenge/rate-limit page with no results; that error now includes
the HTTP status for diagnosis. The endpoint and User-Agent are unchanged.

## MCP

Servers live in `mcp_servers`; the map key is the server's name. Each has a unique
`uuid`, `enabled`, `hitl`, and `timeout_seconds`, plus an optional `read_only`
field (see Read-only tool classification below).
`hitl` defaults to `false`: an MCP server's calls run without an approval prompt
unless the server sets `hitl: true` or the tool is named in `approval_tools`.

```json
{
  "transport": "stdio",
  "uuid": "00fd9d42-c49b-4b86-b99a-040df78d730e",
  "command": "python3",
  "args": ["examples/mcp_echo.py"],
  "env": {},
  "enabled": true,
  "hitl": false
}
```

### Read-only tool classification

Every MCP tool is classified read-only or edit-capable, and that classification
— not the server's `hitl` flag — decides whether agents with `can_edit: false`
are offered it: they get only read-only-classified tools, while edit-capable
agents get them all.

```json
{
  "transport": "stdio",
  "command": "python3",
  "args": ["examples/mcp_echo.py"],
  "read_only": false
}
```

Set `read_only: false` for a server whose tool annotations you do not trust, or
`read_only: true` to declare an unannotated server read-only; omit it to
auto-detect. Without the override, classification uses the tool's own MCP
annotations first — `destructiveHint: true` means edit-capable and is checked
before `readOnlyHint: true`, which means read-only — then the tool name: a
mutating verb anywhere in the name (`create`, `delete`, `update`, ...) is
edit-capable, while a name whose first word is a read verb (`get`, `list`,
`search`, ...) is read-only. Anything not positively identified as read-only is
edit-capable; the heuristic fails closed. Server annotations are self-reported
and unverified, which is why the override exists. `/tools` also lists connected
MCP tools annotated with their classification and on/off state.

Streamable HTTP uses `transport: "http"`, `url`, and optional `headers` with
environment references. JSON and SSE POST responses and session IDs are supported.
Negotiated protocol versions: `2024-11-05`, `2025-03-26`, and `2025-06-18`.
The client exposes **tools**; MCP resources, prompts, sampling, elicitation, OAuth,
and the older separate-endpoint SSE transport are not implemented.

Servers connect lazily when their tools are needed. A failed connect is
negative-cached for five seconds so concurrent callers share one error instead of
racing to respawn a broken server; the next call after the cache expires retries.
A failed server is reported and omitted from that request. For stdio servers, the
last 8 KiB of the server's stderr is captured and attached to error messages, so
a crashing server explains itself. Tool names normally look like `mcp_demo__echo`;
long or identifier-incompatible names get a deterministic fallback,
`mcp_<server>_<16-hex-hash>`: the server component is sanitized and truncated to
fit the 64-byte tool-name limit, and the FNV-1a hash covers the server and
original tool names, so the name is stable across `tools/list` ordering and
pagination. Names are shown in tool
activity and can be toggled with `/tools <name> off`. `/mcp demo on` enables the
demo in the example config. Disabled servers cannot be enabled merely by an
agent/workflow reference. Cancelled or broken calls discard their connection.
Local server process groups are shut down on Unix;
remote sessions receive a best-effort DELETE. The next use reconnects.

MCP exposure is governed by `mcp_servers` and the agent's `mcp_servers` UUID
list, **independently of the `builtins`/`tools` lists**: an allowed server's
tools are advertised even when the agent constrains its builtin/custom toolkit.
Agent scope, runtime enablement, and `can_edit` still apply — and a child's
`mcp_servers` list is its own and is not narrowed by its parent. An agent with
`can_edit: false` is offered only tools classified read-only; edit-capable
tools are withheld and the status line reports it: `MCP <server>: hidden from
this read-only agent (edit-capable): <tool>, <tool>`. `hitl` now defaults to
`false`, so MCP calls run without an approval prompt unless a server sets
`hitl: true` or the tool is listed in `approval_tools`; when `hitl` is `true`
it forces an approval prompt for every call to that server's tools, including
read-only-classified ones, for any agent that can reach them.

## Agents and subagents

Agents can set `model`, `system_prompt`, `prompt`, `tools`, `mcp_servers` (UUIDs),
`skills`, `max_turns`, `timeout_seconds`, `hidden`, and `can_edit`.

Prompt assembly is global system prompt → agent system prompt → agent prompt →
selected skills and available skill/subagent descriptions. Agent prompts supplement
the global instructions. Agents with `hidden: true` are excluded from both the Tab
cycle and `/agent` picker, but remain available to workflows and delegation and
can be selected explicitly with `/agent name`. Modes are deprecated; use agents
and workflows.

The `delegate` tool takes `{ "agent": "name", "prompt": "task" }`.
Subagents are ordinary entries in the same `agents` object—there is no separate
subagent schema. Each child receives a fresh conversation, its configured prompt, and the supplied
task. Parent history is not copied. Child messages are logged under a separate
context, and child spend contributes to the same session. The parent receives
the child's final result. Default subagent permissions, when omitted, are
`web_fetch`, `read_file`, `glob`, `grep`, `load_skill`, and no MCPs, taken from the
child's own
entry — never intersected with the parent's permissions. Explicitly list broader
permissions on the child when needed — an explicit list may include `shell`,
subject to the normal approval policy. A child's `tools`, `mcp_servers`,
`can_edit`, and `allow_outside_workspace` come only from its own agent entry; only
the nesting depth limit, execution budget, and activity id are inherited from the
parent. Migration note: children no longer receive `shell` by default;
add `"shell"` to a child agent's explicit `tools` list if it needs it.

Agents can decide to run independent work concurrently using:

```json
{
  "tasks": [
    { "agent": "researcher", "prompt": "Investigate the API options." },
    { "agent": "reviewer", "prompt": "Review the supplied design." }
  ]
}
```

That is the input to `delegate_parallel`. Multiple consecutive `delegate` calls in
one model response also run concurrently. Other tools retain their original
execution order. The parent receives results in task/call order even if children
finish out of order, and one child's failure is returned individually.

`max_parallel_subagents` defaults to 4 (range 1–32). It bounds each dispatch batch
and active child model requests/tool executions across the entire session. A parent
waiting for its children holds no slot, so nested delegation works even with a
limit of one. Independent tasks fill free slots as they finish. Approvals are
serialized, and cancellation propagates through the child tree. Calls to a shared
MCP connection are serialized to preserve JSON-RPC state.

Add `delegate`/`delegate_parallel` to an agent's `tools` allowlist when it should be
able to dispatch children; the default `make` agent has both, as do `elephant`,
`reviewer`, and `debug`. Because children are never narrowed by their parent,
a read-only agent that has `delegate` can still cause writes by delegating to an
editing agent, so remove `delegate`/`delegate_parallel` from agents that must never
write.

Every agent and subagent gets a 1000-turn model budget by default, hard-capped at
1000 (`MAX_MODEL_TURNS`); an agent's `max_turns` setting is honored at every level
and may lower the budget (higher values are clamped). This is a behavior change for
top-level runs: they were previously unlimited and ignored `max_turns`, so an agent
that sets `max_turns` now stops at its configured count in workflows and
Tab-selected runs too. The legacy global
`max_turns` setting (default 1000) remains accepted but does not limit agents.
`max_subagent_depth` defaults to 50 (hard cap 100; a ceiling, not a recommended
value, since deep or wide delegation trees multiply cost). Agent runs default to
a 2-hour execution deadline (`timeout_seconds`), covering model turns and tool
execution. The
deadline **freezes while a tool approval waits** — including approvals inside
child agents, which also freeze every ancestor's deadline — so a run paused for a
human decision does not burn its budget. Workflow HITL gates run after a step's
conversation completes and each step starts a fresh budget, so gate wait time is
counted against no step. Provider and tool timeouts also apply. Context
compaction is not automatic.

## Workflows and HITL

A workflow is **a separate JSON file with exactly this schema**:

```json
{
  "title": "Research and write",
  "author": "you",
  "steps": [
    {
      "agent": "researcher",
      "model": "openrouter:openai/gpt-4.1-mini",
      "prompt": "Research {{input}} and cite sources.",
      "mcps": [],
      "hitl": true
    },
    {
      "model": "openrouter:openai/gpt-4.1-mini",
      "prompt": "Write a report from {{previous_result}}.",
      "mcps": [],
      "hitl": false
    }
  ]
}
```

An MCP reference is exactly `{ "name": "demo", "uuid": "...", "enabled": true }`.
Names and UUIDs must match configured servers. An empty `mcps` array grants no MCP
tools for that step. Built-in/custom tools follow the active agent and runtime scope.
The optional `agent` field selects a configured agent for that isolated step. If it
is omitted, the current selection is used. Prompts can also request configured
subagents via `delegate` or `delegate_parallel`.

`diet_soda --init` installs `workflows/elephants_and_goldfish.json`. It runs the
plan agent, plan review, plan finalization, elephant implementation coordination,
code review, and debugger stages. HITL steps pause after execution. When an
interactive run completes, the TUI offers a dialog to start a new workflow, repeat
the workflow, or exit workflow mode.

Modes are deprecated. Use named agents for reusable behavior and workflows for
multi-stage execution. Legacy mode settings are tolerated when loading older files,
but `--init` does not create them and Tab cycles non-hidden configured agents instead.

Each step receives workflow input, the previous accepted result, and its resolved
instructions. Templates: `{{input}}`, `{{previous_result}}`, `{{workflow_title}}`,
and one-based `{{step_index}}`. Unknown variables fail validation.

**HITL order:**

1. Execute the current step, including its complete tool loop.
2. Persist and present the output.
3. If `hitl` is true **and another step exists**, pause.
4. Continue (`y`), retry this step (`r`), discard this result and advance (`s`),
   or abort (`q`). Skipping preserves the previous accepted result.

There is **no final-step gate**. Tool approvals are independent and can occur inside
any step. Failed steps pause for retry, skip, or abort even when `hitl` is false.
Retry re-executes the step; previous external side effects are not rolled back.
Every attempt/result/error is persisted. Interrupted workflow runs can be inspected
in JSONL; automatic checkpoint continuation is not implemented.

```sh
cargo run --locked -- --config examples/config.json \
  --validate-workflow examples/workflows/research-report.json
cargo run --locked -- --config examples/config.json \
  --workflow examples/workflows/research-report.json --input 'Rust MCP clients'
```

## Skills

Skills are directories with `SKILL.md` and optional supporting files:

```markdown
---
name: summarize
description: Summarize material with citations.
---
Your skill instructions go here.
```

Install from a local directory, local `SKILL.md`, `.tar.gz`, an HTTPS raw Markdown
URL, or an HTTPS tarball:

```sh
diet_soda --install-skill ./my-skill
diet_soda --list-skills
```

Archives may contain one skill root or one top-level directory. Installation uses
a staging directory, refuses duplicate names, rejects archive links/path traversal,
and enforces download/unpacked size limits. Local directory symlinks are rejected.
HTTPS downloads use the same pinned, proxy-free transport as `web_fetch` and
resolve only to public addresses. Skill scripts are copied but never executed
automatically. Use explicitly allowed tools if a skill needs a script.

`skills.directories` adds search roots alongside `skills_dir`. `skills.enabled`
injects selected instructions at the next turn; agents may supply their own list.
Other discovered skills contribute only descriptions until the agent invokes
`load_skill`. Skills outside the workspace may be loaded via that tool, while
supporting files remain subject to file-tool workspace limits.

## Plugin hooks

Hooks are external programs configured in `hooks`. Supported events:

`session_start`, `before_model`, `after_model`, `before_tool`, `after_tool`,
`workflow_step`, and `shutdown`.

The harness writes one JSON object to stdin and closes it:

```json
{
  "version": 1,
  "event": "before_tool",
  "payload": { "context": "main", "tool": "web_fetch", "arguments": { "url": "https://example.com" } }
}
```

Exit zero with empty stdout or `{}` to continue. Return `{"deny":"reason"}` or a
nonzero exit to fail the hook. stdout must be a single JSON value, not debug logs.
Hook output is capped at 64 KB. `enabled`, `args`, `env`, and `timeout_seconds`
configure each hook. Executable/cwd semantics match custom commands.

Before hooks can prevent an action. After hooks observe an action that already
occurred; they cannot roll it back. An `after_tool` failure is returned alongside
the real tool result so the model knows the operation already ran. Hooks are
observers/gates in v0.1, not message-rewriting or native dynamic-library plugins.
Custom tools provide the mechanism for plugins to expose actions to agents.

## CLI and sessions

```sh
diet_soda --help
diet_soda --validate-config
diet_soda --list-workflows
diet_soda --list-skills
diet_soda --session <session-id>
diet_soda --agent researcher --model fast
diet_soda --prompt 'Explain this project' --agent reviewer
diet_soda --config examples/config.json --model reasoner --effort low --prompt 'Explain Rust ownership'
```

`--prompt` runs headlessly. A non-terminal stdout also selects headless execution
and requires a prompt or workflow. With an interactive stdin, approvals use single
keys. With non-interactive stdin, a required approval aborts the run; it is never
implicitly accepted. Configure autonomous tools/workflows explicitly for unattended
runs.

### Export and reset

`/export` writes to `exports_dir` (default `~/.config/diet_soda/exports`). The title and
filename use the current local timestamp, for example **`09:18:2026-16:05:02.txt`**
(`MM:DD:YYYY-HH:mm:ss`, 24-hour clock). Exports in the same second receive a numeric
suffix rather than overwriting a file. `/export ./reports` overrides the
directory relative to the workspace.

The readable transcript contains parent/child conversations, tool calls/results,
workflow/approval events, and spend. It is generated from the redacted event log,
so it carries the **full persisted text** of every message and tool result —
including incomplete-response markers — not the display-truncated version the TUI
shows. `/clear` and `/new` start a new session with a new ID and zero spend; they
preserve old JSONL files and exports, and keep the selected model/mode and
runtime settings.

### Persistence

Session events are timestamped JSONL envelopes with `type`, `context`, and `data`.
Main conversation, child contexts, model requests, token/cost usage, workflow steps,
and approvals are recorded. Complete messages are written instead of each streamed
token. A malformed interrupted final line is preserved and marked by a recovery
event; unexpected corruption elsewhere is an error. Outstanding tool calls receive
an interruption result on resume. Each event is serialized into one append write;
completed conversations and workflow steps, exports, and clean shutdown establish
fsync checkpoints. Legacy context-only `clear` events are still understood on resume.

New sessions record the canonical launch directory in the start event's `cwd` field;
this is additive and the event version remains 1. In the TUI, `/sessions` browses and
resumes sessions recorded from that directory using the shared picker. `/sessions all`
also includes sessions from other directories and sessions created before `cwd` was
recorded. The browser reads a bounded prefix of each file and never locks session files.

## Development and verification

One library + CLI package keeps compilation and navigation straightforward. Rust
2021 preserves the agreed Rust 1.84 MSRV; CI checks both that toolchain and current
stable. `unsafe_code = "deny"` is set crate-wide. Linux and macOS use Unix
process groups for subprocess cancellation and timeout. Cargo dependencies use
focused features, and
`.editorconfig`/rustfmt keep formatting consistent.

```sh
cargo fmt --check
cargo test --locked
cargo clippy --all-targets -- -D warnings
```

Tests use loopback HTTP fixtures and a local Python-standard-library MCP server.
They require no credentials and make no paid API calls. Provider tests cover wire
formats locally; live-provider compatibility still depends on endpoint capabilities.

### Publishing a GitHub Release

The [Binary Builds and Releases workflow](.github/workflows/release.yml) runs on
**every push to `main`**, including merge commits, squash/rebase merges, and direct
pushes. After all checks/builds pass, download the combined archive bundle from
**Actions > Binary Builds and Releases > the run > Artifacts**. Snapshot names
include the version and commit, such as `diet_soda-v0.1.0-main-abcdef123456`.
The bundle includes Linux and macOS native archives and `SHA256SUMS`, retained for 30 days.
Main-branch builds do **not** publish or overwrite a versioned GitHub Release.

The same workflow also runs when you push a `v*` tag.
It verifies that the tag matches `package.version` in `Cargo.toml`, runs formatting,
tests and Clippy, then builds optimized binaries on Linux and macOS runners using
Rust 1.84.1 and `Cargo.lock`. Each binary gets a CLI/configuration smoke test before
packaging. Once **all builds succeed**, it creates a GitHub Release with generated
notes, three archives, and `SHA256SUMS`.

To publish the first version:

1. Commit and push the workflow and all changes you want in the release. The tagged
   commit must contain `.github/workflows/release.yml` and its packaging script.
2. Confirm `Cargo.toml` has `version = "0.1.0"`. For subsequent versions, update
   `package.version`, run `cargo check` to refresh `Cargo.lock`, and commit both files.
3. Tag the release commit and push the tag:

   ```sh
   git tag -a v0.1.0 -m "Release v0.1.0"
   git push origin v0.1.0
   ```

4. Follow **Actions > Binary Builds and Releases**. When it succeeds, binaries appear on the
   repository's **Releases** page as, for example,
   `diet_soda-v0.1.0-aarch64-apple-darwin.tar.gz`.

Tags such as `v0.2.0-rc.1` must match the manifest version `0.2.0-rc.1` and create
a GitHub prerelease. Once the workflow is on the default branch, **Actions > Binary
Builds and Releases > Run workflow** also accepts an existing tag. Rerunning uploads to the same release
and replaces assets with matching names. Builds always use the tagged source commit.
The workflow uses GitHub's automatic `GITHUB_TOKEN`; no personal token or model API
keys are needed. Only the publishing job has `contents: write` permission.

The portable packaging helper is `.github/scripts/package_release.py` (Python 3.11+).
To build and package locally on an Apple Silicon Mac:

```sh
cargo build --release --locked --target aarch64-apple-darwin --bin diet_soda
python3 .github/scripts/package_release.py --tag v0.1.0 --target aarch64-apple-darwin
```

Artifacts go to the Git-ignored `target/dist/` directory. Use the matching native
target on another platform; the helper runs the binary before creating its archive.

### Performance choices

- One pooled provider HTTP client is shared across turns and children.
- Completed messages retain highlighted, wrapped render caches. Streaming changes
  invalidate only the changed entry; frames copy only visible lines.
- The TUI batches deltas, redraws only dirty state, and caps rendering at 25 FPS.
- Syntax grammars/palettes load once, lazily. Very long code lines use plain text.
- Session records use one append write rather than many serialization writes;
  fsync is amortized at explicit checkpoints.
- Parallel child work is bounded; completed jobs immediately release capacity.
- SSE parsing consumes a chunk before shifting its buffer, rather than shifting
  the remaining bytes for every line.

- OpenRouter requests send a session ID and, for Anthropic models, cache
  breakpoints, so multi-turn and tool-loop requests reuse the provider's prompt
  cache instead of reprocessing the whole prefix.

Tests verify cache reuse, true concurrent dispatch with a barrier (not timing
guesses), nested one-slot delegation, serialized approvals, and exact cost totals.
These are structural performance choices, not claims of benchmarked speedups.

### Code map

| Module | Responsibility |
|---|---|
| `config.rs`, `config/` | Settings, built-in themes, reasoning capabilities, atomic config edits |
| `model`, `template` | Normalized messages/events and single-pass substitution |
| `provider.rs`, `provider/` | Streaming adapters, SSE framing, reasoning continuation |
| `engine/mod.rs` | Conversation loop, shared limits, approvals, accounting |
| `engine/scope.rs`, `engine/dispatch.rs` | Prompts/permissions and tool/subagent dispatch |
| `engine/budget.rs` | Pause-aware execution deadlines that freeze during approvals |
| `tools`, `process` | Built-ins, shell classification, and isolated subprocess execution |
| `mcp` | MCP connections and tool discovery/calls |
| `workflow` | Strict workflow schema and post-step gates |
| `skills`, `hooks` | Extensibility |
| `session.rs`, `session/export.rs` | Append-only persistence, spend, text export |
| `session/list.rs` | Bounded read-only scan summarizing previous sessions for `/sessions` |
| `fsutil` | Owner-only (`0600`/`0700`) creation of new files and directories |
| `tui/mod.rs`, `tui/app.rs` | Terminal lifecycle/event loop and UI state |
| `tui/commands.rs`, `tui/input.rs` | Slash commands and UTF-8-safe editing |
| `tui/picker.rs` | Shared fuzzy search and navigation for model/MCP/agent/theme/session dialogs |
| `tui/render.rs` | Cached rendering, syntax highlighting, semantic colors |
| `main` | CLI and headless event consumer |

`Cargo.lock` is part of the project for reproducible builds. A transitive IDNA adapter
is pinned because newer ICU derives misreport compatibility with Rust 1.84.
