use super::*;

pub(super) fn tabs()->[&'static str;4] {
    [t!("Главная","Home"), t!("Фильмы","Movies"), t!("Сериалы","TV series"), t!("Избранное","Favorites")]
}

impl Frame<'_,'_> {
    pub(super) fn header(&mut self) {
        let l=self.l;
        self.p.fill(rect(0.,0.,l.w,l.top),0.,self.bg);
        let y=l.search.y;
        if let Some(img)=self.s.lib.image("") {
            self.p.image(&img,rect(l.margin,y+2.,34.,34.),0.,1.);
        }
        self.label(rect(l.margin+40.,y,75.,38.),t!("Кино","Cinema"),21.,650,self.c.text);
        let nav=if l.w<865. {rect(l.margin,58.,l.content(),40.)}
            else {rect(l.margin+120.,y-1.,(l.search.x-l.margin-185.).min(419.),40.)};
        self.p.fill(nav,12.,self.panel);
        let width=(nav.w-6.)/4.;
        for (i,name) in tabs().iter().enumerate() {
            let b=rect(nav.x+3.+i as f32*width,nav.y+3.,width,34.);
            let active=self.s.lib.filters.tab==i;
            if active {self.p.fill(b,9.5,self.c.raised);}
            self.hit(b,Action::Tab(i));
            draw::caption(self.p,b,name,13.,if active {600} else {400},if active {self.c.text}else{self.c.dim});
        }
        let search=l.search;
        self.p.fill(search,9.5,self.panel);
        self.hit(search,Action::Search);
        self.p.icon('\u{e721}',rect(search.x+4.,search.y,31.,38.),16.,self.c.dim);
        if self.s.edit {self.p.stroke(search,9.5,1.5,self.c.accent);}
        if !self.s.edit && self.s.lib.query.is_empty() {
            self.label(rect(search.x+36.,search.y,search.w-42.,38.),if search.w<200. {t!("Поиск","Search")}
                else {t!("Фильм или сериал","Movie or series")},13.5,400,self.c.dim);
            if search.w>=265. {
                let key=rect(search.right()-58.,search.y+9.,49.,20.);
                self.p.stroke(key,5.,1.,self.c.line);
                draw::caption(self.p,key,"Ctrl K",11.5,500,self.c.dim);
            }
        } else if !self.s.lib.query.is_empty() {
            self.icon(rect(search.right()-29.,y+4.,28.,30.),Action::Clear,'\u{e711}',self.c.dim);
        }
        self.icon(rect(search.x-43.,y,38.,38.),Action::Reload,'\u{e72c}',self.c.dim);
        self.icon(rect(l.w-l.margin-38.,y,38.,38.),Action::Sources,'\u{ea18}',self.c.accent);
        if self.s.lib.status.contains(&Status::Offline) {
            self.p.circle(l.w-l.margin-8.,y+8.,3.5,self.c.warn);
        }
    }

    fn tools(&mut self,y:f32)->f32 {
        let l=self.l;
        let f=&self.s.lib.filters;
        let title=if !self.s.lib.query.trim().is_empty() {t!("Найдено","Found")}
            else if f.tab==0 {t!("Каталог","Catalog")} else {tabs()[f.tab]};
        let active=f.active() || f.sort!=0;
        let count=self.s.lib.visible.len();
        let cols=if l.w>=910. {7} else if l.w>=620. {4} else {3};
        let inline=l.w>=1090.;
        let left=if inline {l.margin+190.} else {l.margin};
        let gap=8.;
        let widths=[1.23,0.94,0.87,1.,1.10,1.14,1.4];
        let available=l.w-l.margin-left;
        let unit=(available-gap*(cols-1) as f32)/if cols==7 {widths.iter().sum::<f32>()} else {cols as f32};
        let n=if self.s.lib.loading() { "…".into() } else {count.to_string()};
        self.label(rect(l.margin,y,if active {143.}else{180.},36.),&format!("{title}  {n}"),19.,600,self.c.text);
        if active { self.icon(rect(l.margin+142.,y,36.,36.),Action::Reset,'\u{e894}',self.c.accent); }
        let mut x=left;
        let mut row=y+if inline {0.}else{42.};
        for (i,factor) in widths.iter().enumerate() {
            if i!=0 && i%cols==0 { x=left;row+=42.; }
            let w=unit*if cols==7 {*factor} else {1.};
            let r=rect(x,row,w,35.);
            self.p.fill(r,9.5,self.panel);
            self.hit(r,Action::Filter(i));
            let label=filters::label(&self.s.lib,i);
            let ink=if filters::selected(&self.s.lib,i)==0 {self.c.text} else {self.c.accent};
            self.label(rect(x+10.,row,w-31.,35.),&label,13.,500,ink);
            self.p.icon('\u{e70d}',rect(r.right()-23.,row,18.,35.),11.,self.c.dim);
            x+=w+gap;
        }
        row+51.
    }

