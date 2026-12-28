use super::*;
use std::collections::HashSet;
use std::rc::Rc;
use smooth_compose::Bitmap;

#[derive(Clone,Copy,PartialEq)]
pub enum Status { Loading, Ready, Offline, Empty }

// Сохраняем порядок внутри каждого источника, даже если ответы пришли вразнобой.
pub(super) fn ordered(rows:&[Entry])->Vec<&Entry> {
    let mut rank=[0;3];
    let mut sorted=rows.iter().map(|e|{
        rank[e.site]+=1;
        (rank[e.site],e)
    }).collect::<Vec<_>>();
    sorted.sort_by_key(|(i,e)|(*i,e.site));
    sorted.into_iter().map(|(_,e)|e).collect()
}

pub struct Library {
    pub saved: Saved,
    pub filters: Filters,
    pub query: String,
    pub entries: Vec<Title>,
    pub visible: Vec<usize>,
    pub selected: Option<Title>,
    pub source: usize,
    pub status: [Status;3],
    pub error: bool,
    pub page: usize,
    pub busy: bool,
    pub more: bool,
    pub loader: Loader,
    home: Vec<Entry>,
    found: Vec<Entry>,
    related: Vec<Entry>,
    generation: u64,
    request: String,
    pending: HashSet<String>,
    received: usize,
    cached: bool,
}

impl Library {
    pub fn new(window:usize) -> Self {
        let _=std::fs::create_dir_all(dir());
        let mut home:Vec<Entry> = read("recent.json").unwrap_or_default();
        home.retain(Entry::valid);
        let saved=Saved::read();
        let mut lib = Self {
            error:saved.protected,saved,filters:Filters::default(),query:String::new(),entries:vec![],visible:vec![],
            selected:None,source:0,status:[Status::Loading;3],page:0,busy:false,more:true,
            loader:Loader::new(window),home,found:vec![],related:vec![],generation:0,request:String::new(),pending:HashSet::new(),
            received:0,cached:true,
        };
        lib.fetch(1);
        lib
    }

    pub fn fetch(&mut self, n:usize) {
        let q=self.query.trim().to_owned();
        if n==1 {
            self.found.clear();
            self.pending.clear();
            if q.is_empty() { self.cached=true; }
        }
        self.request=q;
        self.page=n;
        self.busy=true;
        self.more=false;
        self.received=0;
        self.generation=self.loader.begin(&self.request,n,self.status[1]==Status::Loading);
        for i in [0,2,1] {
            if i!=1 || (self.request.is_empty() && n==1) { self.status[i]=Status::Loading; }
        }
        self.rebuild();
    }

    pub fn change_query(&mut self,text:String) {
        self.query=text;
        if self.query.trim().is_empty() && !self.request.is_empty() {
            self.fetch(1);
        } else {
            self.rebuild();
        }
    }

    pub fn can_advance(&self) -> bool {
        self.request==self.query.trim() && self.more && !self.busy && self.filters.tab!=3
    }

    pub fn arrival(&mut self) -> (bool,bool) {
        let mut update=false;
        let mut changed=false;
        let mut save=false;
        while let Ok(event)=self.loader.rx.try_recv() {
            match event {
                Event::List(id,site,rows) if id==self.generation=>{
                    self.received+=1;
                    self.busy=self.received<3;
                    let browse=self.request.is_empty() || (site==1 && self.status[1]==Status::Loading);
                    if site!=1 || (browse && self.page==1) {
                        self.status[site]=if rows.is_empty() {
                            if !browse || self.page>1 { Status::Empty } else { Status::Offline }
                        } else { Status::Ready };
                    }
                    if browse && self.page==1 && !rows.is_empty() {
                        self.home.retain(|e| e.site!=site);
                        self.cached=false;
                    }
                    let data=if browse { &mut self.home } else { &mut self.found };
                    let start=data.len();
                    for e in rows {
                        if data.iter().any(|a| a.url==e.url) { continue; }
                        for t in &mut self.saved.favorites { save |= t.refresh(&e); }
                        if e.summary.is_empty() || e.year==0 || e.genres.is_empty() || e.series.is_none() ||
                            e.imdb.is_none() || e.kp.is_none() {
                            self.pending.insert(e.url.clone());
                            self.loader.detail(&e);
                        }
                        data.push(e);
                    }
                    self.more |= data.len()>start && site!=1;
                    update=true;
                }
                Event::Details(id,e) if id==self.generation && e.valid()=>{
                    self.pending.remove(&e.url);
                    for t in &mut self.saved.favorites { save |= t.refresh(&e); }
                    for a in self.home.iter_mut().chain(&mut self.found) {
                        if a.url==e.url { a.clone_from(&e); update=true; }
                    }
                }
                Event::Related(e)=>{
                    for t in &mut self.saved.favorites { save |= t.refresh(&e); }
                    if let Some(t)=&mut self.selected { t.refresh(&e); }
                    if !self.related.iter().any(|r| r.url==e.url) { self.related.push(*e); }
                    update=true;
                }
                Event::Cover(link,url)=>{
                    self.loader.covers.insert(link,url);
                    changed=true;
                }
                Event::Art(url,Some(pixels))=>{ self.loader.accept(url,pixels); changed=true; }
                _=>{}
            }
        }
        if update {
            self.rebuild();
            if !self.busy && !self.cached && self.request.is_empty() && self.pending.is_empty() && !self.home.is_empty() {
                let recent:Vec<_>=(0..SERVICES.len()).flat_map(|site|
                    self.home.iter().filter(move |e| e.site==site).take(48)).collect();
                let _=write("recent.json",&recent);
            }
        }
        if save { self.error = !self.saved.save(); }
        (update,changed)
    }

