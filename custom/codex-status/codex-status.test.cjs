'use strict';
const assert = require('node:assert/strict');
const test = require('node:test');
const fs = require('node:fs');
const os = require('node:os');
const path = require('node:path');
const cp = require('node:child_process');
const s = require('./codex-status.cjs');
const base=1_798_000_000_000;
function event(name,id='test-session-A',turn='test-turn-1',other={}) {return {hook_event_name:name,session_id:id,turn_id:turn,cwd:'PRIVATE FOLDER',tool_input:{command:'SECRET TEST VALUE'},prompt:'PRIVATE PROMPT',...other};}
function tmp() {const p=fs.mkdtempSync(path.join(os.tmpdir(),'winrust-status-test-')); return {dir:p,state:path.join(p,'state'),ini:path.join(p,'mods','settings','agent-status.ini')};}
function act(p,name,now=base,id='test-session-A',turn='test-turn-1') {assert.equal(s.processEvent(event(name,id,turn),p.state,p.ini,now),true); return fs.readFileSync(p.ini,'utf8');}
function contains(p,text) {assert.ok(fs.readFileSync(p.ini,'utf8').includes(text));}
function clean(p) {fs.rmSync(p.dir,{recursive:true,force:true});}
test('a whitespace-only change never makes the first prompt a display title',()=>{
 const {DatabaseSync}=require('node:sqlite');
 const p=tmp(), id='11111111-2222-3333-4444-555555555555';
 const e=event('UserPromptSubmit',id,'turn',{cwd:'C:/MockProject'});
 try {
  const db=new DatabaseSync(path.join(p.dir,'state_5.sqlite'));
  try {
   db.exec('CREATE TABLE threads(id TEXT PRIMARY KEY, name TEXT, first_user_message TEXT)');
   const set=db.prepare('INSERT OR REPLACE INTO threads VALUES(?,?,?)');
   for(const prompt of ['Разбор проекта',' Разбор   проекта ','Разбор\tпроекта','Разбор\r\nпроекта','Разбор\u00a0проекта']) {
    set.run(id,'Разбор проекта',prompt);
    assert.equal(s.displayTitle(e,p.dir),'Проект: MockProject');
   }
   for(const [title,prompt] of [['ｔest case','test case'],['test case','test\u200b case']]) {
    set.run(id,title,prompt);
    assert.equal(s.displayTitle(e,p.dir),'Проект: MockProject');
   }
   set.run(id,'Сводка','Разбор проекта');
   assert.equal(s.displayTitle(e,p.dir),'Сводка');
  } finally {db.close();}
 } finally {clean(p);}
});
test('lifecycle and privacy',()=>{const p=tmp();try {
 assert.ok(act(p,'SessionStart').includes('status = \r\n'));
 assert.ok(act(p,'UserPromptSubmit').includes('Codex: думает'));
 assert.ok(act(p,'PreToolUse',base+10).includes('Codex: выполняет'));
 assert.ok(act(p,'PermissionRequest',base+20).includes('Codex: ждёт подтверждения'));
 assert.ok(act(p,'PostToolUse',base+30).includes('Codex: думает'));
 assert.ok(act(p,'SubagentStart',base+40).includes('Codex: подагенты'));
 assert.ok(act(p,'SubagentStop',base+50).includes('Codex: думает'));
 const done=act(p,'Stop',base+60); assert.ok(done.includes('Codex: готово')); assert.ok(done.includes('until = '+s.localTime(base+60+20000)));
 assert.ok(act(p,'PostToolUse',base+70).includes('Codex: готово'));
 assert.ok(act(p,'UserPromptSubmit',base+80,'test-session-A','turn-2').includes('Codex: думает'));
 assert.ok(act(p,'Stop',base+90,'test-session-A','test-turn-1').includes('Codex: думает'));
 assert.ok(act(p,'Interrupt',base+100,'test-session-A','turn-2').includes('Codex: остановлен'));
 assert.ok(act(p,'SessionEnd',base+110).includes('status = \r\n'));
 const files=fs.readFileSync(p.ini,'utf8')+fs.readFileSync(path.join(p.state,'state.json'),'utf8');
 for (const x of ['SECRET TEST VALUE','PRIVATE PROMPT','PRIVATE FOLDER','test-session-A','test-turn-1','turn-2']) assert.ok(!files.includes(x));
 assert.ok(!files.includes('\uFEFF'));
}finally{clean(p);}});
test('multi-session active priority and terminal isolation',()=>{const p=tmp();try {
 act(p,'UserPromptSubmit',base);act(p,'UserPromptSubmit',base+10,'session-B','turn-B');contains(p,'Codex: думает · 2');
 act(p,'PermissionRequest',base+20);contains(p,'Codex: ждёт подтверждения · 2');
 act(p,'SubagentStop',base+30);contains(p,'Codex: ждёт подтверждения · 2');
 act(p,'Stop',base+40,'session-B','turn-B');contains(p,'Codex: ждёт подтверждения\r\n');
 act(p,'SessionEnd',base+50);contains(p,'Codex: готово');
 act(p,'SessionStart',base+30000,'C','C');contains(p,'status = \r\n');
}finally{clean(p);}});
test('expiration and exact local time',()=>{const p=tmp();try{act(p,'UserPromptSubmit');contains(p,'until = '+s.localTime(base+5*60*1000));act(p,'SessionStart',base+5*60*1000+1,'other','x');contains(p,'status = \r\n'); assert.deepEqual(JSON.parse(fs.readFileSync(path.join(p.state,'state.json'),'utf8')),{});}finally{clean(p);}});
test('unknown/missing event does not overwrite',()=>{const p=tmp();try {act(p,'UserPromptSubmit');const old=fs.readFileSync(p.ini);assert.equal(s.processEvent({hook_event_name:'Unknown',session_id:'x'},p.state,p.ini,base+1),false);assert.equal(s.processEvent({hook_event_name:'Stop'},p.state,p.ini,base+1),false);assert.deepEqual(fs.readFileSync(p.ini),old);}finally{clean(p);}});
test('entry point: actual cmd wrapper with JSON on stdin, isolated APPDATA',()=>{const p=tmp();try{
 const wrapper=path.join(__dirname,'codex-status.cmd');const run=cp.spawnSync(process.env.ComSpec||'cmd.exe',['/d','/c',wrapper],{input:JSON.stringify(event('UserPromptSubmit')),env:{...process.env,APPDATA:p.dir},encoding:'utf8'});
 assert.equal(run.status,0,run.stderr);assert.equal(run.stdout,'');
 const dest=path.join(p.dir,'WinRust','mods','settings','agent-status.ini'); const ini=fs.readFileSync(dest,'utf8');assert.ok(ini.includes('Codex: думает'));assert.match(ini,/until = \d{4}-\d{2}-\d{2} \d{2}:\d{2}:\d{2}/);assert.ok(!ini.includes('PRIVATE'));
}finally{clean(p);}});
