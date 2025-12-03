use anchor_lang::prelude::*;
use anchor_spl::token::{self, Mint, Token, TokenAccount, Transfer};
use spl_token;
use libm::{exp, ln};

declare_id!("ReplaceWithProgramID11111111111111111111111111111");

#[program]
pub mod prediction_market {
    use super::*;

    // LMSR cost function for binary: C(q_yes, q_no) = b * ln(exp(q_yes/b) + exp(q_no/b))
    fn lmsr_cost(q_yes: f64, q_no: f64, b: f64) -> f64 {
        let a = exp(q_yes / b);
        let c = exp(q_no / b);
        b * ln(a + c)
    }

    // Given current q_yes/q_no, liquidity b, desired outcome side, and collateral amount (in same units as cost),
    // find delta shares to mint such that cost(q+delta) - cost(q) = amount.
    // Uses binary search on delta in [0, max_search]
    fn find_delta_for_amount(q_yes: f64, q_no: f64, b: f64, amount: f64, outcome: Outcome) -> Result<f64> {
        let current_cost = lmsr_cost(q_yes, q_no, b);
        let mut low = 0f64;
        let mut high = 1e9_f64; // arbitrary large upper bound for shares
        // narrow high by doubling until cost difference >= amount or limit
        for _ in 0..100 {
            let candidate = if outcome == Outcome::Yes { lmsr_cost(q_yes + high, q_no, b) } else { lmsr_cost(q_yes, q_no + high, b) };
            if candidate - current_cost >= amount { break; }
            high *= 2.0;
            if high.is_infinite() { return Err(error!(PredictionError::MathError)); }
        }

        // binary search
        for _ in 0..60 {
            let mid = (low + high) / 2.0;
            let candidate = if outcome == Outcome::Yes { lmsr_cost(q_yes + mid, q_no, b) } else { lmsr_cost(q_yes, q_no + mid, b) };
            let diff = candidate - current_cost;
            if (diff - amount).abs() < 1e-6 { return Ok(mid); }
            if diff < amount { low = mid; } else { high = mid; }
        }
        Ok((low + high) / 2.0)
    }

    pub fn initialize_factory(ctx: Context<InitializeFactory>, protocol_fee_bps: u16) -> Result<()> {
        let factory = &mut ctx.accounts.factory;
        factory.admin = *ctx.accounts.admin.key;
        factory.protocol_fee_bps = protocol_fee_bps;
        factory.event_count = 0;
        factory.paused = false;
        Ok(())
    }

