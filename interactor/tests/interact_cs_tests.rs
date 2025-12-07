use multiversx_sc_snippets::imports::*;
use rust_interact::{config::Config, ContractInteract};
use num_bigint::BigUint as RustBigUint;

/// Test 1: Happy Path - Full flow from deploy to payment
/// 1. Deploy contract with 0.1 EGLD deposit requirement
/// 2. Owner sets manager address
/// 3. Owner sets court cost (0.5 EGLD)
/// 4. User creates slot (pays 0.1 EGLD)
/// 5. Manager confirms slot
/// 6. Pay court (manager receives payment)
#[tokio::test]
#[cfg_attr(not(feature = "chain-simulator-tests"), ignore)]
async fn test_happy_path_full_flow() {
    let mut interactor = ContractInteract::new(Config::chain_simulator_config()).await;

    // 1. Deploy with 0.1 EGLD deposit requirement
    println!("=== Step 1: Deploy contract ===");
    interactor.deploy().await;

    // Verify deposit amount was set correctly (0.1 EGLD = 10^17)
    let deposit = interactor.get_deposit_amount().await;
    assert_eq!(deposit, RustBigUint::from(100_000_000_000_000_000u128), "Deposit should be 0.1 EGLD");

    // 2. Set manager (owner sets themselves as manager)
    println!("=== Step 2: Set field manager ===");
    interactor.set_football_field_manager().await;

    // Verify manager was set
    let manager = interactor.get_field_manager().await;
    assert!(manager.is_some(), "Manager should be set after setFootballFieldManager");

    // 3. Set court cost to 0.05 EGLD (less than deposit so we have excess)
    println!("=== Step 3: Set court cost ===");
    interactor.set_court_cost_amount(50_000_000_000_000_000u128).await;

    // Verify court cost was set
    let cost = interactor.get_court_cost().await;
    assert!(cost.is_some(), "Court cost should be set");
    assert_eq!(cost.into_option().unwrap(), RustBigUint::from(50_000_000_000_000_000u128), "Court cost should be 0.05 EGLD");

    // 4. Create slot with valid timestamps and deposit
    println!("=== Step 4: Create football slot ===");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    interactor.create_football_slot_with_params(
        now + 3600,     // start: 1 hour from now
        now + 7200,     // end: 2 hours from now
        100_000_000_000_000_000u128  // 0.1 EGLD deposit
    ).await;

    // Verify slot was created
    let slot = interactor.get_slot_status().await;
    assert!(slot.is_some(), "Slot should exist after creation");
    let slot_data = slot.into_option().unwrap();
    assert!(!slot_data.confirmed, "Slot should not be confirmed yet");

    // Verify participant count
    let count = interactor.get_participant_count().await;
    assert_eq!(count, 1, "Should have 1 participant (the creator)");

    // 5. Confirm slot (as manager/owner)
    println!("=== Step 5: Confirm slot ===");
    interactor.confirm_slot().await;

    // Verify slot is confirmed
    let slot_confirmed = interactor.get_slot_status().await;
    assert!(slot_confirmed.is_some(), "Slot should still exist after confirmation");
    assert!(slot_confirmed.into_option().unwrap().confirmed, "Slot should be confirmed");

    // 6. Pay court
    println!("=== Step 6: Pay court ===");
    interactor.pay_court().await;

    // Verify slot is cleared after payment
    let slot_after = interactor.get_slot_status().await;
    assert!(slot_after.is_none(), "Slot should be cleared after payCourt");

    // Verify participants cleared
    let count_after = interactor.get_participant_count().await;
    assert_eq!(count_after, 0, "Participants should be cleared after payCourt");

    println!("=== Happy path test completed successfully! ===");
}

