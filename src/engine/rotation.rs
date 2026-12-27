//! Tests for per-agent model rotation (the `AgentConfig.models` list).
//!
//! Rotation is injected at run start: `Engine::turn` routes top-level runs
//! through `Engine::run_selection`, and delegated children rotate inside
//! `Engine::scope`, where a `Some(parent)` scope marks a real run. These
//! tests exercise those two entry points at scope-resolution level — the
//! model asserted here is `Scope.model`, the exact value the engine sends
//! to the provider in `ModelRequest`.

use super::{Engine, Scope, Selection};
use crate::{
    config::{AgentConfig, Config},
    session::Session,
};
use std::sync::Arc;

/// Build an Engine over a temp dir whose config carries the given agents.
/// The default `openrouter` provider key from `Config::default()` resolves
/// the `openrouter:*` model references used by these tests.
fn engine_with_agents(
    agents: impl IntoIterator<Item = (&'static str, AgentConfig)>,
) -> (tempfile::TempDir, Engine) {
    let tmp = tempfile::tempdir().expect("tempdir");
    let mut config = Config {
        workspace: tmp.path().into(),
        config_dir: tmp.path().into(),
        sessions_dir: tmp.path().join("sessions"),
        ..Config::default()
    };
    for (name, agent) in agents {
        config.agents.insert(name.into(), agent);
    }
    let session = Session::open(&config.sessions_dir, None).expect("open session");
    let (events, _receive) = tokio::sync::mpsc::unbounded_channel();
    (tmp, Engine::new(config, session, events))
}

fn rotation_agent() -> AgentConfig {
    AgentConfig {
        model: Some("openrouter:rot-a".into()),
        models: vec!["openrouter:rot-a".into(), "openrouter:rot-b".into()],
        ..AgentConfig::default()
    }
}

fn agent_selection(name: &str) -> Selection {
    Selection {
        agent: Some(name.into()),
        ..Selection::default()
    }
}

/// One delegated child run: the only `scope` path that rotates.
async fn child_run(engine: &Engine, parent: &Scope, agent: &str) -> Scope {
    engine
        .scope(
            &agent_selection(agent),
            &format!("subagent:{agent}:test"),
            Some(parent),
        )
        .await
        .expect("child scope")
}

#[tokio::test]
async fn successive_runs_cycle_through_rotation_options() {
    let (_tmp, engine) = engine_with_agents([("rot", rotation_agent())]);
    let parent = engine
        .scope(&Selection::default(), "main", None)
        .await
        .expect("parent scope");

    // Three successive delegated child runs pick option 1, option 2, then
    // option 1 again.
    let mut picked = Vec::new();
    for _ in 0..3 {
        picked.push(child_run(&engine, &parent, "rot").await.model.model);
    }
    assert_eq!(
        picked.iter().map(String::as_str).collect::<Vec<_>>(),
        vec!["rot-a", "rot-b", "rot-a"]
    );

    // The top-level entry point shares the same per-Engine counter: the
    // fourth run continues the cycle where the child runs left off.
    let selection = engine.run_selection(&agent_selection("rot")).await;
    let scope = engine
        .scope(&selection, "main", None)
        .await
        .expect("top-level scope");
    assert_eq!(scope.model.model, "rot-b");

    // The agent's configured `model` (what the UI shows) stays option 1.
    let config = engine.config.read().await;
    assert_eq!(
        config.agents["rot"].model.as_deref(),
        Some("openrouter:rot-a")
    );
}

#[tokio::test]
async fn explicit_model_wins_and_does_not_advance_rotation() {
    let (_tmp, engine) = engine_with_agents([("rot", rotation_agent())]);
    let parent = engine
        .scope(&Selection::default(), "main", None)
        .await
        .expect("parent scope");
    let mut explicit = agent_selection("rot");
    explicit.model = Some("openrouter:pinned".into());

    // Child-run path: the explicit model is the one sent; no advance.
    let scope = engine
        .scope(&explicit, "subagent:rot:test", Some(&parent))
        .await
        .expect("child scope");
    assert_eq!(scope.model.model, "pinned");

    // Top-level path: run_selection keeps the explicit model untouched.
    let selection = engine.run_selection(&explicit).await;
    assert_eq!(selection.model.as_deref(), Some("openrouter:pinned"));

    // The first un-overridden run still starts at option 1.
    assert_eq!(
        child_run(&engine, &parent, "rot").await.model.model,
        "rot-a"
    );
}

#[tokio::test]
async fn agents_with_a_single_model_or_none_are_unaffected() {
    let (_tmp, engine) = engine_with_agents([
        (
            "plain",
            AgentConfig {
                model: Some("openrouter:solo".into()),
                ..AgentConfig::default()
            },
        ),
        (
            "single",
            AgentConfig {
                model: Some("openrouter:solo".into()),
                models: vec!["openrouter:only".into()],
                ..AgentConfig::default()
            },
        ),
    ]);
    let parent = engine
        .scope(&Selection::default(), "main", None)
        .await
        .expect("parent scope");

    // No rotation list: the configured model is used on every run and
    // run_selection injects nothing.
    for _ in 0..3 {
        assert_eq!(
            child_run(&engine, &parent, "plain").await.model.model,
            "solo"
        );
    }
    let selection = engine.run_selection(&agent_selection("plain")).await;
    assert!(selection.model.is_none());

    // A single-entry rotation always resolves to the same option.
    for _ in 0..3 {
        assert_eq!(
            child_run(&engine, &parent, "single").await.model.model,
            "only"
        );
    }
}

#[tokio::test]
async fn concurrent_runs_receive_distinct_options() {
    let (_tmp, engine) = engine_with_agents([("rot", rotation_agent())]);
    let parent = engine
        .scope(&Selection::default(), "main", None)
        .await
        .expect("parent scope");

    // Release both runs together; whichever reaches the counter first takes
    // option 1. The read-and-advance is one await-free std::sync::Mutex
    // critical section, so the pair of picks is always a permutation of the
    // two options regardless of scheduling — the assertion is on the set,
    // not on interleaving order.
    let barrier = Arc::new(tokio::sync::Barrier::new(2));
    let mut handles = Vec::new();
    for index in 0..2u32 {
        let engine = engine.clone();
        let parent = parent.clone();
        let barrier = barrier.clone();
        handles.push(tokio::spawn(async move {
            barrier.wait().await;
            engine
                .scope(
                    &agent_selection("rot"),
                    &format!("subagent:rot:{index}"),
                    Some(&parent),
                )
                .await
                .expect("child scope")
                .model
                .model
        }));
    }
    let mut picked = Vec::new();
    for handle in handles {
        picked.push(handle.await.expect("join child run"));
    }
    picked.sort();
    assert_eq!(picked, vec!["rot-a".to_string(), "rot-b".to_string()]);
}
