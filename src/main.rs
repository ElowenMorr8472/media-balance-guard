use media_balance_guard::{InfraiClient, MediaAsset, MediaService};
use std::future::Future;
use std::pin::Pin;
use std::task::{Context, Poll, RawWaker, RawWakerVTable, Waker};

fn main() {
    let client = match InfraiClient::from_env() {
        Ok(client) => client,
        Err(error) => {
            eprintln!("service configuration error: {:?}", error);
            return;
        }
    };
    let recipient = match std::env::var("INFRAI_RECIPIENT") {
        Ok(value) if !value.is_empty() => value,
        _ => {
            eprintln!("set INFRAI_RECIPIENT to the creator email before running");
            return;
        }
    };
    let service = MediaService {
        client,
        trigger_balance_usd: 5,
    };
    let asset = MediaAsset {
        asset_id: "asset-demo-001".into(),
        creator_email: recipient,
    };
    let balance_response = match block_on(service.client.balance_request()) {
        Ok(response) => response,
        Err(error) => {
            eprintln!("balance request failed: {:?}", error);
            return;
        }
    };
    let balance = match extract_balance(&balance_response) {
        Some(value) => value,
        None => {
            eprintln!(
                "balance response did not contain a numeric balance: {}",
                balance_response
            );
            return;
        }
    };
    match block_on(service.process_asset(asset, balance)) {
        Ok(decision) => println!("media workflow completed: {:?}", decision),
        Err(error) => eprintln!("media workflow failed: {:?}", error),
    }
}

fn extract_balance(response: &str) -> Option<i64> {
    let marker = "\"balance\"";
    let start = response.find(marker)? + marker.len();
    let value = response[start..]
        .trim_start()
        .strip_prefix(':')?
        .trim_start();
    let end = value.find(|character: char| !character.is_ascii_digit() && character != '-')?;
    value[..end].parse().ok()
}

fn block_on<F: Future>(future: F) -> F::Output {
    fn no_op(_: *const ()) {}
    fn clone(_: *const ()) -> RawWaker {
        RawWaker::new(std::ptr::null(), &VTABLE)
    }
    static VTABLE: RawWakerVTable = RawWakerVTable::new(clone, no_op, no_op, no_op);
    let waker = unsafe { Waker::from_raw(RawWaker::new(std::ptr::null(), &VTABLE)) };
    let mut context = Context::from_waker(&waker);
    let mut future = Box::pin(future);
    loop {
        match Pin::new(&mut future).poll(&mut context) {
            Poll::Ready(value) => return value,
            Poll::Pending => std::thread::yield_now(),
        }
    }
}