/// Test 2: Cancellation Flow
/// 1. Deploy contract
/// 2. Create slot
/// 3. Cancel slot (should refund)
#[tokio::test]
#[cfg_attr(not(feature = "chain-simulator-tests"), ignore)]
async fn test_cancellation_flow() {
    let mut interactor = ContractInteract::new(Config::chain_simulator_config()).await;

    // 1. Deploy
    println!("=== Step 1: Deploy contract ===");
    interactor.deploy().await;

    // 2. Create slot
    println!("=== Step 2: Create football slot ===");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    interactor.create_football_slot_with_params(
        now + 3600,
        now + 7200,
        100_000_000_000_000_000u128
    ).await;

    // Verify slot exists
    let slot = interactor.get_slot_status().await;
    assert!(slot.is_some(), "Slot should exist after creation");
    assert!(!slot.into_option().unwrap().confirmed, "Slot should not be confirmed");

    // Verify participant count
    let count = interactor.get_participant_count().await;
    assert_eq!(count, 1, "Should have 1 participant");

    // 3. Cancel slot
    println!("=== Step 3: Cancel slot ===");
    interactor.cancel_football_slot().await;

    // Verify slot is cleared after cancellation
    let slot_after = interactor.get_slot_status().await;
    assert!(slot_after.is_none(), "Slot should be None after cancellation");

    // Verify participants cleared
    let count_after = interactor.get_participant_count().await;
    assert_eq!(count_after, 0, "Participants should be cleared after cancellation");

    println!("=== Cancellation flow test completed successfully! ===");
}

/// Test 3: View functions
/// Tests all view functions return expected values
#[tokio::test]
#[cfg_attr(not(feature = "chain-simulator-tests"), ignore)]
async fn test_view_functions() {
    let mut interactor = ContractInteract::new(Config::chain_simulator_config()).await;

    // Deploy
    println!("=== Deploy contract ===");
    interactor.deploy().await;

    // Test deposit amount view - should be 0.1 EGLD (10^17)
    println!("=== Get deposit amount ===");
    let deposit = interactor.get_deposit_amount().await;
    assert_eq!(deposit, RustBigUint::from(100_000_000_000_000_000u128), "Deposit should be 0.1 EGLD");

    // Test court cost (should be None initially)
    println!("=== Get court cost (should be None) ===");
    let cost = interactor.get_court_cost().await;
    assert!(cost.is_none(), "Court cost should be None initially");

    // Test field manager (should be None initially)
    println!("=== Get field manager (should be None) ===");
    let manager = interactor.get_field_manager().await;
    assert!(manager.is_none(), "Manager should be None initially");

    // Test slot status (should be None initially)
    println!("=== Get slot status (should be None) ===");
    let slot = interactor.get_slot_status().await;
    assert!(slot.is_none(), "Slot should be None initially");

    // Test participant count (should be 0)
    let count = interactor.get_participant_count().await;
    assert_eq!(count, 0, "Participant count should be 0 initially");

    // Set manager and cost
    interactor.set_football_field_manager().await;
    interactor.set_football_court_cost().await;

    // Test court cost (should have value now - 0.5 EGLD)
    println!("=== Get court cost (should have value) ===");
    let cost = interactor.get_court_cost().await;
    assert!(cost.is_some(), "Court cost should be set");
    assert_eq!(cost.into_option().unwrap(), RustBigUint::from(500_000_000_000_000_000u128), "Court cost should be 0.5 EGLD");

    // Test field manager (should have value now)
    println!("=== Get field manager (should have value) ===");
    let manager = interactor.get_field_manager().await;
    assert!(manager.is_some(), "Manager should be set");

    // Create slot
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    interactor.create_football_slot_with_params(
        now + 3600,
        now + 7200,
        100_000_000_000_000_000u128
    ).await;

    // Test slot status (should have value now)
    println!("=== Get slot status (should have value) ===");
    let slot = interactor.get_slot_status().await;
    assert!(slot.is_some(), "Slot should exist after creation");
    let slot_data = slot.into_option().unwrap();
    assert_eq!(slot_data.start, now + 3600, "Start time should match");
    assert_eq!(slot_data.end, now + 7200, "End time should match");
    assert!(!slot_data.confirmed, "Slot should not be confirmed");

    // Test participants
    println!("=== Get participants ===");
    let participants = interactor.get_participants().await;
    assert_eq!(participants.len(), 1, "Should have 1 participant");

    // Test participant count
    println!("=== Get participant count ===");
    let count = interactor.get_participant_count().await;
    assert_eq!(count, 1, "Participant count should be 1");

    println!("=== View functions test completed successfully! ===");
}

