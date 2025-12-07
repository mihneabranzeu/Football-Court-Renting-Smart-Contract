#![no_std]

use multiversx_sc::imports::*;
use multiversx_sc::derive_imports::*;

/// Represents a football field reservation slot
#[type_abi]
#[derive(TopEncode, TopDecode, NestedEncode, NestedDecode, ManagedVecItem)]
pub struct Slot<M: ManagedTypeApi> {
    pub start: u64,                  // Unix timestamp - when the game starts
    pub end: u64,                    // Unix timestamp - when the game ends
    pub payer: ManagedAddress<M>,    // Address of the user who created the slot
    pub amount: BigUint<M>,          // Total accumulated deposits from all participants
    pub confirmed: bool,             // Whether the field manager has confirmed this slot
}

/// Football field rental management contract
#[multiversx_sc::contract]
pub trait Football {

    // ==================== INIT & UPGRADE ====================

    #[init]
    fn init(&self, deposit_amount: BigUint) {
        // Store the fixed deposit amount that each participant must pay
        self.deposit_amount().set(&deposit_amount);
    }

    #[upgrade]
    fn upgrade(&self) {}

    // ==================== STORAGE ====================

    /// The address that will receive payment for the field rental
    #[storage_mapper("footballFieldManager")]
    fn football_field_manager(&self) -> SingleValueMapper<ManagedAddress>;

    /// The total cost to rent the football field
    #[storage_mapper("footballCourtCost")]
    fn football_court_cost(&self) -> SingleValueMapper<BigUint>;

    /// Set of addresses that have joined the current slot
    #[storage_mapper("participants")]
    fn participants(&self) -> UnorderedSetMapper<ManagedAddress>;

    /// The currently reserved slot (empty if no active reservation)
    #[storage_mapper("reservedSlot")]
    fn reserved_slot(&self) -> SingleValueMapper<Slot<Self::Api>>;

    /// Fixed deposit amount each participant must pay to join
    #[storage_mapper("depositAmount")]
    fn deposit_amount(&self) -> SingleValueMapper<BigUint>;

    // ==================== EVENTS ====================

    #[event("slotCreated")]
    fn slot_created_event(
        &self,
        #[indexed] creator: &ManagedAddress,
        #[indexed] start: u64,
        #[indexed] end: u64,
        deposit: &BigUint,
    );

    #[event("participantJoined")]
    fn participant_joined_event(
        &self,
        #[indexed] participant: &ManagedAddress,
        #[indexed] total_participants: usize,
        total_amount: &BigUint,
    );

    #[event("slotCancelled")]
    fn slot_cancelled_event(
        &self,
        #[indexed] cancelled_by: &ManagedAddress,
        #[indexed] participants_refunded: usize,
        total_refunded: &BigUint,
    );

    #[event("slotConfirmed")]
    fn slot_confirmed_event(
        &self,
        #[indexed] confirmed_by: &ManagedAddress,
    );

    #[event("courtPaid")]
    fn court_paid_event(
        &self,
        #[indexed] manager: &ManagedAddress,
        amount: &BigUint,
    );

    #[event("managerSet")]
    fn manager_set_event(
        &self,
        #[indexed] new_manager: &ManagedAddress,
    );

    #[event("courtCostSet")]
    fn court_cost_set_event(
        &self,
        new_cost: &BigUint,
    );

    // ==================== ENDPOINTS ====================

    /// Creates a new football slot reservation.
    /// The caller must send exactly the deposit amount as payment.
    #[endpoint(createFootballSlot)]
    #[payable("EGLD")]
    fn create_football_slot(&self, start: u64, end: u64) {
        // Get payment and caller info
        let payment = self.call_value().egld().clone_value();
        let caller = self.blockchain().get_caller();
        let required_deposit = self.deposit_amount().get();

        // Validation checks
        require!(payment == required_deposit, "Your deposit doesn't match the required amount!");
        require!(self.reserved_slot().is_empty(), "A slot already exists, you can't create another one!");
        require!(start < end, "Start time of the slot can't be greater than the end time!");

        // Create the new slot
        let slot = Slot {
            start,
            end,
            payer: caller.clone(),
            amount: payment.clone(),
            confirmed: false,
        };

        // Store the slot and add creator as first participant
        self.reserved_slot().set(&slot);
        self.participants().insert(caller.clone());

        self.slot_created_event(&caller, start, end, &payment);
    }

    /// Registers a new player for an already existing slot
    /// The caller must send exactly the deposit amount as payment.
    #[endpoint(participateToFootballSlot)]
    #[payable("EGLD")]
    fn participate_to_football_slot(&self) {
        // Get payment and caller info
        let payment = self.call_value().egld().clone_value();
        let caller = self.blockchain().get_caller();
        let required_deposit = self.deposit_amount().get();

        // Validation checks
        require!(payment == required_deposit, "Your deposit doesn't match the required amount!");
        require!(!self.reserved_slot().is_empty(), "There is no slot to register for!");
        require!(!self.participants().contains(&caller), "You have already registered for this slot!");

        // Add new member into participants list
        self.participants().insert(caller.clone());

        // Update the slot's accumulated amount
        let mut slot = self.reserved_slot().get();
        slot.amount += &payment;
        self.reserved_slot().set(&slot);

        self.participant_joined_event(&caller, self.participants().len(), &slot.amount);
    }

