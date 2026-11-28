use tokio_util::sync::CancellationToken;

/// Async notification primitive kept inside the infrastructure boundary.
#[derive(Clone, Debug, Default)]
pub(crate) struct AsyncCancellationSignal {
    token: CancellationToken,
}

impl AsyncCancellationSignal {
    pub(crate) fn new() -> Self {
        Self::default()
    }

    pub(crate) fn cancel(&self) {
        self.token.cancel();
    }

    pub(crate) async fn cancelled(&self) {
        self.token.cancelled().await;
    }

    #[cfg(test)]
    pub(crate) fn is_cancelled(&self) -> bool {
        self.token.is_cancelled()
    }
}
