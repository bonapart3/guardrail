import type { Metadata } from 'next';
import { Inter } from 'next/font/google';
import './globals.css';

const inter = Inter({ subsets: ['latin'] });

export const metadata: Metadata = {
  title: 'GuardRail - Compliance Layer for Autonomous Finance',
  description:
    'Give your AI agents the freedom to move money with the guardrails to stay compliant. Policy enforcement, audit trails, and blockchain anchoring in one platform.',
  keywords: [
    'crypto compliance',
    'AI trading',
    'blockchain security',
    'policy engine',
    'audit trail',
    'DeFi compliance',
    'autonomous finance',
  ],
  authors: [{ name: 'GuardRail' }],
  openGraph: {
    title: 'GuardRail - Compliance Layer for Autonomous Finance',
    description:
      'Give your AI agents the freedom to move money with the guardrails to stay compliant.',
    type: 'website',
    siteName: 'GuardRail',
  },
  twitter: {
    card: 'summary_large_image',
    title: 'GuardRail - Compliance Layer for Autonomous Finance',
    description:
      'Give your AI agents the freedom to move money with the guardrails to stay compliant.',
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
      <body className={inter.className}>{children}</body>
    </html>
  );
}
