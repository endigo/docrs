const packageName = "pdfrs-wasm";
const build = new URL(import.meta.url).search;
const glueUrl = new URL(`./docrs.js${build}`, import.meta.url);
const wasmUrl = new URL(`./docrs_bg.wasm${build}`, import.meta.url);
const glueDirectory = "pdfrs";
const glueWasm = `${glueDirectory}/docrs_bg.wasm`;

async function download(url) {
  const response = await fetch(url);
  if (!response.ok) throw new Error(`${packageName}: ${url.pathname} answered ${response.status}`);
  return response;
}

const [compiled, glueSource] = await Promise.all([
  download(wasmUrl).then((response) => response.arrayBuffer()).then((bytes) => WebAssembly.compile(bytes)),
  download(glueUrl).then((response) => response.text()),
]);
const glue = new Function("exports", "require", "__dirname", "WebAssembly", `${glueSource}\n//# sourceURL=${glueUrl}`);

export default function runtime(names, { highWater = () => Infinity } = {}) {
  const expected = [...names].sort();

  const unexpected = (what) =>
    new Error(`${packageName}: docrs.js ${what}; index.js expects the shape of wasm-bindgen's Node output`);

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
    const files = {
      readFileSync(file) {
        if (String(file) !== glueWasm) throw unexpected(`reads ${file}`);
        return null;
      },
    };
    const requires = (id) => {
      if (id === "fs") return files;
      throw unexpected(`requires ${id}`);
    };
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

  function onInstance(body) {
    const used = live();
    try {
      return body(used);
    } catch (error) {
      if (used.poisoned) {
        void error.stack;
        if (current === used) {
          current = null;
          try {
            live();
          } catch {
          }
        }
      }
      throw error;
    } finally {
      if (current === used && !used.poisoned && used.wasm.memory.buffer.byteLength > highWater(used)) current = null;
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
    instanceOf: (generation) =>
      current !== null && !current.poisoned && current.generation === generation ? current : null,
    wasm: () => live().wasm,
  };
}
