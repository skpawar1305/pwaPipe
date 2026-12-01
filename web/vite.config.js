import { defineConfig } from "vite";
import { sveltekit } from "@sveltejs/kit/vite";
import adapter from "@sveltejs/adapter-static";

// SvelteKit 3 reads its config from here (no svelte.config.js).
//
// BASE_PATH exists for GitHub Pages *project* sites, which serve from
// https://<user>.github.io/<repo>/ rather than the domain root. Everything in
// the app (manifest, service worker, proxy URL) derives from it so the same
// build works at "/" and at "/pwaPipe/".
const base = process.env.BASE_PATH ?? "";

export default defineConfig({
  plugins: [
    sveltekit({
      adapter: adapter({
        pages: "build",
        assets: "build",
        precompress: false,
        fallback: "200.html",
      }),
      paths: { base, relative: false },
    }),
  ],
  server: {
    port: 5173,
    // The dev server mounts the proxy at /api so the app is same-origin and
    // CORS never applies.
    proxy: {
      "/api": {
        target: "http://127.0.0.1:8081",
        changeOrigin: true,
        rewrite: (p) => p.replace(/^\/api/, ""),
      },
    },
  },
});
