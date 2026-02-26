/** @type {import('next').NextConfig} */
const path = require('path');

const nextConfig = {
  reactStrictMode: true,
  output: 'export',
  images: {
    unoptimized: true, // Required for static export
  },
  turbopack: {
    root: path.resolve(__dirname),
  },
  trailingSlash: true, // Better for Cloudflare Pages routing
};

module.exports = nextConfig;
