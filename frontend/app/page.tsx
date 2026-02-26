'use client';

import Link from 'next/link';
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
/*  Floating orb background component                                  */
/* ------------------------------------------------------------------ */
function FloatingOrbs() {
  return (
    <div className="absolute inset-0 overflow-hidden pointer-events-none" aria-hidden="true">
      <div className="absolute -top-40 -left-40 w-[500px] h-[500px] rounded-full bg-emerald-500/10 blur-[120px] animate-pulse-slow" />
      <div className="absolute top-1/3 -right-20 w-[400px] h-[400px] rounded-full bg-cyan-500/8 blur-[100px] animate-pulse-slow" style={{ animationDelay: '1s' }} />
      <div className="absolute bottom-20 left-1/4 w-[350px] h-[350px] rounded-full bg-violet-500/8 blur-[100px] animate-pulse-slow" style={{ animationDelay: '2s' }} />
    </div>
  );
}

/* ------------------------------------------------------------------ */
/*  Grid background                                                    */
/* ------------------------------------------------------------------ */
function GridBg() {
  return (
    <div className="absolute inset-0 pointer-events-none" aria-hidden="true">
      <div
        className="absolute inset-0 opacity-[0.03]"
        style={{
          backgroundImage: `linear-gradient(rgba(255,255,255,0.1) 1px, transparent 1px),
                            linear-gradient(90deg, rgba(255,255,255,0.1) 1px, transparent 1px)`,
          backgroundSize: '60px 60px',
        }}
      />
    </div>
  );
}

/* ------------------------------------------------------------------ */
/*  Particle field (canvas)                                            */
/* ------------------------------------------------------------------ */
function ParticleField() {
  const canvasRef = useRef<HTMLCanvasElement>(null);

  useEffect(() => {
    const canvas = canvasRef.current;
    if (!canvas) return;
    const ctx = canvas.getContext('2d');
    if (!ctx) return;

    let animId: number;
    const particles: { x: number; y: number; vx: number; vy: number; size: number; opacity: number }[] = [];
    const COUNT = 60;

    const resize = () => {
      canvas.width = canvas.offsetWidth * window.devicePixelRatio;
      canvas.height = canvas.offsetHeight * window.devicePixelRatio;
      ctx.scale(window.devicePixelRatio, window.devicePixelRatio);
    };
    resize();
    window.addEventListener('resize', resize);

    for (let i = 0; i < COUNT; i++) {
      particles.push({
        x: Math.random() * canvas.offsetWidth,
        y: Math.random() * canvas.offsetHeight,
        vx: (Math.random() - 0.5) * 0.3,
        vy: (Math.random() - 0.5) * 0.3,
        size: Math.random() * 1.5 + 0.5,
        opacity: Math.random() * 0.3 + 0.1,
      });
    }

    const draw = () => {
      ctx.clearRect(0, 0, canvas.offsetWidth, canvas.offsetHeight);
      particles.forEach((p) => {
        p.x += p.vx;
        p.y += p.vy;
        if (p.x < 0 || p.x > canvas.offsetWidth) p.vx *= -1;
        if (p.y < 0 || p.y > canvas.offsetHeight) p.vy *= -1;
        ctx.beginPath();
        ctx.arc(p.x, p.y, p.size, 0, Math.PI * 2);
        ctx.fillStyle = `rgba(16,185,129,${p.opacity})`;
        ctx.fill();
      });

      // Draw connections
      for (let i = 0; i < particles.length; i++) {
        for (let j = i + 1; j < particles.length; j++) {
          const dx = particles[i].x - particles[j].x;
          const dy = particles[i].y - particles[j].y;
          const dist = Math.sqrt(dx * dx + dy * dy);
          if (dist < 120) {
            ctx.beginPath();
            ctx.moveTo(particles[i].x, particles[i].y);
            ctx.lineTo(particles[j].x, particles[j].y);
            ctx.strokeStyle = `rgba(16,185,129,${0.06 * (1 - dist / 120)})`;
            ctx.lineWidth = 0.5;
            ctx.stroke();
          }
        }
      }
      animId = requestAnimationFrame(draw);
    };
    draw();

    return () => {
      cancelAnimationFrame(animId);
      window.removeEventListener('resize', resize);
    };
  }, []);

  return <canvas ref={canvasRef} className="absolute inset-0 w-full h-full" />;
}

