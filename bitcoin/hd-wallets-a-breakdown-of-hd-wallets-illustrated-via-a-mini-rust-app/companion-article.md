# HD Wallets: A Breakdown of HD Wallets Illustrated via a Mini Rust App

## Objective

The goal of this article is to help you

- set up your Rust environment
- build a small Rust app that creates a Bitcoin HD wallet
- learn what HD wallets are, plus their advantages and disadvantages
- learn the three standards behind them
  - BIP39: words that back up your wallet
  - BIP32: a tree of keys grown from one seed
  - BIP44: the standard path through that tree

## Requirements

- Some understanding of the Bitcoin ecosystem. [Part 1 of the dummy's guide](../bitcoin-a-dummys-technical-guide-to-the-bitcoin-ecosystem-part-1-introduction.md) covers keys and addresses.
- Some basic knowledge of the Rust language
- Rust installed and configured on your machine

### My system specs

- Machine: HP EliteBook
- Operating System: Ubuntu 22.04.4 LTS
- terminal: GNOME Terminal
- shell: ZSH
- Editor: Neovim

## Introduction

So you recently came across HD wallets and you're curious why they're so awesome. Maybe you're also after a small Rust project to get your hands dirty with some Bitcoin development. If that sounds like you, you've come to the right place.

## What are HD wallets (BIP32)

A Hierarchical Deterministic (HD) wallet, defined by BIP32, grows every key it will ever use from a single seed. Back up the seed once and you've backed up every key.

## BIP39

BIP39 is where that seed comes from: random bits become 12, 18 or 24 words you can write down, called a mnemonic or seed phrase, and the words become the seed. Here's the trip from randomness to master key, using the standard test phrase:

```text
┌────────────────────────────────────────┐
│ 128 random bits (entropy)              │
└────────────────────┬───────────────────┘
                     │ + 4-bit checksum, split into 12 chunks of 11 bits
                     ▼
┌────────────────────────────────────────┐
│ 12 words: "abandon ... about"          │
└────────────────────┬───────────────────┘
                     │ PBKDF2, 2,048 rounds (+ optional passphrase)
                     ▼
┌────────────────────────────────────────┐
│ 64-byte seed: 5eb00bbd ... ce9e38e4    │
└────────────────────┬───────────────────┘
                     │ BIP32: HMAC-SHA512
                     ▼
┌────────────────────────────────────────┐
│ master key m: xprv9s21ZrQH ... TPvfUu  │
└────────────────────────────────────────┘
```

> Quick note: more random bits mean more words and a stronger phrase. 128 bits gives 12 words, and 256 bits gives 24.

## BIP44

BIP44 gives the BIP32 tree a standard shape, so every wallet looks for your addresses in the same place. Each address sits at the end of a path like `m/44'/0'/0'/0/0`. Here's the same test phrase's tree:

```text
master    purpose   coin      account chain            index
m ──────▶ 44' ────▶ 0' ─────▶ 0' ─┬─▶ 0 receiving ─┬─▶ 0  1LqBGSKuX5yYUonjxT5qGfpUsXKYYWeabA
                                  │                ├─▶ 1  1Ak8PffB2meyfYnbXZR9EGfLfFZVpzJvQP
                                  │                └─▶ 2  1MNF5RSaabFwcbtJirJwKnDytsXXEsVsNb
                                  │
                                  └─▶ 1 change ────┬─▶ 0  1J3J6EvPrv8q6AC3VCjWV45Uf3nssNMRtH
                                                   └─▶ 1  13vKxXzHXXd8HquAYdpkJoi9ULVXUgfpS5
```

- `44'` says this tree follows BIP44, and `0'` is the coin: Bitcoin. Ethereum would be `60'`.
- The account lets one seed hold separate wallets, like "savings" and "spending".
- The chain is `0` for addresses you give out and `1` for change coming back to you.
- The `'` marks a hardened step. On a normal step, one leaked child private key plus the parent's extended public key reveals the parent private key. Hardening closes that hole.

## Creating a new wallet in the rust app

Enough theory, let's put BIP39, BIP32 and BIP44 to work. First, install Rust with [rustup](https://rustup.rs/) and follow the prompts. This works on Ubuntu and macOS.

**command:**

```zsh
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Then create a new project from a convenient directory, open it and run it once.

**command:**

```zsh
cargo new hd-wallet-demo
cd hd-wallet-demo && nvim . && cargo run
```

From inside the `hd-wallet-demo` directory, add the two crates we need: `bip39` for the mnemonic, and `bitcoin` for deriving keys and addresses.

**command:**

```zsh
cargo add bip39@3 --features rand
cargo add bitcoin@0.32
```

Now replace everything in `src/main.rs` with the code below

```rust
use std::str::FromStr;

use bip39::{Mnemonic, WordCount};
use bitcoin::bip32::{DerivationPath, Xpriv};
use bitcoin::secp256k1::Secp256k1;
use bitcoin::{Address, CompressedPublicKey, Network};

fn main() {
    // BIP39: 12 random words -> a 64-byte seed
    let mnemonic = Mnemonic::generate(WordCount::Words12).expect("12 words is a valid length");
    println!("Mnemonic: {mnemonic}");
    let seed = mnemonic.to_seed("");

    // BIP32: seed -> master private key (the "m" in the path)
    let secp = Secp256k1::new();
    let master = Xpriv::new_master(Network::Bitcoin, &seed).expect("seed is 64 bytes");

    // BIP44: walk down m/44'/0'/0'/0/i to get receiving addresses
    for i in 0..3 {
        let path = DerivationPath::from_str(&format!("m/44'/0'/0'/0/{i}")).unwrap();
        let child = master.derive_priv(&secp, &path).unwrap();
        let pubkey = CompressedPublicKey::from_private_key(&secp, &child.to_priv()).unwrap();
        let address = Address::p2pkh(pubkey, Network::Bitcoin);
        println!("m/{path}  ->  {address}");
    }
}
```

Here's what's going on, one standard at a time:

- **BIP39:** `Mnemonic::generate(WordCount::Words12)` picks 128 random bits and turns them into 12 words. `to_seed("")` stretches those words into a 64-byte seed. The empty string is the optional passphrase, which we're skipping.
- **BIP32:** `Xpriv::new_master` turns the seed into the master private key, the `m` at the start of every path. The `X` stands for "extended": besides the key, it carries a chain code, which is what lets it produce child keys.
- **BIP44:** the loop walks `m/44'/0'/0'/0/i` for `i` = 0, 1 and 2, the receiving branch of the tree above. BIP44 addresses are legacy (P2PKH), which is why they start with `1`.

If you're new to Rust, two things are worth pointing out. `.expect()` and `.unwrap()` pull the value out of a `Result` and crash the program if something went wrong. That's fine for a demo, but a real wallet should handle those errors properly. The `&` in `&seed` lends the function a reference to our value instead of handing it over, so we can keep using `seed` afterwards.

**command:**

```zsh
cargo run
```

**output:**

```zsh
Mnemonic: vital symbol proud empower leg monster swarm code urge gravity point napkin
m/44'/0'/0'/0/0  ->  1GYHQrLquvErN1RUUdBDEJApQxLpASRM5V
m/44'/0'/0'/0/1  ->  19P1fcg76d9d61HAcaSL1U4kJvZqwUubVT
m/44'/0'/0'/0/2  ->  162Xcvo6DhJgZ9fQ16hyPvf265LKD83cSP
```

Your words and addresses will be different, because the mnemonic is random every time. To check the code, swap `Mnemonic::generate(WordCount::Words12)` for `Mnemonic::parse(...)` with the test phrase `abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon abandon about`. You should get the three receiving addresses from the tree above, starting with `1LqBGSKuX5yYUonjxT5qGfpUsXKYYWeabA`.

> Quick note: these are real mainnet addresses, but the mnemonic was just printed to your terminal. Never send real bitcoin to them.

## Advantages of HD wallets

- **Unlimited addresses:** one seed can produce as many addresses as you need, all tied to the same wallet.
- **One backup:** the 12, 18 or 24 words protect every private key the wallet will ever create.
- **Interoperability:** you can restore your wallet in any other app that supports BIP39 and BIP44 by entering the same words.
- **Single point of ownership:** as the saying goes, "whoever possesses the private keys owns the wallet", and every key and address comes from the seed.

## Disadvantages of HD wallets

The flip side of one backup is one point of failure: if someone gets your seed phrase, they own every key in the tree, past and future.

## Conclusion

We've touched on just 3 of the hundreds of BIPs. BIP39 turns randomness into words, BIP32 grows those words into a tree of keys, and BIP44 gives the tree a standard shape, so the same 12 words restore the same addresses in any compatible wallet.

## Useful links

- [BIP32: Hierarchical Deterministic Wallets](https://github.com/bitcoin/bips/blob/master/bip-0032.mediawiki)
- [BIP39: Mnemonic code for generating deterministic keys](https://github.com/bitcoin/bips/blob/master/bip-0039.mediawiki)
- [BIP44: Multi-Account Hierarchy for Deterministic Wallets](https://github.com/bitcoin/bips/blob/master/bip-0044.mediawiki)
- [Bitcoin/Bips](https://github.com/bitcoin/bips/tree/master)
