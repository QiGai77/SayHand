//! Bounded concurrent read-only work. Reservation is RAII: cancellation or
//! errors release the same permit. Ordering belongs to the caller, not the pool.
use std::{future::Future, sync::Arc};
use tokio::sync::Semaphore;

#[derive(Clone)]
pub struct Pool(Arc<Semaphore>);

impl Pool {
    pub fn new(limit: usize) -> Self {
        assert!(limit > 0);
        Self(Arc::new(Semaphore::new(limit)))
    }

    pub async fn run<T>(&self, work: impl Future<Output = T>) -> T {
        let _permit = self.0.acquire().await.expect("work pool is never closed");
        work.await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use futures_util::stream::{FuturesOrdered, FuturesUnordered, StreamExt};
    use std::sync::atomic::{AtomicUsize, Ordering};
    use std::time::Duration;

    #[tokio::test]
    async fn actual_work_overlaps_but_ordered_input_candidates_stay_ordered() {
        let pool = Pool::new(4);
        let active = Arc::new(AtomicUsize::new(0));
        let peak = Arc::new(AtomicUsize::new(0));
        let barrier = Arc::new(tokio::sync::Barrier::new(4));
        let mut jobs = FuturesOrdered::new();
        for i in 0..8 {
            let (pool, active, peak, barrier) = (pool.clone(), active.clone(), peak.clone(), barrier.clone());
            jobs.push_back(async move {
                pool.run(async {
                    let n = active.fetch_add(1, Ordering::SeqCst) + 1;
                    peak.fetch_max(n, Ordering::SeqCst);
                    barrier.wait().await;
                    active.fetch_sub(1, Ordering::SeqCst);
                    i
                }).await
            });
        }
        let done = tokio::time::timeout(Duration::from_secs(3), jobs.collect::<Vec<_>>()).await.unwrap();
        assert_eq!(done, (0..8).collect::<Vec<_>>());
        assert_eq!(peak.load(Ordering::SeqCst), 4);
    }

    #[tokio::test]
    async fn independent_jobs_report_completion_and_failure_without_blocking_each_other() {
        let pool = Pool::new(2);
        let (tx, rx) = tokio::sync::oneshot::channel();
        let mut jobs = FuturesUnordered::new();
        let a = pool.clone();
        jobs.push(Box::pin(async move { a.run(async { rx.await.unwrap(); Ok::<u8, &str>(1) }).await }) as std::pin::Pin<Box<dyn Future<Output = Result<u8, &str>>>>);
        let b = pool.clone();
        jobs.push(Box::pin(async move { b.run(async { Err("worker failed") }).await }));
        assert_eq!(jobs.next().await, Some(Err("worker failed")));
        tx.send(()).unwrap();
        assert_eq!(jobs.next().await, Some(Ok(1)));
    }

    #[tokio::test]
    async fn cancellation_releases_the_permit() {
        let pool = Pool::new(1);
        let p = pool.clone();
        let (tx, rx) = tokio::sync::oneshot::channel();
        let task = tokio::spawn(async move { p.run(async { tx.send(()).unwrap(); std::future::pending::<()>().await }).await });
        rx.await.unwrap();
        task.abort();
        assert!(task.await.unwrap_err().is_cancelled());
        let value = tokio::time::timeout(Duration::from_secs(1), pool.run(async { 42 })).await.unwrap();
        assert_eq!(value, 42);
    }
}
