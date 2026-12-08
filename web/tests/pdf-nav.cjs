const assert = require("node:assert/strict");
const { spawn } = require("node:child_process");
const fs = require("node:fs");
const os = require("node:os");
const path = require("node:path");
const { chromium } = require("playwright-core");

const root = path.resolve(__dirname, "../..");
const binary = path.join(root, "target/debug/readwise-web");
const fixture = path.join(__dirname, "fixtures/vector-figure.pdf");
const temp = fs.mkdtempSync(path.join(os.tmpdir(), "readwise-web-pdf-nav-"));
let server, browser;
const errors = [];

async function start() {
  server = spawn(binary, [], {
    cwd: root,
    env: {
      ...process.env,
      READWISE_WEB_DATA_DIR: path.join(temp, "data"),
      READWISE_WEB_BIND: "127.0.0.1:0",
    },
    stdio: ["ignore", "pipe", "pipe"],
  });
  let log = "";
  return new Promise((resolve, reject) => {
    const onData = chunk => {
      log += chunk.toString();
      const match = log.match(/http:\/\/127\.0\.0\.1:\d+/);
      if (match) resolve(match[0]);
    };
    server.stdout.on("data", onData);
    server.stderr.on("data", onData);
    server.once("exit", code => reject(new Error(`server exited (${code}): ${log}`)));
  });
}

async function stop() {
  if (!server || server.exitCode !== null) return;
  await new Promise(resolve => {
    server.once("exit", resolve);
    server.kill("SIGINT");
  });
}

