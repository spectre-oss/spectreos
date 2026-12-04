# R2 Strict Budget Guard (`r2-budget-guard`)

Cloudflare R2 does not offer a native hard spend cap (`usage_block` spend policies currently cover Workers and Durable Objects only). To enforce a **strict €20/month ceiling** (alert at €10, hard cut-off at €20) at **$0/month** on Cloudflare Workers Free Tier, `r2-budget-guard` pairs:

1. **Cloudflare Native Billing Budget Alerts** (billed in USD; `1 EUR ≈ $1.10 USD`, so USD thresholds are strictly conservative in EUR):
   - **`$10 USD` (~€9.10)**: emails `casperspectre1@gmail.com`.
   - **`$20 USD` (~€18.20 — strictly ≤ €20 even at 1:1 parity)**: emails `casperspectre1@gmail.com` **and** fires an authenticated webhook to `https://r2-budget-guard.spectre.foo/webhook`.
2. **15-minute Cron Trigger (`*/15 * * * *`)** inside [`worker.js`](worker.js):
   - Queries Cloudflare GraphQL (`r2OperationsAdaptiveGroups` + `r2StorageAdaptiveGroups`) and `/r2/metrics` for live month-to-date Class A ops, Class B ops, and peak storage bytes.
   - Projects conservative full-month USD spend (`storage + classA + classB`).
3. **Hard Kill-Switch at `$20 USD` (strictly ≤ €20)**:
   - Disables `https://cache.spectre.foo` on bucket `spectreos-nix-cache` (`enabled: false`) → stops all public Class B reads immediately.
   - Ensures `r2.dev` stays disabled.
   - Disables all other active Account R2 API tokens → stops all external S3 `PUT`/`LIST`/`GET` traffic.
   - Writes `_meta/budget-killed.json` into `spectreos-nix-cache` → `spectre-nix-cache push` aborts immediately.
4. **Local upload guard in `tools/nix-cache`**:
   - Refuses `push` if `_meta/budget-killed.json` exists in R2.
   - Enforces `cache.max_storage_gb` (default `1100` GB ≈ `$16.35/mo` < €20) before uploading new layers.

## Recovery (after a kill-switch trip, e.g. next billing cycle)

1. Free space if storage caused the trip (re-enable your R2 S3 token temporarily in Cloudflare Dashboard → **Manage Account → Account API Tokens** and run `./dist/spectre-nix-cache retire ... && ./dist/spectre-nix-cache gc --grace-days 0`).
2. Delete `_meta/budget-killed.json` from bucket `spectreos-nix-cache`.
3. Re-enable custom domain `cache.spectre.foo` on bucket `spectreos-nix-cache` (Cloudflare Dashboard → **R2 → spectreos-nix-cache → Settings → Custom Domains**).
