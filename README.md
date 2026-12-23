# tallypot-contracts

The Soroban contract behind [Tallypot](https://github.com/tallypot): all-or-nothing
group collections on Stellar.

> In development. Every function in the spec is written and tested. Not deployed,
> not audited.

The rules are in
[ALGORITHM.md](https://github.com/tallypot/tallypot-docs/blob/main/ALGORITHM.md).

## Build and test

Needs [Rust](https://rustup.rs) and
[Stellar CLI](https://developers.stellar.org/docs/tools/cli/install-cli) 30 or later.

```bash
cargo test
stellar contract build
```

## Deploy to testnet

```bash
stellar keys generate tallypot-deployer --network testnet --fund
scripts/deploy-testnet.sh tallypot-deployer
```

The script prints the contract ID. The key stays in your Stellar CLI; never put
one in this repository.

## Layout

The contract is in `contracts/tallypot/src`.

| File | Contents |
|---|---|
| `lib.rs` | Public functions; each one calls its module |
| `types.rs`, `errors.rs`, `events.rs`, `storage.rs` | Shared by every module |
| `groups.rs`, `collections.rs` | Groups, members, payments, refunds |
| `payouts.rs`, `officers.rs` | Actions that need two officers |
| `test/` | One test file per module; shared setup in `common.rs` |
