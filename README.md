# ZK Credit Bureau — backend

Collects off-chain financial signals, orchestrates proof generation requests, and relays proofs to the on-chain verifier.

## Overview

Users generate client-side zero-knowledge proofs (Noir / RISC Zero) over off-chain cash-flow signals (Open Banking history, Stripe revenue, anchor volume) without revealing raw transaction data. A Soroban verifier contract validates the proof and mints a non-transferable Credit Tier Token that dynamically adjusts a borrower's LTV in a lending pool, with repayment split automatically from incoming Stellar payment streams.

## Stack

- Rust, Tokio, Axum
- Talks to Soroban RPC and (where relevant) off-chain data sources

## Getting started

```bash
cp .env.example .env
cargo run
```

`GET /healthz` is wired up as a baseline liveness check.

## Status

Boilerplate scaffold — routes and the Soroban RPC client are stubs pending
the `credit_verifier` contract interface.