/// Simple deploy test
#[tokio::test]
#[cfg_attr(not(feature = "chain-simulator-tests"), ignore)]
async fn deploy_test_football_cs() {
    let mut interactor = ContractInteract::new(Config::chain_simulator_config()).await;
    interactor.deploy().await;

    // Verify deploy was successful by checking deposit amount
    let deposit = interactor.get_deposit_amount().await;
    assert_eq!(deposit, RustBigUint::from(100_000_000_000_000_000u128), "Contract should be deployed with 0.1 EGLD deposit");
}

/// Test 4: Multi-user participation
/// Multiple users join the same slot
#[tokio::test]
#[cfg_attr(not(feature = "chain-simulator-tests"), ignore)]
async fn test_multi_user_participation() {
    let mut interactor = ContractInteract::new(Config::chain_simulator_config()).await;

    // Register additional wallets for multi-user testing
    interactor.register_additional_wallets().await;

    // Deploy contract
    println!("=== Deploy contract ===");
    interactor.deploy().await;

    // Setup: set manager and court cost
    interactor.set_football_field_manager().await;
    interactor.set_court_cost_amount(200_000_000_000_000_000u128).await; // 0.2 EGLD court cost

    // Alice creates slot
    println!("=== Alice creates slot ===");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    interactor.create_football_slot_with_params(
        now + 3600,
        now + 7200,
        100_000_000_000_000_000u128  // 0.1 EGLD
    ).await;

    // Verify 1 participant (Alice)
    let count = interactor.get_participant_count().await;
    assert_eq!(count, 1, "Should have 1 participant (Alice)");

    // Bob joins
    println!("=== Bob joins the slot ===");
    let bob = interactor.get_bob_address().clone();
    interactor.participate_as(&bob, 100_000_000_000_000_000u128).await;

    // Verify 2 participants
    let count = interactor.get_participant_count().await;
    assert_eq!(count, 2, "Should have 2 participants (Alice, Bob)");

    // Carol joins
    println!("=== Carol joins the slot ===");
    let carol = interactor.get_carol_address().clone();
    interactor.participate_as(&carol, 100_000_000_000_000_000u128).await;

    // Verify 3 participants
    let count = interactor.get_participant_count().await;
    assert_eq!(count, 3, "Should have 3 participants (Alice, Bob, Carol)");

    // Check slot amount accumulated (0.3 EGLD total)
    let slot = interactor.get_slot_status().await;
    assert!(slot.is_some(), "Slot should exist");
    // Note: Slot amount should be 3 * 0.1 EGLD = 0.3 EGLD

    // Verify participants list
    let participants = interactor.get_participants().await;
    assert_eq!(participants.len(), 3, "Should have 3 participants in list");

    // Manager confirms
    println!("=== Manager confirms slot ===");
    interactor.confirm_slot().await;

    // Pay court - excess should be split among 3 participants
    // Total: 0.3 EGLD, Court cost: 0.2 EGLD, Excess: 0.1 EGLD (split 3 ways)
    println!("=== Pay court ===");
    interactor.pay_court().await;

    // Verify slot cleared
    let slot_after = interactor.get_slot_status().await;
    assert!(slot_after.is_none(), "Slot should be cleared after payment");

    let count_after = interactor.get_participant_count().await;
    assert_eq!(count_after, 0, "Participants should be cleared");

    println!("=== Multi-user participation test completed successfully! ===");
}

