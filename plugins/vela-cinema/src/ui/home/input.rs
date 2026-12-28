use super::*;
use super::super::search::*;
use windows_sys::Win32::UI::Input::KeyboardAndMouse::*;

const FIND:usize=4;
const CHANGE:u32=WM_APP+4;

fn redraw(a:&App) {
    unsafe {InvalidateRect(a.window,null_mut(),0);}
}

fn shift(s:&mut Screen,n:i32) {
    s.hot=None;
    s.focus=None;
    if let Some(menu)=&mut s.menu {
        menu.start=(menu.start as i32+n).clamp(0,(menu.values.len()-menu.rows) as i32) as usize;
    } else if s.lib.selected.is_none() {
        s.scroll=(s.scroll+n as f32*68.).clamp(0.,s.end);
    }
}

fn action(a:&App,op:Action){
    let h=a.window;
    let mut s=a.home.borrow_mut();
    let editing=op==Action::Search;
    s.edit=editing;
    s.focus=None;
    s.hot=None;
    if op!=Action::Sources {s.info=false;}
    let mut clear=false;
    match op {
        Action::Tab(tab)=>{
            s.lib.filters=Filters{tab,..Default::default()};
            clear=true;
        }
        Action::Clear=>clear=true,
        Action::Reload=>{
            s.scroll=0.;
            s.lib.fetch(1);
        }
        Action::Sources=>s.info = !s.info,
        Action::Search=>{},
        Action::Filter(field)=>{
            let Some(&(anchor,_))=s.hits.iter().find(|(_,act)| *act==op) else {return};
            let values=filters::choices(&s.lib,field);
            let selected=filters::selected(&s.lib,field);
            let mut r=RECT::default();
            unsafe {GetClientRect(h,&mut r);}
            let rows=values.len().min(((r.bottom*96/dpi(h)-86)/34).clamp(1,10) as usize);
            let start=selected.saturating_sub(rows-1);
            s.menu=Some(Menu{field,values,selected,start,anchor,rows});
        }
        Action::Choose(index)=>{
            if let Some(m)=s.menu.take() {
                if let Some(label)=m.values.get(index) {
                    if let Some(i)=filters::choices(&s.lib,m.field).iter().position(|v| v==label) {
                        filters::choose(&mut s.lib,m.field,i);
                        s.scroll=0.;
                        s.lib.rebuild();
                    }
                }
            }
        }
        Action::Up=>shift(&mut s,-1),
        Action::Down=>shift(&mut s,1),
        Action::Reset=>{
            s.lib.filters=Filters{tab:s.lib.filters.tab,..Default::default()};
            s.scroll=0.;
            s.lib.rebuild();
        }
        Action::Next=>{
            if !s.lib.can_advance() {return;}
            let n=s.lib.page+1;
            s.lib.fetch(n);
        }
        Action::Details(index)=>{
            let item=if index==usize::MAX {s.lib.hero()}else{s.lib.entries.get(index)}.cloned();
            if let Some(t)=item {
                s.lib.source=t.prefer(s.lib.filters.source.unwrap_or_else(preferred));
                s.lib.loader.alternatives(&t);
                s.lib.selected=Some(t);
            }
        }
        Action::Save=>{
            if let Some(t)=s.lib.selected.as_ref().or_else(||s.lib.hero()).cloned() {s.lib.toggle(&t);}
        }
        Action::Close=>{
            s.info=false;
            s.menu=None;
            s.lib.selected=None;
        }
        Action::Source(i)=>s.lib.source=i,
        Action::Play | Action::Hero=>{
            let t=if op==Action::Play {s.lib.selected.clone()} else {s.lib.hero().cloned()};
            if let Some(t)=t {
                let source=if op==Action::Play {s.lib.source} else if s.lib.saved.last.is_some() {
                    s.lib.saved.source
                } else {preferred()};
                s.lib.selected=None;
                drop(s);
                a.play(t,source);
                return;
            }
        }
    }
    if clear {
        s.scroll=0.;
        s.lib.change_query(String::new());
        unsafe {KillTimer(h,FIND);}
    }
    drop(s);
    if clear {a.search.set("");}
    layout(a);
    if editing {a.search.focus();} else {unsafe {SetFocus(h);}}
}

fn cycle(a:&App,back:bool){
    let mut s=a.home.borrow_mut();
    let count=s.hits.len();
    if count==0 {return;}
    let current=s.hits.iter().position(|(_,op)|Some(*op)==s.focus);
    let next=if back {(current.unwrap_or(0)+count-1)%count}else{current.map_or(0,|i|(i+1)%count)};
    s.focus=Some(s.hits[next].1);
    redraw(a);
}

