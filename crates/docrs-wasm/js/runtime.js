// Both packages' entry points (index.js) run on this. The wasm-bindgen glue
// (docrs.js) keeps its instance in a variable of its own with no way to
// replace it, and a panic leaves that instance poisoned. This file evaluates
// the glue as a function and calls it again for a fresh instance once the
// current one is poisoned, or has grown past `highWater`.
//
// An ES module with no top-level await: the module is compiled and
// instantiated synchronously while it loads, so require() of the package
// works wherever Node loads ES modules with require() (20.19+, 22.12+). The
// files are found from import.meta.url, which output file tracing
// (@vercel/nft, Next.js) follows. docrs.js is wasm-bindgen's CommonJS-shaped
// output; it is read as text and never loaded as a module.
import fs from "node:fs";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath } from "node:url";
import vm from "node:vm";

const require = createRequire(import.meta.url);
const { name: packageName } = require("./package.json");

const glueUrl = new URL("./docrs.js", import.meta.url);
const wasmUrl = new URL("./docrs_bg.wasm", import.meta.url);
const glueFile = fileURLToPath(glueUrl);
// The glue reads the module from its `__dirname`; that read is answered
// below with the module compiled here. A bundler that moves the files
// renames them, so the path the glue asks for is the one it is handed.
const glueDirectory = path.dirname(glueFile);
const glueWasm = path.join(glueDirectory, "docrs_bg.wasm");
const compiled = new WebAssembly.Module(fs.readFileSync(wasmUrl));
const glue = vm.compileFunction(
  fs.readFileSync(glueUrl, "utf8"),
  ["exports", "require", "__dirname", "WebAssembly"],
  { filename: glueFile },
);

// `names` are the functions the glue must export.
export default function runtime(names, { highWater = Infinity } = {}) {
  const expected = [...names].sort();

  const unexpected = (what) =>
    new Error(`${packageName}: docrs.js ${what}; index.js expects the shape of wasm-bindgen's Node output`);

  // An exception that unwinds through the module's frames, whatever it is,
  // leaves its stack pointer behind: the instance is poisoned.
  function marking(exports, state) {
    const marked = {};
    for (const [name, value] of Object.entries(exports)) {
      marked[name] =
        typeof value !== "function"
          ? value
          : function (...args) {
              try {
                return value(...args);
              } catch (error) {
                state.poisoned = true;
                throw error;
              }
            };
    }
    return marked;
  }

  let generations = 0;

  function instantiate() {
    const fresh = { glue: null, wasm: null, poisoned: false, generation: ++generations };
    // The glue's `fs` and `WebAssembly`: the file is not read again and the
    // module not compiled again.
    const files = {
      readFileSync(file) {
        if (path.resolve(String(file)) !== glueWasm) throw unexpected(`reads ${file}`);
        return null;
      },
    };
    const requires = (id) => (id === "fs" ? files : require(id));
    const namespace = Object.create(WebAssembly, {
      Module: { value: function Module() { return compiled; } },
      Instance: {
        value: function Instance(module, imports) {
          const instance = new WebAssembly.Instance(module, imports);
          fresh.wasm = marking(instance.exports, fresh);
          return Object.defineProperty(instance, "exports", { value: fresh.wasm });
        },
      },
    });
    const exports = {};
    glue(exports, requires, glueDirectory, namespace);
    const exported = Object.keys(exports).filter(
      (name) => typeof exports[name] === "function" && !name.startsWith("__"),
    );
    if (fresh.wasm === null || String(exported.sort()) !== String(expected)) {
      throw unexpected(`exports ${exported.join(", ") || "nothing"} where index.js guards ${expected.join(", ")}`);
    }
    fresh.glue = exports;
    return fresh;
  }

  let current = null;

  const live = () => (current !== null && !current.poisoned ? current : (current = instantiate()));

  // Run `body` on the live instance; replace the instance once a call
  // poisons it or leaves it past `highWater`, whether the call succeeded or not.
  function onInstance(body) {
    const used = live();
    try {
      return body(used);
    } catch (error) {
      if (used.poisoned) {
        // V8 holds the instance through the unformatted stack trace.
        void error.stack;
        if (current === used) {
          current = null;
          try {
            live();
          } catch {
            // The next call instantiates again and reports it.
          }
        }
      }
      throw error;
    } finally {
      if (current === used && !used.poisoned && used.wasm.memory.buffer.byteLength > highWater) current = null;
    }
  }

  function guarded(name) {
    const call = (...args) => onInstance((used) => used.glue[name](...args));
    Object.defineProperty(call, "name", { value: name });
    return call;
  }

  current = instantiate();

  return {
    guarded,
    onInstance,
    // The live instance, if it is still that generation.
    instanceOf: (generation) =>
      current !== null && !current.poisoned && current.generation === generation ? current : null,
    wasm: () => live().wasm,
  };
}
