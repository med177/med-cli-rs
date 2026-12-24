import dns from "node:dns/promises";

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

async function queryWith(label, servers, domain, type) {
  const resolver = new dns.Resolver();
  if (servers) resolver.setServers(servers);
  const started = Date.now();
  try {
    let records = [];
    if (type === "A") records = await resolver.resolve4(domain);
    else if (type === "AAAA") records = await resolver.resolve6(domain);
    else if (type === "MX")
      records = (await resolver.resolveMx(domain)).map(
        (m) => `${m.priority} ${m.exchange}`
      );
    else if (type === "TXT")
      records = (await resolver.resolveTxt(domain)).map((t) => t.join(""));
    else records = await resolver.resolve(domain, type);
    const ms = Date.now() - started;
    return { label, ms, values: [...records].sort(), error: null };
  } catch (err) {
    return { label, ms: Date.now() - started, values: [], error: err.code || err.message };
  }
}

const args = parseArgs(process.argv.slice(2));
const domain = (args.domain || "").trim();
const type = (args.type || "A").toUpperCase();

if (!domain) {
  console.error("Hata: --domain <alan_adi> gereklidir.");
  process.exit(1);
}

const results = await Promise.all([
  queryWith("Sistem DNS", null, domain, type),
  queryWith("Cloudflare (1.1.1.1)", ["1.1.1.1"], domain, type),
  queryWith("Google (8.8.8.8)", ["8.8.8.8"], domain, type),
]);

console.log(`DNS Karşılaştırma — ${domain} (${type})\n`);
for (const r of results) {
  const body = r.error ? `HATA: ${r.error}` : r.values.join(", ") || "(boş)";
  console.log(`${r.label.padEnd(22)} ${String(r.ms + " ms").padEnd(9)} ${body}`);
}

const sigs = new Set(results.filter((r) => !r.error).map((r) => r.values.join("|")));
console.log(
  sigs.size <= 1
    ? "\nSonuç: Tüm yanıtlar tutarlı."
    : "\nUyarı: Sunucular arasında farklı DNS kayıtları tespit edildi!"
);
