use crate::application::session_cancellation::{
    AsyncCancellation, SessionCancellation, SessionCancellationFactory,
};
use crate::market::errors::MarketError;
use std::future::Future;
use std::pin::Pin;
use std::time::Duration;
use tokio::sync::watch;

#[derive(Clone, Debug)]
pub struct TokioCancellationSignal {
    sender: watch::Sender<bool>,
}

impl TokioCancellationSignal {
    fn new() -> Self {
        let (sender, _) = watch::channel(false);
        Self { sender }
    }
}

impl AsyncCancellation for TokioCancellationSignal {
    fn cancel(&self) {
        self.sender.send_replace(true);
    }

    fn is_cancelled(&self) -> bool {
        *self.sender.borrow()
    }

    fn cancelled(&self) -> Pin<Box<dyn Future<Output = ()> + Send + '_>> {
        Box::pin(async move {
            let mut receiver = self.sender.subscribe();
            if *receiver.borrow_and_update() {
                return;
            }
            let _ = receiver.changed().await;
        })
    }
}

pub fn session_cancellation_factory() -> SessionCancellationFactory {
    std::sync::Arc::new(|| {
        SessionCancellation::new(std::sync::Arc::new(TokioCancellationSignal::new()))
    })
}

pub async fn run_with_deadline<Operation, Output>(
    cancellation: &SessionCancellation,
    timeout: Duration,
    operation: Operation,
) -> Result<Output, MarketError>
where
    Operation: Future<Output = Result<Output, MarketError>>,
{
    let mut cancellation = Box::pin(cancellation.cancelled());
    let mut deadline = Box::pin(tokio::time::sleep(timeout));
    let mut operation = Box::pin(operation);

    std::future::poll_fn(|context| {
        if cancellation.as_mut().poll(context).is_ready() {
            return std::task::Poll::Ready(Err(MarketError::Cancelled));
        }

        if deadline.as_mut().poll(context).is_ready() {
            return std::task::Poll::Ready(Err(MarketError::Network(
                "market I/O deadline exceeded".to_owned(),
            )));
        }

        operation.as_mut().poll(context).map(|result| result)
    })
    .await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicBool, Ordering};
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
            .enable_time()
            .build()
            .expect("current-thread test runtime")
    }

    struct DropFlag(Arc<AtomicBool>);

    impl Drop for DropFlag {
        fn drop(&mut self) {
            self.0.store(true, Ordering::Release);
        }
    }

    #[test]
    fn cancellation_before_operation_starts_is_observed() {
        let session = session();
        session.cancel();

        let result = runtime().block_on(run_with_deadline(
            &session,
            Duration::from_secs(1),
            std::future::pending::<Result<(), MarketError>>(),
        ));

        assert_eq!(result, Err(MarketError::Cancelled));
    }

    #[test]
    fn cancellation_drops_an_in_flight_operation() {
        let session = session();
        let canceller = session.clone();
        let dropped = Arc::new(AtomicBool::new(false));
        let operation_dropped = Arc::clone(&dropped);

        let result = runtime().block_on(async move {
            tokio::spawn(async move {
                tokio::time::sleep(Duration::from_millis(10)).await;
                canceller.cancel();
            });

            run_with_deadline(&session, Duration::from_secs(1), async move {
                let _guard = DropFlag(operation_dropped);
                std::future::pending::<Result<(), MarketError>>().await
            })
            .await
        });

        assert_eq!(result, Err(MarketError::Cancelled));
        assert!(dropped.load(Ordering::Acquire));
    }

    #[test]
    fn deadline_drops_an_operation_that_does_not_complete() {
        let session = session();
        let dropped = Arc::new(AtomicBool::new(false));
        let operation_dropped = Arc::clone(&dropped);

        let result = runtime().block_on(run_with_deadline(
            &session,
            Duration::from_millis(10),
            async move {
                let _guard = DropFlag(operation_dropped);
                std::future::pending::<Result<(), MarketError>>().await
            },
        ));

        assert_eq!(
            result,
            Err(MarketError::Network(
                "market I/O deadline exceeded".to_owned()
            ))
        );
        assert!(dropped.load(Ordering::Acquire));
    }

    #[test]
    fn operation_result_is_preserved_before_deadline() {
        let session = session();

        let result = runtime().block_on(run_with_deadline(
            &session,
            Duration::from_secs(1),
            async { Ok(42_u32) },
        ));

        assert_eq!(result, Ok(42));
    }
}
