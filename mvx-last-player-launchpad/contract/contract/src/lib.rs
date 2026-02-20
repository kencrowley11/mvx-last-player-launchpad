#![no_std]

multiversx_sc::imports!();
multiversx_sc::derive_imports!();

#[type_abi]
#[derive(TopEncode, TopDecode, NestedEncode, NestedDecode, Clone)]
pub struct RoomConfig<M: ManagedTypeApi> {
    pub round_duration_secs: u64,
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
}

#[type_abi]
#[derive(TopEncode, TopDecode, NestedEncode, NestedDecode, Clone)]
pub struct PlayerState {
    pub moves: u64,
    pub last_move_ts: u64,
    pub bond_unlock_ts: u64,
}

impl Default for PlayerState {
    fn default() -> Self {
        Self {
            moves: 0,
            last_move_ts: 0,
            bond_unlock_ts: 0,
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

    #[storage_mapper("playerState")]
    fn player_state(&self, room_id: u64, player: &ManagedAddress) -> SingleValueMapper<PlayerState>;

    // ---------------- Helpers ----------------

    fn now(&self) -> u64 {
        // Keep it simple & compatible across SDK versions.
        // (multiversx-sc 0.64.x exposes get_block_timestamp() as seconds)
        self.blockchain().get_block_timestamp()
    }

    fn get_player_or_default(&self, room_id: u64, player: &ManagedAddress) -> PlayerState {
        let m = self.player_state(room_id, player);
        if m.is_empty() {
            PlayerState::default()
        } else {
            m.get()
        }
    }

    fn require_room_exists(&self, room_id: u64) {
        require!(self.room(room_id).is_empty() == false, "room not set up");
    }

    // ---------------- Admin / Setup ----------------

    /// Flat setup to match your CLI args style.
    /// setupRoomFlat(room_id,
    ///   round_duration_secs, cooldown_secs, max_moves_per_wallet,
    ///   bond_amount, bond_lock_secs, min_entry,
    ///   price_bps_step, house_bps, jackpot_bps, treasury)
    #[endpoint(setupRoomFlat)]
    fn setup_room_flat(
        &self,
        room_id: u64,
        round_duration_secs: u64,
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
        // (optional) restrict: only owner
        // require!(self.blockchain().get_caller() == self.blockchain().get_owner_address(), "only owner");

        let now = self.now();

        let cfg = RoomConfig {
            round_duration_secs,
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
            end_ts: now + round_duration_secs,
            last_player: self.blockchain().get_caller(),
            pot: BigUint::zero(),
        };

        self.room(room_id).set(&st);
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

        // If round ended, restart round on first next play
        if now > state.end_ts {
            state.end_ts = now + state.config.round_duration_secs;
            state.pot = BigUint::zero();
        }

        // Cooldown per wallet (optional)
        if state.config.cooldown_secs > 0 {
            let p = self.get_player_or_default(room_id, &caller);
            require!(
                now >= p.last_move_ts + state.config.cooldown_secs,
                "cooldown active"
            );
        }

        // Max moves per wallet
        if state.config.max_moves_per_wallet > 0 {
            let mut p = self.get_player_or_default(room_id, &caller);
            require!(p.moves < state.config.max_moves_per_wallet, "move limit reached");
            p.moves += 1;
            p.last_move_ts = now;
            // bond lock time marker (kept simple)
            p.bond_unlock_ts = now + state.config.bond_lock_secs;
            self.player_state(room_id, &caller).set(&p);
        } else {
            let mut p = self.get_player_or_default(room_id, &caller);
            p.moves += 1;
            p.last_move_ts = now;
            p.bond_unlock_ts = now + state.config.bond_lock_secs;
            self.player_state(room_id, &caller).set(&p);
        }

        // pot += payment
        state.pot += &payment;

        // update last player + extend timer
        state.last_player = caller;
        state.end_ts = now + state.config.round_duration_secs;

        self.room(room_id).set(&state);
    }

    #[endpoint(claim)]
    fn claim(&self, room_id: u64) {
        self.require_room_exists(room_id);

        let caller = self.blockchain().get_caller();
        let now = self.now();

        let mut state = self.room(room_id).get();

        require!(now > state.end_ts, "game active");
        require!(caller == state.last_player, "not last player");
        require!(state.pot > 0u64, "nothing to claim");

        let pot = state.pot.clone();

        let house_fee = (&pot * state.config.house_bps) / 10_000u64;
        let jackpot_fee = (&pot * state.config.jackpot_bps) / 10_000u64;
        let payout = &pot - &house_fee - &jackpot_fee;

        // Transfer fees to treasury
        if house_fee > 0u64 {
            self.send().direct_egld(&state.config.treasury, &house_fee);
        }
        if jackpot_fee > 0u64 {
            self.send().direct_egld(&state.config.treasury, &jackpot_fee);
        }

        // Winner payout
        self.send().direct_egld(&caller, &payout);

        // Reset pot to zero (next play restarts/extends anyway)
        state.pot = BigUint::zero();
        self.room(room_id).set(&state);
    }

    // ---------------- Views ----------------

    #[view(getRoom)]
    fn get_room(&self, room_id: u64) -> RoomState<Self::Api> {
        self.require_room_exists(room_id);
        self.room(room_id).get()
    }

    // ✅ Simple views for UI (no ABI struct decoding needed)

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

    #[view(getRoundDuration)]
    fn get_round_duration(&self, room_id: u64) -> u64 {
        self.require_room_exists(room_id);
        self.room(room_id).get().config.round_duration_secs
    }

    #[view(getTreasury)]
    fn get_treasury(&self, room_id: u64) -> ManagedAddress {
        self.require_room_exists(room_id);
        self.room(room_id).get().config.treasury
    }
}
