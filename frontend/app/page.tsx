'use client';

import Link from 'next/link';
import Image from 'next/image';
import { useEffect, useState, useRef } from 'react';
import {
  ShieldCheck,
  Lock,
  ArrowRight,
  Activity,
  Cpu,
  GitBranch,
  Layers,
  Zap,
  Eye,
  Globe,
  ChevronDown,
  Terminal,
  Shield,
  Database,
  Network,
  CheckCircle2,
  ExternalLink,
  Hexagon,
  Bot,
  Coins,
  Users,
  FileCheck,
  Menu,
  X,
} from 'lucide-react';

/* ------------------------------------------------------------------ */
/*  Animated counter hook                                              */
/* ------------------------------------------------------------------ */
function useCounter(end: number, duration = 2000, startOnView = true) {
  const [count, setCount] = useState(0);
  const ref = useRef<HTMLSpanElement>(null);
  const started = useRef(false);

  useEffect(() => {
    if (!startOnView) return;
    const observer = new IntersectionObserver(
      ([entry]) => {
        if (entry.isIntersecting && !started.current) {
          started.current = true;
          const startTime = performance.now();
          const animate = (now: number) => {
            const elapsed = now - startTime;
            const progress = Math.min(elapsed / duration, 1);
            const eased = 1 - Math.pow(1 - progress, 3);
            setCount(Math.floor(eased * end));
            if (progress < 1) requestAnimationFrame(animate);
          };
          requestAnimationFrame(animate);
        }
      },
      { threshold: 0.5 }
    );
    if (ref.current) observer.observe(ref.current);
    return () => observer.disconnect();
  }, [end, duration, startOnView]);

  return { count, ref };
}

/* ------------------------------------------------------------------ */
/*  Section reveal on scroll                                           */
/* ------------------------------------------------------------------ */
function useReveal() {
  const ref = useRef<HTMLDivElement>(null);
  const [visible, setVisible] = useState(false);

  useEffect(() => {
    const observer = new IntersectionObserver(
      ([entry]) => {
        if (entry.isIntersecting) setVisible(true);
      },
      { threshold: 0.12 }
    );
    if (ref.current) observer.observe(ref.current);
    return () => observer.disconnect();
  }, []);

  return { ref, visible };
}

/* ------------------------------------------------------------------ */
/*  Nav bar                                                            */
/* ------------------------------------------------------------------ */
function NavBar() {
  const [scrolled, setScrolled] = useState(false);
  const [mobileOpen, setMobileOpen] = useState(false);

  useEffect(() => {
    const onScroll = () => setScrolled(window.scrollY > 20);
    window.addEventListener('scroll', onScroll);
    return () => window.removeEventListener('scroll', onScroll);
  }, []);

  return (
    <nav
      className={`nav ${scrolled ? 'nav--scrolled' : ''}`}
    >
      <div className="nav__inner">
        <Link href="/" className="nav__brand">
          <Shield className="nav__icon" />
          <span className="nav__name">
            <span className="nav__name-pre">Veridicus</span>
            <span className="nav__name-main">GuardRail</span>
          </span>
        </Link>

        <div className="nav__links">
          <a href="#features">Features</a>
          <a href="#how-it-works">How It Works</a>
          <a href="#architecture">Architecture</a>
          <a href="#security">Security</a>
          <a href="#tokenomics">Tokenomics</a>
        </div>

        <div className="nav__actions">
          <Link href="/dashboard" className="btn btn--outline btn--sm">
            Console
          </Link>
          <a
            href="https://docs.guardrail.dev"
            className="btn btn--primary btn--sm"
          >
            Docs <ExternalLink className="btn__icon" />
          </a>
        </div>

        <button
          className="nav__mobile-toggle"
          onClick={() => setMobileOpen(!mobileOpen)}
          aria-label="Toggle menu"
        >
          {mobileOpen ? <X /> : <Menu />}
        </button>
      </div>

      {mobileOpen && (
        <div className="nav__mobile">
          <a href="#features" onClick={() => setMobileOpen(false)}>Features</a>
          <a href="#how-it-works" onClick={() => setMobileOpen(false)}>How It Works</a>
          <a href="#architecture" onClick={() => setMobileOpen(false)}>Architecture</a>
          <a href="#security" onClick={() => setMobileOpen(false)}>Security</a>
          <a href="#tokenomics" onClick={() => setMobileOpen(false)}>Tokenomics</a>
          <Link href="/dashboard" onClick={() => setMobileOpen(false)}>Console</Link>
        </div>
      )}
    </nav>
  );
}

