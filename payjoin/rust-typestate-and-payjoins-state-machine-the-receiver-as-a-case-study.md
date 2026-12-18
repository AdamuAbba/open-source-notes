# Rust Typestate and Payjoin's State Machine: The Receiver as a Case Study

## Objective

The goal of this article is to help you

- understand the bug the typestate pattern exists to prevent
- build a two-state typestate in a few lines of Rust
  - give each state its own methods
  - use `self` so a transition uses up the old state
- read the `Receiver` in `payjoin` 1.2.0 as a state machine
- understand what `.save`, `Progress` and `Stasis` add to a transition
- know what the types can't prove, and what covers those gaps

## Requirements

- Read [Receive an Async Payjoin Using Rust Payjoin](./receive-an-async-payjoin-using-rust-payjoin/companion-article.md) first. This article zooms in on the typestates it walks through.
- Rust installed, if you want to run the example (I used `rustc` 1.98.1)

## Introduction

The `payjoin` receiver has a strange habit: a method can exist in the docs and still be missing from the value you're holding. Call `check_no_inputs_seen_before` too early and the compiler says no such method exists.

That's the **typestate pattern**: the protocol stage lives in the type, so the compiler enforces the order of the steps. Let's build a tiny one, read the real `Receiver` through it, then find where it stops helping.

## The bug we're preventing

Remember Mallory from [Part 1](./payjoin-part-1-bip-78-synchronous-payjoin-v1.md)? Say she posts an Original PSBT paying Bob 50,000 sats, and lists one of Bob's own UTXOs as if it were hers:

```text
   120,000  (Mallory)  ──┐ ┌──▶   50,000   Bob
                         ├─┤
    30,000  (Bob)      ──┘ └──▶   97,910   Mallory's change
                                  ──────
                         fee:      2,090   (209 vB x 10 sat/vB)
```

If Bob's wallet signs every input it recognizes, his own 30,000 sats help pay him. Mallory spends 22,090 sats (120,000 minus her change), of which 2,090 is the fee, so Bob is really 20,000 sats better off after "receiving" 50,000.

So BIP 78 tells the receiver to reject inputs it owns, or leave them unsigned. That check has to run before signing, and with ordinary methods on one struct, nothing stops `sign` being called first.

## What is the typestate pattern

Give every stage its own type, and only offer `sign` on the type you get by passing the check:

```text
┌────────────────────────────┐
│ Receiver<MaybeInputsOwned> │
└─────────────┬──────────────┘
              │ check_inputs_not_owned(self)
              ├──────────────────▶ Err: the value is gone
              ▼
┌────────────────────────────┐
│ Receiver<ReadyToSign>      │
│   sign(&self)              │
└────────────────────────────┘
```

```rust
struct MaybeInputsOwned {
    inputs: Vec<&'static str>,
}

struct ReadyToSign {
    inputs: Vec<&'static str>,
}

struct Receiver<State> {
    state: State,
}

impl Receiver<MaybeInputsOwned> {
    fn check_inputs_not_owned(
        self,
        is_owned: impl Fn(&str) -> bool,
    ) -> Result<Receiver<ReadyToSign>, String> {
        if self.state.inputs.iter().any(|input| is_owned(input)) {
            return Err("an input belongs to us".to_string());
        }
        Ok(Receiver { state: ReadyToSign { inputs: self.state.inputs } })
    }
}

impl Receiver<ReadyToSign> {
    fn sign(&self) {
        println!("signing a transaction with inputs {:?}", self.state.inputs);
    }
}

fn main() {
    let honest = Receiver { state: MaybeInputsOwned { inputs: vec!["mallory:0"] } };
    let ready = honest.check_inputs_not_owned(|input| input == "bob:0").unwrap();
    ready.sign();

    let attack = Receiver { state: MaybeInputsOwned { inputs: vec!["mallory:0", "bob:0"] } };
    match attack.check_inputs_not_owned(|input| input == "bob:0") {
        Ok(ready) => ready.sign(),
        Err(reason) => println!("rejected: {reason}"),
    }
}
```

**command:**

```zsh
cargo run
```

**output:**

```zsh
signing a transaction with inputs ["mallory:0"]
rejected: an input belongs to us
```

### Each state has its own methods

`Receiver<State>` is a generic struct: `State` is a placeholder filled in with a concrete type. `impl Receiver<ReadyToSign>` adds methods only to that one filling, so `sign` doesn't exist on `Receiver<MaybeInputsOwned>`. `impl Fn(&str) -> bool` in the argument position means "any function with this shape", which lets the caller supply the wallet lookup.

### A transition takes `self`

Plain `self` takes ownership: the value moves into the method, and the caller can't use it again. `&self` only borrows it, so the value stays put. Since `check_inputs_not_owned` takes `self`, the unchecked receiver is used up by the check.

### The next state has one door

To hold a `Receiver<ReadyToSign>`, you need something that returns one. In our single file you could write the struct by hand, but `payjoin`'s fields are private, so outside the crate the compiler refuses with `E0451`.

## Payjoin's state machine

The real type has the same shape, plus session data shared by every state:

```rust
pub struct Receiver<State> {
    pub(crate) state: State,
    pub(crate) session_context: SessionContext,
}
```

Here's the BIP 77 path through it:

