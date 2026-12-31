// Reproduce mixed diffs from actual existing-file commits, without vendoring
// third-party code. Supply local checkouts or blob-verified fixture JSON files.
import fs from "node:fs";
import os from "node:os";
import path from "node:path";
import { createHash } from "node:crypto";
import { createRequire } from "node:module";
import { execFileSync } from "node:child_process";
const require = createRequire(import.meta.url);
const acorn = require("acorn");
const ts = require("typescript");
const prettier = require("prettier");
const manifest = JSON.parse(fs.readFileSync(new URL("./historical-sources.json", import.meta.url),"utf8"));
const binary = path.resolve(process.argv[2] || "target/release/git-unformat");
const mode = process.argv[3], location = process.argv[4];
if (!["--repos","--fixtures"].includes(mode) || !location)
  throw new Error("Usage: node scripts/historical-corpus.mjs BINARY --repos CHECKOUT_ROOT or --fixtures FIXTURE_DIR");
function gitBlob(bytes) {
  return createHash("sha1").update("blob "+bytes.length+"\0").update(bytes).digest("hex");
}
function readPair(s,index) {
  let before,after;
  if(mode==="--repos"){
    const cwd=path.resolve(location,s.repo);
    const show=ref=>execFileSync("git",["show",ref+":"+s.path],{cwd,maxBuffer:4*1024*1024});
    before=show(s.commit+"^");after=show(s.commit);
  }else{
    const data=JSON.parse(fs.readFileSync(path.resolve(location,"history-"+index+".json"),"utf8"));
    if(data.repo!==s.repo||data.commit!==s.commit||data.path!==s.path)throw new Error("Fixture identity mismatch");
    before=Buffer.from(data.before,"base64");after=Buffer.from(data.after,"base64");
  }
  if(gitBlob(before)!==s.before_sha||gitBlob(after)!==s.after_sha)throw new Error("Fixture blob hash mismatch: "+s.path);
  return [before.toString("utf8"),after.toString("utf8")];
}
const signature=x=>JSON.stringify(x,(k,v)=>["start","end","raw"].includes(k)?undefined:typeof v==="bigint"?String(v):v);
function js(source){
  const comments=[];
  const ast=acorn.parse(source,{ecmaVersion:"latest",sourceType:"module",allowReturnOutsideFunction:true,onComment:comments});
  return {ast:signature(ast),comments:signature(comments)};
}
function typed(source,name){
  const sf=ts.createSourceFile(name,source,ts.ScriptTarget.Latest,true,ts.ScriptKind.TS);
  if(sf.parseDiagnostics.length)throw new Error("TypeScript parse diagnostics");
  function visit(n){
    const children=[];
    ts.forEachChild(n,c=>{children.push(visit(c));});
    if(n.kind===ts.SyntaxKind.ParenthesizedExpression)return children[0];
    return [n.kind,n.flags,typeof n.text==="string"?n.text:null,children];
  }
  const scanner=ts.createScanner(ts.ScriptTarget.Latest,false,ts.LanguageVariant.Standard,source);
  const comments=[];
  for(let token=scanner.scan();token!==ts.SyntaxKind.EndOfFileToken;token=scanner.scan()){
    if(token===ts.SyntaxKind.SingleLineCommentTrivia||token===ts.SyntaxKind.MultiLineCommentTrivia)
      comments.push(scanner.getTokenText());
  }
  let emitted=null;
  if(!name.endsWith(".d.ts")){
    const r=ts.transpileModule(source,{fileName:name,reportDiagnostics:true,compilerOptions:{
      target:ts.ScriptTarget.ES2022,module:ts.ModuleKind.ESNext,removeComments:true}});
    if(r.diagnostics?.some(d=>d.category===ts.DiagnosticCategory.Error))throw new Error("TypeScript emit diagnostics");
    emitted=js(r.outputText).ast;
  }
  return {ast:JSON.stringify(visit(sf)[3]),comments:JSON.stringify(comments),emitted};
}
const parse=(s,name)=>name.endsWith(".ts")?typed(s,name):js(s);
const settings={
  semis:{printWidth:70,singleQuote:false,semi:true,trailingComma:"all"},
  nosemis:{printWidth:100,singleQuote:true,semi:false,tabWidth:4,trailingComma:"none"},
};
const dir=fs.mkdtempSync(path.join(os.tmpdir(),"unformat-history-"));
const fixtures=[],excluded=[];
function git(...args){return execFileSync("git",["-c","core.fsmonitor=false",...args],{cwd:dir,encoding:"utf8",windowsHide:true,maxBuffer:16*1024*1024});}
try{
  git("init","-q","-b","main");
  for(const [k,v] of Object.entries({"user.name":"Fixture","user.email":"fixture@example.invalid","core.autocrlf":"false","commit.gpgsign":"false"}))
    git("config","--local",k,v);
  for(const [index,s] of manifest.sources.entries()){
    const [base,target]=readPair(s,index);
    for(const [profile,options] of Object.entries(settings)){
      const name=profile+"/"+s.repo+"/"+s.commit.slice(0,12)+"/"+s.path;
      let mixed;
      try{
        mixed=await prettier.format(target,{parser:s.path.endsWith(".ts")?"typescript":"babel",...options});
        parse(mixed,s.path);
      }catch(e){
        excluded.push({name,reason:"formatter or independent parser refused fixture",detail:String(e.message).slice(0,200)});
        continue;
      }
      if(mixed===target){excluded.push({name,reason:"formatter did not change target"});continue;}
      const p=path.join(dir,name);
      fs.mkdirSync(path.dirname(p),{recursive:true});fs.writeFileSync(p,base);
      fixtures.push({name,p,target,mixed,source:s});
    }
  }
  if(!fixtures.length)throw new Error("No eligible historical fixtures");
  git("add","-A");git("commit","-qm","original file versions");
  for(const f of fixtures)fs.writeFileSync(f.p,f.mixed);
  const start=performance.now();
  const result=JSON.parse(execFileSync(binary,["--apply","--json"],{cwd:dir,encoding:"utf8",windowsHide:true,maxBuffer:16*1024*1024}));
  const elapsed_ms=Math.round(performance.now()-start);
  const applied=new Map(result.files.map(r=>[r.path,r])),skipped=new Map(result.skipped.map(r=>[r.path,r.reason]));
  const rows=fixtures.map(f=>{
    const actual=fs.readFileSync(f.p,"utf8");
    let verified=false;
    try{verified=JSON.stringify(parse(actual,f.source.path))===JSON.stringify(parse(f.mixed,f.source.path));}catch{}
    return {name:f.name,repo:f.source.repo,commit:f.source.commit,path:f.source.path,
      applied:applied.has(f.name),exact:actual===f.target,independent_pass:verified,untouched:actual===f.mixed,
      skip_reason:skipped.get(f.name),lines_before:applied.get(f.name)?.lines_before,lines_after:applied.get(f.name)?.lines_after};
  });
  const restored=result.files.length?JSON.parse(execFileSync(binary,["--undo","--json"],{cwd:dir,encoding:"utf8",windowsHide:true})):null;
  const undo_exact=fixtures.every(f=>fs.readFileSync(f.p,"utf8")===f.mixed);
  const summary={eligible:rows.length,excluded:excluded.length,applied:rows.filter(r=>r.applied).length,
    exact:rows.filter(r=>r.applied&&r.exact).length,independent_pass:rows.filter(r=>r.applied&&r.independent_pass).length,
    untouched:rows.filter(r=>!r.applied&&r.untouched).length};
  console.log(JSON.stringify({node:process.version,acorn:acorn.version,typescript:ts.version,prettier:prettier.version,
    elapsed_ms,summary,result:{lines_before:result.lines_before,lines_after:result.lines_after},undo_exact,restored,excluded,rows},null,2));
  if(rows.some(r=>r.applied&&!r.independent_pass)||rows.some(r=>!r.applied&&!r.untouched)||!undo_exact)process.exitCode=1;
}finally{
  if(path.dirname(dir)===os.tmpdir()&&path.basename(dir).startsWith("unformat-history-"))fs.rmSync(dir,{recursive:true,force:true});
}