/* ------------------------------------------------------------------ */
/*  Nav bar                                                            */
/* ------------------------------------------------------------------ */
function NavBar() {
  const [scrolled, setScrolled] = useState(false);
  useEffect(() => {
    const onScroll = () => setScrolled(window.scrollY > 20);
    window.addEventListener('scroll', onScroll);
    return () => window.removeEventListener('scroll', onScroll);
  }, []);

  return (
    <nav
      className={`fixed top-0 left-0 right-0 z-50 transition-all duration-300 ${
        scrolled
          ? 'bg-slate-950/80 backdrop-blur-xl border-b border-white/5'
          : 'bg-transparent'
      }`}
    >
      <div className="max-w-7xl mx-auto px-6 h-16 flex items-center justify-between">
        <div className="flex items-center gap-3">
          <div className="relative w-8 h-8 flex items-center justify-center">
            <Shield className="w-7 h-7 text-emerald-400" />
            <div className="absolute inset-0 bg-emerald-400/20 blur-lg rounded-full" />
          </div>
          <span className="text-lg font-bold tracking-tight">
            <span className="text-slate-400 font-normal">Veridicus</span>{' '}
            <span className="text-white">GuardRail</span>
          </span>
        </div>

        <div className="hidden md:flex items-center gap-8 text-sm text-slate-400">
          <a href="#features" className="hover:text-white transition-colors">Features</a>
          <a href="#how-it-works" className="hover:text-white transition-colors">How It Works</a>
          <a href="#architecture" className="hover:text-white transition-colors">Architecture</a>
          <a href="#security" className="hover:text-white transition-colors">Security</a>
          <a href="#tokenomics" className="hover:text-white transition-colors">Tokenomics</a>
        </div>

        <div className="flex items-center gap-3">
          <Link
            href="/dashboard"
            className="hidden sm:inline-flex items-center gap-2 rounded-lg border border-slate-700/60 bg-slate-800/40 px-4 py-2 text-sm font-medium text-slate-300 hover:bg-slate-700/50 hover:text-white transition-all"
          >
            Console
          </Link>
          <a
            href="https://docs.guardrail.dev"
            className="inline-flex items-center gap-2 rounded-lg bg-emerald-500 px-4 py-2 text-sm font-semibold text-slate-950 shadow-lg shadow-emerald-500/20 hover:bg-emerald-400 hover:shadow-emerald-400/30 transition-all"
          >
            Docs <ExternalLink className="w-3.5 h-3.5" />
          </a>
        </div>
      </div>
    </nav>
  );
}

