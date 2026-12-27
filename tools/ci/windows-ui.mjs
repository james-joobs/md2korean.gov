// Exercise the real packaged WebView2 process on an isolated Windows runner.
// Only this child process gets a temporary loopback debugging endpoint.
import { spawn, execFileSync } from "node:child_process";
import { createServer } from "node:net";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { once } from "node:events";
import { mkdtempSync, readFileSync, writeFileSync } from "node:fs";
import { setTimeout as delay } from "node:timers/promises";
import assert from "node:assert/strict";

const [, , exe, file, screenshot] = process.argv;
const source = readFileSync(file, "utf8");
const profile = mkdtempSync(join(tmpdir(), "md2gov-ui-"));
const server = createServer();
server.listen(0, "127.0.0.1");
await once(server, "listening");
const { port } = server.address();
server.close();
await once(server, "close");
const app = spawn(exe, [], {
  env: {
    ...process.env,
    WEBVIEW2_USER_DATA_FOLDER: profile,
    WEBVIEW2_ADDITIONAL_BROWSER_ARGUMENTS: `--remote-debugging-port=${port}`,
  },
  stdio: "inherit",
});
let socket,
  seq = 0;
async function waitFor(task, description) {
  const end = Date.now() + 22000;
  let last;
  do {
    if (app.exitCode !== null) throw Error("App exited with " + app.exitCode);
    try {
      last = await task();
      if (last) return last;
    } catch (e) {
      last = String(e) + " " + (e.cause || "");
    }
    await delay(300);
  } while (Date.now() < end);
  throw Error(`Timed out waiting for ${description}: ${last}`);
}
function rpc(method, params = {}) {
  return new Promise((resolve, reject) => {
    const id = ++seq;
    const timer = setTimeout(() => {
      socket.removeEventListener("message", receive);
      reject(Error(method + " timeout"));
    }, 10000);
    function receive(event) {
      const data = JSON.parse(event.data);
      if (data.id !== id) return;
      clearTimeout(timer);
      socket.removeEventListener("message", receive);
      if (data.error || data.result?.exceptionDetails)
        reject(
          Error(JSON.stringify(data.error ?? data.result.exceptionDetails)),
        );
      else resolve(data.result);
    }
    socket.addEventListener("message", receive);
    socket.send(JSON.stringify({ id, method, params }));
  });
}
const evaluate = async (expression) =>
  (await rpc("Runtime.evaluate", { expression, returnByValue: true })).result
    .value;
try {
  console.log("WebView2 port", port);
  const base = `http://127.0.0.1:${port}`;
  const page = await waitFor(
    async () =>
      (await (await fetch(base + "/json/list")).json()).find(
        (x) => x.type === "page" && x.webSocketDebuggerUrl,
      ),
    "WebView2",
  );
  console.log(
    "WebView2",
    (await (await fetch(base + "/json/version")).json()).Browser,
  );
  socket = new WebSocket(page.webSocketDebuggerUrl);
  await once(socket, "open", { signal: AbortSignal.timeout(10000) });
  await waitFor(
    () =>
      evaluate(
        "document.getElementById('rule')?.value && document.getElementById('source')?.oninput != null",
      ),
    "native IPC initialization",
  );
  console.log("Editor ready", await evaluate("document.title"));
  await evaluate(
    `(()=>{const el=document.getElementById("source");el.value=${JSON.stringify(source)};el.dispatchEvent(new Event("input",{bubbles:true}));})()`,
  );
  await waitFor(
    () =>
      evaluate(
        "document.querySelector('#pickList button:not(:disabled)')?.innerText.includes('보조사업자 선정 공고')",
      ),
    "recommended original",
  );
  await evaluate("document.getElementById('pickCompare').click()");
  await waitFor(
    () =>
      evaluate(
        "document.getElementById('pickDialog').open && document.querySelector('#pickPages img')?.naturalWidth>0",
      ),
    "comparison preview",
  );
  await evaluate("document.querySelector('#pickPages button').click()");
  await waitFor(
    () =>
      evaluate(
        "document.getElementById('rule').value==='form-6c1eff438243562f' && !document.getElementById('save').disabled && document.getElementById('paper').naturalWidth>0",
      ),
    "applied HWPX page",
  );
  const info = await evaluate(
    "document.getElementById('matchInfo').textContent",
  );
  console.log("Selected original", info);
  assert.match(info, /7\s*\/\s*7/);
  assert.equal(
    await evaluate("document.getElementById('source').value"),
    source.replaceAll("\r\n", "\n"),
  );
  if (screenshot) {
    const shot = await rpc("Page.captureScreenshot", { format: "png" });
    writeFileSync(screenshot, Buffer.from(shot.data, "base64"));
  }
  await evaluate("document.getElementById('pickUndo').click()");
  await waitFor(
    () =>
      evaluate(
        "document.getElementById('rule').value==='report' && !document.getElementById('save').disabled",
      ),
    "undo",
  );
  console.log(
    "Windows WebView2 start, input, compare, apply, preview and undo passed",
  );
} catch (e) {
  console.log(execFileSync("powershell.exe", ["-NoProfile", "-Command", `Get-Process -Id ${app.pid} | Format-List MainWindowTitle,Responding; Get-CimInstance Win32_Process -Filter "ParentProcessId = ${app.pid}" | ForEach-Object { $_.Name; $_.CommandLine -split " " | Where-Object { $_ -match "debugging|user-data|webview-switches" }; }; Add-Type -AssemblyName UIAutomationClient; $a = [System.Windows.Automation.AutomationElement]::FromHandle((Get-Process -Id ${app.pid}).MainWindowHandle); $a.FindAll([System.Windows.Automation.TreeScope]::Descendants,[System.Windows.Automation.Condition]::TrueCondition) | Select-Object -First 70 | ForEach-Object { $_.Current.AutomationId + " " + $_.Current.Name.Substring(0, [Math]::Min(50, $_.Current.Name.Length)) }`],{encoding:"utf8"}));
  throw e;
} finally {
  socket?.close();
  if (app.exitCode === null) app.kill();
}
