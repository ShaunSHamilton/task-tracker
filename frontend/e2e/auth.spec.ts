import { test, expect } from "@playwright/test";

// Use a unique email per test run to avoid conflicts
const testEmail = `e2e-${Date.now()}@example.com`;
const testPassword = "TestPassword123!";
const testDisplayName = "E2E Tester";

test.describe("Authentication", () => {
  test("register → redirects to dashboard", async ({ page }) => {
    await page.goto("/register");
    await page.getByLabel("Display name").fill(testDisplayName);
    await page.getByLabel("Email").fill(testEmail);
    await page.getByLabel("Password").fill(testPassword);
    await page.getByRole("button", { name: /create account/i }).click();

    await expect(page).toHaveURL("/dashboard");
    await expect(page.getByText(testEmail)).toBeVisible();
  });

  test("login with valid credentials → dashboard", async ({ page }) => {
    await page.goto("/login");
    await page.getByLabel("Email").fill(testEmail);
    await page.getByLabel("Password").fill(testPassword);
    await page.getByRole("button", { name: /sign in/i }).click();

    await expect(page).toHaveURL("/dashboard");
  });

  test("login with wrong password → stays on login", async ({ page }) => {
    await page.goto("/login");
    await page.getByLabel("Email").fill(testEmail);
    await page.getByLabel("Password").fill("wrongpassword");
    await page.getByRole("button", { name: /sign in/i }).click();

    await expect(page).toHaveURL("/login");
  });

  test("sign out → redirects to login", async ({ page }) => {
    // Log in first
    await page.goto("/login");
    await page.getByLabel("Email").fill(testEmail);
    await page.getByLabel("Password").fill(testPassword);
    await page.getByRole("button", { name: /sign in/i }).click();
    await expect(page).toHaveURL("/dashboard");

    // Sign out
    await page.getByRole("button", { name: /sign out/i }).click();
    await expect(page).toHaveURL("/login");
  });

  test("unauthenticated user is redirected from dashboard", async ({ page }) => {
    await page.goto("/dashboard");
    await expect(page).toHaveURL(/\/login/);
  });
});