/* ------------------------------------------------------------------ */
/*  Hero section                                                       */
/* ------------------------------------------------------------------ */
function Hero() {
  const [visible, setVisible] = useState(false);
  useEffect(() => {
    const t = setTimeout(() => setVisible(true), 100);
    return () => clearTimeout(t);
  }, []);

  return (
    <section className="relative min-h-screen flex items-center justify-center overflow-hidden pt-16">
      <FloatingOrbs />
      <GridBg />
      <ParticleField />

      <div
        className={`relative z-10 max-w-5xl mx-auto px-6 text-center transition-all duration-1000 ${
          visible ? 'opacity-100 translate-y-0' : 'opacity-0 translate-y-8'
        }`}
      >
        {/* Badge */}
        <div className="inline-flex items-center gap-2 rounded-full bg-emerald-500/10 border border-emerald-500/20 px-5 py-2 text-xs font-semibold text-emerald-400 mb-8">
          <span className="relative flex h-2 w-2">
            <span className="animate-ping absolute inline-flex h-full w-full rounded-full bg-emerald-400 opacity-75"></span>
            <span className="relative inline-flex rounded-full h-2 w-2 bg-emerald-500"></span>
          </span>
          Pre-Production &nbsp;•&nbsp; Audit In Progress
        </div>

        {/* Title */}
        <h1 className="text-5xl sm:text-6xl md:text-7xl font-bold leading-[1.1] tracking-tight">
          <span className="text-white">Policy Engine for</span>
          <br />
          <span
            className="bg-clip-text text-transparent"
            style={{
              backgroundImage: 'linear-gradient(135deg, #10b981 0%, #06b6d4 50%, #8b5cf6 100%)',
              backgroundSize: '200% 200%',
              animation: 'gradient 6s ease infinite',
            }}
          >
            Autonomous Finance
          </span>
        </h1>

        {/* Subtitle */}
        <p className="mt-6 text-lg md:text-xl text-slate-400 max-w-3xl mx-auto leading-relaxed">
          Veridicus GuardRail is the trust layer between AI agents and real money.
          Drop-in policy enforcement, tamper-evident audit trails, and cross-chain
          Merkle anchoring — so your bots move fast without breaking compliance.
        </p>

        {/* CTAs */}
        <div className="mt-10 flex flex-wrap justify-center gap-4">
          <Link
            href="/dashboard"
            className="group relative inline-flex items-center gap-2 rounded-xl bg-emerald-500 px-7 py-3.5 text-sm font-bold text-slate-950 shadow-2xl shadow-emerald-500/25 hover:shadow-emerald-400/40 hover:bg-emerald-400 transition-all duration-300"
          >
            Open Console
            <ArrowRight className="w-4 h-4 group-hover:translate-x-1 transition-transform" />
          </Link>
          <a
            href="#how-it-works"
            className="inline-flex items-center gap-2 rounded-xl border border-slate-700/60 bg-slate-800/30 backdrop-blur px-7 py-3.5 text-sm font-semibold text-slate-300 hover:bg-slate-700/40 hover:border-slate-600 transition-all duration-300"
          >
            See How It Works
            <ChevronDown className="w-4 h-4" />
          </a>
        </div>

        {/* Live check demo */}
        <div className="mt-16 mx-auto max-w-2xl">
          <div className="rounded-2xl border border-slate-700/40 bg-slate-900/60 backdrop-blur-xl p-6 shadow-2xl shadow-black/40">
            <div className="flex items-center gap-2 mb-4">
              <div className="w-3 h-3 rounded-full bg-red-500/80" />
              <div className="w-3 h-3 rounded-full bg-yellow-500/80" />
              <div className="w-3 h-3 rounded-full bg-green-500/80" />
              <span className="ml-3 text-xs text-slate-500 font-mono">POST /api/v1/check</span>
            </div>
            <TerminalDemo />
          </div>
        </div>
      </div>
    </section>
  );
}

