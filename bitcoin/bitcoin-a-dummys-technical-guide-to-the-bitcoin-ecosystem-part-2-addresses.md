# Bitcoin: A Dummy's Technical Guide to the Bitcoin Ecosystem, Part 2 (Addresses)

## Objective

The goal of this article is to help you

- understand the various types of Bitcoin addresses and their impact on transactions
  - Legacy (P2PKH)
  - Nested SegWit (P2SH)
  - Native SegWit (Bech32)
  - Taproot (P2TR)

## Requirements

- Read [Part 1](./bitcoin-a-dummys-technical-guide-to-the-bitcoin-ecosystem-part-1-introduction.md) first. It covers hashing and how an address is made from a public key.

## Introduction

Welcome to the second part of the series.

In this part, we'll look at the four Bitcoin address types and what each one improved. It gets a little technical, but nothing we can't handle.

## Understanding Bitcoin addresses

Now we know that the Bitcoin address is a fundamental part of the Bitcoin ecosystem: it tells people where to send BTC, and it decides what a spender has to prove, usually a digital signature, before those coins can move. Over the years, soft forks have added new address types that improve on the old ones.

## Why do we have different Bitcoin address types?

Well, around 2016 and 2017, there was a debate around the Bitcoin `block size`, which was capped at `1 MB`, so only a limited number of transactions could fit in a block. The accepted solution, called SegWit, separated a part of the transaction called the `witness data` (mostly signatures) and counted it at a discount. The witness data still sits in the same block, but blocks are now measured in `weight`, up to 4 million weight units, which lets more transactions fit into a block.

Every diagram below starts from the same public key, so you can watch one key turn into four different addresses.

Here's the order the address types arrived in, with the prefix each one starts with:

```text
 2009            2012            2017                      2021
  │               │               │                         │
  ▼               ▼               ▼                         ▼
┌──────────┐    ┌──────────┐    ┌──────────────────────┐    ┌──────────┐
│ Legacy   │ ─▶ │ P2SH     │ ─▶ │ SegWit               │ ─▶ │ Taproot  │
│ 1...     │    │ 3...     │    │ 3...   (nested)      │    │ bc1p...  │
└──────────┘    └──────────┘    │ bc1q... (native)     │    └──────────┘
                                └──────────────────────┘
```

## Legacy Address: Pay-to-Public-Key-Hash (P2PKH)

This is the oldest of all Bitcoin addresses. In fact, it is the original Bitcoin address and has a prefix of `1`.

```text
┌────────────────────────────────────┐
│ Public key (33 bytes)              │
└──────────────────┬─────────────────┘
                   │ SHA256, then RIPEMD160
                   ▼
┌────────────────────────────────────┐
│ Public key hash (20 bytes)         │
└──────────────────┬─────────────────┘
                   │ version 0x00 + Base58Check
                   ▼
┌────────────────────────────────────┐
│ 1BgGZ9tcN4rm9KBzDn7KprQz87SZ26SAMH │
└────────────────────────────────────┘

To spend: signature + public key, in the main transaction
data at full weight. One input: about 148 vB.
```

### Quick facts

- They are the most widely supported address type.
- Transactions from Legacy addresses are large, so they take up more block space and pay higher fees.
- They can still send to and receive from every other address type.
- Legacy transactions confirm just as fast as any other type at the same fee rate. They just cost more, because they're bigger.

## Nested SegWit: Pay-to-Script-Hash (P2SH)

Launched in 2017, Nested SegWit wraps a SegWit script inside the older P2SH format, so wallets that predate SegWit can still pay to it. Its prefix is `3`.

```text
┌────────────────────────────────────┐
│ Public key (33 bytes)              │
└──────────────────┬─────────────────┘
                   │ SHA256, then RIPEMD160
                   ▼
┌────────────────────────────────────┐
│ Public key hash (20 bytes)         │
└──────────────────┬─────────────────┘
                   │ wrap in a SegWit script (22 bytes)
                   ▼
┌────────────────────────────────────┐
│ Redeem script: 0x00 0x14 + hash    │
└──────────────────┬─────────────────┘
                   │ SHA256, then RIPEMD160
                   ▼
┌────────────────────────────────────┐
│ Script hash (20 bytes)             │
└──────────────────┬─────────────────┘
                   │ version 0x05 + Base58Check
                   ▼
┌────────────────────────────────────┐
│ 3JvL6Ymt8MVWiCNHC7oWU6nLeHNJKLZGLN │
└────────────────────────────────────┘

To spend: the redeem script in the main data, signature +
public key in the discounted witness. One input: about 91 vB.
```