/* ------------------------------------------------------------------ */
/*  Hero section                                                       */
/* ------------------------------------------------------------------ */
function Hero() {
  const [visible, setVisible] = useState(false);
  useEffect(() => {
    const t = setTimeout(() => setVisible(true), 150);
    return () => clearTimeout(t);
  }, []);

  return (
    <section className="hero">
      {/* Background image */}
      <div className="hero__backdrop">
        <Image
          src="/hero-backdrop.png"
          alt=""
          fill
          priority
          style={{ objectFit: 'cover', objectPosition: 'center 60%' }}
        />
        <div className="hero__overlay" />
      </div>

      <div className={`hero__content ${visible ? 'hero__content--visible' : ''}`}>
        {/* Badge */}
        <div className="badge">
          <span className="badge__dot" />
          Pre-Production &nbsp;·&nbsp; Audit In Progress
        </div>

        {/* Title */}
        <h1 className="hero__title">
          Policy Engine for
          <br />
          <span className="hero__title-accent">Autonomous Finance</span>
        </h1>

        {/* Subtitle */}
        <p className="hero__sub">
          Veridicus GuardRail is the trust layer between AI agents and real money.
          Drop-in policy enforcement, tamper-evident audit trails, and cross-chain
          Merkle anchoring — so your bots move fast without breaking compliance.
        </p>

        {/* CTAs */}
        <div className="hero__ctas">
          <Link href="/dashboard" className="btn btn--primary">
            Open Console
            <ArrowRight className="btn__icon" />
          </Link>
          <a href="#how-it-works" className="btn btn--outline">
            See How It Works
            <ChevronDown className="btn__icon" />
          </a>
        </div>

        {/* Terminal */}
        <div className="terminal">
          <div className="terminal__bar">
            <span className="terminal__dot terminal__dot--r" />
            <span className="terminal__dot terminal__dot--y" />
            <span className="terminal__dot terminal__dot--g" />
            <span className="terminal__label">POST /api/v1/check</span>
          </div>
          <TerminalDemo />
        </div>
      </div>
    </section>
  );
}

