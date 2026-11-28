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
