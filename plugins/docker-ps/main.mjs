import { spawnSync } from "node:child_process";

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
const action = (args.action || "ps").toLowerCase();
const target = (args.target || "").trim();
const lines = (args.lines || "40").trim();

let dArgs = [];
if (action === "ps") {
  dArgs = [
    "ps",
    "--format",
    "table {{.Names}}\t{{.Image}}\t{{.Status}}\t{{.Ports}}",
  ];
} else if (action === "ps-all") {
  dArgs = [
    "ps",
    "-a",
    "--format",
    "table {{.Names}}\t{{.Image}}\t{{.Status}}\t{{.Ports}}",
  ];
} else if (action === "logs") {
  if (!target) {
    console.error("Hata: logs için --target <container> gereklidir.");
    process.exit(1);
  }
  dArgs = ["logs", "--tail", lines, target];
} else if (action === "restart") {
  if (!target) {
    console.error("Hata: restart için --target <container> gereklidir.");
    process.exit(1);
  }
  dArgs = ["restart", target];
} else {
  console.error(`Bilinmeyen işlem: '${action}' (ps / ps-all / logs / restart)`);
  process.exit(1);
}

const res = spawnSync("docker", dArgs, { encoding: "utf8" });
if (res.error) {
  console.error(`docker çalıştırılamadı: ${res.error.message}`);
  process.exit(1);
}
if (res.stdout) process.stdout.write(res.stdout);
if (res.stderr) process.stderr.write(res.stderr);
if (res.status !== 0) process.exit(res.status || 1);
