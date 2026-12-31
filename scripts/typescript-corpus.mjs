// Controlled typed edits, independently checked with TypeScript itself.
// Requires typescript and prettier in Node's module resolution path.
import fs from "node:fs";
import path from "node:path";
import os from "node:os";
import { createRequire } from "node:module";
import { execFileSync } from "node:child_process";
const require = createRequire(import.meta.url);
const ts = require("typescript");
const prettier = require("prettier");
const acorn = require("acorn");
const binary = path.resolve(process.argv[2] || "target/release/git-unformat");
const cases = [
  ["generic", "ts", "function f<T extends {id:number}>(v:T):number {\n  return v.id+1;\n}\n", "id+1", "id+2"],
  ["conditional", "ts", "type R<T> = T extends string ? true : false;\nconst n=42;\n", "true : false", "number : false"],
  ["mapped", "ts", "type Copy<T>={ readonly [P in keyof T]?: T[P] };\n", "readonly [P", "[P"],
  ["tuple", "ts", "type Pair=[name:string,count:number];\nconst value:Pair=['a',42];\n", "42", "43"],
  ["namespace", "ts", "namespace M {\n  export enum E { A=1,B=2 }\n}\n", "B=2", "B=3"],
  ["narrowing", "ts", "function f(v:string|number) {\n  if(typeof v==='string')return v.length;\n  return v+1;\n}\n", "v+1", "v+2"],
  ["satisfies", "ts", "const x={limit:42} satisfies {limit:number};\n", "42", "43"],
  ["optional", "ts", "function f(x?:{n:number}) {\n  return x?.n??42;\n}\n", "42", "43"],
  ["overload", "ts", "function f(x:string):string;\nfunction f(x:number):number;\nfunction f(x:string|number){return typeof x==='string'?x:x+1;}\n", "x+1", "x+2"],
  ["ambient", "ts", "declare interface Config {\n  timeout:number;\n  retry?:boolean;\n}\n", "timeout:number", "timeout:number|string"],
  ["import-type", "ts", "import type {X} from './x';\ntype R=X & {id:number};\n", "id:number", "id:string"],
  ["typed-comment", "ts", "const n:number=42;\n// explanatory comment\nconst m:number=n;\n", "42", "43"],
  ["directive", "ts", "// @ts-expect-error\nconst n:number='old';\nconst m=42;\n", "'old'", "'new'"],
  ["generic-arrow", "tsx", "const f=<T,>(value:T):T => value;\nconst n=42;\n", "42", "43"],
  ["jsx-attribute", "tsx", "const view=<article title='hello' data-n={42}><span>hi</span></article>;\n", "42", "43"],
  ["jsx-fragment", "tsx", "const view=<><strong>{42}</strong><em>world</em></>;\n", "42", "43"],
  ["jsx-text", "tsx", "const view=<span>hello world</span>;\nconst n=42;\n", "hello world", "hello  world"],
  ["jsx-conditional", "tsx", "function View({ok}:{ok:boolean}){return ok?<b>{42}</b>:<i>no</i>;}\n", "42", "43"],
];
const profiles = {
  semis: {printWidth:55,singleQuote:false,semi:true,trailingComma:"all"},
  nosemis: {printWidth:90,singleQuote:true,semi:false,trailingComma:"none",tabWidth:4},
};
function syntax(source, name) {
  const kind = name.endsWith(".tsx") ? ts.ScriptKind.TSX : ts.ScriptKind.TS;
  const tree = ts.createSourceFile(name,source,ts.ScriptTarget.Latest,true,kind);
  if (tree.parseDiagnostics.length) throw new Error("TypeScript parse diagnostics: "+name);
  function node(n) {
    const children=[];
    ts.forEachChild(n,c=>{
      // Type structure excludes JSX text nodes, whose meaningful text and
      // whitespace are independently checked in the compiler's emitted AST.
      if(c.kind!==ts.SyntaxKind.JsxText)children.push(node(c));
    });
    if(n.kind===ts.SyntaxKind.ParenthesizedExpression)return children[0];
    return [n.kind,n.flags,typeof n.text==="string"?n.text:null,children];
  }
  const scanner=ts.createScanner(ts.ScriptTarget.Latest,false,
    kind===ts.ScriptKind.TSX?ts.LanguageVariant.JSX:ts.LanguageVariant.Standard,source);
  const comments=[];
  for(let token=scanner.scan();token!==ts.SyntaxKind.EndOfFileToken;token=scanner.scan()){
    if(token===ts.SyntaxKind.SingleLineCommentTrivia||token===ts.SyntaxKind.MultiLineCommentTrivia)
      comments.push(scanner.getTokenText());
  }
  const emitted=ts.transpileModule(source,{fileName:name,reportDiagnostics:true,
    compilerOptions:{target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext,
      jsx:ts.JsxEmit.ReactJSX,removeComments:true}});
  if(emitted.diagnostics?.some(d=>d.category===ts.DiagnosticCategory.Error))
    throw new Error("TypeScript emit diagnostics: "+name);
  // SourceFile.text is the entire source; compare the AST children instead.
  const javascript=JSON.stringify(acorn.parse(emitted.outputText,{ecmaVersion:"latest",sourceType:"module"}),
    (k,v)=>["start","end","raw"].includes(k)?undefined:typeof v==="bigint"?String(v):v);
  return {structure:JSON.stringify(node(tree)[3]),comments:JSON.stringify(comments),javascript};
}
const dir=fs.mkdtempSync(path.join(os.tmpdir(),"unformat-ts-corpus-"));
const fixtures=[];
function git(...args){
  return execFileSync("git",["-c","core.fsmonitor=false",...args],{cwd:dir,windowsHide:true,encoding:"utf8"});
}
try {
  git("init","-q","-b","main");
  for(const [k,v] of Object.entries({"user.name":"Fixture","user.email":"fixture@example.invalid",
    "core.autocrlf":"false","commit.gpgsign":"false"}))git("config","--local",k,v);
  for(const [name,ext,base,from,to] of cases){
    if(base.split(from).length!==2)throw new Error("ambiguous fixture: "+name);
    const target=base.replace(from,to);
    for(const [profile,opts] of Object.entries(profiles)){
      const namePath=profile+"/"+name+"."+ext;
      const p=path.join(dir,namePath);
      const mixed=await prettier.format(target,{parser:"typescript",...opts});
      syntax(mixed,namePath);
      fs.mkdirSync(path.dirname(p),{recursive:true});
      fs.writeFileSync(p,base);
      fixtures.push({name:namePath,p,target,mixed,ext,profile});
    }
  }
  git("add","-A");git("commit","-qm","original typed fixtures");
  for(const f of fixtures)fs.writeFileSync(f.p,f.mixed);
  const start=performance.now();
  const result=JSON.parse(execFileSync(binary,["--apply","--json"],{cwd:dir,encoding:"utf8",
    maxBuffer:16*1024*1024,windowsHide:true}));
  const elapsed_ms=Math.round(performance.now()-start);
  const applied=new Map(result.files.map(row=>[row.path,row]));
  const skipped=new Map(result.skipped.map(row=>[row.path,row.reason]));
  const rows=fixtures.map(f=>{
    const actual=fs.readFileSync(f.p,"utf8");
    const a=syntax(actual,f.name),b=syntax(f.mixed,f.name);
    return {name:f.name,ext:f.ext,profile:f.profile,applied:applied.has(f.name),
      exact:actual===f.target,same_ast:a.structure===b.structure,
      same_comments:a.comments===b.comments,same_emit:a.javascript===b.javascript,
      untouched:actual===f.mixed,skip_reason:skipped.get(f.name),
      lines_before:applied.get(f.name)?.lines_before,lines_after:applied.get(f.name)?.lines_after};
  });
  const restored=JSON.parse(execFileSync(binary,["--undo","--json"],{cwd:dir,encoding:"utf8",windowsHide:true}));
  const undo_exact=fixtures.every(f=>fs.readFileSync(f.p,"utf8")===f.mixed);
  const summary=Object.fromEntries(["ts","tsx"].map(ext=>{
    const r=rows.filter(x=>x.ext===ext);
    return [ext,{total:r.length,applied:r.filter(x=>x.applied).length,
      exact:r.filter(x=>x.applied&&x.exact).length,
      independent_pass:r.filter(x=>x.applied&&x.same_ast&&x.same_comments&&x.same_emit).length}];
  }));
  console.log(JSON.stringify({node:process.version,typescript:ts.version,acorn:acorn.version,prettier:prettier.version,
    elapsed_ms,summary,result:{lines_before:result.lines_before,lines_after:result.lines_after},
    restored,undo_exact,rows},null,2));
  if(rows.some(r=>r.applied&&!(r.same_ast&&r.same_comments&&r.same_emit))||
      rows.some(r=>!r.applied&&!r.untouched)||!undo_exact)process.exitCode=1;
}finally{
  if(path.dirname(dir)===os.tmpdir()&&path.basename(dir).startsWith("unformat-ts-corpus-"))
    fs.rmSync(dir,{recursive:true,force:true});
}
