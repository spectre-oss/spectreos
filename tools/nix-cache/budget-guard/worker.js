/**
 * SpectreOS R2 Strict Budget Guard (Cloudflare Worker — Free Tier $0/mo)
 *
 * Enforces a strict €20/month hard cap (conservative $20 USD cutoff ≈ €18.20 so
 * EUR/USD fluctuations can never push monthly R2 spend past €20) alongside
 * Cloudflare's native $10 (~€9.10) alert and $20 (~€18.20) webhook policies.
 *
 * When month-to-date estimated R2 spend >= HARD_LIMIT_USD ($20) OR Cloudflare's
 * $20 billing_budget_alert webhook fires:
 *   1. Disables custom domain `cache.spectre.foo` on `spectreos-nix-cache` (stops Class B reads).
 *   2. Ensures `r2.dev` managed public access is disabled.
 *   3. Disables all other active R2 Account API Tokens (stops S3 Class A/B writes & reads).
 *   4. Writes `_meta/budget-killed.json` to the bucket so `spectre-nix-cache push` aborts immediately.
 */

const CF_API = "https://api.cloudflare.com/client/v4";
const KILL_MARKER_KEY = "_meta/budget-killed.json";

// Official Cloudflare R2 Standard pricing (USD)
const FREE_STORAGE_GB = 10;
const PRICE_PER_GB_MONTH = 0.015;
const FREE_CLASS_A_OPS = 1_000_000;
const PRICE_PER_MILLION_CLASS_A = 4.50;
const FREE_CLASS_B_OPS = 10_000_000;
const PRICE_PER_MILLION_CLASS_B = 0.36;

// Actions billed as Class B or Free ($0); everything else is conservatively counted as Class A.
const CLASS_B_ACTIONS = new Set([
  "HeadBucket",
  "HeadObject",
  "GetObject",
  "UsageSummary",
  "GetBucketEncryption",
  "GetBucketLocation",
  "GetBucketCors",
  "GetBucketLifecycleConfiguration",
  "GetBucketNotification",
]);

const FREE_ACTIONS = new Set([
  "DeleteObject",
  "DeleteObjects",
  "DeleteBucket",
  "AbortMultipartUpload",
]);

function constantTimeEqual(a, b) {
  if (typeof a !== "string" || typeof b !== "string") return false;
  const enc = new TextEncoder();
  const ab = enc.encode(a);
  const bb = enc.encode(b);
  if (ab.length !== bb.length) return false;
  let diff = 0;
  for (let i = 0; i < ab.length; i++) {
    diff |= ab[i] ^ bb[i];
  }
  return diff === 0;
}

async function cfRequest(env, path, init = {}) {
  const res = await fetch(`${CF_API}${path}`, {
    ...init,
    headers: {
      Authorization: `Bearer ${env.CF_API_TOKEN}`,
      "Content-Type": "application/json",
      ...(init.headers || {}),
    },
  });
  const text = await res.text();
  let json;
  try {
    json = JSON.parse(text);
  } catch {
    throw new Error(`Cloudflare ${path} HTTP ${res.status}: ${text.slice(0, 300)}`);
  }
  if (!res.ok) {
    throw new Error(`Cloudflare ${path} HTTP ${res.status}: ${JSON.stringify(json.errors || json)}`);
  }
  return json;
}