/// Test 5: Edge case - Cannot create slot when one already exists
#[tokio::test]
#[cfg_attr(not(feature = "chain-simulator-tests"), ignore)]
async fn test_cannot_create_slot_when_exists() {
    let mut interactor = ContractInteract::new(Config::chain_simulator_config()).await;

    println!("=== Deploy contract ===");
    interactor.deploy().await;

    // Create first slot
    println!("=== Create first slot ===");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    interactor.create_football_slot_with_params(
        now + 3600,
        now + 7200,
        100_000_000_000_000_000u128
    ).await;

    // Verify slot exists
    let slot = interactor.get_slot_status().await;
    assert!(slot.is_some(), "First slot should exist");

    // Try to create second slot (should fail - state won't change)
    println!("=== Attempt to create second slot (should fail) ===");
    interactor.create_football_slot_expect_error(
        now + 10800,  // Different time
        now + 14400,
        100_000_000_000_000_000u128
    ).await;

    // Verify original slot still exists with original times
    let slot_after = interactor.get_slot_status().await;
    assert!(slot_after.is_some(), "Original slot should still exist");
    let slot_data = slot_after.into_option().unwrap();
    assert_eq!(slot_data.start, now + 3600, "Start time should be unchanged (first slot)");
    assert_eq!(slot_data.end, now + 7200, "End time should be unchanged (first slot)");

    // Participant count should still be 1
    let count = interactor.get_participant_count().await;
    assert_eq!(count, 1, "Should still have only 1 participant");

    println!("=== Edge case test completed: cannot create slot when exists ===");
}

/// Test 6: Edge case - Cannot join same slot twice
#[tokio::test]
#[cfg_attr(not(feature = "chain-simulator-tests"), ignore)]
async fn test_cannot_join_twice() {
    let mut interactor = ContractInteract::new(Config::chain_simulator_config()).await;

    println!("=== Deploy contract ===");
    interactor.deploy().await;

    // Create slot (Alice is automatically a participant)
    println!("=== Create slot (Alice joins) ===");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    interactor.create_football_slot_with_params(
        now + 3600,
        now + 7200,
        100_000_000_000_000_000u128
    ).await;

    // Verify 1 participant
    let count = interactor.get_participant_count().await;
    assert_eq!(count, 1, "Should have 1 participant");

    // Alice tries to join again (should fail)
    println!("=== Alice tries to join again (should fail) ===");
    interactor.participate_expect_error(100_000_000_000_000_000u128).await;

    // Count should still be 1 (join failed)
    let count_after = interactor.get_participant_count().await;
    assert_eq!(count_after, 1, "Should still have only 1 participant (duplicate join failed)");

    println!("=== Edge case test completed: cannot join twice ===");
}

/// Test 7: Edge case - Non-creator cannot cancel
#[tokio::test]
#[cfg_attr(not(feature = "chain-simulator-tests"), ignore)]
async fn test_non_creator_cannot_cancel() {
    let mut interactor = ContractInteract::new(Config::chain_simulator_config()).await;
    interactor.register_additional_wallets().await;

    println!("=== Deploy contract ===");
    interactor.deploy().await;

    // Alice creates slot
    println!("=== Alice creates slot ===");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    interactor.create_football_slot_with_params(
        now + 3600,
        now + 7200,
        100_000_000_000_000_000u128
    ).await;

    // Bob joins
    println!("=== Bob joins ===");
    let bob = interactor.get_bob_address().clone();
    interactor.participate_as(&bob, 100_000_000_000_000_000u128).await;

    // Verify 2 participants
    let count = interactor.get_participant_count().await;
    assert_eq!(count, 2, "Should have 2 participants");

    // Bob tries to cancel (should fail - only creator can cancel)
    println!("=== Bob tries to cancel (should fail) ===");
    interactor.cancel_as_expect_error(&bob).await;

    // Slot should still exist (cancel failed)
    let slot = interactor.get_slot_status().await;
    assert!(slot.is_some(), "Slot should still exist (non-creator cannot cancel)");

    // Participants should still be 2
    let count_after = interactor.get_participant_count().await;
    assert_eq!(count_after, 2, "Should still have 2 participants");

    println!("=== Edge case test completed: non-creator cannot cancel ===");
}