    pub fn create_event(ctx: Context<CreateEvent>, metadata: String, resolution_time: i64, fee_bps: u16, dispute_period: i64, lmsr_b_scaled: u64) -> Result<u64> {
        let event = &mut ctx.accounts.event;
        event.factory = ctx.accounts.factory.key();
        event.creator = *ctx.accounts.creator.key;
        event.metadata = metadata;
        event.resolution_time = resolution_time;
        event.fee_bps = fee_bps;
        event.status = EventStatus::Active;
        event.total_yes = 0u64;
        event.total_no = 0u64;
        event.resolver_multisig = ctx.accounts.resolver_multisig.key();
    event.dispute_period = dispute_period;
    event.lmsr_b_scaled = lmsr_b_scaled;
        event.pending_outcome = None;
        event.resolution_proposed_time = None;
        event.dispute_end = None;
        // derive authority PDA for this event
        let (authority, bump) = Pubkey::find_program_address(&[b"event_authority", event.key().as_ref()], ctx.program_id);
        event.authority_bump = bump;

        // create and initialize YES mint
        let rent = Rent::get()?;
        let mint_rent = rent.minimum_balance(spl_token::state::Mint::LEN);

        // create yes mint account
        let create_yes_ix = anchor_lang::solana_program::system_instruction::create_account(
            &ctx.accounts.creator.key(),
            &ctx.accounts.yes_mint.key(),
            mint_rent,
            spl_token::state::Mint::LEN as u64,
            &spl_token::id(),
        );
        anchor_lang::solana_program::program::invoke(
            &create_yes_ix,
            &[
                ctx.accounts.creator.to_account_info(),
                ctx.accounts.yes_mint.to_account_info(),
                ctx.accounts.system_program.to_account_info(),
            ],
        )?;

        // initialize mint with authority PDA
        let cpi_accounts_yes = anchor_spl::token::InitializeMint {
            mint: ctx.accounts.yes_mint.to_account_info(),
            rent: ctx.accounts.rent.to_account_info(),
        };
        let cpi_program = ctx.accounts.token_program.to_account_info();
        let authority_seeds = &[b"event_authority", event.key().as_ref(), &[bump]];
        anchor_spl::token::initialize_mint(
            CpiContext::new(cpi_program.clone(), cpi_accounts_yes),
            6,
            &authority,
            Some(&authority),
        )?;

        // create no mint account
        let create_no_ix = anchor_lang::solana_program::system_instruction::create_account(
            &ctx.accounts.creator.key(),
            &ctx.accounts.no_mint.key(),
            mint_rent,
            spl_token::state::Mint::LEN as u64,
            &spl_token::id(),
        );
        anchor_lang::solana_program::program::invoke(
            &create_no_ix,
            &[
                ctx.accounts.creator.to_account_info(),
                ctx.accounts.no_mint.to_account_info(),
                ctx.accounts.system_program.to_account_info(),
            ],
        )?;

        let cpi_accounts_no = anchor_spl::token::InitializeMint {
            mint: ctx.accounts.no_mint.to_account_info(),
            rent: ctx.accounts.rent.to_account_info(),
        };
        anchor_spl::token::initialize_mint(
            CpiContext::new(cpi_program, cpi_accounts_no),
            6,
            &authority,
            Some(&authority),
        )?;

        event.yes_mint = ctx.accounts.yes_mint.key();
        event.no_mint = ctx.accounts.no_mint.key();

        // increment factory counter
        let factory = &mut ctx.accounts.factory;
        factory.event_count = factory.event_count.checked_add(1).unwrap();
        Ok(factory.event_count)
    }

