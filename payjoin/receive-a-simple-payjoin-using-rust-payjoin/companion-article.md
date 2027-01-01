# Receive a Simple Payjoin Using Rust Payjoin

## Objective

The goal of this article is to help you

- build a small Rust app that runs a BIP 78 payjoin endpoint using the Payjoin Dev Kit (PDK)
- serve that endpoint over HTTPS, as BIP 78 requires
- understand each typestate the receiver moves through
- reproduce the exact transaction from Part 1 on regtest, with `payjoin-cli` as the sender
- compare a BIP 78 receiver with a BIP 77 receiver

## Requirements

- Read [Payjoin Part 1: BIP 78, When the Receiver Chips In](../payjoin-part-1-bip-78-synchronous-payjoin-v1.md) first. This article is its companion.
- [Nigiri](https://github.com/vulpemventures/nigiri) and Docker. Nigiri runs regtest Bitcoin Core on port `18443` (login `admin1` / `123`), so stop any other bitcoind using that port
- Rust installed and configured on your machine

## Introduction

Part 1 ended with a catch: the receiver needs a live payjoin endpoint. `rust-payjoin` calls BIP 78 Simple Payjoin, so let's find out how simple that endpoint really is by building Bob's.

We'll use `payjoin` 1.2.0 with its `v1` feature. Alice pays with `payjoin-cli` using Part 1's numbers, and every code block comes from a project I compiled and ran.

## What we're building

```text
┌───────────┐                     ┌───────────┐      ┌───────────────────┐
│  Receiver │                     │   Sender  │      │  Bitcoin network  │
│ Bob's app │                     │   Alice   │      │      regtest      │
└─────┬─────┘                     └─────┬─────┘      └─────────┬─────────┘
      │     ┌─────────────────────┐     │                      │
      ├─────┤ BIP 21 URI with pj= ├────▶│                      │
      │     └─────────────────────┘     │                      │
      │                                 │                      │
      │        ┌───────────────┐        │                      │
      │◀───────┤ Original PSBT ├────────┤                      │
      │        └───────────────┘        │                      │
      │                                 │                      │
      │       ┌──────────────────┐      │                      │
      │       │ Payjoin proposal │      │                      │
      ├───────┤ PSBT             ├─────▶│                      │
      │       └──────────────────┘      │                      │
      │                                 │                      │
      │                                 │    ┌─────────────┐   │
      │                                 │    │ Payjoin     │   │
      │                                 ├────┤ transaction ├──▶│
      │                                 │    └─────────────┘   │
```

This layout follows the Protocol diagram in BIP 78. The left column is the app we're writing. There's no directory, no relay and no polling: Alice's request comes straight to Bob over HTTPS, and he answers on the same connection.

## Setting up

Start Nigiri and create three wallets. `miner` exists so that Alice holds exactly one 120,000-sat UTXO and Bob one 30,000-sat UTXO, as in Part 1. A coinbase output needs 100 blocks on top of it before it can be spent (coinbase maturity), so we mine 101 first.

**command:**

```zsh
nigiri start
nigiri rpc createwallet miner
nigiri rpc createwallet alice
nigiri rpc createwallet bob
nigiri rpc generatetoaddress 101 $(nigiri rpc --rpcwallet=miner getnewaddress)
nigiri rpc --rpcwallet=miner sendtoaddress $(nigiri rpc --rpcwallet=alice getnewaddress) 0.0012
nigiri rpc --rpcwallet=miner sendtoaddress $(nigiri rpc --rpcwallet=bob getnewaddress) 0.0003
nigiri rpc generatetoaddress 1 $(nigiri rpc --rpcwallet=miner getnewaddress)
```

Now create the project. With only the `v1` feature, `payjoin` leaves out the BIP 77 code. `hyper` and its helpers are the HTTP server, `tokio-rustls` adds TLS, and `rcgen` makes a certificate.

**command:**

```zsh
cargo new receive-simple-payjoin && cd receive-simple-payjoin
cargo add payjoin@=1.2.0 --no-default-features --features v1
cargo add corepc-client@0.17 --features client-sync
cargo add hyper@1 --features server,http1
cargo add hyper-util@0.1 --features tokio
cargo add http-body-util@0.1
cargo add tokio@1 --features full
cargo add tokio-rustls@0.26
cargo add rcgen@0.14
```

Open `src/main.rs`, delete what's there, and start with the imports.

> Quick note: Nigiri's Chopsticks service already holds port `3000`, so we use `3010`.

```rust
use std::collections::HashSet;
use std::sync::{Arc, Mutex};

use corepc_client::client_sync::Auth;
use corepc_client::client_sync::v29::Client;
use http_body_util::{BodyExt, Full};
use hyper::body::{Bytes, Incoming};
use hyper::server::conn::http1;
use hyper::service::service_fn;
use hyper::{Method, Request, Response, StatusCode};
use hyper_util::rt::TokioIo;
use payjoin::bitcoin::consensus::encode::serialize_hex;
use payjoin::bitcoin::psbt::Input;
use payjoin::bitcoin::{Address, Amount, Network, OutPoint, Script, TxIn, TxOut};
use payjoin::receive::v1::{Headers, PayjoinProposal, UncheckedOriginalPayload, build_v1_pj_uri};
use payjoin::receive::{Error, InputPair, JsonReply};
use payjoin::{ImplementationError, OutputSubstitution};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::rustls::pki_types::PrivateKeyDer;

const ENDPOINT: &str = "https://localhost:3010";
```

## Step 1: Connect to Bob's wallet

`#[tokio::main]` makes `main` async, so we can `.await` network calls. `fresh_address` is one of the helpers from step 8.

```rust
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Connect to the "bob" wallet on a regtest bitcoind
    let bitcoind = Client::new_with_auth(
        "http://localhost:18443/wallet/bob",
        Auth::UserPass("admin1".into(), "123".into()),
    )?;
    let address = bitcoind.fresh_address()?;
```

## Step 2: Make the BIP 21 URI

`pj=` tells Alice's wallet where to post. Our app never swaps its output, so `OutputSubstitution::Disabled` appears as `pjos=0` in the URI.

```rust
    // We won't swap our output for another one, so we tell the sender up front
    let mut pj_uri = build_v1_pj_uri(&address, ENDPOINT, OutputSubstitution::Disabled)?;
    pj_uri.set_amount(Amount::from_sat(50_000));
    println!("Payjoin URI:\n{pj_uri}");
```

## Step 3: Serve the payjoin endpoint

This is the part Part 1 warned about. `build_v1_pj_uri` rejects a plain `http://` endpoint unless it's an onion service.

A real shop has a certificate from a public authority. On regtest we generate a self-signed one and save it as `localhost.der`, so Alice's wallet can trust it.

```rust
    // BIP 78 requires TLS, so make a self-signed certificate the sender can trust
    let certified = rcgen::generate_simple_self_signed(vec!["localhost".to_string()])?;
    std::fs::write("localhost.der", certified.cert.der())?;
    let key = PrivateKeyDer::try_from(certified.signing_key.serialize_der())?;
    let tls_config = ServerConfig::builder()
        .with_no_client_auth()
        .with_single_cert(vec![certified.cert.der().clone()], key)?;
    let tls = TlsAcceptor::from(Arc::new(tls_config));

    // Arc shares these across connections, and Mutex lets one request at a time change the set
    let bitcoind = Arc::new(bitcoind);
    let seen_inputs = Arc::new(Mutex::new(HashSet::new()));

    let listener = TcpListener::bind("127.0.0.1:3010").await?;
    println!("Listening on {ENDPOINT}. Press Ctrl-C to stop.");
    loop {
        let (stream, _) = listener.accept().await?;
        let tls = tls.clone();
        let bitcoind = bitcoind.clone();
        let seen_inputs = seen_inputs.clone();
        tokio::spawn(async move {
            let Ok(stream) = tls.accept(stream).await else { return };
            let service =
                service_fn(move |req| handle_request(req, bitcoind.clone(), seen_inputs.clone()));
            let _ = http1::Builder::new().serve_connection(TokioIo::new(stream), service).await;
        });
    }
}
```

Some Rust worth pausing on:

- **`Arc`** is a shared pointer. Each connection runs as its own task, and `.clone()` copies the pointer and leaves one wallet client underneath.
- **`Mutex`** guards data that tasks change, here the seen inputs.
- **`async move`** gives the new task ownership of those clones.
- **`let Ok(stream) = ... else { return };`** drops the connection if the TLS handshake fails.

## Step 4: Answer the sender

Each POST is one Payjoin attempt. `Headers` is the PDK's trait for reading request headers, so we implement it for `hyper`'s type. Success returns the Payjoin proposal PSBT. Failure returns BIP 78's JSON error format, and `payjoin-cli` prints a command Alice can run to broadcast her Original instead.

```rust
// Lets the library read headers from hyper's request type
struct RequestHeaders<'a>(&'a hyper::HeaderMap);

impl Headers for RequestHeaders<'_> {
    fn get_header(&self, key: &str) -> Option<&str> {
        self.0.get(key).and_then(|value| value.to_str().ok())
    }
}

async fn handle_request(
    req: Request<Incoming>,
    bitcoind: Arc<Client>,
    seen_inputs: Arc<Mutex<HashSet<OutPoint>>>,
) -> Result<Response<Full<Bytes>>, hyper::Error> {
    if req.method() != Method::POST {
        let mut response = Response::new(Full::from("Not found"));
        *response.status_mut() = StatusCode::NOT_FOUND;
        return Ok(response);
    }

    let (parts, body) = req.into_parts();
    let body = body.collect().await?.to_bytes();
    let query = parts.uri.query().unwrap_or("");
    let headers = RequestHeaders(&parts.headers);

    let response = match build_proposal(&body, query, headers, &bitcoind, &seen_inputs) {
        Ok(proposal) => {
            let tx = proposal.psbt().clone().extract_tx_unchecked_fee_rate();
            println!("Replied with Payjoin proposal {}", tx.compute_txid());
            Response::new(Full::from(proposal.psbt().to_string()))
        }
        Err(error) => {
            println!("Rejected the request: {error}");
            let reply = JsonReply::from(&error);
            let mut response = Response::new(Full::from(reply.to_json().to_string()));
            *response.status_mut() = StatusCode::from_u16(reply.status_code())
                .unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
            response
        }
    };
    Ok(response)
}
```

`build_proposal` walks these typestates. A typestate is a type that only offers the next valid step, so skipping a check is a compile error:

```text
┌──────────────────────────────┐
│ UncheckedOriginalPayload     │
└──────────────┬───────────────┘
               │ Step 5: check_broadcast_suitability
               ▼
┌──────────────────────────────┐
│ MaybeInputsOwned             │
└──────────────┬───────────────┘
               │ check_inputs_not_owned
               ▼
┌──────────────────────────────┐
│ MaybeInputsSeen              │
└──────────────┬───────────────┘
               │ check_no_inputs_seen_before
               ▼
┌──────────────────────────────┐
│ OutputsUnknown               │
└──────────────┬───────────────┘
               │ identify_receiver_outputs
               ▼
┌──────────────────────────────┐
│ WantsOutputs                 │
└──────────────┬───────────────┘
               │ Step 6: commit_outputs
               ▼
┌──────────────────────────────┐
│ WantsInputs                  │
└──────────────┬───────────────┘
               │ contribute_inputs, commit_inputs
               ▼
┌──────────────────────────────┐
│ WantsFeeRange                │
└──────────────┬───────────────┘
               │ apply_fee_range
               ▼
┌──────────────────────────────┐
│ ProvisionalProposal          │
└──────────────┬───────────────┘
               │ Step 7: finalize_proposal
               ▼
┌──────────────────────────────┐
│ PayjoinProposal              │
└──────────────────────────────┘
```

## Step 5: Check the Original PSBT

```rust
fn build_proposal(
    body: &[u8],
    query: &str,
    headers: RequestHeaders,
    bitcoind: &Client,
    seen_inputs: &Mutex<HashSet<OutPoint>>,
) -> Result<PayjoinProposal, Error> {
    let proposal = UncheckedOriginalPayload::from_request(body, query, headers)?;
    let proposal = proposal.check_broadcast_suitability(None, |tx| {
        let result = bitcoind
            .test_mempool_accept(std::slice::from_ref(tx))
            .map_err(ImplementationError::new)?;
        Ok(result.0.first().is_some_and(|r| r.allowed))
    })?;

    println!(
        "Original PSBT received! Broadcast this fallback transaction if the Payjoin fails:\n{}",
        serialize_hex(&proposal.extract_tx_to_schedule_broadcast())
    );

    let proposal =
        proposal.check_inputs_not_owned(&mut |outpoint| bitcoind.owns_outpoint(outpoint))?;
    // insert returns false if the set already held this input, which means we've seen it before
    let proposal = proposal.check_no_inputs_seen_before(&mut |outpoint| {
        Ok(!seen_inputs.lock().expect("lock not poisoned").insert(*outpoint))
    })?;
    let proposal =
        proposal.identify_receiver_outputs(&mut |script| bitcoind.owns_script(script))?;
```

These include Part 1's defences against the UTXO probing attack:

- **`check_broadcast_suitability`** runs `testmempoolaccept`, so a probe has to be a real, broadcastable payment. `std::slice::from_ref(tx)` lends one transaction as a one-item list, because `testmempoolaccept` takes a list.
- **`check_inputs_not_owned`** stops Alice tricking Bob into signing his own input.
- **`check_no_inputs_seen_before`** refuses inputs Bob has already been shown. When I posted the same Original twice, the first POST returned a Payjoin proposal and the second `original-psbt-rejected`.
- **`identify_receiver_outputs`** finds which output pays Bob.

## Step 6: Add Bob's input

`try_preserving_privacy` picks the input that avoids the Unnecessary Input Heuristic 2 (UIH2). `apply_fee_range(None, None)` pays for Bob's 68-vB input, taking up to 680 sats from Alice's change, as she allowed.

```rust
    let proposal = proposal.commit_outputs();
    let candidate_inputs = bitcoind.input_pairs().map_err(Error::Implementation)?;
    let selected_input = proposal
        .try_preserving_privacy(candidate_inputs)
        .map_err(|e| Error::Implementation(ImplementationError::new(e)))?;
    let proposal = proposal
        .contribute_inputs(vec![selected_input])
        .map_err(|e| Error::Implementation(ImplementationError::new(e)))?
        .commit_inputs();
    let proposal = proposal.apply_fee_range(None, None)?;
```

## Step 7: Sign and reply

`walletprocesspsbt` signs Bob's input, and the result becomes the HTTP response from step 4.

```rust
    proposal.finalize_proposal(|psbt| {
        let signed = bitcoind.wallet_process_psbt(psbt).map_err(ImplementationError::new)?;
        signed.into_model().map(|m| m.psbt).map_err(ImplementationError::new)
    })
}
```

## Step 8: The wallet helpers

Add these at the end. A trait lets us add methods to `corepc-client`'s `Client`. They match the [BIP 77 receiver](../receive-an-async-payjoin-using-rust-payjoin/companion-article.md)'s helpers, except that `input_pairs` returns `ImplementationError` to fit `build_proposal`.

```rust
/// Small helpers that answer the receiver's questions using bitcoind
trait ReceiverWallet {
    fn fresh_address(&self) -> Result<Address, Box<dyn std::error::Error>>;
    fn owns_script(&self, script: &Script) -> Result<bool, ImplementationError>;
    fn owns_outpoint(&self, outpoint: &OutPoint) -> Result<bool, ImplementationError>;
    fn input_pairs(&self) -> Result<Vec<InputPair>, ImplementationError>;
}

impl ReceiverWallet for Client {
    fn fresh_address(&self) -> Result<Address, Box<dyn std::error::Error>> {
        Ok(self.get_new_address(None, None)?.into_model()?.0.assume_checked())
    }

    fn owns_script(&self, script: &Script) -> Result<bool, ImplementationError> {
        let Ok(address) = Address::from_script(script, Network::Regtest) else {
            return Ok(false);
        };
        let info = self.get_address_info(&address).map_err(ImplementationError::new)?;
        Ok(info.is_mine)
    }

    fn owns_outpoint(&self, outpoint: &OutPoint) -> Result<bool, ImplementationError> {
        // If our wallet doesn't know the funding transaction, the coin can't be ours
        let Ok(funding) = self.get_transaction(outpoint.txid) else {
            return Ok(false);
        };
        let tx = funding.into_model().map_err(ImplementationError::new)?.tx;
        match tx.output.get(outpoint.vout as usize) {
            Some(txout) => self.owns_script(&txout.script_pubkey),
            None => Ok(false),
        }
    }

    fn input_pairs(&self) -> Result<Vec<InputPair>, ImplementationError> {
        let unspent = self.list_unspent().map_err(ImplementationError::new)?;
        let unspent = unspent.into_model().map_err(ImplementationError::new)?.0;
        let pairs = unspent
            .into_iter()
            .map(|utxo| {
                let txin = TxIn {
                    previous_output: OutPoint { txid: utxo.txid, vout: utxo.vout },
                    ..Default::default()
                };
                let psbtin = Input {
                    witness_utxo: Some(TxOut {
                        value: utxo.amount,
                        script_pubkey: utxo.script_pubkey,
                    }),
                    ..Default::default()
                };
                InputPair::new(txin, psbtin, None).expect("bitcoind gives us valid inputs")
            })
            .collect();
        Ok(pairs)
    }
}
```

## Running the demo

Start the receiver and leave it running.

**command:**

```zsh
cargo run
```

**output:**

```zsh
Payjoin URI:
bitcoin:bcrt1q9j5fz2wa438u8qt24kwlxeru29ysgekfjxumak?amount=0.0005&pjos=0&pj=HTTPS://LOCALHOST:3010/
Listening on https://localhost:3010. Press Ctrl-C to stop.
```

In a second terminal, install `payjoin-cli` as Alice's wallet. The default build only speaks BIP 77, so we ask for `v1`, and `_manual-tls` adds the `--root-certificate` flag. `--root .` keeps this build apart from any other `payjoin-cli`.

**command:**

```zsh
mkdir alice && cd alice
cargo install payjoin-cli --version 1.0.0 --no-default-features --features v1,_manual-tls --root .
```

Create a `config.toml` in that folder.

```toml
[bitcoind]
rpcuser = "admin1"
rpcpassword = "123"
rpchost = "http://localhost:18443/wallet/alice"
```

Now pay at Part 1's 10 sat/vB, pointing `--root-certificate` at the file our app wrote.

**command:**

```zsh
./bin/payjoin-cli --root-certificate <PATH TO>/receive-simple-payjoin/localhost.der send "<PAYJOIN URI>" --fee-rate 10
```

**output:**

```zsh
Sending Original PSBT to https://LOCALHOST:3010/?v=1&disableoutputsubstitution=true&additionalfeeoutputindex=0&maxadditionalfeecontribution=680&minfeerate=10
Payjoin sent. TXID: 402c8b03c99ee7d1cbe6d99b3549302b88b15d968ff2d13326b0b70013ef135a
```

> Quick note: `payjoin-cli` locks the coin while it pays. If an attempt fails, free it with `nigiri rpc --rpcwallet=alice lockunspent true` before trying again.

There's Part 1's fine print in the query string: `maxadditionalfeecontribution=680`. Back in the first terminal:

**output:**

```zsh
Original PSBT received! Broadcast this fallback transaction if the Payjoin fails:
02000000000101d0834f1dc86f9eabeabf2176b8c49737c150167d5efa6655ee...
Replied with Payjoin proposal 402c8b03c99ee7d1cbe6d99b3549302b88b15d968ff2d13326b0b70013ef135a
```

Mine a block and check both wallets.

**command:**

```zsh
nigiri rpc generatetoaddress 1 $(nigiri rpc --rpcwallet=miner getnewaddress)
nigiri rpc --rpcwallet=alice getbalance
nigiri rpc --rpcwallet=bob getbalance
```

**output:**

```zsh
0.00067910
0.00080000
```

```text
   120,000  (Alice)  ──┐ ┌──▶   80,000   Bob      (50,000 + his own 30,000)
                       ├─┤
    30,000  (Bob)    ──┘ └──▶   67,910   Alice's change
                                ──────
                       fee:      2,090
```

The amounts match Part 1. `getmempoolentry` reports 208 vB rather than 209, because the 2,090-sat fee was set before signing, assuming the largest possible signatures. The change output came first in my run, so `additionalfeeoutputindex` was `0`: Bitcoin Core randomizes the change position.

> **Honest gap:** this app prints the fallback transaction but never broadcasts it, where a real shop would after BIP 78's one-minute timeout. It also forgets `seen_inputs` on restart.

## How this compares to the BIP 77 receiver

```text
┌─────────────────┬───────────────────────────────┬──────────────────────────────┐
│                 │ BIP 78 (this article)         │ BIP 77 (async companion)     │
├─────────────────┼───────────────────────────────┼──────────────────────────────┤
│ Transport       │ our own HTTPS server          │ directory, through a relay   │
│ Bob's role      │ listens for a POST            │ polls a mailbox              │
│ Online together │ required                      │ not required                 │
│ TLS             │ our problem                   │ the directory's problem      │
│ Encryption      │ TLS, ends at Bob's server     │ HPKE, ends at Bob's wallet   │
│ Session state   │ none: request, then response  │ persister saves every step   │
│ After replying  │ no Monitor state              │ Monitor watches for the tx   │
│ Crate feature   │ v1                            │ v2 (io for fetching keys)    │
└─────────────────┴───────────────────────────────┴──────────────────────────────┘
```

The checks and the input contribution are the same in both.

## Conclusion

Bob's endpoint is an HTTPS server around the receiver checks: check the Original PSBT, add an input, sign, reply. The hard part sits outside the code, because the server must stay online with keys that sign automatically. `nigiri stop` shuts everything down. [Part 2](../payjoin-part-2-bip-77-async-payjoin-v2.md) shows how BIP 77 removes that requirement.

## Useful links

- [BIP 78: A Simple Payjoin Proposal](https://github.com/bitcoin/bips/blob/master/bip-0078.mediawiki)
- [payjoin/rust-payjoin](https://github.com/payjoin/rust-payjoin)
- [payjoin crate documentation](https://docs.rs/payjoin/1.2.0)
- [payjoin-cli](https://github.com/payjoin/rust-payjoin/tree/master/payjoin-cli)
