# tallypot-contracts

The Soroban contract behind [Tallypot](https://github.com/tallypot): all-or-nothing
group collections on Stellar.

> In development. Every function in the spec is written and tested. Deployed on
> testnet only, not audited.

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

## Testnet deployment

Deployed on 23 December 2026 with the script above. It holds test money only.

- Contract: [`CB4TMPBFQC6VEMWHJBHBBRUR7QSJNLGZTCAVIZKOCZQXVZI2UAEQUEGA`](https://stellar.expert/explorer/testnet/contract/CB4TMPBFQC6VEMWHJBHBBRUR7QSJNLGZTCAVIZKOCZQXVZI2UAEQUEGA)
- Wasm hash: `10fb3eb1bdfb33e2f8631d980bc443271593130fb8c6e0c4bcdb08c962860ae9`

Both paths were run there with test XLM. Each member pays 5 XLM and the target
is 15 XLM.

| Step | Transactions |
|---|---|
| **Setup** | |
| Deploy the contract | [`36082940`](https://stellar.expert/explorer/testnet/tx/3608294034b8ddeac1addedc71f2c39955a6f5bb14cdebdb5ada28845d115437) |
| Create a group with 3 officers | [`88ca4660`](https://stellar.expert/explorer/testnet/tx/88ca4660eee019fe9edb99bb2ed22db71cadd246e947a54a1ea65a14c1985500) |
| Add 3 members | [`1c491fb3`](https://stellar.expert/explorer/testnet/tx/1c491fb33bbf899b6505e829ffa91964af00b4c17c4c0b14ea944acd80493c50) |
| **Funded: the target is reached** | |
| Open collection 0 | [`ef5f5565`](https://stellar.expert/explorer/testnet/tx/ef5f5565d3cef812e4f1a5ceb448cac48932240a4d007f5826505bb2ad984730) |
| 3 members pay | [`56441b01`](https://stellar.expert/explorer/testnet/tx/56441b01d13d466847f4e7c1767108a55cbd1f5d1b78cf57476e32d00b8a36c2), [`f31aee67`](https://stellar.expert/explorer/testnet/tx/f31aee67743851148294bea78c61214d863582f80e2c6dee5b0c89eb162a6bad), [`6640f2a2`](https://stellar.expert/explorer/testnet/tx/6640f2a2dde3e4dd2ed88c6119e305a4fddb050b137fb1e461e98da232d0a9e8) |
| One officer requests a 12 XLM payout | [`80e83c1d`](https://stellar.expert/explorer/testnet/tx/80e83c1d8564951d7dc576171ccf5e2dddee37618d0789c3d678e5cea1adaf03) |
| A second officer approves it and the payee gets 12 XLM | [`5716e3e2`](https://stellar.expert/explorer/testnet/tx/5716e3e2d65d03480ceb9d6ada42b2f0d5a5456e55950502f861bf968c2243fd) |
| **Failed: the deadline passes first** | |
| Open collection 1 | [`dd20c974`](https://stellar.expert/explorer/testnet/tx/dd20c974718b0dea87f3bd5436e9455d84af96c9af8637c1b90c0ce8db70d2bb) |
| 2 members pay | [`2f5554e6`](https://stellar.expert/explorer/testnet/tx/2f5554e64a691f6b518984c7e99b822dbc2bc23845f018294c8edaf013a18df1), [`99a41315`](https://stellar.expert/explorer/testnet/tx/99a41315319a0fc5807a203fb86e2aa841c9909aec34f074966f14ac75a4d80d) |
| Another account triggers the first member's refund | [`03912cf0`](https://stellar.expert/explorer/testnet/tx/03912cf03c02b0effc672af75c5e6416eff5c9cc6193f70d2df415b61da1a60c) |
| The second member triggers their own refund | [`2e17a7db`](https://stellar.expert/explorer/testnet/tx/2e17a7db5b5dbc4af76ea14890e35e70618beb37355dfbb79c45f3c2db558fa8) |
| **Officers and members** | |
| One officer proposes replacing the third | [`34a37b0f`](https://stellar.expert/explorer/testnet/tx/34a37b0fd7ef2b7b64ba6615a37cb742acd6323a9f87fda38196d6b2d90b807f) |
| Another officer approves it | [`5ae76beb`](https://stellar.expert/explorer/testnet/tx/5ae76bebf733d7c8c6660d7ebcc1597b00c153973223edaad09c9ccb467d43bb) |
| The new officer adds 20 members in one call | [`8d38d07b`](https://stellar.expert/explorer/testnet/tx/8d38d07b886259784ca6d305382774779eb4bae5e53ae9b2fe23ef4309a6c94b) |

## Layout

The contract is in `contracts/tallypot/src`.

| File | Contents |
|---|---|
| `lib.rs` | Public functions; each one calls its module |
| `types.rs`, `errors.rs`, `events.rs`, `storage.rs` | Shared by every module |
| `groups.rs`, `collections.rs` | Groups, members, payments, refunds |
| `payouts.rs`, `officers.rs` | Actions that need two officers |
| `test/` | One test file per module; shared setup in `common.rs` |
