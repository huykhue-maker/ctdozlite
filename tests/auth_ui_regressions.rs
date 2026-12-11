use zalo_rust::login::authentication_failure_message;

#[test]
fn gui_never_echoes_authentication_failure_context() {
    let error = anyhow::anyhow!(
        "request failed for https://fixture.invalid/?imei=test-device&token=fixture-token"
    );
    assert_eq!(
        authentication_failure_message(&error, "Tạo mã QR thất bại"),
        "Tạo mã QR thất bại"
    );
}

#[test]
fn malformed_request_uses_static_fallback() {
    let network = reqwest::Client::new().get("not a URL").build().unwrap_err();
    let error = anyhow::Error::new(network).context("fixture-request-context");
    assert_eq!(
        authentication_failure_message(&error, "Tạo mã QR thất bại"),
        "Tạo mã QR thất bại"
    );
}
