// Wallet descriptor demo: parse a descriptor, check it, and derive its addresses.
// The comments below follow the "Decoding a sample wallet descriptor with rust"
// section of ../../companion-article.md and its "Here's what happened" bullets.

use std::str::FromStr;

use miniscript::bitcoin::Network;
use miniscript::{Descriptor, DescriptorPublicKey};

fn main() {
    // The descriptor from the article's anatomy section. To see the checksum at work, add
    // #wc3n3van to the end, then change 84' to 48': parsing fails with "Invalid checksum".
    let text = "wpkh([73c5da0a/84'/0'/0']xpub6CatWdiZiodmUeTDp8LT5or8nmbKNcuyvz7WyksVFkKB4RHwCD3XyuvPEbvqAQY3rAPshWcMLoP2fMFMKHPJ4ZeZXYVUhLv1VMrjPC7PW6V/0/*)";

    // Parse the string into a typed descriptor (fails on typos or bad keys)
    let descriptor = Descriptor::<DescriptorPublicKey>::from_str(text).expect("valid descriptor");

    // desc_type() and has_wildcard() confirm a ranged Wpkh descriptor; printing the whole
    // descriptor adds its #checksum
    println!("Type:     {:?}", descriptor.desc_type());
    println!("Ranged:   {}", descriptor.has_wildcard());
    println!("Full:     {descriptor}");

    // Replace the * with 0, 1, 2 and turn each result into an address
    for i in 0..3 {
        let address = descriptor
            .at_derivation_index(i)
            .expect("index is not hardened")
            .address(Network::Bitcoin)
            .expect("wpkh has an address form");
        println!("/0/{i}  ->  {address}");
    }
}