    pub fn rebuild(&mut self) {
        let q=normalized(&self.query);
        let mut titles=Vec::<Title>::new();
        if self.filters.tab==3 {
            titles.clone_from(&self.saved.favorites);
        } else {
            let search=!q.is_empty() && self.request.trim()==self.query.trim();
            let results=if search { ordered(&self.found) } else { vec![] };
            for e in results.into_iter().chain(ordered(&self.home)) {
                if !q.is_empty() && !normalized(&e.title).contains(&q) { continue; }
                if let Some(t)=titles.iter_mut().find(|t| t.info.same(e)) { t.merge(e); }
                else { titles.push(Title::new(e.clone())); }
            }
        }
        for e in &self.related {
            if let Some(t)=titles.iter_mut().find(|t|t.info.same(e)) { t.merge(e); }
        }
        if let Some(t)=&mut self.selected {
            if let Some(latest)=titles.iter().find(|other| other.matches(t)) {
                let mut fresh=latest.clone();
                fresh.extend(t);
                *t=fresh;
            }
            self.loader.alternatives(t);
        }
        let mut visible:Vec<_>=(0..titles.len()).filter(|&i| self.filters.accepts(&titles[i]) &&
            (q.is_empty() || normalized(&titles[i].info.title).contains(&q))).collect();
        visible.sort_by_cached_key(|&i|{
            let e=&titles[i].info;
            let order=match self.filters.sort {
                1=>e.year,
                2=>(e.kp.unwrap_or_default()*100.).round() as u16,
                3=>(e.imdb.unwrap_or_default()*100.).round() as u16,
                _=>0,
            };
            (!q.is_empty() && normalized(&e.title)!=q, std::cmp::Reverse(order),
                if self.filters.sort==4 { normalized(&e.title) } else { String::new() })
        });
        self.entries=titles;
        self.visible=visible;
    }

    pub fn loading(&self) -> bool { self.busy || !self.pending.is_empty() }

    pub fn update_playing(&mut self,t:&mut Title)->bool {
        let mut changed=false;
        if let Some(other)=self.entries.iter().find(|r|t.matches(r)) { changed=t.extend(other); }
        for e in &self.related { changed |= t.refresh(e); }
        self.loader.alternatives(t);
        changed
    }

    pub fn hero(&self) -> Option<&Title> {
        if self.filters!=Filters::default() || !self.query.trim().is_empty() { return None; }
        self.saved.last.as_ref().or_else(|| self.visible.first().map(|&i| &self.entries[i]))
    }

    pub fn image(&mut self,url:&str) -> Option<Rc<Bitmap>> {
        if url.is_empty() {
            if !self.loader.art.contains_key("") {
                self.loader.accept(String::new(), net::decode(include_bytes!("../../cinema.png"))?);
            }
            return self.loader.art.get("").cloned();
        }
        self.loader.request(url);
        self.loader.art.get(url).cloned()
    }

    pub fn toggle(&mut self,t:&Title) {
        self.saved.toggle(t);
        self.error = !self.saved.save();
        self.rebuild();
    }
}
