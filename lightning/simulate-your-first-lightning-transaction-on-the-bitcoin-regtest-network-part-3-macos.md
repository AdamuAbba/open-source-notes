# Simulate Your First Lightning Transaction on the Bitcoin Regtest Network, Part 3 (macOS)

## Objective

The goal of this article is to help you

- connect the two Lightning nodes as peers
- open a payment channel from `lnd1` to `lnd2` and confirm it
- create an invoice on `lnd2` and inspect it from `lnd1`
- pay the invoice from `lnd1`
- close the channel and shut everything down
- celebrate with a cold bottle of beer

## Requirements

- Read [Part 1](./simulate-your-first-lightning-transaction-on-the-bitcoin-regtest-network-part-1-macos.md) and [Part 2](./simulate-your-first-lightning-transaction-on-the-bitcoin-regtest-network-part-2-macos.md) first
- `bitcoind` running on regtest, and both `lnd1` and `lnd2` running with their wallets created, as Part 2 leaves them

## Introduction

Welcome to the final part of the series. If you're as happy as I am to finally send a Lightning payment, let's get right to it. A channel's capacity is fixed when it opens: 100,000 sats here. Payments don't change the capacity; they move liquidity between the two balances. Seen from `lnd1`, that's its `local_balance` and `lnd2`'s `remote_balance`. Here's how they move at each step, with the real numbers from this article:

```text
1. openchannel 100,000        on-chain: funding tx 0e5e4d4f...
┌────────────────────────────┬────────────────────────────┐
│ local (lnd1): 96,530       │ remote (lnd2): 0           │
└────────────────────────────┴────────────────────────────┘
  capacity 100,000 = 96,530 + 3,140 commit fee + 330 anchor

2. payinvoice 50,000          off-chain: new commitment tx, fee 0
┌────────────────────────────┬────────────────────────────┐
│ local (lnd1): 46,530       │ remote (lnd2): 50,000      │
└────────────────────────────┴────────────────────────────┘
  capacity unchanged; commit fee 2,810 + two 330 anchors

3. closeallchannels           on-chain: closing tx 9b9e88ee...
┌────────────────────────────┬────────────────────────────┐
│ local ▶ lnd1's wallet      │ remote ▶ lnd2's wallet     │
└────────────────────────────┴────────────────────────────┘
  lnd2 receives 50,000; lnd1, the opener, pays the closing fee
```

## Connect the nodes as peers

Right now `lnd1` has no peers:

**command:**

```zsh
lncli1 listpeers
```

**output:**

```json
{
  "peers": []
}
```

To connect, `lnd1` needs `lnd2`'s `identity_pubkey`:

**command:**

```zsh
lncli2 getinfo
```

**output:**

```json
{
    "version":  "0.17.0-beta commit=fn/v1.0.1-85-ge31d15989",
    "commit_hash":  "e31d1598932a814c2d44b774e5110746295df711",
    "identity_pubkey":  "024baa5e16c118f42cddd95fd828b32fa8dfcfea55fa384e89e2da0f3b96fc4579",
    "alias":  "024baa5e16c118f42cdd",
...
}
```

Connect using that pubkey, plus the host and the p2p port we gave `lnd2` in Part 1:

**command:**

```zsh
lncli1 connect 024baa5e16c118f42cddd95fd828b32fa8dfcfea55fa384e89e2da0f3b96fc4579@localhost:9734
lncli1 listpeers
```

**output:**

```json
{
    "status": "connection to 024baa5e16c118f42cddd95fd828b32fa8dfcfea55fa384e89e2da0f3b96fc4579@127.0.0.1:9734 initiated"
}
{
    "peers":  [
        {
            "pub_key":  "024baa5e16c118f42cddd95fd828b32fa8dfcfea55fa384e89e2da0f3b96fc4579",
            "address":  "127.0.0.1:9734",
            "bytes_sent":  "394",
            "bytes_recv":  "394",
            "sat_sent":  "0",
            "sat_recv":  "0",
            "inbound":  false,
            "ping_time":  "-1",
            "sync_type":  "ACTIVE_SYNC",
            ...
}]}
```

## Open a payment channel

