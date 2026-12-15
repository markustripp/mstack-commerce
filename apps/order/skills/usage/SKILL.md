---
name: usage
description: Working with commerce order
---

- `order_report` (Read): Aggregate quantities per SKU for an optional Austrian order date YYYY-MM-DD. No customer data.
- `order_reconcile` (Admin): Read back recent Shopify orders and reconcile missed events. Up to 60 days.

Use read tools first. Confirm the intended scope before a write. Never include personal data or credentials in tool arguments.
