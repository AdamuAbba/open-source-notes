// Step 8: The wallet helpers (see ../../companion-article.md).
// main.rs pulls this file in with `mod wallet;` and uses the trait below.

use corepc_client::client_sync::v29::Client;
use payjoin::ImplementationError;
use payjoin::bitcoin::psbt::Input;
use payjoin::bitcoin::{Address, Network, OutPoint, Script, TxIn, TxOut};
use payjoin::receive::InputPair;

/// Small helpers that answer the receiver's questions using bitcoind
pub trait ReceiverWallet {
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
