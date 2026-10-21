// HD wallet demo: 12 words -> master key -> BIP44 addresses.
// The comments below follow the "Creating a new wallet in the rust app" section
// of ../../companion-article.md, whose BIP39, BIP32 and BIP44 bullets explain each step.

use std::str::FromStr;

use bip39::{Mnemonic, WordCount};
use bitcoin::bip32::{DerivationPath, Xpriv};
use bitcoin::secp256k1::Secp256k1;
use bitcoin::{Address, CompressedPublicKey, Network};

fn main() {
    // BIP39: 12 random words -> a 64-byte seed
    // To check the code, swap generate(...) for Mnemonic::parse(...) with the article's
    // "abandon ... about" test phrase: the first address must be 1LqBGSKuX5yYUonjxT5qGfpUsXKYYWeabA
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
