//! The embedded default bash policy (examples/bash-permissions.json, compiled in as
//! `tools::DEFAULT_BASH_PERMISSIONS`) is what `--init` persists and what is used when
//! no bash-permissions.json exists. These tests pin selected default rules.
use diet_soda::{
    config::Config,
    tools::{self, BashAction, BashDecision},
};

fn default_config(dir: &std::path::Path) -> Config {
    Config {
        workspace: dir.into(),
        config_dir: dir.into(),
        ..Config::default()
    }
}

fn decide(config: &Config, command: &str, args: &[&str]) -> BashDecision {
    let args: Vec<String> = args.iter().map(|a| a.to_string()).collect();
    tools::evaluate_bash_permissions(config, command, &args).expect("embedded default must load")
}

fn assert_rule(
    config: &Config,
    command: &str,
    args: &[&str],
    expected_pattern: &str,
    expected_action: BashAction,
) {
    match decide(config, command, args) {
        BashDecision::Rule { pattern, action } => {
            assert_eq!(pattern, expected_pattern, "{command} {args:?}");
            assert_eq!(action, expected_action, "{command} {args:?}");
        }
        other => panic!("{command} {args:?} expected a rule, got {other:?}"),
    }
}

#[test]
fn embedded_default_bash_policy_auto_allows_make() {
    let tmp = tempfile::tempdir().unwrap();
    let config = default_config(tmp.path());
    for args in [
        &[][..],
        &["release"][..],
        &["setup"][..],
        &["-n", "setup"][..],
    ] {
        match decide(&config, "make", args) {
            BashDecision::Rule {
                action: BashAction::Allow,
                ..
            } => {}
            other => panic!("make {args:?} must auto-allow, got {other:?}"),
        }
    }
}

#[test]
fn embedded_default_bash_policy_keeps_destructive_commands_blocked() {
    let tmp = tempfile::tempdir().unwrap();
    let config = default_config(tmp.path());
    assert!(matches!(
        decide(&config, "rm", &["-rf", "/"]),
        BashDecision::Denied { .. }
    ));
    // Force-push is gated, not hard-refused: the shipped policy asks for
    // approval on the explicit force-push rule instead of silently allowing it.
    assert_eq!(
        decide(&config, "git", &["push", "--force"]),
        BashDecision::Rule {
            pattern: "git push --force*".to_owned(),
            action: BashAction::Ask,
        },
        "force-push must require approval"
    );
}

#[test]
fn embedded_default_bash_policy_is_allow_all_with_blacklist() {
    let tmp = tempfile::tempdir().unwrap();
    let config = default_config(tmp.path());

    assert_rule(
        &config,
        "git",
        &["push", "origin", "main"],
        "git push*",
        BashAction::Ask,
    );
    // The explicit force-push rule beats both the `git push*` ask rule and the
    // catch-all `allow`, and resolves to a prompt rather than a silent run.
    assert_eq!(
        decide(&config, "git", &["push", "--force"]),
        BashDecision::Rule {
            pattern: "git push --force*".to_owned(),
            action: BashAction::Ask,
        },
        "force-push must require approval"
    );
    assert!(matches!(
        decide(&config, "rm", &["-rf", "/"]),
        BashDecision::Denied { .. }
    ));
    assert_rule(&config, "chmod", &["+x", "x"], "chmod*", BashAction::Ask);
    assert_rule(&config, "rmdir", &["d"], "rmdir*", BashAction::Ask);
    for (command, args) in [("ls", &[][..]), ("cargo", &["build"][..])] {
        assert_rule(&config, command, args, "*", BashAction::Allow);
    }
    for (command, args, pattern) in [
        ("systemctl", &["stop", "x"][..], "systemctl*"),
        ("curl", &["http://x"][..], "curl*"),
    ] {
        assert_rule(&config, command, args, pattern, BashAction::Ask);
    }
    assert!(matches!(
        decide(&config, "dd", &["if=x"]),
        BashDecision::Denied { .. }
    ));
}

