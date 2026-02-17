# Security Best Practices Audit — GuardRail (2026-02-11)

## Executive Summary
Scope covered the JavaScript/TypeScript surfaces (Next.js console, API gateway proxy layer, policy engine HTTP surface). Overall codebase is early-stage and functional, but several security hardening gaps remain around browser auth token handling, overly broad CORS, and missing baseline security headers/CSP. Addressing these will reduce cross-origin abuse risk and limit impact of any client-side XSS.

## Findings

### F1 (High) – CORS wide open on public API surface

- **Location:** `backend/api-gateway/src/main.rs` lines 885-893 (`CorsLayer::new().allow_origin(Any)`).
- **Evidence:** CORS allowlist set to `Any` for all protected routes.
- **Impact:** If browser-based tokens/API keys are ever present, any origin can issue cross-site requests to the API; future cookie-based auth would be immediately exposed to CSRF-like abuse. It also increases phishing surface for credentialed browser extensions.
- **Fix:** Replace `Any` with an explicit allowlist (e.g., `https://console.guardrail.dev`, staging domains), keep credentials off unless required, and enforce strict methods/headers. Consider terminating CORS at the edge (Cloudflare) with the same allowlist.

### F2 (High) – Policy engine CORS permissive

- **Location:** `backend/policy-engine/src/main.rs` lines 1113-1119 (`CorsLayer::permissive()`).
- **Evidence:** Policy engine API directly allows any origin.
- **Impact:** Similar to F1; if policy engine is ever exposed or fronted directly (bypassing gateway) the surface is open to cross-origin requests; also undermines defense-in-depth if gateway is misconfigured.
- **Fix:** Mirror gateway change: restrict origins to console/staging domains and only expose required methods/headers.

### F3 (Medium) – Auth token persisted in `localStorage`

- **Location:** `frontend/lib/api.ts` lines 24-35, 91-98 (`localStorage.setItem/getItem('guardrail_token')`).
- **Impact:** Any successful XSS in the console can exfiltrate bearer tokens, enabling full API takeover for that user. LocalStorage is also included in browser extension context.
- **Fix:** Prefer HttpOnly, Secure, SameSite cookies set by the API gateway/identity service; or store access tokens in memory with short-lived access + refresh token rotation. At minimum, add a strict Content Security Policy (see F4) and avoid rendering untrusted HTML.

### F4 (Medium) – Missing baseline security headers / CSP on Next.js console

- **Location:** `frontend/next.config.js` lines 1-7 (no `headers()` override or middleware setting CSP/XFO/etc.).
- **Impact:** Default headers leave the app without clickjacking defense and without CSP to contain potential XSS. In combination with F3, lack of CSP increases token-theft risk.
- **Fix:** Add global headers in `next.config.js` (or middleware) for production: `Content-Security-Policy` (default-src 'self'; frame-ancestors 'none'; object-src 'none'; base-uri 'self'; upgrade-insecure-requests), `X-Content-Type-Options: nosniff`, `Referrer-Policy: no-referrer`, `Cross-Origin-Opener-Policy: same-origin`, `Cross-Origin-Embedder-Policy: require-corp` if compatible, and `Strict-Transport-Security` at the edge (not in app). Ensure CSP accommodates required third-party scripts/fonts.

## Recommendations (next steps)
1) Tighten CORS in both gateway and policy-engine to explicit allowlists; deploy and verify preflight behavior from console host.
2) Move auth to HttpOnly cookies (or memory + refresh) and plan CSP rollout to reduce XSS blast radius.
3) Add global security headers via `next.config.js`/middleware and mirror at the reverse proxy/Cloudflare.
4) After these changes, rerun smoke tests and a dependency audit (`npm audit`, `cargo audit`) for supply-chain issues.

Report generated: 2026-02-11.