### Quick facts

- They're cheaper to spend from than `Legacy addresses`: about 91 vB per input instead of 148.
- The P2SH format they borrow dates from 2012 and also made multi-signature addresses possible.
- SegWit, which Nested SegWit addresses made usable by older wallets, fixed a bug called transaction malleability. That fix is what made the Lightning Network practical.

## Native SegWit: Pay-to-Witness-Public-Key-Hash (Bech32)

Native SegWit drops the P2SH wrapper and puts the SegWit script straight into the output. Its prefix is `bc1q`, most wallets and exchanges support it, and its inputs are lighter than Nested SegWit ones (about 68 vB instead of 91), so fees drop further.

```text
┌──────────────────────────────────────────────┐
│ Public key (33 bytes)                        │
└───────────────────────┬──────────────────────┘
                        │ SHA256, then RIPEMD160
                        ▼
┌──────────────────────────────────────────────┐
│ Public key hash (20 bytes)                   │
└───────────────────────┬──────────────────────┘
                        │ Bech32: "bc" + version 0 ("q")
                        ▼
┌──────────────────────────────────────────────┐
│ bc1qw508d6qejxtdg4y5r3zarvary0c5xw7kv8f3t4   │
└──────────────────────────────────────────────┘

To spend: signature + public key, all in the discounted
witness. One input: about 68 vB.
```

### Quick facts

- Native SegWit Bitcoin addresses are written in lowercase by convention, which makes them easier to read. Their built-in checksum is what catches typos: change one character and wallets reject the address.

## Taproot: Pay-to-Taproot (P2TR)

`Taproot` is by far one of the coolest things to have ever happened to the Bitcoin ecosystem.

Introduced in 2021 as SegWit version 1, Taproot addresses start with `bc1p`. They're the cheapest to spend from in a single-signature wallet (57.5 vB per input), though their outputs are slightly bigger, so an everyday payment costs about the same as Native SegWit. Taproot also swaps the `Elliptic Curve Digital Signature Algorithm (ECDSA)` older types use for `Schnorr signatures`.

```text
┌────────────────────────────────────────────────────────────────┐
│ Public key (32 bytes) + optional script tree (MAST)            │
└────────────────────────────────┬───────────────────────────────┘
                                 │ tweak (mixes in the tree's root, if any)
                                 ▼
┌────────────────────────────────────────────────────────────────┐
│ Output key (32 bytes)                                          │
└────────────────────────────────┬───────────────────────────────┘
                                 │ Bech32m: "bc" + version 1 ("p")
                                 ▼
┌────────────────────────────────────────────────────────────────┐
│ bc1pmfr3p9j00pfxjh0zmgp99y8zftmd3s5pmedqhyptwy6lm87hf5sspknck9 │
└────────────────────────────────────────────────────────────────┘

To spend: one 64-byte Schnorr signature in the witness (or a
script from the tree plus a proof). One input: about 57.5 vB.
```

### Quick facts

- Taproot makes smart contracts cheaper and more private through `Merklized Abstract Syntax Trees (MAST)`: a coin's spending conditions are hashed into a tree, and you only reveal the branch you actually use.
- The `Schnorr digital signatures` which Taproot makes use of allow several keys, and their signatures, to be combined into one. A multi-signature wallet spending this way looks exactly like a single-signature one on the blockchain, so simple and complex transactions become indistinguishable.

## Conclusion

One key, four addresses: SegWit moved the signature and public key into the discounted witness, and Taproot shrank the witness to one Schnorr signature, taking the cost of one input from 148 vB with Legacy down to 57.5 vB with Taproot. That's the community-driven upgrade process at work. Which address type does your wallet use? Thanks for staying till the end.

## Useful links

- [Bitcoinbook](https://github.com/bitcoinbook/bitcoinbook)
- [Soren Azorian | Demystifying Bitcoin Address Types: Legacy, SegWit, Native SegWit, and Taproot](https://www.linkedin.com/pulse/demystifying-bitcoin-address-types-legacy-segwit-native-soren-azorian/)
- [Bitcoin - Native SegWit vs Taproot: A Comprehensive Guide for Beginners](https://trustwallet.com/blog/bitcoin-native-segwit-vs-taproot-a-comprehensive-guide-for-beginners)
- [What are Taproot, MAST and Schnorr Signatures?](https://tara-annison.medium.com/what-are-taproot-mast-and-schnorr-signatures-b737dae20681)
