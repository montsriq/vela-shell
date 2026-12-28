use super::*;
use std::sync::{Arc, Mutex, mpsc, atomic::{AtomicU64, Ordering}};
use std::collections::{HashMap, HashSet, VecDeque};
use windows_sys::Win32::UI::WindowsAndMessaging::PostMessageW;

type Pixels = (u32,u32,Vec<u8>);

fn touch(cache:&mut VecDeque<String>,url:&str) {
    cache.retain(|key| key!=url);
    cache.push_back(url.into());
}

#[cfg(test)]
#[test]
fn eviction_keeps_recently_viewed_posters() {
    let mut cache=std::collections::VecDeque::new();
    for key in ["a","b","a","c"] { touch(&mut cache,key); }
    assert_eq!(cache.pop_front().unwrap(),"b");
    assert_eq!(cache.len(),2);
}
pub enum Event {
    List(u64,usize,Vec<Entry>),
    Details(u64,Box<Entry>),
    Cover(String,String),
    Related(Box<Entry>),
    Art(String,Option<Pixels>),
}

enum Job {
    Page(u64,usize,String,usize),
    Details(u64,Box<Entry>),
    Cover(Box<Entry>),
    Related(Box<Entry>,usize),
    Art(String),
}

fn html(url:&str) -> Option<String> {
    String::from_utf8(net::get(url,2<<20)?).ok()
}

pub(super) fn cover_for<'a>(e:&Entry,candidate:&'a Entry)->Option<&'a str>{
    (e.same(candidate) && !candidate.banner.is_empty()).then_some(candidate.banner.as_str())
}

fn candidates<'a>(e:&'a Entry,rows:Vec<Entry>)->impl Iterator<Item=Entry>+'a {
    let title=normalized(&e.title);
    rows.into_iter().filter(move |r| normalized(&r.title)==title && (r.year==0 || e.year==0 || e.year==r.year))
        .take(2).filter_map(|mut row| {
            if let Some(text)=html(&row.url) { feeds::detail(&mut row,&text); }
            (row.valid() && e.same(&row)).then_some(row)
        })
}

fn wide_cover(e:&Entry) -> Option<String> {
    let host="lordfilm.movie";
    let base=format!("https://{host}");
    let path=feeds::path(0,host,&e.title,1);
    let rows=feeds::list(0,&base,&html(&format!("{base}{path}"))?);
    candidates(e,rows).find_map(|r| cover_for(e,&r).map(str::to_owned))
}

fn page(site:usize, query:&str, n:usize) -> Vec<Entry> {
    for &host in SERVICES[site].hosts {
        let base = format!("https://{host}/");
        let paths = if site == 1 { zona::paths(query,n) } else { vec![feeds::path(site,host,query,n)] };
        let mut list=Vec::new();
        for path in paths {
            if path.is_empty() { continue; }
            let url=format!("https://{host}{path}");
            let Some(text)=html(&url) else { break };
            let batch=if site==1 { zona::list(&url,&text) } else { feeds::list(site,&base,&text) };
            for e in batch.into_iter().filter(Entry::valid).take(60) {
                if !list.iter().any(|a:&Entry| a.url==e.url) { list.push(e); }
            }
        }
        if !list.is_empty() { return list; }
    }
    vec![]
}

fn worker(count:usize, h:usize, tx:mpsc::Sender<Event>, epoch:Arc<AtomicU64>) -> mpsc::Sender<Job> {
    let (send,recv)=mpsc::channel();
    let queue=Arc::new(Mutex::new(recv));
    for _ in 0..count {
        let (jobs,out,current)=(queue.clone(),tx.clone(),epoch.clone());
        std::thread::spawn(move || loop {
            let job=jobs.lock().unwrap_or_else(|e| e.into_inner()).recv();
            let Ok(job)=job else { return };
            let event=match job {
                Job::Page(id,site,q,n)=>{
                    if current.load(Ordering::Relaxed)!=id { continue; }
                    Event::List(id,site,page(site,&q,n))
                }
                Job::Details(id,mut e)=>{
                    if current.load(Ordering::Relaxed)!=id { continue; }
                    if let Some(text)=html(&e.url) {
                        if e.site==1 { zona::detail(&mut e,&text); } else { feeds::detail(&mut e,&text); }
                    }
                    Event::Details(id,e)
                }
                Job::Cover(e)=>Event::Cover(e.url.clone(),wide_cover(&e).unwrap_or_default()),
                Job::Related(e,site)=>{
                    let Some(other)=candidates(&e,page(site,&e.title,1)).next() else {continue};
                    Event::Related(Box::new(other))
                }
                Job::Art(url)=> {
                    let img=net::image(&url);
                    Event::Art(url,img)
                }
            };
            if out.send(event).is_err() { break; }
            unsafe { PostMessageW(h as _,crate::LOADED,0,0); }
        });
    }
    send
}

