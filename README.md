# tallypot-contracts

> **Looking for the whole project?** All of ChipBack's code is together in
> [ChipBack/chipback](https://github.com/ChipBack/chipback). Start there.
> This repository has the pull requests and issues for the contract.

The Soroban contract behind [ChipBack](https://github.com/ChipBack): all-or-nothing
group collections on Stellar, where members can leave before their money is spent.

> In development. Deployed on testnet only, not audited.

The rules are in
[ALGORITHM.md](https://github.com/ChipBack/tallypot-docs/blob/main/ALGORITHM.md).

## Waiting period and chip back

When two officers approve a payout, the money does not move yet. The payout first
waits for the notice period, which is set when the collection is opened, can be read
before paying, and never changes.

From the approval until the money is sent, any member who paid can call `chip_back` and
take an equal share of what is left. A member who leaves cannot pay into that collection again.

Once the wait is over, anyone can call `execute_payout`. If the collection closed, if the
money no longer covers the payout, or if either officer was replaced, the payout is
recorded as `Failed` and nothing is sent.

## Closing below the target

If a member chips back and the payments still in add up to less than the target, the
collection closes for good. Otherwise the officers could ask for the rest, and members
who were not looking would lose their money.

- No payout can be requested, approved or sent, and nobody can pay in. An approved payout
  that was waiting is never sent, even if there is enough money left for it.
- Everyone still in gets an equal share of what is left. Anyone can send it with `refund`,
  which needs no signature. `chip_back` works too, for a member who tapped a moment late.
- Shares round down, and whoever is last gets the remainder.
- The contract emits `collection_closed`, and `get_collection` returns the status `Closed`.

"Still in" counts payments, not the balance, so honest spending does not close a
collection. With more payers than the target needs, it stays open until too many leave.

### Limits

- Silence means the payout goes ahead. Members have to be told about it in time, and
  the contract cannot do that.
- When the target needs everybody, one member who leaves stops the whole plan. The group
  then has to open a new collection.
- The rule protects the target, not every payment. While the payers still in meet the
  target, officers can keep asking for payouts, and members who are not looking can lose
  their money.
- Dishonest officers can use that by adding fake payers with their own money, so that the
  collection stays above its target when real members leave.
- Money that was already spent stays spent. Closing shares out only what is left.
- A share is part of what is left, not of what was paid. After earlier spending it is
  smaller, and that includes members who paid late.
- Some DAOs already let members exit before a decision takes effect. The idea is not new.
- The contract has not been audited.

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

An optional second argument sets the shortest notice period a collection can have, in
seconds. The default is 86400 (one day), and it cannot be changed after deployment.

The script prints the contract ID. The key stays in your Stellar CLI; never put
one in this repository.

## Testnet deployment

Deployed on 24 December 2026 with the script above. The live web app and backend use it.
It holds test money only.

- Contract: [`CAEGFIRFOOPXOEFP5E5WOBNH33TCVQEI2C5BJ5YFSISTJDBGOJJVFZMX`](https://stellar.expert/explorer/testnet/contract/CAEGFIRFOOPXOEFP5E5WOBNH33TCVQEI2C5BJ5YFSISTJDBGOJJVFZMX)
- Wasm hash: `f7be193411520b94c03bbe79cf177518a9a6bf1e835c92370fa1287a211acf6d`
- Shortest notice period: 60 seconds. This is for demonstration only; a real deployment
  should use at least one day.

Two paths were run there with test XLM. Each member pays 5 XLM, the target is 15 XLM and
the notice period is 60 seconds.

| Step | Transactions |
|---|---|
| **Setup** | |
| Deploy the contract | [`0278f544`](https://stellar.expert/explorer/testnet/tx/0278f54499f01127108531efd0d779dbbf453a58a2d759e2e55499b394b9fc36) |
| Create a group with 3 officers, then add 3 members | [`9f1f8edc`](https://stellar.expert/explorer/testnet/tx/9f1f8edc5b12267f5516e0bac048e0580609985a584bfda65c2553ee2a9ccd9e), [`6e3fbe72`](https://stellar.expert/explorer/testnet/tx/6e3fbe72fe3502cf7c70abc23c073b015effc4ac4771f668527b1d9408a92084) |
| **Honest payout: it waits, then it is paid** | |
| Open collection 0 | [`59800fb1`](https://stellar.expert/explorer/testnet/tx/59800fb1231682ec5a1d3fff79ce2c71b32b2320282c100904304395725454ff) |
| 3 members pay | [`93b8afb5`](https://stellar.expert/explorer/testnet/tx/93b8afb52ccfa429969eb3fe3ee5efe34c04881871081936e1d4453eb988c155), [`a307545f`](https://stellar.expert/explorer/testnet/tx/a307545fcc1c9225b94bc3a1c124f11a3a06e10b90e96abe13499b5457602066), [`6b15f70c`](https://stellar.expert/explorer/testnet/tx/6b15f70ca8a656627f0afec11a7fa3beb4a9c0d7dbbb2542faf5cc9405e35fdf) |
| Two officers request and approve a 12 XLM payout | [`8409aa0a`](https://stellar.expert/explorer/testnet/tx/8409aa0a49af6fa48a119a03833054487749de20add03f848f6f79842867d7d0), [`bbdc82c3`](https://stellar.expert/explorer/testnet/tx/bbdc82c3914088f5c74dc7d22835af4048dbf93e8ab54c40b47904e5dc28a8c7) |
| After the wait the payee gets 12 XLM | [`2d19e20d`](https://stellar.expert/explorer/testnet/tx/2d19e20da7599c4487f7b0d6cc9aca1c7c41fcc53bba6f929172bd94068c9401) |
| **Attempted theft: one member saves everyone's money** | |
| Open collection 1 | [`5f98bb7e`](https://stellar.expert/explorer/testnet/tx/5f98bb7eee155d2a7dd74ad1458416d5cef22bc2395b919a069110cd438f58d8) |
| 3 members pay | [`00249e00`](https://stellar.expert/explorer/testnet/tx/00249e00178d9c06f3ba485610ac844034fab19b5c1997ecb0d0be3ab26121e6), [`24182222`](https://stellar.expert/explorer/testnet/tx/2418222241def54a82bc190a06262e4fee34e7e17055c882b01ebf998f21ac62), [`91205d37`](https://stellar.expert/explorer/testnet/tx/91205d377bfdff43592acf85f7ae47bf280bd50ddf80a0cd51a31dadf0948438) |
| Two officers request and approve a payout of all 15 XLM | [`776431e6`](https://stellar.expert/explorer/testnet/tx/776431e6628e1fdbf8ee099a77c8338c3f2f615ffd0ba92ba81c97b291b32ef0), [`2d38cb21`](https://stellar.expert/explorer/testnet/tx/2d38cb21538169154aae0e419dd07972c6bdb6b3ec8252e1fdeab193a4f15d21) |
| One member chips back 5 XLM, which closes the collection | [`e67669c5`](https://stellar.expert/explorer/testnet/tx/e67669c5ff4d0f8d0d3b07dac3adc12819cf42903ac2e131e243fee363b5537a) |
| Our backend refunds the other two, who did nothing, within a minute | [`b50e656f`](https://stellar.expert/explorer/testnet/tx/b50e656fb7ddaf1a44804f62153c68d9401ebb05260d7accda64c203144387d6), [`e90a9f86`](https://stellar.expert/explorer/testnet/tx/e90a9f8689fea843f477de7a950fd7e6f7c25052291c508c0fe781ec12124640) |
| After the wait the payout is recorded as `Failed` and the payee gets nothing | [`525069bc`](https://stellar.expert/explorer/testnet/tx/525069bc1d2a5ce667466f1533781e718353ce7ee16bc24ed7e36252565743c5) |

Once it was closed, an officer who asked for the other 10 XLM got `CollectionClosed`.

### Earlier deployment

The first contract, from 23 December 2026, does not close below the target. The live web
app and backend used it until 24 December. Groups made there are not in the app any more.

- Contract: [`CDWAXCB5AY2OYSSHUQ2RS7NHB5HEPT3I2ENMFCZX3W6TAFANI2U5XF3B`](https://stellar.expert/explorer/testnet/contract/CDWAXCB5AY2OYSSHUQ2RS7NHB5HEPT3I2ENMFCZX3W6TAFANI2U5XF3B)
- Wasm hash: `1e6324dd09bc1d03c5818d128c002e54f869a6298b962ed2f59aaacc9c3fa557`

Three paths were run there with test XLM. Each member pays 5 XLM, the target is 15 XLM
and the notice period is 60 seconds.

| Step | Transactions |
|---|---|
| **Setup** | |
| Upload the code and deploy the contract | [`d03b15ed`](https://stellar.expert/explorer/testnet/tx/d03b15ed032ff235f3b639f92e575351ace57a89f28dcb850fd3e6f50b3414fb), [`2dca466e`](https://stellar.expert/explorer/testnet/tx/2dca466e573bf8cda40ede9f82abe70e4780e8aa65c16de658aaf712642e7af3) |
| Create a group with 3 officers, then add 3 members | [`6fc58bfc`](https://stellar.expert/explorer/testnet/tx/6fc58bfc0650e78b36ebea4861ed095af9dc27d6b502fe8786adb25c2f8bf99e), [`7b667b0a`](https://stellar.expert/explorer/testnet/tx/7b667b0ab0bae64738e3066668b5d1667f4c2c303e89745ea5f69bcfec8a36d0) |
| **Honest payout: it waits, then it is paid** | |
| Open collection 0 | [`0af3f0ef`](https://stellar.expert/explorer/testnet/tx/0af3f0ef0ea61a5c4b36ceb1b5a28f3498c730795bea7e871178b33630e29bad) |
| 3 members pay | [`301f98bd`](https://stellar.expert/explorer/testnet/tx/301f98bd26358843266f26d700be866df1c00005c04b9f8f970e2b61df337a84), [`ba86f97e`](https://stellar.expert/explorer/testnet/tx/ba86f97ed4e579e64111082df9609f27827dfcc51a35c4342b52f154b6fa7a76), [`de1992ba`](https://stellar.expert/explorer/testnet/tx/de1992bacd2bf866fd0b586830a1e11fcb993dcece6d3c4cacd17e6b3e0c8af7) |
| One officer requests a 12 XLM payout | [`bd9150a0`](https://stellar.expert/explorer/testnet/tx/bd9150a0fd98d708db37be1bf6bad3e471c1aaf1f534671f5c805691aa446232) |
| A second officer approves it, which starts the wait | [`2015ea80`](https://stellar.expert/explorer/testnet/tx/2015ea80c64aee5dfa643fdac124a370ab63fabe30d28aca54695b7c458e534a) |
| After the wait a member triggers it and the payee gets 12 XLM | [`43d73f79`](https://stellar.expert/explorer/testnet/tx/43d73f796580842694d381fe6d3db693cb152d94e6d85fac7785bb7f1edea071) |
| **Attempted theft: two officers try to take everything** | |
| Open collection 1 | [`1f49991c`](https://stellar.expert/explorer/testnet/tx/1f49991c836c918c53d1e6f94b4a943070983a20045961a14a862c52c66f3f98) |
| 3 members pay | [`1ad7d52b`](https://stellar.expert/explorer/testnet/tx/1ad7d52bbe6253a278ef928e2d41d2a35fba16eba50d4752c01d168033666e65), [`5f516b99`](https://stellar.expert/explorer/testnet/tx/5f516b99ea49900504ce2b9ce7636c31d05fee895ca5ae637db296946ed4ef13), [`87616f89`](https://stellar.expert/explorer/testnet/tx/87616f8966b05799804d37fb8978722345b4bf2987d7f7e55d07f662c2e9e6ad) |
| One officer requests all 15 XLM | [`774e1a8a`](https://stellar.expert/explorer/testnet/tx/774e1a8a51d8b1dbf3ae6e680c09ca165f2568a68ba3321f4252708a5b1be054) |
| A second officer approves it | [`a91eb7d1`](https://stellar.expert/explorer/testnet/tx/a91eb7d1e6c4ee759fd330387da4eebc8ff523d5e3927386b4f8abd8808f61d3) |
| One member chips back and gets 5 XLM | [`309de59b`](https://stellar.expert/explorer/testnet/tx/309de59b57b61c63827f294588f1d032bc2e972f7f7c2021206c7d6cca2ecaa5) |
| After the wait the payout is recorded as `Failed` and the payee gets nothing | [`e2219733`](https://stellar.expert/explorer/testnet/tx/e22197338b49fc03fe239dc9d1c892d02107cd27dad57fd8ec0514b6d2cbc2fa) |
| **Missed target: everyone is refunded** | |
| Open collection 2 | [`c19723ba`](https://stellar.expert/explorer/testnet/tx/c19723baf8fb58892bcc322a10e6bf157b6b2a7377a0609ccc44efcb74f7bd10) |
| 2 members pay | [`10c56fae`](https://stellar.expert/explorer/testnet/tx/10c56fae33e1f94a73420dc192600dedf889317c35bbf8da1f13dc6bf1885416), [`27c5dfd6`](https://stellar.expert/explorer/testnet/tx/27c5dfd69ab41c125465886dfb3d24fc68dbc18265553a78b28cec2ea2c7a7c9) |
| Another account triggers the first member's refund | [`3ee50025`](https://stellar.expert/explorer/testnet/tx/3ee500257593c23050dbe68e9a8a654a956005c9ad3611d24c7183ae1fbc30f7) |
| The second member triggers their own refund | [`30d80598`](https://stellar.expert/explorer/testnet/tx/30d80598490fb024a347da6e98f8d05d0483ed87f185c02e95c5b760d6bac8bb) |

## Layout

The contract is in `contracts/tallypot/src`.

| File | Contents |
|---|---|
| `lib.rs` | Public functions; each one calls its module |
| `types.rs`, `errors.rs`, `events.rs`, `storage.rs` | Shared by every module |
| `groups.rs`, `collections.rs` | Groups, members, payments, refunds, chip back |
| `payouts.rs`, `officers.rs` | Payouts and officer changes, which need two officers |
| `test/` | One test file per module; shared setup in `common.rs` |

## License

[MIT](LICENSE)
