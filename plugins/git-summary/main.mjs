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
const repo = (args.repo || ".").trim();
const days = Number(args.days) || 30;
const since = `${days} days ago`;

function git(gArgs) {
  const res = spawnSync("git", ["-C", repo, ...gArgs], { encoding: "utf8" });
  if (res.error) throw res.error;
  if (res.status !== 0) throw new Error(res.stderr.trim() || `git çıkış kodu ${res.status}`);
  return res.stdout.trim();
}

try {
  const branch = git(["rev-parse", "--abbrev-ref", "HEAD"]);
  const commits = git(["log", `--since=${since}`, "--oneline"]);
  const commitLines = commits ? commits.split(/\r?\n/) : [];
  const authorsRaw = git(["shortlog", "-sn", `--since=${since}`, "HEAD"]);
  const filesRaw = git(["log", `--since=${since}`, "--name-only", "--pretty=format:"]);

  const counts = new Map();
  for (const f of filesRaw.split(/\r?\n/)) {
    const trimmed = f.trim();
    if (trimmed) counts.set(trimmed, (counts.get(trimmed) || 0) + 1);
  }
  const topFiles = [...counts.entries()].sort((a, b) => b[1] - a[1]).slice(0, 10);

  console.log(`Git Özet — ${repo} (branch: ${branch}, son ${days} gün)`);
  console.log(`Toplam commit: ${commitLines.length}\n`);

  console.log("Yazarlar:");
  console.log(authorsRaw || "  (kayıt yok)");

  console.log("\nEn Çok Değişen Dosyalar (İlk 10):");
  if (topFiles.length === 0) {
    console.log("  (kayıt yok)");
  } else {
    for (const [f, c] of topFiles) {
      console.log(`  ${String(c).padStart(4)}  ${f}`);
    }
  }

  console.log("\nSon Commit'ler (İlk 15):");
  for (const line of commitLines.slice(0, 15)) {
    console.log(`  ${line}`);
  }
} catch (err) {
  console.error(`Git raporu üretilemedi: ${err.message}`);
  process.exit(1);
}