/* ------------------------------------------------------------------ */
/*  Terminal demo                                                      */
/* ------------------------------------------------------------------ */
function TerminalDemo() {
  const lines = [
    { text: '→ agent "alpha-arb" requests WITHDRAWAL', color: 'term--muted', delay: 0 },
    { text: '  amount: 50,000 USDC → 0x7f2e...9a3b', color: 'term--dim', delay: 400 },
    { text: '▸ evaluating 3 policies...', color: 'term--water', delay: 1000 },
    { text: '  ✓ daily_limit: PASS', color: 'term--green', delay: 1600 },
    { text: '  ✗ new_destination: FAIL', color: 'term--amber', delay: 2000 },
    { text: '  ✓ kyc_tier: PASS', color: 'term--green', delay: 2400 },
    { text: '', color: '', delay: 2800 },
    { text: '⚡ decision: REQUIRE_APPROVAL', color: 'term--amber term--bold', delay: 3000 },
    { text: '   reason: "New destination address"', color: 'term--dim', delay: 3400 },
    { text: '   routed → risk_officer queue', color: 'term--dim', delay: 3700 },
    { text: '   event_hash: 0x8a4f...logged ✓', color: 'term--green-dim', delay: 4100 },
  ];

  const [visibleLines, setVisibleLines] = useState(0);

  useEffect(() => {
    const timers: ReturnType<typeof setTimeout>[] = [];
    lines.forEach((line, i) => {
      timers.push(setTimeout(() => setVisibleLines(i + 1), line.delay));
    });
    return () => timers.forEach(clearTimeout);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, []);

  return (
    <div className="terminal__body">
      {lines.slice(0, visibleLines).map((line, i) => (
        <div key={i} className={`terminal__line ${line.color}`}>
          {line.text || '\u00A0'}
        </div>
      ))}
      {visibleLines < lines.length && (
        <span className="terminal__cursor" />
      )}
    </div>
  );
}

/* ------------------------------------------------------------------ */
/*  Stats banner                                                       */
/* ------------------------------------------------------------------ */
function StatsBanner() {
  const latency = useCounter(10, 1500);
  const throughput = useCounter(10, 1500);
  const uptime = useCounter(99, 2000);
  const { ref: sectionRef, visible } = useReveal();

  return (
    <section className="stats" ref={sectionRef}>
      <div className="stats__wood-strip" />
      <div className={`stats__inner ${visible ? 'reveal' : ''}`}>
        {[
          { label: 'Policy Check Latency', value: latency, suffix: 'ms', sub: 'p50' },
          { label: 'Events / Second', value: throughput, suffix: 'k+', sub: 'throughput' },
          { label: 'Availability Target', value: uptime, suffix: '.9%', sub: 'SLA' },
          { label: 'Chains Anchored', value: { count: 2, ref: latency.ref }, suffix: '', sub: 'ETH L2 + Solana' },
        ].map((s, i) => (
          <div key={i} className="stats__item">
            <div className="stats__number">
              <span ref={i === 0 ? s.value.ref : undefined}>
                {i === 3 ? '2' : s.value.count}
              </span>
              <span className="stats__suffix">{s.suffix}</span>
            </div>
            <div className="stats__label">{s.label}</div>
            <div className="stats__sub">{s.sub}</div>
          </div>
        ))}
      </div>
    </section>
  );
}

/* ------------------------------------------------------------------ */
/*  Features                                                           */
/* ------------------------------------------------------------------ */
function Features() {
  const { ref: sectionRef, visible } = useReveal();

  const icons = [
    <ShieldCheck key="0" />,
    <Lock key="1" />,
    <Bot key="2" />,
    <Database key="3" />,
    <Cpu key="4" />,
    <GitBranch key="5" />,
  ];

  const features = [
    {
      title: 'Policy-First Decisions',
      desc: 'OPA/Rego-backed checks in <50ms. Every action routed through ALLOW, DENY, or REQUIRE_APPROVAL with full context.',
    },
    {
      title: 'Tamper-Evident Ledger',
      desc: 'Append-only hash-chained event store. Merkle proofs anchored to Ethereum L2 and Solana every hour.',
    },
    {
      title: 'AI-Agent Controls',
      desc: 'Rate limiting, idempotency guards, and human-in-the-loop escalation for autonomous agents moving real funds.',
    },
    {
      title: 'Identity & Credentials',
      desc: 'Represent humans, AI agents, and organizations. Bind wallets, keys, KYC status, and risk scores.',
    },
    {
      title: 'Rust-Powered Backend',
      desc: 'Memory-safe, zero-GC-pause microservices on Axum. Type-safe policy evaluation with native Rego via regorus.',
    },
    {
      title: 'Cross-Chain Anchoring',
      desc: 'Dual-chain Merkle commitments on Ethereum L2 (Arbitrum/Base) and Solana with verifiable proof reconstruction.',
    },
  ];

  return (
    <section id="features" className="section" ref={sectionRef}>
      <div className={`section__inner ${visible ? 'reveal' : ''}`}>
        <span className="section__eyebrow">Core Capabilities</span>
        <h2 className="section__heading">
          Everything you need to govern
          <br className="hide-mobile" /> autonomous money movement
        </h2>

        <div className="cards-grid">
          {features.map((f, i) => (
            <div key={i} className="card" style={{ transitionDelay: `${i * 80}ms` }}>
              <div className="card__icon">{icons[i]}</div>
              <h3 className="card__title">{f.title}</h3>
              <p className="card__desc">{f.desc}</p>
            </div>
          ))}
        </div>
      </div>
    </section>
  );
}

/* ------------------------------------------------------------------ */
/*  How It Works                                                       */
/* ------------------------------------------------------------------ */
function HowItWorks() {
  const { ref: sectionRef, visible } = useReveal();

  const steps = [
    {
      num: '01',
      title: 'Agent Calls /check',
      desc: 'Your bot or AI agent sends an action request (withdrawal, transfer, trade) to the GuardRail API with identity and context.',
      icon: <Terminal />,
    },
    {
      num: '02',
      title: 'Policy Evaluation',
      desc: 'GuardRail loads identity credentials, evaluates OPA/Rego policies against the action, and returns ALLOW, DENY, or REQUIRE_APPROVAL.',
      icon: <Cpu />,
    },
    {
      num: '03',
      title: 'Event Logged',
      desc: 'Every decision is appended to the hash-chained ledger with actor, policy context, and cryptographic commitments.',
      icon: <Layers />,
    },
    {
      num: '04',
      title: 'Chain Anchored',
      desc: 'Hourly Merkle batches are committed to Ethereum L2 and Solana, creating verifiable on-chain proof of every decision.',
      icon: <Network />,
    },
  ];

  return (
    <section id="how-it-works" className="section section--alt" ref={sectionRef}>
      <div className={`section__inner ${visible ? 'reveal' : ''}`}>
        <span className="section__eyebrow section__eyebrow--water">Flow</span>
        <h2 className="section__heading">
          From request to proof in milliseconds
        </h2>

        <div className="steps">
          <div className="steps__line" />
          {steps.map((step, i) => (
            <div key={i} className="step" style={{ transitionDelay: `${i * 120}ms` }}>
              <div className="step__marker">
                {step.icon}
              </div>
              <div className="step__body">
                <div className="step__num">{step.num}</div>
                <h3 className="step__title">{step.title}</h3>
                <p className="step__desc">{step.desc}</p>
              </div>
            </div>
          ))}
        </div>
      </div>
    </section>
  );
}

/* ------------------------------------------------------------------ */
/*  Architecture section                                               */
/* ------------------------------------------------------------------ */
function Architecture() {
  const { ref: sectionRef, visible } = useReveal();

  const services = [
    { name: 'Identity Service', icon: <Users className="arch-icon" />, },
    { name: 'Policy Engine', icon: <ShieldCheck className="arch-icon" />, },
    { name: 'Movement Ledger', icon: <Layers className="arch-icon" />, },
    { name: 'Chain Anchor', icon: <Network className="arch-icon" />, },
  ];

  const infra = [
    { name: 'PostgreSQL', sub: 'Supabase', icon: <Database className="arch-icon" /> },
    { name: 'Redis', sub: 'Upstash', icon: <Zap className="arch-icon" /> },
    { name: 'Blockchain', sub: 'ETH L2 + Solana', icon: <Hexagon className="arch-icon" /> },
  ];

  return (
    <section id="architecture" className="section" ref={sectionRef}>
      <div className={`section__inner ${visible ? 'reveal' : ''}`}>
        <span className="section__eyebrow section__eyebrow--timber">Architecture</span>
        <h2 className="section__heading">
          Microservice stack, built in Rust
        </h2>
        <p className="section__sub">
          Five purpose-built services with native Solana ecosystem compatibility,
          zero-GC guarantees, and compile-time type safety.
        </p>

        <div className="arch">
          {/* Customer Systems */}
          <div className="arch__layer arch__layer--top">
            <div className="arch__layer-label">Customer Systems</div>
            <div className="arch__layer-sub">Exchanges · Trading Desks · RWA Platforms</div>
          </div>

          {/* API Gateway */}
          <div className="arch__layer arch__layer--gateway">
            <div className="arch__layer-label">API Gateway</div>
            <div className="arch__layer-sub">Rust/Axum · JWT/API Key Auth · Rate Limiting · Request Routing</div>
          </div>

          {/* Connector */}
          <div className="arch__connector">
            <div className="arch__connector-line" />
            <span className="arch__connector-label">SDK / API</span>
            <div className="arch__connector-line" />
          </div>

          {/* Services */}
          <div className="arch__services">
            {services.map((s, i) => (
              <div key={i} className="arch__service">
                {s.icon}
                <span>{s.name}</span>
              </div>
            ))}
          </div>

          <div className="arch__connector">
            <div className="arch__connector-line arch__connector-line--short" />
          </div>

          {/* Infra */}
          <div className="arch__infra">
            {infra.map((inf, i) => (
              <div key={i} className="arch__infra-item">
                {inf.icon}
                <span className="arch__infra-name">{inf.name}</span>
                <span className="arch__infra-sub">{inf.sub}</span>
              </div>
            ))}
          </div>
        </div>
      </div>
    </section>
  );
}

/* ------------------------------------------------------------------ */
/*  Security & Trust                                                   */
/* ------------------------------------------------------------------ */
function SecuritySection() {
  const { ref: sectionRef, visible } = useReveal();

  const items = [
    { icon: <FileCheck />, title: 'SOC 2 Aligned', desc: 'Architecture designed against SOC 2 Type II controls from day one. Encryption at rest, RBAC, and complete audit logging.' },
    { icon: <Lock />, title: 'External Audit', desc: 'Active engagement with Tier-1 security auditing firms. Comprehensive threat model and self-audit report prepared.' },
    { icon: <Eye />, title: 'Append-Only Transparency', desc: 'Hash-chained event store with Merkle proof verification. Every decision is cryptographically linked and immutable.' },
    { icon: <Globe />, title: 'Dual-Chain Verification', desc: 'Anchoring to both Ethereum L2 and Solana. No single chain dependency. Proofs are independently verifiable.' },
    { icon: <Shield />, title: 'Zero-Trust API', desc: 'JWT + API key auth with Argon2 hashing, mTLS for internal comms, rate limiting, and CSP headers on every response.' },
    { icon: <Activity />, title: 'Monitoring Stack', desc: 'Prometheus metrics, Grafana dashboards, Loki log aggregation, and alert pipelines for operational visibility.' },
  ];

  return (
    <section id="security" className="section section--alt" ref={sectionRef}>
      <div className={`section__inner ${visible ? 'reveal' : ''}`}>
        <span className="section__eyebrow section__eyebrow--sand">Security &amp; Trust</span>
        <h2 className="section__heading">
          Built for audit, designed for trust
        </h2>
        <p className="section__sub">
          GuardRail is infrastructure for compliance-critical systems. Security
          isn&apos;t a feature — it&apos;s the foundation.
        </p>

        <div className="cards-grid cards-grid--security">
          {items.map((item, i) => (
            <div key={i} className="card card--horiz" style={{ transitionDelay: `${i * 60}ms` }}>
              <div className="card__icon card__icon--sand">{item.icon}</div>
              <div>
                <h3 className="card__title">{item.title}</h3>
                <p className="card__desc">{item.desc}</p>
              </div>
            </div>
          ))}
        </div>
      </div>
    </section>
  );
}

/* ------------------------------------------------------------------ */
/*  Tokenomics                                                         */
/* ------------------------------------------------------------------ */
function Tokenomics() {
  const { ref: sectionRef, visible } = useReveal();

  const alloc = [
    { label: 'Community & Ecosystem', pct: 35, color: 'var(--c-jungle)' },
    { label: 'Foundation Treasury', pct: 20, color: 'var(--c-water)' },
    { label: 'Core Team & Advisors', pct: 20, color: 'var(--c-timber)' },
    { label: 'Investors & Backers', pct: 15, color: 'var(--c-sand-dark)' },
    { label: 'Security & Audits Reserve', pct: 5, color: 'var(--c-meadow)' },
    { label: 'Public Sale / LBP', pct: 5, color: 'var(--c-water-light)' },
  ];

  return (
    <section id="tokenomics" className="section" ref={sectionRef}>
      <div className={`section__inner ${visible ? 'reveal' : ''}`}>
        <span className="section__eyebrow">$GUARD Token</span>
        <h2 className="section__heading">
          Native utility, not just governance
        </h2>
        <p className="section__sub">
          GuardRail&apos;s trust model is secured and decentralized through the $GUARD token —
          required for node staking, protocol fee burns, and DAO governance.
        </p>

        <div className="token-grid">
          {/* Utility cards */}
          <div className="token-grid__utils">
            {[
              { icon: <Hexagon />, title: 'Guardian Node Staking', desc: 'Operators stake $GUARD to run policy verification nodes. Malicious proofs → slashing.' },
              { icon: <Coins />, title: 'Protocol Fee & Burn', desc: 'Micro-fees per policy evaluation. Programmatic buy-back and burn with yield to stakers.' },
              { icon: <Users />, title: 'DAO Governance', desc: 'Token holders govern slashing parameters, emergency pauses, and baseline policy approvals.' },
            ].map((u, i) => (
              <div key={i} className="card card--horiz">
                <div className="card__icon">{u.icon}</div>
                <div>
                  <h3 className="card__title">{u.title}</h3>
                  <p className="card__desc">{u.desc}</p>
                </div>
              </div>
            ))}
          </div>

          {/* Allocation chart */}
          <div className="alloc-card">
            <h3 className="alloc-card__title">Token Allocation</h3>
            <p className="alloc-card__sub">1,000,000,000 $GUARD · Max Supply</p>

            <div className="alloc-bar">
              {alloc.map((a, i) => (
                <div
                  key={i}
                  className="alloc-bar__seg"
                  style={{ width: `${a.pct}%`, backgroundColor: a.color }}
                  title={`${a.label}: ${a.pct}%`}
                />
              ))}
            </div>

            <div className="alloc-legend">
              {alloc.map((a, i) => (
                <div key={i} className="alloc-legend__item">
                  <span className="alloc-legend__dot" style={{ backgroundColor: a.color }} />
                  <span className="alloc-legend__label">{a.label}</span>
                  <span className="alloc-legend__pct">{a.pct}%</span>
                </div>
              ))}
            </div>
          </div>
        </div>
      </div>
    </section>
  );
}

/* ------------------------------------------------------------------ */
/*  Footer                                                             */
/* ------------------------------------------------------------------ */
function Footer() {
  return (
    <footer className="footer">
      <div className="footer__cta">
        <div className="footer__cta-inner">
          <h2 className="footer__cta-heading">
            Ready to secure autonomous finance?
          </h2>
          <p className="footer__cta-sub">
            Whether you&apos;re a trading desk, exchange, or DeFi protocol — GuardRail
            gives your AI agents the guardrails to move real money with confidence.
          </p>
          <div className="footer__cta-buttons">
            <Link href="/dashboard" className="btn btn--primary">
              Launch Console <ArrowRight className="btn__icon" />
            </Link>
            <a
              href="https://github.com/veridicus/guardrail"
              className="btn btn--outline"
            >
              View on GitHub <ExternalLink className="btn__icon" />
            </a>
          </div>
        </div>
      </div>

      <div className="footer__bottom">
        <div className="footer__bottom-inner">
          <div className="footer__brand">
            <Shield className="footer__brand-icon" />
            <span>Veridicus GuardRail</span>
            <span className="footer__sep">·</span>
            <span>Policy engine for autonomous finance</span>
          </div>
          <div className="footer__links">
            <a href="/docs/AUDIT_HANDBOOK.md">Audit Handbook</a>
            <a href="/docs/ARCHITECTURE.md">Architecture</a>
            <a href="/docs/TOKENOMICS_LITE_PAPER.md">Tokenomics</a>
            <a href="mailto:security@guardrail.dev">security@guardrail.dev</a>
          </div>
        </div>
      </div>
    </footer>
  );
}

/* ================================================================== */
/*  Page                                                               */
/* ================================================================== */
export default function HomePage() {
  return (
    <main className="page">
      <NavBar />
      <Hero />
      <StatsBanner />
      <Features />
      <HowItWorks />
      <Architecture />
      <SecuritySection />
      <Tokenomics />
      <Footer />
    </main>
  );
}
