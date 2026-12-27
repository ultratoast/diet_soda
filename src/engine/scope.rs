//! Prompt composition and permission scoping for agents, modes, and children (children are scoped by their own config, not their parent's).
use super::{budget::Budget, Engine};
use crate::{
    config::{AgentConfig, Effort, ModelConfig},
    skills,
};
use anyhow::{bail, Context, Result};
use std::sync::Arc;

/// Shared default and hard cap for the per-conversation model-turn budget.
/// Every scope (top-level agent or subagent) gets
/// `agent.max_turns.unwrap_or(MAX_MODEL_TURNS).min(MAX_MODEL_TURNS)`: the
/// per-agent setting is honored at every level and can only lower the budget.
pub const MAX_MODEL_TURNS: usize = 1_000;

#[derive(Clone, Default)]
pub struct Selection {
    pub agent: Option<String>,
    pub agent_mode: Option<String>,
    pub model: Option<String>,
    pub effort: Option<Effort>,
}

#[derive(Clone)]
pub struct Scope {
    pub context: String,
    pub model: ModelConfig,
    pub system: String,
    pub tools: Option<Vec<String>>,
    pub mcps: Option<Vec<String>>,
    pub max_turns: Option<usize>,
    pub depth: usize,
    pub timeout_seconds: u64,
    pub can_edit: bool,
    pub allow_outside_workspace: bool,
    /// Optional id of the activity record that initiated this scope.
    /// Producers populate it when they emit a paired `Start` event; the
    /// engine then attaches it to approval events so the TUI can correlate
    /// prompts with their originating activity. `None` is the safe default
    /// for top-level callers and means "no current activity".
    pub activity_id: Option<String>,
    /// Optional pause-aware execution budget inherited by reference from the
    /// parent scope. `Engine::conversation` replaces this with a fresh budget
    /// for its own execution window, chained to the inherited one so pausing a
    /// descendant freezes its ancestors. `None` is the safe default for
    /// top-level scopes and non-conversation callers.
    pub budget: Option<Arc<Budget>>,
}

impl Engine {
    pub async fn scope(
        &self,
        selection: &Selection,
        context: &str,
        parent: Option<&Scope>,
    ) -> Result<Scope> {
        // Model rotation for delegated child runs. `scope` is also built to
        // merely resolve an agent for display (pickers, status-bar labels,
        // `/compact`, session-resume validation, workflow preflight,
        // `list_tools`), and those builds must not burn rotation slots. The
        // only caller that passes `Some(parent)` is
        // `Engine::delegate_with_lifecycle`, which always proceeds to a real
        // child conversation, so parented scopes are exactly the delegated
        // runs. Top-level runs rotate in `Engine::turn` instead, and an
        // explicit `Selection.model` (a user-selected model or a workflow
        // step's pinned `model`) skips rotation entirely. Workflow steps
        // WITHOUT a pinned model rotate through `Engine::run_selection`
        // before their unparented step scope is built, so this function
        // never advances the counter for them either.
        let mut selection = selection.clone();
        if parent.is_some() {
            if let Some(rotated) = self.rotation_model(&selection).await {
                selection.model = Some(rotated);
            }
        }
        let config = self.config.read().await.clone();
        let default_agent = config.default_agent_name();
        let agent_name = selection.agent.as_ref().or(default_agent.as_ref());
        let mut agent = match agent_name {
            Some(name) => config
                .agents
                .get(name)
                .with_context(|| format!("Unknown agent: {name}"))?
                .clone(),
            None => AgentConfig::default(),
        };
        let mut system = config.system_prompt.clone();
        append_prompt(
            &mut system,
            &format!(
                "Runtime context:\n- Working directory: {}\n- Configuration directory: {}\n- Read and manipulate project files with workspace-scoped file tools immediately; do not guess paths or substitute another filesystem root.",
                config.workspace.display(),
                config.config_dir.display()
            ),
        );
        for prompt in [&agent.system_prompt, &agent.prompt].into_iter().flatten() {
            append_prompt(&mut system, prompt);
        }
        if let Some(mode) = &selection.agent_mode {
            let mode = agent
                .modes
                .get(mode)
                .with_context(|| format!("Unknown agent mode: {mode}"))?
                .clone();
            if let Some(prompt) = mode.prompt {
                append_prompt(&mut system, &prompt);
            }
            if let Some(model) = mode.model {
                agent.model = Some(model);
            }
            agent.tools = intersect(agent.tools, mode.tools);
            agent.mcp_servers = intersect(agent.mcp_servers, mode.mcp_servers);
        }
        let mut model = selection
            .model
            .as_ref()
            .or(agent.model.as_ref())
            .map(|m| config.resolve_model(m))
            .transpose()?
            .unwrap_or(config.model.clone());
        if let Some(effort) = selection.effort {
            model.set_effort(effort)?;
        }
        let enabled = agent.skills.as_ref().unwrap_or(&config.skills.enabled);
        system.push_str(&skills::instructions(&config, enabled)?);
        if !config.agents.is_empty() {
            append_prompt(&mut system,&format!("Available subagents: {}. Delegate at your discretion. Use delegate_parallel for independent tasks, or issue multiple delegate calls in one response. Each child gets only its task and its configured agent prompt.",config.agents.keys().cloned().collect::<Vec<_>>().join(", ")));
        }
        let mut scope = Scope {
            context: context.into(),
            model,
            system,
            tools: agent.tools,
            mcps: agent.mcp_servers,
            max_turns: Some(
                agent
                    .max_turns
                    .unwrap_or(MAX_MODEL_TURNS)
                    .min(MAX_MODEL_TURNS),
            ),
            depth: 0,
            timeout_seconds: agent.timeout_seconds.unwrap_or(7200),
            can_edit: agent.can_edit,
            allow_outside_workspace: agent.allow_outside_workspace,
            // Inherit the parent's activity id by reference: a child scope
            // executes under the same lifecycle bucket, so approval events
            // it emits correlate with the originating activity. Top-level
            // scopes leave this `None`. The field is orthogonal to
            // permission narrowing, so `intersect` does not touch it.
            activity_id: parent.and_then(|p| p.activity_id.clone()),
            // Inherit the parent's execution budget by reference, mirroring
            // `activity_id`: a child conversation chains its own budget to the
            // parent's so pausing it freezes the ancestor deadline. Top-level
            // scopes leave this `None` and `Engine::conversation` installs the
            // root budget. The field is orthogonal to permission narrowing,
            // so `intersect` does not touch it.
            budget: parent.and_then(|p| p.budget.clone()),
        };
        if let Some(parent) = parent {
            scope.depth = parent.depth + 1;
            if scope.depth > config.max_subagent_depth {
                bail!("Subagent depth limit reached");
            }
            let default_tools = vec![
                "web_fetch".into(),
                "read_file".into(),
                "glob".into(),
                "grep".into(),
                "load_skill".into(),
            ];
            scope.tools = Some(scope.tools.unwrap_or(default_tools));
            scope.mcps = Some(scope.mcps.unwrap_or_default());
            // Children run in their own scope: tools, MCPs, can_edit and allow_outside_workspace come only from the child's agent config and are never narrowed by the parent. Depth, budget and activity id are still inherited.
        }
        Ok(scope)
    }

