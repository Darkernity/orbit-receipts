use super::*;
use soroban_sdk::{
    testutils::{
        Address as _, AuthorizedFunction, AuthorizedInvocation, Events as _, IssuerFlags,
        Ledger as _, MockAuth, MockAuthInvoke, StellarAssetIssuer,
    },
    token::StellarAssetClient,
    IntoVal, InvokeError, Val,
};

const FUNDS: i128 = 10_000;
const PRICE: i128 = 375;
const JOB: Symbol = symbol_short!("job_42");

struct Fixture {
    env: Env,
    id: Address,
    token: Address,
    issuer: StellarAssetIssuer,
    payer: Address,
    payee: Address,
    memo: String,
    hash: BytesN<32>,
}

impl Fixture {
    fn new() -> Self {
        let env = Env::default();
        env.ledger().set_sequence_number(101);
        let payer = Address::generate(&env);
        let payee = Address::generate(&env);
        let admin = Address::generate(&env);
        let asset = env.register_stellar_asset_contract_v2(admin);
        let token = asset.address();
        StellarAssetClient::new(&env, &token)
            .mock_all_auths()
            .mint(&payer, &FUNDS);
        let id = env.register(ReceiptBook, (&token,));
        let memo = String::from_str(&env, "normalize quarterly report");
        let hash = BytesN::from_array(&env, &[0xab; 32]);
        Self {
            env,
            id,
            token,
            issuer: asset.issuer(),
            payer,
            payee,
            memo,
            hash,
        }
    }

    fn book(&self) -> ReceiptBookClient<'_> {
        ReceiptBookClient::new(&self.env, &self.id)
    }

    fn deposit(&self) -> Record {
        self.book().mock_all_auths().create_payment(
            &self.payer,
            &JOB,
            &self.payee,
            &PRICE,
            &self.memo,
        )
    }

    fn release(&self) -> Record {
        self.book()
            .mock_all_auths()
            .release(&self.payer, &JOB, &self.hash)
    }

    fn refund(&self) -> Record {
        self.book().mock_all_auths().refund(&self.payer, &JOB)
    }

    fn read(&self) -> Option<Record> {
        self.book().set_auths(&[]).get_record(&self.payer, &JOB)
    }

    fn balances(&self, payer: i128, escrow: i128, payee: i128) {
        let asset = TokenClient::new(&self.env, &self.token);
        assert_eq!(asset.balance(&self.payer), payer);
        assert_eq!(asset.balance(&self.id), escrow);
        assert_eq!(asset.balance(&self.payee), payee);
    }

    // Check immediately after the call, before a getter resets the event buffer.
    fn event(&self, action: Symbol, expected: &Record) {
        let e = &self.env;
        let topics: soroban_sdk::Vec<Val> = soroban_sdk::vec![
            e,
            action.into_val(e),
            self.payer.into_val(e),
            self.payee.into_val(e),
            JOB.into_val(e)
        ];
        let data: Val = expected.into_val(e);
        assert_eq!(
            self.env.events().all().filter_by_contract(&self.id),
            soroban_sdk::vec![e, (self.id.clone(), topics, data)]
        );
    }

    fn no_events(&self) {
        assert!(self.env.events().all().events().is_empty());
    }
}

#[test]
fn deposit_then_release_reconciles_auth_events_record_and_balances() {
    let f = Fixture::new();
    let e = &f.env;
    let mut expected = Record {
        payer: f.payer.clone(),
        job_id: JOB,
        payee: f.payee.clone(),
        amount: PRICE,
        memo: f.memo.clone(),
        token: f.token.clone(),
        status: Status::Pending,
        created_ledger: 101,
        settled_ledger: None,
        artifact_hash: None,
    };
    assert_eq!(f.deposit(), expected);
    assert_eq!(
        e.auths(),
        [(
            f.payer.clone(),
            AuthorizedInvocation {
                function: AuthorizedFunction::Contract((
                    f.id.clone(),
                    Symbol::new(e, "create_payment"),
                    (&f.payer, JOB, &f.payee, PRICE, &f.memo).into_val(e),
                )),
                sub_invocations: [AuthorizedInvocation {
                    function: AuthorizedFunction::Contract((
                        f.token.clone(),
                        symbol_short!("transfer"),
                        (&f.payer, &f.id, PRICE).into_val(e),
                    )),
                    sub_invocations: [].into(),
                }]
                .into(),
            }
        )]
    );
    f.event(symbol_short!("deposited"), &expected);
    assert_eq!(f.read(), Some(expected.clone()));
    f.no_events();
    f.balances(FUNDS - PRICE, PRICE, 0);

    e.ledger().set_sequence_number(108);
    expected.status = Status::Released;
    expected.settled_ledger = Some(108);
    expected.artifact_hash = Some(f.hash.clone());
    assert_eq!(f.release(), expected);
    assert_eq!(
        e.auths(),
        [(
            f.payer.clone(),
            AuthorizedInvocation {
                function: AuthorizedFunction::Contract((
                    f.id.clone(),
                    symbol_short!("release"),
                    (&f.payer, JOB, &f.hash).into_val(e),
                )),
                sub_invocations: [].into(),
            }
        )]
    );
    f.event(symbol_short!("released"), &expected);
    assert_eq!(f.read(), Some(expected));
    f.balances(FUNDS - PRICE, 0, PRICE);
}