    // Placeholder for buy_shares -- full LMSR math will be implemented later with fixed-point arithmetic
    pub fn buy_shares(ctx: Context<BuyShares>, amount: u64, outcome: Outcome) -> Result<()> {
        // Transfer collateral (USDC) from buyer to event treasury
        let cpi_accounts = Transfer {
            from: ctx.accounts.buyer_token_account.to_account_info(),
            to: ctx.accounts.event_treasury.to_account_info(),
            authority: ctx.accounts.buyer.to_account_info(),
        };
        let cpi_program = ctx.accounts.token_program.to_account_info();
        token::transfer(CpiContext::new(cpi_program, cpi_accounts), amount)?;

    // Fee split: protocol fee (factory) + creator fee (event)
        let factory = &mut ctx.accounts.factory;
        let event = &mut ctx.accounts.event;

    // Convert stored totals and b to f64 for LMSR math
    let q_yes = event.total_yes as f64;
    let q_no = event.total_no as f64;
    let b = (event.lmsr_b_scaled as f64) / 1_000_000f64; // b scaled by 1e6

    let amount_u128 = amount as u128;
    let protocol_fee_u128 = (amount_u128 * (factory.protocol_fee_bps as u128)) / 10_000u128;
    let creator_fee_u128 = (amount_u128 * (event.fee_bps as u128)) / 10_000u128;
    let net_u128 = amount_u128.checked_sub(protocol_fee_u128 + creator_fee_u128).ok_or(PredictionError::MathError)?;
    let protocol_fee = protocol_fee_u128 as u64;
    let creator_fee = creator_fee_u128 as u64;
    // net collateral available to buy shares
    let net = net_u128 as u64;

    // Use LMSR pricing to compute how many shares `net` buys for the selected outcome
    let net_f = net as f64;
    let delta_shares_f = find_delta_for_amount(q_yes, q_no, b, net_f, outcome)?;
    // convert to u64 shares (floor)
    let delta_shares = delta_shares_f.floor() as u64;
    require!(delta_shares > 0, PredictionError::InsufficientAmount);

        // update event accounting
    event.treasury_balance = event.treasury_balance.checked_add(net).ok_or(PredictionError::MathError)?;
    event.protocol_fee_accrued = event.protocol_fee_accrued.checked_add(protocol_fee).ok_or(PredictionError::MathError)?;
    event.creator_fee_accrued = event.creator_fee_accrued.checked_add(creator_fee).ok_or(PredictionError::MathError)?;

        // update pool totals and position ledger
        let position = &mut ctx.accounts.position;
        // if this is a newly initialized position, ensure owner & event set
        if position.owner == Pubkey::default() {
            position.owner = *ctx.accounts.buyer.key;
            position.event = event.key();
            position.yes_shares = 0u64;
            position.no_shares = 0u64;
        }

        // Mint outcome tokens (using event authority PDA)
        let seeds = &[b"event_authority", event.key().as_ref(), &[event.authority_bump]];
        let signer = &[&seeds[..]];

        match outcome {
            Outcome::Yes => {
                position.yes_shares = position.yes_shares.checked_add(delta_shares).ok_or(PredictionError::MathError)?;
                event.total_yes = event.total_yes.checked_add(delta_shares).ok_or(PredictionError::MathError)?;

                let cpi_accounts = anchor_spl::token::MintTo {
                    mint: ctx.accounts.yes_mint.to_account_info(),
                    to: ctx.accounts.buyer_yes_token_account.to_account_info(),
                    authority: ctx.accounts.event_authority.to_account_info(),
                };
                let cpi_program = ctx.accounts.token_program.to_account_info();
                anchor_spl::token::mint_to(
                    CpiContext::new_with_signer(cpi_program, cpi_accounts, signer),
                    net,
                )?;
            }
            Outcome::No => {
                position.no_shares = position.no_shares.checked_add(delta_shares).ok_or(PredictionError::MathError)?;
                event.total_no = event.total_no.checked_add(delta_shares).ok_or(PredictionError::MathError)?;

                let cpi_accounts = anchor_spl::token::MintTo {
                    mint: ctx.accounts.no_mint.to_account_info(),
                    to: ctx.accounts.buyer_no_token_account.to_account_info(),
                    authority: ctx.accounts.event_authority.to_account_info(),
                };
                let cpi_program = ctx.accounts.token_program.to_account_info();
                anchor_spl::token::mint_to(
                    CpiContext::new_with_signer(cpi_program, cpi_accounts, signer),
                    net,
                )?;
            }
        }

        Ok(())
    }

    pub fn resolve_event(ctx: Context<ResolveEvent>, outcome: Outcome, resolution_source_hash: [u8;32]) -> Result<()> {
        let event = &mut ctx.accounts.event;
        require!(event.status == EventStatus::Active, PredictionError::InvalidState);
        event.status = EventStatus::Resolved;
        event.resolved_outcome = Some(outcome);
        event.resolution_source_hash = Some(resolution_source_hash);
        Ok(())
    }

    pub fn initialize_multisig(ctx: Context<InitializeMultisig>, owners: [Pubkey;5], owner_count: u8, threshold: u8) -> Result<()> {
        require!(owner_count as usize <= 5 && owner_count > 0, PredictionError::InvalidMultisig);
        require!(threshold > 0 && threshold <= owner_count, PredictionError::InvalidMultisig);
        let m = &mut ctx.accounts.multisig;
        m.owners = owners;
        m.owner_count = owner_count;
        m.threshold = threshold;
        m.votes_bitmap = 0u8;
        m.votes_count = 0u8;
        Ok(())
    }

    pub fn withdraw_creator_fees(ctx: Context<WithdrawCreator>) -> Result<()> {
        let event = &mut ctx.accounts.event;
        let amount = event.creator_fee_accrued;
        require!(amount > 0, PredictionError::InvalidState);

        let seeds = &[b"event_authority", event.key().as_ref(), &[event.authority_bump]];
        let signer = &[&seeds[..]];

        let cpi_accounts = anchor_spl::token::Transfer {
            from: ctx.accounts.event_treasury.to_account_info(),
            to: ctx.accounts.creator_collateral_account.to_account_info(),
            authority: ctx.accounts.event_authority.to_account_info(),
        };
        let cpi_program = ctx.accounts.token_program.to_account_info();
        anchor_spl::token::transfer(
            CpiContext::new_with_signer(cpi_program, cpi_accounts, signer),
            amount,
        )?;

        event.creator_fee_accrued = 0;
        event.treasury_balance = event.treasury_balance.checked_sub(amount).ok_or(PredictionError::MathError)?;
        Ok(())
    }

