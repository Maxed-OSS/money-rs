# money-rs for agents

`money-rs` is a Rust library for exact decimal money arithmetic. Amounts are a
signed integer count of minor units (cents), so floating-point drift cannot
happen; rounding is explicit (banker's rounding by default) and allocation is
lossless (largest-remainder method, parts always sum back to the original).

## How agents use it

An agent reaches these semantics through two [maxed-mcp](https://github.com/maxed-oss/maxed-mcp)
tools, which mirror money-rs exactly (same integer-minor-unit model, same
largest-remainder allocation, same rounding modes) so the answer is identical
whether called from Rust or over MCP:

- `money_allocate(minor_units, currency, ratios?|parts?, exponent?)`
  Split with no lost minor units. Returns each part as
  `{minor_units, currency, exponent, formatted}` plus a `sum_check`.
- `money_apply_rate(minor_units, currency, rate, rounding?, exponent?)`
  Multiply by a rate (tax/tip/share) and round to whole minor units.
  `rounding`: `half_even` (default), `half_up`, `floor`, `ceil`, `truncate`.

Currencies: `USD`, `EUR`, `GBP`, `JPY` (0 decimals), `BHD` (3 decimals), or any
code plus an explicit `exponent` for a custom/crypto currency.

## Rust API (canonical)

```rust
use money_rs::{Money, Currency, Rounding};

let price = Money::from_major_minor(19, 99, Currency::USD)?;      // $19.99
let tax = price.mul_round(0.0825, Rounding::HalfEven);            // $1.65
let parts = Money::from_minor(100, Currency::USD).allocate_evenly(3); // 34,33,33
let split = Money::from_minor(1000, Currency::USD).allocate(&[3, 7]); // 300,700
```

Key methods: `from_minor`, `from_major_minor`, `add`, `sub`, `mul_int`,
`mul_round`, `allocate`, `allocate_evenly`, `to_string`. Determinism: identical
inputs give identical outputs; tie-breaking in allocation goes to the lower index.

## Build / test

`cargo build`, `cargo test`.
