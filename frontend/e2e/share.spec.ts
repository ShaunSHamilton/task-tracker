import { test, expect } from "@playwright/test";

test.describe("Public share page", () => {
  test("invalid share token shows not-found message", async ({ page }) => {
    await page.goto("/share/00000000deadbeef");
    await expect(page.getByText(/report not found/i)).toBeVisible();
  });

  test("share page has no login requirement", async ({ page }) => {
    // Visit share page without any auth — should not redirect to /login
    await page.goto("/share/any-token-here");
    await expect(page).toHaveURL(/\/share\//);
  });
});
