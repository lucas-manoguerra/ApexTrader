fn join_in_background(thread: JoinHandle<()>) {
    let _ = thread::Builder::new()
        .name("apextrader-worker-reaper".to_owned())
        .spawn(move || {
            let _ = thread.join();
        });
}

use crate::application::session_cancellation::{SessionCancellation, SessionCancellationFactory};
use crate::market::cancellation::CancellationToken;
use std::sync::{Arc, Condvar, Mutex, mpsc};
use std::thread::{self, JoinHandle};

struct WorkerState<Request> {
    pending: Option<Request>,
    active: Option<SessionCancellation>,
    shutdown: bool,
}
pub struct LatestRequestWorker<Request, Response> {
    state: Arc<(Mutex<WorkerState<Request>>, Condvar)>,
    results: mpsc::Receiver<Response>,
    thread: Option<JoinHandle<()>>,
}

impl<Request, Response> LatestRequestWorker<Request, Response>
where
    Request: Send + 'static,
    Response: Send + 'static,
{
    #[cfg(test)]
    fn spawn<Execute>(execute: Execute) -> Self
    where
        Execute: FnMut(Request, CancellationToken) -> Response + Send + 'static,
    {
        Self::spawn_with_cancellation_factory(
            crate::application::session_cancellation::test_factory(),
            execute,
        )
    }

    pub fn spawn_with_cancellation_factory<Execute>(
        cancellation_factory: SessionCancellationFactory,
        mut execute: Execute,
    ) -> Self
    where
        Execute: FnMut(Request, CancellationToken) -> Response + Send + 'static,
    {
        let state = Arc::new((
            Mutex::new(WorkerState {
                pending: None,
                active: None,
                shutdown: false,
            }),
            Condvar::new(),
        ));
        let worker_state = Arc::clone(&state);
        let worker_cancellation_factory = Arc::clone(&cancellation_factory);
        let (result_tx, results) = mpsc::sync_channel(1);

        let thread = thread::Builder::new()
            .name("apextrader-market-worker".to_owned())
            .spawn(move || {
                loop {
                    let request = {
                        let (lock, wake) = &*worker_state;
                        let mut state = lock.lock().expect("market worker mutex poisoned");
                        while state.pending.is_none() && !state.shutdown {
                            state = wake.wait(state).expect("market worker mutex poisoned");
                        }
                        if state.shutdown {
                            return;
                        }

                        let request = state.pending.take().expect("pending request checked");
                        let cancellation = worker_cancellation_factory();
                        state.active = Some(cancellation.clone());
                        (request, cancellation)
                    };

                    let (request, cancellation) = request;
                    let response = execute(request, cancellation.cooperative_token());
                    let shutting_down = {
                        let (lock, _) = &*worker_state;
                        let mut state = lock.lock().expect("market worker mutex poisoned");
                        state.active = None;
                        state.shutdown
                    };
                    if shutting_down {
                        return;
                    }

                    let mut pending_response = Some(response);
                    while let Some(response) = pending_response.take() {
                        match result_tx.try_send(response) {
                            Ok(()) => break,
                            Err(mpsc::TrySendError::Full(response)) => {
                                let shutting_down = {
                                    let (lock, _) = &*worker_state;
                                    lock.lock().expect("market worker mutex poisoned").shutdown
                                };
                                if shutting_down {
                                    return;
                                }
                                pending_response = Some(response);
                                thread::sleep(Duration::from_millis(5));
                            }
                            Err(mpsc::TrySendError::Disconnected(_)) => return,
                        }
                    }
                }
            })
            .expect("failed to spawn market worker");

        Self {
            state,
            results,
            thread: Some(thread),
        }
    }
    pub fn request(&self, request: Request) -> bool {
        let (lock, wake) = &*self.state;
        let mut state = lock.lock().expect("market worker mutex poisoned");
        if state.shutdown {
            return false;
        }
        if let Some(active) = &state.active {
            active.cancel();
        }
        state.pending = Some(request);
        wake.notify_one();
        true
    }

    pub fn cancel(&self) {
        let (lock, _) = &*self.state;
        let mut state = lock.lock().expect("market worker mutex poisoned");
        state.pending = None;
        if let Some(active) = &state.active {
            active.cancel();
        }
    }

    pub fn try_recv(&self) -> Result<Response, mpsc::TryRecvError> {
        self.results.try_recv()
    }

    pub fn drain(&self) -> Vec<Response> {
        self.results.try_iter().collect()
    }
}

