// Generates src/schema.ts from packages/api-contract/openapi.json with openapi-typescript.
//
//   node scripts/generate.mjs            writes src/schema.ts
//   node scripts/generate.mjs --check    exits 1 when src/schema.ts is out of date
//   node scripts/generate.mjs --out <f>  writes (or checks) another file
//
// The script writes its own output (UTF-8, LF line endings) instead of printing it, so
// shell redirection never changes the encoding (AGENTS.md, Working across apps).
import { readFile, writeFile } from "node:fs/promises";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { parseArgs } from "node:util";
import openapiTS, { astToString } from "openapi-typescript";

const here = dirname(fileURLToPath(import.meta.url));
const packageDir = resolve(here, "..");
const specPath = resolve(packageDir, "../api-contract/openapi.json");

const { values } = parseArgs({
  options: {
    check: { type: "boolean", default: false },
    out: { type: "string", default: resolve(packageDir, "src/schema.ts") },
  },
});

const HEADER = `// Generated from packages/api-contract/openapi.json by scripts/generate.mjs
// (openapi-typescript). Do not edit by hand: run \`pnpm --filter @chitty/api-client-ts generate\`.
/* eslint-disable */

`;

async function generate(spec) {
  const ast = await openapiTS(JSON.parse(spec), { alphabetize: true });
  return normalise(HEADER + astToString(ast));
}

function normalise(text) {
  return text.replace(/\r\n/g, "\n").replace(/\s*$/, "\n");
}

const spec = await readFile(specPath, "utf8");
const expected = await generate(spec);
const outPath = resolve(values.out);

if (values.check) {
  let actual = "";
  try {
    actual = normalise(await readFile(outPath, "utf8"));
  } catch {
    // A missing file is out of date.
  }
  if (actual !== expected) {
    console.error(
      `${outPath} is out of date with packages/api-contract/openapi.json.\n` +
        "Run `pnpm --filter @chitty/api-client-ts generate` and commit the result.",
    );
    process.exit(1);
  }
  console.log(`${outPath} is up to date.`);
} else {
  await writeFile(outPath, expected, "utf8");
  console.log(`Wrote ${outPath}`);
}
