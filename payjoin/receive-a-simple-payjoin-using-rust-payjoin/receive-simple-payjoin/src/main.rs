// Receive a Simple Payjoin (BIP 78) with payjoin 1.2.0.
// Each "Step" comment matches the section with the same name in
// ../../companion-article.md, so you can read the two side by side.

// Setting up: imports, plus the address our server answers on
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
use payjoin::bitcoin::{Amount, OutPoint};
use payjoin::receive::v1::{Headers, PayjoinProposal, UncheckedOriginalPayload, build_v1_pj_uri};
use payjoin::receive::{Error, JsonReply};
use payjoin::{ImplementationError, OutputSubstitution};
use tokio::net::TcpListener;
use tokio_rustls::TlsAcceptor;
use tokio_rustls::rustls::ServerConfig;
use tokio_rustls::rustls::pki_types::PrivateKeyDer;

// Step 8: The wallet helpers live in wallet.rs. Importing the trait is what
// lets the code below call bitcoind.fresh_address() and the other helpers.
mod wallet;
use wallet::ReceiverWallet;

const ENDPOINT: &str = "https://localhost:3010";

// Step 1: Connect to Bob's wallet
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Connect to the "bob" wallet on a regtest bitcoind
    let bitcoind = Client::new_with_auth(
        "http://localhost:18443/wallet/bob",
        Auth::UserPass("admin1".into(), "123".into()),
    )?;
    let address = bitcoind.fresh_address()?;

    // Step 2: Make the BIP 21 URI
    // We won't swap our output for another one, so we tell the sender up front
    let mut pj_uri = build_v1_pj_uri(&address, ENDPOINT, OutputSubstitution::Disabled)?;
    pj_uri.set_amount(Amount::from_sat(50_000));
    println!("Payjoin URI:\n{pj_uri}");

    // Step 3: Serve the payjoin endpoint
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

// Step 4: Answer the sender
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

fn build_proposal(
    body: &[u8],
    query: &str,
    headers: RequestHeaders,
    bitcoind: &Client,
    seen_inputs: &Mutex<HashSet<OutPoint>>,
) -> Result<PayjoinProposal, Error> {
    // Step 5: Check the Original PSBT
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

    // Step 6: Add Bob's input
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

    // Step 7: Sign and reply
    proposal.finalize_proposal(|psbt| {
        let signed = bitcoind.wallet_process_psbt(psbt).map_err(ImplementationError::new)?;
        signed.into_model().map(|m| m.psbt).map_err(ImplementationError::new)
    })
}
