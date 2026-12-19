#[cfg(test)]
mod tests {
    use aoe_plugin_api::{
        agent_integration::{
            AgentDetectionMode, AgentIntegrationStatus, AgentPaneRuleDeclaration, PaneRuleMatcher,
        },
        ManifestError, PluginManifest,
    };

    fn shipped() -> PluginManifest {
        toml::from_str(include_str!("../../../aoe-plugin.toml"))
            .expect("plugin manifest must parse against the pinned AoE schema")
    }

    fn rejection(manifest: &PluginManifest) -> Vec<String> {
        match manifest.validate() {
            Err(ManifestError::Invalid(errors)) => errors,
            result => panic!("expected the manifest to be rejected: {result:?}"),
        }
    }

    /// The status the declared rules read from a screen, in declaration order with
    /// the first match winning, or `None` when no rule matches.
    fn matched(screen: &str) -> Option<AgentIntegrationStatus> {
        let manifest = shipped();
        let pane = manifest.agent_integrations[0]
            .detection
            .as_ref()
            .expect("detection")
            .pane
            .as_deref()
            .expect("pane rules");
        for rule in pane {
            let hit = match rule.matcher().expect("one matcher") {
                PaneRuleMatcher::Contains(text) => {
                    screen.to_lowercase().contains(&text.to_lowercase())
                }
                PaneRuleMatcher::Regex(pattern) => regex::Regex::new(&pattern)
                    .expect("a rule regex must compile")
                    .is_match(screen),
            };
            if hit {
                return Some(rule.status);
            }
        }
        None
    }

    /// The pinned host accepts API 39, so the shipped manifest must validate cleanly there.
    #[test]
    fn manifest_matches_the_api_39_agent_contract() {
        let manifest = shipped();
        if let Err(error) = manifest.validate() {
            panic!("the manifest must validate against the pinned API 39 host: {error:?}");
        }
        assert_eq!(manifest.api_version, 39);
        assert!(manifest
            .capabilities
            .iter()
            .any(|cap| cap.as_str() == "session.integration"));
        let [integration] = manifest.agent_integrations.as_slice() else {
            panic!("expected one integration")
        };
        assert_eq!(integration.tool, "opencode");
        // A detection declaration needs a command, and the plugin contributes the
        // tool it captures for.
        assert_eq!(integration.command.as_deref(), Some("opencode"));
        assert!(integration.replies);
        let detection = integration.detection.as_ref().expect("detection");
        assert_eq!(detection.mode, AgentDetectionMode::NativeOrPane);
        let pane = detection.pane.as_deref().expect("pane rules");
        assert_eq!(pane.len(), 9, "{pane:#?}");
        assert_eq!(
            pane.iter().map(|rule| rule.status).collect::<Vec<_>>(),
            [
                AgentIntegrationStatus::Running,
                AgentIntegrationStatus::Running,
                AgentIntegrationStatus::Running,
                AgentIntegrationStatus::Running,
                AgentIntegrationStatus::Waiting,
                AgentIntegrationStatus::Waiting,
                AgentIntegrationStatus::Waiting,
                AgentIntegrationStatus::Waiting,
                AgentIntegrationStatus::Waiting,
            ]
        );
        for rule in pane {
            assert!(
                rule.matcher().is_ok(),
                "a rule must carry exactly one matcher: {rule:?}"
            );
        }
        // The two running hints and the spinner are how a live turn reads, so they
        // must stay ahead of the dialog phrasings a parked turn also shows.
        assert!(matches!(
            pane[0].matcher().unwrap(),
            PaneRuleMatcher::Contains("esc to interrupt")
        ));
        assert!(matches!(
            pane[1].matcher().unwrap(),
            PaneRuleMatcher::Contains("esc interrupt")
        ));
        // Inherited from core's shared interrupt template, which the plugin's two
        // own hints extend rather than replace.
        assert!(matches!(
            pane[2].matcher().unwrap(),
            PaneRuleMatcher::Contains("ctrl+c to interrupt")
        ));
        assert!(pane[3].regex.is_some());
        assert!(pane[4..]
            .iter()
            .all(|rule| matches!(rule.matcher(), Ok(PaneRuleMatcher::Regex(_)))));
    }