```text
┌──────────────────────────┬─────────────────────────────┬──────────────────────────┐
│ State                    │ Leave it with               │ The next state knows     │
├──────────────────────────┼─────────────────────────────┼──────────────────────────┤
│ Initialized              │ create_poll_request,        │ an Original PSBT arrived │
│                          │ process_response            │                          │
│ UncheckedOriginalPayload │ check_broadcast_suitability │ it can be broadcast      │
│ MaybeInputsOwned         │ check_inputs_not_owned      │ no input is Bob's        │
│ MaybeInputsSeen          │ check_no_inputs_seen_before │ no input is a repeat     │
│ OutputsUnknown           │ identify_receiver_outputs   │ which outputs pay Bob    │
│ WantsOutputs             │ commit_outputs              │ outputs are final        │
│ WantsInputs              │ contribute_inputs,          │ Bob's inputs are in      │
│                          │ commit_inputs               │                          │
│ WantsFeeRange            │ apply_fee_range             │ the fee is settled       │
│ ProvisionalProposal      │ finalize_proposal           │ Bob signed his inputs    │
│ PayjoinProposal          │ create_post_request,        │ the proposal was posted  │
│                          │ process_response            │                          │
│ Monitor                  │ check_for_transaction       │ the transaction was seen │
└──────────────────────────┴─────────────────────────────┴──────────────────────────┘
```

Three more states handle the exits: `HasReplyableError`, `PendingFallback` and `Closed`.

Skip a row and it won't compile:

```zsh
error[E0599]: no method named `check_no_inputs_seen_before` found for struct `payjoin::receive::v2::Receiver<payjoin::receive::v2::MaybeInputsOwned>` in the current scope
  = note: the method was found for `payjoin::receive::v2::Receiver<payjoin::receive::v2::MaybeInputsSeen>`
```

Reuse an old state and you get `error[E0382]: use of moved value`.

### Transitions you have to save

A BIP 77 session can outlive the process, so checks return a transition value, and `.save` gets you the next state:

```rust
let proposal = proposal
    .check_inputs_not_owned(&mut |outpoint| bitcoind.owns_outpoint(outpoint))
    .save(&persister)?;
```

`save` writes the session event first and only then hands over the next state. The transition value has none of the next state's methods, so forgetting `.save` gives another `E0599`. If you ignore the value entirely, `#[must_use]` produces a compiler warning.

### Transitions that may not move

Polling might find nothing yet, so `process_response` can't promise a new state. Once saved, it returns an `enum` (a type that is one of several variants), and `match` makes you handle each:

```rust
match receiver.process_response(&res.bytes().await?, ctx).save(&persister)? {
    OptionalTransitionOutcome::Progress(proposal) => break proposal,
    OptionalTransitionOutcome::Stasis(same_receiver) => receiver = same_receiver,
}
```

`process_response` consumed `receiver`, so `Stasis` hands the same state back for the next poll.

### Methods that don't move

`pj_uri` and `create_poll_request` take `&self`, because reading the URI or building a request doesn't change the stage.

## What the types can't prove

### A step ran, and nothing about the answer

The types know a closure was called, and they can't judge what it returned. The async companion passes `&mut |_| Ok(false)` to `check_no_inputs_seen_before`, and it compiles.

I tried the same with ownership: a closure that always says "not mine", then a wallet that signs Mallory's fake input. A broadcast check should stop her first, because she can't produce Bob's signature, so my run used `assume_interactive_receiver`, the exit BIP 78 allows interactive receivers. It goes through the `v1` entry point, which needs no directory and shares this signing code with `v2`:

```zsh
ownership check honest: Err("check_inputs_not_owned: Protocol error: The receiver rejected the original PSBT.")
ownership check always false: Err("finalize_proposal: Implementation error: unexpected signature on input 2 from the original PSBT")
```

The broken check compiled and passed. A runtime check in `finalize_proposal` caught it, refusing any signature on an input from the Original. Input 2 is Bob's coin, moved along by his contributed input.

> **Honest gap:** `Receiver` implements `Clone`, and the `E0382` error even suggests calling it. A clone stays in the old state, so it can't jump ahead, but "the old state is gone" only holds if you don't copy it first.

### Types don't survive a crash

Types exist at compile time. A `Receiver<WantsInputs>` in memory dies with the process, so we rebuild it from the saved events:

```rust
let (session, _history) = replay_event_log(&persister)?;
match session {
    ReceiveSession::Initialized(receiver) => { /* poll again */ }
    ReceiveSession::WantsInputs(receiver) => { /* add inputs */ }
    _ => { /* one arm per state */ }
}
```

`ReceiveSession` has one variant per state, so the stage comes back as runtime data, and `match` turns it back into a type.

> **Tradeoff:** `InMemoryPersister` dies with the process too. I tested replay by dropping the receiver and rebuilding it from that log, which got me back to `Initialized`. Surviving a real crash takes a persister that writes to disk.

## Conclusion

You can now build a typestate, read `payjoin`'s `Receiver` as a state machine, and tell what its types prove: each step ran, in order. They can't tell whether your closures answered correctly, and they need `replay_event_log` to survive a restart. Next, try deleting a check from the async companion's code and reading the compiler's reply.

## Useful links

- [BIP 78: A Simple Payjoin Proposal](https://github.com/bitcoin/bips/blob/master/bip-0078.mediawiki)
- [BIP 77: Async Payjoin](https://github.com/bitcoin/bips/blob/master/bip-0077.md)
- [`payjoin` 1.2.0 `receive::v2` docs](https://docs.rs/payjoin/1.2.0/payjoin/receive/v2/index.html)
- [rust-payjoin](https://github.com/payjoin/rust-payjoin)
- [The Typestate Pattern in Rust](https://cliffle.com/blog/rust-typestate/) by [Cliff L. Biffle](https://github.com/cbiffle), the post `payjoin`'s own docs point to