pub struct Loader {
    tx: mpsc::Sender<Job>,
    images: mpsc::Sender<Job>,
    epoch: Arc<AtomicU64>,
    pub rx: mpsc::Receiver<Event>,
    requested: HashSet<String>,
    details: HashSet<String>,
    recent: VecDeque<String>,
    pub capacity: usize,
    pub covers: HashMap<String,String>,
    related: HashSet<(String,usize)>,
    pub art: HashMap<String,std::rc::Rc<smooth_compose::Bitmap>>,
}

impl Loader {
    pub fn new(h:usize)->Self {
        let (tx,rx)=mpsc::channel();
        let epoch=Arc::new(AtomicU64::new(0));
        Self { tx: worker(4,h,tx.clone(),epoch.clone()), images:worker(3,h,tx,epoch.clone()),
            covers:HashMap::new(),related:HashSet::new(),capacity:64,
            epoch,rx,requested:HashSet::new(),details:HashSet::new(),recent:VecDeque::new(),art:HashMap::new() }
    }

    pub fn begin(&mut self,query:&str,n:usize,zona:bool) -> u64 {
        if n==1 {
            self.epoch.fetch_add(1,Ordering::Relaxed);
            self.details.clear();
            self.related.clear();
            self.covers.retain(|_,url|!url.is_empty());
            self.requested.retain(|url| self.art.contains_key(url));
        }
        let id=self.epoch.load(Ordering::Relaxed);
        for site in [0,2,1] {
            let q=if site==1 && zona {""}else{query};
            let _=self.tx.send(Job::Page(id,site,q.into(),n));
        }
        id
    }

    pub fn cover(&mut self,e:&Entry)->String {
        if !e.banner.is_empty() {return e.banner.clone();}
        if e.series.is_none() || e.year==0 {return String::new();}
        if let Some(url)=self.covers.get(&e.url) { return url.clone(); }
        self.covers.insert(e.url.clone(),String::new());
        let _=self.images.send(Job::Cover(Box::new(e.clone())));
        String::new()
    }

    pub fn alternatives(&mut self,t:&Title) {
        if t.info.kp_id.is_empty() && (t.info.year==0 || t.info.series.is_none()) { return; }
        for site in [0,2] {
            if t.urls[site].is_empty() && self.related.insert((t.info.url.clone(),site)) {
                let _=self.tx.send(Job::Related(Box::new(t.info.clone()),site));
            }
        }
    }

    pub fn detail(&mut self,e:&Entry) {
        if self.details.insert(e.url.clone()) {
            let _=self.tx.send(Job::Details(self.epoch.load(Ordering::Relaxed),Box::new(e.clone())));
        }
    }

    pub fn request(&mut self,url:&str) {
        if self.art.contains_key(url) {
            touch(&mut self.recent,url);
        } else if !url.is_empty() && !self.requested.contains(url) {
            self.requested.insert(url.into());
            let _=self.images.send(Job::Art(url.into()));
        }
    }

    pub fn accept(&mut self, url:String,img:Pixels) {
        if !url.is_empty() { touch(&mut self.recent,&url); }
        while self.recent.len()>self.capacity {
            if let Some(key)=self.recent.pop_front() {
                self.art.remove(&key);
                self.requested.remove(&key);
            }
        }
        self.art.insert(url,smooth_compose::Bitmap::new(img.0,img.1,img.2));
    }
}