#[test]
fn payee_cannot_authorize_release() {
    let f = Fixture::new();
    let pending = f.deposit();
    let result = f
        .book()
        .mock_auths(&[MockAuth {
            address: &f.payee,
            invoke: &MockAuthInvoke {
                contract: &f.id,
                fn_name: "release",
                args: (&f.payer, JOB, &f.hash).into_val(&f.env),
                sub_invokes: &[],
            },
        }])
        .try_release(&f.payer, &JOB, &f.hash);
    assert_eq!(result, Err(Err(InvokeError::Abort)));
    f.no_events();
    assert_eq!(f.read(), Some(pending));
    f.balances(FUNDS - PRICE, PRICE, 0);
    assert_eq!(f.release().status, Status::Released);
}

#[test]
fn repeated_release_and_refund_after_release_are_rejected() {
    let f = Fixture::new();
    f.deposit();
    let final_record = f.release();
    let book = f.book().mock_all_auths();
    assert_eq!(
        book.try_release(&f.payer, &JOB, &f.hash),
        Err(Ok(Error::NotPending))
    );
    f.no_events();
    assert_eq!(book.try_refund(&f.payer, &JOB), Err(Ok(Error::NotPending)));
    f.no_events();
    assert_eq!(f.read(), Some(final_record));
    f.balances(FUNDS - PRICE, 0, PRICE);
}

#[test]
fn refund_before_release_returns_full_deposit() {
    let f = Fixture::new();
    let mut expected = f.deposit();
    f.env.ledger().set_sequence_number(115);
    expected.status = Status::Refunded;
    expected.settled_ledger = Some(115);
    assert_eq!(f.refund(), expected);
    assert_eq!(
        f.env.auths(),
        [(
            f.payer.clone(),
            AuthorizedInvocation {
                function: AuthorizedFunction::Contract((
                    f.id.clone(),
                    symbol_short!("refund"),
                    (&f.payer, JOB).into_val(&f.env),
                )),
                sub_invocations: [].into(),
            }
        )]
    );
    f.event(symbol_short!("refunded"), &expected);
    assert_eq!(f.read(), Some(expected));
    f.balances(FUNDS, 0, 0);
}

#[test]
fn release_after_refund_and_double_refund_are_rejected() {
    let f = Fixture::new();
    f.deposit();
    let final_record = f.refund();
    let book = f.book().mock_all_auths();
    assert_eq!(
        book.try_release(&f.payer, &JOB, &f.hash),
        Err(Ok(Error::NotPending))
    );
    assert_eq!(book.try_refund(&f.payer, &JOB), Err(Ok(Error::NotPending)));
    f.no_events();
    assert_eq!(f.read(), Some(final_record));
    f.balances(FUNDS, 0, 0);
}

#[test]
fn zero_and_negative_amounts_do_not_create_a_receipt() {
    let f = Fixture::new();
    for amount in [0, -1, i128::MIN] {
        assert_eq!(
            f.book()
                .mock_all_auths()
                .try_create_payment(&f.payer, &JOB, &f.payee, &amount, &f.memo),
            Err(Ok(Error::InvalidAmount))
        );
        f.no_events();
    }
    assert_eq!(f.read(), None);
    f.balances(FUNDS, 0, 0);
}