On-chain, a payment channel is a single funding output: a 2-of-2 multisig that only both nodes together can spend. Off-chain, every payment updates the commitment transactions that say how that output would be paid out. `lnd1` funds this one with 100,000 sats:

**command:**

```zsh
lncli1 openchannel 024baa5e16c118f42cddd95fd828b32fa8dfcfea55fa384e89e2da0f3b96fc4579 100000
```

**output:**

```json
{
  "funding_txid": "0e5e4d4f8f793cddd9370eb81140d5bc168b0e32200a3a17177d9e4da26607b0"
}
```

LND won't use a channel until its funding transaction has a few confirmations (three by default). Until then, the channel only shows up under `lncli1 pendingchannels`. Mine some blocks:

**command:**

```zsh
bitcoin-cli -generate 10
```

**output:**

```json
{
  "address": "bcrt1q5ltxhvn3essvq5ldzpfrvlhul73auec4ekg4fk",
  "blocks": [
    "518ab6ab9e6e93ef03be2da8a8f728358cb0d4270126d1770cdb223df52f9f11",
    "01f8a4a87c0c8c98697458e42bdb459af095ba90ad9ae165ac3c31be9addf447",
    "3880fe05eaf1cff356d7b035d619704a6b93893b225fb31a938ca7275488229c",
    "11e52d12e2d7547dd1f47a44d088bd59fd73c7c436b4076c03e51d78a3fba25e",
    ...
  ]
}
```

Now check the channel:

**command:**

```zsh
lncli1 listchannels
```

**output:**

```json
{
    "channels":  [
        {
            "active":  true,
            "remote_pubkey":  "024baa5e16c118f42cddd95fd828b32fa8dfcfea55fa384e89e2da0f3b96fc4579",
            "channel_point":  "0e5e4d4f8f793cddd9370eb81140d5bc168b0e32200a3a17177d9e4da26607b0:0",
            "chan_id":  "735573279047680",
            "capacity":  "100000",
            "local_balance":  "96530",
            "remote_balance":  "0",
            "commit_fee":  "3140",
            "commit_weight":  "772",
            "fee_per_kw":  "2500",
            "unsettled_balance":  "0",
            "total_satoshis_sent":  "0",
            "total_satoshis_received":  "0",
            ...
        }
    ]
}
```

Take a look at the balances. The channel holds 100,000 sats, but `local_balance` is only 96,530. `lnd1` opened the channel, so it pays the commitment transaction's fee and both of its anchor outputs: a 2,810-sat base fee plus 2 × 330 sats. An anchor output lets its node fee-bump the commitment transaction later with child-pays-for-parent (CPFP). While `remote_balance` is 0, `lnd2`'s anchor output isn't created, so its 330 sats go to the fee instead. That's why `commit_fee` shows 3,140 (2,810 + 330), and the commitment transaction has one 330-sat anchor. All the liquidity starts on `lnd1`'s side: `lnd1` has 96,530 sats of outbound liquidity and no inbound liquidity, so right now `lnd1` can pay `lnd2`, but `lnd2` can't pay `lnd1` anything yet.

## Create an invoice on lnd2

**command:**

```zsh
lncli2 addinvoice --amt 50000
```

**output:**

```json
{
  "r_hash": "28f35ccf79cfc8545351ae362b4fdb0f85437ddf452c1aebd399227607e0eb6e",
  "payment_request": "lnbcrt500u1pja5y06pp59re4enmeely9g5634cmzkn7mp7z5xlwlg5kp467nny38vplqadhqdqqcqzzsxqyz5vqsp58p5xllcxwt76rt7hjtjwuec2n5sfgv2t9kkc6vplrhsk2edj6ndq9qyysgqs8aysfmfz60jexh03kq27cmpym5qw8hw55wac4mqmj6t684t48u89kqaw0m7y0xuyygh5uuj95643gde3vse7zxgtu4aycfwfwk5z3cqfwmtp7",
  "add_index": "1",
  "payment_addr": "38686fff0672fda1afd792e4ee670a9d2094314b2dad8d303f1de16565b2d4da"
}
```