    pub(super) fn content(&mut self) {
        let l=self.l;
        let mut y=l.top-self.s.scroll;
        if let Some(t)=self.s.lib.hero().cloned() {
            let h=(l.h*0.39).clamp(238.,390.);
            if y+h>l.top { self.hero(rect(l.margin,y,l.content(),h),&t); }
            y+=h+22.;
        }
        y=self.tools(y);
        let w=l.card_width();
        let pitch=w*1.48+68.;
        self.s.lib.loader.capacity=(l.cols*((l.h/pitch).ceil() as usize+2)+4).max(64);
        let n=self.s.lib.visible.len();
        for row in 0..n.div_ceil(l.cols) {
            let top=y+row as f32*pitch;
            if top+pitch<=l.top { continue; }
            if top>l.h { break; }
            for col in 0..l.cols {
                let Some(&i)=self.s.lib.visible.get(row*l.cols+col) else { break };
                let r=rect(l.margin+col as f32*(w+l.gap),top,w,w*1.48);
                self.poster(i,r);
            }
        }
        y+=n.div_ceil(l.cols) as f32*pitch;
        let lib=&self.s.lib;
        if n==0 {
            let (msg,retry)=if lib.loading() {
                (t!("Загружаем каталог…","Loading catalog…"),false)
            } else if lib.filters.tab==3 && lib.saved.favorites.is_empty() {
                (t!("Выберите звезду в карточке, чтобы сохранить фильм или сериал","Use the star to add a movie or series"),false)
            } else if lib.status.iter().all(|s|*s==Status::Offline) {
                (t!("Не удалось загрузить каталог","Couldn't load the catalog"),true)
            } else {(t!("Ничего не найдено","Nothing found"),false)};
            draw::caption(self.p,rect(l.margin,y+14.,l.content(),36.),msg,15.,500,self.c.dim);
            y+=65.;
            if retry || lib.filters.active() {
                self.button(rect(l.w/2.-90.,y,180.,40.),if retry {Action::Reload}else{Action::Reset},
                    if retry {t!("Повторить","Try again")}else{t!("Сбросить фильтры","Reset filters")},false);
                y+=56.;
            }
        }
        if self.s.lib.can_advance() {
            self.button(rect(l.w/2.-90.,y+4.,180.,40.),Action::Next,t!("Показать ещё","Show more"),false);
            y+=56.;
        }
        self.s.end=(y+20.+self.s.scroll-l.h).max(0.);
        if self.s.scroll>self.s.end+0.5 {
            self.s.scroll=self.s.end;
            self.s.hits.clear();
            self.p.fill(self.p.area(),0.,self.bg);
            return self.content();
        }
        if self.s.end>0. {
            let track=l.h-l.top;
            let h=(track*track/(track+self.s.end)).max(25.);
            let top=l.top+(track-h)*self.s.scroll/self.s.end;
            self.p.fill(rect(l.w-7.,top,4.,h),2.,self.c.dim.alpha(0.55));
        }
        if self.s.lib.error {
            self.p.fill(rect(l.margin,l.h-50.,l.content(),44.),9.,self.panel);
            draw::caption(self.p,rect(l.margin,l.h-50.,l.content(),44.),t!("Не удалось сохранить данные","Could not save your changes"),14.,600,self.c.warn);
        }
    }

    pub(super) fn sources(&mut self) {
        let l=self.l;
        let r=rect(l.w-l.margin-294.,l.search.bottom()+6.,294.,198.);
        self.p.fill(r,12.,self.panel);
        self.p.stroke(r,12.,1.,self.c.line);
        self.label(rect(r.x+16.,r.y+10.,262.,32.),t!("Антиреклама включена","Ad blocking on"),15.,600,self.c.accent);
        for (i,site) in SERVICES.iter().enumerate() {
            let (text,color)=match self.s.lib.status[i] {
                Status::Loading=>(t!("Подключение…","Connecting…"),self.c.dim),
                Status::Empty=>(t!("Нет результатов","No results"),self.c.dim),
                Status::Ready=>(t!("Доступен","Available"),self.c.good),
                Status::Offline=>(t!("Нет связи","Offline"),self.c.warn),
            };
            let y=r.y+44.+i as f32*30.;
            self.label(rect(r.x+16.,y,104.,30.),site.name,14.,500,self.c.text);
            self.label(rect(r.x+130.,y,148.,30.),text,14.,400,color);
        }
        self.button(rect(r.x+14.,r.bottom()-52.,266.,38.),Action::Reload,t!("Обновить каталог","Refresh catalog"),false);
    }

    pub(super) fn menu(&mut self) {
        let Some(m)=self.s.menu.as_ref() else { return };
        let w=m.anchor.w.max(192.);
        let h=m.rows as f32*34.+12.+if m.rows<m.values.len(){56.}else{0.};
        let x=m.anchor.x.min(self.l.w-w-8.);
        let y=(m.anchor.bottom()+4.).clamp(4.,(self.l.h-h-4.).max(4.));
        let r=rect(x,y,w,h);
        let (start,rows,selected,arrows)=(m.start,m.rows,m.selected,m.rows<m.values.len());
        self.p.fill(r,12.,self.panel);
        self.p.stroke(r,12.,1.,self.c.line);
        let mut y=y+6.;
        if arrows {
            self.icon(rect(x+5.,y,w-10.,28.),Action::Up,'\u{e70e}',self.c.dim);
            y+=28.;
        }
        for i in start..start+rows {
            let a=rect(x+5.,y,w-10.,34.);
            if i==selected { self.p.fill(a,8.,self.c.raised); }
            self.hit(a,Action::Choose(i));
            let text=&self.s.menu.as_ref().unwrap().values[i];
            self.label(a.inset(12.,0.),text,14.,400,self.c.text);
            y+=34.;
        }
        if arrows {self.icon(rect(x+5.,y,w-10.,28.),Action::Down,'\u{e70d}',self.c.dim);}
    }
}