    pub fn withdraw_protocol_fees(ctx: Context<WithdrawProtocol>) -> Result<()> {
        let factory = &mut ctx.accounts.factory;
        let event = &mut ctx.accounts.event;
        let amount = event.protocol_fee_accrued;
        require!(amount > 0, PredictionError::InvalidState);
        require!(factory.admin == *ctx.accounts.admin.key, PredictionError::InvalidState);

        let seeds = &[b"event_authority", event.key().as_ref(), &[event.authority_bump]];
        let signer = &[&seeds[..]];

        let cpi_accounts = anchor_spl::token::Transfer {
            from: ctx.accounts.event_treasury.to_account_info(),
            to: ctx.accounts.protocol_treasury.to_account_info(),
            authority: ctx.accounts.event_authority.to_account_info(),
        };
        let cpi_program = ctx.accounts.token_program.to_account_info();
        anchor_spl::token::transfer(
            CpiContext::new_with_signer(cpi_program, cpi_accounts, signer),
            amount,
        )?;

        event.protocol_fee_accrued = 0;
        event.treasury_balance = event.treasury_balance.checked_sub(amount).ok_or(PredictionError::MathError)?;
        Ok(())
    }

    // Called by a multisig owner to cast a vote proposing an outcome. Once threshold reached, event enters pending resolution and dispute window starts.
    pub fn vote_resolve(ctx: Context<VoteResolve>, outcome: Outcome) -> Result<()> {
        let multisig = &mut ctx.accounts.multisig;
        let event = &mut ctx.accounts.event;
        let clock = Clock::get()?;

        require!(event.status == EventStatus::Active, PredictionError::InvalidState);
        require!(clock.unix_timestamp >= event.resolution_time, PredictionError::TooEarlyToResolve);

        // identify signer index
        let signer = ctx.accounts.owner.key();
        let mut signer_index: Option<usize> = None;
        for i in 0..(multisig.owner_count as usize) {
            if multisig.owners[i] == *signer {
                signer_index = Some(i);
                break;
            }
        }
        require!(signer_index.is_some(), PredictionError::NotMultisigOwner);
        let idx = signer_index.unwrap();
        let bit = 1u8.checked_shl(idx as u32).unwrap_or(0);

        // ensure owner hasn't voted yet
        require!(multisig.votes_bitmap & bit == 0, PredictionError::AlreadyVoted);

        // record vote
        multisig.votes_bitmap |= bit;
        multisig.votes_count = multisig.votes_count.checked_add(1).unwrap();

        // store pending outcome on event if first vote or if matches existing pending outcome
        match event.pending_outcome {
            Some(existing) => {
                require!(existing == outcome, PredictionError::ConflictingProposal);
            }
            None => {
                event.pending_outcome = Some(outcome);
            }
        }

        // if threshold reached, set pending resolution timestamps
        if multisig.votes_count >= multisig.threshold {
            let now = clock.unix_timestamp;
            event.resolution_proposed_time = Some(now);
            event.dispute_end = Some(now.checked_add(event.dispute_period).unwrap());
            event.status = EventStatus::PendingResolution;
        }

        Ok(())
    }

    // finalize after dispute period has elapsed
    pub fn finalize_resolution(ctx: Context<FinalizeResolution>) -> Result<()> {
        let event = &mut ctx.accounts.event;
        let clock = Clock::get()?;
        require!(event.status == EventStatus::PendingResolution, PredictionError::InvalidState);
        require!(event.dispute_end.is_some(), PredictionError::InvalidState);
        let dispute_end = event.dispute_end.unwrap();
        require!(clock.unix_timestamp >= dispute_end, PredictionError::DisputePeriodActive);
        // set resolved outcome
        let out = event.pending_outcome.ok_or(PredictionError::InvalidState)?;
        event.resolved_outcome = Some(out);
        event.status = EventStatus::Resolved;
        Ok(())
    }

