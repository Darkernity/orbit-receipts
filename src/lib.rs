#![no_std]

//! A payer's job ID identifies one escrow and its receipt for the life of the
//! deployment. Each deployment accepts just the token set at construction.

use soroban_sdk::{
    assert_with_error, contract, contracterror, contractevent, contractimpl, contracttype,
    symbol_short, token::TokenClient, Address, BytesN, Env, Executable, String, Symbol,
};

const TOKEN: Symbol = symbol_short!("token");
const MAX_MEMO_BYTES: u32 = 128;
const LIVE_LEDGERS: u32 = 1_500_000;

#[contracttype]
#[derive(Clone)]
enum Key {
    Job(Address, Symbol),
}

#[contracttype]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Status {
    Pending,
    Released,
    Refunded,
}

#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Record {
    pub payer: Address,
    pub job_id: Symbol,
    pub payee: Address,
    pub token: Address,
    pub amount: i128,
    pub memo: String,
    pub created_ledger: u32,
    pub status: Status,
    pub settled_ledger: Option<u32>,
    pub artifact_hash: Option<BytesN<32>>,
}

/// Four filterable topics. The data is the exact record after the transfer.
#[contractevent(topics = [], data_format = "single-value")]
pub struct Receipt {
    #[topic]
    pub action: Symbol,
    #[topic]
    pub payer: Address,
    #[topic]
    pub payee: Address,
    #[topic]
    pub job_id: Symbol,
    pub record: Record,
}

#[contracterror]
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
#[repr(u32)]
pub enum Error {
    InvalidAmount = 1,
    InvalidParties = 2,
    EmptyJobId = 3,
    MemoTooLong = 4,
    AlreadyExists = 5,
    NotFound = 6,
    NotPending = 7,
    EmptyHash = 8,
    TransferMismatch = 9,
    InvalidToken = 10,
}

#[contract]
pub struct ReceiptBook;

#[contractimpl]
impl ReceiptBook {
    /// The demo pins the native Stellar Asset Contract on Testnet.
    pub fn __constructor(env: &Env, token: Address) {
        assert_with_error!(
            env,
            token != env.current_contract_address()
                && matches!(
                    token.executable(),
                    Some(Executable::StellarAsset | Executable::Wasm(_))
                ),
            Error::InvalidToken
        );
        env.storage().instance().set(&TOKEN, &token);
        extend_book(env);
    }

    /// Immutable token address for this book.
    pub fn token(env: &Env) -> Address {
        env.storage().instance().get(&TOKEN).unwrap()
    }

    /// Lock base units once per (payer, job_id), including after settlement.
    pub fn create_payment(
        env: &Env,
        payer: Address,
        job_id: Symbol,
        payee: Address,
        amount: i128,
        memo: String,
    ) -> Result<Record, Error> {
        if amount <= 0 {
            return Err(Error::InvalidAmount);
        }
        let escrow = env.current_contract_address();
        if payee == payer || payee == escrow || payer == escrow {
            return Err(Error::InvalidParties);
        }
        if job_id == symbol_short!("") {
            return Err(Error::EmptyJobId);
        }
        if memo.len() > MAX_MEMO_BYTES {
            return Err(Error::MemoTooLong);
        }
        payer.require_auth();
        let key = Key::Job(payer.clone(), job_id.clone());
        if env.storage().persistent().has(&key) {
            return Err(Error::AlreadyExists);
        }

        let record = Record {
            payer,
            job_id,
            payee,
            token: Self::token(env),
            amount,
            memo,
            created_ledger: env.ledger().sequence(),
            status: Status::Pending,
            settled_ledger: None,
            artifact_hash: None,
        };
        apply(env, key, record)
    }

    /// Approve delivery. The payer signs the job ID and the artifact's SHA-256.
    /// Checking the actual bytes and quality is the payer's off-chain decision.
    pub fn release(
        env: &Env,
        payer: Address,
        job_id: Symbol,
        artifact_hash: BytesN<32>,
    ) -> Result<Record, Error> {
        if artifact_hash == BytesN::from_array(env, &[0; 32]) {
            return Err(Error::EmptyHash);
        }
        settle(env, payer, job_id, Some(artifact_hash))
    }

    /// Cancel a pending job and return its entire deposit to the payer.
    pub fn refund(env: &Env, payer: Address, job_id: Symbol) -> Result<Record, Error> {
        settle(env, payer, job_id, None)
    }

    /// Public, side-effect-free lookup. Unknown jobs return None.
    pub fn get_record(env: &Env, payer: Address, job_id: Symbol) -> Option<Record> {
        env.storage().persistent().get(&Key::Job(payer, job_id))
    }
}

fn settle(
    env: &Env,
    payer: Address,
    job_id: Symbol,
    artifact_hash: Option<BytesN<32>>,
) -> Result<Record, Error> {
    let key = Key::Job(payer, job_id);
    let mut record: Record = env
        .storage()
        .persistent()
        .get(&key)
        .ok_or(Error::NotFound)?;
    record.payer.require_auth();
    if record.status != Status::Pending {
        return Err(Error::NotPending);
    }

    record.status = if artifact_hash.is_some() {
        Status::Released
    } else {
        Status::Refunded
    };
    record.artifact_hash = artifact_hash;
    record.settled_ledger = Some(env.ledger().sequence());
    apply(env, key, record)
}

// Renew only in the second half of the lease. A read never changes the TTL.
fn extend_book(env: &Env) -> u32 {
    let ttl = LIVE_LEDGERS.min(env.storage().max_ttl());
    env.storage().instance().extend_ttl(ttl / 2, ttl);
    ttl
}

// Storage, token balances and the event commit together. A transfer failure or
// either unexpected balance change must roll back the entire invocation.
fn apply(env: &Env, key: Key, record: Record) -> Result<Record, Error> {
    let store = env.storage().persistent();
    store.set(&key, &record);
    let ttl = extend_book(env);
    store.extend_ttl(&key, ttl / 2, ttl);

    // Settlement always uses the original parties, asset and amount.
    let escrow = env.current_contract_address();
    let (from, to, action) = match record.status {
        Status::Pending => (&record.payer, &escrow, symbol_short!("deposited")),
        Status::Released => (&escrow, &record.payee, symbol_short!("released")),
        Status::Refunded => (&escrow, &record.payer, symbol_short!("refunded")),
    };
    let token = TokenClient::new(env, &record.token);
    let debit = token.balance(from);
    let credit = token.balance(to);
    token.transfer(from, to, &record.amount);
    if debit.checked_sub(token.balance(from)) != Some(record.amount)
        || token.balance(to).checked_sub(credit) != Some(record.amount)
    {
        return Err(Error::TransferMismatch);
    }

    Receipt {
        payer: record.payer.clone(),
        payee: record.payee.clone(),
        job_id: record.job_id.clone(),
        action,
        record: record.clone(),
    }
    .publish(env);
    Ok(record)
}

#[cfg(test)]
mod test;
