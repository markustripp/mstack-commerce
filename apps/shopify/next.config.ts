import type { NextConfig } from "next";
const config: NextConfig = {
  cacheComponents: true,
  poweredByHeader: false,
  images: { remotePatterns: [{ protocol: "https", hostname: "cdn.shopify.com" }] },
  turbopack: { rules: { "*.css": { as: "*.css", loaders: ["@tailwindcss/turbopack"] } } },
  async redirects() {
    return [
      {
        source: "/admin",
        destination: "https://commerce-cms.headcodecms.com/admin",
        permanent: false,
      },
    ];
  },
};
export default config;
