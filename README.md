# tallypot-contracts

The Soroban contract behind [Tallypot](https://github.com/tallypot): all-or-nothing
group collections on Stellar.

> In development. The shared types and helpers are in place; most functions are not
> written yet. Not deployed, not audited.

The rules are in
[ALGORITHM.md](https://github.com/tallypot/tallypot-docs/blob/main/ALGORITHM.md).

## Build and test

Needs [Rust](https://rustup.rs) and
[Stellar CLI](https://developers.stellar.org/docs/tools/cli/install-cli) 30 or later.

```bash
cargo test
stellar contract build
```

## Layout

Everything is in `contracts/tallypot/src`.

| File | Contents |
|---|---|
| `lib.rs` | Public functions; each one calls its module |
| `types.rs`, `errors.rs`, `events.rs`, `storage.rs` | Shared by every module |
| `groups.rs`, `collections.rs` | Groups, members, payments, refunds |
| `payouts.rs`, `officers.rs` | Actions that need two officers |
| `test/` | One test file per module; shared setup in `common.rs` |
