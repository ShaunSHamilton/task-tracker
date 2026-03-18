import { test, expect } from "@playwright/test";

const testEmail = `e2e-reports-${Date.now()}@example.com`;
const testPassword = "TestPassword123!";

async function register(page: import("@playwright/test").Page) {
  await page.goto("/register");
  await page.getByLabel("Display name").fill("E2E Reports Tester");
  await page.getByLabel("Email").fill(testEmail);
  await page.getByLabel("Password").fill(testPassword);
  await page.getByRole("button", { name: /create account/i }).click();
  await expect(page).toHaveURL("/dashboard");
}

test.describe("Reports", () => {
  test.beforeAll(async ({ browser }) => {
    const page = await browser.newPage();
    await register(page);
    await page.close();
  });

  test("reports page loads and shows empty state", async ({ page }) => {
    await page.goto("/login");
    await page.getByLabel("Email").fill(testEmail);
    await page.getByLabel("Password").fill(testPassword);
    await page.getByRole("button", { name: /sign in/i }).click();

    await page.getByRole("link", { name: /reports/i }).click();
    await expect(page).toHaveURL("/reports");
    await expect(page.getByText(/no reports yet/i)).toBeVisible();
  });

  test("create report dialog opens and validates dates", async ({ page }) => {
    await page.goto("/login");
    await page.getByLabel("Email").fill(testEmail);
    await page.getByLabel("Password").fill(testPassword);
    await page.getByRole("button", { name: /sign in/i }).click();

    await page.goto("/reports");
    await page.getByRole("button", { name: /generate report/i }).click();

    // Generate button should be disabled without dates
    const generateBtn = page.getByRole("button", { name: /^generate$/i });
    await expect(generateBtn).toBeDisabled();

    // Fill dates
    await page.getByLabel("Start date").fill("2026-01-01");
    await page.getByLabel("End date").fill("2026-01-07");

    await expect(generateBtn).toBeEnabled();
  });

  test("report view shows status while generating", async ({ page }) => {
    await page.goto("/login");
    await page.getByLabel("Email").fill(testEmail);
    await page.getByLabel("Password").fill(testPassword);
    await page.getByRole("button", { name: /sign in/i }).click();

    await page.goto("/reports");
    await page.getByRole("button", { name: /generate report/i }).click();
    await page.getByLabel("Start date").fill("2026-01-01");
    await page.getByLabel("End date").fill("2026-01-07");
    await page.getByRole("button", { name: /^generate$/i }).click();

    // Dialog closes and report appears in list
    await expect(page.getByRole("dialog")).not.toBeVisible({ timeout: 5000 });
    // Navigate to the new report
    const reportLinks = page.getByRole("link").filter({ hasText: /Report 2026/ });
    await expect(reportLinks.first()).toBeVisible({ timeout: 5000 });
    await reportLinks.first().click();

    // Should show pending or generating status
    await expect(
      page.getByText(/queued for generation|generating report/i)
    ).toBeVisible({ timeout: 5000 });
  });
});
