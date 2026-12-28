use super::*;
use crate::catalog::Entry;

enum Surface { Poster, Hero, Dialog }

impl Surface {
    fn dark(&self, theme:bool)->bool { theme || !matches!(self, Self::Dialog) }
}

fn scores(e:&Entry)->Vec<(&'static str,String)> {
    [(t!("КП","KP"),e.kp),("IMDb",e.imdb)].into_iter().filter_map(|(name,score)| {
        score.filter(|r| *r>0. && *r<=10.).map(|r|(name,format!("{r:.1}")))
    }).collect()
}

fn metadata(e:&Entry) -> String {
    let kind=match e.series {Some(true)=>t!("Сериал","Series"),Some(false)=>t!("Фильм","Movie"),None=>""};
    let mut fields=Vec::new();
    if e.year>0 {fields.push(e.year.to_string());}
    if !kind.is_empty(){fields.push(kind.to_owned());}
    if let Some(g)=e.genres.first() {fields.push(g.clone());}
    fields.join("  ·  ")
}

impl Frame<'_,'_> {
    fn ratings(&self,r:Rect,e:&Entry,surface:Surface) {
        let marks=scores(e);
        if marks.is_empty() {return;}
        let poster=matches!(surface,Surface::Poster);
        let dark=surface.dark(self.c.dark);
        let c=if dark && !self.c.dark {Palette::new(true,self.c.accent,1.)} else {self.c};
        let ink=if dark {Color::WHITE} else {c.text};
        let scale=if poster {(r.w/166.).clamp(0.92,1.22)}else{1.};
        let pad=if poster {12.*scale}else{0.};
        let mut y=r.y;
        if poster {
            let shade=Color::BLACK;
            let h=(76.*scale).min(r.h);
            self.p.fill_gradient(rect(r.x,r.bottom()-h,r.w,h),12.,&[
                (0.,shade.alpha(0.)),(0.22,shade.alpha(0.10)),(0.5,shade.alpha(0.55)),
                (0.76,shade.alpha(0.85)),(1.,shade.alpha(0.96))
            ],false);
            y=r.bottom()-33.*scale;
        }
        let mut x=r.x+pad;
        for (i,(name,value)) in marks.iter().enumerate() {
            let color=if *name=="IMDb" {c.warn}else{c.bad.mix(c.warn,0.42)};
            let logo=self.p.measure(name,13.*scale,800).ceil();
            let score=self.p.measure(value,15.*scale,700).ceil();
            let gap=5.*scale;
            if poster && i==1 {x=r.right()-pad-logo-gap-score;}
            self.label(rect(x,y+scale,logo+2.,24.*scale),name,13.*scale,800,color);
            x+=logo+gap;
            self.label(rect(x,y,score+2.,24.*scale),value,15.*scale,700,ink);
            x+=score+19.*scale;
        }
    }

    pub(super) fn poster(&mut self,i:usize,r:Rect) {
        let e=self.s.lib.entries[i].info.clone();
        let image=self.s.lib.image(&e.poster);
        self.p.fill(r,12.,self.panel);
        if let Some(img)=image {self.p.image(&img,r,12.,1.);}
        else {self.p.icon('\u{e8b2}',r,32.,self.c.faint);}
        self.ratings(r,&e,Surface::Poster);
        let action=Action::Details(i);
        self.hit(rect(r.x,r.y,r.w,r.h+48.),action);
        if self.s.hot==Some(action) { self.p.stroke(r,12.,2.,self.c.accent); }
        self.label(rect(r.x,r.bottom()+6.,r.w,24.),&e.title,15.,600,self.c.text);
        self.label(rect(r.x,r.bottom()+30.,r.w,18.),&metadata(&e),12.5,400,self.c.dim);
        if self.s.lib.saved.favorite(&self.s.lib.entries[i]) {
            let a=rect(r.right()-37.,r.y+8.,29.,29.);
            self.p.circle(a.cx(),a.cy(),14.5,Color::BLACK.alpha(0.68));
            self.p.icon('\u{e735}',a,16.,self.c.accent);
        }
    }