    pub fn emergency_pause(ctx: Context<AdminOnly>) -> Result<()> {
        let factory = &mut ctx.accounts.factory;
        factory.paused = true;
        Ok(())
    }

    pub fn emergency_unpause(ctx: Context<AdminOnly>) -> Result<()> {
        let factory = &mut ctx.accounts.factory;
        factory.paused = false;
        Ok(())
    }

    pub fn redeem(ctx: Context<Redeem>) -> Result<()> {
        let event = &mut ctx.accounts.event;
        require!(event.status == EventStatus::Resolved, PredictionError::NotResolved);

        // determine winning side
        let (winning_mint, winning_total) = match event.resolved_outcome {
            Some(Outcome::Yes) => (event.yes_mint, event.total_yes),
            Some(Outcome::No) => (event.no_mint, event.total_no),
            None => return Err(error!(PredictionError::InvalidState)),
        };

        require!(winning_total > 0, PredictionError::InvalidState);

        // amount of outcome tokens the redeemer holds (from their token account)
        let user_tokens = ctx.accounts.redeemer_token_account.amount;
        require!(user_tokens > 0, PredictionError::InvalidState);

        // compute payout: proportional share of treasury_balance
        let payout_u128 = (user_tokens as u128)
            .checked_mul(event.treasury_balance as u128)
            .ok_or(PredictionError::MathError)?
            .checked_div(winning_total as u128)
            .ok_or(PredictionError::MathError)?;
        let payout = payout_u128 as u64;

        // burn user's outcome tokens
        let cpi_accounts = anchor_spl::token::Burn {
            mint: ctx.accounts.winning_mint.to_account_info(),
            from: ctx.accounts.redeemer_token_account.to_account_info(),
            authority: ctx.accounts.redeemer.to_account_info(),
        };
        let cpi_program = ctx.accounts.token_program.to_account_info();
        anchor_spl::token::burn(CpiContext::new(cpi_program, cpi_accounts), user_tokens)?;

        // transfer payout from event_treasury to redeemer_collateral_account signed by event authority PDA
        let seeds = &[b"event_authority", event.key().as_ref(), &[event.authority_bump]];
        let signer = &[&seeds[..]];

        let cpi_accounts_t = anchor_spl::token::Transfer {
            from: ctx.accounts.event_treasury.to_account_info(),
            to: ctx.accounts.redeemer_collateral_account.to_account_info(),
            authority: ctx.accounts.event_authority.to_account_info(),
        };
        let cpi_program_t = ctx.accounts.token_program.to_account_info();
        anchor_spl::token::transfer(
            CpiContext::new_with_signer(cpi_program_t, cpi_accounts_t, signer),
            payout,
        )?;

        // update accounting
        event.treasury_balance = event.treasury_balance.checked_sub(payout).ok_or(PredictionError::MathError)?;
        if event.resolved_outcome == Some(Outcome::Yes) {
            event.total_yes = event.total_yes.checked_sub(user_tokens).ok_or(PredictionError::MathError)?;
        } else {
            event.total_no = event.total_no.checked_sub(user_tokens).ok_or(PredictionError::MathError)?;
        }

        Ok(())
    }
}

#[derive(Accounts)]
pub struct InitializeFactory<'info> {
    #[account(init, payer = admin, space = 8 + Factory::MAX_SIZE)]
    pub factory: Account<'info, Factory>,
    #[account(mut)]
    pub admin: Signer<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct CreateEvent<'info> {
    #[account(mut)]
    pub factory: Account<'info, Factory>,
    #[account(init, payer = creator, space = 8 + Event::MAX_SIZE)]
    pub event: Account<'info, Event>,
    #[account(mut)]
    pub creator: Signer<'info>,
    /// CHECK: multisig account passed as resolver reference (must be initialized separately)
    pub resolver_multisig: UncheckedAccount<'info>,
    /// CHECK: yes mint account (will be created & initialized)
    #[account(mut)]
    pub yes_mint: UncheckedAccount<'info>,
    /// CHECK: no mint account (will be created & initialized)
    #[account(mut)]
    pub no_mint: UncheckedAccount<'info>,
    pub system_program: Program<'info, System>,
    pub token_program: Program<'info, Token>,
    pub rent: Sysvar<'info, Rent>,
}