The `payment_request` is the BOLT 11 invoice you'd normally see as a QR code, and its human-readable part already tells you a lot. The prefix is `ln` plus the currency prefix `bcrt` (Bitcoin regtest), and `500u` is the amount: 500 with the multiplier `u` (micro), so 0.0005 BTC, which is 50,000 sats.

`lnd1` can decode the invoice before paying it:

**command:**

```zsh
lncli1 decodepayreq lnbcrt500u1pja5y06pp59re4enmeely9g5634cmzkn7mp7z5xlwlg5kp467nny38vplqadhqdqqcqzzsxqyz5vqsp58p5xllcxwt76rt7hjtjwuec2n5sfgv2t9kkc6vplrhsk2edj6ndq9qyysgqs8aysfmfz60jexh03kq27cmpym5qw8hw55wac4mqmj6t684t48u89kqaw0m7y0xuyygh5uuj95643gde3vse7zxgtu4aycfwfwk5z3cqfwmtp7
```

**output:**

```json
{
    "destination":  "024baa5e16c118f42cddd95fd828b32fa8dfcfea55fa384e89e2da0f3b96fc4579",
    "payment_hash":  "28f35ccf79cfc8545351ae362b4fdb0f85437ddf452c1aebd399227607e0eb6e",
    "num_satoshis":  "50000",
    "timestamp":  "1708790266",
    "expiry":  "86400",
    "description":  "",
    "description_hash":  "",
    "fallback_addr":  "",
    "cltv_expiry":  "80",
    "route_hints":  [],
    "payment_addr":  "38686fff0672fda1afd792e4ee670a9d2094314b2dad8d303f1de16565b2d4da",
    "num_msat":  "50000000",
    "features":  {
        "8":  {
            "name":  "tlv-onion",
            "is_required":  true,
            "is_known":  true
        },
        ...
    }
    ...
}
```

The `destination` is `lnd2`'s pubkey and the amount is 50,000 sats, so it's the invoice we expect.

## Pay the invoice from lnd1

Time for `lnd1` to pay up. Run the command and confirm with `yes`:

**command:**

```zsh
lncli1 payinvoice lnbcrt500u1pja5y06pp59re4enmeely9g5634cmzkn7mp7z5xlwlg5kp467nny38vplqadhqdqqcqzzsxqyz5vqsp58p5xllcxwt76rt7hjtjwuec2n5sfgv2t9kkc6vplrhsk2edj6ndq9qyysgqs8aysfmfz60jexh03kq27cmpym5qw8hw55wac4mqmj6t684t48u89kqaw0m7y0xuyygh5uuj95643gde3vse7zxgtu4aycfwfwk5z3cqfwmtp7
```

**output:**

```zsh
Payment hash: 28f35ccf79cfc8545351ae362b4fdb0f85437ddf452c1aebd399227607e0eb6e
Description:
Amount (in satoshis): 50000
Fee limit (in satoshis): 2500
Destination: 024baa5e16c118f42cddd95fd828b32fa8dfcfea55fa384e89e2da0f3b96fc4579
Confirm payment (yes/no): yes
+------------+--------------+--------------+--------------+-----+----------+-----------------+----------------------+
| HTLC_STATE | ATTEMPT_TIME | RESOLVE_TIME | RECEIVER_AMT | FEE | TIMELOCK | CHAN_OUT | ROUTE |
+------------+--------------+--------------+--------------+-----+----------+-----------------+----------------------+
| SUCCEEDED | 0.086 | 0.565 | 50000 | 0 | 761 | 735573279047680 | 024baa5e16c118f42cdd |
+------------+--------------+--------------+--------------+-----+----------+-----------------+----------------------+
Amount + fee: 50000 + 0 sat
Payment hash: 28f35ccf79cfc8545351ae362b4fdb0f85437ddf452c1aebd399227607e0eb6e
Payment status: SUCCEEDED, preimage: 071ae531770166a26d7b42a82a6215776a4f90f1e9935c1f225077158b3782c9
```

How does `lnd1` know the payment really arrived? When `lnd2` created the invoice, it generated a random 32-byte payment preimage and put its SHA256 hash, the payment hash (`r_hash` in LND), in the invoice. The payment only completes once `lnd2` reveals the preimage, and anyone can check that hashing it gives the payment hash. That makes the preimage the proof of payment.