#[test]
fn unsigned_writes_fail_while_reads_are_public() {
    let f = Fixture::new();
    let denied = f.book().set_auths(&[]);
    assert_eq!(
        denied.try_create_payment(&f.payer, &JOB, &f.payee, &PRICE, &f.memo),
        Err(Err(InvokeError::Abort))
    );
    f.no_events();
    assert_eq!(f.read(), None);
    f.balances(FUNDS, 0, 0);
    let pending = f.deposit();
    assert_eq!(
        denied.try_release(&f.payer, &JOB, &f.hash),
        Err(Err(InvokeError::Abort))
    );
    f.no_events();
    assert_eq!(
        denied.try_refund(&f.payer, &JOB),
        Err(Err(InvokeError::Abort))
    );
    f.no_events();
    assert_eq!(f.read(), Some(pending));
    f.balances(FUNDS - PRICE, PRICE, 0);
}

#[test]
fn neither_provider_nor_stranger_can_cancel_a_job() {
    let f = Fixture::new();
    let pending = f.deposit();
    let stranger = Address::generate(&f.env);
    for signer in [&stranger, &f.payee] {
        let result = f
            .book()
            .mock_auths(&[MockAuth {
                address: signer,
                invoke: &MockAuthInvoke {
                    contract: &f.id,
                    fn_name: "refund",
                    args: (&f.payer, JOB).into_val(&f.env),
                    sub_invokes: &[],
                },
            }])
            .try_refund(&f.payer, &JOB);
        assert_eq!(result, Err(Err(InvokeError::Abort)));
        f.no_events();
    }
    assert_eq!(f.read(), Some(pending));
    f.balances(FUNDS - PRICE, PRICE, 0);
}

#[test]
fn approval_is_bound_to_the_artifact_bytes() {
    let f = Fixture::new();
    let pending = f.deposit();
    let book = f.book();
    let approval = MockAuthInvoke {
        contract: &f.id,
        fn_name: "release",
        args: (&f.payer, JOB, &f.hash).into_val(&f.env),
        sub_invokes: &[],
    };
    let auth = [MockAuth {
        address: &f.payer,
        invoke: &approval,
    }];
    let other = BytesN::from_array(&f.env, &[42; 32]);
    assert_eq!(
        book.mock_auths(&auth).try_release(&f.payer, &JOB, &other),
        Err(Err(InvokeError::Abort))
    );
    f.no_events();
    let blank = BytesN::from_array(&f.env, &[0; 32]);
    assert_eq!(
        book.mock_all_auths().try_release(&f.payer, &JOB, &blank),
        Err(Ok(Error::EmptyHash))
    );
    assert_eq!(f.read(), Some(pending));
    assert_eq!(
        book.mock_auths(&auth)
            .release(&f.payer, &JOB, &f.hash)
            .artifact_hash,
        Some(f.hash.clone())
    );
    f.balances(FUNDS - PRICE, 0, PRICE);
}

#[test]
fn a_retry_cannot_charge_twice_or_overwrite_a_settled_receipt() {
    let f = Fixture::new();
    let pending = f.deposit();
    let book = f.book().mock_all_auths();
    let changed = Address::generate(&f.env);
    for payee in [&f.payee, &changed] {
        assert_eq!(
            book.try_create_payment(&f.payer, &JOB, payee, &PRICE, &f.memo),
            Err(Ok(Error::AlreadyExists))
        );
        f.no_events();
    }
    assert_eq!(f.read(), Some(pending));
    f.balances(FUNDS - PRICE, PRICE, 0);
    let refunded = f.refund();
    assert_eq!(
        book.try_create_payment(&f.payer, &JOB, &changed, &1, &f.memo),
        Err(Ok(Error::AlreadyExists))
    );
    assert_eq!(f.read(), Some(refunded));
    f.balances(FUNDS, 0, 0);
}

#[test]
fn another_payer_can_use_the_same_job_id_without_sharing_funds() {
    let f = Fixture::new();
    let other = Address::generate(&f.env);
    StellarAssetClient::new(&f.env, &f.token)
        .mock_all_auths()
        .mint(&other, &900);
    let book = f.book().mock_all_auths();
    f.deposit();
    let pending = book.create_payment(&other, &JOB, &f.payee, &900, &f.memo);
    let tiny = symbol_short!("tiny");
    book.create_payment(&f.payer, &tiny, &f.payee, &1, &String::from_str(&f.env, ""));
    f.balances(FUNDS - PRICE - 1, PRICE + 901, 0);
    f.release();
    assert_eq!(
        book.try_release(&f.payer, &JOB, &f.hash),
        Err(Ok(Error::NotPending))
    );
    assert_eq!(book.try_refund(&f.payer, &JOB), Err(Ok(Error::NotPending)));
    assert_eq!(book.get_record(&other, &JOB), Some(pending));
    f.balances(FUNDS - PRICE - 1, 901, PRICE);
    book.refund(&other, &JOB);
    assert_eq!(TokenClient::new(&f.env, &f.token).balance(&other), 900);
    f.balances(FUNDS - PRICE - 1, 1, PRICE);
    book.release(&f.payer, &tiny, &f.hash);
    f.balances(FUNDS - PRICE - 1, 0, PRICE + 1);
}

