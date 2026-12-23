// Problem 23: pipe operator with free functions, placeholders, closures, `?`, and `.await`.

use std::future::Future;
use std::pin::pin;
use std::sync::Arc;
use std::task::{Context, Poll, Waker};

rustx::sugar! {
    fn parse_num(raw: &str) -> Result<i32, std::num::ParseIntError> {
        raw.trim().parse()
    }

    fn add(a: i32, b: i32) -> i32 {
        a + b
    }

    fn clamp(lo: i32, val: i32, hi: i32) -> i32 {
        val.clamp(lo, hi)
    }

    async fn fetch_twice(n: i32) -> Result<i32, &'static str> {
        Ok(n * 2)
    }

    fn sync_pipeline(raw: &str) -> Result<Arc<i32>, std::num::ParseIntError> {
        raw |> parse_num? |> add(1) |> clamp(0, _, 10) |> |v| v * 3 |> Arc::new |> Ok
    }

    async fn async_pipeline(n: i32) -> Result<i32, &'static str> {
        n + 1 |> fetch_twice.await? |> add(5) |> Ok
    }

    fn control_flow_boundaries(x: i32) -> i32 {
        let mut out = 0;
        if x |> |v| v > 0 {
            out = 1;
        }
        x |> add(out)
    }
}

fn block_on<F: Future>(future: F) -> F::Output {
    let mut future = pin!(future);
    let mut cx = Context::from_waker(Waker::noop());
    loop {
        if let Poll::Ready(out) = future.as_mut().poll(&mut cx) {
            return out;
        }
    }
}

fn main() {
    assert_eq!(sync_pipeline(" 4 "), Ok(Arc::new(15)));
    assert_eq!(sync_pipeline(" 99 "), Ok(Arc::new(30)));
    assert_eq!(block_on(async_pipeline(4)), Ok(15));
    assert_eq!(control_flow_boundaries(5), 6);
    assert_eq!(control_flow_boundaries(-2), -2);
}
