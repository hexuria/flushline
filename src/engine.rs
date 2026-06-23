//! The flushline aggregate root and its cycling/distribution engine.

use crate::events::FlushlineGraduated;
use crate::strategy::DistributionStrategy;
use crate::{Account, AccountId, CardlineType, FlushlineError};
use indexmap::IndexMap;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashSet};

const TIERS: [CardlineType; 5] = [
    CardlineType::Ten,
    CardlineType::Jack,
    CardlineType::Queen,
    CardlineType::King,
    CardlineType::Ace,
];

/// The aggregate root: holds every tier's cardline plus the graduated set.
///
/// Graduation events accumulate in [`Self::take_events`] / are returned from
/// mutating operations — there is no channel or async runtime dependency.
#[derive(Debug, Serialize, Deserialize)]
pub struct Flushline {
    pub(crate) cardlines: BTreeMap<CardlineType, Cardline>,
    pub(crate) graduated_accounts: HashSet<AccountId>,
    /// Events accumulated since the last `take_events`. Returned from
    /// mutating operations so callers don't need to remember to drain.
    #[serde(skip)]
    pub(crate) outbox: Vec<FlushlineGraduated>,
}

/// In-insertion-order queue of accounts for a single tier.
#[derive(Debug, Serialize, Deserialize)]
pub struct Cardline {
    #[serde(default)]
    pub(crate) cycle_count: u32,
    pub(crate) queue: IndexMap<AccountId, Account>,
}

impl Cardline {
    fn new() -> Self {
        Self {
            cycle_count: 0,
            queue: IndexMap::new(),
        }
    }

    fn len(&self) -> usize {
        self.queue.len()
    }

    fn is_empty(&self) -> bool {
        self.queue.is_empty()
    }

    fn contains(&self, id: &AccountId) -> bool {
        self.queue.contains_key(id)
    }

    fn front(&self) -> Option<&Account> {
        self.queue.first().map(|(_, a)| a)
    }

    fn accounts(&self) -> impl Iterator<Item = &Account> {
        self.queue.values()
    }
}

/// Reported summary of per-tier cycle counts and graduation count.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FlushlineSummary {
    pub ten_cycles: u32,
    pub jack_cycles: u32,
    pub queen_cycles: u32,
    pub king_cycles: u32,
    pub ace_cycles: u32,
    pub graduated_accounts: u32,
}

impl Default for Flushline {
    fn default() -> Self {
        Self::new()
    }
}

impl Flushline {
    /// Create an empty flushline with all five tiers initialized.
    pub fn new() -> Self {
        let mut cardlines = BTreeMap::new();
        for tier in TIERS {
            cardlines.insert(tier, Cardline::new());
        }
        Self {
            cardlines,
            graduated_accounts: HashSet::new(),
            outbox: Vec::new(),
        }
    }

    // ----- queries -------------------------------------------------------

    /// Total accounts across all non-graduated tiers.
    pub fn total_accounts(&self) -> usize {
        self.cardlines.values().map(|c| c.len()).sum()
    }

    /// Number of accounts sitting in `tier`.
    pub fn cardline_len(&self, tier: CardlineType) -> usize {
        self.cardlines.get(&tier).map_or(0, |c| c.len())
    }

    /// Iterator over all accounts currently in `tier`.
    pub fn cardline_accounts(&self, tier: CardlineType) -> impl Iterator<Item = &Account> {
        self.cardlines
            .get(&tier)
            .map(|c| c.accounts())
            .into_iter()
            .flatten()
    }

    /// Look up an account by id (returns `None` if graduated).
    pub fn account(&self, id: &AccountId) -> Option<&Account> {
        self.cardlines.values().find_map(|c| c.queue.get(id))
    }

    /// `true` if the account has graduated (passed Ace).
    pub fn is_graduated(&self, id: &AccountId) -> bool {
        self.graduated_accounts.contains(id)
    }

    /// All graduated account ids.
    pub fn graduated_ids(&self) -> Vec<AccountId> {
        self.graduated_accounts.iter().copied().collect()
    }