async function computeMonthlyR2Usage(env) {
  const now = new Date();
  const monthStart = new Date(Date.UTC(now.getUTCFullYear(), now.getUTCMonth(), 1, 0, 0, 0));

  // 1. GraphQL month-to-date operations + peak storage
  const gql = `query($acct: String!, $start: Time!, $end: Time!) {
    viewer {
      accounts(filter: { accountTag: $acct }) {
        r2OperationsAdaptiveGroups(limit: 1000, filter: { datetime_geq: $start, datetime_leq: $end }) {
          dimensions { actionType bucketName }
          sum { requests }
        }
        r2StorageAdaptiveGroups(limit: 100, filter: { datetime_geq: $start, datetime_leq: $end }) {
          dimensions { bucketName }
          max { payloadSize metadataSize objectCount }
        }
      }
    }
  }`;

  const gqlResp = await cfRequest(env, "/graphql", {
    method: "POST",
    body: JSON.stringify({
      query: gql,
      variables: {
        acct: env.ACCOUNT_ID,
        start: monthStart.toISOString(),
        end: now.toISOString(),
      },
    }),
  });
  if (gqlResp.errors && gqlResp.errors.length > 0) {
    throw new Error(`GraphQL error: ${JSON.stringify(gqlResp.errors)}`);
  }

  const acctData = gqlResp.data?.viewer?.accounts?.[0] || {};
  let classAOps = 0;
  let classBOps = 0;
  let freeOps = 0;

  for (const row of acctData.r2OperationsAdaptiveGroups || []) {
    const action = row.dimensions?.actionType || "";
    const reqs = Number(row.sum?.requests || 0);
    if (FREE_ACTIONS.has(action)) {
      freeOps += reqs;
    } else if (CLASS_B_ACTIONS.has(action)) {
      classBOps += reqs;
    } else {
      classAOps += reqs;
    }
  }

  let gqlStorageBytes = 0;
  for (const row of acctData.r2StorageAdaptiveGroups || []) {
    gqlStorageBytes += Number(row.max?.payloadSize || 0) + Number(row.max?.metadataSize || 0);
  }

  // 2. Account-level current R2 metrics (live storage snapshot)
  let metricsStorageBytes = 0;
  try {
    const m = await cfRequest(env, `/accounts/${env.ACCOUNT_ID}/r2/metrics`, { method: "GET" });
    const std = m.result?.standard;
    const ia = m.result?.infrequentAccess;
    for (const tier of [std, ia]) {
      for (const phase of [tier?.published, tier?.uploaded]) {
        if (phase) {
          metricsStorageBytes += Number(phase.payloadSize || 0) + Number(phase.metadataSize || 0);
        }
      }
    }
  } catch (err) {
    // Non-fatal; GraphQL storage still protects us.
    console.warn("r2/metrics read failed:", String(err));
  }

  const storageBytes = Math.max(gqlStorageBytes, metricsStorageBytes);
  const storageGB = storageBytes / 1e9;

  // Conservative full-month projected storage cost + actual month-to-date Class A/B costs
  const storageUSD = Math.max(0, storageGB - FREE_STORAGE_GB) * PRICE_PER_GB_MONTH;
  const classAUSD = Math.max(0, classAOps - FREE_CLASS_A_OPS) * (PRICE_PER_MILLION_CLASS_A / 1_000_000);
  const classBUSD = Math.max(0, classBOps - FREE_CLASS_B_OPS) * (PRICE_PER_MILLION_CLASS_B / 1_000_000);
  const totalUSD = storageUSD + classAUSD + classBUSD;

  return {
    month: monthStart.toISOString().slice(0, 7),
    checked_at: now.toISOString(),
    storage_bytes: storageBytes,
    storage_gb: Number(storageGB.toFixed(4)),
    class_a_ops: classAOps,
    class_b_ops: classBOps,
    free_ops: freeOps,
    estimated_usd: {
      storage: Number(storageUSD.toFixed(4)),
      class_a: Number(classAUSD.toFixed(4)),
      class_b: Number(classBUSD.toFixed(4)),
      total: Number(totalUSD.toFixed(4)),
    },
    limits_usd: {
      alert: Number(env.ALERT_LIMIT_USD || 10),
      hard_kill: Number(env.HARD_LIMIT_USD || 20),
    },
  };
}

function isR2Token(token) {
  for (const p of token.policies || []) {
    for (const pg of p.permission_groups || []) {
      if (/\br2\b/i.test(pg.name || "")) return true;
    }
    for (const resKey of Object.keys(p.resources || {})) {
      if (/r2/i.test(resKey)) return true;
    }
  }
  return false;
}

