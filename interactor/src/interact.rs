#![allow(non_snake_case)]

pub mod config;
mod football_proxy;
use football_proxy as proxy;

use config::Config;
use multiversx_sc_snippets::imports::*;
use serde::{Deserialize, Serialize};
use std::{
    io::{Read, Write},
    path::Path,
};

const STATE_FILE: &str = "state.toml";

pub async fn football_cli() {
    env_logger::init();

    let mut args = std::env::args();
    let _ = args.next();
    let cmd = args.next().expect("at least one argument required");
    let config = Config::new();
    let mut interact = ContractInteract::new(config).await;
    match cmd.as_str() {
        "deploy" => interact.deploy().await,
        "upgrade" => interact.upgrade().await,
        "createFootballSlot" => interact.create_football_slot().await,
        "participateToFootballSlot" => interact.participate_to_football_slot().await,
        "cancelFootballSlot" => interact.cancel_football_slot().await,
        "setFootballFieldManager" => interact.set_football_field_manager().await,
        "setFootballCourtCost" => interact.set_football_court_cost().await,
        "confirmSlot" => interact.confirm_slot().await,
        "payCourt" => interact.pay_court().await,
        "getSlotStatus" => { let _ = interact.get_slot_status().await; },
        "getParticipants" => { let _ = interact.get_participants().await; },
        "getParticipantCount" => { let _ = interact.get_participant_count().await; },
        "getDepositAmount" => { let _ = interact.get_deposit_amount().await; },
        "getCourtCost" => { let _ = interact.get_court_cost().await; },
        "getFieldManager" => { let _ = interact.get_field_manager().await; },
        _ => panic!("unknown command: {}", &cmd),
    }
}

#[derive(Debug, Default, Serialize, Deserialize)]
pub struct State {
    contract_address: Option<Bech32Address>
}

impl State {
        // Deserializes state from file
        pub fn load_state() -> Self {
            if Path::new(STATE_FILE).exists() {
                let mut file = std::fs::File::open(STATE_FILE).unwrap();
                let mut content = String::new();
                file.read_to_string(&mut content).unwrap();
                toml::from_str(&content).unwrap()
            } else {
                Self::default()
            }
        }
    
        /// Sets the contract address
        pub fn set_address(&mut self, address: Bech32Address) {
            self.contract_address = Some(address);
        }
    
        /// Returns the contract address
        pub fn current_address(&self) -> &Bech32Address {
            self.contract_address
                .as_ref()
                .expect("no known contract, deploy first")
        }
    }
    
    impl Drop for State {
        // Serializes state to file
        fn drop(&mut self) {
            let mut file = std::fs::File::create(STATE_FILE).unwrap();
            file.write_all(toml::to_string(self).unwrap().as_bytes())
                .unwrap();
        }
    }

pub struct ContractInteract {
    interactor: Interactor,
    wallet_address: Address,
    contract_code: BytesValue,
    state: State,
    // Additional wallets for multi-user testing
    bob_address: Option<Address>,
    carol_address: Option<Address>,
}

impl ContractInteract {
    pub async fn new(config: Config) -> Self {
        let mut interactor = Interactor::new(config.gateway_uri())
            .await
            .use_chain_simulator(config.use_chain_simulator());

        interactor.set_current_dir_from_workspace("football");
        let wallet_address = interactor.register_wallet(test_wallets::alice()).await;

        // Useful in the chain simulator setting
        // generate blocks until ESDTSystemSCAddress is enabled
        interactor.generate_blocks_until_all_activations().await;
        
        let contract_code = BytesValue::interpret_from(
            "mxsc:../output/football.mxsc.json",
            &InterpreterContext::default(),
        );

        ContractInteract {
            interactor,
            wallet_address,
            contract_code,
            state: State::load_state(),
            bob_address: None,
            carol_address: None,
        }
    }

    /// Registers additional test wallets (bob, carol) for multi-user testing
    pub async fn register_additional_wallets(&mut self) {
        self.bob_address = Some(self.interactor.register_wallet(test_wallets::bob()).await);
        self.carol_address = Some(self.interactor.register_wallet(test_wallets::carol()).await);
    }

    pub fn get_bob_address(&self) -> &Address {
        self.bob_address.as_ref().expect("Bob not registered. Call register_additional_wallets first.")
    }

    pub fn get_carol_address(&self) -> &Address {
        self.carol_address.as_ref().expect("Carol not registered. Call register_additional_wallets first.")
    }

    pub fn get_alice_address(&self) -> &Address {
        &self.wallet_address
    }

    pub async fn deploy(&mut self) {
        // Default deposit: 0.1 EGLD = 100000000000000000 (10^17)
        self.deploy_with_deposit(100_000_000_000_000_000u128).await;
    }

    pub async fn deploy_with_deposit(&mut self, deposit_amount: u128) {
        let deposit = BigUint::<StaticApi>::from(deposit_amount);

        let new_address = self
            .interactor
            .tx()
            .from(&self.wallet_address)
            .gas(30_000_000u64)
            .typed(proxy::FootballProxy)
            .init(deposit)
            .code(&self.contract_code)
            .returns(ReturnsNewAddress)
            .run()
            .await;
        let new_address_bech32 = new_address.to_bech32_default();
        println!("new address: {new_address_bech32}");
        self.state.set_address(new_address_bech32);
    }