impl<Request, Response> LatestRequestWorker<Request, Response> {
    fn request_shutdown(&mut self) -> Option<JoinHandle<()>> {
        let (lock, wake) = &*self.state;
        let mut state = lock.lock().expect("market worker mutex poisoned");
        state.shutdown = true;
        state.pending = None;
        if let Some(active) = &state.active {
            active.cancel();
        }
        wake.notify_all();
        let thread = self.thread.take();
        drop(state);
        thread
    }

    pub fn shutdown(&mut self) {
        if let Some(thread) = self.request_shutdown() {
            let _ = thread.join();
        }
    }
}

impl<Request, Response> Drop for LatestRequestWorker<Request, Response> {
    fn drop(&mut self) {
        if let Some(thread) = self.request_shutdown() {
            join_in_background(thread);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    #[test]
    fn a_new_request_cancels_the_active_request() {
        let (started_tx, started_rx) = mpsc::channel();
        let worker = LatestRequestWorker::spawn(move |request: u32, cancellation| {
            let _ = started_tx.send(request);
            for _ in 0..100 {
                if cancellation.is_cancelled() {
                    return (request, true);
                }
                thread::sleep(Duration::from_millis(1));
            }
            (request, false)
        });

        assert!(worker.request(1));
        assert_eq!(started_rx.recv_timeout(Duration::from_secs(1)), Ok(1));
        assert!(worker.request(2));

        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        let mut responses = Vec::new();
        while std::time::Instant::now() < deadline && responses.len() < 2 {
            responses.extend(worker.drain());
            thread::sleep(Duration::from_millis(2));
        }

        assert!(
            responses
                .iter()
                .any(|(id, cancelled)| *id == 1 && *cancelled)
        );
        assert!(responses.iter().any(|(id, _)| *id == 2));
    }

    #[test]
    fn pending_requests_are_coalesced_to_the_latest() {
        let executions = Arc::new(AtomicUsize::new(0));
        let observed = Arc::clone(&executions);
        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let worker = LatestRequestWorker::spawn(move |request: u32, _| {
            observed.fetch_add(1, Ordering::SeqCst);
            if request == 10 {
                let _ = started_tx.send(());
                let _ = release_rx.recv();
            }
            request
        });

        assert!(worker.request(10));
        started_rx
            .recv_timeout(Duration::from_secs(1))
            .expect("first request started");
        assert!(worker.request(11));
        assert!(worker.request(12));
        release_tx.send(()).expect("release worker");

        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        let mut responses = Vec::new();
        while std::time::Instant::now() < deadline && !responses.contains(&12) {
            responses.extend(worker.drain());
            thread::sleep(Duration::from_millis(2));
        }
        assert!(responses.contains(&10));
        assert!(responses.contains(&12));
        assert!(!responses.contains(&11));
        assert_eq!(executions.load(Ordering::SeqCst), 2);
    }

    #[test]
    fn shutdown_cancels_and_joins_an_active_request() {
        let (started_tx, started_rx) = mpsc::channel();
        let worker = LatestRequestWorker::spawn(move |request: u32, cancellation| {
            let _ = started_tx.send(());
            while !cancellation.is_cancelled() {
                thread::sleep(Duration::from_millis(1));
            }
            request
        });

        assert!(worker.request(1));
        started_rx
            .recv_timeout(Duration::from_secs(1))
            .expect("request started");
        drop(worker);
    }

    #[test]
    fn dropping_worker_does_not_block_on_a_non_cooperative_operation() {
        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let (finished_tx, finished_rx) = mpsc::channel();
        let worker = LatestRequestWorker::spawn(move |request: u32, _| {
            let _ = started_tx.send(());
            let _ = release_rx.recv();
            let _ = finished_tx.send(());
            request
        });

        assert!(worker.request(1));
        started_rx
            .recv_timeout(Duration::from_secs(1))
            .expect("request started");

        let (drop_done_tx, drop_done_rx) = mpsc::channel();
        thread::spawn(move || {
            drop(worker);
            let _ = drop_done_tx.send(());
        });

        drop_done_rx
            .recv_timeout(Duration::from_millis(100))
            .expect("dropping the worker must not wait for provider I/O");
        assert!(finished_rx.try_recv().is_err());

        release_tx.send(()).expect("release provider operation");
        finished_rx
            .recv_timeout(Duration::from_secs(1))
            .expect("worker eventually finishes");
    }

    #[test]
    fn shutdown_rejects_new_requests() {
        let mut worker = LatestRequestWorker::<u32, u32>::spawn(|request, _| request);
        worker.shutdown();
        assert!(!worker.request(1));
    }
}

use crate::market::errors::MarketError;
use crate::market::provider::{RealtimeMarketDataProvider, RealtimeMarketUpdate};
use std::collections::VecDeque;
use std::time::Duration;

const MAX_REALTIME_RETRY_DELAY: Duration = Duration::from_secs(30);
const CANCELLATION_SLEEP_SLICE: Duration = Duration::from_millis(20);

fn retry_delay(base: Duration, consecutive_errors: u32) -> Duration {
    let exponent = consecutive_errors.saturating_sub(1).min(16);
    let multiplier = 1_u32 << exponent;
    base.saturating_mul(multiplier)
        .min(MAX_REALTIME_RETRY_DELAY)
}

fn sleep_cancellable(duration: Duration, cancellation: &CancellationToken) -> bool {
    let deadline = std::time::Instant::now() + duration;
    while !cancellation.is_cancelled() {
        let remaining = deadline.saturating_duration_since(std::time::Instant::now());
        if remaining.is_zero() {
            return true;
        }
        thread::sleep(remaining.min(CANCELLATION_SLEEP_SLICE));
    }
    false
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RealtimeConnectionState {
    Connecting,
    Connected,
    Reconnecting,
    Disconnected,
}

impl RealtimeConnectionState {
    pub fn label(self) -> &'static str {
        match self {
            Self::Connecting => "conectando",
            Self::Connected => "conectado",
            Self::Reconnecting => "reconectando",
            Self::Disconnected => "desconectado",
        }
    }
}

#[derive(Debug)]
pub struct RealtimeBatch {
    pub session_id: u64,
    pub updates: Vec<RealtimeMarketUpdate>,
    pub latest_error: Option<MarketError>,
    pub statuses: Vec<RealtimeConnectionState>,
}

struct RealtimeQueue {
    updates: VecDeque<RealtimeMarketUpdate>,
    closed_keys: VecDeque<(crate::market::symbol::Symbol, i64)>,
    latest_error: Option<MarketError>,
    statuses: VecDeque<RealtimeConnectionState>,
    connection_state: Option<RealtimeConnectionState>,
    closed: bool,
}
#[derive(Clone)]
pub struct RealtimeMailbox {
    inner: Arc<(Mutex<RealtimeQueue>, Condvar)>,
    capacity: usize,
}

impl RealtimeMailbox {
    pub fn new(capacity: usize) -> Self {
        assert!(capacity > 0, "realtime mailbox capacity must be positive");
        Self {
            inner: Arc::new((
                Mutex::new(RealtimeQueue {
                    updates: VecDeque::new(),
                    closed_keys: VecDeque::new(),
                    latest_error: None,
                    statuses: VecDeque::new(),
                    connection_state: None,
                    closed: false,
                }),
                Condvar::new(),
            )),
            capacity,
        }
    }

    fn publish(&self, update: RealtimeMarketUpdate, cancellation: &CancellationToken) -> bool {
        let (lock, wake) = &*self.inner;
        let mut queue = lock.lock().expect("realtime mailbox mutex poisoned");

        if update.is_closed {
            if let Some(existing) = queue.updates.iter_mut().find(|existing| {
                existing.is_closed
                    && existing.candle.symbol == update.candle.symbol
                    && existing.candle.open_time_ms == update.candle.open_time_ms
            }) {
                *existing = update;
                wake.notify_all();
                return true;
            }

            while queue.updates.len() >= self.capacity
                && !queue.closed
                && !cancellation.is_cancelled()
            {
                let (next, _) = wake
                    .wait_timeout(queue, Duration::from_millis(20))
                    .expect("realtime mailbox mutex poisoned");
                queue = next;
            }
            if queue.closed || cancellation.is_cancelled() {
                return false;
            }

            let closed_symbol = update.candle.symbol.clone();
            let closed_time = update.candle.open_time_ms;
            queue.updates.retain(|queued| {
                queued.is_closed
                    || queued.candle.symbol != closed_symbol
                    || queued.candle.open_time_ms != closed_time
            });
            queue.closed_keys.push_back((closed_symbol, closed_time));
            while queue.closed_keys.len() > self.capacity.saturating_mul(2) {
                let _ = queue.closed_keys.pop_front();
            }
            queue.updates.push_back(update);
            wake.notify_all();
            return true;
        }

        if queue.closed || cancellation.is_cancelled() {
            return false;
        }

        if queue.closed_keys.iter().any(|(symbol, time)| {
            *symbol == update.candle.symbol && *time == update.candle.open_time_ms
        }) {
            return true;
        }

        if let Some(existing) = queue.updates.iter_mut().find(|existing| {
            !existing.is_closed
                && existing.candle.symbol == update.candle.symbol
                && existing.candle.open_time_ms == update.candle.open_time_ms
        }) {
            *existing = update;
            wake.notify_all();
            return true;
        }

        if queue.updates.len() >= self.capacity {
            if let Some(open_position) = queue.updates.iter().position(|item| !item.is_closed) {
                let _ = queue.updates.remove(open_position);
            } else {
                return true;
            }
        }

        queue.updates.push_back(update);
        wake.notify_all();
        true
    }

    fn publish_error(&self, error: MarketError) {
        let (lock, wake) = &*self.inner;
        let mut queue = lock.lock().expect("realtime mailbox mutex poisoned");
        if !queue.closed {
            queue.latest_error = Some(error);
            wake.notify_all();
        }
    }

    fn publish_status(&self, status: RealtimeConnectionState) {
        let (lock, wake) = &*self.inner;
        let mut queue = lock.lock().expect("realtime mailbox mutex poisoned");
        if (!queue.closed || status == RealtimeConnectionState::Disconnected)
            && queue.connection_state != Some(status)
        {
            queue.connection_state = Some(status);
            queue.statuses.push_back(status);
            wake.notify_all();
        }
    }

    pub fn drain(&self) -> RealtimeBatch {
        let (lock, wake) = &*self.inner;
        let mut queue = lock.lock().expect("realtime mailbox mutex poisoned");
        let updates = queue.updates.drain(..).collect();
        let latest_error = queue.latest_error.take();
        let statuses = queue.statuses.drain(..).collect();
        wake.notify_all();
        RealtimeBatch {
            session_id: 0,
            updates,
            latest_error,
            statuses,
        }
    }

    fn close(&self) {
        let (lock, wake) = &*self.inner;
        let mut queue = lock.lock().expect("realtime mailbox mutex poisoned");
        queue.closed = true;
        wake.notify_all();
    }
}
pub struct RealtimeWorker {
    session_id: u64,
    cancellation: SessionCancellation,
    mailbox: RealtimeMailbox,
    thread: Option<JoinHandle<()>>,
}

impl RealtimeWorker {
    #[cfg(test)]
    fn spawn(
        provider: Box<dyn RealtimeMarketDataProvider>,
        interval: Duration,
        capacity: usize,
    ) -> Self {
        let mut provider = Some(provider);
        Self::spawn_with_factory(
            move || provider.take().ok_or(MarketError::Cancelled),
            interval,
            capacity,
        )
    }

    #[cfg(test)]
    fn spawn_with_factory<Initialize>(
        initialize: Initialize,
        interval: Duration,
        capacity: usize,
    ) -> Self
    where
        Initialize:
            FnMut() -> Result<Box<dyn RealtimeMarketDataProvider>, MarketError> + Send + 'static,
    {
        Self::spawn_with_session_factory(0, initialize, interval, capacity)
    }

    #[cfg(test)]
    fn spawn_with_session_factory<Initialize>(
        session_id: u64,
        mut initialize: Initialize,
        interval: Duration,
        capacity: usize,
    ) -> Self
    where
        Initialize:
            FnMut() -> Result<Box<dyn RealtimeMarketDataProvider>, MarketError> + Send + 'static,
    {
        Self::spawn_with_session_cancellation_factory(
            session_id,
            initialize,
            interval,
            capacity,
            crate::application::session_cancellation::test_factory(),
        )
    }

    pub fn spawn_with_session_cancellation_factory<Initialize>(
        session_id: u64,
        mut initialize: Initialize,
        interval: Duration,
        capacity: usize,
        cancellation_factory: SessionCancellationFactory,
    ) -> Self
    where
        Initialize:
            FnMut() -> Result<Box<dyn RealtimeMarketDataProvider>, MarketError> + Send + 'static,
    {
        let cancellation = cancellation_factory();
        let worker_cancellation = cancellation.clone();
        let mailbox = RealtimeMailbox::new(capacity);
        let worker_mailbox = mailbox.clone();

        let thread = thread::Builder::new()
            .name("apextrader-realtime-worker".to_owned())
            .spawn(move || {
                let mut consecutive_errors = 0_u32;
                let mut provider = None;
                let mut has_connected = false;

                while !worker_cancellation.is_cancelled() {
                    if provider.is_none() {
                        worker_mailbox.publish_status(if has_connected {
                            RealtimeConnectionState::Reconnecting
                        } else {
                            RealtimeConnectionState::Connecting
                        });
                        match initialize() {
                            Ok(initialized) => provider = Some(initialized),
                            Err(MarketError::Cancelled) => break,
                            Err(error) => {
                                worker_mailbox.publish_error(error);
                                worker_mailbox
                                    .publish_status(RealtimeConnectionState::Reconnecting);
                                consecutive_errors = consecutive_errors.saturating_add(1);
                                if !sleep_cancellable(
                                    retry_delay(interval, consecutive_errors),
                                    &worker_cancellation.cooperative_token(),
                                ) {
                                    break;
                                }
                                continue;
                            }
                        }
                    }

                    let result = provider
                        .as_mut()
                        .expect("provider initialized")
                        .next_update_cancellable(&worker_cancellation.cooperative_token());
                    match result {
                        Ok(update) => {
                            consecutive_errors = 0;
                            has_connected = true;
                            worker_mailbox.publish_status(RealtimeConnectionState::Connected);
                            if !worker_mailbox
                                .publish(update, &worker_cancellation.cooperative_token())
                                || !sleep_cancellable(
                                    interval,
                                    &worker_cancellation.cooperative_token(),
                                )
                            {
                                break;
                            }
                        }
                        Err(MarketError::Cancelled) => break,
                        Err(error) => {
                            worker_mailbox.publish_error(error);
                            worker_mailbox.publish_status(RealtimeConnectionState::Reconnecting);
                            provider = None;
                            consecutive_errors = consecutive_errors.saturating_add(1);
                            if !sleep_cancellable(
                                retry_delay(interval, consecutive_errors),
                                &worker_cancellation.cooperative_token(),
                            ) {
                                break;
                            }
                        }
                    }
                }
                worker_mailbox.publish_status(RealtimeConnectionState::Disconnected);
            })
            .expect("failed to spawn realtime worker");

        Self {
            session_id,
            cancellation,
            mailbox,
            thread: Some(thread),
        }
    }

    pub fn drain(&self) -> RealtimeBatch {
        let mut batch = self.mailbox.drain();
        batch.session_id = self.session_id;
        batch
    }

    fn request_shutdown(&mut self) -> Option<JoinHandle<()>> {
        self.cancellation.cancel();
        self.mailbox.close();
        self.thread.take()
    }

    pub fn shutdown(&mut self) {
        if let Some(thread) = self.request_shutdown() {
            let _ = thread.join();
        }
    }
}

impl Drop for RealtimeWorker {
    fn drop(&mut self) {
        if let Some(thread) = self.request_shutdown() {
            join_in_background(thread);
        }
    }
}

#[cfg(test)]
mod realtime_tests {
    use super::*;
    use crate::market::candle::MarketCandle;
    use crate::market::symbol::Symbol;
    use std::str::FromStr;
    use std::sync::atomic::Ordering;

    fn update(open_time_ms: i64, is_closed: bool, close: f64) -> RealtimeMarketUpdate {
        RealtimeMarketUpdate {
            candle: MarketCandle {
                symbol: Symbol::from_str("BTC/USDT").expect("valid symbol"),
                open_time_ms,
                open: 100.0,
                high: 105.0,
                low: 95.0,
                close,
                volume: 10.0,
                close_time_ms: open_time_ms + 60_000,
            },
            is_closed,
        }
    }

    #[test]
    fn realtime_retry_delay_grows_exponentially_and_is_capped() {
        let base = Duration::from_millis(250);
        assert_eq!(retry_delay(base, 1), Duration::from_millis(250));
        assert_eq!(retry_delay(base, 2), Duration::from_millis(500));
        assert_eq!(retry_delay(base, 3), Duration::from_secs(1));
        assert_eq!(retry_delay(base, 8), Duration::from_secs(30));
        assert_eq!(retry_delay(base, 20), MAX_REALTIME_RETRY_DELAY);
    }

    #[test]
    fn successful_poll_resets_retry_sequence_to_base_interval() {
        let base = Duration::from_millis(250);
        let failures_before_success = 5;
        let failures_after_success = 0;
        assert_eq!(
            retry_delay(base, failures_before_success),
            Duration::from_secs(4)
        );
        assert_eq!(retry_delay(base, failures_after_success + 1), base);
    }

    #[test]
    fn cancellable_sleep_returns_promptly_after_cancellation() {
        let cancellation = CancellationToken::new();
        cancellation.cancel();
        assert!(!sleep_cancellable(Duration::from_secs(10), &cancellation));
    }

    #[test]
    fn open_candle_updates_are_coalesced_by_identity() {
        let mailbox = RealtimeMailbox::new(2);
        let cancellation = CancellationToken::new();

        assert!(mailbox.publish(update(0, false, 101.0), &cancellation));
        assert!(mailbox.publish(update(0, false, 102.0), &cancellation));

        let batch = mailbox.drain();
        assert_eq!(batch.updates.len(), 1);
        assert_eq!(batch.updates[0].candle.close, 102.0);
    }

    #[test]
    fn open_updates_never_evict_closed_candles() {
        let mailbox = RealtimeMailbox::new(2);
        let cancellation = CancellationToken::new();

        assert!(mailbox.publish(update(0, true, 101.0), &cancellation));
        assert!(mailbox.publish(update(60_000, true, 102.0), &cancellation));
        assert!(mailbox.publish(update(120_000, false, 103.0), &cancellation));

        let batch = mailbox.drain();
        assert_eq!(batch.updates.len(), 2);
        assert!(batch.updates.iter().all(|item| item.is_closed));
    }

    #[test]
    fn closed_updates_wait_for_capacity_instead_of_being_dropped() {
        let mailbox = RealtimeMailbox::new(1);
        let cancellation = CancellationToken::new();
        assert!(mailbox.publish(update(0, true, 101.0), &cancellation));

        let worker_mailbox = mailbox.clone();
        let worker_cancellation = cancellation.clone();
        let (started_tx, started_rx) = mpsc::channel();
        let (done_tx, done_rx) = mpsc::channel();
        let worker = thread::spawn(move || {
            let _ = started_tx.send(());
            let result = worker_mailbox.publish(update(60_000, true, 102.0), &worker_cancellation);
            let _ = done_tx.send(result);
        });

        started_rx
            .recv_timeout(Duration::from_secs(1))
            .expect("publisher started");
        assert!(done_rx.recv_timeout(Duration::from_millis(30)).is_err());

        let first_batch = mailbox.drain();
        assert_eq!(first_batch.updates.len(), 1);
        assert_eq!(done_rx.recv_timeout(Duration::from_secs(1)), Ok(true));
        worker.join().expect("publisher thread joined");

        let second_batch = mailbox.drain();
        assert_eq!(second_batch.updates.len(), 1);
        assert_eq!(second_batch.updates[0].candle.open_time_ms, 60_000);
    }

    #[test]
    fn late_open_update_cannot_reopen_a_closed_candle() {
        let mailbox = RealtimeMailbox::new(2);
        let cancellation = CancellationToken::new();

        assert!(mailbox.publish(update(0, true, 101.0), &cancellation));
        let closed = mailbox.drain();
        assert_eq!(closed.updates.len(), 1);
        assert!(closed.updates[0].is_closed);

        assert!(mailbox.publish(update(0, false, 99.0), &cancellation));
        assert!(mailbox.drain().updates.is_empty());
    }

    #[test]
    fn dropping_realtime_worker_does_not_wait_for_provider_io() {
        struct BlockingProvider {
            started: Option<mpsc::Sender<()>>,
            release: mpsc::Receiver<()>,
            finished: Option<mpsc::Sender<()>>,
        }

        impl RealtimeMarketDataProvider for BlockingProvider {
            fn name(&self) -> &str {
                "blocking-test-provider"
            }

            fn next_update(&mut self) -> Result<RealtimeMarketUpdate, MarketError> {
                if let Some(started) = self.started.take() {
                    let _ = started.send(());
                }
                let _ = self.release.recv();
                if let Some(finished) = self.finished.take() {
                    let _ = finished.send(());
                }
                Ok(update(0, false, 101.0))
            }
        }

        let (started_tx, started_rx) = mpsc::channel();
        let (release_tx, release_rx) = mpsc::channel();
        let (finished_tx, finished_rx) = mpsc::channel();
        let worker = RealtimeWorker::spawn(
            Box::new(BlockingProvider {
                started: Some(started_tx),
                release: release_rx,
                finished: Some(finished_tx),
            }),
            Duration::from_millis(1),
            1,
        );

        started_rx
            .recv_timeout(Duration::from_secs(1))
            .expect("provider polling started");

        let (drop_done_tx, drop_done_rx) = mpsc::channel();
        thread::spawn(move || {
            drop(worker);
            let _ = drop_done_tx.send(());
        });

        drop_done_rx
            .recv_timeout(Duration::from_millis(100))
            .expect("dropping realtime worker must not wait for provider I/O");
        assert!(finished_rx.try_recv().is_err());

        release_tx.send(()).expect("release provider operation");
        finished_rx
            .recv_timeout(Duration::from_secs(1))
            .expect("provider operation eventually finishes");
    }

    #[test]
    fn provider_factory_retries_after_initialization_failure() {
        struct OneShotProvider {
            sent: Option<mpsc::Sender<()>>,
        }

        impl RealtimeMarketDataProvider for OneShotProvider {
            fn name(&self) -> &str {
                "one-shot-test-provider"
            }

            fn next_update(&mut self) -> Result<RealtimeMarketUpdate, MarketError> {
                if let Some(sent) = self.sent.take() {
                    let _ = sent.send(());
                }
                Ok(update(0, false, 101.0))
            }
        }

        let attempts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let factory_attempts = Arc::clone(&attempts);
        let (ready_tx, ready_rx) = mpsc::channel();
        let worker = RealtimeWorker::spawn_with_session_factory(
            42,
            move || {
                let attempt = factory_attempts.fetch_add(1, Ordering::SeqCst);
                if attempt == 0 {
                    return Err(MarketError::Network(
                        "temporary initialization failure".into(),
                    ));
                }
                Ok(Box::new(OneShotProvider {
                    sent: Some(ready_tx.clone()),
                }) as Box<dyn RealtimeMarketDataProvider>)
            },
            Duration::from_millis(5),
            2,
        );

        ready_rx
            .recv_timeout(Duration::from_secs(1))
            .expect("provider factory should be retried until initialization succeeds");
        assert!(attempts.load(Ordering::SeqCst) >= 2);
        let deadline = std::time::Instant::now() + Duration::from_secs(1);
        let batch = loop {
            let batch = worker.drain();
            if !batch.updates.is_empty() || std::time::Instant::now() >= deadline {
                break batch;
            }
            thread::sleep(Duration::from_millis(1));
        };
        assert_eq!(batch.session_id, 42);
        assert_eq!(batch.updates.len(), 1);
    }

    #[test]
    fn polling_error_discards_provider_and_reinitializes_through_factory() {
        struct FailsOnceProvider;

        impl RealtimeMarketDataProvider for FailsOnceProvider {
            fn name(&self) -> &str {
                "fails-once-test-provider"
            }

            fn next_update(&mut self) -> Result<RealtimeMarketUpdate, MarketError> {
                Err(MarketError::Network("poll connection lost".to_owned()))
            }
        }

        struct WorkingProvider {
            sent: Option<mpsc::Sender<()>>,
        }

        impl RealtimeMarketDataProvider for WorkingProvider {
            fn name(&self) -> &str {
                "reconnected-test-provider"
            }

            fn next_update(&mut self) -> Result<RealtimeMarketUpdate, MarketError> {
                if let Some(sent) = self.sent.take() {
                    let _ = sent.send(());
                }
                Ok(update(60_000, false, 102.0))
            }
        }

        let attempts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let factory_attempts = Arc::clone(&attempts);
        let (reconnected_tx, reconnected_rx) = mpsc::channel();
        let worker = RealtimeWorker::spawn_with_session_factory(
            73,
            move || {
                let attempt = factory_attempts.fetch_add(1, Ordering::SeqCst);
                if attempt == 0 {
                    Ok(Box::new(FailsOnceProvider) as Box<dyn RealtimeMarketDataProvider>)
                } else {
                    Ok(Box::new(WorkingProvider {
                        sent: Some(reconnected_tx.clone()),
                    })
                        as Box<dyn RealtimeMarketDataProvider>)
                }
            },
            Duration::from_millis(5),
            4,
        );

        reconnected_rx
            .recv_timeout(Duration::from_secs(1))
            .expect("worker should create a fresh provider after polling fails");
        assert!(attempts.load(Ordering::SeqCst) >= 2);

        let deadline = std::time::Instant::now() + Duration::from_secs(1);
        let mut latest_error = None;
        let batch = loop {
            let batch = worker.drain();
            if let Some(error) = &batch.latest_error {
                latest_error = Some(error.clone());
            }
            if !batch.updates.is_empty() || std::time::Instant::now() >= deadline {
                break batch;
            }
            thread::sleep(Duration::from_millis(1));
        };
        assert_eq!(batch.session_id, 73);
        assert_eq!(batch.updates.len(), 1);
        assert_eq!(batch.updates[0].candle.close, 102.0);
        assert_eq!(
            latest_error,
            Some(MarketError::Network("poll connection lost".to_owned()))
        );
    }

    #[test]
    fn provider_initialization_retry_stops_after_worker_cancellation() {
        let attempts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let factory_attempts = Arc::clone(&attempts);
        let (started_tx, started_rx) = mpsc::channel();
        let worker = RealtimeWorker::spawn_with_factory(
            move || {
                factory_attempts.fetch_add(1, Ordering::SeqCst);
                let _ = started_tx.send(());
                Err(MarketError::Network(
                    "temporary initialization failure".into(),
                ))
            },
            Duration::from_secs(1),
            2,
        );

        started_rx
            .recv_timeout(Duration::from_secs(1))
            .expect("provider initialization attempt started");
        drop(worker);
        thread::sleep(Duration::from_millis(50));

        assert_eq!(attempts.load(Ordering::SeqCst), 1);
    }

    #[test]
    fn realtime_burst_coalesces_repeated_open_candle_updates() {
        let mailbox = RealtimeMailbox::new(4);
        let cancellation = CancellationToken::new();

        for close in 100..200 {
            assert!(mailbox.publish(update(0, false, f64::from(close)), &cancellation));
        }

        let batch = mailbox.drain();
        assert_eq!(batch.updates.len(), 1);
        assert_eq!(batch.updates[0].candle.close, 199.0);
    }

    #[test]
    fn realtime_worker_publishes_connection_lifecycle_transitions() {
        struct WorkingProvider;

        impl RealtimeMarketDataProvider for WorkingProvider {
            fn name(&self) -> &str {
                "lifecycle-test-provider"
            }

            fn next_update(&mut self) -> Result<RealtimeMarketUpdate, MarketError> {
                Ok(update(0, false, 101.0))
            }
        }

        let attempts = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let factory_attempts = Arc::clone(&attempts);
        let mut worker = RealtimeWorker::spawn_with_session_factory(
            91,
            move || {
                if factory_attempts.fetch_add(1, Ordering::SeqCst) == 0 {
                    Err(MarketError::Network("initial connection failed".into()))
                } else {
                    Ok(Box::new(WorkingProvider) as Box<dyn RealtimeMarketDataProvider>)
                }
            },
            Duration::from_millis(5),
            4,
        );

        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        let mut observed = Vec::new();
        while std::time::Instant::now() < deadline
            && !observed.contains(&RealtimeConnectionState::Connected)
        {
            let batch = worker.drain();
            assert_eq!(batch.session_id, 91);
            observed.extend(batch.statuses);
            thread::sleep(Duration::from_millis(1));
        }

        assert!(observed.contains(&RealtimeConnectionState::Connecting));
        assert!(observed.contains(&RealtimeConnectionState::Reconnecting));
        assert!(observed.contains(&RealtimeConnectionState::Connected));

        worker.shutdown();
        let final_batch = worker.drain();
        assert_eq!(final_batch.session_id, 91);
        assert!(
            final_batch
                .statuses
                .contains(&RealtimeConnectionState::Disconnected)
        );
    }

    #[test]
    fn mailbox_preserves_order_of_connection_status_events() {
        let mailbox = RealtimeMailbox::new(2);
        mailbox.publish_status(RealtimeConnectionState::Connecting);
        mailbox.publish_status(RealtimeConnectionState::Reconnecting);
        mailbox.publish_status(RealtimeConnectionState::Connected);

        let batch = mailbox.drain();
        assert_eq!(
            batch.statuses,
            vec![
                RealtimeConnectionState::Connecting,
                RealtimeConnectionState::Reconnecting,
                RealtimeConnectionState::Connected,
            ]
        );
    }

    #[test]
    fn mailbox_reports_the_latest_provider_error() {
        let mailbox = RealtimeMailbox::new(2);
        mailbox.publish_error(MarketError::Network("first".to_owned()));
        mailbox.publish_error(MarketError::Network("latest".to_owned()));

        let batch = mailbox.drain();
        assert_eq!(
            batch.latest_error,
            Some(MarketError::Network("latest".to_owned()))
        );
    }
}