async function executeKillSwitch(env, reason, details) {
  const actions = [];

  // 1. Disable custom domain `cache.spectre.foo` on the R2 bucket (stops all public downloads immediately)
  try {
    await cfRequest(
      env,
      `/accounts/${env.ACCOUNT_ID}/r2/buckets/${env.BUCKET_NAME}/domains/custom/${env.CUSTOM_DOMAIN}`,
      { method: "PUT", body: JSON.stringify({ enabled: false }) }
    );
    actions.push(`disabled custom domain ${env.CUSTOM_DOMAIN}`);
  } catch (err) {
    actions.push(`custom domain disable error: ${String(err)}`);
  }

  // 2. Ensure r2.dev managed public domain stays disabled
  try {
    await cfRequest(
      env,
      `/accounts/${env.ACCOUNT_ID}/r2/buckets/${env.BUCKET_NAME}/domains/managed`,
      { method: "PUT", body: JSON.stringify({ enabled: false }) }
    );
    actions.push("ensured r2.dev managed domain disabled");
  } catch (err) {
    actions.push(`managed domain disable error: ${String(err)}`);
  }

  // 3. Disable all other active Account R2 API tokens (stops S3 PUT/LIST/GET writes & reads)
  try {
    const listed = await cfRequest(env, `/accounts/${env.ACCOUNT_ID}/tokens?per_page=100`, {
      method: "GET",
    });
    for (const tok of listed.result || []) {
      if (tok.id === env.SELF_TOKEN_ID) continue;
      if (tok.status !== "active") continue;
      if (!isR2Token(tok)) continue;
      await cfRequest(env, `/accounts/${env.ACCOUNT_ID}/tokens/${tok.id}`, {
        method: "PUT",
        body: JSON.stringify({
          name: tok.name,
          policies: tok.policies,
          status: "disabled",
        }),
      });
      actions.push(`disabled R2 API token ${tok.id} (${tok.name})`);
    }
  } catch (err) {
    actions.push(`token disable error: ${String(err)}`);
  }

  // 4. Write kill-switch marker into R2 so `spectre-nix-cache push` aborts immediately
  const marker = {
    killed: true,
    reason,
    killed_at: new Date().toISOString(),
    hard_limit_usd: Number(env.HARD_LIMIT_USD || 20),
    details,
    actions,
  };
  try {
    await env.R2.put(KILL_MARKER_KEY, JSON.stringify(marker, null, 2) + "\n", {
      httpMetadata: { contentType: "application/json", cacheControl: "no-store" },
    });
    actions.push(`wrote ${KILL_MARKER_KEY}`);
  } catch (err) {
    actions.push(`marker write error: ${String(err)}`);
  }

  console.error("R2 BUDGET KILL-SWITCH EXECUTED:", JSON.stringify(marker));
  return marker;
}

export default {
  async scheduled(_controller, env, _ctx) {
    const usage = await computeMonthlyR2Usage(env);
    const hardLimit = Number(env.HARD_LIMIT_USD || 20);
    if (usage.estimated_usd.total >= hardLimit) {
      await executeKillSwitch(env, "cron_r2_spend_limit_reached", usage);
    } else if (usage.estimated_usd.total >= Number(env.ALERT_LIMIT_USD || 10)) {
      console.warn("R2 BUDGET WARNING (>= $10 USD):", JSON.stringify(usage));
    }
  },

  async fetch(request, env, _ctx) {
    const url = new URL(request.url);

    if (request.method === "GET" && url.pathname === "/health") {
      return Response.json({
        ok: true,
        service: "r2-budget-guard",
        bucket: env.BUCKET_NAME,
        custom_domain: env.CUSTOM_DOMAIN,
        alert_limit_usd: Number(env.ALERT_LIMIT_USD || 10),
        hard_limit_usd: Number(env.HARD_LIMIT_USD || 20),
      });
    }

    const auth = request.headers.get("cf-webhook-auth") || "";
    if (!constantTimeEqual(auth, env.WEBHOOK_SECRET || "")) {
      return new Response("unauthorized", { status: 401 });
    }

    if (request.method === "GET" && url.pathname === "/status") {
      const usage = await computeMonthlyR2Usage(env);
      const markerObj = await env.R2.get(KILL_MARKER_KEY);
      const killed = markerObj ? await markerObj.json() : null;
      return Response.json({
        ok: true,
        killed: Boolean(killed),
        kill_marker: killed,
        usage,
      });
    }

    if (request.method === "POST" && url.pathname === "/webhook") {
      let body = {};
      try {
        body = await request.json();
      } catch {
        return new Response("invalid json", { status: 400 });
      }

      const text = String(body.text || "");
      // Cloudflare sends a verification ping when creating/testing a webhook destination.
      if (text.includes("Hello World! This is a test message")) {
        return Response.json({ ok: true, test_acknowledged: true });
      }

      // Only trigger kill-switch on the $20 kill policy (ignore any non-kill alert if ever attached).
      const policyName = String(body.policy_name || body.name || "");
      const alertType = String(body.alert_type || "");
      const isKillAlert =
        alertType === "billing_budget_alert" ||
        /kill|20/i.test(policyName) ||
        /20/.test(text);

      if (!isKillAlert) {
        return Response.json({ ok: true, ignored: true, policy_name: policyName });
      }

      let usage = null;
      try {
        usage = await computeMonthlyR2Usage(env);
      } catch (err) {
        usage = { error: String(err) };
      }
      const result = await executeKillSwitch(env, "cloudflare_billing_webhook_20usd", {
        webhook_policy: policyName,
        alert_type: alertType,
        usage,
      });
      return Response.json({ ok: true, killed: true, result });
    }

    return new Response("not found", { status: 404 });
  },
};
