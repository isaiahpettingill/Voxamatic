import { build } from "esbuild";
import { readFileSync, copyFileSync, existsSync, mkdirSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";

const licenses = ["assemblyscript","long","binaryen"].map(name =>
  name + "\n" + readFileSync("node_modules/"+name+"/LICENSE","utf8")
).join("\n");
await build({
  entryPoints:["web/compiler.mjs"], outfile:"target/compiler.mjs",
  bundle:true, platform:"node", format:"esm", mainFields:["module","main"],
  footer:{js:"/*\n"+licenses+"\n*/"}
});
if(process.argv.includes("--desktop")){
  const dir=dirname(process.execPath);
  const license=[join(dir,"LICENSE"), join(dir,"../LICENSE")].find(p=>existsSync(p));

  mkdirSync("target/release",{recursive:true});
  copyFileSync(process.execPath,"target/release/"+(process.platform==="win32"?"node.exe":"node"));
  if (license) copyFileSync(license,"target/release/Node-LICENSE.txt");
  else {
    const response=await fetch("https://raw.githubusercontent.com/nodejs/node/"+process.version+"/LICENSE");
    if(!response.ok) throw Error("Cannot find the Node distribution license");
    writeFileSync("target/release/Node-LICENSE.txt",await response.text());
  }
  copyFileSync("target/compiler.mjs","target/release/compiler.mjs");
}
