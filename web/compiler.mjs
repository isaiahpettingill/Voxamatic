// The guest source is compiler input only. Never load project scripts or plugins.
import asc from "assemblyscript/asc";

async function compile({source,sdk}) {
  let bytes;
  const result = await asc.main([
    "main.ts","--outFile","game.wasm","--runtime","minimal",
    "--use","abort=","--noAssert","--optimizeLevel","2","--shrinkLevel","1"
  ], {
    readFile(name) {
      if (name === "main.ts") return source;
      if (name === "vox.ts") return sdk;
      return null;
    },
    writeFile(name, data) { if (name === "game.wasm") bytes = data; },
    listFiles() { return []; }
  });
  if (result.error || !bytes) throw Error(result.stderr.toString() || "No game module produced");
  return bytes;
}

if (typeof process !== "undefined" && process.versions?.node) {
  let input="";
  process.stdin.setEncoding("utf8");
  for await (const chunk of process.stdin) input+=chunk;
  try { process.stdout.write(await compile(JSON.parse(input))); }
  catch (e) { process.stderr.write(e.message); process.exitCode=1; }
} else {
  self.onmessage = async ({data}) => {
    try { self.postMessage({bytes:await compile(data)}); }
    catch (e) { self.postMessage({error:e.message}); }
  };
  self.postMessage({ready:true});
}
