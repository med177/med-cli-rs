import fs from "node:fs";

function parseArgs(argv) {
  const out = {};
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a.startsWith("--") && i + 1 < argv.length) {
      out[a.slice(2)] = argv[i + 1];
      i++;
    }
  }
  return out;
}

function interpolate(str, vars) {
  if (typeof str !== "string") return str;
  return str.replace(/\{\{\s*([^}\s]+)\s*\}\}/g, (_, key) =>
    key in vars ? String(vars[key]) : `{{${key}}}`
  );
}

const args = parseArgs(process.argv.slice(2));
const colPath = args.collection || "sample_collection.json";
const envName = args.env || "dev";
const reqName = (args.request || "").trim();

if (!fs.existsSync(colPath)) {
  console.error(`Koleksiyon dosyası bulunamadı: ${colPath}`);
  process.exit(1);
}

const collection = JSON.parse(fs.readFileSync(colPath, "utf8").replace(/^\uFEFF/, ""));
const vars = (collection.environments && collection.environments[envName]) || {};
const requests = collection.requests || [];

if (!reqName) {
  console.log(`Koleksiyon: ${colPath} | Ortam: ${envName}`);
  console.log(`Değişkenler: ${JSON.stringify(vars)}\n`);
  console.log("Kayıtlı İstekler:");
  for (const r of requests) {
    console.log(`  - ${r.name}: ${r.method || "GET"} ${interpolate(r.url, vars)}`);
  }
  process.exit(0);
}

const target = requests.find((r) => r.name === reqName);
if (!target) {
  console.error(`İstek bulunamadı: '${reqName}'`);
  process.exit(1);
}

const url = interpolate(target.url, vars);
const method = (target.method || "GET").toUpperCase();
const headers = {};
for (const [k, v] of Object.entries(target.headers || {})) {
  headers[k] = interpolate(v, vars);
}
const body = target.body ? interpolate(target.body, vars) : undefined;

const started = Date.now();
const res = await fetch(url, { method, headers, body });
const elapsed = Date.now() - started;
const text = await res.text();

console.log(`${method} ${url} -> HTTP ${res.status} (${elapsed} ms)\n`);
console.log(text);