    /// Cancels the current slot and refunds all participants.
    /// Only the slot creator (payer) can cancel, and only if not yet confirmed.
    #[endpoint(cancelFootballSlot)]
    fn cancel_football_slot(&self) {
        let caller = self.blockchain().get_caller();
        let slot = self.reserved_slot().get();
        let deposit = self.deposit_amount().get();

        // Validation checks
        require!(!self.reserved_slot().is_empty(), "There is no slot to cancel!");
        require!(slot.payer == caller, "Only the slot creator can cancel!");
        require!(!slot.confirmed, "Cannot cancel a confirmed slot!");

        // Count participants for event
        let participant_count = self.participants().len();
        let total_refunded = &deposit * participant_count as u64;

        // Refund all participants
        for participant in self.participants().iter() {
            self.send().direct_egld(&participant, &deposit);
        }

        // Clear storage
        self.reserved_slot().clear();
        self.participants().clear();

        // Emit event
        self.slot_cancelled_event(&caller, participant_count, &total_refunded);
    }

    // ==================== ADMIN ENDPOINTS ====================

    /// Sets the football field manager address.
    /// Only the contract owner can call this.
    #[only_owner]
    #[endpoint(setFootballFieldManager)]
    fn set_football_field_manager(&self, manager: ManagedAddress) {
        self.football_field_manager().set(&manager);
        self.manager_set_event(&manager);
    }

    /// Sets the cost to rent the football court.
    /// Only the contract owner can call this.
    #[only_owner]
    #[endpoint(setFootballCourtCost)]
    fn set_football_court_cost(&self, cost: BigUint) {
        self.football_court_cost().set(&cost);
        self.court_cost_set_event(&cost);
    }

    /// Confirms the current slot.
    /// Only the manager (or owner) can confirm.
    /// Once confirmed, the slot cannot be cancelled.
    #[endpoint(confirmSlot)]
    fn confirm_slot(&self) {
        let caller = self.blockchain().get_caller();

        // Validation checks
        require!(!self.reserved_slot().is_empty(), "There is no active slot to confirm!");
        require!(!self.reserved_slot().get().confirmed, "The slot was already confirmed!");
        require!(
            caller == self.football_field_manager().get() || caller == self.blockchain().get_owner_address(),
            "Only the owner and the manager can confirm slots!"
        );

        // Mark slot as confirmed
        let mut slot = self.reserved_slot().get();
        slot.confirmed = true;
        self.reserved_slot().set(&slot);

        self.slot_confirmed_event(&caller);
    }

    /// Pays the court cost to the field manager and refunds excess to participants.
    /// Can be called by anyone once the slot is confirmed.
    #[endpoint(payCourt)]
    fn pay_court(&self) {
        let manager = self.football_field_manager().get();
        let court_cost = self.football_court_cost().get();
        let slot = self.reserved_slot().get();
        let participant_count = self.participants().len();

        // Validation checks
        require!(!self.football_field_manager().is_empty(), "Manager not set!");
        require!(!self.football_court_cost().is_empty(), "Court cost not set!");
        require!(!self.reserved_slot().is_empty(), "No active slot!");
        require!(slot.confirmed, "Slot must be confirmed before payment!");
        require!(slot.amount >= court_cost, "Not enough funds collected!");

        // Pay the court cost to the manager
        self.send().direct_egld(&manager, &court_cost);

        // Calculate and distribute excess to participants
        let excess = &slot.amount - &court_cost;
        if excess > 0 && participant_count > 0 {
            let refund_per_person = &excess / participant_count as u64;
            for participant in self.participants().iter() {
                self.send().direct_egld(&participant, &refund_per_person);
            }
        }

        // Clear storage
        self.reserved_slot().clear();
        self.participants().clear();

        // Emit event
        self.court_paid_event(&manager, &court_cost);
    }

    // ==================== VIEW FUNCTIONS ====================

    /// Returns the current slot data.
    /// Returns None if no slot exists.
    #[view(getSlotStatus)]
    fn get_slot_status(&self) -> OptionalValue<Slot<Self::Api>> {
        if self.reserved_slot().is_empty() {
            OptionalValue::None
        } else {
            OptionalValue::Some(self.reserved_slot().get())
        }
    }

    /// Returns the list of participants for the current slot.
    #[view(getParticipants)]
    fn get_participants(&self) -> ManagedVec<ManagedAddress> {
        let mut participants = ManagedVec::new();
        for participant in self.participants().iter() {
            participants.push(participant);
        }
        participants
    }

    /// Returns the number of participants.
    #[view(getParticipantCount)]
    fn get_participant_count(&self) -> usize {
        self.participants().len()
    }

    /// Returns the deposit amount required to join.
    #[view(getDepositAmount)]
    fn get_deposit_amount(&self) -> BigUint {
        self.deposit_amount().get()
    }

    /// Returns the court cost.
    #[view(getCourtCost)]
    fn get_court_cost(&self) -> OptionalValue<BigUint> {
        if self.football_court_cost().is_empty() {
            OptionalValue::None
        } else {
            OptionalValue::Some(self.football_court_cost().get())
        }
    }

    /// Returns the field manager address.
    #[view(getFieldManager)]
    fn get_field_manager(&self) -> OptionalValue<ManagedAddress> {
        if self.football_field_manager().is_empty() {
            OptionalValue::None
        } else {
            OptionalValue::Some(self.football_field_manager().get())
        }
    }
}
