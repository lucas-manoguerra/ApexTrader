use crate::application::session_cancellation::{
    AsyncCancellation, SessionCancellation, SessionCancellationFactory,
};
use std::future::Future;
use std::pin::Pin;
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
