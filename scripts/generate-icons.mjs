import fs from "node:fs";
import path from "node:path";
import { Resvg } from "@resvg/resvg-js";

const rootDir = process.cwd();
const svgPath = path.join(rootDir, "src", "assets", "autocopy-logo.svg");
const iconsDir = path.join(rootDir, "src-tauri", "icons");
const publicDir = path.join(rootDir, "public");

fs.mkdirSync(iconsDir, { recursive: true });
fs.mkdirSync(publicDir, { recursive: true });

const svgContent = fs.readFileSync(svgPath, "utf8");

function renderPng(size) {
  const resvg = new Resvg(svgContent, {
    fitTo: { mode: "width", value: size },
  });
  return Buffer.from(resvg.render().asPng());
}

function buildIco(entries) {
  const header = Buffer.alloc(6);
  header.writeUInt16LE(0, 0);
  header.writeUInt16LE(1, 2);
  header.writeUInt16LE(entries.length, 4);

  const dirEntries = [];
  let offset = 6 + entries.length * 16;
  for (const { size, png } of entries) {
    const dir = Buffer.alloc(16);
    dir.writeUInt8(size >= 256 ? 0 : size, 0);
    dir.writeUInt8(size >= 256 ? 0 : size, 1);
    dir.writeUInt8(0, 2);
    dir.writeUInt8(0, 3);
    dir.writeUInt16LE(1, 4);
    dir.writeUInt16LE(32, 6);
    dir.writeUInt32LE(png.length, 8);
    dir.writeUInt32LE(offset, 12);
    dirEntries.push(dir);
    offset += png.length;
  }

  return Buffer.concat([header, ...dirEntries, ...entries.map((e) => e.png)]);
}

const png16 = renderPng(16);
const png32 = renderPng(32);
const png48 = renderPng(48);
const png128 = renderPng(128);
const png256 = renderPng(256);
const png512 = renderPng(512);

fs.writeFileSync(path.join(iconsDir, "32x32.png"), png32);
fs.writeFileSync(path.join(iconsDir, "128x128.png"), png128);
fs.writeFileSync(path.join(iconsDir, "128x128@2x.png"), png256);
fs.writeFileSync(path.join(iconsDir, "icon.png"), png512);
fs.writeFileSync(
  path.join(iconsDir, "icon.ico"),
  buildIco([
    { size: 16, png: png16 },
    { size: 32, png: png32 },
    { size: 48, png: png48 },
    { size: 256, png: png256 },
  ])
);
fs.copyFileSync(svgPath, path.join(publicDir, "autocopy-logo.svg"));
console.log("Generated Auto Copy icons in src-tauri/icons/ and public/autocopy-logo.svg");
