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

function readDimensions(buf) {
  // PNG
  if (buf.length >= 24 && buf.readUInt32BE(0) === 0x89504e47) {
    return { format: "PNG", width: buf.readUInt32BE(16), height: buf.readUInt32BE(20) };
  }
  // GIF
  if (buf.length >= 10 && buf.toString("ascii", 0, 3) === "GIF") {
    return { format: "GIF", width: buf.readUInt16LE(6), height: buf.readUInt16LE(8) };
  }
  // BMP
  if (buf.length >= 26 && buf[0] === 0x42 && buf[1] === 0x4d) {
    return { format: "BMP", width: buf.readInt32LE(18), height: Math.abs(buf.readInt32LE(22)) };
  }
  // JPEG
  if (buf.length >= 4 && buf[0] === 0xff && buf[1] === 0xd8) {
    let i = 2;
    while (i + 9 < buf.length) {
      if (buf[i] !== 0xff) break;
      const marker = buf[i + 1];
      if (marker >= 0xc0 && marker <= 0xc3) {
        return {
          format: "JPEG",
          height: buf.readUInt16BE(i + 5),
          width: buf.readUInt16BE(i + 7),
        };
      }
      const len = buf.readUInt16BE(i + 2);
      if (len < 2) break;
      i += 2 + len;
    }
  }
  return null;
}

const args = parseArgs(process.argv.slice(2));
const file = args.file;
if (!file || !fs.existsSync(file)) {
  console.error(`Dosya bulunamadı: ${file || "(boş)"}`);
  process.exit(1);
}

const stat = fs.statSync(file);
const buf = fs.readFileSync(file);
const info = readDimensions(buf);
const kb = (stat.size / 1024).toFixed(1);

console.log(`Dosya : ${file}`);
console.log(`Boyut : ${stat.size} bayt (${kb} KB)`);
if (info) {
  console.log(`Format: ${info.format}`);
  console.log(`Ölçü  : ${info.width} x ${info.height} px`);
} else {
  console.log("Format: Bilinmiyor veya desteklenmiyor (PNG/JPEG/GIF/BMP desteklenir).");
}
