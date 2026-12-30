import type { Metadata } from 'next';
import { DM_Sans, JetBrains_Mono } from 'next/font/google';
import { SpeedInsights } from '@vercel/speed-insights/next';
import './globals.css';

const sans = DM_Sans({
  subsets: ['latin'],
  variable: '--font-sans',
  weight: ['300', '400', '500', '600', '700'],
});

const mono = JetBrains_Mono({
  subsets: ['latin'],
  variable: '--font-mono',
  weight: ['400', '500'],
});

export const metadata: Metadata = {
  title: 'Veridicus — Policy Engine for Autonomous Finance',
  description:
    'Veridicus is the trust layer between AI agents and real money. Drop-in policy enforcement, tamper-evident audit trails, and cross-chain Merkle anchoring for exchanges, trading desks, and RWA platforms.',
  keywords: [
    'veridicus',
    'AI agent compliance',
    'crypto policy engine',
    'autonomous finance',
    'blockchain security',
    'OPA Rego',
    'merkle anchoring',
    'audit trail',
    'DeFi compliance',
    'trading bot controls',
    'SOC 2',
    '$GUARD token',
  ],
  authors: [{ name: 'Veridicus' }],
  openGraph: {
    title: 'Veridicus — Policy Engine for Autonomous Finance',
    description:
      'The trust layer between AI agents and real money. Policy enforcement, audit trails, and cross-chain anchoring.',
    type: 'website',
    siteName: 'Veridicus',
  },
  twitter: {
    card: 'summary_large_image',
    title: 'Veridicus — Policy Engine for Autonomous Finance',
    description:
      'The trust layer between AI agents and real money. Policy enforcement, audit trails, and cross-chain anchoring.',
  },
  robots: {
    index: true,
    follow: true,
  },
};

export default function RootLayout({
  children,
}: {
  children: React.ReactNode;
}) {
  return (
    <html lang="en" className="dark">
      <body className={`${sans.variable} ${mono.variable} ${sans.className}`}>
        {children}
        <SpeedInsights />
      </body>
    </html>
  );
}