async function run() {
  const base = await start();
  const executablePath = process.env.READWISE_CHROMIUM
    || (process.platform === "darwin" ? "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome" : undefined);
  browser = await chromium.launch({ headless: true, ...(executablePath ? { executablePath } : {}) });
  const context = await browser.newContext({ viewport: { width: 1280, height: 900 } });
  const page = await context.newPage();
  page.on("pageerror", error => errors.push(error.message));

  const ready = async () => {
    await page.locator('body[data-browser-ready="true"]').waitFor();
    await page.waitForTimeout(150);
  };
  const post = async (route, data) => {
    const r = await page.request.post(`${base}${route}`, {
      headers: { "x-readwise-request": "1" },
      data,
    });
    assert.equal(r.status(), 200, await r.text());
    return r.json();
  };

  await page.goto(base);
  await ready();
  await post("/api/preferences", { turn_mode: "scroll", columns: "one", language: "zh-CN" });
  await page.locator("#book-upload").setInputFiles(fixture);
  await page.locator('#import-results [data-state="success"] a').waitFor({ timeout: 60000 });
  const id = (await page.locator("#import-results a").getAttribute("href")).split("/").at(-1);

  const stripIsolates = s => s.replace(/[\u2068\u2069]/g, "").trim();

  // 1. Scroll mode: page labels (never "章"), no spontaneous append before user intent,
  //    then seamless append on click / wheel without full-page reload.
  await page.goto(`${base}/read/${id}/0`);
  await ready();
  const kickerText = stripIsolates(await page.locator(".chapter-kicker").textContent());
  assert.match(kickerText, /第\s*1\s*\/\s*6\s*页/, `expected PDF page label, got: ${kickerText}`);
  assert.ok(!kickerText.includes("章"), `PDF without outline must not say 章: ${kickerText}`);
  assert.equal(await page.locator("#footer-next-link").textContent().then(s => s.trim()), "下一页 →");
  assert.equal(await page.locator(".pdf-page-group").count(), 0, "must not spontaneously append before user scroll");

  await page.evaluate(() => { window.__articleNode = document.querySelector("#reading-content"); });
  await page.locator("#load-next-pdf-page").click();
  await page.locator('.pdf-page-group[data-chapter="1"]').waitFor();
  assert.equal(await page.evaluate(() => window.__articleNode === document.querySelector("#reading-content")), true, "append must keep same article DOM without reload");
  assert.equal(await page.locator(".pdf-page-divider").count(), 0, "must not insert mid-page '第xx/xx页' dividers");
  // Footer next link advances past the appended page (now pointing to page index 2).
  assert.equal(await page.locator("#footer-next-link").getAttribute("href"), `/read/${id}/2`);

  // Wheel scroll down also auto-appends subsequent pages seamlessly right through the end
  // without any mid-page page-number dividers.
  await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight));
  await page.mouse.wheel(0, 600);
  await page.locator('.pdf-page-group[data-chapter="2"]').waitFor();
  assert.equal(await page.locator(".pdf-page-divider").count(), 0, "must never render mid-page page dividers");

  // Scrolling onto an appended page (bringing its first block to the top reading line)
  // updates the top kicker and browser URL cleanly without reload.
  await page.setViewportSize({ width: 1280, height: 360 });
  await page.evaluate(() => {
    const el = document.querySelector('.pdf-page-group[data-chapter="1"] .reader-block');
    const toolbarBottom = document.querySelector(".reader-toolbar").getBoundingClientRect().bottom;
    window.scrollBy(0, el.getBoundingClientRect().top - toolbarBottom - 8);
  });
  await page.waitForFunction(() => location.pathname.endsWith("/1"));
  assert.match(stripIsolates(await page.locator(".chapter-kicker").textContent()), /第\s*2\s*\/\s*6\s*页/);
  await page.setViewportSize({ width: 1280, height: 900 });

  // 2. Paged (slide) mode: #next-page / ArrowRight flips through all screens of PDF page 1
  //    and then seamlessly crosses into PDF page 2; ArrowLeft from screen 0 crosses back
  //    and lands on the last screen of PDF page 1 (cleaning ?edge=end).
  await post("/api/preferences", { turn_mode: "slide", columns: "one", language: "zh-CN" });
  await page.goto(`${base}/read/${id}/0`);
  await ready();
  assert.equal(await page.locator("#pdf-stream-controls").isVisible(), false, "scroll append controls hidden in paged mode");
  const initialScreens = Number(await page.locator("#reading-content").getAttribute("data-pages"));
  for (let s = 0; s < initialScreens; s++) {
    assert.equal(await page.locator("#next-page").isDisabled(), false, `next-page must stay enabled on screen ${s + 1}/${initialScreens}`);
    await page.locator("#next-page").click();
    if (s + 1 < initialScreens) {
      await page.waitForFunction(expected => Number(document.querySelector("#reading-content").dataset.page) === expected, s + 1);
    }
  }
  await page.waitForURL(`**/read/${id}/1`);
  await ready();
  assert.match(stripIsolates(await page.locator(".chapter-kicker").textContent()), /第\s*2\s*\/\s*6\s*页/);

  assert.equal(await page.locator("#previous-page").isDisabled(), false, "previous-page must stay enabled to cross back");
  await page.keyboard.press("ArrowLeft");
  await page.waitForURL(`**/read/${id}/0`);
  await ready();
  assert.match(stripIsolates(await page.locator(".chapter-kicker").textContent()), /第\s*1\s*\/\s*6\s*页/);
  assert.equal(
    Number(await page.locator("#reading-content").getAttribute("data-page")),
    Number(await page.locator("#reading-content").getAttribute("data-pages")) - 1,
    "flipping backwards across PDF page boundary must land on previous page's last screen",
  );
  assert.equal(new URL(page.url()).search, "", "?edge=end query parameter should be cleaned");

  assert.deepEqual(errors, []);
  console.log("PASS: PDF page labels, continuous scroll append without reload, active-page URL/kicker sync, and seamless paged cross-page turning");
}

run()
  .catch(error => {
    console.error(error);
    process.exitCode = 1;
  })
  .finally(async () => {
    await browser?.close();
    await stop();
    fs.rmSync(temp, { recursive: true, force: true });
  });
