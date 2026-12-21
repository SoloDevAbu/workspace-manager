import { defineConfig } from "vitest/config";
import react from "@vitejs/plugin-react";
export default defineConfig({
  build: {
    manifest: true,
    rollupOptions: { input: { main: "index.html", quick: "quick.html" } },
    modulePreload: false,
    minify: "terser",
    terserOptions: { module: true, ecma: 2020, compress: { passes: 2 } },
  },
  plugins: [react()],
  server: { host: "127.0.0.1", port: 1420, strictPort: true },
  test: { environment: "jsdom", include: ["src/**/*.test.tsx"] },
});
