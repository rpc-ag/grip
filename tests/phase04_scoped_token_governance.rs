use grip::domain::id::{ProjectId, WorkspaceId};
use grip::domain::token_governance::{
    TokenAuditAction, TokenExpiryPolicy, TokenGovernanceError, TokenGovernanceStore, TokenScope,
    TokenState,
};
use std::time::{Duration, SystemTime};

#[test]
fn scoped_token_issuance_enforces_expiry_policy_and_scope_checks() {
    let policy = TokenExpiryPolicy::new(
        Duration::from_secs(24 * 60 * 60),
        Duration::from_secs(8 * 60 * 60),
        Duration::from_secs(4 * 60 * 60),
    )
    .expect("policy should be valid");
    let mut store = TokenGovernanceStore::new(policy).expect("store should initialize");
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(1_000_000);

    let workspace_scope = TokenScope::Workspace(
        WorkspaceId::try_from(700_u64).expect("workspace id should be valid"),
    );
    let project_scope =
        TokenScope::Project(ProjectId::try_from(701_u64).expect("project id should be valid"));

    let invalid_ttl = store.issue_scoped_token(
        "alice",
        workspace_scope,
        now,
        Some(Duration::from_secs(25 * 60 * 60)),
    );
    assert!(matches!(
        invalid_ttl,
        Err(TokenGovernanceError::InvalidTtl { .. })
    ));

    let issued = store
        .issue_scoped_token("alice", workspace_scope, now, None)
        .expect("token issuance should succeed");
    assert!(matches!(issued.state, TokenState::Active));

    let authorized = store.authorize(issued.token_id, workspace_scope, now);
    assert!(authorized.is_ok(), "matching scope should authorize");

    let wrong_scope = store.authorize(issued.token_id, project_scope, now);
    assert!(matches!(
        wrong_scope,
        Err(TokenGovernanceError::ScopeMismatch { token_id }) if token_id == issued.token_id
    ));
}

#[test]
fn automatic_rotation_issues_replacements_and_deactivates_previous_tokens() {
    let policy = TokenExpiryPolicy::new(
        Duration::from_secs(24 * 60 * 60),
        Duration::from_secs(8 * 60 * 60),
        Duration::from_secs(2 * 60 * 60),
    )
    .expect("policy should be valid");
    let mut store = TokenGovernanceStore::new(policy).expect("store should initialize");
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(2_000_000);
    let scope = TokenScope::Workspace(
        WorkspaceId::try_from(800_u64).expect("workspace id should be valid"),
    );

    let issued = store
        .issue_scoped_token("bob", scope, now, Some(Duration::from_secs(6 * 60 * 60)))
        .expect("token issuance should succeed");

    let early_rotation = store
        .rotate_due_tokens(now + Duration::from_secs(60 * 60))
        .expect("rotation workflow should run");
    assert!(
        early_rotation.is_empty(),
        "rotation should not happen before next_rotation_at"
    );

    let rotations = store
        .rotate_due_tokens(now + Duration::from_secs(2 * 60 * 60))
        .expect("rotation workflow should run");
    assert_eq!(rotations.len(), 1);

    let rotated_old = store.authorize(
        issued.token_id,
        scope,
        now + Duration::from_secs(2 * 60 * 60),
    );
    let replacement_token_id = rotations[0].replacement_token_id;
    assert!(matches!(
        rotated_old,
        Err(TokenGovernanceError::TokenRotated {
            token_id,
            replacement_token_id: replacement
        }) if token_id == issued.token_id && replacement == replacement_token_id
    ));

    let replacement = store.authorize(
        replacement_token_id,
        scope,
        now + Duration::from_secs(2 * 60 * 60),
    );
    assert!(
        replacement.is_ok(),
        "replacement token should authorize successfully"
    );
}

#[test]
fn revoke_and_expiry_paths_are_enforced_and_audited() {
    let policy = TokenExpiryPolicy::new(
        Duration::from_secs(6 * 60 * 60),
        Duration::from_secs(2 * 60 * 60),
        Duration::from_secs(60 * 60),
    )
    .expect("policy should be valid");
    let mut store = TokenGovernanceStore::new(policy).expect("store should initialize");
    let now = SystemTime::UNIX_EPOCH + Duration::from_secs(3_000_000);
    let scope =
        TokenScope::Project(ProjectId::try_from(900_u64).expect("project id should be valid"));

    let issued = store
        .issue_scoped_token("carol", scope, now, Some(Duration::from_secs(2 * 60 * 60)))
        .expect("token issuance should succeed");

    store
        .revoke(issued.token_id)
        .expect("token revoke should succeed");
    let revoked = store.authorize(issued.token_id, scope, now + Duration::from_secs(10));
    assert!(matches!(
        revoked,
        Err(TokenGovernanceError::TokenRevoked { token_id }) if token_id == issued.token_id
    ));

    let issued_expiring = store
        .issue_scoped_token("carol", scope, now, Some(Duration::from_secs(60)))
        .expect("short-lived issuance should succeed");
    let expired = store.authorize(
        issued_expiring.token_id,
        scope,
        now + Duration::from_secs(70),
    );
    assert!(matches!(
        expired,
        Err(TokenGovernanceError::TokenExpired { token_id }) if token_id == issued_expiring.token_id
    ));

    let actions: Vec<TokenAuditAction> =
        store.audit_log().iter().map(|event| event.action).collect();
    assert!(actions.contains(&TokenAuditAction::Issue));
    assert!(actions.contains(&TokenAuditAction::Revoke));
}
