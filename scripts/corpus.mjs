// Controlled edits in real installed JavaScript libraries.
// To reproduce: install acorn, prettier, and the six listed libraries in an
// external Node environment resolvable from this script. Pass the binary.
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { createRequire } from "node:module";
import { execFileSync } from "node:child_process";
const require = createRequire(import.meta.url);
const acorn = require("acorn");
const prettier = require("prettier");
const binary = path.resolve(process.argv[2] || "target/release/git-unformat");
const roots = { postcss: "lib", axios: "lib", lodash: ".", semver: ".", "js-yaml": "lib", express: "lib" };
const swaps = { "<": "<=", ">": ">=", "<=": "<", ">=": ">", "===": "!==", "!==": "===", "==": "!=", "!=": "==", "||": "&&", "&&": "||" };
const versions = {};
const fixtures = [];
const dir = fs.mkdtempSync(path.join(os.tmpdir(), "unformat-corpus-"));
function git(...args) {return execFileSync("git", ["-c","core.fsmonitor=false",...args], {cwd:dir,windowsHide:true,encoding:"utf8"});}
function parse(source) {
  const tokens=[], comments=[];
  const ast=acorn.parse(source,{ecmaVersion:"latest",sourceType:"module",allowReturnOutsideFunction:true,onToken:tokens,onComment:comments});
  return {ast,tokens,comments};
}
const signature=x=>JSON.stringify(x,(k,v)=>["start","end","raw"].includes(k)?undefined:typeof v==="bigint"?String(v):v);
function* files(p) {
  for(const e of fs.readdirSync(p,{withFileTypes:true}).sort((a,b)=>a.name.localeCompare(b.name,"en"))){
    const f=path.join(p,e.name);
    if(e.isDirectory()&&e.name!=="node_modules")yield* files(f);
    if(e.isFile()&&e.name.endsWith(".js")&&fs.statSync(f).size>=600&&fs.statSync(f).size<=40000)yield f;
  }
}
try {
  git("init","-q","-b","main");
  for(const [k,v] of Object.entries({"user.name":"Fixture","user.email":"fixture@example.invalid","core.autocrlf":"false","core.fsmonitor":"false","commit.gpgsign":"false"}))git("config","--local",k,v);
  for(const [pkg,sub] of Object.entries(roots)){
    let root=path.dirname(require.resolve(pkg));
    while(!fs.existsSync(path.join(root,"package.json")))root=path.dirname(root);
    versions[pkg]=JSON.parse(fs.readFileSync(path.join(root,"package.json"),"utf8")).version;
    let n=0;
    for(const file of files(path.join(root,sub))){
      const base=fs.readFileSync(file,"utf8");
      let parsed;try{parsed=parse(base)}catch{continue;}
      const candidates=parsed.tokens.filter(t=>Object.hasOwn(swaps,base.slice(t.start,t.end)));
      if(!candidates.length)continue;
      let t=candidates[Math.floor(candidates.length/2)],from=base.slice(t.start,t.end);
      const single=base.slice(0,t.start)+swaps[from]+base.slice(t.end);
      let multi=base;
      for(const v of [...candidates].reverse().slice(0,3)){const raw=base.slice(v.start,v.end);multi=multi.slice(0,v.start)+swaps[raw]+multi.slice(v.end);}
      const stmts=parsed.ast.body.filter(x=>!x.directive&&x.type!=="ImportDeclaration");
      if(!stmts.length)continue;
      const point=stmts[Math.floor(stmts.length/2)].start;
      const insertion=base.slice(0,point)+"const defaultTimeout = 3000;\n"+base.slice(point);
      for(const [kind,target] of Object.entries({single,multi,insertion})){
        const name=kind+"/"+pkg+"/"+path.relative(root,file).replaceAll("\\","/");
        const p=path.join(dir,name);
        const mixed=await prettier.format(target,{parser:"babel",printWidth:70,singleQuote:false,semi:true});
        fs.mkdirSync(path.dirname(p),{recursive:true});fs.writeFileSync(p,base);
        fixtures.push({name,p,base,target,mixed,kind});
      }
      if(++n===5)break;
    }
  }
  git("add","-A");git("commit","-qm","original sources");
  for(const f of fixtures)fs.writeFileSync(f.p,f.mixed);
  const start=performance.now();
  const result=JSON.parse(execFileSync(binary,["--apply","--json"],{cwd:dir,maxBuffer:16*1024*1024,encoding:"utf8",windowsHide:true}));
  const elapsed_ms=Math.round(performance.now()-start);
  const verified=new Map(result.files.map(row=>[row.path,row])); const skipped=new Map(result.skipped.map(row=>[row.path,row.reason]));
  const rows=[];
  for(const f of fixtures){
    const actual=fs.readFileSync(f.p,"utf8");
    let same=false;
    try{const a=parse(actual),b=parse(f.mixed);same=signature(a.ast)===signature(b.ast)&&signature(a.comments)===signature(b.comments);}catch{}
    rows.push({name:f.name,kind:f.kind,applied:verified.has(f.name),exact:actual===f.target,same_ast_and_comments:same,untouched:actual===f.mixed,skip_reason:skipped.get(f.name),lines_before:verified.get(f.name)?.lines_before,lines_after:verified.get(f.name)?.lines_after});
  }
  const restored=JSON.parse(execFileSync(binary,["--undo","--json"],{cwd:dir,maxBuffer:16*1024*1024,encoding:"utf8",windowsHide:true}));
  const undo_exact=fixtures.every(f=>fs.readFileSync(f.p,"utf8")===f.mixed);
  const summary=Object.fromEntries(["single","multi","insertion"].map(k=>{let r=rows.filter(x=>x.kind===k);return[k,{total:r.length,applied:r.filter(x=>x.applied).length,exact:r.filter(x=>x.applied&&x.exact).length,independent_verification_pass:r.filter(x=>x.applied&&x.same_ast_and_comments).length}]}));
  console.log(JSON.stringify({node:process.version,acorn:acorn.version,prettier:prettier.version,versions,elapsed_ms,result:{lines_before:result.lines_before,lines_after:result.lines_after},summary,restored,undo_exact,rows},null,2));
  if(rows.some(r=>r.applied&&!r.same_ast_and_comments)||rows.some(r=>!r.applied&&!r.untouched)||!undo_exact)process.exitCode=1;
}finally{
  if(path.dirname(dir)===os.tmpdir()&&path.basename(dir).startsWith("unformat-corpus-"))fs.rmSync(dir,{recursive:true,force:true});
}
