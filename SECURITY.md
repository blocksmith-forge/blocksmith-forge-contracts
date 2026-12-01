# Security Policy & Threat Model

## 1. Security Status

This codebase has undergone an internal code audit ([AUDIT.md](AUDIT.md)) and automated unit, integration, and property testing. It has **not** yet undergone an independent external third-party security audit. Do not deploy to Mainnet with real value without an external review.

## 2. Threat Model & Mitigations

| Threat | Mitigation in `amm_pool` |
| --- | --- |
| **Unauthorized pool initialization / fee manipulation** | `initialize` calls `admin.require_auth()` once; `set_fee_rate` requires `admin.require_auth()`, matches stored `Admin`, and caps fees at `MAX_FEE_BPS` (`1_000` bps / 10%). |
| **Reentrancy via custom SEP-41 tokens** | Strict Checks-Effects-Interactions (CEI) updates storage before `TokenClient::transfer`, combined with a `Temporary` storage `ReentrancyLock` and Soroban host re-entry protection. |
| **Integer overflow / underflow / division by zero** | All arithmetic uses `checked_add`, `checked_sub`, `checked_mul`, `checked_div` returning typed `ContractError::ArithmeticOverflow` / `DivisionByZero`. |
| **First-depositor LP share inflation attack** | `MINIMUM_LIQUIDITY` (`1_000`) shares are permanently locked in `lp_token_supply` on the first deposit. |
| **Withdrawal lock after price shifts** | `remove_liquidity` reduces tracked nominal basis (`total_liquidity`, `position.amount`) proportionally rather than subtracting raw withdrawn token sums. |
| **Instance storage exhaustion DoS** | Per-provider `LiquidityPosition` records are stored in `Persistent` storage (pruned at zero balance), keeping `Instance` storage bounded. |
| **Sandwich / price-slippage execution** | `swap_exact_tokens_for_tokens` enforces `amount_out >= amount_out_min`. |
| **Soroban state expiration** | State-mutating operations extend instance TTL (`172_800` -> `3_888_000` ledgers) and active provider persistent TTLs. |

## 3. Known Limitations & Trust Assumptions

1. **Single-Step Immutable Admin**: The `admin` set during `initialize` cannot be rotated or renounced. Key compromise or loss permanently affects `set_fee_rate`.
2. **Fee-on-Transfer / Rebasing Tokens Unsupported**: The pool assumes `TokenClient::transfer(from, to, amount)` delivers exactly `amount` without transfer taxes or rebasing. Fee-on-transfer tokens will cause reserve accounting to diverge from actual balances.
3. **No Slippage Minimums on `add_liquidity`**: `add_liquidity(provider, amount_a, amount_b)` preserves the current pool ratio up to `(amount_a, amount_b)` without separate `amount_a_min` / `amount_b_min` parameters; callers must rely on transaction simulation / authorization bounds or off-chain slippage checks if pool prices move rapidly before execution.
4. **No Native LP Token Contract**: LP shares are tracked in contract `Persistent` storage under `LiquidityProvider(Address)` and are non-transferable.
5. **No Duplicate-Pair Registry**: Deploying multiple pools for the same `(token_a, token_b)` or `(token_b, token_a)` pair is not prevented at the single-pool level (requires a factory contract).
6. **MEV / Sandwich Risk**: Configurable swap fees do not prevent front-running or sandwich attacks; traders must supply tight `amount_out_min` bounds.

## 4. Responsible Disclosure

If you discover a security vulnerability, **do not open a public GitHub issue**.

Please report vulnerabilities privately to the maintainers:

- **Email**: `aesdecodes@blocksmith-forge.com`
- **Include**: Affected contract/function, reproduction steps or PoC test, impact assessment, and any suggested remediation.

We aim to acknowledge receipt within **48 hours** and provide an initial assessment within **5 business days**.