/* ------------------------------------------------------------------ */
/*  Terminal typing demo                                               */
/* ------------------------------------------------------------------ */
function TerminalDemo() {
  const lines = [
    { text: '→ agent "alpha-arb" requests WITHDRAWAL', color: 'text-slate-400', delay: 0 },
    { text: '  amount: 50,000 USDC → 0x7f2e...9a3b', color: 'text-slate-500', delay: 400 },
    { text: '▸ evaluating 3 policies...', color: 'text-cyan-400', delay: 1000 },
    { text: '  ✓ daily_limit: PASS', color: 'text-emerald-400', delay: 1600 },
    { text: '  ✗ new_destination: FAIL', color: 'text-amber-400', delay: 2000 },
    { text: '  ✓ kyc_tier: PASS', color: 'text-emerald-400', delay: 2400 },
    { text: '', color: '', delay: 2800 },
    { text: '⚡ decision: REQUIRE_APPROVAL', color: 'text-yellow-400 font-bold', delay: 3000 },
    { text: '   reason: "New destination address"', color: 'text-slate-500', delay: 3400 },
    { text: '   routed → risk_officer queue', color: 'text-slate-500', delay: 3700 },
    { text: '   event_hash: 0x8a4f...logged ✓', color: 'text-emerald-500/60', delay: 4100 },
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
    <div className="font-mono text-sm leading-relaxed text-left space-y-1">
      {lines.slice(0, visibleLines).map((line, i) => (
        <div key={i} className={`${line.color} transition-opacity duration-300`}>
          {line.text || '\u00A0'}
        </div>
      ))}
      {visibleLines < lines.length && (
        <span className="inline-block w-2 h-4 bg-emerald-400 animate-pulse" />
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

  return (
    <section className="relative border-y border-slate-800/60 bg-slate-900/40 backdrop-blur-sm">
      <div className="max-w-7xl mx-auto px-6 py-12 grid grid-cols-2 md:grid-cols-4 gap-8 text-center">
        {[
          { label: 'Policy Check Latency', value: latency, suffix: 'ms', sub: 'p50' },
          { label: 'Events / Second', value: throughput, suffix: 'k+', sub: 'throughput' },
          { label: 'Availability Target', value: uptime, suffix: '.9%', sub: 'SLA' },
          { label: 'Chains Anchored', value: { count: 2, ref: latency.ref }, suffix: '', sub: 'ETH L2 + Solana' },
        ].map((s, i) => (
          <div key={i}>
            <div className="text-3xl md:text-4xl font-bold text-white">
              <span ref={i === 0 ? s.value.ref : undefined}>
                {i === 3 ? '2' : s.value.count}
              </span>
              <span className="text-emerald-400">{s.suffix}</span>
            </div>
            <div className="mt-1 text-sm text-slate-500">{s.label}</div>
            <div className="text-xs text-slate-600">{s.sub}</div>
          </div>
        ))}
      </div>
    </section>
  );
}

/* ------------------------------------------------------------------ */
/*  Features section                                                   */
/* ------------------------------------------------------------------ */
function Features() {
  const features = [
    {
      icon: <ShieldCheck className="w-6 h-6" />,
      title: 'Policy-First Decisions',
      desc: 'OPA/Rego-backed checks in <50ms. Every action routed through ALLOW, DENY, or REQUIRE_APPROVAL with full context.',
      gradient: 'from-emerald-500/20 to-emerald-500/5',
      iconBg: 'bg-emerald-500/10 text-emerald-400',
    },
    {
      icon: <Lock className="w-6 h-6" />,
      title: 'Tamper-Evident Ledger',
      desc: 'Append-only hash-chained event store. Merkle proofs anchored to Ethereum L2 and Solana every hour.',
      gradient: 'from-cyan-500/20 to-cyan-500/5',
      iconBg: 'bg-cyan-500/10 text-cyan-400',
    },
    {
      icon: <Bot className="w-6 h-6" />,
      title: 'AI-Agent Controls',
      desc: 'Rate limiting, idempotency guards, and human-in-the-loop escalation for autonomous agents moving real funds.',
      gradient: 'from-violet-500/20 to-violet-500/5',
      iconBg: 'bg-violet-500/10 text-violet-400',
    },
    {
      icon: <Database className="w-6 h-6" />,
      title: 'Identity & Credentials',
      desc: 'Represent humans, AI agents, and organizations. Bind wallets, keys, KYC status, and risk scores.',
      gradient: 'from-amber-500/20 to-amber-500/5',
      iconBg: 'bg-amber-500/10 text-amber-400',
    },
    {
      icon: <Cpu className="w-6 h-6" />,
      title: 'Rust-Powered Backend',
      desc: 'Memory-safe, zero-GC-pause microservices on Axum. Type-safe policy evaluation with native Rego via regorus.',
      gradient: 'from-rose-500/20 to-rose-500/5',
      iconBg: 'bg-rose-500/10 text-rose-400',
    },
    {
      icon: <GitBranch className="w-6 h-6" />,
      title: 'Cross-Chain Anchoring',
      desc: 'Dual-chain Merkle commitments on Ethereum L2 (Arbitrum/Base) and Solana with verifiable proof reconstruction.',
      gradient: 'from-sky-500/20 to-sky-500/5',
      iconBg: 'bg-sky-500/10 text-sky-400',
    },
  ];

  return (
    <section id="features" className="relative py-24 md:py-32">
      <FloatingOrbs />
      <div className="relative z-10 max-w-7xl mx-auto px-6">
        <div className="text-center mb-16">
          <span className="text-sm font-semibold text-emerald-400 tracking-widest uppercase">
            Core Capabilities
          </span>
          <h2 className="mt-4 text-3xl md:text-5xl font-bold text-white">
            Everything you need to govern
            <br className="hidden md:block" /> autonomous money movement
          </h2>
        </div>

        <div className="grid gap-6 md:grid-cols-2 lg:grid-cols-3">
          {features.map((f, i) => (
            <div
              key={i}
              className="group relative rounded-2xl border border-slate-800/60 bg-slate-900/40 backdrop-blur-sm p-7 hover:border-slate-700/80 transition-all duration-300 hover:-translate-y-1"
            >
              <div className={`absolute inset-0 rounded-2xl bg-gradient-to-b ${f.gradient} opacity-0 group-hover:opacity-100 transition-opacity duration-500`} />
              <div className="relative z-10">
                <div className={`inline-flex items-center justify-center w-12 h-12 rounded-xl ${f.iconBg} mb-5`}>
                  {f.icon}
                </div>
                <h3 className="text-lg font-semibold text-white mb-2">{f.title}</h3>
                <p className="text-sm text-slate-400 leading-relaxed">{f.desc}</p>
              </div>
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
  const steps = [
    {
      num: '01',
      title: 'Agent Calls /check',
      desc: 'Your bot or AI agent sends an action request (withdrawal, transfer, trade) to the GuardRail API with identity and context.',
      icon: <Terminal className="w-5 h-5" />,
      color: 'text-emerald-400 border-emerald-500/30 bg-emerald-500/5',
    },
    {
      num: '02',
      title: 'Policy Evaluation',
      desc: 'GuardRail loads identity credentials, evaluates OPA/Rego policies against the action, and returns ALLOW, DENY, or REQUIRE_APPROVAL.',
      icon: <Cpu className="w-5 h-5" />,
      color: 'text-cyan-400 border-cyan-500/30 bg-cyan-500/5',
    },
    {
      num: '03',
      title: 'Event Logged',
      desc: 'Every decision is appended to the hash-chained ledger with actor, policy context, and cryptographic commitments.',
      icon: <Layers className="w-5 h-5" />,
      color: 'text-violet-400 border-violet-500/30 bg-violet-500/5',
    },
    {
      num: '04',
      title: 'Chain Anchored',
      desc: 'Hourly Merkle batches are committed to Ethereum L2 and Solana, creating verifiable on-chain proof of every decision.',
      icon: <Network className="w-5 h-5" />,
      color: 'text-amber-400 border-amber-500/30 bg-amber-500/5',
    },
  ];

  return (
    <section id="how-it-works" className="relative py-24 md:py-32 overflow-hidden">
      <GridBg />
      <div className="relative z-10 max-w-6xl mx-auto px-6">
        <div className="text-center mb-16">
          <span className="text-sm font-semibold text-cyan-400 tracking-widest uppercase">
            Flow
          </span>
          <h2 className="mt-4 text-3xl md:text-5xl font-bold text-white">
            From request to proof in milliseconds
          </h2>
        </div>

        <div className="relative">
          {/* Connecting line */}
          <div className="absolute left-8 top-0 bottom-0 w-px bg-gradient-to-b from-emerald-500/40 via-cyan-500/40 to-violet-500/40 hidden md:block" />

          <div className="space-y-8">
            {steps.map((step, i) => (
              <div key={i} className="relative flex items-start gap-6 md:gap-10 group">
                {/* Dot on line */}
                <div className={`hidden md:flex shrink-0 w-16 h-16 rounded-2xl border items-center justify-center ${step.color} transition-all duration-300 group-hover:scale-110`}>
                  {step.icon}
                </div>
                <div className="flex-1 rounded-2xl border border-slate-800/60 bg-slate-900/40 backdrop-blur-sm p-6 md:p-8 hover:border-slate-700/60 transition-all duration-300">
                  <div className="flex items-center gap-3 mb-3">
                    <span className="text-xs font-mono text-slate-600">{step.num}</span>
                    <h3 className="text-xl font-semibold text-white">{step.title}</h3>
                  </div>
                  <p className="text-sm text-slate-400 leading-relaxed max-w-xl">{step.desc}</p>
                </div>
              </div>
            ))}
          </div>
        </div>
      </div>
    </section>
  );
}

/* ------------------------------------------------------------------ */
/*  Architecture section                                               */
/* ------------------------------------------------------------------ */
function Architecture() {
  const layers = [
    {
      label: 'Customer Systems',
      sub: 'Exchanges · Trading Desks · RWA Platforms',
      color: 'border-slate-600/60 bg-slate-800/40',
    },
    {
      label: 'API Gateway',
      sub: 'Rust/Axum · JWT/API Key Auth · Rate Limiting · Request Routing',
      color: 'border-emerald-500/30 bg-emerald-500/5',
    },
  ];

  const services = [
    { name: 'Identity Service', icon: <Users className="w-4 h-4" />, color: 'text-cyan-400' },
    { name: 'Policy Engine', icon: <ShieldCheck className="w-4 h-4" />, color: 'text-emerald-400' },
    { name: 'Movement Ledger', icon: <Layers className="w-4 h-4" />, color: 'text-violet-400' },
    { name: 'Chain Anchor', icon: <Network className="w-4 h-4" />, color: 'text-amber-400' },
  ];

  const infra = [
    { name: 'PostgreSQL', sub: 'Supabase', icon: <Database className="w-4 h-4" /> },
    { name: 'Redis', sub: 'Upstash', icon: <Zap className="w-4 h-4" /> },
    { name: 'Blockchain', sub: 'ETH L2 + Solana', icon: <Hexagon className="w-4 h-4" /> },
  ];

  return (
    <section id="architecture" className="relative py-24 md:py-32">
      <div className="max-w-5xl mx-auto px-6">
        <div className="text-center mb-16">
          <span className="text-sm font-semibold text-violet-400 tracking-widest uppercase">
            Architecture
          </span>
          <h2 className="mt-4 text-3xl md:text-5xl font-bold text-white">
            Microservice stack, built in Rust
          </h2>
          <p className="mt-4 text-slate-400 max-w-2xl mx-auto">
            Five purpose-built services with native Solana ecosystem compatibility,
            zero-GC guarantees, and compile-time type safety.
          </p>
        </div>

        <div className="space-y-4">
          {/* Customer layer */}
          {layers.map((l, i) => (
            <div key={i} className={`rounded-xl border ${l.color} p-4 text-center`}>
              <div className="text-sm font-semibold text-white">{l.label}</div>
              <div className="text-xs text-slate-500 mt-1">{l.sub}</div>
            </div>
          ))}

          {/* Arrow */}
          <div className="flex justify-center text-slate-600">
            <div className="flex flex-col items-center gap-1">
              <div className="w-px h-4 bg-slate-700" />
              <span className="text-xs text-slate-600 font-mono">SDK / API</span>
              <div className="w-px h-4 bg-slate-700" />
            </div>
          </div>

          {/* Services grid */}
          <div className="grid grid-cols-2 md:grid-cols-4 gap-3">
            {services.map((s, i) => (
              <div
                key={i}
                className="rounded-xl border border-slate-800/60 bg-slate-900/40 p-4 text-center hover:border-slate-700/60 transition-colors"
              >
                <div className={`inline-flex mb-2 ${s.color}`}>{s.icon}</div>
                <div className="text-sm font-medium text-white">{s.name}</div>
              </div>
            ))}
          </div>

          {/* Arrow */}
          <div className="flex justify-center">
            <div className="w-px h-8 bg-gradient-to-b from-slate-600 to-slate-800" />
          </div>

          {/* Infrastructure */}
          <div className="grid grid-cols-3 gap-3">
            {infra.map((inf, i) => (
              <div
                key={i}
                className="rounded-xl border border-slate-800/60 bg-slate-900/40 p-4 text-center"
              >
                <div className="inline-flex text-slate-500 mb-2">{inf.icon}</div>
                <div className="text-sm font-medium text-white">{inf.name}</div>
                <div className="text-xs text-slate-600">{inf.sub}</div>
              </div>
            ))}
          </div>
        </div>
      </div>
    </section>
  );
}

/* ------------------------------------------------------------------ */
/*  Security & Trust section                                           */
/* ------------------------------------------------------------------ */
function SecuritySection() {
  const items = [
    {
      icon: <FileCheck className="w-5 h-5" />,
      title: 'SOC 2 Aligned',
      desc: 'Architecture designed against SOC 2 Type II controls from day one. Encryption at rest, RBAC, and complete audit logging.',
    },
    {
      icon: <Lock className="w-5 h-5" />,
      title: 'External Audit',
      desc: 'Active engagement with Tier-1 security auditing firms. Comprehensive threat model and self-audit report prepared.',
    },
    {
      icon: <Eye className="w-5 h-5" />,
      title: 'Append-Only Transparency',
      desc: 'Hash-chained event store with Merkle proof verification. Every decision is cryptographically linked and immutable.',
    },
    {
      icon: <Globe className="w-5 h-5" />,
      title: 'Dual-Chain Verification',
      desc: 'Anchoring to both Ethereum L2 and Solana. No single chain dependency. Proofs are independently verifiable.',
    },
    {
      icon: <Shield className="w-5 h-5" />,
      title: 'Zero-Trust API',
      desc: 'JWT + API key auth with Argon2 hashing, mTLS for internal comms, rate limiting, and CSP headers on every response.',
    },
    {
      icon: <Activity className="w-5 h-5" />,
      title: 'Monitoring Stack',
      desc: 'Prometheus metrics, Grafana dashboards, Loki log aggregation, and alert pipelines for operational visibility.',
    },
  ];

  return (
    <section id="security" className="relative py-24 md:py-32 bg-gradient-to-b from-transparent via-slate-900/50 to-transparent">
      <div className="max-w-7xl mx-auto px-6">
        <div className="text-center mb-16">
          <span className="text-sm font-semibold text-amber-400 tracking-widest uppercase">
            Security & Trust
          </span>
          <h2 className="mt-4 text-3xl md:text-5xl font-bold text-white">
            Built for audit, designed for trust
          </h2>
          <p className="mt-4 text-slate-400 max-w-2xl mx-auto">
            GuardRail is infrastructure for compliance-critical systems. Security
            isn&apos;t a feature — it&apos;s the foundation.
          </p>
        </div>

        <div className="grid gap-5 md:grid-cols-2 lg:grid-cols-3">
          {items.map((item, i) => (
            <div
              key={i}
              className="rounded-xl border border-slate-800/60 bg-slate-900/30 p-6 flex items-start gap-4 hover:border-slate-700/60 transition-colors"
            >
              <div className="shrink-0 w-10 h-10 rounded-lg bg-amber-500/10 text-amber-400 flex items-center justify-center">
                {item.icon}
              </div>
              <div>
                <h3 className="text-sm font-semibold text-white mb-1">{item.title}</h3>
                <p className="text-xs text-slate-500 leading-relaxed">{item.desc}</p>
              </div>
            </div>
          ))}
        </div>
      </div>
    </section>
  );
}

/* ------------------------------------------------------------------ */
/*  Tokenomics teaser                                                  */
/* ------------------------------------------------------------------ */
function Tokenomics() {
  const alloc = [
    { label: 'Community & Ecosystem', pct: 35, color: 'bg-emerald-500' },
    { label: 'Foundation Treasury', pct: 20, color: 'bg-cyan-500' },
    { label: 'Core Team & Advisors', pct: 20, color: 'bg-violet-500' },
    { label: 'Investors & Backers', pct: 15, color: 'bg-amber-500' },
    { label: 'Security & Audits Reserve', pct: 5, color: 'bg-rose-500' },
    { label: 'Public Sale / LBP', pct: 5, color: 'bg-sky-500' },
  ];

  return (
    <section id="tokenomics" className="relative py-24 md:py-32">
      <div className="max-w-5xl mx-auto px-6">
        <div className="text-center mb-16">
          <span className="text-sm font-semibold text-emerald-400 tracking-widest uppercase">
            $GUARD Token
          </span>
          <h2 className="mt-4 text-3xl md:text-5xl font-bold text-white">
            Native utility, not just governance
          </h2>
          <p className="mt-4 text-slate-400 max-w-2xl mx-auto">
            GuardRail&apos;s trust model is secured and decentralized through the $GUARD token —
            required for node staking, protocol fee burns, and DAO governance.
          </p>
        </div>

        <div className="grid md:grid-cols-2 gap-10">
          {/* Utility cards */}
          <div className="space-y-4">
            {[
              {
                icon: <Hexagon className="w-5 h-5 text-emerald-400" />,
                title: 'Guardian Node Staking',
                desc: 'Operators stake $GUARD to run policy verification nodes. Malicious proofs → slashing.',
              },
              {
                icon: <Coins className="w-5 h-5 text-cyan-400" />,
                title: 'Protocol Fee & Burn',
                desc: 'Micro-fees per policy evaluation. Programmatic buy-back and burn with yield to stakers.',
              },
              {
                icon: <Users className="w-5 h-5 text-violet-400" />,
                title: 'DAO Governance',
                desc: 'Token holders govern slashing parameters, emergency pauses, and baseline policy approvals.',
              },
            ].map((u, i) => (
              <div
                key={i}
                className="rounded-xl border border-slate-800/60 bg-slate-900/40 p-5 flex items-start gap-4"
              >
                <div className="shrink-0 mt-0.5">{u.icon}</div>
                <div>
                  <h3 className="text-sm font-semibold text-white">{u.title}</h3>
                  <p className="text-xs text-slate-500 mt-1">{u.desc}</p>
                </div>
              </div>
            ))}
          </div>

          {/* Allocation bar */}
          <div className="rounded-2xl border border-slate-800/60 bg-slate-900/40 p-6">
            <h3 className="text-sm font-semibold text-white mb-1">Token Allocation</h3>
            <p className="text-xs text-slate-600 mb-6">1,000,000,000 $GUARD · Max Supply</p>

            {/* Horizontal stacked bar */}
            <div className="flex rounded-full overflow-hidden h-4 mb-6">
              {alloc.map((a, i) => (
                <div
                  key={i}
                  className={`${a.color} transition-all duration-500`}
                  style={{ width: `${a.pct}%` }}
                  title={`${a.label}: ${a.pct}%`}
                />
              ))}
            </div>

            <div className="space-y-3">
              {alloc.map((a, i) => (
                <div key={i} className="flex items-center justify-between text-xs">
                  <div className="flex items-center gap-2">
                    <div className={`w-2.5 h-2.5 rounded-full ${a.color}`} />
                    <span className="text-slate-400">{a.label}</span>
                  </div>
                  <span className="text-white font-mono">{a.pct}%</span>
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
/*  CTA / Footer                                                       */
/* ------------------------------------------------------------------ */
function Footer() {
  return (
    <footer className="relative border-t border-slate-800/60">
      {/* CTA band */}
      <div className="relative overflow-hidden">
        <div className="absolute inset-0 bg-gradient-to-r from-emerald-500/5 via-cyan-500/5 to-violet-500/5" />
        <div className="relative z-10 max-w-5xl mx-auto px-6 py-20 text-center">
          <h2 className="text-3xl md:text-4xl font-bold text-white mb-4">
            Ready to secure autonomous finance?
          </h2>
          <p className="text-slate-400 mb-8 max-w-xl mx-auto">
            Whether you&apos;re a trading desk, exchange, or DeFi protocol — GuardRail
            gives your AI agents the guardrails to move real money with confidence.
          </p>
          <div className="flex flex-wrap justify-center gap-4">
            <Link
              href="/dashboard"
              className="inline-flex items-center gap-2 rounded-xl bg-emerald-500 px-7 py-3.5 text-sm font-bold text-slate-950 shadow-2xl shadow-emerald-500/20 hover:bg-emerald-400 transition-all"
            >
              Launch Console <ArrowRight className="w-4 h-4" />
            </Link>
            <a
              href="https://github.com/veridicus/guardrail"
              className="inline-flex items-center gap-2 rounded-xl border border-slate-700/60 bg-slate-800/30 px-7 py-3.5 text-sm font-semibold text-slate-300 hover:bg-slate-700/40 transition-all"
            >
              View on GitHub <ExternalLink className="w-3.5 h-3.5" />
            </a>
          </div>
        </div>
      </div>

      {/* Bottom footer */}
      <div className="border-t border-slate-800/40 bg-slate-950">
        <div className="max-w-7xl mx-auto px-6 py-8 flex flex-col md:flex-row items-center justify-between gap-4">
          <div className="flex items-center gap-2 text-sm text-slate-500">
            <Shield className="w-4 h-4 text-emerald-500/60" />
            <span>Veridicus GuardRail</span>
            <span className="text-slate-700">·</span>
            <span>Policy engine for autonomous finance</span>
          </div>
          <div className="flex items-center gap-6 text-xs text-slate-600">
            <a href="/docs/AUDIT_HANDBOOK.md" className="hover:text-slate-400 transition-colors">Audit Handbook</a>
            <a href="/docs/ARCHITECTURE.md" className="hover:text-slate-400 transition-colors">Architecture</a>
            <a href="/docs/TOKENOMICS_LITE_PAPER.md" className="hover:text-slate-400 transition-colors">Tokenomics</a>
            <a href="mailto:security@guardrail.dev" className="hover:text-slate-400 transition-colors">security@guardrail.dev</a>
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
    <main className="min-h-screen bg-slate-950 text-slate-50 overflow-x-hidden">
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
