#![no_std]

multiversx_sc::imports!();
multiversx_sc::derive_imports!();

#[type_abi]
#[derive(TopEncode, TopDecode, NestedEncode, NestedDecode, Clone)]
pub struct RoomConfig<M: ManagedTypeApi> {
    /// Base duration (e.g. 300)
    pub base_duration_secs: u64,
    /// How many seconds to subtract from the reset duration per play (e.g. 5). 0 = fixed timer.
    pub decay_per_play_secs: u64,
    /// Minimum reset duration (e.g. 10)
    pub min_duration_secs: u64,

    pub cooldown_secs: u64,
    pub max_moves_per_wallet: u64,
    pub bond_amount: BigUint<M>,
    pub bond_lock_secs: u64,
    pub min_entry: BigUint<M>,
    pub price_bps_step: u64,
    pub house_bps: u64,
    pub jackpot_bps: u64,
    pub treasury: ManagedAddress<M>,
}

#[type_abi]
#[derive(TopEncode, TopDecode, NestedEncode, NestedDecode, Clone)]
pub struct RoomState<M: ManagedTypeApi> {
    pub config: RoomConfig<M>,
    pub end_ts: u64,
    pub last_player: ManagedAddress<M>,
    pub pot: BigUint<M>,

    /// Number of plays in the current round (resets when a new round starts).
    pub plays_in_round: u64,
}

/// Finished round waiting to be claimed (prevents “lost pot” when a new round starts).
#[type_abi]
#[derive(TopEncode, TopDecode, NestedEncode, NestedDecode, Clone)]
pub struct PendingClaim<M: ManagedTypeApi> {
    pub winner: ManagedAddress<M>,
    pub pot: BigUint<M>,
    pub end_ts: u64,
}

impl<M: ManagedTypeApi> Default for PendingClaim<M> {
    fn default() -> Self {
        Self {
            winner: ManagedAddress::zero(),
            pot: BigUint::zero(),
            end_ts: 0,
        }
    }
}

#[multiversx_sc::contract]
pub trait LastPlayerLaunchpad {
    #[init]
    fn init(&self) {}

    // ---------------- Storage ----------------

    #[storage_mapper("room")]
    fn room(&self, room_id: u64) -> SingleValueMapper<RoomState<Self::Api>>;

    /// Pending claim slot (at most one)
    #[storage_mapper("pending")]
    fn pending(&self, room_id: u64) -> SingleValueMapper<PendingClaim<Self::Api>>;

    // ---------------- Helpers ----------------

    #[allow(deprecated)]
    fn now(&self) -> u64 {
        self.blockchain().get_block_timestamp()
    }

    fn require_owner(&self) {
        let caller = self.blockchain().get_caller();
        let owner = self.blockchain().get_owner_address();
        require!(caller == owner, "only owner");
    }

    fn require_room_exists(&self, room_id: u64) {
        require!(!self.room(room_id).is_empty(), "room not set up");
    }

    fn has_pending(&self, room_id: u64) -> bool {
        if self.pending(room_id).is_empty() {
            return false;
        }
        let p = self.pending(room_id).get();
        p.pot > 0u64
    }

    /// Compute current reset duration based on plays in this round.
    /// Rule: first play makes it base - decay (matches your example).
    fn current_reset_duration(&self, cfg: &RoomConfig<Self::Api>, plays_in_round: u64) -> u64 {
        // if decay is disabled, fixed timer
        if cfg.decay_per_play_secs == 0 {
            return cfg.base_duration_secs;
        }

        // after N plays, duration = base - N*decay, clamped to min
        let dec = plays_in_round.saturating_mul(cfg.decay_per_play_secs);
        let mut dur = cfg.base_duration_secs.saturating_sub(dec);

        if dur < cfg.min_duration_secs {
            dur = cfg.min_duration_secs;
        }
        dur
    }

    fn payout_with_fees(
        &self,
        treasury: &ManagedAddress,
        house_bps: u64,
        jackpot_bps: u64,
        winner: &ManagedAddress,
        pot: &BigUint<Self::Api>,
    ) {
        // pot is a reference in your SDK; deref for comparisons
        require!(*pot > 0u64, "nothing to claim");

        let house_fee = (pot * house_bps) / 10_000u64;
        let jackpot_fee = (pot * jackpot_bps) / 10_000u64;
        let payout = pot - &house_fee - &jackpot_fee;

        if house_fee > 0u64 {
            self.send().direct_egld(treasury, &house_fee);
        }
        if jackpot_fee > 0u64 {
            self.send().direct_egld(treasury, &jackpot_fee);
        }

        self.send().direct_egld(winner, &payout);
    }

    // ---------------- Admin ----------------

    /// setupRoomFlat(room_id,
    ///   base_duration_secs, decay_per_play_secs, min_duration_secs,
    ///   cooldown_secs, max_moves_per_wallet,
    ///   bond_amount, bond_lock_secs, min_entry,
    ///   price_bps_step, house_bps, jackpot_bps, treasury)
    #[endpoint(setupRoomFlat)]
    fn setup_room_flat(
        &self,
        room_id: u64,
        base_duration_secs: u64,
        decay_per_play_secs: u64,
        min_duration_secs: u64,
        cooldown_secs: u64,
        max_moves_per_wallet: u64,
        bond_amount: BigUint<Self::Api>,
        bond_lock_secs: u64,
        min_entry: BigUint<Self::Api>,
        price_bps_step: u64,
        house_bps: u64,
        jackpot_bps: u64,
        treasury: ManagedAddress,
    ) {
        self.require_owner();

        require!(base_duration_secs > 0, "base duration must be > 0");
        require!(min_duration_secs > 0, "min duration must be > 0");
        require!(min_duration_secs <= base_duration_secs, "min > base");

        let now = self.now();

        let cfg = RoomConfig {
            base_duration_secs,
            decay_per_play_secs,
            min_duration_secs,
            cooldown_secs,
            max_moves_per_wallet,
            bond_amount,
            bond_lock_secs,
            min_entry,
            price_bps_step,
            house_bps,
            jackpot_bps,
            treasury,
        };

        let st = RoomState {
            config: cfg,
            end_ts: now + base_duration_secs,
            last_player: self.blockchain().get_caller(),
            pot: BigUint::zero(),
            plays_in_round: 0,
        };

        self.room(room_id).set(&st);
        self.pending(room_id).clear();
    }

