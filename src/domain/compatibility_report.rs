use crate::domain::compatibility_profile::{
    CompatibilityGateReport, CompatibilityProfile, CompatibilityWorkflow, KnownDelta, KnownDeltaId,
    WorkflowVerification,
};
use thiserror::Error;

pub const REQUIRED_MIGRATION_SCENARIO_COUNT: usize = 3;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum MigrationScenarioId {
    SingleTenantCore,
    MultiTenantCustomDomain,
    ControlApiAutomation,
}

impl MigrationScenarioId {
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::SingleTenantCore => "single-tenant-core",
            Self::MultiTenantCustomDomain => "multi-tenant-custom-domain",
            Self::ControlApiAutomation => "control-api-automation",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MigrationScenarioCompatibility {
    pub scenario: MigrationScenarioId,
    pub passed: bool,
    pub known_gaps: Vec<KnownDeltaId>,
    pub notes: &'static str,
}

impl MigrationScenarioCompatibility {
    pub fn new(
        scenario: MigrationScenarioId,
        passed: bool,
        known_gaps: Vec<KnownDeltaId>,
        notes: &'static str,
    ) -> Result<Self, CompatibilityReportError> {
        if notes.trim().is_empty() {
            return Err(CompatibilityReportError::EmptyScenarioNotes { scenario });
        }

        for (idx, gap) in known_gaps.iter().enumerate() {
            if known_gaps[..idx].contains(gap) {
                return Err(CompatibilityReportError::DuplicateScenarioKnownGap {
                    scenario,
                    gap: *gap,
                });
            }
        }

        Ok(Self {
            scenario,
            passed,
            known_gaps,
            notes,
        })
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PlatformCompatibilityReport {
    pub profile_version: &'static str,
    pub tier1_gate: CompatibilityGateReport,
    pub scenario_results: Vec<MigrationScenarioCompatibility>,
    pub known_deltas: Vec<KnownDelta>,
    pub published: bool,
}

impl PlatformCompatibilityReport {
    pub fn has_blockers(&self) -> bool {
        !self.published
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Error)]
pub enum CompatibilityReportError {
    #[error("migration scenario `{scenario:?}` is missing from compatibility report input")]
    MissingScenario { scenario: MigrationScenarioId },
    #[error("migration scenario `{scenario:?}` is duplicated in compatibility report input")]
    DuplicateScenario { scenario: MigrationScenarioId },
    #[error("migration scenario `{scenario:?}` must include non-empty notes")]
    EmptyScenarioNotes { scenario: MigrationScenarioId },
    #[error(
        "migration scenario `{scenario:?}` includes duplicate known gap `{gap:?}` in compatibility report input"
    )]
    DuplicateScenarioKnownGap {
        scenario: MigrationScenarioId,
        gap: KnownDeltaId,
    },
}

pub fn build_platform_compatibility_report(
    profile: &CompatibilityProfile,
    verifications: &[WorkflowVerification],
    scenario_results: Vec<MigrationScenarioCompatibility>,
) -> Result<PlatformCompatibilityReport, CompatibilityReportError> {
    assert_required_scenarios(&scenario_results)?;

    let tier1_gate = profile.evaluate_tier1_gate(verifications);
    let published =
        tier1_gate.gate_passed && scenario_results.iter().all(|scenario| scenario.passed);

    Ok(PlatformCompatibilityReport {
        profile_version: profile.version(),
        tier1_gate,
        scenario_results,
        known_deltas: profile.known_deltas().to_vec(),
        published,
    })
}

pub fn render_platform_compatibility_report_markdown(
    report: &PlatformCompatibilityReport,
) -> String {
    let mut markdown = String::new();
    markdown.push_str("# Phase 04 Platform Compatibility Report\n\n");
    markdown.push_str("## Summary\n\n");
    markdown.push_str(&format!(
        "- Profile version: `{}`\n- Tier-1 gate pass: `{}`\n- Report published: `{}`\n\n",
        report.profile_version, report.tier1_gate.gate_passed, report.published
    ));

    markdown.push_str("## Tier-1 Gate\n\n");
    markdown.push_str(&format!(
        "- P0 pass rate (bps): `{}`\n- Tier-1 pass rate (bps): `{}`\n\n",
        report.tier1_gate.p0_pass_rate_bps, report.tier1_gate.tier1_pass_rate_bps
    ));

    if !report.tier1_gate.missing_or_failed.is_empty() {
        markdown.push_str("### Missing or failed Tier-1 workflows\n\n");
        for workflow in &report.tier1_gate.missing_or_failed {
            markdown.push_str(&format!(
                "- `{}`\n",
                compatibility_workflow_label(*workflow)
            ));
        }
        markdown.push('\n');
    }

    markdown.push_str("## Migration Scenarios and Known Gaps\n\n");
    markdown.push_str("| Scenario | Status | Known gaps | Notes |\n");
    markdown.push_str("| --- | --- | --- | --- |\n");
    for scenario in &report.scenario_results {
        let status = if scenario.passed { "pass" } else { "fail" };
        let known_gaps = render_known_gaps(&scenario.known_gaps);
        markdown.push_str(&format!(
            "| `{}` | {} | {} | {} |\n",
            scenario.scenario.as_str(),
            status,
            known_gaps,
            scenario.notes
        ));
    }

    markdown.push_str("\n## Known Delta Index\n\n");
    markdown.push_str("| Delta ID | Summary | Operator impact | Mitigation |\n");
    markdown.push_str("| --- | --- | --- | --- |\n");
    for delta in &report.known_deltas {
        markdown.push_str(&format!(
            "| `{}` | {} | {} | {} |\n",
            delta.id.as_str(),
            delta.summary,
            delta.impact,
            delta.mitigation
        ));
    }

    markdown.push_str("\n## Decision\n\n");
    markdown.push_str(&format!(
        "- Compatibility report publication status: **{}**\n",
        if report.published { "pass" } else { "fail" }
    ));

    markdown
}

fn assert_required_scenarios(
    scenario_results: &[MigrationScenarioCompatibility],
) -> Result<(), CompatibilityReportError> {
    for required in required_migration_scenarios() {
        let count = scenario_results
            .iter()
            .filter(|scenario| scenario.scenario == required)
            .count();
        if count == 0 {
            return Err(CompatibilityReportError::MissingScenario { scenario: required });
        }
        if count > 1 {
            return Err(CompatibilityReportError::DuplicateScenario { scenario: required });
        }
    }

    Ok(())
}

fn required_migration_scenarios() -> [MigrationScenarioId; REQUIRED_MIGRATION_SCENARIO_COUNT] {
    [
        MigrationScenarioId::SingleTenantCore,
        MigrationScenarioId::MultiTenantCustomDomain,
        MigrationScenarioId::ControlApiAutomation,
    ]
}

fn render_known_gaps(known_gaps: &[KnownDeltaId]) -> String {
    if known_gaps.is_empty() {
        return "none".to_string();
    }

    let mut rendered = String::new();
    for (idx, gap) in known_gaps.iter().enumerate() {
        if idx > 0 {
            rendered.push_str(", ");
        }
        rendered.push_str(gap.as_str());
    }
    rendered
}

fn compatibility_workflow_label(workflow: CompatibilityWorkflow) -> &'static str {
    match workflow {
        CompatibilityWorkflow::CliLogin => "cli.login",
        CompatibilityWorkflow::CliHttp => "cli.http",
        CompatibilityWorkflow::CliTcp => "cli.tcp",
        CompatibilityWorkflow::CliStatus => "cli.status",
        CompatibilityWorkflow::CliLogout => "cli.logout",
        CompatibilityWorkflow::ApiTunnelCreate => "api.tunnel.create",
        CompatibilityWorkflow::ApiTunnelList => "api.tunnel.list",
        CompatibilityWorkflow::ApiTunnelDelete => "api.tunnel.delete",
        CompatibilityWorkflow::ApiTokenLifecycle => "api.token.lifecycle",
        CompatibilityWorkflow::DomainSharedWildcardBinding => "domain.shared_wildcard_binding",
        CompatibilityWorkflow::DomainCustomBinding => "domain.custom_binding",
    }
}