    pub(super) fn hero(&mut self,r:Rect,t:&Title) {
        let e=&t.info;
        let banner=self.s.lib.loader.cover(e);
        let img=if banner.is_empty(){ None }else{ self.s.lib.image(&banner) }
            .or_else(||self.s.lib.image(&e.poster));
        let dark=self.bg.mix(Color::BLACK,if self.c.dark {0.4}else{0.87});
        self.p.fill(r,12.,dark);
        if let Some(b)=img {
            let w=if b.w>b.h {r.w*0.76}else{(r.h*1.53).min(r.w*0.58)};
            let cover=rect(r.right()-w,r.y,w,r.h);
            self.p.image(&b,cover,12.,1.);
            self.p.fill_gradient(cover,12.,&[(0.,dark),(0.14,dark.alpha(0.94)),(0.7,dark.alpha(0.08)),(1.,Color::BLACK.alpha(0.12))],true);
        }
        let x=r.x+(r.w*0.04).clamp(18.,54.);
        let w=(r.w*0.54).max(288.).min(r.right()-x-8.);
        let top=r.cy()-103.;
        let text=Color::WHITE;
        let sub=text.alpha(0.83);
        let size=(w*0.082).clamp(28.,56.).min((w/self.p.measure(&e.title,44.,650).max(1.)*44.).max(26.));
        self.label(rect(x,top,w,60.),&e.title,size,650,text);
        self.label(rect(x,top+62.,w,23.),&metadata(e),14.,400,sub);
        let progress=self.s.lib.saved.progress;
        let resume=self.s.lib.saved.last.as_ref().is_some_and(|last|last.matches(t)) && progress.duration>0;
        if resume {
            let season=progress.season;
            let episode=progress.episode;
            let left=progress.duration.saturating_sub(progress.pos).div_ceil(60);
            let line=if episode>0 { tf!("{season} сезон, {episode} серия   ·   Осталось {left} мин","Season {season}, episode {episode}   ·   {left} min left") }
                else {tf!("Осталось {left} мин","{left} min left")};
            self.label(rect(x,top+99.,w,22.),&line,14.,600,text);
            let bar=rect(x,top+132.,w.min(345.),4.);
            self.p.fill(bar,2.,text.alpha(0.25));
            self.p.fill(rect(x,bar.y,bar.w*(progress.pos as f32/progress.duration as f32).min(1.),4.),2.,self.c.accent);
        } else {
            self.ratings(rect(x,top+100.,w,27.),e,Surface::Hero);
        }
        let y=top+156.;
        let a=rect(x,y,if resume {148.} else {128.},42.);
        self.p.fill(a,9.5,self.c.accent);
        self.hit(a,Action::Hero);
        self.p.icon('\u{e768}',rect(x+10.,y,26.,42.),15.,self.c.on_accent);
        self.label(rect(x+39.,y,a.w-42.,42.),if resume {t!("Продолжить","Continue")}else{t!("Смотреть","Watch")},14.,600,self.c.on_accent);
        let more=rect(a.right()+10.,y,108.,42.);
        self.p.fill(more,9.5,text.alpha(0.13));
        self.hit(more,Action::Details(usize::MAX));
        draw::caption(self.p,more,t!("Подробнее","Details"),14.,600,text);
        let star=rect(more.right()+10.,y,42.,42.);
        self.p.fill(star,9.5,text.alpha(0.13));
        let saved=self.s.lib.saved.favorite(t);
        self.icon(star,Action::Save,if saved {'\u{e735}'}else{'\u{e734}'},if saved {self.c.accent}else{text});
    }

    pub(super) fn details(&mut self,t:&Title) {
        let l=self.l;
        let e=&t.info;
        let w=820f32.min(l.w-30.);
        let h=445f32.min(l.h-18.);
        let r=rect((l.w-w)/2.,(l.h-h)/2.,w,h);
        self.s.dialog=Some(r);
        let compact=h<365.;
        let cw=if w>=680. {h*0.66}else{0.};
        self.p.fill(r,12.,self.bg);
        if cw>0. {
            let cover=rect(r.x,r.y,cw,h);
            if let Some(img)=self.s.lib.image(&e.poster) {self.p.image(&img,cover,12.,1.);}
            self.ratings(cover,e,Surface::Poster);
        }
        self.p.stroke(r,12.,1.,self.c.line);
        let x=r.x+cw+22.;
        let w=r.right()-x-22.;
        let y=r.y+if compact {7.}else{22.};
        self.icon(rect(r.right()-44.,r.y+5.,38.,38.),Action::Close,'\u{e711}',self.c.text);
        self.label(rect(x,y,w-26.,40.),&e.title,if compact {20.}else{26.},600,self.c.text);
        self.label(rect(x,y+40.,w,22.),&metadata(e),14.,400,self.c.dim);
        if cw==0. {self.ratings(rect(x,y+65.,w,23.),e,Surface::Dialog);}
        else {self.label(rect(x,y+65.,w,23.),&e.country,14.,400,self.c.dim);}
        let buttons=r.bottom()-if compact {52.}else{66.};
        let track=rect(x,buttons-54.,w,42.);
        let label=track.y-30.;
        if label>y+124. {
            let sub=if e.summary.is_empty() && self.s.lib.loading() {t!("Загрузка описания…","Loading details…")}else{&e.summary};
            self.p.text(sub,rect(x,y+94.,w,label-y-99.),TextStyle{size:14.5,weight:400,align:Align::Left,color:self.c.text,wrap:true});
        }
        self.label(rect(x,label,w,26.),t!("Источник","Source"),13.,400,self.c.dim);
        self.p.fill(track,12.,self.panel);
        let cell=(w-6.)/3.;
        for (i,u) in t.urls.iter().enumerate() {
            let b=rect(x+3.+cell*i as f32,track.y+3.,cell,36.);
            if i==self.s.lib.source {self.p.fill(b,9.5,self.c.raised);}
            if !u.is_empty(){ self.hit(b,Action::Source(i)); }
            draw::caption(self.p,b,SERVICES[i].name,13.5,500,if u.is_empty(){self.c.faint}else{self.c.text});
        }
        self.button(rect(x,buttons,w-52.,42.),Action::Play,t!("Смотреть","Watch"),true);
        self.save(rect(x+w-42.,buttons,42.,42.),t);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hero_and_poster_always_have_a_dark_backdrop() {
        assert!(Surface::Hero.dark(false));
        assert!(Surface::Poster.dark(false));
        assert!(!Surface::Dialog.dark(false));
        assert!(Surface::Dialog.dark(true));
    }

    #[test]
    fn poster_marks_only_show_real_scores_in_source_order() {
        let mut e=Entry::default();
        assert!(scores(&e).is_empty());
        e.kp=Some(0.);
        e.imdb=Some(8.36);
        assert_eq!(scores(&e),[("IMDb","8.4".into())]);
        e.kp=Some(7.5);
        assert_eq!(scores(&e),[(t!("КП","KP"),"7.5".into()),("IMDb","8.4".into())]);
        e.imdb=Some(f32::NAN);
        assert_eq!(scores(&e),[(t!("КП","KP"),"7.5".into())]);
    }
}
