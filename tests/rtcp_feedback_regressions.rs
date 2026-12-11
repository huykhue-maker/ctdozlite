use zalo_rust::voip_log::{describe_rtcp, Via, WireLog};

const RECEIVER_REPORT: [u8; 8] = [0x80, 201, 0, 1, 0, 0, 0, 1];
const PLI: [u8; 12] = [0x81, 206, 0, 2, 0, 0, 0, 2, 0, 0, 0, 1];
const FIR: [u8; 20] = [
    0x84, 206, 0, 4, 0, 0, 0, 2, 0, 0, 0, 1, 0, 0, 0, 1, 1, 0, 0, 0,
];

#[test]
fn feedback_detection_agrees_with_diagnostics_on_compound_reports() {
    let mut log = WireLog::new();
    let compound = [RECEIVER_REPORT.as_slice(), PLI.as_slice()].concat();
    let invalid = [0, 201, 0, 0, 0x81, 206, 0, 0];
    for (packet, expected) in [
        (RECEIVER_REPORT.as_slice(), false),
        (&compound, true),
        (FIR.as_slice(), true),
        (&invalid, false),
        (&PLI[..3], false),
    ] {
        assert_eq!(describe_rtcp(packet).1, expected);
        assert_eq!(
            log.rtcp("<", Via::RtcpSock, 0, packet.len(), "fixture", packet),
            expected
        );
    }
}

#[test]
#[cfg(feature = "lite")]
fn measure_lite_rtcp_feedback_cost() {
    use std::hint::black_box;
    use std::time::Instant;
    let packet = [RECEIVER_REPORT.as_slice(), PLI.as_slice()].concat();
    let iterations = 50_000;
    let mut log = WireLog::new();
    let started = Instant::now();
    for _ in 0..iterations {
        black_box(describe_rtcp(black_box(&packet)));
    }
    let description = started.elapsed();
    let started = Instant::now();
    for _ in 0..iterations {
        black_box(log.rtcp(
            "<",
            Via::RtcpSock,
            0,
            packet.len(),
            "fixture",
            black_box(&packet),
        ));
    }
    eprintln!(
        "rtcp_fixture iterations={iterations} description_us={} feedback_only_us={}",
        description.as_micros(),
        started.elapsed().as_micros()
    );
}
