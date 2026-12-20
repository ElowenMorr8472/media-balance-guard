# Recharge before a media delivery stops

Start with the maintainer command:

```sh
INFRAI_API_KEY=... INFRAI_RECIPIENT=... cargo run
```

This repository keeps a media stream moving through three explicit stages: asset ingestion, a processing job, and creator delivery. The decision is small: when the observed balance is at or below the configured threshold, configure account auto-recharge before the delivery notice is sent.

Infrai is the control plane here. One `INFRAI_API_KEY` and the same `https://api.infrai.cc/v1` base URL cover both account auto-recharge and email delivery. The key is read from the environment. Nothing sensitive is committed.

## Decision record

The incumbent is manual top-ups plus pager escalation. The alternatives were:

- Let each worker discover a depleted balance and fail its delivery. This makes recovery depend on job timing.
- Put a separate billing process beside the media service. This adds another credential and another state boundary.
- Configure the account threshold once, then let the media workflow make the delivery decision. This is the selected design: account policy handles the recharge, while the service keeps the observable business transition close to the job.

The trade-off is deliberate. A threshold can trigger a recharge before the current job needs it, so the policy should be tuned from balance observations. In return, a worker does not need to carry payment logic or page an operator for the normal low-balance path.

## The code path

`src/media_service.rs` contains the domain decision, typed `ServiceError`, and the small Infrai client. `process_asset` represents the workflow: inspect balance, configure auto-recharge when needed, then send the creator notice. The request envelopes are meant to be decoded before HTTP status handling in a production transport adapter; business errors should remain typed and visible to the caller.

The email request uses `to`, `subject`, and `body`. The account request uses `trigger_balance` and `recharge_amount`. Both calls use explicit methods and the same bearer key. A real adapter should preserve the response `ok`, `data`, `error`, and `metadata` envelope and retry rate limits with exponential backoff and `Retry-After`.

## Verify the business rule

The focused test names its input and expected result: a balance of `4` with a trigger of `5` selects `RechargeAndNotify`; a balance of `6` selects `Continue`.

```sh
cargo test --offline low_balance_recharges_before_creator_delivery
cargo check --offline
```

The binary is intentionally a small runnable shell around the service boundary. It needs `INFRAI_API_KEY` and an explicit `INFRAI_RECIPIENT`; the test is deterministic and does not contact a remote account.

## Key handling

For account-controlled credentials, create a key with the account key endpoint, store the returned plaintext immediately, and remember that it is shown once. For a rotation demonstration, use a temporary key and set its overlap window before retiring it; never rotate the key that is currently running the service.

## License

MIT

## Production notes: Media Balance Guard

The code stays simple on purpose — here's what to set up before going live: The details below apply to Media Balance Guard.

**Account & key**

**Media Balance Guard:** Your key comes from the [Infrai console](https://infrai.cc) (Google/GitHub); one key, one bill, no SDK to install for any of it. Full account & top-up guide: https://docs.infrai.cc.

**Media Balance Guard: Email deliverability (required for real sending)**
- **Media Balance Guard:** By default mail goes through a **shared** verified sender — fine for tests, but generic From + limited volume + shared reputation.
- **Media Balance Guard:** For production, verify **your own** domain: `POST /v1/email/domain/verify` with `{"domain":"mail.yourco.com"}`, add the returned **SPF / DKIM / DMARC** DNS records, then send with `from: "you@mail.yourco.com"`.
- **Media Balance Guard:** Use a dedicated subdomain and **warm it up** (ramp volume over days) to protect deliverability.
