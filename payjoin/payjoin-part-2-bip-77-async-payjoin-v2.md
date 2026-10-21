# Payjoin Part 2: BIP 77, Payjoin Without a Server

## Objective

The goal of this article is to help you

- understand how BIP 77 lets a phone wallet receive a Payjoin
- read the session parameters inside a BIP 77 URI
- understand how the directory relays messages it can't read, from senders it can't identify
- understand what happens when someone drops out halfway, and what still leaks

## Requirements

- Read [Part 1](./payjoin-part-1-bip-78-synchronous-payjoin-v1.md) first. This part reuses its worked example, its Original PSBT and its sender checks.

## Introduction

We're keeping the numbers from Part 1: Alice pays Bob 50,000 sats, Bob adds a 30,000-sat input, and the final transaction is 209 vB with a 2,090-sat fee. The transaction doesn't change at all in BIP 77. What changes is how the two wallets reach each other.

This time Bob isn't a shop. He's a friend Alice owes for dinner, and his wallet is an app on a phone that's locked in his pocket. Under BIP 78, Alice's wallet would try to reach Bob's payjoin endpoint, find nothing, and fall back to a plain payment.

## How BIP 77 works

BIP 77 (Async Payjoin), written by [Dan Gould](https://github.com/DanGould) and [Yuval Kogman](https://github.com/nothingmuch), gives Bob a **mailbox** on a store-and-forward server called the **directory**. Alice posts her Original PSBT there, and Bob fetches it whenever his app next wakes up. Bob's Proposal PSBT goes into a second mailbox that Alice polls. Neither of them runs a server or needs to be online at the same time as the other. Here's that over an actual evening:

```text
┌───────────┬───────────────────────┬────────────────────┬────────────────────────┐
│ Time      │ Alice                 │ Directory          │ Bob                    │
├───────────┼───────────────────────┼────────────────────┼────────────────────────┤
│ Mon 20:55 │                       │                    │ makes request,         │
│           │                       │                    │ locks phone            │
├───────────┼───────────────────────┼────────────────────┼────────────────────────┤
│ Mon 21:04 │ posts Original PSBT   │ Bob's mailbox: 1   │                        │
├───────────┼───────────────────────┼────────────────────┼────────────────────────┤
│ Mon 21:06 │ closes app            │                    │                        │
├───────────┼───────────────────────┼────────────────────┼────────────────────────┤
│ Tue 07:31 │                       │ Bob fetches it;    │ opens app, adds input, │
│           │                       │ Alice's mailbox: 1 │ posts Proposal PSBT    │
├───────────┼───────────────────────┼────────────────────┼────────────────────────┤
│ Tue 08:10 │ fetches the Proposal, │                    │                        │
│           │ signs, broadcasts     │                    │                        │
└───────────┴───────────────────────┴────────────────────┴────────────────────────┘
```

Eleven hours passed between Alice tapping Send and the Payjoin transaction going out, and at no point were both of them online.

## What's hiding in the URI

Bob's BIP 21 URI looks like this, shortened here:

```text
BITCOIN:BC1QBOB...?amount=0.0005&pjos=0&pj=HTTPS://PAYJO.IN/TXJCGKTKXLUUZ%23EX1...-OH1...-RK1...
                                           └───────────────┘└───────────┘└─┘└──────────────────┘
                                               directory       Short ID   #       fragment
```

The fragment after the `#` (written `%23`) holds three session parameters:

```text
┌───────────┬──────────────────────────────────────────────────────────────────┐
│ Parameter │ Meaning                                                          │
├───────────┼──────────────────────────────────────────────────────────────────┤
│ EX1...    │ session expiration, in Unix time (say, 24 hours from now)        │
│ OH1...    │ the directory's OHTTP key configuration (its Gateway public key) │
│ RK1...    │ the receiver key: Bob's public key for this one session          │
└───────────┴──────────────────────────────────────────────────────────────────┘
```

That `#` isn't there by accident. HTTP clients never send a URL's fragment to the server, so the receiver key travels straight from Bob's screen to Alice's camera and never passes through the directory. The mailbox's Short ID is derived from that key, and Bob makes a new key for every session, so two of his requests can't be linked together.

Everything is uppercase so the QR code can use alphanumeric mode, which packs the characters more tightly and makes the code smaller.

## A mailbox nobody can read

A server in the middle sounds worse than Part 1, where Alice talked directly to Bob. BIP 77 adds two layers of protection.

**Layer one: end-to-end encryption.** Alice encrypts her Original PSBT to the receiver key with **HPKE** (Hybrid Public Key Encryption, RFC 9180), which encrypts a message to someone using only their public key. Inside, she includes a fresh **reply key** of her own, which tells Bob what to encrypt his Proposal PSBT to and which mailbox to post it to. The directory only ever stores ciphertext. It never sees the reply key, only the Short ID derived from it, so it couldn't forge a Proposal PSBT that Alice would accept.

**Layer two: Oblivious HTTP.** Encryption hides the message, but not who sent it. If Alice connected to the directory directly, it would see her IP address. So she sends everything through an **OHTTP relay** (RFC 9458), run by a different operator from the directory's OHTTP gateway. The relay sees Alice's IP address but can't read the request. The directory reads which mailbox is addressed but only ever sees the relay as the client.

Finally, every message is padded to the same fixed size, 7,168 bytes, so an Original PSBT with one input looks the same as one with ten.

Put together, here's who can see what:

```text
┌──────────────────────────┬─────────────┬───────────┬─────┐
│                          │ OHTTP relay │ Directory │ Bob │
├──────────────────────────┼─────────────┼───────────┼─────┤
│ Alice's IP address       │ yes         │ no        │ no  │
│ Which mailbox (Short ID) │ no          │ yes       │ yes │
│ The transaction          │ no          │ no        │ yes │
│ Real message size        │ no          │ no        │ yes │
└──────────────────────────┴─────────────┴───────────┴─────┘
```

## When someone vanishes

Because this all happens over hours, someone might never come back. Every case still ends with Bob getting paid:

```text
┌────────────────────────┬──────────────────────────────────────────────────────┐
│ Who drops out          │ What happens                                         │
├────────────────────────┼──────────────────────────────────────────────────────┤
│ Bob never shows up     │ after expiration, Alice broadcasts her Original PSBT │
│ Alice never comes back │ Bob broadcasts the Original PSBT she sent him        │
│ Both show up           │ the Payjoin transaction goes out                     │
└────────────────────────┴──────────────────────────────────────────────────────┘
```

The Original PSBT from Part 1 is what makes this safe. Because it's always a broadcastable transaction, Bob never has to trust Alice to finish. It also blocks Part 1's UTXO probing attack, because anyone who sends an Original can end up paying.

## Older wallets

If Bob's wallet chooses to accept them, a BIP 78 sender can still pay a BIP 77 receiver. It posts an unencrypted Original PSBT to the mailbox endpoint, and the directory holds the request open for up to 30 seconds while it waits for Bob's response. That comes with two costs. Bob has to be online within that 30-second window, and without HPKE the directory can read, and potentially modify, the PSBTs.

That second cost is why BIP 77 requires backwards-compatible receivers to set `pjos=0`, which disables output substitution. If the directory tried to swap in its own address, Alice's wallet would detect the change and refuse to sign.

## What still leaks

A few things are still visible:

- **Timing.** The directory sees when messages are posted and fetched. If only a few Payjoins happen each hour, it could try matching those times against new transactions appearing on the network.
- **Collusion.** If the relay operator and the directory operator work together, they can link IP addresses to mailboxes. They still can't read the transactions.
- **Refusal.** The directory can simply refuse to deliver messages. The worst outcome is a normal payment.
- **Session expiration.** Both people still have to come back online before the session expires, or there's no Payjoin.

None of these put Alice's or Bob's funds at risk.

## Conclusion

Part 1 showed that a Payjoin poisons chain-analysis heuristics. That only matters at scale if Payjoins are common: with BIP 78 they mostly happened at shops, and with BIP 77 anyone's phone can receive one. Every Payjoin makes the common-input-ownership heuristic less reliable, even for transactions that were never Payjoins. In the [companion article](./receive-an-async-payjoin-using-rust-payjoin/companion-article.md), we build a BIP 77 receiver in Rust.

## Useful links

- [BIP 77: Async Payjoin](https://github.com/bitcoin/bips/blob/master/bip-0077.md)
- [RFC 9180: Hybrid Public Key Encryption](https://www.rfc-editor.org/rfc/rfc9180)
- [RFC 9458: Oblivious HTTP](https://www.rfc-editor.org/rfc/rfc9458)
- [payjoin.org](https://payjoin.org/)
- [rust-payjoin](https://github.com/payjoin/rust-payjoin)
- Inspired by [Carlos Santos](https://github.com/caarloshenriq)'s [Payjoin write-up](https://www.carlossantos.sh/posts/payjoin-bip77-bip78/), which is well worth reading for a different angle.
