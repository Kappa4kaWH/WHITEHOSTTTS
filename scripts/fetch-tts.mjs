// Завантажує голосову модель і ONNX Runtime у tts/assets. Запускати перед збіркою: npm run assets
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { copyFileSync, existsSync, mkdirSync, mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { basename, dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const out = join(dirname(fileURLToPath(import.meta.url)), "..", "tts", "assets");
const runtime = "https://github.com/microsoft/onnxruntime/releases/download/v1.31.0";
const model = "vits-piper-uk_UA-ukrainian_tts-medium";

const downloads = [
  {
    url: `https://github.com/k2-fsa/sherpa-onnx/releases/download/tts-models/${model}.tar.bz2`,
    sha256: "92be6ff21ebb1cbcc0c71121a6437db8d060cee5785287aaa6a19a2548f59c03",
    files: {
      [`${model}/uk_UA-ukrainian_tts-medium.onnx`]: "voice.onnx",
      [`${model}/MODEL_CARD`]: "voice-license.txt",
    },
  },
  {
    url: `${runtime}/onnxruntime-win-x64-1.31.0.zip`,
    sha256: "3958d8a44984160692c1b4ffd0de3cb48f8c39f9d34bb31e433db06e30b82195",
    files: {
      "onnxruntime-win-x64-1.31.0/lib/onnxruntime.dll": "onnxruntime.dll",
      "onnxruntime-win-x64-1.31.0/LICENSE": "onnxruntime-license.txt",
      "onnxruntime-win-x64-1.31.0/ThirdPartyNotices.txt": "onnxruntime-notices.txt",
    },
  },
];
// Лише для розробки й тестів на Linux, в інсталятор не потрапляє.
if (process.platform === "linux") {
  downloads.push({
    url: `${runtime}/onnxruntime-linux-x64-1.31.0.tgz`,
    sha256: "cc5c72baf5ae5c8238a6841f0897227be2d02826b9cf98eaf02fdefaeeb03a57",
    files: { "onnxruntime-linux-x64-1.31.0/lib/libonnxruntime.so.1.31.0": "libonnxruntime.so" },
  });
}

mkdirSync(out, { recursive: true });
for (const { url, sha256, files } of downloads) {
  if (Object.values(files).every((name) => existsSync(join(out, name)))) continue;
  console.log(`Завантажую ${basename(url)}`);
  const response = await fetch(url);
  if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
  const data = Buffer.from(await response.arrayBuffer());
  const actual = createHash("sha256").update(data).digest("hex");
  if (actual !== sha256) throw new Error(`${url}: неочікувана контрольна сума ${actual}`);
  const dir = mkdtempSync(join(tmpdir(), "tts-"));
  const archive = basename(url);
  writeFileSync(join(dir, archive), data);
  // tar у Windows уміє й zip. У Linux для zip потрібен unzip.
  const names = Object.keys(files);
  if (archive.endsWith(".zip") && process.platform !== "win32") execFileSync("unzip", ["-q", archive, ...names], { cwd: dir });
  else {
    const tar = process.platform === "win32" ? join(process.env.SystemRoot, "System32", "tar.exe") : "tar";
    execFileSync(tar, ["-xf", archive, ...names], { cwd: dir });
  }
  for (const [from, to] of Object.entries(files)) {
    if (!readFileSync(join(dir, from)).length) throw new Error(`${from} порожній`);
    copyFileSync(join(dir, from), join(out, to));
  }
  rmSync(dir, { recursive: true });
}
