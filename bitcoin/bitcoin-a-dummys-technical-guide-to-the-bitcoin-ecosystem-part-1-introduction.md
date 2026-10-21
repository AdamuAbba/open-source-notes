# Bitcoin: A Dummy's Technical Guide to the Bitcoin Ecosystem, Part 1 (Introduction)

## Objective

The goal of this article is to help you

- get a rough view of what a cryptocurrency is
- gain a foundational understanding of what Bitcoin is
  - make sense of the name `Satoshi Nakamoto` (unfortunately the name of an anime protagonist)
  - learn some Bitcoin terminology
- understand the difference between Bitcoin and bitcoin
- understand what a Bitcoin wallet really holds
- understand how hashing turns a public key into an address

## Requirements

- Curiosity. No prior Bitcoin knowledge needed.

## Introduction

You've probably heard how Bitcoin made a lot of people filthy rich. But beyond the hype, do you understand the technology it's built on?

This series gives you just enough dumbed-down knowledge to point your curiosity in the right direction.

## What is a cryptocurrency

The word `cryptocurrency` can be broken down into two parts:

- `crypto`: short for `cryptography`, the math of encrypting and decrypting data. Remember how Batman uses his `wrist computer thingy` to crack the passwords on locked doors? That's decryption at work.
- `currency`: money people use to pay for things.

## What is `bitcoin (BTC)`

> Quick note: Bitcoin was released in 2009 by some anonymous nerd or group of nerds under the name Satoshi Nakamoto.

Who is Satoshi Nakamoto? Here's Wikipedia's answer:

> _"Satoshi Nakamoto is the name used by the presumed pseudonymous person or persons who developed Bitcoin, authored the bitcoin white paper, and created and deployed bitcoin's original reference implementation."_ ([Wikipedia](https://en.wikipedia.org/wiki/Satoshi_Nakamoto))

Staying anonymous fits the invention. Bitcoin itself is pseudonymous: every transaction is public, but the people behind the addresses are hidden. Don't take my word for it, though. I'm also a dummy trying to understand Bitcoin.

## A definition of sorts

bitcoin (BTC) is digital money that works without a central party like a bank: people pay each other directly. New BTC is paid to `miners` for verifying transactions, and you can buy it on `exchanges`, markets where people swap one cryptocurrency for another or buy it with regular money.

## The difference between `Bitcoin` and `bitcoin`

Lowercase `bitcoin` is the currency, the `native token` of a `peer-to-peer network`: computers, called `nodes`, that connect straight to each other with no server in the middle. Uppercase `Bitcoin` is the whole system: the network, its rules and the blockchain.

```text
┌──────────────────── Bitcoin (the system) ────────────────────┐
│                                                              │
│   ┌──────────┐        ┌──────────┐        ┌──────────┐       │
│   │  node A  │ ◀────▶ │  node B  │ ◀────▶ │  node C  │  ...  │
│   └──────────┘        └──────────┘        └──────────┘       │
│                                                              │
│   every node verifies transactions and keeps a full copy     │
│   of the blockchain; bitcoin (BTC) moves between them        │
└──────────────────────────────────────────────────────────────┘
```

Nodes group verified transactions into `blocks`. Each block's header carries the previous block's hash, which chains the blocks together, hence the name `blockchain`:

```text
┌──────────────────┐     ┌──────────────────┐     ┌──────────────────┐
│ Block 1          │     │ Block 2          │     │ Block 3          │
│ header:          │ ◀── │ header:          │ ◀── │ header:          │
│  prev block hash │     │  prev block hash │     │  prev block hash │
│ body:            │     │ body:            │     │ body:            │
│  transactions    │     │  transactions    │     │  transactions    │
└──────────────────┘     └──────────────────┘     └──────────────────┘
```

> Quick note: going forward, I'll call the bitcoin cryptocurrency BTC because it's shorter to write.

## Bitcoin Wallets

A Bitcoin wallet doesn't actually hold coins. The coins live on the blockchain, and the wallet is software that creates and manages the keys that prove you own them. Bitcoin Core, for example, saves its keys in a database file on disk. The keys come in pairs:

- A `Public key`, which works like a bank account number. Your addresses are made from it, so people can send you BTC.
- A `Private key`, which is more or less a `PIN`. It's the secret you sign your transactions with.

> Quick note: key pairs come from `Elliptic Curve Cryptography`. If you care to lose a little bit of your sanity, check out [Elliptic Curve Cryptography Explained](https://learn.saylor.org/mod/book/view.php?id=36353#:~:text=to%20generate%20addresses.-,Elliptic%20Curve%20Cryptography%20Explained,-Elliptic%20curve%20cryptography).

## Bitcoin Addresses

Addresses are made with `hashing`: passing data through a hash algorithm to get a fixed-length value called a `Digest`. Unlike encryption, hashing only goes one way.

```text
┌───────────────┐      ┌──────────┐      ┌───────────────────────┐
│ "Password123" │ ───▶ │  SHA256  │ ───▶ │ 008c7039 ... b3a9d601 │
└───────────────┘      └──────────┘      └───────────────────────┘
  original data        hash function      digest (64 hex characters)
  one way only: nothing turns the digest back into "Password123"
```

Change a single character (`Password124`) and the digest becomes `51ac01ca ... 02f4b9bc`, nothing like the first.

Here's the whole trip from key to a Legacy address. Base58Check, the last step, adds a checksum that catches typos:

```text
┌─────────────┐   elliptic curve   ┌────────────┐
│ Private key │ ─────────────────▶ │ Public key │
└─────────────┘                    └─────┬──────┘
                                         │ SHA256
                                         ▼
                                   ┌────────────┐
                                   │   Digest   │
                                   └─────┬──────┘
                                         │ RIPEMD160
                                         ▼
                                   ┌────────────┐
                                   │ DigestTwo  │
                                   └─────┬──────┘
                                         │ 0x00 + Base58Check
                                         ▼
                                   ┌────────────┐
                                   │  Address   │
                                   └────────────┘
```

## Conclusion

That's the end of Part 1. You now know what bitcoin is, how a network of nodes keeps one shared blockchain, what a wallet really holds and how a key becomes an address. In [Part 2](./bitcoin-a-dummys-technical-guide-to-the-bitcoin-ecosystem-part-2-addresses.md), we'll look at the four address types: Legacy, Nested SegWit, Native SegWit and Taproot.

## Useful links

- [Bitcoinbook](https://github.com/bitcoinbook/bitcoinbook)
- [Soren Azorian | Demystifying Bitcoin Address Types: Legacy, SegWit, Native SegWit, and Taproot](https://www.linkedin.com/pulse/demystifying-bitcoin-address-types-legacy-segwit-native-soren-azorian/)
