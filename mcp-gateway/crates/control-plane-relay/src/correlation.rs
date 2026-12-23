//! Generic request/response correlation — port of `awaitCorrelated`
//! (`worker/src/server/registry.ts:246-265`). Used both for `rpc_request`/`rpc_response`
//! (30000ms timeout, keyed by `request_id`) and `session_init`/`session_init_ack` (10000ms
//! timeout, keyed by `session_id`) — see `relay.rs`.
//!
//! There is no per-agent request queue: concurrent in-flight requests to the same agent are
//! supported, because correlation is purely by key (`request_id`/`session_id`), not by
//! connection (checklist #11).

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::oneshot;

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum CorrelationError {
    #[error("timed out waiting for a correlated response")]
    Timeout,
}

/// Generic correlation table keyed by `String` (a `request_id` or `session_id`), holding one
/// pending resolver per in-flight call.
#[derive(Clone)]
pub struct CorrelationTable<T> {
    inner: Arc<Mutex<HashMap<String, oneshot::Sender<T>>>>,
}

impl<T> Default for CorrelationTable<T> {
    fn default() -> Self {
        Self {
            inner: Arc::new(Mutex::new(HashMap::new())),
        }
    }
}

impl<T: Send + 'static> CorrelationTable<T> {
    pub fn new() -> Self {
        Self::default()
    }

    /// Port of `awaitCorrelated`: registers a pending resolver for `key`, invokes `send` (the
    /// side effect that actually dispatches the request over the WS), then waits up to
    /// `timeout` for [`CorrelationTable::resolve`] to be called elsewhere with a matching key.
    ///
    /// On timeout the pending entry is removed and `Err(CorrelationError::Timeout)` is
    /// returned — mirrors `registry.ts`'s `if (registry.delete(key)) reject(...)`. A `resolve`
    /// call that arrives after the entry was already removed (because it timed out, or because
    /// it was never registered) is a silent no-op, matching the TS "late response discarded
    /// silently" behavior (checklist #6) — no panic, no error log.
    pub async fn await_correlated<F>(
        &self,
        key: String,
        timeout: Duration,
        send: F,
    ) -> Result<T, CorrelationError>
    where
        F: FnOnce(),
    {
        let (tx, rx) = oneshot::channel::<T>();
        self.inner.lock().unwrap().insert(key.clone(), tx);

        send();

        match tokio::time::timeout(timeout, rx).await {
            Ok(Ok(value)) => Ok(value),
            // Either branch means we must stop waiting: remove the (now-stale) entry so a
            // subsequent `resolve` for this key is the silent-drop no-op described above.
            Ok(Err(_)) | Err(_) => {
                self.inner.lock().unwrap().remove(&key);
                Err(CorrelationError::Timeout)
            }
        }
    }

    /// Port of `pendingRequests.get(id)?.(envelope)` / `pendingSessionInits.get(id)?.(envelope)`
    /// (`registry.ts:86,92`): resolves the pending call for `key`, if one is still registered.
    /// Silently does nothing if `key` was never registered or already timed out and was
    /// removed — this is the "late response" case and must never panic or log.
    pub fn resolve(&self, key: &str, value: T) {
        if let Some(tx) = self.inner.lock().unwrap().remove(key) {
            // `Err` here means the awaiting side already timed out and dropped its receiver
            // between the lock release in `await_correlated`'s timeout branch and this call —
            // same "late response discarded silently" contract, just a narrower race window.
            let _ = tx.send(value);
        }
    }

    /// Number of pending (not yet resolved/timed out) correlated calls. Test-only introspection.
    #[cfg(test)]
    fn pending_count(&self) -> usize {
        self.inner.lock().unwrap().len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicBool, Ordering};

    #[tokio::test]
    async fn resolves_with_the_value_passed_to_resolve_for_the_same_key() {
        let table: CorrelationTable<&'static str> = CorrelationTable::new();
        let table_for_resolver = table.clone();

        let send_called = AtomicBool::new(false);
        let result = table
            .await_correlated("req-1".to_string(), Duration::from_secs(5), || {
                send_called.store(true, Ordering::SeqCst);
                table_for_resolver.resolve("req-1", "pong");
            })
            .await;

        assert!(send_called.load(Ordering::SeqCst));
        assert_eq!(result, Ok("pong"));
    }

    /// Core correlation-timeout contract: a request that times out returns a timeout error, and
    /// the pending entry is actually removed from the table (so a later `resolve` for the same
    /// key is a silent no-op rather than resurrecting a dead call).
    #[tokio::test]
    async fn times_out_and_removes_the_pending_entry() {
        let table: CorrelationTable<&'static str> = CorrelationTable::new();

        let result = table
            .await_correlated("req-1".to_string(), Duration::from_millis(20), || {
                // Deliberately never resolve — simulates an agent that never responds.
            })
            .await;

        assert_eq!(result, Err(CorrelationError::Timeout));
        assert_eq!(table.pending_count(), 0);
    }

    /// A response that arrives after the entry already timed out and was removed must be
    /// dropped silently — no panic.
    #[tokio::test]
    async fn a_late_resolve_after_timeout_is_a_silent_no_op() {
        let table: CorrelationTable<&'static str> = CorrelationTable::new();

        let result = table
            .await_correlated("req-1".to_string(), Duration::from_millis(20), || {})
            .await;
        assert_eq!(result, Err(CorrelationError::Timeout));

        // Must not panic, even though "req-1" is no longer registered.
        table.resolve("req-1", "too-late");
        assert_eq!(table.pending_count(), 0);
    }

    #[tokio::test]
    async fn resolving_an_unknown_key_is_a_silent_no_op() {
        let table: CorrelationTable<&'static str> = CorrelationTable::new();
        // Must not panic.
        table.resolve("never-registered", "ignored");
        assert_eq!(table.pending_count(), 0);
    }

    /// No per-agent queue: two concurrent in-flight correlated calls with different keys must
    /// both resolve independently (checklist #11).
    #[tokio::test]
    async fn supports_concurrent_in_flight_calls_with_different_keys() {
        let table: CorrelationTable<&'static str> = CorrelationTable::new();
        let t1 = table.clone();
        let t2 = table.clone();

        let fut_a = table.await_correlated("a".to_string(), Duration::from_secs(5), move || {
            t1.resolve("a", "A");
        });
        let fut_b = table.await_correlated("b".to_string(), Duration::from_secs(5), move || {
            t2.resolve("b", "B");
        });

        let (result_a, result_b) = tokio::join!(fut_a, fut_b);
        assert_eq!(result_a, Ok("A"));
        assert_eq!(result_b, Ok("B"));
    }
}
