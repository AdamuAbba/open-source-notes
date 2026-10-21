# Simulate Your First Lightning Transaction on the Bitcoin Regtest Network, Part 2 (macOS)

## Objective

The goal of this article is to help you

- start the regtest Bitcoin node from Part 1
- bring up the first Lightning node, `lnd1`
  - create its wallet
  - read its node info
  - fund it with 10 BTC from our Bitcoin Core wallet
- bring up the second Lightning node, `lnd2`

## Requirements

- Read [Part 1](./simulate-your-first-lightning-transaction-on-the-bitcoin-regtest-network-part-1-macos.md) first. It sets up `bitcoin.conf`, the wallet `my_first_regtest_wallet`, both `lnd.conf` files and the shell aliases this part uses.
- Three terminal tabs

## Introduction

Welcome to Part 2. I'm sure you're itching for some action, so this part is mostly commands: we start everything we configured in Part 1 and move 10 BTC from Bitcoin Core into our first Lightning node. Here's the trip that money takes:

```text
┌──────────────────────────────────────────────┐
│ Bitcoin Core wallet: my_first_regtest_wallet │
└───────────────────────┬──────────────────────┘
                        │ sendtoaddress 2N5qZ8...DfHky 10
                        ▼
┌──────────────────────────────────────────────┐
│ mempool: tx 3d36c8fc...adb3848 (10 BTC)      │
└───────────────────────┬──────────────────────┘
                        │ generatetoaddress 10 to mhF5zQ... (Part 1)
                        ▼
┌──────────────────────────────────────────────┐
│ first new block confirms it, 9 more on top   │
└───────────────────────┬──────────────────────┘
                        │ lnd1 hears the blocks over ZMQ
                        ▼
┌──────────────────────────────────────────────┐
│ lnd1 wallet: 1,000,000,000 sats confirmed    │
└──────────────────────────────────────────────┘
```

> Quick note: I've shortened long outputs throughout this article.

## Starting the Bitcoin node

Check that `~/Library/Application Support/Bitcoin/bitcoin.conf` still has the settings from Part 1, then start the node.

**command:**

```zsh
bitcoind
```

**output:**

```zsh
Bitcoin Core starting
```

Make sure we're on regtest:

**command:**

```zsh
bitcoin-cli getblockchaininfo
```

**output:**

```json
{
  "chain": "regtest",
  "blocks": 526,
  "headers": 526,
...
}
```

## Preparing the first Lightning node: lnd1

### Start lnd1 (first tab)

**command:**

```zsh
lnd1
```

**output:**

```zsh
2024-02-14 02:38:18.958 [INF] LTND: Version: 0.17.0-beta commit=fn/v1.0.1-85-ge31d15989, build=production, logging=default, debuglevel=info
2024-02-14 02:38:18.958 [INF] LTND: Active chain: Bitcoin (network=regtest)
2024-02-14 02:38:18.961 [INF] RPCS: RPC server listening on 127.0.0.1:10009
2024-02-14 02:38:18.963 [INF] RPCS: gRPC proxy started at 127.0.0.1:8080
...
2024-02-14 02:38:19.069 [INF] LTND: Waiting for wallet encryption password. Use `lncli create` to create a wallet, `lncli unlock` to unlock an existing wallet, or `lncli changepassword` to change the password of an existing wallet and unlock it.
```

lnd1 is listening on the default gRPC and REST ports from Part 1's diagram, and it's waiting for a wallet.

### Create lnd1's wallet (second tab)

Run the command below and follow the prompts.

**command:**

```zsh
lncli1 create
```

**output:**

```zsh
Input wallet password:
Confirm password:

Do you have an existing cipher seed mnemonic or extended master root key you want to use?
Enter 'y' to use an existing cipher seed mnemonic, 'x' to use an extended master root key
or 'n' to create a new seed (Enter y/x/n): n

Your cipher seed can optionally be encrypted.
Input your passphrase if you wish to encrypt it (or press enter to proceed without a cipher seed passphrase):

Generating fresh cipher seed...

!!!YOU MUST WRITE DOWN THIS SEED TO BE ABLE TO RESTORE THE WALLET!!!

---------------BEGIN LND CIPHER SEED---------------
 1. absorb     2. mammal    3. thank    4. isolate
 5. depart     6. trigger   7. legal    8. unhappy
 9. purchase  10. strong   11. effort  12. kangaroo
13. entry     14. solve    15. flower  16. mule
17. buyer     18. today    19. cancel  20. material
21. pupil     22. napkin   23. employ  24. ill
---------------END LND CIPHER SEED-----------------

!!!YOU MUST WRITE DOWN THIS SEED TO BE ABLE TO RESTORE THE WALLET!!!

lnd successfully initialized!
```

> Quick note: those 24 words are LND's own seed format, called `aezeed`. It isn't the BIP39 format most wallets use, so you can't restore this wallet in something like Sparrow. It also records the wallet's birthday, so LND knows how far back to rescan the chain. None of this matters much on regtest, but on mainnet this seed is your money. Write it down and never share it the way I just did.

