# money-rs

Exact decimal money arithmetic with currency-aware rounding and lossless allocation.

`money-rs` stores every amount as a signed integer count of minor units (cents,
pennies, fils) alongside a `Currency` that fixes the number of decimal places.
Integer storage means addition, subtraction and integer scaling are always exact:
the `0.1 + 0.2 != 0.3` drift of binary floating point cannot happen. When an
operation produces a fractional minor unit, rounding is explicit and defaults to
banker's rounding (round half to even). Splitting a total across recipients uses the
largest-remainder method, so the parts always add back up to the original to the last
cent.

## Install

Add the crate to your `Cargo.toml`:

```toml
[dependencies]
money-rs = { path = "./money-rs" }
```

## Usage

```rust
use money_rs::{Money, Currency, Rounding};

// Build from major and minor parts: $19.99
let price = Money::from_major_minor(19, 99, Currency::USD).unwrap();

// Apply an 8.25% tax with banker's rounding.
let tax = price.mul_round(0.0825, Rounding::HalfEven);
assert_eq!(tax.to_string(), "$1.65");

// Exact addition, no floating-point drift.
let total = price.add(&tax).unwrap();
assert_eq!(total.to_string(), "$21.64");

// Split a dollar three ways with no lost cents.
let parts = Money::from_minor(100, Currency::USD).allocate_evenly(3);
let amounts: Vec<i64> = parts.iter().map(|m| m.minor_units()).collect();
assert_eq!(amounts, vec![34, 33, 33]);

// Weighted split, for example a 3:7 revenue share of $10.00.
let share = Money::from_minor(1000, Currency::USD).allocate(&[3, 7]);
assert_eq!(share[0].to_string(), "$3.00");
assert_eq!(share[1].to_string(), "$7.00");
```

## What it speaks

- Minor-unit integer representation, the same model used by ledgers and payment
  rails: amounts are whole counts of the smallest divisible unit of a currency.
- Per-currency decimal exponents: USD/EUR/GBP at 2 places, JPY at 0, BHD at 3, plus
  any custom currency you define with `Currency::new`.
- Rounding modes: `HalfEven` (banker's, the default), `HalfUp`, `Floor`, `Ceil`,
  `Truncate`.
- Largest-remainder allocation for splitting totals and ratios without rounding loss.

## Rounding modes at a glance

| Mode       | 2.5 | 3.5 | -2.5 |
| ---------- | --- | --- | ---- |
| HalfEven   | 2   | 4   | -2   |
| HalfUp     | 3   | 4   | -3   |
| Floor      | 2   | 3   | -3   |
| Ceil       | 3   | 4   | -2   |
| Truncate   | 2   | 3   | -2   |

## Test

```bash
cargo test
```

## Agent interface

For AI agents and automation: these semantics are exposed as the
`money_allocate` and `money_apply_rate` tools in
[maxed-mcp](https://github.com/maxed-oss/maxed-mcp), which mirror this crate
exactly (integer minor units, largest-remainder allocation, banker's rounding).
See [AGENT.md](AGENT.md) and [llms.txt](llms.txt) for the tool mapping.

## License

Licensed under either of MIT or Apache-2.0 at your option.
