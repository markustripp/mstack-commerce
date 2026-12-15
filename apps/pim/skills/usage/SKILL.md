---
name: usage
description: Working with commerce pim
---

- `pim_catalog` (Read): Search by SKU, title or ID. Inspect readiness, corporate and published online categories, and latest Shopify result.
- `pim_edit` (Write): Edit draft room image, name or assigned categories. Use an empty room to remove it. Does not publish.
- `pim_release` (Admin): Approve and queue this complete product or withdraw it. Retry by submitting the desired state again.
- `pim_category` (Admin): Publish a category label or parent change. Recursively refresh affected product tags.

Use read tools first. Confirm the intended scope before a write. Never include personal data or credentials in tool arguments.
