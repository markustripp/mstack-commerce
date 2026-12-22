# Commerce apps

- Start UI ideas with Vite, React, shadcn/ui and mock data. Keep experiments local.
- On submission, create a branch such as `app/assortment-analysis` and a PR. Keep each app under `apps/<slug>` with its own lockfiles. Never commit credentials or personal data.
- Use mstack for new services with PostgreSQL 19 (`DATABASE_URL`, explicit `--migrate` with the migration URL, least-privilege runtime role, no SQLx build-time database env). Keep database work inside transactions and external actions outside retries. Use the outbox for deliveries. Keep kit versions in `mstack.json` in sync.
- Run `scripts/check.sh <slug>` with `TEST_DATABASE_URL` set to a disposable PostgreSQL 19 database. Exercise real roles and denial paths in the isolated stack. Use synthetic data. Never run mutation tests on a live shop.
- Follow [the review and release process](docs/BETRIEB.md). A merge, a deployment and publishing an app in the Hub are separate decisions. Keep changes to shared infrastructure in the upstream projects.
