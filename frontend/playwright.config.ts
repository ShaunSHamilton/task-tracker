import { defineConfig, devices } from "@playwright/test";

export default defineConfig({
  testDir: "./e2e",
  fullyParallel: false,
  forbidOnly: !!process.env.CI,
  retries: process.env.CI ? 1 : 0,
  workers: 1,
  reporter: process.env.CI ? "github" : "list",

  use: {
    baseURL: process.env.BASE_URL ?? "http://localhost:5173",
    trace: "on-first-retry",
  },

  projects: [
    {
      name: "chromium",
      use: { ...devices["Desktop Chrome"] },
    },
  ],

  // In CI, the servers are started externally (see e2e workflow).
  // Locally, start them automatically.
  webServer: process.env.CI
    ? undefined
    : [
        {
          command:
            "DATABASE_URL=${DATABASE_URL:-postgres://task_tracker:task_tracker@localhost:5432/task_tracker_dev} " +
            "REDIS_URL=${REDIS_URL:-redis://localhost:6379} " +
            "JWT_SECRET=dev-secret " +
            "GITHUB_CLIENT_ID=placeholder GITHUB_CLIENT_SECRET=placeholder " +
            "GOOGLE_CLIENT_ID=placeholder GOOGLE_CLIENT_SECRET=placeholder " +
            "DO_SPACES_KEY=placeholder DO_SPACES_SECRET=placeholder " +
            "DO_SPACES_BUCKET=placeholder DO_SPACES_ENDPOINT=http://localhost " +
            "ANTHROPIC_API_KEY=placeholder " +
            "APP_BASE_URL=http://localhost:8080 " +
            "FRONTEND_BASE_URL=http://localhost:5173 " +
            "cargo run --bin api",
          port: 8080,
          reuseExistingServer: true,
          cwd: "..",
          timeout: 60_000,
        },
        {
          command: "bun run dev",
          port: 5173,
          reuseExistingServer: true,
        },
      ],
});
