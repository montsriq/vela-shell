'use strict';
const fs=require('node:fs');const path=require('node:path');const crypto=require('node:crypto');const assert=require('node:assert/strict');
const cfg=path.join(process.env.USERPROFILE,'.codex','hooks.json');
const backup=path.join(__dirname,'hooks.before-winrust.json');
const orig=fs.readFileSync(cfg);const obj=JSON.parse(orig.toString('utf8').replace(/^\uFEFF/,''));
if(!obj.hooks || typeof obj.hooks!=='object' || Array.isArray(obj.hooks))throw new Error('Invalid hook config; no changes made');
const original=JSON.parse(JSON.stringify(obj));
const command=path.join(__dirname,'codex-status.cmd').replaceAll('\\','/');
const events=['SessionStart','UserPromptSubmit','PreToolUse','PermissionRequest','PostToolUse','SubagentStart','SubagentStop','Stop','Interrupt','SessionEnd'];
for(const event of events){
  const arr=obj.hooks[event]??(obj.hooks[event]=[]);
  if(!Array.isArray(arr)) throw new Error('Unexpected config shape');
  if(!arr.some(g=>Array.isArray(g.hooks)&&g.hooks.some(h=>h.command===command)))arr.push({hooks:[{type:'command',command,timeout:2}]});
}
for(const [event,old] of Object.entries(original.hooks)){assert.deepEqual(obj.hooks[event].slice(0,old.length),old);}
assert.deepEqual(Object.fromEntries(Object.entries(obj).filter(([k])=>k!=='hooks')),Object.fromEntries(Object.entries(original).filter(([k])=>k!=='hooks')));
if(!fs.existsSync(backup))fs.writeFileSync(backup,orig,{flag:'wx'});
const buf=Buffer.from(JSON.stringify(obj,null,2)+'\n','utf8');
const tmp=cfg+'.winrust.'+process.pid+'.tmp';
try {
 fs.writeFileSync(tmp,buf,{flag:'wx'});
 if(!fs.readFileSync(cfg).equals(orig))throw new Error('Hook config changed concurrently; no changes made');
 fs.renameSync(tmp,cfg);
}finally{try{fs.unlinkSync(tmp)}catch{}}
const out=JSON.parse(fs.readFileSync(cfg,'utf8'));
assert.deepEqual(out,obj);
for (const [event,old] of Object.entries(original.hooks))assert.deepEqual(out.hooks[event].slice(0,old.length),old);
console.log(`Preserved ${Object.values(original.hooks).flat().length} original hook groups. Registered ${events.length} separate WinRust status hooks.`);
console.log('Backup: '+backup);
console.log('Hook configuration SHA256: '+crypto.createHash('sha256').update(fs.readFileSync(cfg)).digest('hex'));
