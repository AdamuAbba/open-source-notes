# Simulate Your First Lightning Transaction on the Bitcoin Regtest Network, Part 1 (macOS)

## Objective

The goal of this article is to help you

- configure a Bitcoin node for regtest
- create a Bitcoin wallet and a labelled address
- mine some blocks to that address
- configure two Lightning nodes

## Requirements

- [bitcoind](https://github.com/bitcoin/bitcoin) and [lnd](https://github.com/lightningnetwork/lnd) installed

### My system specs

- Machine: MacBook Pro
- Operating System: macOS Monterey
- terminal: kitty
- shell: ZSH
- Editor: Neovim
- Package Manager: [Homebrew](https://brew.sh/)

## Introduction

When I started out in Bitcoin development, the guides online overwhelmed me: some skipped steps, and some used commands that had since been deprecated. This series is the guide I wish I'd had.

Over three parts, we'll run a private Bitcoin network on your laptop, start two Lightning nodes on top of it and send a payment between them. This part sets up the Bitcoin side and configures both Lightning nodes.

## How Lightning sits on top of Bitcoin

Lightning is a second layer on top of Bitcoin. Two people lock coins into a payment channel with one on-chain transaction, pay each other as many times as they like off-chain, and settle the final balances with one more on-chain transaction. Everything in between skips the blockchain, which is why it's fast and cheap.

Each Lightning node leans on a Bitcoin node to see the blockchain. Here's what we'll have running by the end of this series:

```text
┌─────────────────────────────────────┐
│ bitcoind (regtest)                  │
│ RPC  127.0.0.1:18443                │
│ ZMQ  blocks :28332   txs :28333     │
└────────┬──────────────────────┬─────┘
         │                      │
         │ RPC + ZMQ            │ RPC + ZMQ
         ▼                      ▼
┌────────────────┐     ┌────────────────┐
│ lnd1           │     │ lnd2           │
│ p2p     9735   │◀───▶│ p2p     9734   │
│ gRPC   10009   │     │ gRPC   11009   │
│ REST    8080   │     │ REST    8180   │
└────────────────┘     └────────────────┘
                p2p: peers connect in Part 3
```

`bitcoind` answers questions over RPC and announces new blocks and transactions over ZMQ, so both Lightning nodes hear about them right away. lnd2 gets its own ports because both nodes share one machine.

## Bitcoin network modes

Bitcoin can run on four networks:

```text
┌─────────┬────────────────────────────────────┬──────────────────────┐
│ network │ what it is                         │ new blocks come from │
├─────────┼────────────────────────────────────┼──────────────────────┤
│ mainnet │ the real network, real BTC         │ proof of work        │
│ testnet │ public test chain, coins are free  │ proof of work        │
│ signet  │ public test chain, live since 2021 │ designated signers   │
│ regtest │ private chain on your own machine  │ you, on demand       │
└─────────┴────────────────────────────────────┴──────────────────────┘
```

We'll use regtest: nobody else is on it, and one command mines as many blocks as we want.

## Configuring the Bitcoin node

On macOS, Bitcoin Core reads its settings from `~/Library/Application Support/Bitcoin/bitcoin.conf`. Installing Bitcoin Core doesn't create this file, so create it if it isn't there yet.

**command:**

```zsh
nvim ~/Library/Application\ Support/Bitcoin/bitcoin.conf
```

Add these settings:

```ini
# Daemon Options
server=1
daemon=1
fallbackfee=0.00072
txindex=1
mintxfee=0.0001
txconfirmtarget=6

# Network Options
regtest=1
#signet=1
#testnet=1

[regtest]
# RPC Options
rpcport=18443
rpcuser=bitcoin
rpcpassword=bitcoin

# ZMQ Options
zmqpubrawblock=tcp://127.0.0.1:28332
zmqpubrawtx=tcp://127.0.0.1:28333
zmqpubhashtx=tcp://127.0.0.1:28332
zmqpubhashblock=tcp://127.0.0.1:28332
```

Now start the node and work through the commands below. I've shortened some of the outputs.

### Start bitcoind

**command:**

```zsh
bitcoind
```

**output:**

```zsh
Bitcoin Core starting
```

### Make sure we're on regtest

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

`"chain": "regtest"` is the line that matters. Your block count will be lower on a fresh chain.

### Create a wallet

**command:**

```zsh
bitcoin-cli createwallet "my_first_regtest_wallet"
```

**output:**

```json
{
  "name": "my_first_regtest_wallet"
}
```

### Create an address and label it

> Quick note: a legacy address is the original Bitcoin address format. On mainnet they start with `1` (on regtest, `m` or `n`). They still work, but newer SegWit addresses are cheaper to use. The empty `""` in the command is the address label, which we set next.

**command:**

```zsh
bitcoin-cli getnewaddress "" legacy
```

**output:**

```zsh
mhF5zQHNn7wzaaQTpzRmtsNgPgFF94fxeY
```

Yours will be different. Now give it a label so it's easy to spot:

**command:**

```zsh
bitcoin-cli setlabel "mhF5zQHNn7wzaaQTpzRmtsNgPgFF94fxeY" "my_first_address"
bitcoin-cli listreceivedbyaddress 1 true
```

**output:**

```json
[
  {
    "address": "mhF5zQHNn7wzaaQTpzRmtsNgPgFF94fxeY",
    "amount": 0.0,
    "confirmations": 0,
    "label": "my_first_address",
    "txids": []
  }
]
```

### Mine 101 blocks to the address

A block reward can only be spent once 100 more blocks sit on top of it. Mining 101 blocks makes the first reward spendable. lnd also needs a few blocks before its commands work; see [lnd issue #1177](https://github.com/lightningnetwork/lnd/issues/1177#issuecomment-1100012559).

**command:**

```zsh
bitcoin-cli generatetoaddress 101 "mhF5zQHNn7wzaaQTpzRmtsNgPgFF94fxeY"
```

**output:**

```json
[
  "461c729e6afecd371a5dac52aa06955fbcaa41688b67d1130887a761ab972064",
  "793c537c37a6cea487b762fdb2ca0af6bf15797f5f8f9847fe07dcf982cdc6b4",
  "422a76fd34cbf65743416f1e256129935c04cd40cb81a80c891e28425f78974d",
  "1a987221c802116c70c18b2cdd1233ec906c0800835eac3fe9e489b17d911ce8",
  ...
]
```

### Check the wallet

**command:**

```zsh
bitcoin-cli getwalletinfo
```

**output:**

```json
{
  "walletname": "my_first_regtest_wallet",
  "walletversion": 169900,
  "format": "sqlite",
  "balance": 137.5,
  "unconfirmed_balance": 0.0,
  "immature_balance": 471.875,
  "txcount": 122,
  "keypoolsize": 4000,
  "keypoolsize_hd_internal": 4000,
  "paytxfee": 0.0,
  "private_keys_enabled": true,
  "avoid_reuse": false,
  "scanning": false,
  "descriptors": true,
  "external_signer": false,
  "blank": false,
  "lastprocessedblock": {
    "hash": "0da2df1e8591e6ac00c1390fe397580b267c5b63a729f802e0bdd458aafb46f0",
    "height": 648
  }
}
```

On a fresh chain you'll see a `balance` of 50 (one mature reward) and an `immature_balance` of 5000 (the other 100 rewards); mine were higher because I'd mined more blocks.

## Configuring two LND nodes

### Create a folder for each node

**command:**

```zsh
mkdir -p ~/.lnd/.lnd1
mkdir -p ~/.lnd/.lnd2
```

### Configure lnd1

Save these settings as `lnd.conf` in the `.lnd1` folder. lnd1 keeps lnd's default ports:

```ini
[Bitcoin]

bitcoin.regtest=1
bitcoin.node=bitcoind

[Bitcoind]

bitcoind.rpchost=127.0.0.1
bitcoind.rpcuser=bitcoin
bitcoind.rpcpass=bitcoin
bitcoind.zmqpubrawblock=tcp://127.0.0.1:28332
bitcoind.zmqpubrawtx=tcp://127.0.0.1:28333
```

### Configure lnd2

Save these settings as `lnd.conf` in the `.lnd2` folder. The `[Application Options]` block moves lnd2 onto the ports from the diagram, so the two nodes don't fight over the same ones:

```ini
[Application Options]

listen=0.0.0.0:9734
rpclisten=127.0.0.1:11009
restlisten=0.0.0.0:8180

[Bitcoin]

bitcoin.regtest=1
bitcoin.node=bitcoind

[Bitcoind]

bitcoind.rpchost=127.0.0.1
bitcoind.rpcuser=bitcoin
bitcoind.rpcpass=bitcoin
bitcoind.zmqpubrawblock=tcp://127.0.0.1:28332
bitcoind.zmqpubrawtx=tcp://127.0.0.1:28333
```

> Quick note: both nodes must run on the same network, regtest here, or they can't pay each other.

### Add shell aliases

Open `~/.zshrc`:

**command:**

```zsh
nvim ~/.zshrc
```

Add this to the bottom, then run `source ~/.zshrc`. `lncli2` needs `--rpcserver` because lnd2's gRPC port isn't the default:

```zsh
# local variables
export LND1_DIR="$HOME/.lnd/.lnd1"
export LND2_DIR="$HOME/.lnd/.lnd2"

# aliases
#lnd1
alias lnd1="lnd --lnddir=$LND1_DIR";
alias lncli1="lncli -n regtest --lnddir=$LND1_DIR"

#lnd2
alias lnd2="lnd --lnddir=$LND2_DIR";
alias lncli2="lncli -n regtest --lnddir=$LND2_DIR --rpcserver=localhost:11009"
```

## Conclusion

Feeling rushed? Don't worry, it took me close to a week to understand this, so it's fine if it hasn't all clicked yet. You now have a regtest node with 50 spendable BTC and two configured Lightning nodes. In [Part 2](./simulate-your-first-lightning-transaction-on-the-bitcoin-regtest-network-part-2-macos.md), we'll start both nodes and fund lnd1's wallet.

## Useful links

- [Bitcoin Core: bitcoin.conf configuration file](https://github.com/bitcoin/bitcoin/blob/master/doc/bitcoin-conf.md)
- [lnd: sample-lnd.conf](https://github.com/lightningnetwork/lnd/blob/master/sample-lnd.conf)
- [chainquery: bitcoin-cli documentation](https://chainquery.com/bitcoin-cli)
- Inspired by [Peter Tyonum](https://github.com/tvpeter): [How to Setup Bitcoin Core and Lightning Network Node Developer Environment](https://dev.to/tvpeter/how-to-setup-bitcoin-core-and-lightning-network-node-developer-environment-3lil) (start here), and [Michael Goldstein](https://github.com/bitstein): [Setting Up a Bitcoin/Lightning Network Test Environment](https://medium.com/@bitstein/setting-up-a-bitcoin-lightning-network-test-environment-ab967167594a) (go here next)
