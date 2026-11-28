use tokio::sync::watch;

#[derive(Clone, Debug)]
pub(crate) struct AsyncCancellationSignal {
    sender: watch::Sender<bool>,
}

impl AsyncCancellationSignal {
    pub(crate) fn new() -> Self {
        let (sender, _) = watch::channel(false);
        Self { sender }
    }

    pub(crate) fn cancel(&self) {
        self.sender.send_replace(true);
    }

    pub(crate) async fn cancelled(&self) {
        let mut receiver = self.sender.subscribe();
        if *receiver.borrow_and_update() {
            return;
        }
        let _ = receiver.changed().await;
    }
}
