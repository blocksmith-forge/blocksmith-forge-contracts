# Event Schemas and Indexer Guide

This document describes every on-chain event emitted by the Blocksmith Forge AMM
pool contract (`contracts/amm_pool`) and provides a minimal indexer example
showing how to ingest them from the Stellar network.

## Event Overview

All events are published via Soroban's `env.events().publish()` with a
`(symbol, ...topics)` topic tuple and a JSON-serializable event body. Topics are
indexed and searchable; the body carries the full payload.

| Event | Topic symbol | Topics | Body | Emitted when |
|-------|-------------|--------|------|--------------|
| `init` | `init` | `(admin, token_a, token_b)` | `InitializedEvent` | Pool initialized |
| `fee_upd` | `fee_upd` | `(admin)` | `FeeRateUpdatedEvent` | Swap fee rate changed |
| `adm_prop` | `adm_prop` | `(admin, new_admin)` | `AdminEvent` (`proposed=true`) | Admin transfer proposed |
| `adm_acc` | `adm_acc` | `(admin, new_admin)` | `AdminEvent` (`proposed=false`) | Admin transfer accepted |
| `pause` | `pause` | `(admin)` | `PauseEvent` | Pool paused/resumed |
| `liq_add` | `liq_add` | `(provider)` | `LiquidityEvent` (`is_add=true`) | Liquidity added |
| `liq_rem` | `liq_rem` | `(provider)` | `LiquidityEvent` (`is_add=false`) | Liquidity removed |
| `swap` | `swap` | `(trader, token_in, token_out)` | `SwapEvent` | Token swap executed |

## Event Payload Schemas

### `InitializedEvent` — pool initialization

Emitted by [`emit_initialized`](./contracts/amm_pool/src/events.rs).

| Field | Type | Description |
|-------|------|-------------|
| `token_a` | `Address` | Token A address in the pool pair |
| `token_b` | `Address` | Token B address in the pool pair |
| `admin` | `Address` | Pool administrator |
| `fee_rate` | `u32` | Initial swap fee rate in basis points |

Example body:
```json
{
  "token_a": "CDLZFC3SYJYDZT7K67VZ75HPJVIEUVNIXF47ZG2FB2RMQQVU2HHGCYSC",
  "token_b": "CBECJ5JYFLYQZQWZMFIIWOJHTBLXEWQOGXFVN5BPOVQTQFSXJPWBBV6",
  "admin": "GBY...ADMIN",
  "fee_rate": 30
}
```

### `FeeRateUpdatedEvent` — fee rate change

Emitted by [`emit_fee_rate_updated`](./contracts/amm_pool/src/events.rs).

| Field | Type | Description |
|-------|------|-------------|
| `admin` | `Address` | Administrator authorizing the change |
| `old_fee_rate` | `u32` | Previous fee rate in basis points |
| `new_fee_rate` | `u32` | New fee rate in basis points |

### `AdminEvent` — admin transfer proposal / acceptance

Emitted by [`emit_admin_event`](./contracts/amm_pool/src/events.rs).

| Field | Type | Description |
|-------|------|-------------|
| `admin` | `Address` | Current administrator |
| `new_admin` | `Address` | Proposed or newly accepted administrator |
| `proposed` | `bool` | `true` = proposal, `false` = acceptance |

Topic is `adm_prop` when `proposed=true`, `adm_acc` when `proposed=false`.

### `PauseEvent` — pool pause / resume

Emitted by [`emit_pause_event`](./contracts/amm_pool/src/events.rs).

| Field | Type | Description |
|-------|------|-------------|
| `admin` | `Address` | Administrator authorizing the change |
| `paused` | `bool` | Whether the pool is paused after this change |

### `LiquidityEvent` — liquidity add / remove

Emitted by [`emit_liquidity`](./contracts/amm_pool/src/events.rs).

