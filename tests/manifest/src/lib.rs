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
        assert_eq!(pane.len(), 8, "{pane:#?}");
        assert_eq!(
            pane.iter().map(|rule| rule.status).collect::<Vec<_>>(),
            [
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
        assert!(pane[2].regex.is_some());
        assert!(pane[3..]
            .iter()
            .all(|rule| matches!(rule.matcher(), Ok(PaneRuleMatcher::Regex(_)))));
    }

    #[test]
    fn an_api_38_host_refuses_the_pane_rules() {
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
}
