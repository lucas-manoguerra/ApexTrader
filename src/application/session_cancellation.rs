use crate::market::cancellation::CancellationToken;
use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

pub trait AsyncCancellation: Send + Sync {
    fn cancel(&self);
    fn is_cancelled(&self) -> bool;
    fn cancelled(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>>;
}

#[derive(Clone)]
pub struct SessionCancellation {
    cooperative: CancellationToken,
    asynchronous: Arc<dyn AsyncCancellation>,
}

impl SessionCancellation {
    pub fn new(asynchronous: Arc<dyn AsyncCancellation>) -> Self {
        Self {
            cooperative: CancellationToken::new(),
            asynchronous,
        }
    }

    pub fn cancel(&self) {
        self.cooperative.cancel();
        self.asynchronous.cancel();
    }

    pub fn is_cancelled(&self) -> bool {
        self.cooperative.is_cancelled()
    }

    pub fn cooperative_token(&self) -> CancellationToken {
        self.cooperative.clone()
    }

    pub async fn cancelled(&self) {
        self.asynchronous.cancelled().await;
    }
}

pub type SessionCancellationFactory =
    Arc<dyn Fn() -> SessionCancellation + Send + Sync + 'static>;

#[cfg(test)]
pub(crate) fn test_factory() -> SessionCancellationFactory {
    use std::sync::atomic::{AtomicBool, Ordering};

    struct TestSignal(AtomicBool);

    impl AsyncCancellation for TestSignal {
        fn cancel(&self) {
            self.0.store(true, Ordering::Release);
        }

        fn is_cancelled(&self) -> bool {
            self.0.load(Ordering::Acquire)
        }

        fn cancelled(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
            Box::pin(std::future::pending())
        }
    }

    Arc::new(|| SessionCancellation::new(Arc::new(TestSignal(AtomicBool::new(false)))))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::thread;
    use tokio::sync::watch;

    struct TestSignal(watch::Sender<bool>);

    impl AsyncCancellation for TestSignal {
        fn cancel(&self) {
            self.0.send_replace(true);
        }

        fn is_cancelled(&self) -> bool {
            *self.0.borrow()
        }

        fn cancelled(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
            Box::pin(async move {
                let mut receiver = self.0.subscribe();
                if *receiver.borrow_and_update() {
                    return;
                }
                let _ = receiver.changed().await;
            })
        }
    }

    fn session() -> SessionCancellation {
        let (sender, _) = watch::channel(false);
        SessionCancellation::new(Arc::new(TestSignal(sender)))
    }

    fn runtime() -> tokio::runtime::Runtime {
        tokio::runtime::Builder::new_current_thread()
            .build()
            .expect("current-thread test runtime")
    }

    #[test]
    fn cancellation_before_waiting_is_observed_immediately() {
        let session = session();
        session.cancel();
        assert!(session.is_cancelled());
        assert!(session.cooperative_token().is_cancelled());
        runtime().block_on(session.cancelled());
    }

    #[test]
    fn cancellation_wakes_a_suspended_waiter() {
        let session = session();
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
            let session = session();
            let canceller = session.clone();
            let thread = thread::spawn(move || canceller.cancel());
            runtime().block_on(session.cancelled());
            thread.join().expect("canceller thread");
            assert!(session.is_cancelled());
        }
    }

    #[test]
    fn cloned_sessions_share_only_their_own_cancellation_state() {
        let first = session();
        let first_clone = first.clone();
        let second = session();
        first_clone.cancel();
        assert!(first.is_cancelled());
        assert!(!second.is_cancelled());
        assert!(!second.cooperative_token().is_cancelled());
    }
}