/// Test 8: Edge case - Cannot cancel confirmed slot
#[tokio::test]
#[cfg_attr(not(feature = "chain-simulator-tests"), ignore)]
async fn test_cannot_cancel_confirmed_slot() {
    let mut interactor = ContractInteract::new(Config::chain_simulator_config()).await;

    println!("=== Deploy contract ===");
    interactor.deploy().await;

    // Setup manager
    interactor.set_football_field_manager().await;

    // Create slot
    println!("=== Create slot ===");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    interactor.create_football_slot_with_params(
        now + 3600,
        now + 7200,
        100_000_000_000_000_000u128
    ).await;

    // Confirm slot
    println!("=== Confirm slot ===");
    interactor.confirm_slot().await;

    // Verify confirmed
    let slot = interactor.get_slot_status().await;
    assert!(slot.is_some(), "Slot should exist");
    assert!(slot.into_option().unwrap().confirmed, "Slot should be confirmed");

    // Try to cancel (should fail - slot is confirmed)
    println!("=== Try to cancel confirmed slot (should fail) ===");
    interactor.cancel_expect_error().await;

    // Slot should still exist
    let slot_after = interactor.get_slot_status().await;
    assert!(slot_after.is_some(), "Slot should still exist (cannot cancel confirmed)");
    assert!(slot_after.into_option().unwrap().confirmed, "Slot should still be confirmed");

    println!("=== Edge case test completed: cannot cancel confirmed slot ===");
}

/// Test 9: Edge case - Cannot pay unconfirmed slot
#[tokio::test]
#[cfg_attr(not(feature = "chain-simulator-tests"), ignore)]
async fn test_cannot_pay_unconfirmed_slot() {
    let mut interactor = ContractInteract::new(Config::chain_simulator_config()).await;

    println!("=== Deploy contract ===");
    interactor.deploy().await;

    // Setup manager and court cost
    interactor.set_football_field_manager().await;
    interactor.set_court_cost_amount(50_000_000_000_000_000u128).await;

    // Create slot (not confirmed)
    println!("=== Create slot (not confirmed) ===");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    interactor.create_football_slot_with_params(
        now + 3600,
        now + 7200,
        100_000_000_000_000_000u128
    ).await;

    // Verify not confirmed
    let slot = interactor.get_slot_status().await;
    assert!(slot.is_some(), "Slot should exist");
    assert!(!slot.into_option().unwrap().confirmed, "Slot should NOT be confirmed");

    // Try to pay court (should fail - slot not confirmed)
    println!("=== Try to pay unconfirmed slot (should fail) ===");
    interactor.pay_court_expect_error().await;

    // Slot should still exist (payment failed)
    let slot_after = interactor.get_slot_status().await;
    assert!(slot_after.is_some(), "Slot should still exist (cannot pay unconfirmed)");

    println!("=== Edge case test completed: cannot pay unconfirmed slot ===");
}

/// Test 10: Participation allowed after confirmation
/// Per assignment: confirmation blocks cancellation, NOT participation
#[tokio::test]
#[cfg_attr(not(feature = "chain-simulator-tests"), ignore)]
async fn test_participation_allowed_after_confirmation() {
    let mut interactor = ContractInteract::new(Config::chain_simulator_config()).await;
    interactor.register_additional_wallets().await;

    println!("=== Deploy contract ===");
    interactor.deploy().await;

    // Setup
    interactor.set_football_field_manager().await;
    interactor.set_court_cost_amount(50_000_000_000_000_000u128).await;

    // Alice creates slot
    println!("=== Alice creates slot ===");
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap()
        .as_secs();
    interactor.create_football_slot_with_params(
        now + 3600,
        now + 7200,
        100_000_000_000_000_000u128
    ).await;

    // Confirm slot
    println!("=== Confirm slot ===");
    interactor.confirm_slot().await;

    // Verify confirmed with 1 participant
    let slot = interactor.get_slot_status().await;
    assert!(slot.into_option().unwrap().confirmed, "Slot should be confirmed");
    let count = interactor.get_participant_count().await;
    assert_eq!(count, 1, "Should have 1 participant");

    // Bob joins AFTER confirmation (should succeed per assignment)
    println!("=== Bob joins after confirmation (should succeed) ===");
    let bob = interactor.get_bob_address().clone();
    interactor.participate_as(&bob, 100_000_000_000_000_000u128).await;

    // Verify 2 participants
    let count_after = interactor.get_participant_count().await;
    assert_eq!(count_after, 2, "Should have 2 participants (participation allowed after confirmation)");

    println!("=== Test completed: participation allowed after confirmation ===");
}