    pub async fn upgrade(&mut self) {
        let response = self
            .interactor
            .tx()
            .to(self.state.current_address())
            .from(&self.wallet_address)
            .gas(30_000_000u64)
            .typed(proxy::FootballProxy)
            .upgrade()
            .code(&self.contract_code)
            .code_metadata(CodeMetadata::UPGRADEABLE)
            .returns(ReturnsResultUnmanaged)
            .run()
            .await;

        println!("Result: {response:?}");
    }

    pub async fn create_football_slot(&mut self) {
        // Default: slot from now to 2 hours later, with 0.1 EGLD deposit
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap()
            .as_secs();
        self.create_football_slot_with_params(now + 3600, now + 7200, 100_000_000_000_000_000u128).await;
    }

    pub async fn create_football_slot_with_params(&mut self, start: u64, end: u64, egld_amount: u128) {
        let payment = BigUint::<StaticApi>::from(egld_amount);

        let response = self
            .interactor
            .tx()
            .from(&self.wallet_address)
            .to(self.state.current_address())
            .gas(30_000_000u64)
            .typed(proxy::FootballProxy)
            .create_football_slot(start, end)
            .egld(payment)
            .returns(ReturnsResultUnmanaged)
            .run()
            .await;

        println!("Result: {response:?}");
    }

    /// Create slot expecting error (for edge case tests)
    pub async fn create_football_slot_expect_error(&mut self, start: u64, end: u64, egld_amount: u128) {
        let payment = BigUint::<StaticApi>::from(egld_amount);

        self.interactor
            .tx()
            .from(&self.wallet_address)
            .to(self.state.current_address())
            .gas(30_000_000u64)
            .typed(proxy::FootballProxy)
            .create_football_slot(start, end)
            .egld(payment)
            .returns(ExpectError(4, "A slot already exists, you can't create another one!"))
            .run()
            .await;

        println!("Create slot failed as expected");
    }

    pub async fn participate_to_football_slot(&mut self) {
        // Default: 0.1 EGLD deposit
        self.participate_with_payment(100_000_000_000_000_000u128).await;
    }

    pub async fn participate_with_payment(&mut self, egld_amount: u128) {
        self.participate_as(&self.wallet_address.clone(), egld_amount).await;
    }

    /// Participate as a specific user (for multi-user testing)
    pub async fn participate_as(&mut self, user: &Address, egld_amount: u128) {
        let payment = BigUint::<StaticApi>::from(egld_amount);

        let response = self
            .interactor
            .tx()
            .from(user)
            .to(self.state.current_address())
            .gas(30_000_000u64)
            .typed(proxy::FootballProxy)
            .participate_to_football_slot()
            .egld(payment)
            .returns(ReturnsResultUnmanaged)
            .run()
            .await;

        println!("Result: {response:?}");
    }

    /// Participate expecting error (for edge case tests)
    pub async fn participate_expect_error(&mut self, egld_amount: u128) {
        let payment = BigUint::<StaticApi>::from(egld_amount);

        self.interactor
            .tx()
            .from(&self.wallet_address)
            .to(self.state.current_address())
            .gas(30_000_000u64)
            .typed(proxy::FootballProxy)
            .participate_to_football_slot()
            .egld(payment)
            .returns(ExpectError(4, "You have already registered for this slot!"))
            .run()
            .await;

        println!("Participate failed as expected");
    }

    pub async fn cancel_football_slot(&mut self) {
        self.cancel_as(&self.wallet_address.clone()).await;
    }

    /// Cancel as a specific user (for testing authorization)
    pub async fn cancel_as(&mut self, user: &Address) {
        let response = self
            .interactor
            .tx()
            .from(user)
            .to(self.state.current_address())
            .gas(30_000_000u64)
            .typed(proxy::FootballProxy)
            .cancel_football_slot()
            .returns(ReturnsResultUnmanaged)
            .run()
            .await;

        println!("Result: {response:?}");
    }

    /// Cancel as specific user expecting error - non-creator trying to cancel
    pub async fn cancel_as_expect_error(&mut self, user: &Address) {
        self.interactor
            .tx()
            .from(user)
            .to(self.state.current_address())
            .gas(30_000_000u64)
            .typed(proxy::FootballProxy)
            .cancel_football_slot()
            .returns(ExpectError(4, "Only the slot creator can cancel!"))
            .run()
            .await;

        println!("Cancel failed as expected (non-creator)");
    }

    /// Cancel (as owner) expecting error - slot is confirmed
    pub async fn cancel_expect_error(&mut self) {
        self.interactor
            .tx()
            .from(&self.wallet_address)
            .to(self.state.current_address())
            .gas(30_000_000u64)
            .typed(proxy::FootballProxy)
            .cancel_football_slot()
            .returns(ExpectError(4, "Cannot cancel a confirmed slot!"))
            .run()
            .await;

        println!("Cancel failed as expected (slot confirmed)");
    }

