# Payjoin Part 1: BIP 78, When the Receiver Chips In

## Objective

The goal of this article is to help you

- understand what an ordinary Bitcoin payment gives away about you
- understand how a Payjoin makes chain-analysis heuristics draw the wrong conclusions
- follow a BIP 78 payment from BIP 21 URI to broadcast
- understand the one requirement that keeps BIP 78 out of most people's hands

## Requirements

- Familiarity with UTXOs, change outputs and fee rates in sat/vB. [Part 2 of the dummy's guide](../bitcoin/bitcoin-a-dummys-technical-guide-to-the-bitcoin-ecosystem-part-2-addresses.md) covers address types and input sizes in vbytes.

## Introduction

Every on-chain payment publishes its inputs, outputs and amounts for good, and chain-analysis firms read them with a few simple heuristics. Payjoin lets the sender and the receiver build the payment together, so those heuristics give the wrong answer. This part covers the first version, BIP 78, through one shop purchase.

## Your payment leaves a receipt

Let's say Alice buys a pair of headphones from Bob's online shop for 50,000 sats. Her wallet holds one UTXO worth 120,000 sats, and fees are sitting at 10 sat/vB. Her wallet does the obvious thing:

```text
   120,000  (Alice)  ──┬──▶   50,000   Bob
                       └──▶   68,590   Alice's change
                              ──────
                       fee:    1,410   (141 vB x 10 sat/vB)
```

Anyone can read this transaction on-chain and apply two heuristics BIP 78 names. The **common-input-ownership heuristic** says every input belongs to the same person, because spending an input takes its private key. The **change-round-amount heuristic** says a round output is the payment: 50,000 goes to Bob, so the 68,590 must be Alice's change. Now an analyst knows what Alice paid, how much she has left, and which UTXO to follow next.

Neither takes any hacking, and they're right often enough to map who pays whom.

## Two people, one transaction

A Payjoin breaks both by having **Bob add one of his own UTXOs as an input** to Alice's payment. Say Bob adds a 30,000-sat UTXO:

```text
   120,000  (Alice)  ──┐ ┌──▶   80,000   Bob      (50,000 + his own 30,000)
                       ├─┤
    30,000  (Bob)    ──┘ └──▶   67,910   Alice's change
                                ──────
                       fee:      2,090   (209 vB x 10 sat/vB)
```

From the outside this still looks like one person spending two inputs. So the common-input-ownership heuristic now lumps Bob's UTXO in with Alice's, and the change-round-amount heuristic flags the round 80,000 as the payment, when the real amount was 50,000, a number that appears nowhere on-chain. BIP 78 calls this **poisoning** the heuristics: the analyst is confidently wrong, and every conclusion built on it is too.

Bob gets UTXO consolidation out of it. Say he holds forty 5,000-sat UTXOs and fees hit 20 sat/vB: each 68-vB P2WPKH input costs 1,360 sats to spend, over a quarter of its value. Adding one to each sale, partly paid for by the sender's fee contribution, consolidates them without a separate sweep transaction.

## How the two wallets talk

Bob's checkout page shows a normal BIP 21 URI as a QR code, with one extra parameter:

```text
bitcoin:bc1qbob...?amount=0.0005&pj=https://bob-shop.example/payjoin
                                 └──────────────┬──────────────────┘
                                   pj= points to Bob's payjoin endpoint
```

A wallet that doesn't understand `pj=` ignores it and pays normally, so nothing breaks. A wallet that does understand it exchanges the transaction as a **PSBT** (BIP 174, Partially Signed Bitcoin Transaction), which lets each party sign only its own inputs:

```text
 Sender (Alice)                                Receiver (Bob)
       │  1. builds + signs a normal payment           │
       │     (the Original PSBT)                       │
       │──── POST Original PSBT ──────────────────────▶│
       │                                               │ 2. checks it
       │                                               │ 3. adds his input,
       │                                               │    signs only that
       │◀─── Payjoin proposal PSBT ────────────────────│
       │  4. checks Bob's changes                      │
       │  5. re-signs, broadcasts the Payjoin tx       │
```

Alice's Original PSBT is complete and broadcastable, so if Bob's endpoint is down or returns something invalid, she broadcasts it and Bob still gets paid.

She has to sign twice because her `SIGHASH_ALL` signature commits to every input and output. Once Bob adds his input, her first signature no longer matches the transaction.

## The fine print: fees and what Bob can touch

Bob's extra input makes the transaction 68 vB bigger, which means 680 more sats in fees at 10 sat/vB. Alice tells Bob up front how much of that she'll cover, using two optional parameters on her request:

```text
POST /payjoin?v=1&additionalfeeoutputindex=1&maxadditionalfeecontribution=680
```

In plain English: "you may take up to 680 sats from output #1, my change." That's exactly why her change dropped from 68,590 to 67,910. Bob could also cover the 680 himself by reducing his own output instead.

Before re-signing, Alice's wallet checks that the Payjoin proposal stayed inside the rules:

- **Her inputs are untouched:** all of them are still there, unchanged.
- **The payment is the same:** she's still paying 50,000.
- **The fee contribution stayed in bounds:** her change dropped by no more than 680 sats.
- **Nothing was added:** there are no surprise outputs.

Ideally, Bob's input has the same script type as hers. BIP 78 used to forbid mixed input types and has allowed them since September 2024, but mixing P2WPKH and P2TR inputs still fingerprints the transaction.

If any check fails, she broadcasts the Original instead, so she never has to trust Bob.

## Attacks and how BIP 78 handles them

The first is a **UTXO probing attack**. Mallory opens Bob's checkout twenty times and sends twenty Original PSBTs, but never broadcasts a Payjoin. Each time, Bob's endpoint adds an input, so Mallory learns twenty of his UTXOs for free.

BIP 78 makes that expensive. A non-interactive receiver like Bob's shop only accepts Originals that are broadcastable, and can broadcast the Original itself after a one-minute timeout. Twenty probes now means twenty real payments to Bob. Bob also rejects any input he has seen before, and reuses an already exposed UTXO in his next Payjoin instead of revealing a new one.

The second is **output redirection**. If an attacker could tamper with Bob's reply, they might swap his output for their own address. That's why the `pj=` endpoint must use authenticated encryption: HTTPS with certificate validation, or a Tor onion service. Alice can also set `disableoutputsubstitution=true`, which forbids Bob from changing the address his output pays to.

## The catch

Look back at the sequence diagram. The receiver's side is a **live payjoin endpoint** that has to be:

- reachable from the internet at the exact moment Alice pays
- able to answer within seconds
- holding keys that can sign automatically

A merchant running BTCPay Server can do that. Bob getting paid back by a friend on his phone can't: he has no public address, the app is asleep, and he's not going to leave his keys on a server.

## Conclusion

BIP 78 poisons the common-input-ownership and change-round-amount heuristics with one extra input from the receiver, and the sender's checks protect her if he cheats. The price is a live payjoin endpoint, which keeps it at merchants. [Build one](./receive-a-simple-payjoin-using-rust-payjoin/companion-article.md), or see how BIP 77 removes it in [Part 2](./payjoin-part-2-bip-77-async-payjoin-v2.md).

## Useful links

- [BIP 78: A Simple Payjoin Proposal](https://github.com/bitcoin/bips/blob/master/bip-0078.mediawiki)
- [BIP 174: Partially Signed Bitcoin Transactions](https://github.com/bitcoin/bips/blob/master/bip-0174.mediawiki)
- [BIP 21: URI Scheme](https://github.com/bitcoin/bips/blob/master/bip-0021.mediawiki)
- [payjoin.org](https://payjoin.org/)
- [rust-payjoin](https://github.com/payjoin/rust-payjoin)
- Inspired by [Carlos Santos](https://github.com/caarloshenriq)'s [Payjoin write-up](https://www.carlossantos.sh/posts/payjoin-bip77-bip78/), which is well worth reading for a different angle.
