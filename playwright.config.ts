import { defineConfig } from "@playwright/test";
const baseURL = "http://127.0.0.1:4173";
export default defineConfig({
  testDir: "e2e",
  webServer: {
    command: "pnpm exec vite preview --host 127.0.0.1 --strictPort",
    url: baseURL,
  },
  use: {
    baseURL,
    launchOptions: { executablePath: process.env.CHROMIUM_PATH },
  },
});