    pub async fn set_football_field_manager(&mut self) {
        // Default: set self (wallet_address) as manager
        self.set_manager_address(&self.wallet_address.clone()).await;
    }

    pub async fn set_manager_address(&mut self, manager: &Address) {
        let manager_addr = ManagedAddress::<StaticApi>::from_address(manager);

        let response = self
            .interactor
            .tx()
            .from(&self.wallet_address)
            .to(self.state.current_address())
            .gas(30_000_000u64)
            .typed(proxy::FootballProxy)
            .set_football_field_manager(manager_addr)
            .returns(ReturnsResultUnmanaged)
            .run()
            .await;

        println!("Result: {response:?}");
    }

    pub async fn set_football_court_cost(&mut self) {
        // Default: 0.5 EGLD court cost
        self.set_court_cost_amount(500_000_000_000_000_000u128).await;
    }

    pub async fn set_court_cost_amount(&mut self, cost: u128) {
        let cost_amount = BigUint::<StaticApi>::from(cost);

        let response = self
            .interactor
            .tx()
            .from(&self.wallet_address)
            .to(self.state.current_address())
            .gas(30_000_000u64)
            .typed(proxy::FootballProxy)
            .set_football_court_cost(cost_amount)
            .returns(ReturnsResultUnmanaged)
            .run()
            .await;

        println!("Result: {response:?}");
    }

    pub async fn confirm_slot(&mut self) {
        self.confirm_as(&self.wallet_address.clone()).await;
    }

    /// Confirm as a specific user (for testing authorization)
    pub async fn confirm_as(&mut self, user: &Address) {
        let response = self
            .interactor
            .tx()
            .from(user)
            .to(self.state.current_address())
            .gas(30_000_000u64)
            .typed(proxy::FootballProxy)
            .confirm_slot()
            .returns(ReturnsResultUnmanaged)
            .run()
            .await;

        println!("Result: {response:?}");
    }

    pub async fn pay_court(&mut self) {
        let response = self
            .interactor
            .tx()
            .from(&self.wallet_address)
            .to(self.state.current_address())
            .gas(30_000_000u64)
            .typed(proxy::FootballProxy)
            .pay_court()
            .returns(ReturnsResultUnmanaged)
            .run()
            .await;

        println!("Result: {response:?}");
    }

    /// Pay court expecting error (for edge case tests) - slot not confirmed
    pub async fn pay_court_expect_error(&mut self) {
        self.interactor
            .tx()
            .from(&self.wallet_address)
            .to(self.state.current_address())
            .gas(30_000_000u64)
            .typed(proxy::FootballProxy)
            .pay_court()
            .returns(ExpectError(4, "Slot must be confirmed before payment!"))
            .run()
            .await;

        println!("Pay court failed as expected (not confirmed)");
    }

    pub async fn get_slot_status(&mut self) -> OptionalValue<proxy::Slot<StaticApi>> {
        let result_value = self
            .interactor
            .query()
            .to(self.state.current_address())
            .typed(proxy::FootballProxy)
            .get_slot_status()
            .returns(ReturnsResultUnmanaged)
            .run()
            .await;

        println!("Result: {result_value:?}");
        result_value
    }

    pub async fn get_participants(&mut self) -> Vec<Address> {
        let result_value = self
            .interactor
            .query()
            .to(self.state.current_address())
            .typed(proxy::FootballProxy)
            .get_participants()
            .returns(ReturnsResultUnmanaged)
            .run()
            .await;

        println!("Result: {result_value:?}");
        result_value
    }

    pub async fn get_participant_count(&mut self) -> usize {
        let result_value = self
            .interactor
            .query()
            .to(self.state.current_address())
            .typed(proxy::FootballProxy)
            .get_participant_count()
            .returns(ReturnsResultUnmanaged)
            .run()
            .await;

        println!("Result: {result_value:?}");
        result_value
    }

    pub async fn get_deposit_amount(&mut self) -> num_bigint::BigUint {
        let result_value = self
            .interactor
            .query()
            .to(self.state.current_address())
            .typed(proxy::FootballProxy)
            .get_deposit_amount()
            .returns(ReturnsResultUnmanaged)
            .run()
            .await;

        println!("Result: {result_value:?}");
        result_value
    }

    pub async fn get_court_cost(&mut self) -> OptionalValue<num_bigint::BigUint> {
        let result_value = self
            .interactor
            .query()
            .to(self.state.current_address())
            .typed(proxy::FootballProxy)
            .get_court_cost()
            .returns(ReturnsResultUnmanaged)
            .run()
            .await;

        println!("Result: {result_value:?}");
        result_value
    }

    pub async fn get_field_manager(&mut self) -> OptionalValue<Address> {
        let result_value = self
            .interactor
            .query()
            .to(self.state.current_address())
            .typed(proxy::FootballProxy)
            .get_field_manager()
            .returns(ReturnsResultUnmanaged)
            .run()
            .await;

        println!("Result: {result_value:?}");
        result_value
    }

}
