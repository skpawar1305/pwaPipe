import { defineConfig } from "vite";
import { sveltekit } from "@sveltejs/kit/vite";
import adapter from "@sveltejs/adapter-static";

// SvelteKit 3 reads its config from here (no svelte.config.js).
//
// The proxy is mounted under /api by the dev server, so the app is same-origin
// and CORS never applies. In a static deployment the same path must be served
// by whatever hosts the app (see proxy/README).
export default defineConfig({
  plugins: [
    sveltekit({
      adapter: adapter({
        pages: "build",
        assets: "build",
        precompress: false,
        fallback: "200.html",
      }),
      paths: { relative: false },
    }),
  ],
  server: {
    port: 5173,
    proxy: {
      "/api": {
        target: "http://127.0.0.1:8081",
        changeOrigin: true,
        rewrite: (p) => p.replace(/^\/api/, ""),
      },
    },
  },
});