    /// Non-empty tiers, lowest first. Returns `None` if all tiers are empty.
    /// This is zero-allocation.
    pub fn lowest_active_cardline(&self) -> Option<CardlineType> {
        TIERS.into_iter().find(|&t| !self.cardlines[&t].is_empty())
    }

    /// Non-empty tiers on the stack, lowest first. Returns a stack-allocated array and its length.
    /// This is zero-allocation.
    fn active_cardlines_stack(&self) -> ([CardlineType; 5], usize) {
        let mut arr = [CardlineType::Ten; 5];
        let mut len = 0;
        for &tier in &TIERS {
            if !self.cardlines[&tier].is_empty() {
                arr[len] = tier;
                len += 1;
            }
        }
        (arr, len)
    }

    /// Snapshot of per-tier cycle counts plus the graduated-account count.
    ///
    /// Useful for reporting. The `graduated_accounts` field counts accounts
    /// that have passed Ace and are no longer in any cardline.
    pub fn summary(&self) -> FlushlineSummary {
        let mut s = FlushlineSummary::default();
        for &tier in &TIERS {
            let cycles = self.cardlines[&tier].cycle_count;
            match tier {
                CardlineType::Ten => s.ten_cycles = cycles,
                CardlineType::Jack => s.jack_cycles = cycles,
                CardlineType::Queen => s.queen_cycles = cycles,
                CardlineType::King => s.king_cycles = cycles,
                CardlineType::Ace => s.ace_cycles = cycles,
            }
        }
        s.graduated_accounts = self.graduated_accounts.len() as u32;
        s
    }

    // ----- mutations -----------------------------------------------------

    /// Insert an account into a tier without distributing points or cycling.
    pub fn insert_into(
        &mut self,
        account: Account,
        tier: CardlineType,
    ) -> Result<(), FlushlineError> {
        let cardline = self.cardlines.get_mut(&tier).expect("all tiers exist");
        if cardline.contains(&account.id) {
            return Err(FlushlineError::AccountAlreadyExists(account.id));
        }
        cardline.queue.insert(account.id, account);
        Ok(())
    }

    /// The signup entry point: insert into Ten, then force-cycle the account
    /// with exactly 5 points (drives it up the ladder).
    ///
    /// With ascending thresholds (Ten=1, Jack=2, Queen=3), 5 points cycles the
    /// account out of Ten (1 pt) and Jack (2 pts), leaving 2 pts in Queen
    /// (which needs 3). Net result: the account lands in Queen with 2 pts and
    /// 2 cycles, no graduation.
    ///
    /// Returns the graduation events produced (empty for a fresh signup).
    pub fn add_account(
        &mut self,
        account: Account,
    ) -> Result<Vec<FlushlineGraduated>, FlushlineError> {
        let id = account.id;
        self.insert_into(account, CardlineType::Ten)?;
        self.force_cycle_with(&id, 5, DistributionStrategy::default())?;
        Ok(self.take_events())
    }

    /// Force-cycle `account_id` with `pts`, default strategy
    /// ([`DistributionStrategy::TierCascade`]).
    ///
    /// Drives the named account up the ladder as far as `pts` allow. Any
    /// leftover (after the account either stops or graduates) is spread to
    /// *other* accounts via the strategy.
    ///
    /// Returns the graduation events produced during this call.
    pub fn force_cycle(
        &mut self,
        account_id: &AccountId,
        pts: u32,
    ) -> Result<Vec<FlushlineGraduated>, FlushlineError> {
        self.force_cycle_with(account_id, pts, DistributionStrategy::default())?;
        Ok(self.take_events())
    }

