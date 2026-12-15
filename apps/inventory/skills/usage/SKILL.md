---
name: usage
description: Working with commerce inventory
---

- `inventory_stock` (Read): Read demo stock and active reservations per SKU in Salzburg and Wien.
- `inventory_reserve` (Write): Reserve available demo units for ten minutes. Supply a unique request ID. Not a checkout commitment.
- `inventory_release` (Write): Release a reservation by request ID. Repeated releases have no effect.

Use read tools first. Confirm the intended scope before a write. Never include personal data or credentials in tool arguments.