pub fn key(h:HWND,msg:&MSG)->bool {
    if msg.message!=WM_KEYDOWN {return false;}
    let Some(a)=app() else{return false};
    if a.phase.get()!=Phase::Library {return false;}
    let vk=msg.wParam as u16;
    if vk==b'K' as u16 && unsafe {GetKeyState(VK_CONTROL as i32)}<0 {
        action(&a,Action::Close);
        action(&a,Action::Search);
        return true;
    }
    if msg.hwnd!=h {return false;}
    match vk {
        VK_ESCAPE=>action(&a,Action::Close),
        VK_TAB|VK_RIGHT|VK_LEFT=>cycle(&a,vk==VK_LEFT || unsafe{GetKeyState(VK_SHIFT as i32)}<0),
        VK_RETURN|VK_SPACE=>{
            let op=a.home.borrow().focus;
            if let Some(op)=op {action(&a,op);}
        }
        VK_UP|VK_DOWN|VK_NEXT|VK_PRIOR|VK_HOME|VK_END=>{
            let n=match vk { VK_UP=>-1,VK_DOWN=>1,VK_NEXT=>6,VK_PRIOR=>-6,VK_HOME=>-100000,_=>100000 };
            shift(&mut a.home.borrow_mut(),n);
            redraw(&a);
        }
        VK_F5=>action(&a,Action::Reload),
        _=>return false,
    }
    true
}

pub fn message(a:&App,msg:u32,wp:WPARAM,lp:LPARAM)->Option<LRESULT>{
    let h=a.window;
    if msg==LOADED {
        let mut s=a.home.borrow_mut();
        let (update,art)=s.lib.arrival();
        if (update || art) && a.phase.get()==Phase::Library {
            if update {
                if matches!(s.focus,Some(Action::Details(_))) { s.focus=None; }
                s.hits.clear();
                s.hot=None;
            }
            redraw(a);
        } else if update {
            let added=a.playing.borrow_mut().as_mut().is_some_and(|t|s.lib.update_playing(t));
            if added {
                drop(s);
                a.bar.set(None);
                layout(a);
            }
        }
        return Some(0);
    }
    if msg==WM_CTLCOLOREDIT {return Some(a.search.color(wp as _));}
    if a.phase.get()!=Phase::Library {return None;}
    let coords=|| {
        let scale=dpi(h) as f32/96.;
        let x=lp as i16 as f32/scale;
        let y=(lp>>16) as i16 as f32/scale;
        (x,y)
    };
    match msg {
        WM_MOUSEWHEEL=>{
            let delta=(wp>>16) as i16;
            if delta!=0 {
                shift(&mut a.home.borrow_mut(),-i32::from(delta.signum())*2);
                redraw(a);
            }
        }
        WM_MOUSEMOVE=>{
            let (x,y)=coords();
            let hot=a.home.borrow().at(x,y);
            let mut s=a.home.borrow_mut();
            if hot.is_some(){unsafe {SetCursor(LoadCursorW(null_mut(),IDC_HAND));}}
            if s.hot!=hot {s.hot=hot;redraw(a);}
        }
        WM_LBUTTONUP=>{
            unsafe {UpdateWindow(h);}
            let (x,y)=coords();
            let op=a.home.borrow().at(x,y);
            if op.is_none() && a.home.borrow().dialog.is_some_and(|r|r.contains(x,y)) {return Some(0);}
            action(a,op.unwrap_or(Action::Close));
        }
        WM_COMMAND if (wp as u16 as i32)==SEARCH=>{
            if wp>>16==EN_CHANGE as usize {unsafe{PostMessageW(h,CHANGE,0,0);}}
        }
        WM_COMMAND if wp==SEARCH_CANCEL as usize=>action(a,Action::Clear),
        WM_COMMAND if wp==SEARCH_TAB as usize=>{action(a,Action::Close);cycle(a,false);}
        WM_COMMAND if wp==SEARCH_OK as usize=>{
            unsafe {KillTimer(h,FIND);}
            action(a,Action::Close);
            if a.home.borrow().lib.filters.tab!=3 {action(a,Action::Reload);}
        }
        CHANGE=>{
            let text=a.search.text();
            let mut s=a.home.borrow_mut();
            if text!=s.lib.query {
                s.lib.change_query(text);
                s.scroll=0.;
                unsafe {
                    KillTimer(h,FIND);
                    if !s.lib.query.trim().is_empty() && s.lib.filters.tab!=3 {SetTimer(h,FIND,600,None);}
                }
                redraw(a);
            }
        }
        WM_TIMER if wp==FIND=>{
            unsafe {KillTimer(h,FIND);}
            let mut s=a.home.borrow_mut();
            if !s.lib.query.trim().is_empty() && s.lib.filters.tab!=3 {s.lib.fetch(1);}
            redraw(a);
        }
        _=>return None,
    }
    Some(0)
}