    /// Force-cycle with an explicit leftover-distribution `strategy`.
    ///
    /// This is the primitive the other `force_cycle` / `add_account` methods
    /// build on. Use it when you need a non-default strategy (e.g.
    /// [`DistributionStrategy::JackAndQueenOnly`]).
    pub fn force_cycle_with(
        &mut self,
        account_id: &AccountId,
        mut pts: u32,
        strategy: DistributionStrategy,
    ) -> Result<(), FlushlineError> {
        // Locate the account's current tier.
        let tier = self.tier_of(account_id);
        if tier.is_none() {
            // Either graduated (spill to system) or genuinely unknown.
            if self.is_graduated(account_id) {
                if self.lowest_active_cardline().is_none() {
                    return Ok(());
                }
                self.distribute_leftover(pts, strategy);
                return Ok(());
            }
            return Err(FlushlineError::AccountNotFound(*account_id));
        }

        let mut tier = tier.unwrap();
        let mut account = self
            .cardlines
            .get_mut(&tier)
            .expect("tier exists")
            .queue
            .shift_remove(account_id)
            .expect("account present");

        if account.graduated {
            self.distribute_leftover(pts, strategy);
            return Ok(());
        }

        // 1. Drive the account up the ladder as far as `pts` allow.
        let mut graduated = false;
        loop {
            let threshold = tier.threshold_points();
            let needed = threshold.saturating_sub(account.current_pts);
            if pts < needed {
                account.current_pts += pts;
                pts = 0;
                break;
            }
            pts -= needed;
            account.current_pts = 0;
            account.cycle_count += 1;
            if let Some(cardline) = self.cardlines.get_mut(&tier) {
                cardline.cycle_count += 1;
            }
            match tier.next_tier() {
                Some(next) => tier = next,
                None => {
                    account.graduated = true;
                    self.graduated_accounts.insert(account.id);
                    self.outbox.push(FlushlineGraduated {
                        account_id: account.id.into(),
                    });
                    graduated = true;
                    break;
                }
            }
        }

        if !graduated {
            self.cardlines
                .get_mut(&tier)
                .expect("tier exists")
                .queue
                .insert(account.id, account);
        }

        // 2. Spread any leftover to other accounts.
        if pts > 0 {
            self.distribute_leftover(pts, strategy);
        }
        Ok(())
    }

    /// System-wide distribution: always feed the lowest non-empty tier's front
    /// account, cascade it up, repeat.
    pub fn distribute_points(&mut self, mut pts: u32) -> Result<(), FlushlineError> {
        while pts > 0 {
            let (arr, len) = self.active_cardlines_stack();
            if len == 0 {
                break;
            }
            let active = &arr[..len];
            let mut distributed = false;
            for &tier in active {
                let top_id = match self.cardlines[&tier].front() {
                    Some(a) => a.id,
                    None => continue,
                };
                let threshold = tier.threshold_points();
                let to_add;
                let should_cycle;
                {
                    let cardline = self.cardlines.get_mut(&tier).expect("tier exists");
                    let acc = cardline.queue.get_mut(&top_id).expect("top present");
                    let needed = threshold.saturating_sub(acc.current_pts);
                    to_add = pts.min(needed);
                    acc.current_pts += to_add;
                    should_cycle = acc.current_pts >= threshold;
                }
                if should_cycle {
                    self.cycle_account(top_id, tier)?;
                }
                pts -= to_add;
                distributed = true;
                // Re-evaluate active cardlines after a batch/cycle.
                break;
            }
            if !distributed {
                break;
            }
        }
        Ok(())
    }

    /// Distribute points specifically starting at the Queen cardline.
    pub fn distribute_points_to_queen(&mut self, mut pts: u32) -> Result<(), FlushlineError> {
        while pts > 0 {
            let (arr, len) = self.active_cardlines_stack();
            if len == 0 {
                break;
            }
            let active = &arr[..len];
            let mut distributed = false;
            for &tier in active {
                if tier < CardlineType::Queen {
                    continue;
                }
                let top_id = match self.cardlines[&tier].front() {
                    Some(a) => a.id,
                    None => continue,
                };
                let threshold = tier.threshold_points();
                let to_add;
                let should_cycle;
                {
                    let cardline = self.cardlines.get_mut(&tier).expect("tier exists");
                    let acc = cardline.queue.get_mut(&top_id).expect("top present");
                    let needed = threshold.saturating_sub(acc.current_pts);
                    to_add = pts.min(needed);
                    acc.current_pts += to_add;
                    should_cycle = acc.current_pts >= threshold;
                }
                if should_cycle {
                    self.cycle_account(top_id, tier)?;
                }
                pts -= to_add;
                distributed = true;
                // Re-evaluate active cardlines after a batch/cycle.
                break;
            }
            if !distributed {
                break;
            }
        }
        Ok(())
    }