#[test]
fn unknown_job_is_not_a_payment() {
    let f = Fixture::new();
    let book = f.book();
    assert_eq!(f.read(), None);
    assert_eq!(
        book.try_release(&f.payer, &JOB, &f.hash),
        Err(Ok(Error::NotFound))
    );
    assert_eq!(book.try_refund(&f.payer, &JOB), Err(Ok(Error::NotFound)));
    f.no_events();
    f.balances(FUNDS, 0, 0);
}

#[test]
fn rejects_empty_job_and_measures_memo_in_bytes() {
    let f = Fixture::new();
    let book = f.book().mock_all_auths();
    let empty = Symbol::new(&f.env, "");
    assert_eq!(
        book.try_create_payment(&f.payer, &empty, &f.payee, &1, &f.memo),
        Err(Ok(Error::EmptyJobId))
    );
    let long = String::from_bytes(&f.env, &[b'x'; 129]);
    assert_eq!(
        book.try_create_payment(&f.payer, &JOB, &f.payee, &1, &long),
        Err(Ok(Error::MemoTooLong))
    );
    f.no_events();
    let full = String::from_bytes(&f.env, &[b'x'; 128]);
    book.create_payment(&f.payer, &JOB, &f.payee, &1, &full);
    assert_eq!(f.read().unwrap().memo, full);
    f.balances(FUNDS - 1, 1, 0);
}

#[test]
fn self_payments_and_using_the_escrow_as_a_party_are_rejected() {
    let f = Fixture::new();
    let pending = f.deposit();
    for (payer, payee) in [(&f.id, &f.payee), (&f.payer, &f.id), (&f.payer, &f.payer)] {
        assert_eq!(
            f.book().mock_all_auths().try_create_payment(
                payer,
                &symbol_short!("other"),
                payee,
                &PRICE,
                &f.memo
            ),
            Err(Ok(Error::InvalidParties))
        );
        f.no_events();
    }
    assert_eq!(f.read(), Some(pending));
    f.balances(FUNDS - PRICE, PRICE, 0);
}

#[test]
fn failed_deposit_rolls_back_record_and_leaves_job_id_available() {
    let f = Fixture::new();
    let result = f.book().mock_all_auths().try_create_payment(
        &f.payer,
        &JOB,
        &f.payee,
        &(FUNDS + 1),
        &f.memo,
    );
    assert!(result.is_err());
    f.no_events();
    assert_eq!(f.read(), None);
    f.balances(FUNDS, 0, 0);
    assert_eq!(f.deposit().status, Status::Pending);
}

#[test]
fn failed_payout_keeps_escrow_refundable() {
    let f = Fixture::new();
    let pending = f.deposit();
    // Model a revocable credit asset only in this failure case.
    f.issuer.set_flag(IssuerFlags::RevocableFlag);
    let token = StellarAssetClient::new(&f.env, &f.token);
    token.mock_all_auths().set_authorized(&f.payee, &false);
    assert!(!token.authorized(&f.payee));
    assert!(f
        .book()
        .mock_all_auths()
        .try_release(&f.payer, &JOB, &f.hash)
        .is_err());
    f.no_events();
    assert_eq!(f.read(), Some(pending));
    f.balances(FUNDS - PRICE, PRICE, 0);
    assert_eq!(f.refund().status, Status::Refunded);
    f.balances(FUNDS, 0, 0);
}

#[test]
fn writes_extend_both_lifetimes_but_reads_do_not() {
    use soroban_sdk::testutils::storage::{Instance as _, Persistent as _};
    let f = Fixture::new();
    let ttls = || {
        f.env.as_contract(&f.id, || {
            let store = f.env.storage();
            (
                store.instance().get_ttl(),
                store.persistent().get_ttl(&Key::Job(f.payer.clone(), JOB)),
            )
        })
    };
    let p = f.deposit();
    assert_eq!(ttls(), (LIVE_LEDGERS, LIVE_LEDGERS));
    f.env.ledger().set_sequence_number(601);
    assert_eq!(f.read(), Some(p));
    assert_eq!(ttls(), (LIVE_LEDGERS - 500, LIVE_LEDGERS - 500));
    let r = f.release();
    assert_eq!(ttls(), (LIVE_LEDGERS - 500, LIVE_LEDGERS - 500));
    f.env.ledger().set_sequence_number(100_101);
    assert_eq!(f.read(), Some(r));
    assert_eq!(ttls(), (LIVE_LEDGERS - 100_000, LIVE_LEDGERS - 100_000));
}

