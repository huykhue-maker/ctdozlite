use super::*;
use tokio::io::{AsyncReadExt, AsyncWriteExt};

#[tokio::test]
async fn background_http_respects_retry_and_retired_credentials() {
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let url = format!("http://{}/", listener.local_addr().unwrap());
    let mut session = Session::new(false, false, false).unwrap();
    session.http = Client::builder().no_proxy().build().unwrap();
    let previous = session.clone();
    let server = tokio::spawn(async move {
        let (mut stream, _) = listener.accept().await.unwrap();
        let mut buffer = [0; 4096];
        assert!(stream.read(&mut buffer).await.unwrap() > 0);
        stream
            .write_all(
                b"HTTP/1.1 429 Too Many Requests\r\nRetry-After: 90\r\nContent-Length: 0\r\n\r\n",
            )
            .await
            .unwrap();
        assert!(
            tokio::time::timeout(std::time::Duration::from_millis(150), listener.accept())
                .await
                .is_err()
        );
    });
    assert!(session
        .get_background(&url)
        .await
        .unwrap_err()
        .is::<BackgroundDeferred>());
    assert!(previous.background.borrow().remaining() > std::time::Duration::from_secs(85));
    assert!(previous
        .get_background(&url)
        .await
        .unwrap_err()
        .is::<BackgroundDeferred>());
    server.await.unwrap();
    session.set_zpw_sek("synthetic-rotated-credential".into());
    assert!(!previous.same_background_session(&session));
    assert!(!previous.background_allowed());
    assert!(session.background_allowed());
}

#[test]
fn server_date_and_default_retry_delays_are_respected() {
    use std::time::Duration;
    let date = (chrono::Utc::now() + chrono::Duration::seconds(300))
        .format("%a, %d %b %Y %H:%M:%S GMT")
        .to_string();
    assert!(
        BackgroundAccess::from_http(503, Some(&date))
            .unwrap()
            .remaining()
            > Duration::from_secs(295)
    );
    assert!(BackgroundAccess::from_http(429, None).unwrap().remaining() > Duration::from_secs(29));
    assert!(BackgroundAccess::from_http(503, None).is_none());
}

#[tokio::test]
async fn read_refusal_and_ambiguous_mutation_do_not_fail_over() {
    use std::time::Duration;

    for is_mutation in [false, true] {
        let first = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let alternate = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
        let (mut session, method) = (
            Session::new(false, false, false).unwrap(),
            if is_mutation { "POST" } else { "GET" },
        );
        session.http = Client::builder()
            .no_proxy()
            .timeout(Duration::from_millis(500))
            .build()
            .unwrap();
        session.domains.profile = format!("http://{}", alternate.local_addr().unwrap());
        session.domains.remember_winner(
            "profile",
            &format!("http://{}", first.local_addr().unwrap()),
        );
        let server = tokio::spawn(async move {
            let (mut stream, _) = first.accept().await.unwrap();
            let mut request = Vec::new();
            loop {
                let mut buffer = [0; 512];
                let count = stream.read(&mut buffer).await.unwrap();
                assert!(count > 0);
                request.extend_from_slice(&buffer[..count]);
                if request.windows(4).any(|part| part == b"\r\n\r\n") {
                    break;
                }
            }
            assert!(request.starts_with(method.as_bytes()));
            if is_mutation {
                // Let the caller time out after the server received the request.
                tokio::time::sleep(Duration::from_millis(600)).await;
            } else {
                stream
                    .write_all(b"HTTP/1.1 403 Forbidden\r\nContent-Length: 9\r\n\r\ntimed out")
                    .await
                    .unwrap();
            }
            assert!(
                tokio::time::timeout(Duration::from_millis(150), alternate.accept())
                    .await
                    .is_err()
            );
        });
        let result = if is_mutation {
            session
                .post_endpoint_form("profile", "/fixture", "synthetic=1".into())
                .await
        } else {
            session.get_endpoint("profile", "/fixture").await
        };
        let error = result.unwrap_err();
        if is_mutation {
            assert!(error
                .downcast_ref::<reqwest::Error>()
                .is_some_and(reqwest::Error::is_timeout));
        } else {
            assert_eq!(error.to_string(), "HTTP 403 Forbidden");
        }
        server.await.unwrap();
    }
}

#[tokio::test]
async fn read_can_still_fail_over_after_an_explicit_not_found() {
    use std::time::Duration;

    let first = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let second = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let first_host = format!("http://{}", first.local_addr().unwrap());
    let second_host = format!("http://{}", second.local_addr().unwrap());

    let mut session = Session::new(false, false, false).unwrap();
    session.http = Client::builder()
        .no_proxy()
        .timeout(Duration::from_secs(2))
        .build()
        .unwrap();
    session.domains.profile = second_host.clone();
    session.domains.remember_winner("profile", &first_host);

    let server = tokio::spawn(async move {
        for (listener, response) in [
            (
                first,
                b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\n\r\n".as_slice(),
            ),
            (
                second,
                b"HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\n{}".as_slice(),
            ),
        ] {
            let (mut stream, _) = tokio::time::timeout(Duration::from_secs(2), listener.accept())
                .await
                .unwrap()
                .unwrap();
            let mut request = [0; 4096];
            let count = stream.read(&mut request).await.unwrap();
            assert!(request[..count].starts_with(b"GET "));
            stream.write_all(response).await.unwrap();
        }
    });
    assert_eq!(
        session.get_endpoint("profile", "/fixture").await.unwrap(),
        serde_json::json!({})
    );
    server.await.unwrap();
    assert_eq!(session.domains.candidates("profile")[0], second_host);
}
