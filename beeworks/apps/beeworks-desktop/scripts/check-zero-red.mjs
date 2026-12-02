import fs from "node:fs";
import path from "node:path";

const srcRoot = path.resolve(import.meta.dirname, "..", "src");
const exts = new Set([".ts", ".tsx", ".css"]);

const violations = [];

function walk(dir) {
  for (const entry of fs.readdirSync(dir, { withFileTypes: true })) {
    const full = path.join(dir, entry.name);
    if (entry.isDirectory()) {
      walk(full);
    } else if (exts.has(path.extname(entry.name).toLowerCase())) {
      inspectFile(full);
    }
  }
}

function isRedRgb(r, g, b) {
  return r > 170 && g < 80 && b < 80;
}

function inspectFile(filePath) {
  const text = fs.readFileSync(filePath, "utf8");
  const rel = path.relative(srcRoot, filePath);

  const hexRegex = /#([0-9a-fA-F]{6}|[0-9a-fA-F]{3})\b/g;
  for (const match of text.matchAll(hexRegex)) {
    let hex = match[1];
    if (hex.length === 3) {
      hex = hex
        .split("")
        .map((c) => c + c)
        .join("");
    }
    const r = parseInt(hex.slice(0, 2), 16);
    const g = parseInt(hex.slice(2, 4), 16);
    const b = parseInt(hex.slice(4, 6), 16);
    if (isRedRgb(r, g, b)) {
      violations.push(`${rel}: forbidden red hex #${match[1]} (rgb(${r},${g},${b}))`);
    }
  }

  const rgbRegex = /rgba?\(\s*(\d+)\s*,\s*(\d+)\s*,\s*(\d+)/gi;
  for (const match of text.matchAll(rgbRegex)) {
    const r = Number(match[1]);
    const g = Number(match[2]);
    const b = Number(match[3]);
    if (isRedRgb(r, g, b)) {
      violations.push(`${rel}: forbidden red rgb(${r},${g},${b})`);
    }
  }
}

if (fs.existsSync(srcRoot)) {
  walk(srcRoot);
}

if (violations.length > 0) {
  console.error("ZERO-RED VIOLATIONS FOUND:");
  for (const v of violations) {
    console.error("  - " + v);
  }
  process.exit(1);
}

console.log("BeeWorks ZERO-RED check passed (0 red tokens in src/).");
