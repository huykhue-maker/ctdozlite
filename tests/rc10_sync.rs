//! RC.10 synthetic control and request regressions, no live service.
use serde_json::json;
use zalo_rust::chat::MobileSyncControlEvent as Event;
use zalo_rust::{chat, socket};

fn batch() -> serde_json::Value {
    json!({"actionId":"87","content":{"act_type":"transfer_sync2","act":"upload_batch",
        "data":{"syncId":"fixture","msgUrl":"synthetic","batchType":1,"isLast":1}}})
}

#[test]
fn nested_control_and_cursor_are_consumed_together() {
    let input = json!({"data":{"data":{"controls":[batch()],"lastActionId":"88"}}});
    assert_eq!(chat::extract_mobile_sync_controls(&input["data"]).len(), 1);
    assert_eq!(
        socket::extract_queue_cursor(603, 1, &input),
        Some(json!("88"))
    );
    let mut poll = chat::PollState::default();
    poll.update_from_response(&input);
    assert_eq!(poll.last_action_id, "88");
}

#[test]
fn cursor_is_held_on_unreadable_sync_or_conflicting_envelopes() {
    for data in [
        json!({"lastActionId":"99","data":{"controls":[batch()]},"controls":[batch()]}),
        json!({"lastActionId":"99","controls":[{"act_type":"transfer_sync2","act":"upload_batch","data":"{"}]}),
        json!({"lastActionId":"99","data":{"controls":"broken"}}),
    ] {
        let input = json!({"data":data});
        assert_eq!(socket::extract_queue_cursor(603, 1, &input), None);
        let mut poll = chat::PollState::default();
        let before = poll.last_action_id.clone();
        poll.update_from_response(&input);
        assert_eq!(poll.last_action_id, before);
    }
}

#[test]
fn missing_correlation_is_not_invented() {
    let mut v = batch();
    v["content"]["data"]
        .as_object_mut()
        .unwrap()
        .remove("syncId");
    assert!(!matches!(chat::extract_mobile_sync_controls(&v).as_slice(),
        [Event::SyncV2Batch{sync_id,..}] if !sync_id.is_empty()));
}

async fn refused(v2: bool, reply: &'static str) -> usize {
    use tokio::io::{AsyncReadExt, AsyncWriteExt};
    use zalo_rust::session::Session;
    let server = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let mut s = Session::new(false, false, false).unwrap();
    s.http = reqwest::Client::builder().no_proxy().build().unwrap();
    s.domains.file = format!("http://{}", server.local_addr().unwrap());
    s.login = Some(Default::default());
    s.secret_key = Some(vec![1; 32]);
    let task = tokio::spawn(async move {
        let mut count = 0;
        while let Ok(Ok((mut stream, _))) =
            tokio::time::timeout(std::time::Duration::from_millis(300), server.accept()).await
        {
            let mut buf = [0; 4096];
            if stream.read(&mut buf).await.unwrap() == 0 {
                break;
            }
            if count == 0 {
                assert!(buf.starts_with(b"GET "));
            }
            count += 1;
            stream.write_all(reply.as_bytes()).await.unwrap();
        }
        count
    });
    let result = if v2 {
        chat::request_phone_sync_v2_http(&s, "test", &json!({})).await
    } else {
        chat::request_phone_sync(&s, "synthetic").await
    };
    assert!(result.is_err());
    task.await.unwrap()
}

#[tokio::test]
async fn refusal_does_not_dispatch_another_sync_request() {
    for v2 in [false, true] {
        for reply in [
            "HTTP/1.1 403 Forbidden\r\nConnection: close\r\nContent-Length: 0\r\n\r\n",
            "HTTP/1.1 200 OK\r\nConnection: close\r\nContent-Length: 18\r\n\r\n{\"error_code\":429}",
        ] {assert_eq!(refused(v2,reply).await,1);}
    }
}

#[test]
fn correlated_controls_preserve_id_and_reject_conflicts() {
    let mut item = batch();
    item["content"]["syncId"] = json!("other");
    assert!(chat::extract_mobile_sync_controls(&item).is_empty());
    item["content"]["syncId"] = json!("fixture");
    let page = json!({"data":{"lastActionId":"900","data":{"controls":[item]}}});
    let events = zalo_rust::call::decode_polled_control_events(&page, false, 0);
    assert!(
        matches!(events.sync.as_slice(),[Event::SyncV2Batch{sync_id,..}] if sync_id=="fixture")
    );
    assert!(
        zalo_rust::call::decode_polled_control_events(&page, true, 0)
            .sync
            .is_empty()
    );
    let mut state = zalo_rust::call::CtrlPollState::default();
    state.update_from_response(&page);
    assert_eq!(state.last_action_id, "900");
    assert_eq!(
        socket::extract_queue_cursor(603, 1, &page),
        Some(json!("900"))
    );
}

#[test]
fn cursor_does_not_skip_uncorrelated_final_batch() {
    let mut v = batch();
    v["content"]["data"]
        .as_object_mut()
        .unwrap()
        .remove("syncId");
    let page = json!({"data":{"lastActionId":"90","data":{"controls":[v]}}});
    assert_eq!(socket::extract_queue_cursor(603, 1, &page), None);
}

#[test]
fn v2_tagged_or_mixed_packages_never_reach_the_v1_importer() {
    let mut package = json!({"act_type":"syncmsgmb","act":"syncmsg_info",
        "data":{"url":"fixture","encrypted_key":"synthetic"}});
    assert!(matches!(
        chat::extract_mobile_sync_controls(&package).as_slice(),
        [Event::BackupReady { .. }]
    ));
    let mut mixed = package.clone();
    mixed["data"]["syncId"] = json!("other-attempt");
    package["act_type"] = json!("transfer_sync2");
    let accepted: Vec<_> = [package, mixed]
        .iter()
        .map(|item| {
            matches!(
                chat::extract_mobile_sync_controls(item).as_slice(),
                [Event::BackupReady { .. }]
            )
        })
        .collect();
    assert_eq!(accepted, [false, false]);
}
