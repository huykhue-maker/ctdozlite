//! Synthetic group metadata and refresh fixtures, 2026-12-13.
use serde_json::json;
use zalo_rust::chat::{merge_thread_into, Thread};

fn group() -> Thread {
    Thread {
        id: "g42".into(),
        is_group: true,
        ..Default::default()
    }
}

#[test]
fn distinct_ids_are_normalized_before_counting() {
    let mut t = group();
    t.apply_group_sidebar_metadata(&json!({"totalMember":"83","memVerList":[" 7_1","7_2","8_0","0_0","_0"],"topMember":[{"id":"8"}]}));
    assert_eq!(t.presentation.member_count, Some(83));
    assert_eq!(t.presentation.members.len(), 2);
}

#[test]
fn refresh_merges_group_total_without_using_preview_or_page_length() {
    let mut t = group();
    let mut incoming = group();
    incoming.apply_group_sidebar_metadata(&json!({"totalMember":83,"memVerList":["7_1","8_1"]}));
    merge_thread_into(&mut t, incoming, true);
    assert_eq!(t.presentation.member_count, Some(83));
    merge_thread_into(&mut t, group(), true);
    assert_eq!(t.presentation.member_count, Some(83));
}

#[test]
fn confirmed_empty_list_clears_previous_members() {
    let mut t = group();
    t.apply_group_sidebar_metadata(&json!({"totalMember":2,"memVerList":["7_1","8_1"]}));
    t.apply_group_sidebar_metadata(&json!({"totalMember":0,"memVerList":[]}));
    assert!(t.presentation.members.is_empty());
    assert_eq!(t.presentation.member_count, Some(0));
}

use zalo_rust::chat::roster::{Coverage, Fetch, GroupRoster, Requests};
use zalo_rust::lifecycle_diagnostics::{Finding, RosterCheck};

#[test]
fn partial_list_then_failed_refresh_preserves_cached_total_and_profiles() {
    let mut t = group();
    t.apply_group_sidebar_metadata(&json!({"totalMember":83,"memVerList":["7_1","8_1"],"topMember":[{"id":"7","name":"fixture-name"}]}));
    t.apply_group_sidebar_metadata(&json!({"memVerList":["7_2","8_2"]}));
    assert_eq!(t.presentation.members[0].name, "fixture-name");
    let mut owners = Requests::default();
    let ticket = owners.begin("g42", 3, false).unwrap();
    assert_eq!(owners.phase("g42"), Fetch::Loading);
    assert!(GroupRoster::parse(&json!({})).is_none());
    assert!(owners.finish("g42", ticket, 3, Fetch::Failed));
    let view = t.presentation.member_summary(owners.phase("g42"));
    assert_eq!(
        (view.displayed, view.loaded, view.coverage),
        (Some(83), 2, Coverage::Partial)
    );
    assert_eq!(view.label(), "83 thành viên · đã tải 2 · tải lỗi");
    assert_eq!(
        RosterCheck {
            reported: None,
            returned: None,
            prior: Some(83),
            view
        }
        .finding(),
        Finding::Failed
    );
}

#[test]
fn late_refresh_and_previous_account_cannot_replace_the_active_owner() {
    let mut owners = Requests::default();
    let first = owners.begin("g42", 3, false).unwrap();
    assert!(owners.begin("g42", 3, false).is_none());
    let second = owners.begin("g42", 3, true).unwrap();
    assert!(!owners.finish("g42", first, 3, Fetch::Failed));
    assert!(!owners.finish("g42", second, 4, Fetch::Success));
    let latest = owners.begin("g42", 4, false).unwrap();
    assert!(!owners.owns("g42", second, 4));
    assert!(owners.finish("g42", latest, 4, Fetch::Success));
    assert!(!owners.finish("g42", latest, 4, Fetch::Failed));
    assert_eq!(owners.phase("g42"), Fetch::Success);
}

#[test]
fn a_sample_or_missing_total_cannot_establish_completeness() {
    let mut t = group();
    let data = json!({"42":{"memberVerMap":{"7":1,"8":1},"creatorId":"7","adminIds":["8","9"]}});
    let phase =
        t.apply_roster(GroupRoster::from_map(data.as_object().unwrap(), "group_42").unwrap());
    assert_eq!(phase, Fetch::Partial);
    let view = t.presentation.member_summary(phase);
    assert_eq!(
        (view.displayed, view.loaded, view.coverage),
        (None, 2, Coverage::Unknown)
    );
    assert_eq!(
        RosterCheck {
            reported: None,
            returned: Some(2),
            prior: None,
            view
        }
        .finding(),
        Finding::Unknown
    );
    t.apply_group_sidebar_metadata(&json!({"totalMember":1,"topMember":[{"id":"3"}]}));
    assert_eq!(
        t.presentation.member_summary(Fetch::Partial).coverage,
        Coverage::Partial
    );
}