    /// The pinned API 39 validator refuses a manifest that declares API 38, which is
    /// the declaration gate rather than an older host's parsing behavior.
    #[test]
    fn an_api_38_declaration_is_refused_by_the_validator() {
        let mut manifest = shipped();
        manifest.api_version = 38;
        let errors = rejection(&manifest);
        assert!(
            errors.iter().any(|error| error
                .contains("agent_integrations[0].detection.pane requires api_version >= 39")),
            "{errors:?}"
        );
    }

    #[test]
    fn the_pane_rules_require_native_or_pane_mode() {
        let mut manifest = shipped();
        manifest.agent_integrations[0]
            .detection
            .as_mut()
            .expect("detection")
            .mode = AgentDetectionMode::NativeOnly;
        let errors = rejection(&manifest);
        assert!(
            errors
                .iter()
                .any(|error| error.contains("detection.pane requires mode = \"native_or_pane\"")),
            "{errors:?}"
        );
    }

    #[test]
    fn a_rule_must_name_exactly_one_matcher() {
        let mut manifest = shipped();
        let pane = manifest.agent_integrations[0]
            .detection
            .as_mut()
            .expect("detection")
            .pane
            .as_mut()
            .expect("pane rules");
        pane.push(AgentPaneRuleDeclaration {
            status: AgentIntegrationStatus::Waiting,
            contains: Some("Allow".to_string()),
            regex: Some("Allow".to_string()),
        });
        let errors = rejection(&manifest);
        assert!(
            errors
                .iter()
                .any(|error| error.contains("must set exactly one of contains or regex")),
            "{errors:?}"
        );
    }

    #[test]
    fn the_pane_rules_read_the_screens_they_describe() {
        // A prompt that has scrolled above the ten non-empty lines core reads a
        // parked prompt from must not read as waiting.
        let stale_prompt = format!("> done\n{}", "output\n".repeat(11));
        let cases: [(&str, Option<AgentIntegrationStatus>); 9] = [
            (
                "  ┃\n  ┃  Ask anything... \"What is the tech stack?\"\n  ┃\n  ┃  Sisyphus · Claude Opus\n  ╹▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀▀\n   tab agents  ctrl+p commands\n\n\n\n  ~/project  ⊙ 7 MCP /status   1.17.12\n",
                None,
            ),
            (
                "  output\n\n>\n   tab agents  ctrl+p commands\n  ~/project\n",
                Some(AgentIntegrationStatus::Waiting),
            ),
            (
                "> hello\n   tab agents  ctrl+p commands\n  ~/project\n",
                Some(AgentIntegrationStatus::Waiting),
            ),
            (
                "Ready\n>>",
                Some(AgentIntegrationStatus::Waiting),
            ),
            (stale_prompt.as_str(), None),
            (
                "  ⬝⬝⬝⬝⬝  esc interrupt\n   tab agents  ctrl+p commands\n  • OpenCode 1.17.12\n",
                Some(AgentIntegrationStatus::Running),
            ),
            (
                "  ctrl+c to interrupt\n  ~/project\n",
                Some(AgentIntegrationStatus::Running),
            ),
            (
                "  ┃  △ Permission required\n  ┃    # Shell command\n  ┃  $ ls -la /\n  ┃   Allow once   Allow always   Reject   ctrl+f fullscreen  enter confirm\n",
                Some(AgentIntegrationStatus::Waiting),
            ),
            (
                "  the plan was approved, so the release is done\n  ~/project\n",
                None,
            ),
        ];
        for (screen, expected) in cases {
            assert_eq!(matched(screen), expected, "{screen:?}");
        }
    }
}