#[derive(Accounts)]
pub struct BuyShares<'info> {
    #[account(mut)]
    pub event: Account<'info, Event>,
    #[account(mut)]
    pub factory: Account<'info, Factory>,
    #[account(mut)]
    pub buyer: Signer<'info>,
    #[account(mut)]
    pub buyer_token_account: Account<'info, TokenAccount>,
    #[account(mut)]
    pub event_treasury: Account<'info, TokenAccount>,
    /// CHECK: yes mint for event
    pub yes_mint: Account<'info, Mint>,
    /// CHECK: no mint for event
    pub no_mint: Account<'info, Mint>,
    /// Event authority PDA account (for signing mint operations)
    /// CHECK: PDA derived as ["event_authority", event.key(), bump]
    pub event_authority: UncheckedAccount<'info>,
    /// Buyer's token account for yes mint
    #[account(mut)]
    pub buyer_yes_token_account: Account<'info, TokenAccount>,
    /// Buyer's token account for no mint
    #[account(mut)]
    pub buyer_no_token_account: Account<'info, TokenAccount>,
    /// Position PDA for (event, buyer). Initialized if needed.
    #[account(init_if_needed, payer = buyer, space = 8 + Position::MAX_SIZE, seeds = [b"position", event.key().as_ref(), buyer.key().as_ref()], bump)]
    pub position: Account<'info, Position>,
    pub token_program: Program<'info, Token>,
    pub system_program: Program<'info, System>,
    pub rent: Sysvar<'info, Rent>,
}

#[derive(Accounts)]
pub struct ResolveEvent<'info> {
    #[account(mut, has_one = factory)]
    pub event: Account<'info, Event>,
    pub factory: Account<'info, Factory>,
    pub resolver: Signer<'info>,
}

#[derive(Accounts)]
pub struct Redeem<'info> {
    #[account(mut)]
    pub event: Account<'info, Event>,
    #[account(mut)]
    pub redeemer: Signer<'info>,
    #[account(mut)]
    pub redeemer_token_account: Account<'info, TokenAccount>,
    #[account(mut)]
    pub redeemer_collateral_account: Account<'info, TokenAccount>,
    #[account(mut)]
    pub event_treasury: Account<'info, TokenAccount>,
    /// CHECK: winning mint (must match event resolved outcome)
    pub winning_mint: Account<'info, Mint>,
    /// Event authority PDA (program-derived) used to sign treasury transfers
    /// CHECK: PDA derived as ["event_authority", event.key(), bump]
    pub event_authority: UncheckedAccount<'info>,
    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct InitializeMultisig<'info> {
    #[account(init, payer = payer, space = 8 + Multisig::MAX_SIZE)]
    pub multisig: Account<'info, Multisig>,
    #[account(mut)]
    pub payer: Signer<'info>,
    pub system_program: Program<'info, System>,
}

#[derive(Accounts)]
pub struct WithdrawCreator<'info> {
    #[account(mut)]
    pub event: Account<'info, Event>,
    #[account(mut)]
    pub creator: Signer<'info>,
    #[account(mut)]
    pub event_treasury: Account<'info, TokenAccount>,
    #[account(mut)]
    pub creator_collateral_account: Account<'info, TokenAccount>,
    /// CHECK: PDA
    pub event_authority: UncheckedAccount<'info>,
    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct WithdrawProtocol<'info> {
    #[account(mut)]
    pub factory: Account<'info, Factory>,
    #[account(mut)]
    pub event: Account<'info, Event>,
    #[account(mut)]
    pub admin: Signer<'info>,
    #[account(mut)]
    pub event_treasury: Account<'info, TokenAccount>,
    #[account(mut)]
    pub protocol_treasury: Account<'info, TokenAccount>,
    /// CHECK: PDA
    pub event_authority: UncheckedAccount<'info>,
    pub token_program: Program<'info, Token>,
}

#[derive(Accounts)]
pub struct VoteResolve<'info> {
    #[account(mut)]
    pub multisig: Account<'info, Multisig>,
    #[account(mut)]
    pub event: Account<'info, Event>,
    /// CHECK: owner must be one of multisig owners and must sign the tx
    pub owner: Signer<'info>,
}