    /// Resolve the selection an actual run executes with: when the caller did
    /// not explicitly choose a model and the effective agent configures a
    /// non-empty `models` rotation, inject the next rotated model into
    /// `Selection.model`. `Engine::turn` routes every top-level run through
    /// this before building its scope, and a workflow step without a pinned
    /// `model` routes through it before its step scope is built, so such
    /// steps rotate exactly like top-level runs. Resolution-only scope builds
    /// (display, workflow preflight) must never call it: advancing the
    /// counter there would burn rotation slots without running anything.
    pub async fn run_selection(&self, selection: &Selection) -> Selection {
        let mut selection = selection.clone();
        if let Some(rotated) = self.rotation_model(&selection).await {
            selection.model = Some(rotated);
        }
        selection
    }

    /// Pick the effective agent's next rotation model and advance its
    /// per-Engine counter, or return `None` without advancing when rotation
    /// does not apply: the caller already chose `Selection.model`, no agent
    /// resolves (neither `Selection.agent` nor a configured default), or the
    /// agent's `models` list is empty.
    ///
    /// The read-and-advance happens inside one `std::sync::Mutex` critical
    /// section that contains no await, so it is atomic with respect to
    /// concurrent runs: two children started at once (e.g. by
    /// `delegate_parallel`) can never observe the same count. The counter is
    /// keyed by agent name and shared by every `Engine` clone (all `Arc`),
    /// so delegated children advance the same sequence as their parent; each
    /// `Engine::new` starts fresh at option 1.
    async fn rotation_model(&self, selection: &Selection) -> Option<String> {
        if selection.model.is_some() {
            return None;
        }
        let (agent_name, models) = {
            let config = self.config.read().await;
            let agent_name = selection
                .agent
                .clone()
                .or_else(|| config.default_agent_name())?;
            let models = config.agents.get(&agent_name)?.models.clone();
            if models.is_empty() {
                return None;
            }
            (agent_name, models)
        };
        let mut counters = self
            .rotation
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let count = counters.entry(agent_name).or_insert(0);
        let model = models[*count % models.len()].clone();
        *count += 1;
        Some(model)
    }
}

fn append_prompt(system: &mut String, prompt: &str) {
    system.push_str("\n\n");
    system.push_str(prompt);
}

/// An omitted restriction inherits its counterpart; two lists always intersect.
pub fn intersect(a: Option<Vec<String>>, b: Option<Vec<String>>) -> Option<Vec<String>> {
    match (a, b) {
        (Some(a), Some(b)) => Some(a.into_iter().filter(|x| b.contains(x)).collect()),
        (a, None) => a,
        (None, b) => b,
    }
}