#[test]
fn complete_list_and_partial_profiles_are_independent() {
    let mut t = group();
    let mut data =
        GroupRoster::parse(&json!({"totalMember":"2","memVerList":["1_1","1_2","2_0"]})).unwrap();
    data.profiles_missing = true;
    let phase = t.apply_roster(data);
    assert_eq!(phase, Fetch::Partial);
    assert_eq!(
        t.presentation.member_summary(phase).coverage,
        Coverage::Complete
    );
    assert!(t
        .presentation
        .member_summary(phase)
        .label()
        .contains("thiếu hồ sơ"));
}

#[test]
fn startup_retains_verified_total_and_rechecks_legacy_page_lengths() {
    use zalo_rust::store::MessageStore;
    let mut db = MessageStore::open(":memory:").unwrap();
    for (n, verified, expected) in [(83, true, Some(83)), (2, true, Some(2)), (2, false, None)] {
        let mut t = group();
        t.apply_group_sidebar_metadata(&json!({"totalMember":n,"memVerList":["1_0","2_0"]}));
        t.presentation.total_verified = verified;
        let bytes = serde_json::to_vec(&vec![t]).unwrap();
        let restored = db.ingest_startup_snapshot(&bytes[..]).unwrap();
        let v = restored[0].presentation.member_summary(Fetch::Idle);
        assert_eq!(v.displayed, expected);
        assert_eq!(v.loaded, 2);
    }
}

#[test]
fn only_same_response_contradictions_are_counted_as_violations() {
    let mut t = group();
    t.apply_group_sidebar_metadata(&json!({"totalMember":83,"memVerList":["1_0","2_0"]}));
    let mut check = RosterCheck {
        reported: Some(83),
        returned: Some(2),
        prior: None,
        view: t.presentation.member_summary(Fetch::Partial),
    };
    assert_eq!(check.finding(), Finding::Partial);
    check.view.displayed = Some(2);
    assert_eq!(check.finding(), Finding::CountMismatch);
    check.view.total = Some(2);
    assert_eq!(check.finding(), Finding::CountMismatch);
    check.reported = Some(2);
    check.returned = Some(3);
    assert_eq!(check.finding(), Finding::LoadedExceedsTotal);
    check.reported = None;
    check.prior = Some(2);
    assert_eq!(check.finding(), Finding::Unknown);
    check.view.fetch = Fetch::Stale;
    assert_eq!(check.finding(), Finding::Stale);
}

#[test]
fn sample_cannot_prove_a_partial_list_complete() {
    let mut t = group();
    t.apply_group_sidebar_metadata(
        &json!({"totalMember":2,"memVerList":["1_1"],"topMember":[{"id":"2"}]}),
    );
    assert_eq!(
        t.presentation.member_summary(Fetch::Idle).coverage,
        Coverage::Partial
    );
}

#[test]
fn a_full_version_map_must_not_expand_an_explicit_list() {
    for list in [json!([]), json!(["7_1", "7_2"])] {
        let mut t = group();
        let phase = t.apply_roster(
            GroupRoster::parse(&json!({
                "totalMember":2,"memVerList":list,"memberVerMap":{"7":1,"8":2},
            }))
            .unwrap(),
        );
        assert_eq!(t.presentation.members.len(), usize::from(list != json!([])));
        assert_eq!(phase, Fetch::Partial);
    }
}

#[test]
fn conflicting_member_sources_never_prove_success_or_override_an_explicit_list() {
    let mut t = group();
    let phase = t.apply_roster(
        GroupRoster::parse(&json!({
            "totalMember":2, "memVerList":["7_1","8_1"], "memberVerMap":{"9":1,"8":2},
        }))
        .unwrap(),
    );
    assert_eq!(phase, Fetch::Partial);
    assert!(!t.presentation.members.iter().any(|m| m.id == "9"));
    t.apply_group_sidebar_metadata(&json!({
        "totalMember":0, "memVerList":[], "memberVerMap":{"8":2},
    }));
    assert!(t.presentation.members.is_empty());
    assert_eq!(t.presentation.member_count, Some(0));
    assert_eq!(
        t.presentation.member_summary(Fetch::Partial).coverage,
        Coverage::Partial
    );
}