    // ---------------- Game ----------------

    #[payable("EGLD")]
    #[endpoint(play)]
    fn play(&self, room_id: u64) {
        self.require_room_exists(room_id);

        let caller = self.blockchain().get_caller();
        let now = self.now();
        let payment: BigUint<Self::Api> = self.call_value().egld().clone_value();

        let mut state = self.room(room_id).get();
        require!(payment >= state.config.min_entry, "entry too small");

        // If previous round ended:
        // If pot > 0, move it to pending (unless a pending claim already exists).
        if now > state.end_ts {
            if state.pot > 0u64 {
                require!(!self.has_pending(room_id), "pending claim must be claimed first");

                let pending = PendingClaim {
                    winner: state.last_player.clone(),
                    pot: state.pot.clone(),
                    end_ts: state.end_ts,
                };
                self.pending(room_id).set(&pending);

                // reset pot for the new round
                state.pot = BigUint::zero();
            }

            // new round begins: reset plays counter
            state.plays_in_round = 0;

            // open a new round window (initial window; first play below will shrink it)
            state.end_ts = now + state.config.base_duration_secs;
        }

        // add payment to pot
        state.pot += &payment;

        // this is a play in the current round
        state.plays_in_round = state.plays_in_round.saturating_add(1);

        // update last player
        state.last_player = caller;

        // compute the reset duration (shrinks by decay per play; clamped to min)
        let dur = self.current_reset_duration(&state.config, state.plays_in_round);

        // extend/reset timer
        state.end_ts = now + dur;

        self.room(room_id).set(&state);
    }

    #[endpoint(claim)]
    fn claim(&self, room_id: u64) {
        self.require_room_exists(room_id);

        let caller = self.blockchain().get_caller();
        let now = self.now();
        let state = self.room(room_id).get();

        // 1) Pay pending claim first (even if a new round is active)
        if self.has_pending(room_id) {
            let pending = self.pending(room_id).get();
            require!(caller == pending.winner, "not pending winner");
            require!(now > pending.end_ts, "pending not finished");

            self.payout_with_fees(
                &state.config.treasury,
                state.config.house_bps,
                state.config.jackpot_bps,
                &caller,
                &pending.pot,
            );

            self.pending(room_id).clear();
            return;
        }

        // 2) Otherwise claim current round if ended
        require!(now > state.end_ts, "game active");
        require!(caller == state.last_player, "not last player");
        require!(state.pot > 0u64, "nothing to claim");

        let pot = state.pot.clone();

        self.payout_with_fees(
            &state.config.treasury,
            state.config.house_bps,
            state.config.jackpot_bps,
            &caller,
            &pot,
        );

        let mut new_state = state;
        new_state.pot = BigUint::zero();
        // Do NOT reset plays_in_round here; it resets when a new round starts (on first play after end)
        self.room(room_id).set(&new_state);
    }

    // ---------------- Views ----------------

    #[view(getEndTs)]
    fn get_end_ts(&self, room_id: u64) -> u64 {
        self.require_room_exists(room_id);
        self.room(room_id).get().end_ts
    }

    #[view(getPot)]
    fn get_pot(&self, room_id: u64) -> BigUint<Self::Api> {
        self.require_room_exists(room_id);
        self.room(room_id).get().pot
    }

    #[view(getLastPlayer)]
    fn get_last_player(&self, room_id: u64) -> ManagedAddress {
        self.require_room_exists(room_id);
        self.room(room_id).get().last_player
    }

    #[view(getMinEntry)]
    fn get_min_entry(&self, room_id: u64) -> BigUint<Self::Api> {
        self.require_room_exists(room_id);
        self.room(room_id).get().config.min_entry
    }

    #[view(getBaseDuration)]
    fn get_base_duration(&self, room_id: u64) -> u64 {
        self.require_room_exists(room_id);
        self.room(room_id).get().config.base_duration_secs
    }

    #[view(getDecayPerPlay)]
    fn get_decay_per_play(&self, room_id: u64) -> u64 {
        self.require_room_exists(room_id);
        self.room(room_id).get().config.decay_per_play_secs
    }

    #[view(getMinDuration)]
    fn get_min_duration(&self, room_id: u64) -> u64 {
        self.require_room_exists(room_id);
        self.room(room_id).get().config.min_duration_secs
    }

    /// Current reset duration for *next* timer extension (based on current plays_in_round).
    #[view(getCurrentResetDuration)]
    fn get_current_reset_duration(&self, room_id: u64) -> u64 {
        self.require_room_exists(room_id);
        let st = self.room(room_id).get();
        self.current_reset_duration(&st.config, st.plays_in_round)
    }

    #[view(getTreasury)]
    fn get_treasury(&self, room_id: u64) -> ManagedAddress {
        self.require_room_exists(room_id);
        self.room(room_id).get().config.treasury
    }

    #[view(hasPendingClaim)]
    fn has_pending_claim(&self, room_id: u64) -> bool {
        self.require_room_exists(room_id);
        self.has_pending(room_id)
    }
}
