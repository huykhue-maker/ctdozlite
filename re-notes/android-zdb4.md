# Android Sync V1 container, 2026-12-13

The RC.10 preview reported the first seven bytes after the existing V1
decryption step as `5A 44 42 34 2E 30 02` in the user's error screenshot.
The reader introduced in bd9a678 accepts only `5A 44 42 34 2E 30 00`.
There is no evidence for the meaning of byte 6 or other values. The new
reader accepts these two prefixes only. The existing 14-byte header, big
endian directory and XZ layout are hypotheses for the second prefix, checked
before staging. No changes to requests, keys, encryption or signing.

Offline coverage in `tests/sync_v1_key_regressions.rs` uses a synthetic
ChatContent SQLite file in an XZ archive with the second prefix. It checks
direct chat discovery after reopening the destination and duplicate handling
on reimport. It does not simulate a real device or server ID mapping.
On a test account, request sync once from Android, check a known direct
message after reopening and verify a repeat import does not duplicate it.
Record only the result and failure stage. No real payload was examined.