#[derive(Accounts)]
pub struct FinalizeResolution<'info> {
    #[account(mut)]
    pub event: Account<'info, Event>,
}

#[derive(Accounts)]
pub struct AdminOnly<'info> {
    #[account(mut, has_one = admin)]
    pub factory: Account<'info, Factory>,
    pub admin: Signer<'info>,
}

#[account]
pub struct Multisig {
    pub owners: [Pubkey; 5],
    pub owner_count: u8,
    pub threshold: u8,
    pub votes_bitmap: u8,
    pub votes_count: u8,
}

impl Multisig {
    pub const MAX_SIZE: usize = 32*5 + 1 + 1 + 1 + 1; // owners + counts
}

#[account]
pub struct Position {
    pub owner: Pubkey,
    pub event: Pubkey,
    pub yes_shares: u64,
    pub no_shares: u64,
}

impl Position {
    pub const MAX_SIZE: usize = 32 + 32 + 8 + 8;
}

#[account]
pub struct Factory {
    pub admin: Pubkey,
    pub protocol_fee_bps: u16,
    pub paused: bool,
    pub event_count: u64,
}

impl Factory {
    pub const MAX_SIZE: usize = 32 + 2 + 1 + 8; // admin + fee + paused + count
}

#[account]
pub struct Event {
    pub factory: Pubkey,
    pub creator: Pubkey,
    pub metadata: String,
    pub resolution_time: i64,
    pub fee_bps: u16,
    pub status: EventStatus,
    pub total_yes: u64,
    pub total_no: u64,
    pub resolved_outcome: Option<Outcome>,
    pub resolution_source_hash: Option<[u8;32]>,
    // multisig resolver reference
    pub resolver_multisig: Pubkey,
    // dispute period in seconds
    pub dispute_period: i64,
    // pending resolution state
    pub pending_outcome: Option<Outcome>,
    pub resolution_proposed_time: Option<i64>,
    pub dispute_end: Option<i64>,
    // on-chain accounting
    pub treasury_balance: u64,
    pub protocol_fee_accrued: u64,
    pub creator_fee_accrued: u64,
    // outcome mints
    pub yes_mint: Pubkey,
    pub no_mint: Pubkey,
    // authority bump for mint PDA
    pub authority_bump: u8,
    // LMSR liquidity parameter scaled by 1e6 (b = lmsr_b_scaled / 1e6)
    pub lmsr_b_scaled: u64,
}

impl Event {
    // rough size estimate; increase as needed
    // factory + creator
    // metadata: allocate 512 bytes
    // resolution_time:8, fee:2, status:1
    // totals:16+16
    // resolved_outcome:1, resolution_source_hash:32
    // resolver_multisig:32, dispute_period:8
    // pending_outcome:1, resolution_proposed_time:8, dispute_end:8
    pub const MAX_SIZE: usize = 32 + 32 + (4 + 512) + 8 + 2 + 1 + 8 + 8 + 1 + 32 + 32 + 8 + 1 + 8 + 8 + 8 + 32 + 32 + 1 + 8;
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, PartialEq, Eq)]
pub enum EventStatus {
    Active,
    Resolved,
    Cancelled,
    Paused,
}

#[derive(AnchorSerialize, AnchorDeserialize, Clone, PartialEq, Eq)]
pub enum Outcome {
    Yes,
    No,
}

#[error_code]
pub enum PredictionError {
    #[msg("Invalid event state for this action")]
    InvalidState,
    #[msg("Event is not resolved yet")]
    NotResolved,
    #[msg("Invalid multisig parameters")]
    InvalidMultisig,
    #[msg("Resolution attempted before event resolution time")]
    TooEarlyToResolve,
    #[msg("Signer is not a multisig owner")]
    NotMultisigOwner,
    #[msg("Owner already voted")]
    AlreadyVoted,
    #[msg("Conflicting proposal from multisig owners")]
    ConflictingProposal,
    #[msg("Dispute period still active")]
    DisputePeriodActive,
    #[msg("Math overflow or underflow")]
    MathError,
    #[msg("Insufficient amount to buy any shares at current price")]
    InsufficientAmount,
}
