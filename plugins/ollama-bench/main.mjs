function parseArgs(argv) {
  const out = {};
  for (let i = 0; i < argv.length; i++) {
    const a = argv[i];
    if (a.startsWith("--") && i + 1 < argv.length) {
      out[a.slice(2)] = argv[++i];
    }
  }
  return out;
}

const args = parseArgs(process.argv.slice(2));
const baseUrl = (args.url || "http://localhost:11434").replace(/\/+$/, "");
const prompt = args.prompt || "Rust dilinin 3 temel avantajını tek cümleyle özetle.";
let models = (args.models || "")
  .split(",")
  .map((s) => s.trim())
  .filter(Boolean);

if (models.length === 0) {
  const tagsRes = await fetch(`${baseUrl}/api/tags`);
  if (!tagsRes.ok) {
    console.error(`Ollama modelleri alınamadı (HTTP ${tagsRes.status}).`);
    process.exit(1);
  }
  const tags = await tagsRes.json();
  models = (tags.models || [])
    .map((m) => m.name)
    .filter((n) => !n.includes("embed") && !n.includes("bge-m3"));
}

if (models.length === 0) {
  console.error("Test edilecek Ollama modeli bulunamadı.");
  process.exit(1);
}

console.log(`Ollama Benchmark — ${baseUrl}`);
console.log(`Prompt: "${prompt}"\n`);
console.log("MODEL                    SÜRE (sn)   TOKEN    HIZ (tok/sn)   DURUM");
console.log("-".repeat(72));

for (const model of models) {
  const started = Date.now();
  try {
    const res = await fetch(`${baseUrl}/api/generate`, {
      method: "POST",
      headers: { "Content-Type": "application/json" },
      body: JSON.stringify({ model, prompt, stream: false }),
    });
    if (!res.ok) {
      console.log(`${model.padEnd(24)} -           -        -              HTTP ${res.status}`);
      continue;
    }
    const data = await res.json();
    const totalSec = (Date.now() - started) / 1000;
    const evalCount = Number(data.eval_count) || 0;
    const evalDurSec = (Number(data.eval_duration) || 0) / 1e9;
    const tps = evalDurSec > 0 ? evalCount / evalDurSec : 0;
    console.log(
      `${model.padEnd(24)} ${totalSec.toFixed(2).padEnd(11)} ${String(evalCount).padEnd(8)} ${tps.toFixed(1).padEnd(14)} OK`
    );
  } catch (err) {
    console.log(`${model.padEnd(24)} -           -        -              ${err.message}`);
  }
}
