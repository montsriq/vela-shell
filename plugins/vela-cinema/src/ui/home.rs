use super::*;
use crate::catalog::{Library,Title,Status,Filters};
use std::cell::RefMut;

mod filters;
mod render;
mod cards;
mod input;
pub use input::{message,key};

#[derive(Clone,Copy,PartialEq,Debug)]
enum Action {
    Tab(usize), Search, Clear, Reload, Sources, Filter(usize), Choose(usize), Reset, Next,
    Hero, Details(usize), Save, Source(usize), Play, Close, Up, Down,
}

struct Menu {
    field:usize, values:Vec<String>, selected:usize, start:usize, anchor:Rect, rows:usize,
}

pub struct Screen {
    pub lib:Library,
    hits:Vec<(Rect,Action)>,
    hot:Option<Action>,
    focus:Option<Action>,
    menu:Option<Menu>,
    dialog:Option<Rect>,
    info:bool,
    scroll:f32,
    end:f32,
    edit:bool,
}

impl Screen {
    pub fn new(window:HWND)->Self {
        Self { lib:Library::new(window as usize),hits:vec![],hot:None,focus:None,menu:None,
            info:false,scroll:0.,end:0.,edit:false,dialog:None }
    }

    fn at(&self,x:f32,y:f32)->Option<Action>{
        self.hits.iter().rev().find(|(r,_)|r.contains(x,y)).map(|(_,a)|*a)
    }
}

#[derive(Clone,Copy)]
struct Layout {
    w:f32, h:f32, margin:f32, top:f32, search:Rect, cols:usize, gap:f32,
}

impl Layout {
    fn new(w:f32,h:f32)->Self {
        let compact=w<865.;
        let margin=(w*0.03).clamp(14.,42.);
        let top=if compact {112.} else {76.};
        let sw=if compact {w-margin*2.-206.} else {(w-margin*2.-626.).clamp(150.,340.)};
        let search=rect(w-margin-46.-sw,if compact {9.} else {18.},sw,38.);
        let cols=if w<550. {2} else if w<755. {3} else if w<965. {4} else if w<1140. {5} else {(w/187.).floor().min(9.) as usize};
        Self { w,h,margin,top,search,cols,gap:(w*0.015).clamp(12.,22.) }
    }

    fn content(&self)->f32 { self.w-2.*self.margin }
    fn card_width(&self)->f32 { (self.content()+self.gap)/self.cols as f32-self.gap }
}

pub fn place(a:&App,r:RECT,dpi:i32) {
    let k=dpi as f32/96.;
    let layout=Layout::new(r.right as f32/k,r.bottom as f32/k);
    let s=a.home.borrow();
    let show=s.lib.selected.is_none() && (s.edit || !s.lib.query.is_empty()) && s.menu.is_none() && !s.info;
    let search=layout.search;
    let area=RECT {left:((search.x+38.)*k).round() as i32,top:((search.y+9.)*k).round() as i32,
        right:((search.right()-30.)*k).round() as i32,bottom:((search.bottom()-7.)*k).round() as i32};
    drop(s);
    a.search.place(show.then_some(area),dpi);
}

struct Frame<'a,'b>{
    p:&'a Painter<'b>,
    l:Layout,
    c:Palette,
    bg:Color,
    panel:Color,
    s:RefMut<'a,Screen>,
}

pub fn paint(a:&App,p:&Painter) {
    let area=p.area();
    let mut f=Frame {p,l:Layout::new(area.w,area.h),c:palette(style::pal()),
        bg:draw::color(style::pal().bg),panel:draw::color(style::pal().hover),s:a.home.borrow_mut()};
    f.s.hits.clear();
    f.s.dialog=None;
    p.fill(area,0.,f.bg);
    f.content();
    f.header();
    if let Some(t)=f.s.lib.selected.clone() {
        f.s.hits.clear();
        p.fill(area,0.,Color::BLACK.alpha(0.65));
        f.details(&t);
    } else if f.s.menu.is_some() {
        f.s.hits.clear();
        f.menu();
    } else if f.s.info {
        f.s.hits.clear();
        f.sources();
    }
}

impl Frame<'_,'_> {
    fn label(&self,a:Rect,text:&str,size:f32,weight:u16,color:Color){
        self.p.text(text,a,TextStyle {size,weight,color,align:Align::Left,wrap:false});
    }

    fn hit(&mut self,a:Rect,action:Action){
        self.s.hits.push((a,action));
        if self.s.hot==Some(action) { self.p.fill(a,9.5,self.c.text.alpha(0.09)); }
        if self.s.focus==Some(action) { self.p.stroke(a,9.5,2.,self.c.accent); }
    }

    fn button(&mut self,a:Rect,action:Action,text:&str,primary:bool){
        let color=if primary { self.c.on_accent } else { self.c.text };
        self.p.fill(a,9.5,if primary {self.c.accent} else {self.c.well});
        self.hit(a,action);
        draw::caption(self.p,a.inset(6.,0.),text,14.,600,color);
    }

    fn icon(&mut self,a:Rect,action:Action,glyph:char,color:Color){
        self.hit(a,action);
        self.p.icon(glyph,a,17.,color);
    }

    fn save(&mut self,a:Rect,t:&Title){
        let saved=self.s.lib.saved.favorite(t);
        self.p.fill(a,9.5,self.c.well);
        self.icon(a,Action::Save,if saved { '\u{e735}' } else { '\u{e734}' },
            if saved { self.c.accent } else { self.c.text });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn search_and_cards_fit_at_minimum_width_and_resize_breakpoints() {
        for w in [424.,540.,680.,864.,865.,920.,1140.,1344.,1920.] {
            let l=Layout::new(w,680.);
            assert!(l.search.w>=142. && l.search.right()+40.<w);
            assert!(l.search.x-43.>=l.margin+115.);
            assert!(l.card_width()>=150.);
            assert!((l.card_width()*l.cols as f32+l.gap*(l.cols-1) as f32-l.content()).abs()<0.01);
        }
    }
}