#[test]
fn identical_sources_are_complete_and_unproven_additions_are_ignored() {
    let mut t = group();
    for (total, map, phase, loaded) in [
        (1, json!({"7":2}), Fetch::Success, 1),
        (3, json!({"7":2,"8":2}), Fetch::Partial, 1),
        (2, json!({"7":2,"0":1}), Fetch::Partial, 1),
        (2, json!({"9":2,"8":2}), Fetch::Partial, 1),
    ] {
        let data = json!({"totalMember":total,"memVerList":["7_1"],"memberVerMap":map});
        assert_eq!(t.apply_roster(GroupRoster::parse(&data).unwrap()), phase);
        assert_eq!(t.presentation.members.len(), loaded);
    }
}

#[test]
fn admin_subset_is_not_expanded_by_other_fields_or_cached_members() {
    let mut t = group();
    t.apply_group_sidebar_metadata(&json!({"totalMember":3,"memVerList":["1_1","2_1","3_1"]}));
    let subset = GroupRoster::parse(&json!({
        "totalMember":3, "memVerList":["1_1"], "adminIds":["1"],
        "memberVerMap":{"1":1,"2":1,"3":1},
        "topMember":[{"id":"1","name":"visible"},{"id":"2","name":"other"}]
    }))
    .unwrap();
    assert_eq!(
        subset.members.len(),
        1,
        "worker must only enrich listed IDs"
    );
    assert_eq!(subset.members[0].name, "visible");
    assert!(!subset.input.used_map_fallback);
    assert_eq!(t.apply_roster(subset), Fetch::Partial);
    let view = t.presentation.member_summary(Fetch::Partial);
    assert_eq!((view.loaded, view.displayed), (1, Some(3)));
    assert_eq!(view.coverage, Coverage::Partial);
    assert!(!view.label().contains("lỗi"));
}

#[test]
fn explicit_empty_visible_list_does_not_republish_older_members() {
    let mut t = group();
    t.apply_group_sidebar_metadata(&json!({"totalMember":2,"memVerList":["1_1","2_1"]}));
    t.apply_group_sidebar_metadata(&json!({"totalMember":2,"memVerList":[]}));
    assert!(t.presentation.members.is_empty());
    assert_eq!(t.presentation.member_count, Some(2));
    assert_eq!(
        t.presentation.member_summary(Fetch::Partial).coverage,
        Coverage::Partial
    );
}

#[test]
fn malformed_list_is_not_an_invitation_to_enumerate_profiles() {
    assert!(GroupRoster::parse(&json!({
        "memVerList":"bad","memberVerMap":{"1":1},"topMember":[{"id":"2"}]
    }))
    .is_none());
}

#[test]
fn an_empty_visible_list_survives_a_thread_refresh_merge() {
    let mut t = group();
    t.apply_group_sidebar_metadata(&json!({"totalMember":2,"memVerList":["1_1","2_1"]}));
    let mut incoming = group();
    incoming.apply_group_sidebar_metadata(&json!({"totalMember":2,"memVerList":[]}));
    merge_thread_into(&mut t, incoming, false);
    assert!(t.presentation.members.is_empty());
    assert_eq!(t.presentation.member_count, Some(2));
}

#[test]
fn empty_list_disagreement_is_partial_not_a_confirmed_empty_group() {
    for (map, finding) in [
        (json!({"2":1}), Finding::Partial),
        (json!({}), Finding::Consistent),
    ] {
        let mut t = group();
        let data = GroupRoster::parse(&json!({
            "totalMember":0, "memVerList":[], "memberVerMap":map
        }))
        .unwrap();
        let returned = Some(data.members.len() as u64);
        let fetch = t.apply_roster(data);
        let check = RosterCheck {
            reported: Some(0),
            returned,
            prior: None,
            view: t.presentation.member_summary(fetch),
        };
        assert_eq!(check.finding(), finding);
    }
}

#[test]
fn startup_ingest_preserves_an_explicit_empty_view_but_not_a_process_revision() {
    use zalo_rust::store::MessageStore;
    let mut t = group();
    t.apply_group_sidebar_metadata(&json!({"totalMember":2,"memVerList":[]}));
    let bytes = serde_json::to_vec(&vec![t]).unwrap();
    let mut db = MessageStore::open(":memory:").unwrap();
    let mut restored = db.ingest_startup_snapshot(&bytes[..]).unwrap().remove(0);
    assert_eq!(restored.presentation.roster_revision, 0);
    assert!(restored.presentation.roster_empty_view);
    assert!(restored.presentation.members.is_empty());
    assert_eq!(restored.presentation.member_count, Some(2));
    restored.apply_group_sidebar_metadata(&json!({"totalMember":2,"memVerList":["7_2"]}));
    assert!(!restored.presentation.roster_empty_view);
    assert_eq!(restored.presentation.members.len(), 1);
}
