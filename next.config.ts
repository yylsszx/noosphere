import type { NextConfig } from "next";

const isStatic = process.env.BUILD_MODE === "static";

const nextConfig: NextConfig = {
  ...(isStatic
    ? {
        // Static export for Cloudflare Pages / any static host.
        // (The copilot API route is temporarily moved out by
        // scripts/build-static.sh; the chat UI auto-falls back to the
        // local expert mode when the endpoint is absent.)
        output: "export" as const,
      }
    : {
        cacheComponents: true,
        partialPrefetching: true,
      }),
  turbopack: {
    rules: {
      "*.css": {
        loaders: ["@tailwindcss/turbopack"],
        as: "*.css",
      },
    },
  },
};

export default nextConfig;