### Read lnd1's node info

**command:**

```zsh
lncli1 getinfo
```

**output:**

```json
{
    "version":  "0.17.0-beta commit=fn/v1.0.1-85-ge31d15989",
    "commit_hash":  "e31d1598932a814c2d44b774e5110746295df711",
    "identity_pubkey":  "02e0810d836946eebaeb9186c45ebb0c2d17294890ec67f488c9127de4d51dd3cd",
    "alias":  "02e0810d836946eebaeb",
    "color":  "#3399ff",
    "num_pending_channels":  0,
    "num_active_channels":  0,
    "num_inactive_channels":  0,
    "num_peers":  0,
    "block_height":  547,
    "block_hash":  "10f9fb091fd2b83736ffde6621100d6db40b09fad3676c7930dce1821c31066a",
    "best_header_timestamp":  "1707215728",
    "synced_to_chain":  false,
    "synced_to_graph":  false,
    "testnet":  false,
    "chains":  [
        {
            "chain":  "bitcoin",
            "network":  "regtest"
        }
    ],
...
}
```

The `identity_pubkey` is your node's public identity on the Lightning network: it's how other nodes find and connect to you. Note `num_peers: 0` too. Our node is a bit lonely for now, and Part 3 connects it to `lnd2`.

### Fund lnd1's wallet

Create an address for the incoming bitcoin:

**command:**

```zsh
lncli1 newaddress np2wkh
```

**output:**

```json
{
  "address": "2N5qZ8TNWbrkaYxmsLYjEd8g6U7CrjDfHky"
}
```

> Quick note: `np2wkh` stands for nested pay-to-witness-key-hash, the Nested SegWit (P2SH) address type. On mainnet these addresses start with `3`, while on regtest and testnet they start with `2`, which is why ours does.

Now load our Bitcoin Core wallet from Part 1, send a juicy 10 BTC to that address, and mine some blocks to confirm it. (My oh my, what a person could do with 10 real BTC. Alright, back to the article.)

**command:**

```zsh
bitcoin-cli loadwallet my_first_regtest_wallet
bitcoin-cli sendtoaddress 2N5qZ8TNWbrkaYxmsLYjEd8g6U7CrjDfHky 10
bitcoin-cli generatetoaddress 10 "mhF5zQHNn7wzaaQTpzRmtsNgPgFF94fxeY"
```

**output:**

```zsh
{
  "name": "my_first_regtest_wallet"
}
3d36c8fc08f3ffd82bfa4e2aa33a63bf6c254bb46ffa1309fb9c7eb99adb3848
[
  "2fb9db66a292f9f37260be1490833d7cb4b1d5442478be67fd3d7c48281271c5",
  "7f284d403862117a21461da7cfdc3437a870fd608d0afe5e672c5c378ea2bc73",
  "4b4e867a02e49145f71b662fa4fea2a30eeff0d9a689953b655222ef2e336bd4",
  ...
]
```

Why mine 10 blocks? On regtest nobody else is mining, so our transaction sits in the mempool until we make blocks ourselves. We mine to our Bitcoin Core address from Part 1, not the Lightning one, so the new block rewards don't muddy the `lnd1` balance.

**command:**

```zsh
lncli1 walletbalance
```

**output:**

```json
{
  "total_balance": "1000000000",
  "confirmed_balance": "1000000000",
  "unconfirmed_balance": "0",
  "locked_balance": "0",
  "reserved_balance_anchor_chan": "0",
  "account_balance": {
    "default": {
      "confirmed_balance": "1000000000",
      "unconfirmed_balance": "0"
    }
  }
}
```

LND shows balances in satoshis, so `1000000000` sats is exactly the 10 BTC we sent (1 BTC = 100,000,000 sats). If `confirmed_balance` is still 0, give the node a moment to catch up. Once `synced_to_chain` in `lncli1 getinfo` flips to `true`, the balance should show.

## Preparing the second Lightning node: lnd2

Repeat the steps above with the `lnd2` and `lncli2` aliases. Funding `lnd2` is optional, because it's on the receiving end of our payment.

**command:**

```zsh
lnd2              # new tab: start the second node
lncli2 create     # another tab: create its wallet
lncli2 getinfo    # confirm it's up and on regtest
```

Behind the scenes, `lncli2` talks to port 11009, the `rpclisten` port we set in `lnd2`'s `lnd.conf` back in Part 1. That's how two nodes can run on one machine without stepping on each other. Keep all these tabs open, because Part 3 picks up with both nodes running.

## Conclusion

Both Lightning nodes are up, and `lnd1` holds 10 BTC on-chain. In [Part 3](./simulate-your-first-lightning-transaction-on-the-bitcoin-regtest-network-part-3-macos.md), we'll connect the two nodes as peers, open a payment channel and send our first Lightning payment.

## Useful links

- [lnd: aezeed, LND's seed format](https://github.com/lightningnetwork/lnd/tree/master/aezeed)
- [Lightning Labs: Run LND](https://docs.lightning.engineering/lightning-network-tools/lnd/run-lnd)
