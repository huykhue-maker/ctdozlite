//! Synthetic visibility snapshots, 2026-12-14. No service or account required.
use serde_json::json;
use zalo_rust::chat::{
    merge_thread_into,
    roster::{Coverage, Fetch, GroupRoster},
    Thread,
};

fn group() -> Thread {
    Thread {
        id: "fixture-group".into(),
        is_group: true,
        ..Default::default()
    }
}

fn populated() -> Thread {
    let mut t = group();
    t.apply_group_sidebar_metadata(&json!({"totalMember":2,"memVerList":["1_1","2_1"]}));
    t.avatar = Some("multi:2;A|https://example.invalid/a;B|https://example.invalid/b".into());
    t
}

#[test]
fn conflicting_zero_and_explicit_empty_list_do_not_republish_cached_members() {
    let mut t = populated();
    let data = GroupRoster::parse(&json!({
        "totalMember":0, "memVerList":[], "memberVerMap":{"2":1}
    }))
    .unwrap();
    assert_eq!(t.apply_roster(data), Fetch::Partial);
    assert!(t.presentation.members.is_empty());
    assert_eq!(t.presentation.member_count, Some(0));
    assert_ne!(
        t.presentation.member_summary(Fetch::Partial).coverage,
        Coverage::Complete
    );
}

#[test]
fn no_valid_ids_in_explicit_list_means_no_cached_suggestions() {
    for response in [
        json!({"totalMember":2,"memVerList":["0_1","-1_2",false]}),
        json!({"memVerList":["_0",null],"topMember":[{"id":"2"}]}),
    ] {
        let mut t = populated();
        t.apply_group_sidebar_metadata(&response);
        assert!(t.presentation.members.is_empty());
        assert_eq!(t.presentation.member_count, Some(2));
        assert!(!t.presentation.roster_complete);
    }
}

#[test]
fn absent_or_wrong_type_is_not_a_successful_empty_response() {
    let mut t = populated();
    let before = t.avatar.clone();
    for response in [
        json!({}),
        json!({"totalMember":2}),
        json!({"memVerList":false,"memberVerMap":{"3":1}}),
    ] {
        t.apply_group_sidebar_metadata(&response);
        assert_eq!(t.presentation.members.len(), 2);
        assert_eq!(t.avatar, before);
    }
}

#[test]
fn narrower_roster_drops_stale_composite_even_when_a_delayed_page_arrives() {
    let mut t = populated();
    let old = t.clone();
    t.apply_group_sidebar_metadata(&json!({"totalMember":2,"memVerList":["1_2"]}));
    assert!(t.avatar.is_none());
    merge_thread_into(&mut t, old, false);
    assert_eq!(t.presentation.members.len(), 1);
    assert!(t.avatar.is_none());
}

#[test]
fn equal_length_replacement_does_not_keep_the_old_composite() {
    let mut t = populated();
    t.apply_group_sidebar_metadata(&json!({"memVerList":["1_1","3_1"]}));
    assert!(t.avatar.is_none());
}

#[test]
fn narrowing_does_not_remove_a_custom_group_image() {
    let mut t = populated();
    t.avatar = Some("https://example.invalid/group".into());
    t.apply_group_sidebar_metadata(&json!({"memVerList":[]}));
    assert_eq!(t.avatar.as_deref(), Some("https://example.invalid/group"));
}

#[test]
fn merging_empty_visible_roster_without_total_keeps_verified_count() {
    let mut t = populated();
    let mut newer = group();
    newer.apply_group_sidebar_metadata(&json!({"memVerList":["_0"]}));
    merge_thread_into(&mut t, newer, false);
    assert!(t.presentation.members.is_empty());
    assert_eq!(t.presentation.member_count, Some(2));
    assert!(t.avatar.is_none());
}

#[test]
fn fresh_composite_cannot_replace_a_custom_group_image() {
    let mut t = populated();
    t.avatar = Some("https://example.invalid/group".into());
    merge_thread_into(&mut t, populated(), false);
    assert_eq!(t.avatar.as_deref(), Some("https://example.invalid/group"));
}

#[test]
fn unchanged_members_can_keep_the_composite_on_refresh() {
    let mut t = populated();
    let before = t.avatar.clone();
    t.apply_group_sidebar_metadata(&json!({"totalMember":2,"memVerList":["2_2","1_2"]}));
    assert_eq!(t.avatar, before);
}

#[test]
fn restored_views_ignore_undated_pages_but_accept_new_live_rosters() {
    for list in [json!([]), json!(["1_1"])] {
        let mut t = populated();
        t.apply_group_sidebar_metadata(&json!({"totalMember":2,"memVerList":list}));
        let restore = |thread: &Thread| -> Thread {
            let snapshot = serde_json::to_value(thread).unwrap();
            assert!(snapshot["presentation"].get("roster_revision").is_none());
            serde_json::from_value(snapshot).unwrap()
        };
        let mut restored = restore(&t);
        assert_eq!(restored.presentation.roster_revision, 0);
        assert_eq!(restored.presentation.roster_empty_view, list == json!([]));
        merge_thread_into(&mut restored, restore(&populated()), false);
        assert_eq!(
            restored.presentation.members.len(),
            t.presentation.members.len()
        );
        assert!(restored.avatar.is_none());
        merge_thread_into(&mut restored, populated(), false);
        assert_eq!(restored.presentation.members.len(), 2);
        assert!(!restored.presentation.roster_empty_view);
        assert!(restored.avatar.is_some());
    }
}
