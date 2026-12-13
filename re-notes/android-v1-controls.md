# Android V1 control delivery, 2026-12-13

The sanitized observation in HANDOVER.md at 3954fc88 records a package
failure before the manual request and two matching transfer failures after
fallback. It does not identify the producer of the early package or explain
the server error. No new payload or phone capture is available.

The existing parser exposes no request identifier on syncmsg_info. A V1
transfer_error matches the PC name and persistent public key. Neither is a
per-attempt identifier. Bind work to the local receiver at dispatch. Ignore
unscoped packages without consuming their URL. A replay first received
during a later attempt with the same identity can still be ambiguous.
Preserve syncId and the transfer_sync2 origin on feedback so a V2 rejection
cannot terminate V1. A busy hint does not establish user confirmation.

The existing clean_sync implementation calls delete_snapshot_mobile_msg.
Only report a completed download after a successful import. The request
owner performs cleanup once, never from a late importer. Use the existing
cancellation path for an unsuccessful transfer. Request construction,
RSA identity, signing, V2 probe order and timeout durations are unchanged.
These are local ownership rules, not verified server behavior.

Offline fixtures in tests/sync_protocol_regressions.rs cover duplicate
transfer failures, stale callbacks, cancellation, retry and V2 feedback.
On an authorized Android test device, check the actual confirmation prompt,
verify one known direct message after restart and sync again to check for
duplicates. Record fixed event names only.

The RC.10 synthetic loopback test in tests/rc10_sync.rs observed two
requests for one refused V1 initiation on d36f249. Both sync initiators
used GET as a mutation, then retried even on explicit business refusals.
Send that GET once to the selected file service. There is no verified
idempotency contract for another GET or POST. Keep the original signing,
parameters and encryption. Verify device interaction separately.

The synthetic mixed-envelope regression also covers syncmsg_info tagged
as transfer_sync2 or carrying syncId. These controls cannot be bound to a
V1 request. Reject them before the backup registry and keep the cursor
on the unreadable page. This is a local ambiguity check, with no evidence
that a device actually sends either combination.

Windows local validation on c5a48ca, 2026-12-13. A tester accepted on
Android and still saw preparation when the desktop timed out after 90 s.
The filtered log showed V1 accepted, missing correlation, confirmation
timeout and no new package. This does not identify the exact control.
V1 has no production path from unscoped positive feedback to Confirmed.
The local trial permits one passive 180 s package wait from the first
such hint inside the initial 90 s. Duplicate hints cannot extend it.
The request remains Waiting. No additional network request is sent,
and rejection, cancellation and package validation keep their semantics.
Verify the wait marker and a later package on an authorized device.
