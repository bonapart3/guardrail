import Link from 'next/link';
import { ShieldCheck, Lock, ArrowRight, Activity } from 'lucide-react';

export default function HomePage() {
  const features = [
    {
      title: 'Policy-first decisions',
      body: 'OPA/Rego-backed checks in <50ms with full audit trails.',
      icon: <ShieldCheck className="h-6 w-6" />,
    },
    {
      title: 'Tamper-evident ledger',
      body: 'Hash-chained events, Merkle proofs, and chain anchoring.',
      icon: <Lock className="h-6 w-6" />,
    },
    {
      title: 'AI-safe controls',
      body: 'Rate limits, idempotency, and human-in-the-loop approvals.',
      icon: <Activity className="h-6 w-6" />,
    },
  ];

  return (
    <main className="min-h-screen bg-slate-950 text-slate-50">
      <div className="max-w-5xl mx-auto px-6 py-16">
        <header className="space-y-6">
          <div className="inline-flex items-center rounded-full bg-slate-800/70 px-4 py-2 text-xs font-semibold text-slate-200 ring-1 ring-slate-700">
            GuardRail Pilot • guardrail.dev
          </div>
          <h1 className="text-4xl md:text-5xl font-semibold leading-tight text-slate-50">
            Compliance guardrails for autonomous finance
          </h1>
          <p className="text-lg text-slate-200/80 max-w-3xl">
            Unified policy engine, identity layer, and tamper-evident ledger so your AI agents can move money safely—without breaking risk, audit, or on-chain integrity.
          </p>
          <div className="flex flex-wrap gap-4">
            <Link
              href="/dashboard"
              className="inline-flex items-center gap-2 rounded-md bg-emerald-500 px-4 py-2 text-sm font-semibold text-slate-950 shadow hover:bg-emerald-400 transition"
            >
              Open Console <ArrowRight className="h-4 w-4" />
            </Link>
            <Link
              href="/api-docs"
              className="inline-flex items-center gap-2 rounded-md border border-slate-700 px-4 py-2 text-sm font-semibold text-slate-100 hover:border-slate-500 transition"
            >
              API Docs
            </Link>
          </div>
        </header>

        <section className="mt-14 grid gap-6 md:grid-cols-3">
          {features.map((f) => (
            <div
              key={f.title}
              className="rounded-xl border border-slate-800 bg-slate-900/70 p-5 shadow-lg shadow-black/30"
            >
              <div className="mb-4 inline-flex h-10 w-10 items-center justify-center rounded-full bg-slate-800 text-emerald-400">
                {f.icon}
              </div>
              <h3 className="text-lg font-semibold text-slate-50">{f.title}</h3>
              <p className="mt-2 text-sm text-slate-300/80">{f.body}</p>
            </div>
          ))}
        </section>

        <section className="mt-16 rounded-2xl border border-slate-800 bg-gradient-to-r from-slate-900 via-slate-900 to-emerald-900/30 p-8">
          <h2 className="text-2xl font-semibold text-slate-50">Get started</h2>
          <ol className="mt-4 space-y-3 text-sm text-slate-200/80 list-decimal list-inside">
            <li>Set <code className="text-emerald-300">NEXT_PUBLIC_API_URL</code> to https://api.guardrail.dev in your .env</li>
            <li>Copy <code className="text-emerald-300">.env.example</code> → <code className="text-emerald-300">.env</code>, fill secrets, then <code className="text-emerald-300">npm run build && npm start</code></li>
            <li>Point Cloudflare DNS: <code className="text-emerald-300">api.guardrail.dev</code> → API host, <code className="text-emerald-300">console.guardrail.dev</code> → frontend host</li>
          </ol>
        </section>
      </div>
    </main>
  );
}