    /// Mark an account as graduated without going through the engine (e.g.
    /// replaying an external graduation event).
    pub fn register_graduated(&mut self, account_id: AccountId) {
        self.graduated_accounts.insert(account_id);
    }

    /// Reset a graduated account: re-create it in King with zeroed counters.
    pub fn reset_to_king(
        &mut self,
        account_id: AccountId,
        owner: impl Into<String>,
    ) -> Result<(), FlushlineError> {
        if !self.graduated_accounts.remove(&account_id) {
            return Err(FlushlineError::AccountNotFound(account_id));
        }
        let account = Account::new(account_id, owner);
        self.cardlines
            .get_mut(&CardlineType::King)
            .expect("King exists")
            .queue
            .insert(account_id, account);
        Ok(())
    }

    /// Drain and return all graduation events accumulated since the last call.
    pub fn take_events(&mut self) -> Vec<FlushlineGraduated> {
        std::mem::take(&mut self.outbox)
    }

    // ----- internals -----------------------------------------------------

    fn tier_of(&self, id: &AccountId) -> Option<CardlineType> {
        TIERS.into_iter().find(|&t| self.cardlines[&t].contains(id))
    }

    /// Cycle the top account of `from_tier`: remove, zero pts, bump counts,
    /// advance tier or graduate.
    fn cycle_account(
        &mut self,
        account_id: AccountId,
        from_tier: CardlineType,
    ) -> Result<(), FlushlineError> {
        let mut account = self
            .cardlines
            .get_mut(&from_tier)
            .and_then(|c| c.queue.shift_remove(&account_id))
            .ok_or(FlushlineError::AccountNotFound(account_id))?;
        account.current_pts = 0;
        account.cycle_count += 1;
        if let Some(cardline) = self.cardlines.get_mut(&from_tier) {
            cardline.cycle_count += 1;
        }
        match from_tier.next_tier() {
            Some(next) => {
                self.cardlines
                    .get_mut(&next)
                    .expect("next tier exists")
                    .queue
                    .insert(account_id, account);
            }
            None => {
                account.graduated = true;
                self.graduated_accounts.insert(account_id);
                self.outbox.push(FlushlineGraduated {
                    account_id: account_id.into(),
                });
            }
        }
        Ok(())
    }

    /// Spread leftover points across tiers using `strategy`, mirroring rfn's
    /// `distribute_leftover` closure in `force_cyle`.
    fn distribute_leftover(&mut self, mut pts_left: u32, strategy: DistributionStrategy) {
        while pts_left > 0 {
            let tier_lens = TIERS.map(|t| self.cardline_len(t));
            let (arr, len) = self.active_cardlines_stack();
            let active = &arr[..len];
            let seq = strategy.sequence(active, tier_lens[1], tier_lens[2], &tier_lens, pts_left);
            let mut to_cycle: Vec<(AccountId, CardlineType)> = Vec::new();
            let pts_before = pts_left;
            for tier in seq {
                if pts_left == 0 {
                    break;
                }
                let top_id = match self.cardlines[&tier].front() {
                    Some(a) => a.id,
                    None => continue,
                };
                let threshold = tier.threshold_points();
                let acc = self
                    .cardlines
                    .get_mut(&tier)
                    .expect("tier exists")
                    .queue
                    .get_mut(&top_id)
                    .expect("top present");
                if acc.current_pts < threshold {
                    acc.current_pts += 1;
                    pts_left -= 1;
                    if acc.current_pts >= threshold {
                        to_cycle.push((top_id, tier));
                    }
                }
            }
            let no_progress = pts_left == pts_before;
            for (id, tier) in to_cycle {
                let _ = self.cycle_account(id, tier);
            }
            if no_progress && pts_left > 0 {
                break;
            }
        }
    }
}
