import { spawnSync } from "node:child_process";
import { statSync } from "node:fs";
import path from "node:path";

const workflows = {
  overlays: {
    build: [["cargo", "build", "--workspace", "--release", "--locked"]],
    test: [["cargo", "test", "--workspace", "--locked"]],
    validate: [
      ["cargo", "fmt", "--all", "--check"],
      ["cargo", "clippy", "--workspace", "--all-targets", "--locked", "--", "-D", "warnings"],
    ],
  },
  insights: {
    build: [["dotnet", "build", "--configuration", "Release"], ["npm", "run", "build"]],
    test: [["dotnet", "test"], ["npm", "run", "test"]],
    validate: [
      ["dotnet", "build", "--configuration", "Release"],
      ["npm", "run", "lint"],
      ["npm", "run", "format:check"],
    ],
  },
};

const manifests = { overlays: ["Cargo.toml"], insights: ["global.json", "web/package.json"] };
const products = path.resolve(import.meta.dirname, "../products");

function main([action, target, ...extra]) {
  const targets = target === "both" ? Object.keys(workflows) : [target];
  const supports = name => Object.hasOwn(workflows, name) && Object.hasOwn(workflows[name], action);
  if (extra.length || !targets.every(supports)) {
    console.error("Usage: node scripts/product.mjs <build|test|validate> <overlays|insights|both>");
    return 2;
  }
  for (const name of targets) {
    for (const file of manifests[name]) {
      if (!statSync(path.join(products, name, file), { throwIfNoEntry: false })?.isFile()) {
        console.error(`Missing products/${name}/${file}. Check the product import.`);
        return 1;
      }
    }
  }
  for (const name of targets) {
    const status = runProduct(name, action);
    if (status !== 0) return status;
  }
  return 0;
}

function runProduct(target, action) {
  const root = path.join(products, target);
  for (const command of workflows[target][action]) {
    const [tool, ...args] = command;
    const cwd = tool === "npm" ? path.join(root, "web") : root;
    console.log(target, ...command);
    // Windows npm ships as a .cmd file. Only fixed commands reach the shell.
    const options = { cwd, stdio: "inherit", windowsHide: true };
    const result = process.platform === "win32"
      ? spawnSync(process.env.ComSpec, ["/d", "/c", ...command], options)
      : spawnSync(tool, args, options);
    if (result.status !== 0) {
      console.error(target, tool, "failed:", result.error?.message ?? result.signal ?? result.status);
      return result.status ?? 1;
    }
  }
  return 0;
}

process.exitCode = main(process.argv.slice(2));
