use super::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::time::timeout;

const DEADLINE: Duration = Duration::from_secs(5);

fn local_session(listener: &TcpListener) -> Session {
    let mut session = Session::new(false, false, false).unwrap();
    session.domains.ws = vec![format!("ws://{}", listener.local_addr().unwrap())];
    session
}

#[test]
fn allowed_hosts_require_tls_and_a_service_domain_boundary() {
    assert!(allowed_socket_endpoint("wss://ws1-msg.chat.zalo.me/"));
    assert!(allowed_socket_endpoint("wss://ws2.zaloapp.com/"));
    for url in [
        "ws://ws1-msg.chat.zalo.me/",
        "wss://ws1-msg.chat.zalo.me.example.org/",
        "wss://evilzalo.me/",
        "wss://fake@zalo.me/",
        "wss://zalo.me/#fragment",
    ] {
        assert!(!allowed_socket_endpoint(url), "{url}");
    }
}

async fn expect_handshake_policy(status: &str, headers: &str) -> BackgroundAccess {
    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let session = local_session(&listener);
    let mut policy = session.background.subscribe();
    let receiver = spawn_passive(session);
    let (mut stream, _) = timeout(DEADLINE, listener.accept()).await.unwrap().unwrap();
    let mut request = [0; 4096];
    assert!(stream.read(&mut request).await.unwrap() > 0);
    stream
        .write_all(format!("HTTP/1.1 {status}\r\n{headers}Content-Length: 0\r\n\r\n").as_bytes())
        .await
        .unwrap();
    timeout(DEADLINE, policy.changed()).await.unwrap().unwrap();
    reconnect_after_resume();
    assert!(timeout(Duration::from_millis(150), listener.accept())
        .await
        .is_err());
    drop(receiver);
    let value = *policy.borrow_and_update();
    value
}

#[tokio::test]
async fn reconnect_uses_saved_cursor_and_respects_denial_and_cooldown() {
    assert_eq!(
        expect_handshake_policy("401 Unauthorized", "").await,
        BackgroundAccess::AuthenticationRequired
    );
    assert_eq!(
        expect_handshake_policy("403 Forbidden", "").await,
        BackgroundAccess::AccessRefused
    );
    let pause = expect_handshake_policy("429 Too Many Requests", "Retry-After: 120\r\n").await;
    assert!(pause.remaining() > Duration::from_secs(115));

    let listener = TcpListener::bind("127.0.0.1:0").await.unwrap();
    let session = local_session(&listener);
    let mut policy = session.background.subscribe();
    let mut events = spawn(session);
    let (stream, _) = timeout(DEADLINE, listener.accept()).await.unwrap().unwrap();
    let mut ws = timeout(DEADLINE, tokio_tungstenite::accept_async(stream))
        .await
        .unwrap()
        .unwrap();
    assert!(!send_ws_frame(CMD_SYNC_REQUEST, 0, 1, None));
    let auth = json!({"data": json!({"error_code":0,"data":{"ctrl_qCmds":[{"cmd":603,"subCmd":1}]}}).to_string()});
    let auth_frame = encode_frame(CMD_AUTHEN, 0, 1, Some(&auth));
    for _ in 0..2 {
        ws.send(Message::Binary(auth_frame.clone().into()))
            .await
            .unwrap();
    }
    let first = timeout(DEADLINE, ws.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    assert_eq!(decode_frame(&first.into_data()).unwrap().3["first"], true);
    assert!(timeout(Duration::from_millis(100), ws.next())
        .await
        .is_err());
    let cursor = json!({"data":{"lastActionId":"42"}});
    ws.send(Message::Binary(
        encode_frame(CMD_CTRL_PULL_CTRL, 1, 1, Some(&cursor)).into(),
    ))
    .await
    .unwrap();
    assert_eq!(
        timeout(DEADLINE, events.recv()).await.unwrap().unwrap().cmd,
        CMD_AUTHEN
    );
    assert_eq!(
        timeout(DEADLINE, events.recv()).await.unwrap().unwrap().cmd,
        CMD_CTRL_PULL_CTRL
    );

    // A rejected control page must neither move the cursor nor break other queues.
    let invalid = json!({"data":{"controls":"broken","lastActionId":"99","more":1}});
    let direct = json!({"data":{"lastActionId":"7"}});
    for (cmd, payload) in [
        (CMD_CTRL_PULL_CTRL, &invalid),
        (CMD_CTRL_PULL_CTRL, &invalid),
        (CMD_PUSH_MSG_1_1, &direct),
    ] {
        ws.send(Message::Binary(encode_frame(cmd, 1, 1, Some(payload)).into()))
            .await
            .unwrap();
    }
    let next_event = timeout(DEADLINE, events.recv())
        .await
        .expect("a held page disconnected the live stream")
        .unwrap();
    assert_eq!(next_event.cmd, CMD_PUSH_MSG_1_1);
    assert_eq!(next_event.payload, direct);
    assert!(timeout(Duration::from_millis(100), ws.next()).await.is_err());

    reconnect_after_resume();
    let (stream, _) = timeout(DEADLINE, listener.accept()).await.unwrap().unwrap();
    let mut ws = timeout(DEADLINE, tokio_tungstenite::accept_async(stream))
        .await
        .unwrap()
        .unwrap();
    ws.send(Message::Binary(auth_frame.into())).await.unwrap();
    let next = timeout(DEADLINE, ws.next())
        .await
        .unwrap()
        .unwrap()
        .unwrap();
    let body = decode_frame(&next.into_data()).unwrap().3;
    assert_eq!(body["first"], false);
    assert_eq!(body["lastId"], "42");

    let refused = json!({"data": "{\"error_code\":600}"});
    ws.send(Message::Binary(
        encode_frame(CMD_AUTHEN, 0, 1, Some(&refused)).into(),
    ))
    .await
    .unwrap();
    timeout(DEADLINE, policy.changed()).await.unwrap().unwrap();
    assert_eq!(*policy.borrow(), BackgroundAccess::AuthenticationRequired);
    reconnect_after_resume();
    assert!(timeout(Duration::from_millis(150), listener.accept())
        .await
        .is_err());
    assert!(!send_ws_frame(CMD_SYNC_REQUEST, 0, 1, None));

    // Keep this in the same test so active socket ownership is never shared by fixtures.
    let generation = {
        let mut slot = WS_OUTBOUND.lock().unwrap();
        slot.generation = slot.generation.wrapping_add(1);
        clear_active_outbound(&mut slot);
        slot.generation
    };
    let (stale_sender, _stale_receiver) = mpsc::channel(1);
    let stale = ActiveConnGuard {
        generation: generation.wrapping_sub(1),
        sender: stale_sender,
    };
    stale.publish();
    assert!(!is_connected());

    let (sender, _receiver) = mpsc::channel(MAX_ACTIVE_OUTBOUND);
    let active = ActiveConnGuard { generation, sender };
    active.publish();
    assert!(is_connected());
    for _ in 0..MAX_ACTIVE_OUTBOUND {
        assert!(send_ws_frame(CMD_SYNC_REQUEST, 0, 1, None));
    }
    assert_eq!(outbound_queue_depth(), Some(MAX_ACTIVE_OUTBOUND));
    assert!(!send_ws_frame(CMD_SYNC_REQUEST, 0, 1, None));
    drop(stale);
    assert!(is_connected());
    drop(active);
    assert!(!is_connected());
}
