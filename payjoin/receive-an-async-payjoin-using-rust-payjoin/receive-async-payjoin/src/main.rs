// Receive an async Payjoin (BIP 77) with payjoin 1.2.0.
// Each "Step" comment matches the section with the same name in
// ../../companion-article.md, so you can read the two side by side.

// Setting up: imports, plus the OHTTP relay and Payjoin directory this demo uses
use std::time::Duration;

use corepc_client::client_sync::v29::Client;
use corepc_client::client_sync::Auth;
use payjoin::bitcoin::consensus::encode::serialize_hex;
use payjoin::bitcoin::Amount;
use payjoin::persist::{InMemoryPersister, OptionalTransitionOutcome};
use payjoin::receive::v2::{ReceiverBuilder, SessionEvent};
use payjoin::ImplementationError;

// Step 8: The wallet helpers live in wallet.rs. Importing the trait is what
// lets main call bitcoind.fresh_address() and the other helpers.
mod wallet;
use wallet::ReceiverWallet;

const OHTTP_RELAY: &str = "https://pj.benalleng.com";
const DIRECTORY: &str = "https://payjo.in";

// Step 1: Connect to the receiver's wallet
#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    // Connect to the "receiver" wallet on a regtest bitcoind
    let bitcoind = Client::new_with_auth(
        "http://localhost:18443/wallet/receiver",
        Auth::UserPass("admin1".into(), "123".into()),
    )?;
    let address = bitcoind.fresh_address()?;

    // Step 2: Start a session
    // Fetch the directory's OHTTP keys through the relay
    let ohttp_keys = payjoin::io::fetch_ohttp_keys(OHTTP_RELAY, DIRECTORY).await?;

    // Every state transition is saved to this persister before we can use the next state
    let persister = InMemoryPersister::<SessionEvent>::default();

    // Initialize the receiver session and print the BIP21 URI
    let mut receiver = ReceiverBuilder::new(address, DIRECTORY, ohttp_keys)?
        .with_amount(Amount::from_sat(1_000_000))
        .build()
        .save(&persister)?;
    println!("Payjoin URI:\n{}", receiver.pj_uri());

    // Step 3: Wait for the sender
    // Poll the directory until the sender's Original PSBT arrives
    let http = reqwest::Client::new();
    let proposal = loop {
        println!("Polling receive request...");
        let (req, ctx) = receiver.create_poll_request(OHTTP_RELAY)?;
        let res = http
            .post(req.url)
            .header("Content-Type", req.content_type)
            .body(req.body)
            .send()
            .await?;
        match receiver.process_response(&res.bytes().await?, ctx).save(&persister)? {
            OptionalTransitionOutcome::Progress(proposal) => break proposal,
            OptionalTransitionOutcome::Stasis(same_receiver) => receiver = same_receiver,
        }
    };

    // Step 4: Check the sender's proposal
    // Validate the sender's proposal
    let proposal = proposal
        .check_broadcast_suitability(None, |tx| {
            let result = bitcoind.test_mempool_accept(&[tx.clone()]).map_err(ImplementationError::new)?;
            Ok(result.0.first().is_some_and(|r| r.allowed))
        })
        .save(&persister)?;

    println!(
        "Original PSBT received! Broadcast this fallback transaction if the Payjoin fails:\n{}",
        serialize_hex(&proposal.extract_tx_to_schedule_broadcast())
    );

    let proposal = proposal
        .check_inputs_not_owned(&mut |outpoint| bitcoind.owns_outpoint(outpoint))
        .save(&persister)?;
    let proposal = proposal.check_no_inputs_seen_before(&mut |_| Ok(false)).save(&persister)?;
    let proposal = proposal
        .identify_receiver_outputs(&mut |script| bitcoind.owns_script(script))
        .save(&persister)?;

    // Step 5: Add our input
    // Augment the proposal: keep our outputs, add one of our inputs, set the fee range
    let proposal = proposal.commit_outputs().save(&persister)?;
    let candidate_inputs = bitcoind.input_pairs()?;
    let selected_input = proposal.try_preserving_privacy(candidate_inputs)?;
    let proposal = proposal
        .contribute_inputs(vec![selected_input])?
        .commit_inputs()
        .save(&persister)?;
    let proposal = proposal.apply_fee_range(None, None).save(&persister)?;

    // Step 6: Sign and reply
    // Sign our input and send the Payjoin proposal back to the sender
    let proposal = proposal
        .finalize_proposal(|psbt| {
            let signed = bitcoind.wallet_process_psbt(psbt).map_err(ImplementationError::new)?;
            signed.into_model().map(|m| m.psbt).map_err(ImplementationError::new)
        })
        .save(&persister)?;

    let (req, ctx) = proposal.create_post_request(OHTTP_RELAY)?;
    let res = http
        .post(req.url)
        .header("Content-Type", req.content_type)
        .body(req.body)
        .send()
        .await?;
    let txid = proposal.psbt().clone().extract_tx_unchecked_fee_rate().compute_txid();
    let mut monitor = proposal.process_response(&res.bytes().await?, ctx).save(&persister)?;
    println!("Payjoin proposal sent. Waiting for the sender to broadcast {txid}...");

    // Step 7: Watch for the transaction
    // Watch our wallet until the Payjoin (or the fallback) shows up
    loop {
        let outcome = monitor
            .check_for_transaction(|txid| match bitcoind.get_transaction(txid) {
                Ok(tx) => Ok(Some(tx.into_model().map_err(ImplementationError::new)?.tx)),
                Err(_) => Ok(None),
            })
            .save(&persister)?;
        match outcome {
            OptionalTransitionOutcome::Progress(()) => break,
            OptionalTransitionOutcome::Stasis(same_monitor) => monitor = same_monitor,
        }
        tokio::time::sleep(Duration::from_secs(2)).await;
    }
    println!("Payjoin transaction found in the mempool. Done!");

    Ok(())
}