#[test]
fn separately_deployed_books_keep_assets_and_large_amounts_distinct() {
    let f = Fixture::new();
    let e = &f.env;
    let other = e
        .register_stellar_asset_contract_v2(Address::generate(e))
        .address();
    let id = e.register(ReceiptBook, (&other,));
    let book = ReceiptBookClient::new(e, &id).mock_all_auths();
    let amount = (1i128 << 80) + 1;
    let token = StellarAssetClient::new(e, &other);
    token.mock_all_auths().mint(&f.payer, &amount);
    f.deposit();
    let second = book.create_payment(&f.payer, &JOB, &f.payee, &amount, &f.memo);
    assert_eq!(second.token, other);
    assert_eq!(second.amount, amount);
    assert_eq!(token.balance(&id), amount);
    assert_eq!(token.balance(&f.id), 0);
    f.refund();
    book.release(&f.payer, &JOB, &f.hash);
    assert_eq!(token.balance(&f.payee), amount);
    assert_eq!(token.balance(&id), 0);
    f.balances(FUNDS, 0, 0);
}

// Deliberately short-crediting token, registered only in the test environment.
mod short_credit {
    use soroban_sdk::{contract, contractimpl, Address, Env};

    #[contract]
    pub struct TestToken;

    #[contractimpl]
    impl TestToken {
        pub fn balance(env: &Env, id: Address) -> i128 {
            env.storage().instance().get(&id).unwrap_or(1_000)
        }
        pub fn transfer(env: &Env, from: Address, to: Address, amount: i128) {
            from.require_auth();
            let store = env.storage().instance();
            store.set(&from, &(1_000 - amount));
            store.set(&to, &(1_000 + amount - 1));
        }
    }
}

#[test]
fn short_credit_rolls_back_both_contracts() {
    let f = Fixture::new();
    let token = f.env.register(short_credit::TestToken, ());
    let id = f.env.register(ReceiptBook, (&token,));
    let book = ReceiptBookClient::new(&f.env, &id);
    assert_eq!(
        book.mock_all_auths()
            .try_create_payment(&f.payer, &JOB, &f.payee, &PRICE, &f.memo),
        Err(Ok(Error::TransferMismatch))
    );
    f.no_events();
    assert_eq!(book.get_record(&f.payer, &JOB), None);
    let asset = TokenClient::new(&f.env, &token);
    assert_eq!(asset.balance(&id), 1_000);
    assert_eq!(asset.balance(&f.payer), 1_000);
}

#[test]
fn token_is_public_and_the_instance_is_extended_at_deployment() {
    use soroban_sdk::testutils::storage::Instance as _;
    let f = Fixture::new();
    let ttl = || {
        f.env
            .as_contract(&f.id, || f.env.storage().instance().get_ttl())
    };
    assert_eq!(ttl(), LIVE_LEDGERS);
    f.env.ledger().set_sequence_number(850_101);
    assert_eq!(f.book().set_auths(&[]).token(), f.token);
    assert_eq!(ttl(), LIVE_LEDGERS - 850_000);
    // Renew through the same helper used on every successful write.
    f.env.as_contract(&f.id, || extend_book(&f.env));
    assert_eq!(ttl(), LIVE_LEDGERS);
}

#[test]
fn credit_issuer_redemption_is_not_a_provider_payment() {
    // An issuer has no ordinary balance change when its own asset is redeemed.
    // The receipt must never claim that the payee was credited in this case.
    let f = Fixture::new();
    let issuer = f.issuer.address();
    let book = f.book().mock_all_auths();
    let pending = book.create_payment(&f.payer, &JOB, &issuer, &PRICE, &f.memo);
    assert_eq!(
        book.try_release(&f.payer, &JOB, &f.hash),
        Err(Ok(Error::TransferMismatch))
    );
    f.no_events();
    assert_eq!(f.read(), Some(pending));
    f.balances(FUNDS - PRICE, PRICE, 0);
    f.refund();
    f.balances(FUNDS, 0, 0);
}

#[test]
#[should_panic(expected = "Error(Contract, #10)")]
fn constructor_rejects_an_undeployed_token() {
    let env = Env::default();
    env.register(ReceiptBook, (&Address::generate(&env),));
}
