import type { Page } from "@playwright/test";
import { expect, test } from "./home";

const PLUGIN_MEMORY_MIB = 24;

test.afterEach(async ({ home }, about) => {
  if (about.status !== about.expectedStatus) {
    await about.attach("portal.log", { body: home.portalLog() });
  }
});

async function addWidget(page: Page, offer: string, room: string, size?: string) {
  await page.getByRole("button", { name: "Add widget", exact: true }).first().click();
  await page.locator(".offers").getByText(offer, { exact: true }).click();
  const sheet = page.getByRole("dialog");
  await sheet.locator("select").first().selectOption({ label: room });
  if (size) {
    await sheet.getByRole("button", { name: size, exact: true }).click();
  }
  await sheet.getByRole("button", { name: "Add", exact: true }).click();
  await expect(sheet).toHaveCount(0);
}

test("from an empty home to the weather on the dashboard", async ({ page, home }) => {
  const errors: string[] = [];
  page.on("pageerror", (error) => errors.push(error.message));
  const weather = page.frameLocator("iframe");

  await test.step("the first person makes an account", async () => {
    await page.goto(home.address);
    await page.locator("input[name=username]").fill("Ala");
    await page.locator("input[type=password]").fill("correct horse battery");
    await page.locator("button[type=submit]").click();
    await page.getByRole("complementary", { name: "Safety" }).getByRole("button").last().click();
  });

  await test.step("the plugin is installed from a file", async () => {
    await page.goto(`${home.address}/settings/plugins`);
    await page.locator("input[type=file]").first().setInputFiles(home.package);
    await page.getByRole("button", { name: "Install", exact: true }).click();
    await expect(page.getByText("Running").first()).toBeVisible();
  });

  await test.step("a town is found and added with a parcel locker for its air", async () => {
    await page.goto(`${home.address}/open/open-weather`);
    await weather.getByRole("searchbox", { name: "Town" }).fill("Zielonka");
    await weather.getByRole("button", { name: /Zielonka.+mazowieckie/ }).click();
    await weather.getByRole("button", { name: "Provider: Air" }).click();
    await weather.getByRole("button", { name: /^InPost/ }).click();
    await weather.getByRole("button", { name: /WAW01X/ }).click();
    await expect(weather.getByRole("button", { name: "Provider: Air" })).toHaveText("InPost");
    await weather.getByRole("button", { name: "Add", exact: true }).click();
    await expect(weather.getByRole("heading", { name: "Zielonka" })).toBeVisible();
    await expect(weather.locator(".hero")).toContainText("−1.2°");
    await expect(weather.locator(".warning").first()).toContainText("Freezing rain");
    await expect(weather.locator("footer")).toContainText("InPost");
  });

  await test.step("the place gets another name and another provider", async () => {
    await weather.getByRole("button", { name: "Rename" }).click();
    await weather.getByRole("textbox", { name: "Name" }).fill("Garden");
    await weather.getByRole("button", { name: "Save" }).click();
    await expect(weather.getByRole("heading", { name: "Garden" })).toBeVisible();
    await weather.getByRole("button", { name: "Provider: Forecast" }).click();
    await weather.getByRole("button", { name: /^MET Norway/ }).click();
    await expect(weather.getByRole("button", { name: "Provider: Forecast" })).toHaveText("MET Norway");
  });

  await test.step("the widgets of the place are on the dashboard", async () => {
    await page.getByRole("link", { name: "Open Home" }).click();
    await page.getByRole("button", { name: "New dashboard" }).click();
    await page.getByRole("dialog").getByLabel("Name").fill("Weather");
    await page.getByRole("button", { name: "Create" }).click();
    const offers = [
      ["Outside", "Small", "−1.2°"],
      ["Air", "Wide", "PM2.5"],
      ["Hours", undefined, "°"],
      ["Warning", "Mini", "Freezing rain"],
      ["Airing", undefined, "Air briefly"],
    ] as const;
    for (const [offer, size] of offers) {
      await addWidget(page, offer, "Garden", size);
    }
    await page.getByRole("button", { name: "Done" }).click();
    const faces = page.locator(".board > .widget");
    await expect(faces).toHaveCount(offers.length);
    for (const [index, [, , shown]] of offers.entries()) {
      await expect(faces.nth(index).frameLocator("iframe").locator(".face")).toContainText(shown);
    }
    await page.screenshot({ path: test.info().outputPath("dashboard.png") });
  });

  await test.step("a person who reads Fahrenheit gets it everywhere", async () => {
    await page.goto(`${home.address}/settings/account`);
    await page.getByLabel("Temperature").selectOption("°F");
    await page.goto(`${home.address}/open/open-weather`);
    await expect(weather.locator(".hero")).toContainText("30°");
    await page.goto(`${home.address}/settings/account`);
    await page.getByLabel("Temperature").selectOption("°C");
    await expect(page.getByLabel("Temperature")).toHaveValue("celsius");
  });

  await test.step("everything is still there after a restart", async () => {
    await home.restartPortal();
    await expect(async () => {
      await page.goto(`${home.address}/open/open-weather`);
      await expect(weather.getByRole("heading", { name: "Garden" })).toBeVisible({ timeout: 5_000 });
    }).toPass({ timeout: 60_000 });
    await expect(weather.locator(".hero")).toContainText("−1.2°");
  });

  await test.step("nothing broke on the way, and little memory is held", async () => {
    expect(errors).toEqual([]);
    const memory = home.memoryOf("bin/open-weather-plugin");
    console.log(`the plugin holds ${memory.toFixed(1)} MiB`);
    expect(memory).toBeLessThan(PLUGIN_MEMORY_MIB);
  });
});