#[test]
fn embedded_default_bash_policy_allows_read_only_systemctl_queries() {
    let tmp = tempfile::tempdir().unwrap();
    let config = default_config(tmp.path());

    // Query verbs: the narrow allow rules appended after the blanket
    // `systemctl*` ask rule win on last-match-wins.
    for (args, pattern) in [
        (
            &[
                "is-active",
                "marvin-broker",
                "marvin-boredom",
                "marvin-router",
                "ollama",
            ][..],
            "systemctl is-active*",
        ),
        (&["is-enabled", "ollama"][..], "systemctl is-enabled*"),
        (&["is-failed", "ollama"][..], "systemctl is-failed*"),
        (&["status", "marvin-broker"][..], "systemctl status*"),
        (&["show", "marvin-router"][..], "systemctl show*"),
        (
            &["list-units", "--type=service"][..],
            "systemctl list-units*",
        ),
        (&["--version"][..], "systemctl --version*"),
    ] {
        assert_rule(&config, "systemctl", args, pattern, BashAction::Allow);
    }

    // Mutating verbs keep the blanket ask rule. A leading flag before the verb
    // (`systemctl --no-pager status x`) still asks: the verb rules are anchored
    // on the verb as the second token, and a `systemctl --*` allow would be far
    // too broad.
    for args in [
        &["start", "ollama"][..],
        &["stop", "ollama"][..],
        &["restart", "ollama"][..],
        &["enable", "ollama"][..],
        &["disable", "ollama"][..],
        &["mask", "ollama"][..],
        &["daemon-reload"][..],
        &["set-property", "ollama", "x"][..],
        &["--no-pager", "status", "ollama"][..],
    ] {
        assert_rule(&config, "systemctl", args, "systemctl*", BashAction::Ask);
    }
}

#[test]
fn embedded_default_bash_policy_allows_read_only_query_families() {
    let tmp = tempfile::tempdir().unwrap();
    let config = default_config(tmp.path());

    // Read-only queries resolve to the narrow allow rules appended after the
    // blanket family `ask` rules.
    for (command, args, pattern) in [
        ("docker", &["ps", "-a"][..], "docker ps*"),
        ("docker", &["inspect", "web"][..], "docker inspect*"),
        (
            "docker",
            &["compose", "logs", "web"][..],
            "docker compose logs*",
        ),
        ("docker", &["system", "df"][..], "docker system df*"),
        ("podman", &["ps"][..], "podman ps*"),
        ("brew", &["list"][..], "brew list*"),
        ("pip", &["list"][..], "pip list*"),
        ("pip3", &["freeze"][..], "pip3 freeze*"),
        ("uv", &["pip", "list"][..], "uv pip list*"),
        ("cargo", &["install", "--list"][..], "cargo install --list*"),
        // Bash-policy matching lowercases both sides, so `dpkg -l*` covers the
        // `-L` (list files) spelling too; an uppercase duplicate rule would be
        // dead weight that silently wins last-match-wins.
        ("dpkg", &["-l"][..], "dpkg -l*"),
        ("apt", &["list", "--installed"][..], "apt list*"),
        ("apt-cache", &["policy", "git"][..], "apt-cache policy*"),
        ("pacman", &["-Q"][..], "pacman -Q*"),
        ("snap", &["list"][..], "snap list*"),
        ("flatpak", &["list"][..], "flatpak list*"),
        ("launchctl", &["list"][..], "launchctl list*"),
        ("crontab", &["-l"][..], "crontab -l*"),
        ("service", &["nginx", "status"][..], "service * status*"),
        ("ip", &["addr", "show"][..], "ip addr show*"),
    ] {
        assert_rule(&config, command, args, pattern, BashAction::Allow);
    }

    // Mutating forms keep the blanket family ask rules.
    for (command, args, pattern) in [
        ("docker", &["run", "--rm", "alpine", "sh"][..], "docker *"),
        ("docker", &["exec", "-it", "web", "sh"][..], "docker *"),
        ("docker", &["image", "rm", "x"][..], "docker *"),
        ("podman", &["run", "alpine"][..], "podman *"),
        ("brew", &["install", "ripgrep"][..], "brew*"),
        ("brew", &["upgrade"][..], "brew*"),
        ("pip", &["install", "x"][..], "pip install*"),
        ("cargo", &["install", "ripgrep"][..], "cargo install*"),
        ("dpkg", &["-i", "x.deb"][..], "dpkg*"),
        ("apt", &["install", "x"][..], "apt*"),
        ("pacman", &["-Syu"][..], "pacman*"),
        ("snap", &["install", "x"][..], "snap*"),
        ("flatpak", &["install", "x"][..], "flatpak*"),
        ("launchctl", &["unload", "x"][..], "launchctl*"),
        ("crontab", &["-r"][..], "crontab*"),
        ("service", &["nginx", "restart"][..], "service*"),
        ("ip", &["link", "set", "eth0", "down"][..], "ip*"),
    ] {
        assert_rule(&config, command, args, pattern, BashAction::Ask);
    }

    // The legacy hard denies are untouched by the new allows.
    for (command, args) in [
        ("docker", &["system", "prune"][..]),
        ("docker", &["volume", "rm", "x"][..]),
        ("docker", &["rm", "-f", "web"][..]),
    ] {
        assert!(
            matches!(decide(&config, command, args), BashDecision::Denied { .. }),
            "{command} {args:?} must stay hard-denied"
        );
    }
}
