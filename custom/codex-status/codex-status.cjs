'use strict';
// Local-only Codex lifecycle hook for the installed WinRust Agent Status mod.
// Intentionally never stores or publishes prompts, commands, tool arguments, paths or model identifiers.
const fs = require('node:fs');
const path = require('node:path');
const crypto = require('node:crypto');
const os = require('node:os');
const GENERIC = 'Задача Codex';
const E = {
  UserPromptSubmit: ['thinking', 5 * 60],
  PreToolUse: ['tool', 15 * 60],
  PermissionRequest: ['approval', 15 * 60],
  PostToolUse: ['thinking', 5 * 60],
  PreCompact: ['thinking', 5 * 60],
  PostCompact: ['thinking', 5 * 60],
  SubagentStart: ['agent', 15 * 60],
  SubagentStop: ['thinking', 5 * 60],
  Stop: ['done', 20],
  Interrupt: ['stopped', 20],
};
const LABEL = {
  thinking: 'думает', tool: 'выполняет', approval: 'ждёт подтверждения',
  agent: 'подагенты', done: 'готово', stopped: 'остановлен',
};
const PRIORITY = { approval: 4, tool: 3, agent: 3, thinking: 2, done: 1, stopped: 1 };
const TERMINAL = new Set(['done', 'stopped']);
const ACTIVE = new Set(['thinking', 'tool', 'approval', 'agent']);
const EVENTS = new Set([...Object.keys(E), 'SessionStart', 'SessionEnd']);
const ID = /^[0-9a-f]{24}$/;
const hashId = (id) => typeof id === 'string' && id.length > 0 && id.length <= 256 ? crypto.createHash('sha256').update(id).digest('hex').slice(0, 24) : null;
function localTime(ms) {
  const d = new Date(ms), p = (n) => String(n).padStart(2, '0');
  return `${d.getFullYear()}-${p(d.getMonth()+1)}-${p(d.getDate())} ${p(d.getHours())}:${p(d.getMinutes())}:${p(d.getSeconds())}`;
}
// Only independent display-name metadata may enter the summary.
function sanitizeTitle(value) {
  if(typeof value !== 'string' || value.length > 200 || /[\p{Cc}\p{Cf}\p{Zl}\p{Zp}]/u.test(value)) return null;
  let v=value.normalize('NFKC').trim().replace(/\s+/g,' ');
  if (!v || /[\\/@<>{}\x60]/.test(v) || /\b(?:https?:|file:|www\.|api[_ -]?key|password|token|secret|bearer|sk-[\w-]+|gh[pousr]_[\w-]+)/iu.test(v) || /(?:ключ\s+api|пароль|токен|секрет|почта)/iu.test(v) || /[a-z0-9_-]{32,}/i.test(v) || /(?:\+?\d[\s()-]*){9,}/.test(v) || /^[a-z]:/i.test(v)) return null;
  if (!/^[\p{L}\p{N}\p{M} .,:!?«»'"()_–—-…]+$/u.test(v)) return null;
  const chars=Array.from(v);
  return chars.length>56?chars.slice(0,55).join('').trimEnd()+'…':v;
}
function workspaceTitle(cwd) {
  if(typeof cwd!=='string' || cwd.length>1024 || !/^(?:[a-z]:[\\/]|\/)/i.test(cwd))return null;
  const base=cwd.replace(/[\\/]+$/,'').split(/[\\/]/).at(-1);
  if(!base || base.toLowerCase()===os.userInfo().username.toLowerCase() || !/^[\p{L}\p{N}_. -]{2,44}$/u.test(base) || /^(?:Users|Windows|home|Desktop|Downloads|Documents|AppData|tmp|temp|system32)$/i.test(base)) return null;
  const v=sanitizeTitle(base);
  return v?'Проект: '+v:null;
}
function displayTitle(event, codexHome) {
  const id=event.session_id;
  // Lookup only the display name for this exact session, excluding raw first prompt.
  if(typeof id==='string' && /^[0-9a-f]{8}-(?:[0-9a-f]{4}-){3}[0-9a-f]{12}$/i.test(id)) {
    let db;
    try {
      const file=path.join(codexHome,'state_5.sqlite');
      if(fs.existsSync(file)) {
        const {DatabaseSync}=require('node:sqlite');
        db=new DatabaseSync(file,{readOnly:true,timeout:0});
        // Сравниваем без пробельных символов внутри SQLite, текст запроса не выходит из базы.
        const spaces=[9,10,11,12,13,32,160,0x1680,0x2000,0x2001,0x2002,0x2003,0x2004,0x2005,0x2006,0x2007,0x2008,0x2009,0x200a,0x200b,0x200c,0x200d,0x2028,0x2029,0x202f,0x205f,0x2060,0x3000,0xfeff];
        const compact=column=>spaces.reduce((sql,code)=>`replace(${sql},char(${code}),'')`,column);
        const row=db.prepare(`SELECT name AS display_name FROM threads WHERE id=? AND name != ''
          AND ${compact('name')} != ${compact("coalesce(first_user_message,'')")}`).get(id);
        const name=row?.display_name;
        const title=typeof name==='string' && name===name.normalize('NFKC') && sanitizeTitle(name);
        if(title)return title;
      }
    } catch {} finally {try{db?.close();}catch{}}
  }
  return workspaceTitle(event.cwd);
}
function validEntries(raw, now) {
  const state = Object.create(null);
  for (const [k,v] of Object.entries(raw || {})) {
    if (!ID.test(k) || !v || !Object.hasOwn(LABEL, v.kind) || !Number.isFinite(v.changed) || !Number.isFinite(v.expires) || v.expires <= now || v.expires > now + 15*60*1000 || v.changed > now + 30000) continue;
    if (v.turn !== null && !ID.test(v.turn || '')) continue;
    state[k] = {kind:v.kind, changed:v.changed, expires:v.expires, turn:v.turn, title:sanitizeTitle(v.title)||GENERIC, started:Number.isFinite(v.started)&&v.started<=v.changed&&v.started>0?v.started:v.changed};
  }
  return state;
}
function transition(state, event, now, title=null) {
  const id = hashId(event.session_id), name = event.hook_event_name;
  if (!id || !EVENTS.has(name)) return state;
  if (name === 'SessionEnd') { delete state[id]; return state; }
  if (name === 'SessionStart') return state; // No user turn yet: idle is hidden; don't erase a resumed active turn.
  const turn = hashId(event.turn_id), old = state[id];
  if (old && old.turn && turn && old.turn !== turn && name !== 'UserPromptSubmit') return state;
  // Late tool events must not resurrect a completed/aborted turn.
  if (old && TERMINAL.has(old.kind) && name !== 'UserPromptSubmit' && (!turn || !old.turn || old.turn === turn)) return state;
  // Preserve explicit parent approval while a subagent starts/stops.
  if (old?.kind === 'approval' && (name === 'SubagentStart' || name === 'SubagentStop')) return state;
  const [kind, ttl] = E[name];
  state[id] = { kind, changed:now, expires:now + ttl*1000, turn:turn || old?.turn || null, title:sanitizeTitle(title)||(name==='UserPromptSubmit'?GENERIC:old?.title)||GENERIC, started: name==='UserPromptSubmit'?now:(old?.started||now) };
  return state;
}
function select(state, now) {
  const all = Object.values(state).filter(v=>v.expires > now);
  const active = all.filter(v=>ACTIVE.has(v.kind));
  const candidates = active.length ? active : all;
  const best = candidates.sort((a,b)=>PRIORITY[b.kind]-PRIORITY[a.kind] || b.changed-a.changed)[0];
  return {best,activeCount:active.length};
}
function pick(state,now) {
  const {best,activeCount}=select(state,now);
  if (!best) return {status:'',until:''};
  const extra = activeCount > 1 ? ` · ${Math.min(activeCount,99)}` : '';
  return {status:`Codex: ${LABEL[best.kind]}${extra}`,until:localTime(best.expires)};
}
function summaryFor(state,now) {
  const {best,activeCount}=select(state,now);
  if(!best)return null;
  return {version:1,title:sanitizeTitle(best.title)||GENERIC,stage:LABEL[best.kind],
    activeCount:Math.min(activeCount,99),startedAt:new Date(best.started||best.changed).toISOString(),
    expiresAt:new Date(best.expires).toISOString()};
}
function iniFor(item) { return `# Local Codex status (automatically expires)\r\nstatus = ${item.status}\r\nuntil = ${item.until}\r\n`; }
function sleep(ms) { Atomics.wait(new Int32Array(new SharedArrayBuffer(4)),0,0,ms); }
function atomicWrite(file, value) {
  fs.mkdirSync(path.dirname(file), {recursive:true});
  const tmp = `${file}.${process.pid}.${crypto.randomBytes(6).toString('hex')}.tmp`;
  try {
    fs.writeFileSync(tmp, value, {encoding:'utf8',flag:'wx'});
    for (let i=0;;i++) {
      try { fs.renameSync(tmp,file); break; }
      catch(err) { if(i>=4 || !['EPERM','EACCES','EBUSY'].includes(err.code)) throw err; sleep(20); }
    }
  } finally { try {fs.unlinkSync(tmp);} catch {} }
}
function lock(root, fn) {
  const file=path.join(root,'.lock');
  fs.mkdirSync(root,{recursive:true});
  for(let i=0;i<20;i++) {
    let fd;
    try { fd=fs.openSync(file,'wx'); }
    catch(e) { if(e.code !== 'EEXIST') throw e; try {if(Date.now()-fs.statSync(file).mtimeMs>10000)fs.unlinkSync(file);}catch{} sleep(20);continue; }
    try{return fn();}finally{try{fs.closeSync(fd);}catch{} try{fs.unlinkSync(file);}catch{}}
  }
  return false; // Never hold up a Codex turn.
}
function processEvent(event, root, ini, now=Date.now(), codexHome=null) {
  if (!event || !EVENTS.has(event.hook_event_name) || !hashId(event.session_id)) return false;
  return lock(root,()=>{
    const stateFile=path.join(root,'state.json');
    let raw={}; try{if(fs.statSync(stateFile).size<128*1024)raw=JSON.parse(fs.readFileSync(stateFile,'utf8'));}catch{}
    const title=codexHome?displayTitle(event,codexHome):workspaceTitle(event.cwd);
    const state=transition(validEntries(raw,now),event,now,title);
    // Bound data accumulation on machines with many sessions.
    const entries=Object.entries(state).sort((a,b)=>b[1].changed-a[1].changed).slice(0,256);
    const bounded=Object.fromEntries(entries);
    atomicWrite(stateFile,JSON.stringify(bounded));
    atomicWrite(ini,iniFor(pick(bounded,now)));
    // Separate companion file; the strict INI consumer stays unchanged.
    try{atomicWrite(path.join(path.dirname(ini),'codex-task-summary.json'),JSON.stringify(summaryFor(bounded,now)));}catch{}
    return true;
  });
}
function main() {
  try {
    const raw=fs.readFileSync(0,'utf8');
    if(raw.length>8*1024*1024) return;
    const event=JSON.parse(raw.replace(/^\uFEFF/,''));
    const appData=process.env.APPDATA;
    if(!appData) return;
    const root=path.join(appData,'WinRust','codex-status');
    const ini=path.join(appData,'WinRust','mods','settings','agent-status.ini');
    // Tests may target a separate temporary APPDATA through the normal environment.
    processEvent(event,root,ini,Date.now(),process.env.CODEX_HOME||path.join(os.homedir(),'.codex'));
  }catch{} // Cosmetic hook, fail-open with no diagnostic containing user data.
}
if(require.main===module)main();
module.exports={hashId,validEntries,transition,pick,processEvent,iniFor,localTime,summaryFor,displayTitle,sanitizeTitle,workspaceTitle};