| Field | Type | Description |
|-------|------|-------------|
| `provider` | `Address` | Liquidity provider address |
| `token_a_amount` | `i128` | Amount of token A deposited/withdrawn |
| `token_b_amount` | `i128` | Amount of token B deposited/withdrawn |
| `lp_tokens` | `i128` | LP shares minted (add) or burned (remove) |
| `is_add` | `bool` | `true` for addition, `false` for removal |

Topic is `liq_add` when `is_add=true`, `liq_rem` when `is_add=false`.

### `SwapEvent` — token swap

Emitted by [`emit_swap`](./contracts/amm_pool/src/events.rs).

| Field | Type | Description |
|-------|------|-------------|
| `trader` | `Address` | Address executing the swap |
| `token_in` | `Address` | Token transferred into the pool |
| `amount_in` | `i128` | Gross amount of `token_in` from the trader |
| `token_out` | `Address` | Token transferred out to the trader |
| `amount_out` | `i128` | Amount of `token_out` received by the trader |

## Minimal Indexer Example

The following Python example uses the Stellar SDK (`stellar-sdk`) to fetch
contract events for a deployed AMM pool and print them in a normalized form.

```python
from stellar_sdk import AioHttpClient, AsyncHorizonClient, Contract
from stellar_sdk.xdr import (
    ContractEvent,
    ContractEventType,
    LedgerEntryChange,
    LedgerEntryType,
    ScVal,
    ScVec,
    ScMapEntry,
    String,
    Address,
    Uint32,
    Uint64,
    Int128,
    Boolean,
)
import asyncio
import json

# Replace with your deployed pool contract id and a Horizon URL.
POOL_CONTRACT_ID = "C...POOL"
HORIZON_URL = "https://horizon-testnet.stellar.org"


def decode_event_body(body_scval: ScVal) -> dict:
    """Best-effort decode of a Soroban event body ScVal into a Python dict."""
    # Simplified: handle map-type event bodies.
    if body_scval.type == ScMapEntry:
        result = {}
        for entry in body_scval.map_value:
            key = entry.key.to_string() if isinstance(entry.key, String) else str(entry.key)
            val = entry.val
            if isinstance(val, Uint32):
                result[key] = val.uint32
            elif isinstance(val, Uint64):
                result[key] = val.uint64
            elif isinstance(val, Int128):
                result[key] = int(val.int128)
            elif isinstance(val, Address):
                result[key] = str(val.address)
            elif isinstance(val, Boolean):
                result[key] = bool(val.boolean)
            else:
                result[key] = str(val)
        return result
    return {"raw": str(body_scval)}


async def index_pool_events():
    client = AsyncHorizonClient(AioHttpClient(), HORIZON_URL)

    # Fetch events for the pool contract, newest first.
    events = client.events().for_contract(POOL_CONTRACT_ID).limit(10).execute()

    for record in events.records:
        print(json.dumps({
            "ledger": record.ledger,
            "transaction_hash": record.transaction_hash,
            "event_type": str(record.type),
            "topics": [str(t) for t in record.topics],
            "body": decode_event_body(record.body),
        }, indent=2))


if __name__ == "__main__":
    asyncio.run(index_pool_events())
```

Install the SDK:
```bash
pip install stellar-sdk
```

### What to index

For a production indexer, filter by topic symbol to handle each event type:

- `init` → record pool creation (tokens, admin, initial fee)
- `fee_upd` → update pool fee rate history
- `adm_prop` / `adm_acc` → track admin transfer lifecycle
- `pause` → track pool pause state for circuit-breaker monitoring
- `liq_add` / `liq_rem` → update provider positions and pool reserves
- `swap` → record swap volume, fees, and trader activity

Store the `ledger` sequence and `transaction_hash` with each event so you can
replay or reconcile against the ledger.

## Reading Events from an Existing Deployment

Use `stellar contract invoke` to read current pool state (not events — events are
read from ledger history via Horizon or a custom indexer):

```bash
stellar contract invoke \
  --id $POOL_CONTRACT_ID \
  --network testnet \
  -- get_pool_info
```

This returns the current `PoolInfo` but not historical events. For event history,
use the indexer pattern above or a dedicated Stellar event indexer service.
