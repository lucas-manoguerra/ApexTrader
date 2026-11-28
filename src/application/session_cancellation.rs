use crate::infrastructure::cancellation::AsyncCancellationSignal;
use crate::market::cancellation::CancellationToken;

/// Couples the legacy cooperative flag with a wakeable async signal for one worker session.
#[derive(Clone, Debug)]
pub struct SessionCancellation {
    cooperative: CancellationToken,
    asynchronous: AsyncCancellationSignal,
}

impl SessionCancellation {
    pub fn new() -> Self {
        Self {
            cooperative: CancellationToken::new(),
            asynchronous: AsyncCancellationSignal::new(),
        }
    }

    /// Publishes both cancellation signals as one session transition.
    pub fn cancel(&self) {
        self.cooperative.cancel();
        self.asynchronous.cancel();
    }

    pub fn is_cancelled(&self) -> bool {
        self.cooperative.is_cancelled()
    }

    /// Returns the compatibility token for existing synchronous provider contracts.
    pub fn cooperative_token(&self) -> CancellationToken {
        self.cooperative.clone()
    }

    /// Waits without polling until this session is cancelled.
    pub async fn cancelled(&self) {
        self.asynchronous.cancelled().await;
    }
}

impl Default for SessionCancellation {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;

    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("current-thread test runtime")
    }

    #[test]
    fn cancellation_before_waiting_is_observed_immediately() {
        let session = SessionCancellation::new();
        session.cancel();
        assert!(session.is_cancelled());
        assert!(session.cooperative_token().is_cancelled());
        runtime().block_on(session.cancelled());
    }

    #[test]
    fn cancellation_wakes_a_suspended_waiter() {
        let session = SessionCancellation::new();
        let canceller = session.clone();
        let thread = thread::spawn(move || {
            thread::sleep(std::time::Duration::from_millis(10));
            canceller.cancel();
        });
        runtime().block_on(session.cancelled());
        thread.join().expect("canceller thread");
        assert!(session.is_cancelled());
    }

    #[test]
    fn cancellation_racing_with_waiter_registration_is_not_lost() {
        for _ in 0..64 {
            let session = SessionCancellation::new();
            let canceller = session.clone();
            let thread = thread::spawn(move || canceller.cancel());
            runtime().block_on(session.cancelled());
            thread.join().expect("canceller thread");
            assert!(session.is_cancelled());
        }
    }

    #[test]
    fn cloned_sessions_share_only_their_own_cancellation_state() {
        let first = SessionCancellation::new();
        let first_clone = first.clone();
        let second = SessionCancellation::new();
        first_clone.cancel();
        assert!(first.is_cancelled());
        assert!(!second.is_cancelled());
        assert!(!second.cooperative_token().is_cancelled());
    }
}
