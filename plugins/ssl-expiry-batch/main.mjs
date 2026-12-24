import tls from "node:tls";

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

function checkCert(entry) {
  const [host, portStr] = entry.split(":");
  const port = Number(portStr) || 443;
  return new Promise((resolve) => {
    const socket = tls.connect(
      { host, port, servername: host, rejectUnauthorized: false, timeout: 5000 },
      () => {
        const cert = socket.getPeerCertificate();
        socket.end();
        if (!cert || !cert.valid_to) {
          resolve({ entry, ok: false, error: "Sertifika okunamadı" });
          return;
        }
        const exp = new Date(cert.valid_to);
        const days = Math.floor((exp.getTime() - Date.now()) / (1000 * 60 * 60 * 24));
        const issuer = cert.issuer?.O || cert.issuer?.CN || "-";
        resolve({
          entry,
          ok: true,
          days,
          validTo: exp.toISOString().slice(0, 10),
          issuer,
        });
      }
    );
    socket.on("timeout", () => {
      socket.destroy();
      resolve({ entry, ok: false, error: "Zaman aşımı" });
    });
    socket.on("error", (err) => {
      resolve({ entry, ok: false, error: err.code || err.message });
    });
  });
}

const args = parseArgs(process.argv.slice(2));
const list = (args.domains || "")
  .split(",")
  .map((s) => s.trim())
  .filter(Boolean);
const warnDays = Number(args["warn-days"]) || 30;

if (list.length === 0) {
  console.error("Hata: --domains example.com,github.com şeklinde domain girin.");
  process.exit(1);
}

const results = await Promise.all(list.map(checkCert));
results.sort((a, b) => (a.days ?? -9999) - (b.days ?? -9999));

console.log("DOMAIN                        DURUM      KALAN    BİTİŞ       SAĞLAYICI");
console.log("-".repeat(78));
for (const r of results) {
  if (!r.ok) {
    console.log(`${r.entry.padEnd(29)} HATA       -        -           ${r.error}`);
  } else {
    const status = r.days < 0 ? "SÜRESİ DOLDU" : r.days <= warnDays ? "UYARI" : "TAMAM";
    console.log(
      `${r.entry.padEnd(29)} ${status.padEnd(10)} ${String(r.days + " gün").padEnd(8)} ${r.validTo.padEnd(11)} ${r.issuer}`
    );
  }
}