The routing fee was 0 because the route was a single hop, our own channel, with no intermediate nodes to pay. Nothing touched the blockchain either. Instead, the two nodes signed new commitment transactions, first adding the payment as a hashed time-locked contract (HTLC) and then settling it, which moved 50,000 sats of liquidity from `lnd1`'s local balance (96,530 → 46,530) to `lnd2`'s. Now that `lnd2` has a balance, its anchor output exists too, so `commit_fee` drops back to the 2,810 base fee.

`lnd2` can look the invoice up by its payment hash:

**command:**

```zsh
lncli2 lookupinvoice 28f35ccf79cfc8545351ae362b4fdb0f85437ddf452c1aebd399227607e0eb6e
```

**output:**

```json
{
    "memo":  "",
    "r_preimage":  "071ae531770166a26d7b42a82a6215776a4f90f1e9935c1f225077158b3782c9",
    "r_hash":  "28f35ccf79cfc8545351ae362b4fdb0f85437ddf452c1aebd399227607e0eb6e",
    "value":  "50000",
    "value_msat":  "50000000",
    "settled":  true,
    "creation_date":  "1708790266",
    "settle_date":  "1708793723",
    "payment_request":  "lnbcrt500u1pja5y06pp59re4enmeely9g5634cmzkn7mp7z5xlwlg5kp467nny38vplqadhqdqqcqzzsxqyz5vqsp58p5xllcxwt76rt7hjtjwuec2n5sfgv2t9kkc6vplrhsk2edj6ndq9qyysgqs8aysfmfz60jexh03kq27cmpym5qw8hw55wac4mqmj6t684t48u89kqaw0m7y0xuyygh5uuj95643gde3vse7zxgtu4aycfwfwk5z3cqfwmtp7",
    "description_hash":  "",
    "expiry":  "86400",
    "fallback_addr":  "",
    "cltv_expiry":  "80",
    "route_hints":  [],
...
}
```

`"settled": true` means the invoice has been paid, and `r_preimage` is the same preimage `lnd1` got back.

## Close the channel and shut down

All good things must come to an end. Run this from either node and type `yes` when it asks whether you really want to close all channels:

**command:**

```zsh
lncli2 closeallchannels
```

**output:**

```json
{
  "remote_pub_key": "02e0810d836946eebaeb9186c45ebb0c2d17294890ec67f488c9127de4d51dd3cd",
  "channel_point": "0e5e4d4f8f793cddd9370eb81140d5bc168b0e32200a3a17177d9e4da26607b0:0",
  "closing_txid": "9b9e88eec1d3708d97588088e6e40cd0d3cc65163baabb5215445785268f5b78",
  "error": ""
}
```

Closing is the one step that goes back on-chain. `closeallchannels` performs a mutual close (also called a cooperative close): both nodes sign a closing transaction, `closing_txid`, that pays each node its final balance. `lnd2` gets its 50,000 sats, and `lnd1`, as the channel opener, gets the rest of the 100,000 minus the whole closing fee. Until a block confirms it, the channel sits under `pendingchannels` as waiting to close, and `lncli2 listchannels` already returns an empty `"channels": []`.

Finally, stop all three daemons:

**command:**

```zsh
lncli1 stop && lncli2 stop && bitcoin-cli stop
```

**output:**

```zsh
Bitcoin Core stopping
```

## Conclusion

That's the end of a three-part journey: two Lightning nodes, one channel and a 50,000-sat payment that settled in under a second without touching the blockchain. Only opening and closing the channel went on-chain. Time for that beer.

## Useful links

- [BOLT 11: Invoice Protocol for Lightning Payments](https://github.com/lightning/bolts/blob/master/11-payment-encoding.md)
- [Lightning Labs: LND API reference](https://lightning.engineering/api-docs/api/lnd/)
- [Part 1](./simulate-your-first-lightning-transaction-on-the-bitcoin-regtest-network-part-1-macos.md) and [Part 2](./simulate-your-first-lightning-transaction-on-the-bitcoin-regtest-network-part-2-macos.md) of this series
