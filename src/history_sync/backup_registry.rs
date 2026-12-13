//! Coalesce V1 deliveries from WebSocket and polling without losing retries.

use sha2::{Digest, Sha256};
use std::collections::{HashSet, VecDeque};
use std::sync::Mutex;

const CAPACITY: usize = 256;
type Fingerprint = [u8; 32];

#[derive(Default)]
struct State {
    generation: u64,
    importing: HashSet<Fingerprint>,
    imported: VecDeque<Fingerprint>,
}

/// Account-local history of pending and successful V1 imports.
/// The lock only covers admission and completion, never the import itself.
#[derive(Default)]
pub struct BackupRegistry(Mutex<State>);

/// Dropping a reservation before committing makes a redelivery eligible.
#[must_use]
pub struct BackupReservation<'a> {
    registry: &'a BackupRegistry,
    generation: u64,
    key: Fingerprint,
}

impl BackupRegistry {
    /// Reserve one non-empty URL, retaining only its digest in memory.
    pub fn reserve(&self, url: &str) -> Option<BackupReservation<'_>> {
        let url = url.trim();
        if url.is_empty() {
            return None;
        }
        let key = Sha256::digest(url.as_bytes()).into();
        let mut state = self.0.lock().ok()?;
        if state.importing.len() >= CAPACITY
            || state.imported.contains(&key)
            || !state.importing.insert(key)
        {
            return None;
        }
        Some(BackupReservation {
            registry: self,
            generation: state.generation,
            key,
        })
    }

    /// Invalidate old tasks even when the new account receives the same URL.
    pub fn reset(&self) {
        if let Ok(mut state) = self.0.lock() {
            state.generation = state.generation.wrapping_add(1);
            state.importing.clear();
            state.imported.clear();
        }
    }
}

impl BackupReservation<'_> {
    /// Mark a fully imported package as complete until eviction or account reset.
    pub fn commit(self) {
        let Ok(mut state) = self.registry.0.lock() else {
            return;
        };
        if state.generation == self.generation {
            if state.imported.len() == CAPACITY {
                state.imported.pop_front();
            }
            state.imported.push_back(self.key);
        }
    }
}

impl Drop for BackupReservation<'_> {
    fn drop(&mut self) {
        let Ok(mut state) = self.registry.0.lock() else {
            return;
        };
        if state.generation == self.generation {
            state.importing.remove(&self.key);
        }
    }
}
